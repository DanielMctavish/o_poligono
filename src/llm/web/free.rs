//! Busca sem chave nenhuma: só APIs públicas e oficiais, juntas.
//!
//! - endoflife.date: versões e datas de suporte de centenas de produtos
//!   (linguagens, bancos, sistemas), entra primeiro se a pergunta é de versão;
//! - DuckDuckGo Instant Answer: o resumo do assunto, quando existe;
//! - Wikipedia em português e em inglês: artigos inteiros (texto puro);
//! - Hacker News (Algolia): notícias e lançamentos de tecnologia, com links;
//! - Stack Overflow (API do Stack Exchange): perguntas e respostas de programação;
//! - Wikidata: quem ocupa um cargo agora (presidente, primeiro-ministro, CEO).
//!
//! Todas rodam em paralelo; a consulta vai limpa de palavras de intenção
//! ("versão mais recente") porque essas buscas casam todas as palavras.

use std::collections::HashSet;
use std::sync::OnceLock;
use std::thread;

use serde_json::Value;

use super::{agent, facts, get_json, wikidata, Hit};
use crate::llm::text::{self, Query};

/// Palavras que dizem o que se quer saber, não sobre o quê.
const INTENT: &[&str] = &[
    "versao", "versoes", "version", "versions", "release", "releases", "lancamento", "lancada", "lancado",
    "latest", "recente", "recentes", "ultima", "ultimo", "atual", "current", "stable", "estavel", "nova",
    "novo", "new", "noticia", "noticias", "news", "hoje", "today", "agora", "suporte", "eol", "lts",
];

/// Termos de versão: com eles a endoflife.date entra.
const VERSION: &[&str] = &[
    "versao", "versoes", "version", "versions", "release", "releases", "lancamento", "lancada", "lancado",
    "latest", "stable", "estavel", "eol", "lts", "suporte", "support", "atualizar", "upgrade", "novidades",
    "changelog", "mudancas", "features", "recursos", "lancou", "saiu",
];

/// Termos de programação: com eles o Stack Overflow entra.
const TECH: &[&str] = &[
    "rust", "cargo", "crate", "python", "javascript", "typescript", "java", "golang", "kotlin", "swift", "sql",
    "erro", "error", "compilar", "compile", "borrow", "lifetime", "trait", "async", "tokio", "thread", "api",
    "codigo", "code", "funcao", "function", "struct", "enum", "macro", "vec", "string", "linux", "docker", "git",
];

/// Nomes populares que a endoflife.date escreve de outro jeito.
const ALIAS: &[(&str, &str)] = &[
    ("node", "nodejs"), ("postgres", "postgresql"), ("golang", "go"), ("macos", "macos"), ("mac", "macos"),
    ("win", "windows"), ("k8s", "kubernetes"), ("dotnet", "dotnet"), ("net", "dotnet"), ("ror", "rails"),
    ("ts", "typescript"), ("js", "nodejs"), ("py", "python"), ("ios", "ios"), ("ubuntu", "ubuntu"),
    ("java", "eclipse-temurin"), ("jdk", "eclipse-temurin"), ("openjdk", "eclipse-temurin"),
];

