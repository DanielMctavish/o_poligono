//! Trabalhar num projeto que já existe: `estrutura` (árvore de pastas),
//! `procurar` (texto em todos os arquivos, com linha), `ler_arquivo` (por
//! faixas de linhas, numeradas) e `editar_arquivo` (troca um trecho exato
//! por outro, sem reescrever o arquivo inteiro).
//!
//! Ler não pede aprovação (só segredos: .env, chaves); editar pede, com o antes e o
//! depois. Pastas geradas (node_modules, dist, .git...) ficam de fora.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::files::{pretty, resolve};
use super::{note, shell, Slot};

/// Linhas por leitura (150 com 8192 de contexto, 800 com 24576+) e letras por linha.
fn read_lines() -> usize {
    [(24_576, 800), (16_384, 400), (0, 150)].iter().find(|c| super::prompt::ctx() >= c.0).map_or(150, |c| c.1)
}
const LINE_CHARS: usize = 300;
const BIG_LINES: usize = 3000; // acima disso, grande demais para mexer nele inteiro
const MAX_HITS: usize = 50;
const MAX_ENTRIES: usize = 250;
const MAX_FILES: usize = 20_000;

const SKIP_DIRS: &[&str] = &[
    "node_modules", ".git", "dist", "build", ".next", ".nuxt", ".angular", "target", "coverage", ".cache",
    "vendor", "out", "__pycache__", ".venv", "venv", "Pods", ".gradle", ".idea", ".vscode", ".turbo",
];

pub fn tools() -> Vec<Value> {
    let desk = super::os::desktop();
    let desk_s = desk.display();
    let path = |d: String| json!({ "type": "string", "description": d });
    vec![
        json!({ "type": "function", "function": {
            "name": "estrutura",
            "description": "Mostra a árvore de pastas e arquivos de um projeto (sem node_modules, dist, .git). Comece por aqui num projeto que você não conhece.",
            "parameters": { "type": "object", "required": ["pasta"], "properties": {
                "pasta": path(format!("ex.: {desk_s}/meu-projeto ou src/app")),
                "profundidade": { "type": "integer", "description": "níveis de pastas, 1 a 4 (padrão 3)" } } } } }),
        json!({ "type": "function", "function": {
            "name": "procurar",
            "description": "Procura um texto (sem diferenciar maiúsculas) em todos os arquivos de uma pasta e nos nomes deles; devolve arquivo:linha: trecho. Use para achar onde algo está (ex.: login, colaborador, #1e3a8a, LoginComponent).",
            "parameters": { "type": "object", "required": ["texto", "pasta"], "properties": {
                "texto": { "type": "string" },
                "pasta": path(format!("onde procurar, ex.: {desk_s}/meu-projeto/src")),
                "extensoes": { "type": "string", "description": "opcional, ex.: css,scss,tsx" } } } } }),
        json!({ "type": "function", "function": {
            "name": "ler_arquivo",
            "description": format!("Lê um arquivo com as linhas numeradas, até {} linhas por vez (use de/ate para outras partes). Os números NÃO fazem parte do arquivo.", read_lines()),
            "parameters": { "type": "object", "required": ["caminho"], "properties": {
                "caminho": path(format!("ex.: {desk_s}/meu-projeto/src/login.css")),
                "de": { "type": "integer", "description": "primeira linha (padrão 1)" },
                "ate": { "type": "integer", "description": "última linha" } } } } }),
        json!({ "type": "function", "function": {
            "name": "editar_arquivo",
            "description": "Muda um arquivo existente trocando um trecho exato por outro; o resto do arquivo fica intacto. trecho_antigo deve ser copiado do ler_arquivo (sem os números de linha) e aparecer uma só vez: inclua linhas vizinhas se precisar. Para criar arquivos novos, use escrever_arquivo.",
            "parameters": { "type": "object", "required": ["caminho", "trecho_antigo", "trecho_novo"], "properties": {
                "caminho": path("o arquivo".to_string()),
                "trecho_antigo": { "type": "string", "description": "o texto atual, exato" },
                "trecho_novo": { "type": "string", "description": "o texto que entra no lugar" } } } } }),
    ]
}

