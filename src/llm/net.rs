//! Conversa com o llama-server (HTTP local, streaming SSE) e o ciclo das
//! ferramentas nativas do modelo (`buscar` e `abrir`): quando o modelo chama
//! uma, a busca roda, o resultado volta como mensagem `tool` e ele continua.
//! Só o texto da resposta aparece na tela; as chamadas nunca.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{json, Value};

use super::{browser, files, prompt, shell, web, Slot};

/// Teto de uma resposta: 3000 tokens com 8192 de contexto; com 24576, ~9800 (600+ linhas).
fn max_tokens() -> usize {
    (prompt::ctx() * 2 / 5).clamp(3000, 10_000)
}
/// Buscas/páginas por pergunta, no máximo.
const MAX_TOOLS: usize = 3;
/// Voltas com ferramentas por pergunta (o terminal pode precisar de vários passos).
const MAX_STEPS: usize = 16;

/// Nome que marca uma chamada cortada no limite de tamanho (nada é executado).
/// Nome interno de uma "chamada" cortada porque o modelo despejava código no texto.
const DUMP: &str = "<codigo no texto>";

/// Um bloco de código aberto (```) com mais de 25 linhas no texto da resposta?
fn code_dump(text: &str) -> bool {
    let mut parts = text.split("```");
    parts.next();
    parts.next().is_some_and(|block| block.lines().count() > 25)
}

const CUT: &str = "chamada_cortada";

/// Uma chamada de ferramenta: (id, nome, argumentos em JSON).
type Call = (String, String, String);