pub fn search(query: &Query, question: &str) -> Result<Vec<Hit>, String> {
    let asked = text::words(question);
    // o modelo costuma pôr um ano velho na consulta ("2024"): só fica se a pergunta tinha
    let words: Vec<String> = query.words.iter().filter(|t| !is_year(t) || asked.contains(t)).cloned().collect();
    let topic: Vec<String> = words.iter().filter(|t| !INTENT.contains(&t.as_str())).cloned().collect();
    let topic = if topic.is_empty() { words.clone() } else { topic };
    let mut all: Vec<String> = words.clone();
    all.extend(asked.iter().cloned());
    let wants_version = all.iter().any(|t| VERSION.contains(&t.as_str()));
    let recent = all.iter().any(|t| INTENT.contains(&t.as_str()));
    let tech = all.iter().any(|t| TECH.contains(&t.as_str()));
    let roles = wikidata::wants(&all);

    let mut q: Vec<String> = query.phrases.iter().map(|p| format!("\"{p}\"")).collect();
    q.extend(topic.iter().filter(|t| !query.phrases.iter().any(|p| p.contains(t.as_str()))).cloned());
    q.extend(query.exclude.iter().map(|x| format!("-{x}")));
    let wiki_q = {
        let mut w = q.clone();
        w.extend(query.intitle.iter().map(|x| format!("intitle:{x}")));
        w.join(" ")
    };
    let plain = q.join(" ");

    let (first, ddg, pt, en, hn, so) = thread::scope(|s| {
        let first = s.spawn(|| exact(&all, &topic, question, roles, wants_version));
        let ddg = s.spawn(|| ddg(&topic.join(" ")));
        let pt = s.spawn(|| wikipedia("pt", &wiki_q));
        let en = s.spawn(|| wikipedia("en", &wiki_q));
        let hn = s.spawn(|| if tech { hacker_news(&plain, recent) } else { Ok(Vec::new()) });
        // Stack Overflow é para problemas de código, não para "qual a versão"
        let so = s.spawn(|| if tech && !wants_version { stack_overflow(&plain) } else { Ok(Vec::new()) });
        let j = |h: thread::ScopedJoinHandle<'_, Result<Vec<Hit>, String>>| h.join().unwrap_or_else(|_| Err("falhou".into()));
        (first.join().unwrap_or_default(), j(ddg), j(pt), j(en), j(hn), j(so))
    });
    let mut errs = Vec::new();
    let mut ok = |r: Result<Vec<Hit>, String>| r.unwrap_or_else(|e| { errs.push(e); Vec::new() });
    let (ddg, pt, en, hn, so) = (ok(ddg), ok(pt), ok(en), ok(hn), ok(so));
    let mut hits = first;
    hits.extend(ddg);
    hits.extend(so.into_iter().take(2));
    // intercala pt e en, e as notícias logo depois do primeiro de cada
    let (mut pt, mut en, mut hn) = (pt.into_iter(), en.into_iter(), hn.into_iter());
    loop {
        let (a, b, c) = (pt.next(), en.next(), hn.next());
        if a.is_none() && b.is_none() && c.is_none() {
            break;
        }
        hits.extend(a);
        hits.extend(b);
        hits.extend(c);
    }
    // site:dominio, que as fontes sem chave não entendem, vira um filtro
    if let Some(site) = &query.site {
        let inside: Vec<Hit> = hits.iter().filter(|h| h.url.contains(site.as_str())).cloned().collect();
        if inside.is_empty() {
            return Err(format!(
                "as fontes sem chave não trazem páginas de {site}; use abrir com uma URL de {site} (ex.: https://{site}/)"
            ));
        }
        hits = inside;
    }
    if hits.is_empty() {
        if let Some(e) = errs.pop() {
            return Err(e);
        }
    }
    Ok(hits)
}

/// Os dados exatos (câmbio, cripto, crates, cargos, versões), que entram
/// primeiro em qualquer busca, com ou sem Google.
fn exact(all: &[String], topic: &[String], question: &str, roles: bool, wants_version: bool) -> Vec<Hit> {
    let mut v = facts::lookup(all, question);
    if roles {
        v.extend(wikidata::offices(topic));
    }
    if wants_version {
        let eol = endoflife(all);
        if eol.is_empty() {
            // fora da endoflife.date (VS Code, ripgrep, llama.cpp...): o último release no GitHub
            v.extend(facts::github_release(topic));
        }
        v.extend(eol);
    }
    v
}

/// Só os dados exatos para a consulta (usado junto com o Google).
pub fn exact_for(query: &Query, question: &str) -> Vec<Hit> {
    let asked = text::words(question);
    let words: Vec<String> = query.words.iter().filter(|t| !is_year(t) || asked.contains(t)).cloned().collect();
    let topic: Vec<String> = words.iter().filter(|t| !INTENT.contains(&t.as_str())).cloned().collect();
    let mut all = words.clone();
    all.extend(asked);
    let version = all.iter().any(|t| VERSION.contains(&t.as_str()));
    exact(&all, &topic, question, wikidata::wants(&all), version)
}

