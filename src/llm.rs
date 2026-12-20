//! Pergunta à LLM local (servidor do llama.cpp, API compatível com OpenAI).
//! A requisição roda numa thread própria e chega em streaming: o texto cresce
//! na tela enquanto é escrito, e a animação nunca trava esperando.
//! Endereço: `O_POLIGONO_LLM` (padrão 127.0.0.1:8080).
//!
//! Submódulos: `prompt` (instruções e mensagens), `knowledge` (skills/),
//! `net` (streaming e ferramentas), `web` (busca e páginas), `text` (BM25,
//! operadores, HTML), `shell` (o terminal do sistema) e `cli` (`--pergunta`,
//! para testar sem a tela).

mod brief;
mod browser;
mod catalog;
mod context;
mod hint;
pub mod console;
pub mod gpu;
mod work;
mod jsx;
mod fans;
mod http;
mod model;
mod nudge;
mod os;
mod style;
mod scope;
mod cli;
mod knowledge;
mod net;
mod project;
mod prompt;
mod servers;
mod files;
mod shell;
mod text;
mod web;

pub use cli::run as cli;

use std::sync::{Arc, Mutex};
use std::thread;

/// Trocas (pergunta + resposta) lembradas; as mais antigas saem para caber no contexto.
const MEMORY: usize = 8;
/// Respostas longas entram na memória só pelo começo, para caber no contexto.
const MEMORY_CHARS: usize = 1500;

/// O que a thread de rede vai escrevendo; Sync: o estado vai às threads de desenho.
#[derive(Default)]
struct Stream {
    raw: String,
    done: bool,
    err: Option<String>,
    cancel: bool,
    notes: Vec<String>, // o que ela fez: lições consultadas, buscas, páginas abertas
    ask: Option<String>, // comando de terminal esperando a aprovação do usuário
    answer: Option<bool>, // a aprovação (Enter) ou recusa (Esc)
    trust: bool,          // "a": aprova tudo até o fim desta resposta
    console: Option<console::Console>, // o comando rodando agora (ou o último), para o painel
    work: bool,          // tarefa: o painel de trabalho mostra cada passo
    at: (usize, usize),  // o passo atual e o limite
    skip_history: bool,  // comandos internos (ex.: troca de modelo) não entram no histórico da LLM
}
type Slot = Arc<Mutex<Stream>>;

/// Registra um passo (aparece na barra de status e no `--pergunta`).
fn note(slot: &Slot, msg: String) {
    if let Ok(mut s) = slot.lock() {
        s.notes.push(msg);
    }
}

pub enum Poll {
    Idle,
    Grew,
    Done(Result<String, String>),
}

#[derive(Default)]
pub struct Llm {
    slot: Option<Slot>,
    asking: String,                // pergunta em andamento
    history: Vec<(String, String)>, // conversa até aqui: (pergunta, resposta)
    pub text: String,              // resposta (limpa) até agora
    pub notes: Vec<String>,        // passos da resposta em andamento
    seen: usize,
    asked: Option<std::time::Instant>, // quando a pergunta em andamento foi feita
}

impl Drop for Llm {
    /// Ao sair: o navegador escondido não fica rodando esquecido.
    fn drop(&mut self) {
        browser::shutdown();
        servers::stop(""); // e os servidores que ele subiu também param
        model::shutdown(); // e o llama-server se trocamos o modelo em tempo de execução
    }
}

impl Llm {
    /// Há uma pergunta sendo respondida?
    /// Vale mostrar o processador "pensando"? Só para o que é pesado: uma tarefa,
    /// uma pergunta técnica (consultou lições) ou uma resposta que está demorando.
    /// Num "oi", o cubo vai direto para a resposta.
    pub fn deep(&self) -> bool {
        let has = |p: &str| self.notes.iter().any(|n| n.starts_with(p));
        has("modo: tarefa") || has("consultou:") || self.asked.is_some_and(|t| t.elapsed().as_secs_f64() > 4.0)
    }

    /// O painel do terminal: o comando em andamento ou o último desta resposta.
    pub fn console(&self) -> Option<console::Console> {
        self.slot.as_ref()?.lock().ok()?.console.clone()
    }

    pub fn busy(&self) -> bool {
        self.slot.is_some()
    }

    /// Quantas trocas a conversa já tem.
    pub fn turns(&self) -> usize {
        self.history.len()
    }

    /// Esquece a conversa (tecla n).
    pub fn forget(&mut self) {
        self.history.clear();
    }

    /// Interrompe a resposta em andamento (o servidor para ao fechar a conexão).
    pub fn cancel(&self) {
        if let Some(Ok(mut s)) = self.slot.as_ref().map(|s| s.lock()) {
            s.cancel = true;
        }
    }

    /// O comando de terminal que espera aprovação, se houver.
    pub fn pending(&self) -> Option<String> {
        self.slot.as_ref()?.lock().ok()?.ask.clone()
    }

