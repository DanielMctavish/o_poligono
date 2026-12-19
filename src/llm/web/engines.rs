//! Os buscadores: Google (API com chave, ou pela janela do navegador),
//! SearXNG próprio e Brave Search API, sempre depois dos dados exatos; sem
//! nenhum, as fontes públicas sem chave (`free`). E as chaves de `chaves.env`.

use std::thread;

use serde_json::Value;

use super::{agent, free, get_json, google, Hit, FETCH};
use crate::llm::text::{self, Query};

/// Com um buscador configurado (Google, Brave ou SearXNG), os resultados dele
/// vêm depois dos dados exatos; sem nenhum, as fontes públicas sem chave.
pub(super) fn providers(q: &str, query: &Query, question: &str) -> Result<Vec<Hit>, String> {
    let engine = if let Some(r) = google::search(q) {
        Some(r)
    } else if crate::llm::browser::enabled() {
        Some(browser_google(q))
    } else if let Some(base) = key("O_POLIGONO_SEARXNG") {
        Some(searxng(&base, q))
    } else {
        key("O_POLIGONO_BRAVE_KEY").map(|k| brave(&k, q))
    };
    let Some(engine) = engine else { return free::search(query, question) };
    let (exact, found) = thread::scope(|s| {
        let exact = s.spawn(|| free::exact_for(query, question));
        let found = s.spawn(|| engine);
        (exact.join().unwrap_or_default(), found.join().unwrap_or_else(|_| Err("falhou".into())))
    });
    match found {
        Ok(mut hits) => {
            let mut all = exact;
            all.append(&mut hits);
            Ok(all)
        }
        // o buscador falhou (sem créditos, fora do ar): cai nas fontes sem chave
        Err(e) if exact.is_empty() => free::search(query, question).map_err(|e2| format!("{e}; {e2}")),
        Err(_) => Ok(exact),
    }
}

/// O Google pela janela do navegador do Polígono. Se o Google pedir a
/// verificação de robô, o aviso vai no resultado (o usuário resolve na janela)
/// e a busca segue nas fontes públicas.
fn browser_google(q: &str) -> Result<Vec<Hit>, String> {
    match crate::llm::browser::google(q) {
        Ok((top, found)) => {
            let mut hits = Vec::new();
            if !top.is_empty() {
                let snippet = top.chars().take(200).collect();
                hits.push(Hit { title: "Destaque do Google".into(), url: format!("https://www.google.com/search?q={}", q.replace(' ', "+")), snippet, body: Some(top) });
            }
            // os links do Google passam por google.com/goto (o destino sai de um JavaScript):
            // os primeiros são abertos na própria janela, que já entrega o texto renderizado
            for (k, (title, url, snippet)) in found.into_iter().enumerate() {
                let opened = if k < FETCH { crate::llm::browser::visit(&url).ok() } else { None };
                hits.push(match opened {
                    Some((real, text)) if !text.trim().is_empty() => Hit { title, url: real, snippet, body: Some(text) },
                    _ => Hit { title, url: shown_url(&snippet, &url), snippet, body: None },
                });
            }
            Ok(hits)
        }
        Err(e) if e == "CAPTCHA" => {
            let warn = "O Google pediu a verificação \"não sou um robô\" . Avise o usuário: se ele quiser, pode pedir \
                        para mostrar o navegador e resolver na janela. Abaixo, resultados das fontes públicas.";
            let mut hits = vec![Hit { title: "Aviso: verificação do Google".into(), url: "https://www.google.com/".into(), snippet: warn.into(), body: Some(warn.into()) }];
            hits.extend(free::search(&Query::parse(q), q).unwrap_or_default());
            Ok(hits)
        }
        Err(e) => Err(format!("navegador: {e}")),
    }
}

/// Para os links que não foram abertos: o endereço que o Google mostra no
/// próprio resultado ("https://pt.wikipedia.org › wiki › ..."), para citar certo.
fn shown_url(snippet: &str, url: &str) -> String {
    if !url.contains("google.com/goto") && !url.contains("google.com/url?") {
        return url.to_string();
    }
    snippet
        .split_whitespace()
        .find(|w| w.starts_with("https://") || w.starts_with("http://"))
        .map(|w| w.trim_end_matches(['›', '.', ',']).to_string())
        .unwrap_or_else(|| url.to_string())
}

/// Uma chave de configuração: do ambiente ou do arquivo `chaves.env` na raiz
/// do projeto (linhas NOME=valor; fica fora do git).
pub fn key(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        return Some(v).filter(|v| !v.trim().is_empty());
    }
    let file = std::env::var("O_POLIGONO_CHAVES").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/chaves.env").into());
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().find_map(|l| {
        let l = l.trim().trim_start_matches("export ");
        let (k, v) = l.split_once('=')?;
        (k.trim() == name).then(|| v.trim().trim_matches(['"', '\'']).to_string()).filter(|v| !v.is_empty())
    })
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