/// Responde `question` (já em `msgs`), usando a web quando o modelo pedir.
pub fn answer(mut msgs: Vec<Value>, question: &str, slot: &Slot, task: bool) -> Result<(), String> {
    let web = prompt::web_enabled();
    let term = task && shell::mode() != shell::Mode::Off;
    // com API cadastrada, uma pergunta pode precisar de consultar (GET) e depois mudar (PATCH)
    let steps = if term { MAX_STEPS } else if super::http::enabled() { MAX_TOOLS.max(6) } else { MAX_TOOLS };
    let mut searches = 0;
    let base = msgs.first().and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
    let mut written: Vec<String> = Vec::new(); // arquivos que já saíram do histórico
    let mut saves: std::collections::HashMap<String, usize> = Default::default(); // gravações por caminho
    let mut refused = 0; // regravações recusadas: com 2, as ferramentas saem
    let mut blocked: Vec<String> = Vec::new(); // chamadas recusadas (nome + argumentos): repetir não adianta
    let mut nudged = false; // já pediu de novo depois de uma volta vazia
    let started = std::time::SystemTime::now(); // arquivos mudados depois disto são desta tarefa (npm create incluso)
    if let Ok(mut t) = files::TASK_START.lock() {
        *t = Some(started);
    }
    let (mut last_bad, mut warned, mut promised, mut acted) = (false, false, false, false); // falhou / avisou / prometeu sem fazer
    let (mut limit, mut squeezed, mut seen) = (steps, false, Vec::new()); // limit cresce uma vez: passos acabaram sem nada feito
    // a pergunta pede a internet (ou um dado novo): um lembrete junto da pergunta, senão o
    // modelo de código responde de memória
    let mut force_tool = false;
    if web && super::nudge::needs_web(question) {
        super::nudge::hint_web(&mut msgs);
    }
    if super::nudge::wants_stop(question) {
        super::nudge::hint_stop(&mut msgs);
    }
    let mut web_nudged = false; // já pediu de novo para buscar, depois de uma resposta sem busca
    let mut claim_nudged = false; // já cobrou um "criei" sem requisição
    let mut wrote = false; // gravou ou editou algum arquivo nesta resposta
    let mut made_nudged = 0u8; // quantas vezes já cobrou um pedido de criar/mudar que terminou sem arquivo nenhum
    let mut verify_nudged = false;
    let mut probed = false; // testou de verdade (curl, wget, requisição) // já cobrou um "testei / está rodando" sem ferramenta nenhuma
    let (stop_asked, mut stop_called, mut stop_nudged) = (super::nudge::wants_stop(question), false, false);
    super::live::STOP_ASKED.store(stop_asked, std::sync::atomic::Ordering::Relaxed);
    let built = msgs.len().saturating_sub(1); // a mensagem da pergunta (com instruções e material)
    slot.lock().map_err(|_| "A LLM falhou")?.work = term; // tarefa: o painel de trabalho mostra cada passo
    let (mut last_write, mut extended): (Option<usize>, bool) = (None, false);
    for step in 0..=steps + 9 {
        if step > limit && term && !extended && last_write.is_some_and(|w| step - w <= 2) {
            extended = true; // os passos acabaram no meio de uma edição: termina o trabalho em vez de largar pela metade
            limit = step + 6;
        }
        if step > limit {
            break;
        }
        if term {
            super::work::cool(slot); // placa quente: espera esfriar antes do passo
            super::work::begin(slot, step, limit);
        }
        let offer = step < limit && (term || searches < MAX_TOOLS) && refused < 2;
        let tools = offer.then(|| super::catalog::tools(web && searches < MAX_TOOLS, term));
        let got = match turn(&msgs, slot, tools.clone(), force_tool) {
            Err(e) if e == "LLM erro 400" && force_tool => {
                turn(&msgs, slot, tools, false)?
            }
            Err(e) if e == "LLM erro 400" && !squeezed => {
                squeezed = true; // a LLM recusou o tamanho: espreme o histórico e tenta de novo
                super::context::squeeze(&mut msgs);
                turn(&msgs, slot, tools, false)?
            }
            r => r?,
        };
        force_tool = false;
        let Some((id, name, args)) = got else {
            // terminou sem nada visível (vazio, ou um <think> que nunca fechou): pede de novo, uma vez
            let empty = slot.lock().map_or(false, |s| super::clean(&s.raw).trim().is_empty());
            if empty && !nudged {
                nudged = true;
                slot.lock().map_err(|_| "A LLM falhou")?.raw.clear();
                if step == 0 {
                    msgs.push(json!({ "role": "user", "content": format!("Sua resposta veio vazia. Faça o que foi pedido: {question}") }));
                    continue;
                }
                msgs.push(json!({ "role": "user", "content": format!("Responda agora, em texto, com o que você já tem: {question}") }));
                turn(&msgs, slot, None, false)?;
            } else if web && searches == 0 && !web_nudged && !empty && refused < 2 && slot.lock().is_ok_and(|s| {
                // respondeu sem buscar: negou ter internet, ou era pergunta que pede a web (fora de tarefas)
                let said = super::clean(&s.raw);
                super::nudge::denied_web(&said) || (!term && super::nudge::needs_web(question))
            }) {
                web_nudged = true;
                force_tool = true;
                limit = limit.max(step + 2);
                super::nudge::retry(&mut msgs, slot, super::nudge::WEB)?;
                continue;
            } else if !verify_nudged && !empty && refused < 2 && slot.lock().is_ok_and(|s| {
                // "está rodando" sem ferramenta nenhuma, ou "testei" sem nenhum teste de verdade (curl, requisição)
                let said = super::clean(&s.raw);
                (step == 0 && super::nudge::checked(&said)) || (!probed && super::nudge::tested(&said))
            }) {
                verify_nudged = true; // disse "testei", "está rodando" sem ter chamado nenhuma ferramenta
                force_tool = true;
                limit = limit.max(step + 3);
                super::nudge::retry(&mut msgs, slot, super::nudge::VERIFY)?;
                continue;
            } else if term && !wrote && made_nudged < 2 && !empty && refused < 2 && super::nudge::makes(question) {
                made_nudged += 1; // pediu para criar/mudar e ele só olhou (ou repetiu a resposta anterior)
                force_tool = true;
                limit = limit.max(step + 4);
                let warn = if made_nudged == 1 { super::nudge::MADE.to_string() } else { super::nudge::made_again(question) };
                super::nudge::retry(&mut msgs, slot, &warn)?;
                continue;
            } else if stop_asked && !stop_called && !stop_nudged && !empty && refused < 2 {
                stop_nudged = true; // pediu para parar um servidor e ele só olhou (ou disse "vou parar")
                force_tool = true;
                limit = limit.max(step + 2);
                super::nudge::retry(&mut msgs, slot, super::nudge::STOP)?;
                continue;
            } else if !acted && !claim_nudged && !empty && super::http::mentioned(question) && slot.lock().is_ok_and(|s| super::nudge::claims(&super::clean(&s.raw))) {
                claim_nudged = true; // disse que criou/alterou na API sem ter feito a requisição
                limit = limit.max(step + 2);
                super::nudge::retry(&mut msgs, slot, super::nudge::CLAIMED)?;
                continue;
            } else if last_bad && !warned && term && !empty {
                warned = true; // ia dizer "pronto" logo depois de uma falha: uma chance de refazer ou de admitir
                super::nudge::retry(&mut msgs, slot, super::nudge::FAILED)?;
                continue;
            } else if let Some(w) = (term && !promised).then(|| slot.lock().ok().and_then(|s| super::nudge::why(&super::clean(&s.raw), acted))).flatten() {
                promised = true; // "vou abrir..." sem abrir, ou passos para o usuário fazer: uma chance de ele mesmo fazer
                force_tool = true; // exige chamada real de ferramenta nesta tentativa
                limit = limit.max(step + 3); // se os passos tinham acabado, ganha mais 3 para fazer
                super::nudge::retry(&mut msgs, slot, w)?;
                continue;
            }
            return Ok(());
        };
        let v: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
        if name == CUT {
            refused += 1; // dois cortes seguidos: as ferramentas saem e ele responde em texto
        }
        let key = format!("{name} {}", args.split_whitespace().collect::<String>());
        let result = if let Some(r) = super::nudge::again(&name, &args, &mut seen) {
            r
        } else if blocked.contains(&key) {
            refused += 1; // a mesma chamada que já foi recusada: com 2, as ferramentas saem e ele responde
            format!("NÃO REPETIDO: essa mesma chamada ({name}) já foi recusada acima e seria recusada de novo. Faça OUTRA \
                coisa (leia o motivo da recusa e siga a sugestão dela) ou responda ao usuário o que aconteceu.")
        } else if name == DUMP {
            refused += 1;
            "NÃO GRAVADO: você começou a escrever um arquivo inteiro como código no TEXTO da resposta, e isso não cria \
             nada (cortei para não perder tempo). Grave o arquivo com a ferramenta escrever_arquivo (caminho completo e o \
             conteúdo inteiro), um arquivo por chamada, e só depois responda em texto curto.".to_string()
        } else if name == CUT {
            "SUA CHAMADA FOI CORTADA no limite de tamanho e NADA foi feito. Divida em partes menores: um arquivo \
             mais curto, ou crie o essencial e complete depois com editar_arquivo.".to_string()
        } else if let Some(lib) = (matches!(name.as_str(), "terminal" | "escrever_arquivo" | "editar_arquivo" | "iniciar_servidor")
            && !super::nudge::wants_db(&known(&msgs, built, question))).then(|| {
                let body = ["comando", "conteudo", "trecho_novo"].iter().filter_map(|k| v[*k].as_str()).collect::<Vec<_>>().join("\n");
                super::nudge::uses_db(&body)
            }).flatten() {
            super::note(slot, format!("não usou banco ({lib})"));
            super::nudge::NO_DB.to_string()
        } else if name == "terminal" {
            shell::run(v["comando"].as_str().unwrap_or(""), slot)
        } else if name == "escrever_arquivo" {
            let path = v["caminho"].as_str().unwrap_or("").trim().to_string();
            let n = saves.entry(path.clone()).or_default();
            *n += 1;
            let full = files::resolve(&path);
            let meta = std::fs::metadata(&full).ok().filter(|m| m.is_file() && m.len() > 0);
            let before = meta.and_then(|m| m.modified().ok()).is_some_and(|t| t < started);
            if before {
                *n -= 1;
                format!("NÃO GRAVADO: {path} já existia antes desta tarefa. Não reescreva arquivos existentes: leia com \
                         ler_arquivo e mude só o trecho necessário com editar_arquivo.")
            } else if *n > 2 && full.exists() {
                refused += 1;
                format!("NÃO GRAVADO: você já gravou {path} {} vezes nesta tarefa. Pare de regravar: os arquivos estão \
                         prontos. Responda agora ao usuário, em texto, com o que foi criado e como executar.", *n - 1)
            } else {
                files::write(&path, v["conteudo"].as_str().unwrap_or(""), slot)
            }
        } else if name == "requests_http" {
            super::http::call(&v, slot, &known(&msgs, built, question))
        } else if name == "servers_live" {
            super::live::call(&v, slot)
        } else if let Some(r) = super::project::call(&name, &v, slot).or_else(|| super::servers::call(&name, &v, slot)) {
            r
        } else if name == "apagar" {
            files::trash(v["caminho"].as_str().unwrap_or(""), slot)
        } else if name == "mostrar_navegador" {
            let on = v["mostrar"] != false;
            super::note(slot, if on { "mostrando o navegador".into() } else { "escondendo o navegador".into() });
            browser::show(on).unwrap_or_else(|e| format!("Não consegui: {e}"))
        } else if name == "clicar" || name == "digitar" {
            browse(&name, &v, slot)
        } else if searches >= MAX_TOOLS {
            "Limite de buscas desta pergunta atingido: responda com o que já tem.".to_string()
        } else {
            searches += 1;
            web::run(&name, &args, question, slot)
        };
        let full = files::resolve(v["caminho"].as_str().unwrap_or("").trim());
        let result = if (name == "escrever_arquivo" || name == "editar_arquivo") && !result.starts_with("N") {
            result + &super::jsx::check(&full) + &super::api::check(&full) + &super::live::stale_hint(&full) + &super::jsx::build(&full) + &super::style::check(&full) + &super::style::audit(&full)
        } else if name == "ler_arquivo" && !result.starts_with("O usuário") {
            result + &super::style::audit(&full) // fatos do HTML: ele não pode dizer que já está semântico
        } else {
            result
        };
        if result.starts_with("NÃO EXECUTADO") || result.starts_with("O usuário RECUSOU") {
            blocked.push(key);
        }
        last_bad = name == CUT || super::nudge::bad(&name, &result);
        acted |= super::nudge::acted(&name, &result);
        let saved = matches!(name.as_str(), "escrever_arquivo" | "editar_arquivo") && super::nudge::acted(&name, &result);
        if saved {
            super::scope::touched(&full);
            last_write = Some(step);
        }
        wrote |= saved;
        stop_called |= name == "parar_servidor";
        probed |= name == "requests_http" || (name == "terminal" && ["curl", "wget", "http"].iter().any(|w| args.contains(w)));
        if result.starts_with("NÃO ") || name == CUT {
            // a recusa aparece para quem acompanha (no CLI, no stderr), não só para o modelo
            let why: String = result.chars().take(90).collect();
            super::note(slot, format!("falhou: {why}"));
        }
        super::work::result(slot, &name, &result);
        super::trace(&format!("--> {name} {}\n<-- {}", args.chars().take(4000).collect::<String>(), result.chars().take(3000).collect::<String>()));
        let call = json!({ "id": id, "type": "function", "function": { "name": name, "arguments": args } });
        msgs.push(json!({ "role": "assistant", "content": "", "tool_calls": [call] }));
        msgs.push(json!({ "role": "tool", "tool_call_id": id, "content": result }));
        super::context::lighten(&mut msgs, &base, &mut written);
    }
    // os passos acabaram logo depois de uma ferramenta: sem esta volta, a resposta fica vazia
    if slot.lock().is_ok_and(|s| super::clean(&s.raw).trim().is_empty()) {
        msgs.push(json!({ "role": "user", "content": format!("Os passos acabaram. Responda agora ao usuário, em texto e \
            sem chamar ferramentas: o que você fez, o que funcionou e o que faltou (com o erro, se houve). Pedido: {question}") }));
        turn(&msgs, slot, None, false)?;
    }
    Ok(())
}

