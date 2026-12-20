//! `requests_http`: requisições HTTP às APIs que o usuário cadastrou em `chaves.env`
//! (ex.: o backend da AngelCor), seguindo o que as `instrucoes/` ensinam sobre as rotas.
//!
//! Cada API é um nome com endereço e, se precisar, token:
//!   O_POLIGONO_API_ANGELCOR_URL=http://localhost:3000
//!   O_POLIGONO_API_ANGELCOR_TOKEN=eyJ...
//!   O_POLIGONO_API_ANGELCOR_HEADER=Authorization   (opcional; o padrão manda "Bearer <token>")
//! O modelo só escolhe a API pelo nome e o caminho: o endereço e o token nunca passam
//! por ele, e ele não alcança nenhum outro servidor. GET roda direto; POST, PUT, PATCH e
//! DELETE só depois de o usuário aprovar (como o terminal).

use std::time::Duration;

use serde_json::{json, Value};

use super::{note, shell, Slot};

/// O que volta ao modelo, no máximo (letras).
const BUDGET: usize = 7000;
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// Uma API cadastrada.
struct Api {
    name: String, // em minúsculas, como o modelo escreve
    url: String,
    token: Option<String>,
    header: String,
}

/// As APIs cadastradas: as chaves `O_POLIGONO_API_<NOME>_URL` do ambiente e de `chaves.env`.
fn apis() -> Vec<Api> {
    let file = std::env::var("O_POLIGONO_CHAVES").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/chaves.env").into());
    let from_file = std::fs::read_to_string(file).unwrap_or_default();
    let keys = std::env::vars().map(|(k, _)| k).chain(from_file.lines().filter_map(|l| {
        let l = l.trim().trim_start_matches("export ");
        (!l.starts_with('#')).then(|| l.split_once('=').map(|(k, _)| k.trim().to_string())).flatten()
    }));
    let mut names: Vec<String> = keys
        .filter_map(|k| k.strip_prefix("O_POLIGONO_API_")?.strip_suffix("_URL").map(str::to_string))
        .filter(|n| !n.is_empty())
        .collect();
    names.sort();
    names.dedup();
    let key = super::web::engines::key;
    names
        .into_iter()
        .filter_map(|n| {
            let url = key(&format!("O_POLIGONO_API_{n}_URL"))?.trim_end_matches('/').to_string();
            (url.starts_with("http://") || url.starts_with("https://")).then(|| Api {
                name: n.to_lowercase(),
                token: key(&format!("O_POLIGONO_API_{n}_TOKEN")),
                header: key(&format!("O_POLIGONO_API_{n}_HEADER")).unwrap_or_else(|| "Authorization".into()),
                url,
            })
        })
        .collect()
}

/// Há alguma API cadastrada? (Sem nenhuma, a ferramenta nem é oferecida.)
pub fn enabled() -> bool {
    !apis().is_empty()
}

/// A ferramenta, no formato de funções da API.
pub fn tools() -> Vec<Value> {
    let names: Vec<String> = apis().into_iter().map(|a| a.name).collect();
    if names.is_empty() {
        return Vec::new();
    }
    vec![json!({ "type": "function", "function": {
        "name": "requests_http",
        "description": format!("Faz uma requisição HTTP a uma API do usuário ({}) e devolve o status, os cabeçalhos \
            úteis e o corpo da resposta. O endereço e o login já estão configurados: passe só o caminho. Siga as \
            INSTRUÇÕES FIXAS da API para rotas, campos e regras; não invente rotas nem campos. Para mudar algo \
            (POST, PUT, PATCH, DELETE) o usuário aprova antes; consulte com GET primeiro quando precisar de um id.",
            names.join(", ")),
        "parameters": { "type": "object", "required": ["api", "metodo", "caminho"],
            "properties": {
                "api": { "type": "string", "enum": names, "description": "qual API" },
                "metodo": { "type": "string", "enum": METHODS, "description": "GET para consultar; os outros mudam dados" },
                "caminho": { "type": "string", "description": "caminho com a query, ex.: /contract/find?contractId=123" },
                "corpo": { "type": "object", "description": "o JSON do corpo (POST, PUT, PATCH); omita no GET e no DELETE" } } } } })]
}

/// Atende `requests_http`; `None` se `name` não é ela.
pub fn call(name: &str, v: &Value, slot: &Slot) -> Option<String> {
    (name == "requests_http").then(|| request(v, slot))
}

