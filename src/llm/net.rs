//! Conversa com o llama-server (HTTP local, streaming SSE) e o ciclo das
//! ferramentas nativas do Qwen3 (`buscar` e `abrir`): quando o modelo chama
//! uma, a busca roda, o resultado volta como mensagem `tool` e ele continua.
//! Só o texto da resposta aparece na tela; as chamadas nunca.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{json, Value};

use super::{prompt, shell, web, Slot};

/// Até 3000 tokens de saída: mais de 1500 palavras em português.
const MAX_TOKENS: usize = 3000;
/// Buscas/páginas por pergunta, no máximo.
const MAX_TOOLS: usize = 3;
/// Voltas com ferramentas por pergunta (o terminal pode precisar de vários passos).
const MAX_STEPS: usize = 8;

/// Uma chamada de ferramenta: (id, nome, argumentos em JSON).
type Call = (String, String, String);

/// As ferramentas, no formato de funções da API (o Qwen3 foi treinado nisso).
fn tools(web: bool, term: bool) -> Value {
    let mut all = Vec::new();
    if web {
        all.extend(web_tools().as_array().cloned().unwrap_or_default());
    }
    if term {
        all.push(json!({ "type": "function", "function": {
            "name": "terminal",
            "description": "Executa um comando no terminal do sistema do usuário (macOS, zsh) e devolve a saída, \
                os erros e o código de saída. O usuário aprova cada comando antes. `cd` vale para os comandos \
                seguintes. Não use programas interativos (vim, top, less) nem que nunca terminam; limite de 60 s.",
            "parameters": { "type": "object", "required": ["comando"],
                "properties": { "comando": { "type": "string", "description": "a linha de comando, ex.: ls -la ~/Desktop" } } } } }));
    }
    Value::Array(all)
}

fn web_tools() -> Value {
    json!([
        { "type": "function", "function": {
            "name": "buscar",
            "description": "Busca na internet e devolve os resultados e os trechos mais relevantes das páginas. Use poucas palavras-chave, em inglês para tecnologia (ex.: rust latest version). \
                Aceita operadores: \"frase exata\", -excluir, A OR B, site:dominio.com, intitle:palavra.",
            "parameters": { "type": "object", "required": ["consulta"],
                "properties": { "consulta": { "type": "string", "description": "poucas palavras-chave, com operadores se ajudar" } } } } },
        { "type": "function", "function": {
            "name": "abrir",
            "description": "Abre uma página da internet pelo endereço e devolve o texto dela mais ligado à pergunta.",
            "parameters": { "type": "object", "required": ["url"],
                "properties": { "url": { "type": "string", "description": "endereço completo, com https://" } } } } }
    ])
}

/// Responde `question` (já em `msgs`), usando a web quando o modelo pedir.
pub fn answer(mut msgs: Vec<Value>, question: &str, slot: &Slot) -> Result<(), String> {
    let web = prompt::web_enabled();
    let term = shell::mode() != shell::Mode::Off;
    let steps = if term { MAX_STEPS } else { MAX_TOOLS };
    let mut searches = 0;
    for step in 0..=steps {
        let offer = step < steps && (term || searches < MAX_TOOLS);
        let tools = tools(web && searches < MAX_TOOLS, term);
        let Some((id, name, args)) = turn(&msgs, slot, offer.then_some(tools))? else { return Ok(()) };
        let result = if name == "terminal" {
            let v: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            shell::run(v["comando"].as_str().unwrap_or(""), slot)
        } else if searches >= MAX_TOOLS {
            "Limite de buscas desta pergunta atingido: responda com o que já tem.".to_string()
        } else {
            searches += 1;
            web::run(&name, &args, question, slot)
        };
        let call = json!({ "id": id, "type": "function", "function": { "name": name, "arguments": args } });
        msgs.push(json!({ "role": "assistant", "content": "", "tool_calls": [call] }));
        msgs.push(json!({ "role": "tool", "tool_call_id": id, "content": result }));
    }
    Ok(())
}

/// Uma volta com o modelo: publica o texto e devolve a chamada, se houver
/// (aí o texto dessa volta, como "vou pesquisar", sai da tela).
fn turn(msgs: &[Value], slot: &Slot, tools: Option<Value>) -> Result<Option<Call>, String> {
    let chars: usize = msgs.iter().map(|m| m.to_string().len()).sum();
    let max = prompt::CTX.saturating_sub(chars / prompt::CHARS_PER_TOKEN + 96).clamp(256, MAX_TOKENS);
    let mut body = json!({
        "messages": msgs,
        "max_tokens": max,
        "temperature": 0.7,
        "stream": true,
        "chat_template_kwargs": { "enable_thinking": false },
    });
    if let Some(t) = tools.filter(|t| t.as_array().is_some_and(|a| !a.is_empty())) {
        body["tools"] = t;
    }
    let start = slot.lock().map_err(|_| "A LLM falhou")?.raw.len();
    let mut events = Events::default();
    stream(&body.to_string(), &mut events, |piece| {
        let Ok(mut st) = slot.lock() else { return false };
        st.raw.push_str(piece);
        !st.cancel // fechar a conexão faz o servidor parar de gerar
    })?;
    if events.name.is_empty() {
        return Ok(None);
    }
    slot.lock().map_err(|_| "A LLM falhou")?.raw.truncate(start);
    Ok(Some((events.id, events.name, events.args)))
}

/// POST no servidor e entrega cada pedaço de texto a `f` (que devolve se continua).
fn stream(body: &str, events: &mut Events, mut f: impl FnMut(&str) -> bool) -> Result<(), String> {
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
        if !f(&piece) || events.finished {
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