    /// Aprova o pendente e tudo o que vier até o fim desta resposta.
    pub fn approve_all(&self) {
        if let Some(Ok(mut s)) = self.slot.as_ref().map(|s| s.lock()) {
            s.trust = true;
            if s.ask.is_some() {
                s.answer = Some(true);
            }
        }
    }

    /// Aprova (true) ou recusa o comando pendente.
    pub fn approve(&self, yes: bool) {
        if let Some(Ok(mut s)) = self.slot.as_ref().map(|s| s.lock()) {
            if s.ask.is_some() {
                s.answer = Some(yes);
            }
        }
    }

    /// Uma resposta pronta, sem a LLM (a placa de vídeo, o modo resfriamento).
    pub fn say(&mut self, question: String, answer: String) {
        let slot: Slot = Arc::new(Mutex::new(Stream { raw: answer, done: true, ..Default::default() }));
        self.slot = Some(slot);
        self.asking = question;
        self.text.clear();
        self.notes.clear();
        self.seen = 0;
        self.asked = None;
    }

    /// Trata pedidos diretos de consulta ou troca de modelo local (`qwen3` ↔ `coder`).
    /// Retorna `true` se o pedido foi atendido aqui (sem enviar à LLM).
    pub fn handle_model(&mut self, question: &str) -> bool {
        let Some(action) = model::parse(question) else { return false };
        match model::plan(action) {
            Ok(answer) => {
                let slot: Slot = Arc::new(Mutex::new(Stream {
                    raw: answer,
                    done: true,
                    skip_history: true,
                    ..Default::default()
                }));
                self.slot = Some(slot);
                self.asking = question.to_string();
                self.text.clear();
                self.notes.clear();
                self.seen = 0;
                self.asked = None;
            }
            Err(target) => {
                let slot: Slot = Arc::new(Mutex::new(Stream {
                    skip_history: true,
                    ..Default::default()
                }));
                self.slot = Some(slot.clone());
                self.asking = question.to_string();
                self.text.clear();
                self.notes.clear();
                self.seen = 0;
                self.asked = Some(std::time::Instant::now());
                thread::spawn(move || {
                    let result = model::switch_to(target, &slot);
                    if let Ok(mut s) = slot.lock() {
                        match result {
                            Ok(msg) => s.raw = msg,
                            Err(e) => s.err = Some(e),
                        }
                        s.done = true;
                    }
                });
            }
        }
        true
    }

    pub fn ask(&mut self, question: String) {
        let slot: Slot = Arc::default();
        self.slot = Some(slot.clone());
        let history = self.history.clone();
        self.asking = question.clone();
        self.text.clear();
        self.notes.clear();
        self.seen = 0;
        self.asked = Some(std::time::Instant::now());
        thread::spawn(move || {
            let (messages, sources, task) = prompt::build(&history, &question);
            for s in sources {
                note(&slot, format!("consultou: {s}"));
            }
            note(&slot, if task { "modo: tarefa".into() } else { "modo: pergunta (sem ferramentas do terminal)".into() });
            let result = net::answer(messages, &question, &slot, task);
            if let Ok(mut s) = slot.lock() {
                s.err = result.err();
                s.done = true;
            }
        });
    }

    /// Novidades da resposta: cresceu, terminou, ou nada.
    pub fn poll(&mut self) -> Poll {
        let Some(slot) = &self.slot else { return Poll::Idle };
        let Ok(s) = slot.lock() else {
            self.slot = None;
            return Poll::Done(Err("A LLM falhou".into()));
        };
        if s.notes.len() != self.notes.len() {
            self.notes = s.notes.clone();
        }
        let grew = s.raw.len() != self.seen;
        if grew {
            self.seen = s.raw.len();
            self.text = clean(&s.raw);
        }
        if !s.done {
            return if grew { Poll::Grew } else { Poll::Idle };
        }
        let err = s.err.clone();
        let skip_history = s.skip_history;
        drop(s);
        self.slot = None;
        match err {
            Some(e) if self.text.is_empty() => Poll::Done(Err(e)),
            _ if self.text.is_empty() => Poll::Done(Err("Resposta vazia".into())),
            _ => {
                if !skip_history {
                    let mut kept: String = self.text.chars().take(MEMORY_CHARS).collect();
                    if kept.len() < self.text.len() {
                        kept.push_str(" [...]");
                    }
                    self.history.push((std::mem::take(&mut self.asking), kept));
                    let extra = self.history.len().saturating_sub(MEMORY);
                    self.history.drain(..extra);
                } else {
                    self.asking.clear();
                }
                Poll::Done(Ok(self.text.clone()))
            }
        }
    }
}

/// "Me mostra suas skills": o mapa sai na hora, sem a LLM.
pub fn wants_skills(q: &str) -> bool {
    let q = text::normalize(q);
    let what = ["skill", "habilidade", "treinamento", "conhecimentos"].iter().any(|w| q.contains(w));
    let show = ["mostr", "quais", "exib", "ver ", "veja", "lista", "apresent"].iter().any(|w| q.contains(w));
    what && show && q.split_whitespace().count() <= 10
}