/// Terminou sem texto nenhum (passos acabaram, volta vazia): um resumo do que foi feito, a
/// partir das notas, para o usuário não ficar sem resposta.
pub fn fallback(slot: &Slot) {
    if let Ok(mut s) = slot.lock() {
        if super::clean(&s.raw).trim().is_empty() {
            // nem assim veio texto: um resumo do que foi feito, para o usuário não ficar sem resposta
            super::trace(&format!("(volta final vazia; o modelo escreveu: {:?})", s.raw.chars().take(400).collect::<String>()));
            let did: Vec<&str> = s.notes.iter().map(String::as_str)
                .filter(|n| ["escreveu:", "editou:", "servidor:", "executando:", "abrindo no seu navegador:", "já rodando:"].iter().any(|p| n.starts_with(p)))
                .filter(|n| !n.strip_prefix("executando:").is_some_and(|c| looked(c))) // só olhou: não é o que ele fez
                .collect();
            s.raw = if did.is_empty() {
                "Os passos desta tarefa acabaram antes de eu terminar, e não cheguei a mudar nada. Peça de novo, se quiser, que eu continuo.".into()
            } else {
                format!("Os passos desta tarefa acabaram antes de eu terminar. O que fiz:\n- {}\nPeça para eu continuar de onde parei.", did.join("\n- "))
            };
        }
    }
}