/// Atende as quatro ferramentas; `None` se `name` não é delas.
pub fn call(name: &str, v: &Value, slot: &Slot) -> Option<String> {
    let arg = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let num = |k: &str| v[k].as_u64().or_else(|| v[k].as_str().and_then(|s| s.trim().parse().ok())).map(|n| n as usize);
    let dir = |k: &str| if arg(k).trim().is_empty() { shell::cwd() } else { resolve(arg(k).trim()) };
    Some(match name {
        "estrutura" => {
            let d = dir("pasta");
            note(slot, format!("estrutura: {}", pretty(&d)));
            tree(&d, num("profundidade").unwrap_or(3).clamp(1, 4))
        }
        "procurar" => {
            let d = dir("pasta");
            note(slot, format!("procurando: {}", arg("texto")));
            search(&d, &arg("texto"), &arg("extensoes"))
        }
        "ler_arquivo" => {
            let p = resolve(arg("caminho").trim());
            if secret(&p) && shell::mode() == shell::Mode::Ask && !shell::approved(&format!("ler arquivo sensível:  {}", pretty(&p)), slot) {
                note(slot, format!("recusado: {}", pretty(&p)));
                return Some("O usuário RECUSOU que você lesse esse arquivo.".into());
            }
            note(slot, format!("lendo: {}", pretty(&p)));
            read(&p, num("de"), num("ate"))
        }
        "editar_arquivo" => edit(&resolve(arg("caminho").trim()), &arg("trecho_antigo"), &arg("trecho_novo"), slot),
        _ => return None,
    })
}

/// Arquivos de segredo: ler só com a aprovação do usuário.
fn secret(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.starts_with(".env") || name.starts_with("id_rsa") || name.starts_with("id_ed25519")
        || [".pem", ".key", ".p12", ".keystore"].iter().any(|e| name.ends_with(e))
        || p.components().any(|c| c.as_os_str() == ".ssh")
}

fn skip_file(name: &str) -> bool {
    [".min.js", ".min.css", ".map", ".lock"].iter().any(|e| name.ends_with(e))
        || ["package-lock.json", "pnpm-lock.yaml", "yarn.lock", ".DS_Store"].contains(&name)
}

/// Texto do arquivo, ou `None` se for binário (imagem, fonte...) ou enorme.
fn text_of(p: &Path) -> Option<String> {
    if std::fs::metadata(p).ok()?.len() > 2_000_000 {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn entries(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort_by_key(|p| (!p.is_dir(), p.file_name().map(|n| n.to_ascii_lowercase())));
    v
}

fn tree(root: &Path, depth: usize) -> String {
    if !root.is_dir() {
        return format!("{} não é uma pasta (ou não existe).", root.display());
    }
    let mut out = format!("{}/\n", root.display());
    let mut count = 0;
    fn walk(d: &Path, level: usize, depth: usize, out: &mut String, count: &mut usize) {
        for p in entries(d) {
            if *count >= MAX_ENTRIES {
                return;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let pad = "  ".repeat(level);
            *count += 1;
            if p.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    out.push_str(&format!("{pad}{name}/ (ignorada)\n"));
                } else if level + 1 >= depth {
                    out.push_str(&format!("{pad}{name}/ ({} itens)\n", entries(&p).len()));
                } else {
                    out.push_str(&format!("{pad}{name}/\n"));
                    walk(&p, level + 1, depth, out, count);
                }
            } else if name != ".DS_Store" {
                out.push_str(&format!("{pad}{name}\n"));
            }
        }
    }
    walk(root, 0, depth, &mut out, &mut count);
    if count >= MAX_ENTRIES {
        out.push_str("[lista cortada: peça a estrutura de uma subpasta]\n");
    }
    out
}

fn search(root: &Path, needle: &str, exts: &str) -> String {
    let needle_l = needle.trim().to_lowercase();
    if needle_l.is_empty() {
        return "Faltou o texto a procurar.".into();
    }
    let exts: Vec<String> = exts.split([',', ' ']).map(|e| e.trim().trim_start_matches('.').to_lowercase()).filter(|e| !e.is_empty()).collect();
    let (mut hits, mut names, mut total, mut seen) = (Vec::new(), Vec::new(), 0usize, 0usize);
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in entries(&d) {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if p.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) {
                    stack.push(p);
                }
                continue;
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            seen += 1;
            if skip_file(&name) || (!exts.is_empty() && !exts.contains(&ext)) || seen > MAX_FILES {
                continue;
            }
            let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
            if name.to_lowercase().contains(&needle_l) {
                names.push(rel.clone());
            }
            let Some(text) = text_of(&p) else { continue };
            for (i, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&needle_l) {
                    total += 1;
                    if hits.len() < MAX_HITS {
                        hits.push(format!("{rel}:{}: {}", i + 1, clip(line.trim(), 160)));
                    }
                }
            }
        }
    }
    let mut out = format!("PROCURA por \"{needle}\" em {}:\n", root.display());
    if !names.is_empty() {
        out.push_str(&format!("ARQUIVOS COM ESSE NOME:\n{}\n", names.iter().take(20).cloned().collect::<Vec<_>>().join("\n")));
    }
    if hits.is_empty() {
        out.push_str("Nenhuma linha encontrada. Tente outra palavra (o texto que aparece na tela, o nome do componente, da rota ou da classe CSS).\n");
    } else {
        out.push_str(&hits.join("\n"));
        if total > hits.len() {
            out.push_str(&format!("\n[mais {} linhas: refine a procura ou limite a pasta/extensões]", total - hits.len()));
        }
    }
    out
}