/// As áreas de skills/ com nome bonito, lições e força medida.
pub fn skills() -> Vec<crate::morph::shapes::Skill> {
    knowledge::inventory().into_iter().map(|a| {
        let name = match a.name.as_str() {
            "css" => "CSS".to_string(),
            "node" => "Node.js".to_string(),
            "web" => "Pesquisa".to_string(),
            "html" => "HTML".to_string(),
            "design" => "Design UX/UI".to_string(),
            a => a.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(a.chars().skip(1)).collect()),
        };
        let lessons = a.branches.iter().map(|b| b.1).sum();
        let branches = a.branches.into_iter()
            .map(|(n, lessons, score)| crate::morph::shapes::Branch { name: n.replace('_', " "), lessons, score })
            .collect();
        crate::morph::shapes::Skill { name, lessons, strength: a.strength, branches }
    }).collect()
}

/// O texto depois do "pensamento" do Qwen3 (vazio enquanto ele pensa).
fn strip_think(text: &str) -> &str {
    match (text.find("<think>"), text.find("</think>")) {
        (_, Some(i)) => &text[i + "</think>".len()..],
        (Some(_), None) => "",
        _ => text,
    }
}

/// Esconde o início de uma chamada de ferramenta em JSON puro enquanto chega em streaming.
fn strip_raw_tool_json(text: &str) -> &str {
    if let Some(pos) = text.find("\"name\"") {
        let before = &text[..pos];
        if let Some(brace) = before.rfind('{') {
            let head = text[brace..].trim_start();
            let looks_like_call = head.contains("\"arguments\"")
                || ["\"escrever_arquivo\"", "\"editar_arquivo\"", "\"ler_arquivo\"", "\"terminal\"",
                    "\"procurar\"", "\"estrutura\"", "\"apagar\"", "\"iniciar_servidor\"",
                    "\"parar_servidor\"", "\"abrir_no_navegador\"", "\"buscar\"", "\"abrir\"", "\"requests_http\""]
                    .iter()
                    .any(|t| head.contains(t));
            if looks_like_call {
                let mut cut = brace;
                let prefix = text[..cut].trim_end();
                if let Some(fence) = prefix.rfind("```") {
                    if prefix[fence..].lines().count() <= 1 {
                        cut = fence;
                    }
                }
                return &text[..cut];
            }
        }
    }
    // um bloco ```json ainda aberto que começa com `{`: pode ser uma chamada se formando
    // (o Qwen2.5-Coder escreve assim); só aparece quando o bloco fechar
    if text.matches("```").count() % 2 == 1 {
        if let Some(fence) = text.rfind("```") {
            let rest = &text[fence + 3..];
            let (lang, body) = rest.split_once('\n').unwrap_or((rest, ""));
            if matches!(lang.trim(), "" | "json") && (body.trim().is_empty() || body.trim_start().starts_with('{')) {
                return &text[..fence];
            }
        }
    }
    text
}

/// Uma linha de texto corrido sem o markdown: títulos (`## `), negrito
/// (`**`), crases e marcadores `* `. Preserva `*x`, `__dirname`, BEM (`bloco__elemento`),
/// `#[derive]` e afins.
fn prose(line: &str) -> String {
    let t = line.trim_start();
    let hashes = t.len() - t.trim_start_matches('#').len();
    let t = if hashes > 0 && t[hashes..].starts_with(' ') { t[hashes..].trim_start() } else { t };
    let t = match t.strip_prefix("* ") {
        Some(rest) => format!("- {rest}"),
        None => t.to_string(),
    };
    t.replace("**", "").chars().filter(|c| !matches!(c, '`' | '“' | '”')).collect()
}

/// Tira o pensamento e o markdown do texto corrido; os blocos de código
/// (entre ```) ficam intactos, com o recuo, para a areia desenhar.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    let text = strip_think(text);
    // uma chamada de ferramenta escrita como texto (XML ou JSON puro) nunca aparece para o usuário
    let text = text.split_once("<tool_call>").map_or(text, |(before, _)| before);
    let text = strip_raw_tool_json(text);
    // uma cerca ainda chegando ("`", "``") não vira texto: espera completar
    let open = text.rsplit('\n').next().map(str::trim_start).unwrap_or("");
    let text = if !open.is_empty() && open.len() < 3 && "```".starts_with(open) { &text[..text.len() - open.len()] } else { text };
    for line in text.lines() {
        let fence = line.trim_start();
        if fence.starts_with("```") {
            code = !code;
            out.push_str(fence.trim_end()); // com a linguagem (```rust)
            out.push('\n');
            continue;
        }
        if code {
            out.push_str(line);
        } else {
            out.push_str(&prose(line));
        }
        out.push('\n');
    }
    out.trim().to_string()
}
