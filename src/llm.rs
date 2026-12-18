//! Pergunta à LLM local (servidor do llama.cpp, API compatível com OpenAI).
//! A requisição roda numa thread própria: a animação nunca trava esperando.
//! Endereço: `O_POLIGONO_LLM` (padrão 127.0.0.1:8080).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const SYSTEM: &str = "Você é O Polígono, um cubo 3D falante exibido num terminal durante uma \
apresentação. Responda sempre em português do Brasil, numa frase curta de no máximo 8 palavras, \
sem emojis, sem markdown e sem aspas.";
/// O texto vira partículas: respostas longas não cabem na tela.
const MAX_CHARS: usize = 64;

type Slot = Arc<Mutex<Option<Result<String, String>>>>;

/// A resposta chega numa caixa compartilhada (Sync: o estado vai às threads de desenho).
#[derive(Default)]
pub struct Llm {
    slot: Option<Slot>,
}

impl Llm {
    /// Há uma pergunta esperando resposta?
    pub fn busy(&self) -> bool {
        self.slot.is_some()
    }

    pub fn ask(&mut self, question: String) {
        let slot: Slot = Arc::default();
        self.slot = Some(slot.clone());
        thread::spawn(move || {
            let answer = request(&question);
            if let Ok(mut s) = slot.lock() {
                *s = Some(answer);
            }
        });
    }

    /// A resposta, se já chegou. Erros voltam como texto curto para exibir.
    pub fn poll(&mut self) -> Option<Result<String, String>> {
        let got = self.slot.as_ref()?.lock().map_or(Some(Err("A LLM falhou".into())), |mut s| s.take())?;
        self.slot = None;
        Some(got)
    }
}

fn request(question: &str) -> Result<String, String> {
    let addr = std::env::var("O_POLIGONO_LLM").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let body = serde_json::json!({
        "messages": [
            { "role": "system", "content": SYSTEM },
            { "role": "user", "content": format!("{question} /no_think") },
        ],
        "max_tokens": 96,
        "temperature": 0.7,
        "chat_template_kwargs": { "enable_thinking": false },
    })
    .to_string();

    let mut s = TcpStream::connect(&addr).map_err(|_| "LLM desligada".to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(180))).ok();
    write!(
        s,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|_| "LLM desligada".to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|_| "LLM sem resposta".to_string())?;

    let raw = String::from_utf8_lossy(&raw);
    let (head, body) = raw.split_once("\r\n\r\n").ok_or("Resposta estranha")?;
    let status = head.split_whitespace().nth(1).unwrap_or("");
    match status {
        "200" => {}
        "503" => return Err("LLM carregando, tente de novo".into()),
        other => return Err(format!("LLM erro {other}")),
    }
    let body = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        dechunk(body)
    } else {
        body.to_string()
    };
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| "Resposta estranha".to_string())?;
    let text = v["choices"][0]["message"]["content"].as_str().ok_or("Resposta vazia")?;
    Ok(clean(text))
}

/// Junta um corpo HTTP "chunked".
fn dechunk(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = s.split_once("\r\n") {
        let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if n == 0 || rest.len() < n {
            break;
        }
        out.push_str(&rest[..n]);
        s = rest[n..].trim_start_matches("\r\n");
    }
    out
}

/// Tira o "pensamento", markdown e quebras; corta em MAX_CHARS sem partir palavra.
fn clean(text: &str) -> String {
    let text = match text.find("</think>") {
        Some(i) => &text[i + "</think>".len()..],
        None => text,
    };
    let plain: String = text.chars().filter(|c| !matches!(c, '*' | '#' | '`' | '_' | '“' | '”')).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let mut out = String::new();
    for w in words {
        if out.chars().count() + w.chars().count() + 1 > MAX_CHARS {
            out.push_str("...");
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    if out.is_empty() { "...".into() } else { out }
}