fn read(p: &Path, from: Option<usize>, to: Option<usize>) -> String {
    if p.is_dir() {
        return format!("{} é uma pasta: use estrutura.", p.display());
    }
    let Some(text) = text_of(p) else {
        return format!("Não consigo ler {}: não existe, é binário (imagem, fonte) ou passa de 2 MB.{}", p.display(), super::files::near(p));
    };
    let lines: Vec<&str> = text.lines().collect();
    let n = lines.len();
    let a = from.unwrap_or(1).max(1);
    let most = read_lines();
    let b = to.unwrap_or(a + most - 1).min(a + most - 1).min(n);
    let mut out = format!("ARQUIVO: {} ({n} linhas)\n", p.display());
    let minified = lines.iter().any(|l| l.len() > 2000);
    if n > BIG_LINES || minified {
        out.push_str(&format!(
            "AVISO: arquivo muito grande{} — grande demais para você manipular inteiro. Trechos pontuais você ainda pode ler e \
             editar; se a tarefa exigir mexer nele todo, avise o usuário que o arquivo é grande demais para você.\n",
            if minified { " (minificado)" } else { "" }
        ));
    }
    if a > n {
        return format!("{out}O arquivo só tem {n} linhas.");
    }
    for (i, l) in lines[a - 1..b].iter().enumerate() {
        out.push_str(&format!("{:>5}| {}\n", a + i, clip(l, LINE_CHARS)));
    }
    if b < n {
        out.push_str(&format!("[continua: linhas {}–{n}; leia com de/ate, ou use procurar para achar o trecho]\n", b + 1));
    }
    out
}

