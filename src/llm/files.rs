//! Ferramenta `escrever_arquivo`: o Polígono cria arquivos (e as pastas que
//! faltarem) em qualquer lugar que o usuário pedir, com o conteúdo exato,
//! sem passar pelo shell (aspas, `$` e crases não quebram o código).
//!
//! Mesma regra do terminal (`O_POLIGONO_TERMINAL`): cada arquivo espera a
//! aprovação do usuário, e o aviso diz se vai SOBRESCREVER um existente.

use std::path::{Path, PathBuf};

use super::{note, shell, Slot};

/// Tamanho máximo de um arquivo escrito pelo Polígono.
const MAX_BYTES: usize = 1_000_000;

pub fn write(path: &str, content: &str, slot: &Slot) -> String {
    let path = path.trim();
    if shell::mode() == shell::Mode::Off {
        return "A criação de arquivos está desligada (O_POLIGONO_TERMINAL=off).".into();
    }
    if path.is_empty() {
        return "Faltou o caminho do arquivo.".into();
    }
    if content.len() > MAX_BYTES {
        return format!("Conteúdo grande demais ({} bytes; máximo {MAX_BYTES}).", content.len());
    }
    let full = resolve(path);
    if full.is_dir() {
        return format!("{} é uma pasta, não um arquivo. Dê o caminho do arquivo dentro dela.", full.display());
    }
    let lines = content.lines().count();
    let exists = full.exists();
    let shown = pretty(&full);
    let what = if exists {
        format!("SOBRESCREVER o arquivo existente:  {shown}  ({lines} linhas)")
    } else {
        format!("criar o arquivo:  {shown}  ({lines} linhas)")
    };
    if shell::mode() == shell::Mode::Ask && !shell::approved(&what, slot) {
        note(slot, format!("recusado: {shown}"));
        return format!("O usuário RECUSOU gravar {shown}. Não tente de novo; pergunte o que ele prefere.");
    }
    if let Some(dir) = full.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            return format!("Não consegui criar a pasta {}: {e}", dir.display());
        }
    }
    let mut body = pretty_json(&full, content).unwrap_or_else(|| content.to_string());
    let mut repaired = false;
    if bad_json(&full, &body).is_some() {
        if let Some(fixed) = repair_json(&body) {
            body = fixed;
            repaired = true;
        }
    }
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    match std::fs::write(&full, &body) {
        Ok(()) => {
            note(slot, format!("escreveu: {shown}"));
            let verb = if exists { "SUBSTITUÍDO" } else { "CRIADO" };
            let mut rep = format!("ARQUIVO {verb}: {} ({} bytes, {lines} linhas).", full.display(), body.len());
            if repaired {
                rep.push_str(" (aspas sem escape dentro de textos do JSON foram corrigidas automaticamente; o arquivo é JSON válido.)");
            }
            rep.push_str(&imports(&full, &body));
            if let Some(e) = bad_json(&full, &body) {
                rep.push_str(&format!(" ATENÇÃO: o JSON é INVÁLIDO ({e}). Corrija (aspas dentro de texto viram \\\") e grave o arquivo de novo."));
            }
            rep
        }
        Err(e) => format!("Não consegui gravar {}: {e}", full.display()),
    }
}

/// Um .json mandado numa linha só sai formatado (recuo de 2, chaves na ordem).
fn pretty_json(path: &Path, content: &str) -> Option<String> {
    let json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !json || content.trim().lines().count() > 1 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(content).ok()?;
    serde_json::to_string_pretty(&v).ok()
}

/// Uma linha sobre um arquivo já gravado: caminho, tamanho e o esqueleto
/// (os nomes que ele define e usa, para os próximos arquivos baterem).
pub fn summary(v: &serde_json::Value) -> String {
    let path = v["caminho"].as_str().unwrap_or("?");
    let content = v["conteudo"].as_str().unwrap_or("");
    let sk = outline(content);
    let mut out = format!("- {path} ({} linhas)", content.lines().count());
    if !sk.is_empty() {
        out.push_str(":\n");
        out.push_str(&sk);
    }
    out
}

/// As linhas que definem a estrutura do arquivo: imports, exports, funções,
/// classes, rotas, chaves do topo de um JSON. Até 24 linhas curtas.
fn outline(content: &str) -> String {
    const KEYS: &[&str] = &[
        "import ", "export ", "module.exports", "exports.", "require(", "function ", "async function", "class ",
        "interface ", "type ", "def ", "fn ", "pub fn", "pub struct", "struct ", "enum ", "impl ", "app.", "router.",
        "const router", "const app", "#include", "package ", "func ", "@app.", "CREATE TABLE", "\"name\"",
        "\"main\"", "\"scripts\"", "\"dependencies\"", "\"type\"",
    ];
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || !KEYS.iter().any(|k| t.contains(k)) {
            continue;
        }
        let short: String = t.chars().take(110).collect();
        out.push(format!("  {short}"));
        if out.len() == 24 {
            out.push("  ...".into());
            break;
        }
    }
    out.join("\n")
}