/// Um comando que só lê (cat, ls, grep, curl GET...): não mudou nada.
fn looked(cmd: &str) -> bool {
    let c = cmd.trim();
    let first = c.split_whitespace().next().unwrap_or("");
    let reads = ["cat", "ls", "grep", "find", "head", "tail", "pwd", "ps", "ss", "lsof", "netstat", "tree", "wc", "node", "which"];
    (reads.contains(&first) && !c.contains('>') && (first != "node" || c.contains("--check")))
        || (c.starts_with("sed -n")) || (first == "curl" && !c.contains("-X") && !c.contains(" -d"))
}

/// O que o usuário disse (a pergunta e as anteriores) e o que as ferramentas devolveram:
/// só daí podem sair os valores de uma requisição que muda dados.
fn known(msgs: &[Value], built: usize, question: &str) -> String {
    let mut out = question.to_string();
    for (i, m) in msgs.iter().enumerate() {
        let user_before = m["role"] == "user" && i < built;
        if user_before || m["role"] == "tool" {
            out.push('\n');
            out.push_str(m["content"].as_str().unwrap_or(""));
        }
    }
    out
}

/// Clicar e digitar no navegador, com a aprovação do usuário (como o terminal).
fn browse(name: &str, v: &Value, slot: &Slot) -> String {
    let arg = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let what = if name == "clicar" {
        format!("clicar em \"{}\" no navegador", arg("texto"))
    } else {
        let enter = if v["enviar"] == true { " e apertar Enter" } else { "" };
        format!("digitar \"{}\" no campo \"{}\" do navegador{enter}", arg("texto"), arg("campo"))
    };
    if shell::mode() == shell::Mode::Ask && !shell::approved(&what, slot) {
        super::note(slot, format!("recusado: {what}"));
        return format!("O usuário RECUSOU: {what}. Não tente de novo; pergunte o que ele prefere.");
    }
    super::note(slot, what);
    let r = if name == "clicar" { browser::click(&arg("texto")) } else { browser::type_in(&arg("campo"), &arg("texto"), v["enviar"] == true) };
    r.unwrap_or_else(|e| format!("Não consegui: {e}"))
}