/// Um ano entre 1900 e 2099.
fn is_year(t: &str) -> bool {
    t.len() == 4 && (t.starts_with("19") || t.starts_with("20")) && t.chars().all(|c| c.is_ascii_digit())
}

/// Os produtos que a endoflife.date conhece (baixado uma vez por execução).
fn products() -> &'static HashSet<String> {
    static ALL: OnceLock<HashSet<String>> = OnceLock::new();
    ALL.get_or_init(|| {
        get_json(agent().get("https://endoflife.date/api/all.json"))
            .ok()
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect()))
            .unwrap_or_default()
    })
}

fn endoflife(tokens: &[String]) -> Vec<Hit> {
    let known = products();
    let mut picked: Vec<String> = Vec::new();
    let pairs = tokens.windows(2).map(|w| format!("{}-{}", w[0], w[1]));
    for t in tokens.iter().cloned().chain(pairs) {
        let slug = ALIAS.iter().find(|(a, _)| *a == t).map_or(t.clone(), |(_, s)| s.to_string());
        // "visual studio code" (VS Code) não é o Visual Studio da endoflife
        let vscode = slug.starts_with("visual-studio") && tokens.iter().any(|t| t == "code" || t == "vscode");
        if known.contains(&slug) && !picked.contains(&slug) && !INTENT.contains(&slug.as_str()) && !vscode {
            picked.push(slug);
        }
    }
    picked
        .into_iter()
        .take(2)
        .filter_map(|slug| {
            let v = get_json(agent().get(&format!("https://endoflife.date/api/{slug}.json"))).ok()?;
            let mut body = format!("{slug}, ciclos mais recentes (dados de endoflife.date):\n");
            for c in v.as_array()?.iter().take(5) {
                let f = |k: &str| match &c[k] {
                    Value::String(s) => s.clone(),
                    Value::Bool(true) => "sim".into(),
                    Value::Bool(false) => "não".into(),
                    _ => "?".into(),
                };
                body.push_str(&format!(
                    "- {slug} {}: lançado em {}; versão mais nova {} de {}; fim do suporte: {}{}\n",
                    f("cycle"),
                    f("releaseDate"),
                    f("latest"),
                    f("latestReleaseDate"),
                    f("eol"),
                    if c["lts"] == Value::Bool(true) { " (LTS)" } else { "" },
                ));
            }
            let mut first = body.lines().nth(1).unwrap_or("").trim_start_matches("- ").to_string();
            // a mais nova pode não ser LTS: a LTS mais nova também vai no resumo
            if !first.contains("(LTS)") {
                if let Some(lts) = body.lines().find(|l| l.contains("(LTS)")) {
                    first.push_str(&format!(" | LTS mais nova: {}", lts.trim_start_matches("- ")));
                }
            }
            Some(Hit { title: format!("{slug} — versões"), url: format!("https://endoflife.date/{slug}"), snippet: first, body: Some(body) })
        })
        .collect()
}

/// Resumo instantâneo do DuckDuckGo (API pública deles, não a página de busca).
fn ddg(q: &str) -> Result<Vec<Hit>, String> {
    let v = get_json(agent().get("https://api.duckduckgo.com/").query("q", q).query("format", "json").query("no_html", "1").query("skip_disambig", "1"))?;
    let text = v["AbstractText"].as_str().unwrap_or("");
    let url = v["AbstractURL"].as_str().unwrap_or("");
    if text.is_empty() || url.is_empty() {
        return Ok(Vec::new());
    }
    let title = v["Heading"].as_str().unwrap_or(q).to_string();
    Ok(vec![Hit { title, url: url.to_string(), snippet: text.chars().take(160).collect(), body: Some(text.to_string()) }])
}

