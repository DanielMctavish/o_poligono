//! Acesso real à internet: as ferramentas `buscar(consulta)` e `abrir(url)`.
//!
//! Fontes de busca, da preferida para a de reserva:
//! - SearXNG próprio (`O_POLIGONO_SEARXNG=http://localhost:8888`): metabusca na web toda;
//! - Brave Search API (`O_POLIGONO_BRAVE_KEY=...`): web toda, aceita os operadores;
//! - sem chave: endoflife.date, DuckDuckGo Instant Answer, Wikipedia (pt e en)
//!   e Hacker News, juntos (ver `free`): sempre disponível.
//!
//! As páginas dos melhores resultados são baixadas em paralelo, viram texto,
//! são divididas em trechos e ranqueadas por BM25 contra a consulta e a
//! pergunta; só os melhores trechos voltam para o modelo (cabem no contexto).

use std::thread;
use std::time::Duration;

use serde_json::Value;

mod facts;
mod free;

use super::text::{self, Query};
use super::{note, Slot};

const UA: &str = "OPoligono/0.1 (assistente de terminal, uso pessoal)";
const FETCH: usize = 4; // páginas baixadas por busca (fora as que já vêm com texto)
const HITS: usize = 9; // resultados listados
const PAGE_MAX: u64 = 2_000_000; // bytes lidos de cada página
const PASSAGE: usize = 700; // letras por trecho
const BUDGET: usize = 6000; // letras de resultado devolvidas ao modelo
const PER_PAGE: usize = 3; // trechos por página, no máximo (variedade de fontes)

pub(super) struct Hit {
    title: String,
    url: String,
    snippet: String,
    body: Option<String>, // texto já pronto (Wikipedia)
}

pub(super) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).user_agent(UA).build()
}

/// Executa a ferramenta `name` com os argumentos (JSON) e devolve o texto para o modelo.
pub fn run(name: &str, args: &str, question: &str, slot: &Slot) -> String {
    let out = call(name, args, question, slot);
    if std::env::var_os("O_POLIGONO_DEBUG").is_some() {
        eprintln!("[{name} {args}]\n{out}\n[fim]");
    }
    out
}

fn call(name: &str, args: &str, question: &str, slot: &Slot) -> String {
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let arg = |k: &str| args[k].as_str().unwrap_or("").trim().to_string();
    match name {
        "buscar" => {
            let q = arg("consulta");
            note(slot, format!("buscando: {q}"));
            search(&q, question)
        }
        "abrir" => {
            let url = arg("url");
            note(slot, format!("abrindo: {url}"));
            open(&url, question)
        }
        other => format!("Ferramenta desconhecida: {other}. Use buscar ou abrir."),
    }
}

fn search(q: &str, question: &str) -> String {
    let query = Query::parse(q);
    let hits = match providers(q, &query, question) {
        Ok(mut h) if !h.is_empty() => {
            h.truncate(HITS);
            h
        }
        Ok(_) => return format!("RESULTADOS para \"{q}\": nada encontrado. Tente menos palavras ou sem aspas, ou abra direto a página oficial do assunto; se não achar, diga que não encontrou. Não invente."),
        Err(e) => return format!("RESULTADOS para \"{q}\": nada encontrado (uma das fontes falhou: {e}). Tente outras palavras, ou abra direto a página oficial do assunto; se não achar, diga que não encontrou. Não invente."),
    };
    let agent = &agent();
    // as páginas dos primeiros resultados sem texto, todas ao mesmo tempo
    let mut fetch = FETCH;
    let want: Vec<bool> = hits.iter().map(|h| h.body.is_none() && fetch > 0 && { fetch -= 1; true }).collect();
    let bodies: Vec<Option<String>> = thread::scope(|s| {
        let jobs: Vec<_> = hits
            .iter()
            .zip(&want)
            .map(|(h, &w)| s.spawn(move || h.body.clone().or_else(|| if w { fetch_text(agent, &h.url).ok() } else { None })))
            .collect();
        jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
    });
    let mut terms = query.terms.clone();
    terms.extend(text::tokens(question));
    let mut docs: Vec<(usize, String)> = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        if let Some(b) = body {
            docs.extend(text::passages(b, PASSAGE).into_iter().map(|p| (i, p)));
        }
    }
    let mut out = format!("RESULTADOS DA BUSCA \"{q}\":\n");
    for (i, h) in hits.iter().enumerate() {
        out.push_str(&format!("[{}] {} — {}\n", i + 1, h.title, h.url));
        if !h.snippet.is_empty() {
            out.push_str(&format!("    {}\n", h.snippet));
        }
    }
    out.push_str("\nTRECHOS MAIS RELEVANTES:\n");
    let texts: Vec<String> = docs.iter().map(|d| d.1.clone()).collect();
    let mut per = vec![0; hits.len()];
    for (k, _) in text::rank(&terms, &query.phrases, &query.exclude, &texts) {
        let (i, ref p) = docs[k];
        if per[i] >= PER_PAGE || out.len() + p.len() > BUDGET {
            continue;
        }
        per[i] += 1;
        out.push_str(&format!("[{}] {}\n", i + 1, p));
    }
    out.push_str(&sources(hits.iter().map(|h| h.url.as_str())));
    out
}

