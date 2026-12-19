//! Pergunta à LLM local (servidor do llama.cpp, API compatível com OpenAI).
//! A requisição roda numa thread própria e chega em streaming: o texto cresce
//! na tela enquanto é escrito, e a animação nunca trava esperando.
//! Endereço: `O_POLIGONO_LLM` (padrão 127.0.0.1:8080).
//!
//! Submódulos: `prompt` (instruções e mensagens), `knowledge` (skills/),
//! `net` (streaming e ferramentas), `web` (busca e páginas), `text` (BM25,
//! operadores, HTML), `shell` (o terminal do sistema) e `cli` (`--pergunta`,
//! para testar sem a tela).

mod browser;
mod cli;
mod knowledge;
mod net;
mod prompt;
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
}

impl Drop for Llm {
    /// Ao sair: o navegador escondido não fica rodando esquecido.
    fn drop(&mut self) {
        browser::shutdown();
    }
}

impl Llm {
    /// Há uma pergunta sendo respondida?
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

    pub fn ask(&mut self, question: String) {
        let slot: Slot = Arc::default();
        self.slot = Some(slot.clone());
        let history = self.history.clone();
        self.asking = question.clone();
        self.text.clear();
        self.notes.clear();
        self.seen = 0;
        thread::spawn(move || {
            let (messages, sources) = prompt::build(&history, &question);
            for s in sources {
                note(&slot, format!("consultou: {s}"));
            }
            let result = net::answer(messages, &question, &slot);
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
        drop(s);
        self.slot = None;
        match err {
            Some(e) if self.text.is_empty() => Poll::Done(Err(e)),
            _ if self.text.is_empty() => Poll::Done(Err("Resposta vazia".into())),
            _ => {
                let mut kept: String = self.text.chars().take(MEMORY_CHARS).collect();
                if kept.len() < self.text.len() {
                    kept.push_str(" [...]");
                }
                self.history.push((std::mem::take(&mut self.asking), kept));
                let extra = self.history.len().saturating_sub(MEMORY);
                self.history.drain(..extra);
                Poll::Done(Ok(self.text.clone()))
            }
        }
    }
}

/// O texto depois do "pensamento" do Qwen3 (vazio enquanto ele pensa).
fn strip_think(text: &str) -> &str {
    match (text.find("<think>"), text.find("</think>")) {
        (_, Some(i)) => &text[i + "</think>".len()..],
        (Some(_), None) => "",
        _ => text,
    }
}

/// Uma linha de texto corrido sem o markdown: títulos (`## `), negrito
/// (`**`/`__`), crases e marcadores `* `. Preserva `*x`, `#[derive]` e afins.
fn prose(line: &str) -> String {
    let t = line.trim_start();
    let hashes = t.len() - t.trim_start_matches('#').len();
    let t = if hashes > 0 && t[hashes..].starts_with(' ') { t[hashes..].trim_start() } else { t };
    let t = match t.strip_prefix("* ") {
        Some(rest) => format!("- {rest}"),
        None => t.to_string(),
    };
    t.replace("**", "").replace("__", "").chars().filter(|c| !matches!(c, '`' | '“' | '”')).collect()
}

/// Tira o pensamento e o markdown do texto corrido; os blocos de código
/// (entre ```) ficam intactos, com o recuo, para a areia desenhar.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    let text = strip_think(text);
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