/// Wikipedia numa língua; o texto completo dos 2 primeiros artigos vem junto.
fn wikipedia(lang: &str, q: &str) -> Result<Vec<Hit>, String> {
    let api = format!("https://{lang}.wikipedia.org/w/api.php");
    let a = agent();
    let v = get_json(a.get(&api).query("action", "query").query("list", "search").query("srsearch", q).query("srlimit", "3").query("format", "json"))?;
    let mut hits: Vec<Hit> = v["query"]["search"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let title = r["title"].as_str()?.to_string();
                    let url = format!("https://{lang}.wikipedia.org/wiki/{}", title.replace(' ', "_"));
                    let snippet = text::html_text(r["snippet"].as_str().unwrap_or("")).trim().to_string();
                    Some(Hit { title, url, snippet, body: None })
                })
                .collect()
        })
        .unwrap_or_default();
    for h in hits.iter_mut().take(2) {
        let req = a.get(&api).query("action", "query").query("prop", "extracts").query("explaintext", "1")
            .query("redirects", "1").query("format", "json").query("titles", &h.title);
        if let Ok(v) = get_json(req) {
            h.body = v["query"]["pages"].as_object().and_then(|p| p.values().next()).and_then(|p| p["extract"].as_str()).map(str::to_string);
        }
    }
    Ok(hits)
}

/// Hacker News pela API da Algolia, por relevância; se a pergunta é de
/// novidade, só histórias do último ano.
fn hacker_news(q: &str, recent: bool) -> Result<Vec<Hit>, String> {
    let mut req = agent().get("https://hn.algolia.com/api/v1/search").query("query", q).query("tags", "story").query("hitsPerPage", "3");
    if recent {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        req = req.query("numericFilters", &format!("created_at_i>{}", now.saturating_sub(365 * 86_400)));
    }
    let v = get_json(req)?;
    Ok(v["hits"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|h| {
                    let title = h["title"].as_str()?.to_string();
                    let id = h["objectID"].as_str().unwrap_or("");
                    let url = h["url"].as_str().map_or(format!("https://news.ycombinator.com/item?id={id}"), str::to_string);
                    let date = h["created_at"].as_str().unwrap_or("").get(..10).unwrap_or("");
                    let snippet = format!("Hacker News, {date}, {} pontos", h["points"].as_u64().unwrap_or(0));
                    Some(Hit { title, url, snippet, body: None })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Stack Overflow: as perguntas mais relevantes, com o texto delas e da resposta aceita.
fn stack_overflow(q: &str) -> Result<Vec<Hit>, String> {
    let v = get_json(
        agent().get("https://api.stackexchange.com/2.3/search/advanced").query("q", q).query("site", "stackoverflow")
            .query("order", "desc").query("sort", "relevance").query("pagesize", "3").query("filter", "withbody"),
    )?;
    let qs: Vec<&Value> = v["items"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let answers: Vec<String> = qs.iter().filter_map(|q| q["accepted_answer_id"].as_u64()).map(|id| id.to_string()).collect();
    let mut accepted = std::collections::HashMap::new();
    if !answers.is_empty() {
        let url = format!("https://api.stackexchange.com/2.3/answers/{}", answers.join(";"));
        if let Ok(a) = get_json(agent().get(&url).query("site", "stackoverflow").query("filter", "withbody")) {
            for x in a["items"].as_array().into_iter().flatten() {
                accepted.insert(x["question_id"].as_u64().unwrap_or(0), text::html_text(x["body"].as_str().unwrap_or("")));
            }
        }
    }
    Ok(qs
        .iter()
        .filter_map(|q| {
            let title = text::html_text(q["title"].as_str()?).trim().to_string();
            let url = q["link"].as_str()?.to_string();
            let mut body = format!("PERGUNTA: {}\n", text::html_text(q["body"].as_str().unwrap_or("")));
            if let Some(a) = accepted.get(&q["question_id"].as_u64().unwrap_or(0)) {
                body.push_str(&format!("RESPOSTA ACEITA: {a}"));
            }
            let snippet = format!("Stack Overflow, {} votos", q["score"].as_i64().unwrap_or(0));
            Some(Hit { title, url, snippet, body: Some(body) })
        })
        .collect())
}