/// Uma volta com o modelo: publica o texto e devolve a chamada, se houver
/// (aí o texto dessa volta, como "vou pesquisar", sai da tela).
fn turn(msgs: &[Value], slot: &Slot, tools: Option<Value>, force_tool: bool) -> Result<Option<Call>, String> {
    let offered = tools.is_some();
    // as ferramentas também entram no prompt (~6000 letras no modo tarefa)
    let chars: usize = msgs.iter().map(|m| m.to_string().len()).sum::<usize>() + tools.as_ref().map_or(0, |t| t.to_string().len());
    // código e JSON gastam mais tokens por letra: a conta da saída é conservadora (2,5 letras/token)
    let max = prompt::ctx().saturating_sub(chars * 2 / 5 + 160).clamp(256, max_tokens());
    if std::env::var_os("O_POLIGONO_DEBUG").is_some() {
        eprintln!("[histórico: {} mensagens, ~{} tokens; saída até {max}]", msgs.len(), chars / prompt::CHARS_PER_TOKEN);
    }
    let mut body = json!({
        "messages": msgs,
        "max_tokens": max,
        "temperature": if offered { 0.3 } else { 0.7 },
        "repeat_penalty": 1.08,
        "stream": true,
    });
    // o Granite 4.2 raciocina antes de responder: desligado, responde bem mais rápido
    body["chat_template_kwargs"] = json!({ "enable_thinking": false });
    if let Some(t) = tools.filter(|t| t.as_array().is_some_and(|a| !a.is_empty())) {
        body["tools"] = t;
        if force_tool {
            body["tool_choice"] = json!("required");
        }
    }
    let start = slot.lock().map_err(|_| "A LLM falhou")?.raw.len();
    let mut events = Events::default();
    let mut dumped = false; // numa tarefa, despejou um arquivo inteiro como código no texto
    stream(&body.to_string(), &mut events, |piece, ev| {
        let Ok(mut st) = slot.lock() else { return false };
        st.raw.push_str(piece);
        if offered && st.work && ev.name.is_empty() && piece.contains('\n') && code_dump(&st.raw[start..]) {
            dumped = true; // para já: a 5 tokens/s, um arquivo no texto custa minutos e não grava nada
            return false;
        }
        if st.work && !ev.name.is_empty() {
            super::work::live(&mut st, &ev.name, &ev.args); // o arquivo aparece enquanto é escrito
        } else if st.work && !piece.trim().is_empty() {
            super::work::answering(&mut st);
        }
        !st.cancel // fechar a conexão faz o servidor parar de gerar
    })?;
    if events.name.is_empty() {
        // às vezes a chamada sai como texto (<tool_call>{...}</tool_call>): vira chamada de verdade
        let raw = slot.lock().map_err(|_| "A LLM falhou")?.raw[start..].to_string();
        let Some((name, args)) = as_text(&raw).filter(|_| offered) else { return Ok(None) };
        (events.name, events.args) = (name, args);
    }
    if dumped {
        slot.lock().map_err(|_| "A LLM falhou")?.raw.truncate(start);
        return Ok(Some(("call_codigo".into(), DUMP.into(), "{}".into())));
    }
    slot.lock().map_err(|_| "A LLM falhou")?.raw.truncate(start);
    if events.reason == "length" {
        // a chamada foi cortada no limite de tamanho: não executa nada pela metade
        return Ok(Some((events.id, CUT.into(), "{}".into())));
    }
    Ok(Some((events.id, events.name, events.args)))
}