fn edit(p: &Path, old: &str, new: &str, slot: &Slot) -> String {
    let shown = pretty(p);
    let Some(text) = text_of(p) else {
        return format!("Não consigo abrir {shown}: não existe ou não é texto.{} Para criar, use escrever_arquivo.", super::files::near(p));
    };
    let old = unnumber(old);
    let new = unnumber(new);
    if old.trim().is_empty() {
        return "trecho_antigo está vazio: copie do ler_arquivo o trecho que vai mudar.".into();
    }
    let Some((start, end, new)) = locate(&text, &old, &new) else {
        let n = text.matches(old.as_str()).count();
        if n > 1 {
            let at: Vec<String> = text.match_indices(old.as_str()).take(6).map(|(i, _)| (text[..i].lines().count().max(1)).to_string()).collect();
            return format!("NÃO EDITADO: o trecho aparece {n} vezes (linhas {}). Inclua linhas vizinhas para ele ficar único.", at.join(", "));
        }
        return format!("NÃO EDITADO: não encontrei o trecho em {shown}.{}", super::hint::closest(&text, &old));
    };
    let line = text[..start].lines().count().max(1);
    let what = format!("editar {shown} (linha {line}):  {}  →  {}", squash(&text[start..end]), squash(&new));
    if shell::mode() == shell::Mode::Ask && !shell::approved(&what, slot) {
        note(slot, format!("recusado: {shown}"));
        return format!("O usuário RECUSOU a edição de {shown}. Não tente de novo; pergunte o que ele prefere.");
    }
    let body = format!("{}{}{}", &text[..start], new, &text[end..]);
    if let Err(e) = std::fs::write(p, &body) {
        return format!("Não consegui gravar {shown}: {e}");
    }
    note(slot, format!("editou: {shown}"));
    let last = line + new.lines().count().saturating_sub(1);
    let mut rep = format!("EDITADO: {}. Como ficou:\n", p.display());
    for (i, l) in body.lines().enumerate().skip(line.saturating_sub(3)).take(last + 2 - line.saturating_sub(3)) {
        rep.push_str(&format!("{:>5}| {}\n", i + 1, clip(l, LINE_CHARS)));
    }
    if let Some(e) = super::files::bad_json(p, &body) {
        rep.push_str(&format!("ATENÇÃO: o JSON ficou INVÁLIDO ({e}); corrija com outra edição.\n"));
    }
    rep
}

/// Onde trocar: o trecho exato (uma vez só) ou, se o modelo errou o recuo, as mesmas
/// linhas ignorando espaços no começo (aí o novo trecho ganha o recuo do arquivo).
fn locate(text: &str, old: &str, new: &str) -> Option<(usize, usize, String)> {
    let mut it = text.match_indices(old);
    if let (Some((i, _)), None) = (it.next(), it.next()) {
        // o antigo começa com recuo e o novo não: o novo herda o recuo
        let lead: String = old.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let new = if !lead.is_empty() && !new.starts_with([' ', '\t']) { reindent(new, &lead) } else { new.to_string() };
        return Some((i, i + old.len(), new));
    }
    if text.contains(old) {
        return None; // mais de uma vez
    }
    let want: Vec<&str> = old.lines().map(str::trim).collect();
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let lines: Vec<&str> = text.lines().collect();
    let found: Vec<usize> = (0..lines.len().saturating_sub(want.len() - 1))
        .filter(|&i| want.iter().enumerate().all(|(k, w)| lines[i + k].trim() == *w))
        .collect();
    let [i] = found[..] else { return None };
    let j = i + want.len() - 1;
    let end = starts[j] + lines[j].len();
    let indent: String = lines[i].chars().take_while(|c| c.is_whitespace()).collect();
    Some((starts[i], end, reindent(new, &indent)))
}

/// Dá a `new` o recuo `indent`, mantendo o recuo relativo entre as linhas dele.
fn reindent(new: &str, indent: &str) -> String {
    let base = new.lines().find(|l| !l.trim().is_empty()).map_or(0, |l| l.len() - l.trim_start().len());
    let fixed: Vec<String> = new
        .lines()
        .map(|l| if l.trim().is_empty() { String::new() } else { format!("{indent}{}", &l[base.min(l.len() - l.trim_start().len())..]) })
        .collect();
    fixed.join("\n")
}

/// Tira os números de linha (`   12| `) se o modelo copiou junto do ler_arquivo.
fn unnumber(s: &str) -> String {
    let numbered = |l: &str| l.trim_start().split_once("| ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if s.lines().filter(|l| !l.trim().is_empty()).all(numbered) && s.lines().any(numbered) {
        s.lines().map(|l| l.trim_start().split_once("| ").map_or(l, |(_, r)| r)).collect::<Vec<_>>().join("\n")
    } else {
        s.to_string()
    }
}

fn squash(s: &str) -> String {
    clip(&s.split_whitespace().collect::<Vec<_>>().join(" "), 60)
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    format!("{}…", s.chars().take(max).collect::<String>())
}