/// Os domínios que podem ser citados (o modelo só cita o que recebeu).
fn sources<'a>(urls: impl Iterator<Item = &'a str>) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for u in urls {
        let d = u.split("://").nth(1).unwrap_or(u).split('/').next().unwrap_or("");
        let d = d.strip_prefix("www.").unwrap_or(d);
        if !d.is_empty() && !seen.contains(&d) {
            seen.push(d);
        }
    }
    format!("\nCite só estes domínios, os que de fato usou: {}\n", seen.join(", "))
}

fn open(url: &str, question: &str) -> String {
    let body = match fetch_text(&agent(), url) {
        Ok(b) => b,
        Err(e) => return format!("Não consegui abrir {url}: {e}"),
    };
    let docs = text::passages(&body, PASSAGE);
    let mut out = format!("PÁGINA {url}:\n");
    let ranked = text::rank(&text::tokens(question), &[], &[], &docs);
    if ranked.is_empty() {
        // nada casou com a pergunta: entrega o começo da página
        for p in &docs {
            if out.len() + p.len() > BUDGET {
                break;
            }
            out.push_str(p);
            out.push('\n');
        }
        return out;
    }
    let mut picked: Vec<usize> = Vec::new();
    let mut used = out.len();
    for (k, _) in ranked {
        if used + docs[k].len() <= BUDGET {
            used += docs[k].len();
            picked.push(k);
        }
    }
    picked.sort_unstable(); // na ordem da página, para fazer sentido
    for k in picked {
        out.push_str(&docs[k]);
        out.push('\n');
    }
    out.push_str(&sources(std::iter::once(url)));
    out
}

/// Baixa a página e devolve só o texto (HTML vira texto; outros tipos, recusa).
fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("endereço precisa começar com http:// ou https://".into());
    }
    let resp = agent.get(url).call().map_err(|e| why(&e))?;
    let kind = resp.content_type().to_string();
    if !(kind.contains("html") || kind.starts_with("text/") || kind.contains("json")) {
        return Err(format!("tipo {kind} não é texto"));
    }
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), PAGE_MAX), &mut raw).map_err(|e| e.to_string())?;
    let body = String::from_utf8_lossy(&raw);
    Ok(if kind.contains("html") { text::html_text(&body) } else { body.into_owned() })
}

/// O motivo de uma falha de rede, sem a URL inteira (que esconde o código).
fn why(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, r) => {
            let host = r.get_url().split('/').nth(2).unwrap_or("").to_string();
            format!("{host} respondeu {code}{}", if *code == 429 { " (limite de requisições)" } else { "" })
        }
        ureq::Error::Transport(t) => short(&t.to_string()),
    }
}

fn short(e: &str) -> String {
    e.chars().take(120).collect()
}

fn providers(q: &str, query: &Query, question: &str) -> Result<Vec<Hit>, String> {
    if let Ok(base) = std::env::var("O_POLIGONO_SEARXNG") {
        return searxng(&base, q);
    }
    if let Ok(key) = std::env::var("O_POLIGONO_BRAVE_KEY") {
        return brave(&key, q);
    }
    free::search(query, question)
}

pub(super) fn get_json(req: ureq::Request) -> Result<Value, String> {
    let resp = match req.clone().call() {
        // limite de requisições ou instabilidade: espera um pouco e tenta de novo, uma vez
        Err(ureq::Error::Status(429 | 502 | 503, _)) => {
            thread::sleep(Duration::from_millis(1200));
            req.call()
        }
        r => r,
    };
    let resp = resp.map_err(|e| why(&e))?;
    serde_json::from_str(&resp.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn searxng(base: &str, q: &str) -> Result<Vec<Hit>, String> {
    let url = format!("{}/search", base.trim_end_matches('/'));
    let v = get_json(agent().get(&url).query("q", q).query("format", "json"))?;
    Ok(list(&v["results"], "url", "title", "content"))
}

fn brave(key: &str, q: &str) -> Result<Vec<Hit>, String> {
    let req = agent()
        .get("https://api.search.brave.com/res/v1/web/search")
        .query("q", q)
        .query("count", "8")
        .set("Accept", "application/json")
        .set("X-Subscription-Token", key);
    let v = get_json(req)?;
    Ok(list(&v["web"]["results"], "url", "title", "description"))
}

fn list(arr: &Value, url: &str, title: &str, snippet: &str) -> Vec<Hit> {
    arr.as_array()
        .map(|a| {
            a.iter()
                .take(8)
                .filter_map(|r| {
                    Some(Hit {
                        title: r[title].as_str()?.to_string(),
                        url: r[url].as_str()?.to_string(),
                        snippet: text::html_text(r[snippet].as_str().unwrap_or("")).trim().to_string(),
                        body: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}
