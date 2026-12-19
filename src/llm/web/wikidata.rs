//! Quem ocupa um cargo agora, pelo Wikidata (dados estruturados, sem chave):
//! "presidente de Israel", "primeiro-ministro do Japão", "papa", "CEO da X".
//!
//! Procura itens de cargo que têm a propriedade P1308 (ocupante), lê os
//! ocupantes com as datas de início e fim e devolve o atual e os anteriores.
//! Para empresas e organizações, P169 (diretor executivo) e P488 (presidente).

use serde_json::Value;

use super::{agent, get_json, Hit};

const API: &str = "https://www.wikidata.org/w/api.php";

/// Palavras que indicam pergunta sobre quem ocupa um cargo.
const ROLES: &[&str] = &[
    "presidente", "president", "primeiro", "ministro", "ministra", "prime", "minister", "premie", "governador",
    "governor", "prefeito", "mayor", "rei", "king", "rainha", "queen", "papa", "pope", "chanceler", "chancellor",
    "secretario", "secretary", "ceo", "diretor", "director", "chefe", "lider", "leader", "monarca", "monarch",
    "imperador", "emperor", "governante", "comandante", "presidenta",
];

pub fn wants(words: &[String]) -> bool {
    words.iter().any(|w| ROLES.contains(&w.as_str()))
}

/// Os cargos que casam com as palavras e quem os ocupa.
pub fn offices(words: &[String]) -> Vec<Hit> {
    let q = words.join(" ");
    let mut hits = Vec::new();
    for (filter, prop) in [("haswbstatement:P1308", "P1308"), ("haswbstatement:P169", "P169"), ("haswbstatement:P488", "P488")] {
        let r = get_json(
            agent().get(API).query("action", "query").query("list", "search").query("srsearch", &format!("{q} {filter}"))
                .query("srlimit", "2").query("format", "json"),
        );
        if std::env::var_os("O_POLIGONO_DEBUG").is_some() { eprintln!("[wikidata {q} {filter}: {:?}]", r.as_ref().map(|v| v.to_string().chars().take(200).collect::<String>())); }
        let Ok(v) = r else {
            break; // limite de requisições ou fora do ar: não insiste
        };
        let ids: Vec<String> = v["query"]["search"].as_array().into_iter().flatten().filter_map(|r| r["title"].as_str().map(str::to_string)).collect();
        for id in ids {
            if let Some(h) = holders(&id, prop) {
                hits.push(h);
            }
        }
        if !hits.is_empty() {
            break; // o cargo (P1308) basta; empresas só se não houver cargo
        }
    }
    hits.truncate(2);
    hits
}

fn holders(id: &str, prop: &str) -> Option<Hit> {
    let v = get_json(agent().get(API).query("action", "wbgetentities").query("ids", id).query("props", "labels|claims")
        .query("languages", "pt|en").query("format", "json")).ok()?;
    let e = &v["entities"][id];
    let name = label(&e["labels"])?;
    // (ocupante, início, fim, preferido)
    let mut list: Vec<(String, String, String, bool)> = e["claims"][prop]
        .as_array()?
        .iter()
        .filter_map(|c| {
            let who = c["mainsnak"]["datavalue"]["value"]["id"].as_str()?.to_string();
            let date = |p: &str| c["qualifiers"][p][0]["datavalue"]["value"]["time"].as_str().map(day).unwrap_or_default();
            Some((who, date("P580"), date("P582"), c["rank"] == "preferred"))
        })
        .collect();
    if list.is_empty() {
        return None;
    }
    list.sort_by(|a, b| a.1.cmp(&b.1));
    let keep: Vec<_> = list.iter().rev().take(4).cloned().collect();
    let ids: Vec<&str> = keep.iter().map(|k| k.0.as_str()).collect();
    let names = get_json(agent().get(API).query("action", "wbgetentities").query("ids", &ids.join("|")).query("props", "labels")
        .query("languages", "pt|en").query("format", "json")).ok()?;
    let who = |id: &str| label(&names["entities"][id]["labels"]).unwrap_or_else(|| id.to_string());
    let what = if prop == "P1308" { "ocupante" } else if prop == "P169" { "diretor executivo (CEO)" } else { "presidente" };
    let mut body = format!("{name} — {what}, segundo o Wikidata (com datas de início e fim):\n");
    let current = keep.iter().find(|k| k.3).or_else(|| keep.iter().find(|k| k.2.is_empty()));
    if let Some(c) = current {
        body.push_str(&format!("ATUAL: {}, desde {}\n", who(&c.0), if c.1.is_empty() { "?" } else { &c.1 }));
    }
    for k in &keep {
        if current.is_some_and(|c| c.0 == k.0 && c.1 == k.1) {
            continue;
        }
        let end = if k.2.is_empty() { "?".to_string() } else { k.2.clone() };
        body.push_str(&format!("antes: {}, de {} a {end}\n", who(&k.0), if k.1.is_empty() { "?" } else { &k.1 }));
    }
    body.push_str("(o Wikidata pode atrasar alguns dias em mudanças muito recentes)\n");
    let snippet = body.lines().nth(1).unwrap_or("").to_string();
    Some(Hit { title: format!("{name} (Wikidata)"), url: format!("https://www.wikidata.org/wiki/{id}"), snippet, body: Some(body) })
}

fn label(labels: &Value) -> Option<String> {
    labels["pt"]["value"].as_str().or(labels["en"]["value"].as_str()).map(str::to_string)
}

/// "+2021-07-07T00:00:00Z" → "2021-07-07".
fn day(t: &str) -> String {
    t.trim_start_matches('+').get(..10).unwrap_or(t).to_string()
}