/// POST no servidor e entrega cada pedaço de texto a `f` (que devolve se continua).
fn stream(body: &str, events: &mut Events, mut f: impl FnMut(&str, &Events) -> bool) -> Result<(), String> {
    let addr = std::env::var("O_POLIGONO_LLM").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let mut s = TcpStream::connect(&addr).map_err(|_| "LLM desligada".to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(180))).ok();
    write!(
        s,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|_| "LLM desligada".to_string())?;

    let cut = |_| "LLM cortou a resposta".to_string();
    let mut r = BufReader::new(s);
    let mut line = String::new();
    r.read_line(&mut line).map_err(|_| "LLM sem resposta".to_string())?;
    match line.split_whitespace().nth(1).unwrap_or("") {
        "200" => {}
        "503" => return Err("LLM carregando, tente de novo".into()),
        other => return Err(format!("LLM erro {other}")),
    }
    let mut chunked = false;
    loop {
        line.clear();
        if r.read_line(&mut line).map_err(cut)? == 0 || line.trim().is_empty() {
            break;
        }
        chunked |= line.to_ascii_lowercase().starts_with("transfer-encoding: chunked");
    }

    let mut buf = vec![0u8; 4096];
    loop {
        let n = if chunked {
            line.clear();
            r.read_line(&mut line).map_err(cut)?;
            let n = usize::from_str_radix(line.trim(), 16).unwrap_or(0);
            if n == 0 {
                break;
            }
            if buf.len() < n {
                buf.resize(n, 0);
            }
            r.read_exact(&mut buf[..n]).map_err(cut)?;
            line.clear();
            r.read_line(&mut line).ok(); // \r\n depois do pedaço
            n
        } else {
            match r.read(&mut buf).map_err(cut)? {
                0 => break,
                n => n,
            }
        };
        let piece = events.feed(&buf[..n]);
        if !f(&piece, events) || events.finished {
            break;
        }
    }
    Ok(())
}

/// Lê os eventos "data: {...}" do streaming: junta os pedaços de texto e os
/// da chamada de ferramenta (nome e argumentos chegam aos poucos).
#[derive(Default)]
struct Events {
    pending: Vec<u8>,
    finished: bool,
    reason: String, // finish_reason: "length" = cortado no limite
    id: String,
    name: String,
    args: String,
}