fn request(v: &Value, slot: &Slot) -> String {
    let arg = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let (api_name, method, path) = (arg("api").to_lowercase(), arg("metodo").to_uppercase(), arg("caminho"));
    let all = apis();
    let Some(api) = all.iter().find(|a| a.name == api_name) else {
        let names: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
        return format!("NÃO ENVIADO: a API \"{api_name}\" não está cadastrada. Use uma destas: {}.", names.join(", "));
    };
    if !METHODS.contains(&method.as_str()) {
        return format!("NÃO ENVIADO: método \"{method}\" inválido. Use GET, POST, PUT, PATCH ou DELETE.");
    }
    if !path.starts_with('/') || path.contains("://") || path.contains("..") {
        return "NÃO ENVIADO: o caminho começa com / e não leva endereço (ex.: /contract/list?take=10).".into();
    }
    // o corpo pode vir como objeto ou como texto com JSON
    let body = match &v["corpo"] {
        Value::Null => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(b) => Some(b),
            Err(_) => return "NÃO ENVIADO: o corpo não é um JSON válido.".into(),
        },
        b => Some(b.clone()),
    };
    if let Some(why) = body.as_ref().and_then(over_limits) {
        return format!("NÃO ENVIADO (nada saiu daqui): {why}. Corrija os valores antes de tentar de novo.");
    }
    let preview = body.as_ref().map(|b| {
        let s = b.to_string();
        let cut: String = s.chars().take(240).collect();
        if cut.len() < s.len() { format!(" {cut}…") } else { format!(" {cut}") }
    });
    let what = format!("{method} {api_name} {path}{}", preview.unwrap_or_default());
    if method != "GET" {
        let ok = match shell::mode() {
            shell::Mode::Off => false,
            shell::Mode::Auto => true,
            shell::Mode::Ask => shell::approved(&what, slot),
        };
        if !ok {
            note(slot, format!("recusado: {what}"));
            return format!("O usuário RECUSOU: {method} {path}. Não tente de novo; pergunte o que ele prefere.");
        }
    }
    note(slot, format!("requisição: {method} {api_name} {path}"));
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build();
    let mut req = agent.request(&method, &format!("{}{path}", api.url)).set("Accept", "application/json");
    if let Some(t) = &api.token {
        let value = if api.header.eq_ignore_ascii_case("authorization") && !t.contains(' ') { format!("Bearer {t}") } else { t.clone() };
        req = req.set(&api.header, &value);
    }
    let resp = match body {
        Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
        None => req.call(),
    };
    let report = match resp {
        Ok(r) => report(r),
        Err(ureq::Error::Status(_, r)) => report(r),
        Err(e) => format!("NÃO RESPONDEU: {method} {path}: {e}. A API está rodando no endereço configurado?"),
    };
    // o token nunca volta ao modelo, nem se a API o ecoar
    match &api.token {
        Some(t) if t.len() >= 6 => report.replace(t.as_str(), "[token]"),
        _ => report,
    }
}

/// Status, os cabeçalhos que contam (X-*, Location) e o corpo, com o JSON formatado.
fn report(r: ureq::Response) -> String {
    let status = r.status();
    let mut out = format!("STATUS {status} {}\n", r.status_text());
    for h in r.headers_names() {
        let low = h.to_ascii_lowercase();
        if low.starts_with("x-") || low == "location" {
            out.push_str(&format!("{h}: {}\n", r.header(&h).unwrap_or("")));
        }
    }
    let text = r.into_string().unwrap_or_default();
    let body = serde_json::from_str::<Value>(&text).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or(text);
    out.push_str("CORPO:\n");
    if body.len() + out.len() > BUDGET {
        let cut: String = body.chars().take(BUDGET.saturating_sub(out.len())).collect();
        out.push_str(&cut);
        out.push_str("\n[… corpo cortado: peça menos itens, ex.: ?take=10]");
    } else {
        out.push_str(&body);
    }
    if !(200..300).contains(&status) {
        out.push_str("\nA requisição FALHOU: leia o erro acima, explique ao usuário e só tente de novo se souber o que corrigir.");
    }
    out
}

/// Os limites financeiros da AngelCor (shared/financialLimits.ts), conferidos antes de enviar:
/// cada tentativa fora deles conta, e mais de 6 banem o colaborador.
fn over_limits(body: &Value) -> Option<String> {
    let num = |k: &str| match &body[k] {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    };
    let rules = [("installment_value", 20_000.0, "parcela"), ("final_value", 900_000.0, "valor final"),
        ("estimated_rate", 3.0, "taxa"), ("installment_count", 180.0, "número de parcelas")];
    let bad: Vec<String> = rules
        .iter()
        .filter_map(|(k, max, label)| num(k).filter(|v| *v > *max).map(|v| format!("{label} ({k}) = {v}, máximo {max}")))
        .collect();
    (!bad.is_empty()).then(|| format!("fora dos limites financeiros: {}", bad.join("; ")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn limites_antes_de_enviar() {
        assert!(super::over_limits(&json!({ "installment_value": 350.5, "installment_count": 84, "estimated_rate": 1.8 })).is_none());
        let why = super::over_limits(&json!({ "installment_value": 25000, "estimated_rate": "3,5" })).unwrap();
        assert!(why.contains("parcela") && why.contains("taxa"));
        assert!(super::over_limits(&json!({ "bank": "104 | CAIXA" })).is_none());
    }
}
