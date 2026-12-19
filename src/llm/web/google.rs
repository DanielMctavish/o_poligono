//! Resultados do Google por APIs oficiais (precisam de chave, em `chaves.env`
//! ou no ambiente):
//! - Serper.dev (`O_POLIGONO_SERPER_KEY`): o Google inteiro, com a caixa de
//!   resposta, o painel de conhecimento e as notícias do dia;
//! - Google Programmable Search / Custom Search JSON API
//!   (`O_POLIGONO_GOOGLE_KEY` + `O_POLIGONO_GOOGLE_CX`).
//!
//! Os operadores do Google funcionam como o usuário espera ("frase", -palavra,
//! OR, site:, intitle:, filetype:, before:/after:). Resultados em português
//! do Brasil primeiro.

use serde_json::{json, Value};

use super::{agent, get_json, Hit};
use crate::llm::text;

/// Busca no Google pela API configurada; `None` se nenhuma chave existe.
pub fn search(q: &str) -> Option<Result<Vec<Hit>, String>> {
    if let Some(key) = super::key("O_POLIGONO_SERPER_KEY") {
        return Some(serper(&key, q));
    }
    let (key, cx) = (super::key("O_POLIGONO_GOOGLE_KEY")?, super::key("O_POLIGONO_GOOGLE_CX")?);
    Some(cse(&key, &cx, q))
}

fn serper(key: &str, q: &str) -> Result<Vec<Hit>, String> {
    let body = json!({ "q": q, "gl": "br", "hl": "pt-br", "num": 10 });
    let resp = agent()
        .post("https://google.serper.dev/search")
        .set("X-API-KEY", key)
        .set("Content-Type", "application/json")
        .send_string(&body.to_string());
    let v: Value = match resp {
        Ok(r) => serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(code, _)) => return Err(format!("Serper respondeu {code} (chave inválida ou sem créditos?)")),
        Err(e) => return Err(e.to_string()),
    };
    let mut hits = Vec::new();
    // a caixa de resposta e o painel de conhecimento já são a resposta: entram primeiro, com texto
    let ab = &v["answerBox"];
    if ab.is_object() {
        let text = [&ab["answer"], &ab["snippet"]].iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" — ");
        if !text.is_empty() {
            let url = ab["link"].as_str().unwrap_or("https://www.google.com/").to_string();
            let title = format!("Resposta do Google: {}", ab["title"].as_str().unwrap_or(q));
            hits.push(Hit { title, url, snippet: text.chars().take(200).collect(), body: Some(text) });
        }
    }
    let kg = &v["knowledgeGraph"];
    if kg.is_object() {
        let mut text = format!("{} ({})", kg["title"].as_str().unwrap_or(""), kg["type"].as_str().unwrap_or(""));
        if let Some(d) = kg["description"].as_str() {
            text.push_str(&format!(": {d}"));
        }
        for (k, val) in kg["attributes"].as_object().into_iter().flatten() {
            text.push_str(&format!("\n{k}: {}", val.as_str().unwrap_or("")));
        }
        let url = kg["descriptionLink"].as_str().or(kg["website"].as_str()).unwrap_or("https://www.google.com/").to_string();
        hits.push(Hit { title: format!("Painel do Google: {}", kg["title"].as_str().unwrap_or(q)), url, snippet: text.chars().take(200).collect(), body: Some(text) });
    }
    for r in v["organic"].as_array().into_iter().flatten().take(8) {
        let (Some(title), Some(url)) = (r["title"].as_str(), r["link"].as_str()) else { continue };
        let date = r["date"].as_str().map(|d| format!(" ({d})")).unwrap_or_default();
        let snippet = format!("{}{date}", r["snippet"].as_str().unwrap_or(""));
        hits.push(Hit { title: title.to_string(), url: url.to_string(), snippet, body: None });
    }
    for r in v["topStories"].as_array().into_iter().flatten().take(3) {
        let (Some(title), Some(url)) = (r["title"].as_str(), r["link"].as_str()) else { continue };
        let snippet = format!("notícia: {} {}", r["source"].as_str().unwrap_or(""), r["date"].as_str().unwrap_or(""));
        hits.push(Hit { title: title.to_string(), url: url.to_string(), snippet, body: None });
    }
    Ok(hits)
}

fn cse(key: &str, cx: &str, q: &str) -> Result<Vec<Hit>, String> {
    let v = get_json(
        agent().get("https://www.googleapis.com/customsearch/v1").query("key", key).query("cx", cx).query("q", q)
            .query("num", "10").query("hl", "pt-BR").query("gl", "br"),
    )
    .map_err(|e| format!("Google Custom Search: {e}"))?;
    Ok(v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(Hit {
                title: r["title"].as_str()?.to_string(),
                url: r["link"].as_str()?.to_string(),
                snippet: text::html_text(r["snippet"].as_str().unwrap_or("")).trim().to_string(),
                body: None,
            })
        })
        .collect())
}