impl Events {
    fn feed(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut out = String::new();
        while let Some(i) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                self.finished = true;
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                if let Some(r) = v["choices"][0]["finish_reason"].as_str() {
                    self.reason = r.to_string();
                }
                let delta = &v["choices"][0]["delta"];
                if let Some(t) = delta["content"].as_str() {
                    out.push_str(t);
                }
                // só a primeira chamada (índice 0) é usada
                let call = &delta["tool_calls"][0];
                if call["index"].as_u64().unwrap_or(0) == 0 {
                    self.id.push_str(call["id"].as_str().unwrap_or(""));
                    self.name.push_str(call["function"]["name"].as_str().unwrap_or(""));
                    self.args.push_str(call["function"]["arguments"].as_str().unwrap_or(""));
                }
            }
        }
        out
    }
}

/// Ferramentas conhecidas (para só interpretar JSON solto quando for uma chamada real).
const TOOL_NAMES: &[&str] = &[
    "terminal", "escrever_arquivo", "editar_arquivo", "ler_arquivo", "procurar", "estrutura",
    "apagar", "iniciar_servidor", "parar_servidor", "abrir_no_navegador", "buscar", "abrir",
    "mostrar_navegador", "clicar", "digitar", "requests_http", "servers_live",
];

fn extract_call(v: &Value) -> Option<(String, String)> {
    let name = v["name"].as_str().filter(|n| TOOL_NAMES.contains(n))?.to_string();
    let args = v.get("arguments")?;
    let args_s = match args {
        Value::String(s) => s.clone(),
        Value::Object(_) => args.to_string(),
        _ => return None,
    };
    Some((name, args_s))
}

/// Uma chamada de ferramenta escrita como texto:
/// 1) `<tool_call>{"name":…,"arguments":{…}}</tool_call>`
/// 2) bloco markdown ` ```json { "name": …, "arguments": {…} } ``` `
/// 3) JSON puro `{ "name": …, "arguments": {…} }` (comum em modelos menos treinados em ferramentas).
fn as_text(raw: &str) -> Option<(String, String)> {
    if let Some((_, after)) = raw.split_once("<tool_call>") {
        let body = after.split_once("</tool_call>").map_or(after, |b| b.0);
        if let Ok(v) = serde_json::from_str::<Value>(body.trim()) {
            if let Some(call) = extract_call(&v) {
                return Some(call);
            }
        }
    }
    // Tenta localizar o primeiro objeto JSON completo que seja uma chamada válida de ferramenta.
    for (i, ch) in raw.char_indices() {
        if ch != '{' {
            continue;
        }
        let slice = &raw[i..];
        if !slice.contains("\"name\"") || !slice.contains("\"arguments\"") {
            break;
        }
        let mut de = serde_json::Deserializer::from_str(slice).into_iter::<Value>();
        if let Some(Ok(v)) = de.next() {
            if let Some(call) = extract_call(&v) {
                return Some(call);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::as_text;

    #[test]
    fn extrai_tool_call_em_xml_ou_json_solto() {
        let xml = r#"<tool_call>{"name":"escrever_arquivo","arguments":{"caminho":"a.html","conteudo":"<h1>oi</h1>"}}</tool_call>"#;
        let (n, a) = as_text(xml).unwrap();
        assert_eq!(n, "escrever_arquivo");
        assert!(a.contains("a.html"));

        let bare = r#"
{
  "name": "escrever_arquivo",
  "arguments": {
    "caminho": "/home/arruda/Área de trabalho/perfumes_site/styles.css",
    "conteudo": "body { margin: 0; }"
  }
}"#;
        let (n, a) = as_text(bare).unwrap();
        assert_eq!(n, "escrever_arquivo");
        assert!(a.contains("perfumes_site/styles.css"));

        let fenced = "```json\n{\"name\":\"terminal\",\"arguments\":{\"comando\":\"ls\"}}\n```";
        assert_eq!(as_text(fenced).unwrap().0, "terminal");

        let fake = r#"{"name":"produto","arguments":{"preco":10}}"#;
        assert!(as_text(fake).is_none());
    }
}