/// Um texto longo reduzido ao começo e ao fim (cerca de `max` letras).
pub fn shrink(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let (h, t) = (max * 2 / 3, max / 3);
    let head: String = chars[..h].iter().collect();
    let tail: String = chars[chars.len() - t..].iter().collect();
    format!("{head}\n[... saída antiga reduzida ...]\n{tail}")
}

/// Confere os imports relativos de JS/TS (`require('./x')`, `from './x'`):
/// avisa os que apontam para um arquivo que não existe (ainda), com o destino.
fn imports(path: &Path, body: &str) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !matches!(ext, "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx") {
        return String::new();
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    let mut missing = Vec::new();
    for spec in relative_specs(body) {
        let base = normalize(&dir.join(&spec));
        let candidates = ["", ".js", ".ts", ".mjs", ".cjs", ".json", ".jsx", ".tsx", "/index.js", "/index.ts"];
        if !candidates.iter().any(|c| PathBuf::from(format!("{}{c}", base.display())).is_file()) {
            missing.push(format!("'{spec}' → {}", pretty(&base)));
        }
    }
    if missing.is_empty() {
        return String::new();
    }
    format!(
        " ATENÇÃO, imports que apontam para arquivos que não existem (ainda): {}. O caminho é relativo à pasta \
         DESTE arquivo ({}). Se o arquivo ainda vai ser criado, crie-o nesse caminho; senão, corrija o import.",
        missing.join("; "),
        pretty(dir)
    )
}

/// Os caminhos relativos ('./' ou '../') citados em require(...) e import ... from.
fn relative_specs(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["require(", "from ", "import("] {
        let mut rest = body;
        while let Some(i) = rest.find(key) {
            rest = &rest[i + key.len()..];
            let r = rest.trim_start();
            let Some(q) = r.chars().next().filter(|c| matches!(c, '\'' | '"' | '`')) else { continue };
            let Some(end) = r[1..].find(q) else { continue };
            let spec = &r[1..1 + end];
            if (spec.starts_with("./") || spec.starts_with("../")) && !out.iter().any(|s: &String| s == spec) {
                out.push(spec.to_string());
            }
        }
    }
    out
}

/// O erro de um .json que não abre, se for o caso.
fn bad_json(path: &Path, body: &str) -> Option<String> {
    let json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let err = serde_json::from_str::<serde_json::Value>(body).err().filter(|_| json)?;
    Some(format!("linha {}, coluna {}: {err}", err.line(), err.column()))
}

/// Conserta o erro mais comum do modelo num JSON: aspas sem escape dentro de
/// um texto, numa linha `"chave": "valor",`. Só devolve se o resultado abrir.
fn repair_json(body: &str) -> Option<String> {
    let mut out = String::with_capacity(body.len() + 16);
    for line in body.lines() {
        out.push_str(&repair_line(line).unwrap_or_else(|| line.to_string()));
        out.push('\n');
    }
    serde_json::from_str::<serde_json::Value>(&out).ok().map(|_| out)
}

fn repair_line(line: &str) -> Option<String> {
    let colon = line.find("\": \"").or_else(|| line.find("\":\""))?;
    let start = line[colon + 1..].find('"')? + colon + 2; // depois da aspa que abre o valor
    let tail = line.trim_end();
    let tail = tail.strip_suffix(',').unwrap_or(tail).trim_end();
    let end = tail.len().checked_sub(1).filter(|&e| e > start && tail.as_bytes()[e] == b'"')?;
    let inner = &line[start..end];
    let mut fixed = String::new();
    let mut prev = ' ';
    for c in inner.chars() {
        if c == '"' && prev != '\\' {
            fixed.push('\\');
        }
        fixed.push(c);
        prev = c;
    }
    Some(format!("{}{}{}", &line[..start], fixed, &line[end..]))
}

/// `~` vira a pasta do usuário; caminho relativo cai na pasta atual do terminal.
fn resolve(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
    let p = if path == "~" {
        home
    } else if let Some(rest) = path.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(path)
    };
    let p = if p.is_absolute() { p } else { shell::cwd().join(p) };
    normalize(&p)
}

/// Tira os `.` e resolve os `..` sem exigir que o caminho exista.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// O caminho com `~` no lugar da pasta do usuário (mais curto na barra).
fn pretty(p: &Path) -> String {
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) if p.starts_with(&home) => format!("~/{}", p.strip_prefix(&home).unwrap_or(p).display()),
        _ => p.display().to_string(),
    }
}
