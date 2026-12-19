//! Dados exatos que mudam todo dia, de APIs públicas sem chave, entregues
//! como o primeiro resultado da busca quando a pergunta é sobre eles:
//! - câmbio: Frankfurter (taxas de referência do Banco Central Europeu);
//! - criptomoedas: CoinGecko (preço agora, em dólar e real);
//! - crates do Rust: crates.io (versão estável mais nova e data).

use super::{agent, get_json, Hit};

/// Moedas por palavras em português e inglês (código ISO).
const CURRENCY: &[(&str, &str)] = &[
    ("dolar", "USD"), ("dolares", "USD"), ("dollar", "USD"), ("usd", "USD"), ("euro", "EUR"), ("euros", "EUR"),
    ("eur", "EUR"), ("libra", "GBP"), ("libras", "GBP"), ("gbp", "GBP"), ("iene", "JPY"), ("yen", "JPY"),
    ("jpy", "JPY"), ("real", "BRL"), ("reais", "BRL"), ("brl", "BRL"), ("franco", "CHF"), ("chf", "CHF"),
    ("yuan", "CNY"), ("cny", "CNY"), ("canadense", "CAD"), ("cad", "CAD"), ("australiano", "AUD"),
];
const FX_WORDS: &[&str] = &["cotacao", "cambio", "exchange", "rate", "vale", "converter", "conversao", "quanto"];

const COINS: &[(&str, &str)] = &[
    ("bitcoin", "bitcoin"), ("btc", "bitcoin"), ("ethereum", "ethereum"), ("eth", "ethereum"), ("solana", "solana"),
    ("sol", "solana"), ("dogecoin", "dogecoin"), ("doge", "dogecoin"), ("cardano", "cardano"), ("xrp", "ripple"),
    ("ripple", "ripple"), ("litecoin", "litecoin"), ("ltc", "litecoin"), ("tether", "tether"), ("usdt", "tether"),
    ("bnb", "binancecoin"), ("monero", "monero"), ("xmr", "monero"),
];

const CRATE_WORDS: &[&str] = &["crate", "crates", "cargo", "biblioteca", "library", "lib", "dependencia", "dependency"];
/// Palavras que nunca são nome de crate numa pergunta.
const NOT_CRATE: &[&str] = &[
    "crate", "crates", "cargo", "rust", "biblioteca", "library", "lib", "dependencia", "dependency", "versao", "version",
    "latest", "ultima", "recente", "atual", "estavel", "stable", "io", "mais", "nova", "qual", "release",
];

pub fn lookup(tokens: &[String]) -> Vec<Hit> {
    let has = |list: &[&str]| tokens.iter().any(|t| list.contains(&t.as_str()));
    let mut hits = Vec::new();
    let coins: Vec<&str> = pick(tokens, COINS);
    if !coins.is_empty() {
        hits.extend(crypto(&coins));
    }
    let cur = pick(tokens, CURRENCY);
    if coins.is_empty() && !cur.is_empty() && (has(FX_WORDS) || cur.len() >= 2) {
        hits.extend(fx(&cur));
    }
    if has(CRATE_WORDS) {
        let names = tokens.iter().filter(|t| t.len() >= 2 && !NOT_CRATE.contains(&t.as_str()) && !t.chars().all(|c| c.is_ascii_digit() || c == '.'));
        hits.extend(names.take(3).filter_map(|n| krate(n)));
    }
    hits
}

/// Os valores da tabela que aparecem nas palavras, sem repetir, na ordem.
fn pick<'a>(tokens: &[String], table: &[(&str, &'a str)]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for t in tokens {
        if let Some((_, v)) = table.iter().find(|(k, _)| *k == t) {
            if !out.contains(v) {
                out.push(v);
            }
        }
    }
    out
}

fn fx(cur: &[&str]) -> Option<Hit> {
    let from = cur.iter().find(|c| **c != "BRL").copied().unwrap_or("USD");
    let mut to: Vec<&str> = cur.iter().filter(|c| **c != from).copied().collect();
    if to.is_empty() {
        to.push(if from == "BRL" { "USD" } else { "BRL" });
    }
    let v = get_json(agent().get("https://api.frankfurter.app/latest").query("from", from).query("to", &to.join(","))).ok()?;
    let date = v["date"].as_str().unwrap_or("?");
    let mut body = format!("Câmbio de referência do Banco Central Europeu (via Frankfurter), data {date}:\n");
    for (k, r) in v["rates"].as_object()? {
        body.push_str(&format!("1 {from} = {} {k}\n", r));
    }
    body.push_str("É a taxa de referência diária do BCE (publicada ~16h CET), não a cotação comercial ao vivo.\n");
    let snippet = body.lines().nth(1).unwrap_or("").to_string();
    Some(Hit { title: format!("Câmbio {from} → {}", to.join(", ")), url: "https://www.frankfurter.app/".into(), snippet, body: Some(body) })
}

fn crypto(ids: &[&str]) -> Option<Hit> {
    let v = get_json(
        agent().get("https://api.coingecko.com/api/v3/simple/price").query("ids", &ids.join(","))
            .query("vs_currencies", "usd,brl").query("include_24hr_change", "true").query("include_last_updated_at", "true"),
    )
    .ok()?;
    let mut body = String::from("Preço agora (CoinGecko):\n");
    for id in ids {
        let c = &v[*id];
        if c.is_null() {
            continue;
        }
        let when = c["last_updated_at"].as_i64().map(utc).unwrap_or_default();
        body.push_str(&format!(
            "{id}: US$ {} · R$ {} · variação 24h {:.2}% · atualizado {when}\n",
            c["usd"], c["brl"], c["usd_24h_change"].as_f64().unwrap_or(0.0)
        ));
    }
    let snippet = body.lines().nth(1)?.to_string();
    Some(Hit { title: "Preço de criptomoedas".into(), url: "https://www.coingecko.com/".into(), snippet, body: Some(body) })
}

fn krate(name: &str) -> Option<Hit> {
    let v = get_json(agent().get(&format!("https://crates.io/api/v1/crates/{name}"))).ok()?;
    let c = &v["crate"];
    let stable = c["max_stable_version"].as_str().or(c["max_version"].as_str())?;
    let updated = c["updated_at"].as_str().unwrap_or("").get(..10).unwrap_or("?");
    let desc = c["description"].as_str().unwrap_or("").trim();
    let body = format!(
        "crate {name}: versão estável mais nova {stable} (crates.io, atualizado em {updated}). {desc}\nNo Cargo.toml: {name} = \"{}\"\n",
        stable.split('.').take(2).collect::<Vec<_>>().join(".")
    );
    Some(Hit { title: format!("crate {name} — crates.io"), url: format!("https://crates.io/crates/{name}"), snippet: body.lines().next()?.to_string(), body: Some(body) })
}

/// Segundos Unix → "aaaa-mm-dd hh:mm UTC".
fn utc(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", secs / 3600, secs % 3600 / 60)
}
