//! Material de consulta do Polígono (`skills/`): arquivos `.rs` (ou `.md`)
//! divididos em lições. Cada lição começa numa linha `// # Título` (ou `# Título`
//! no markdown). A cada pergunta, as lições mais relevantes (BM25) entram no
//! contexto da LLM: é o "subtreinamento" que complementa o que o modelo já sabe.
//! Os arquivos são relidos a cada pergunta, então editar a pasta vale na hora.

use std::path::{Path, PathBuf};

use super::text;

/// Até quanto material entra por pergunta (~1200 tokens).
const BUDGET: usize = 3600;
/// Uma lição só entra se a nota dela for pelo menos esta fração da melhor.
const RELATIVE: f64 = 0.45;

struct Lesson {
    source: String, // ex.: dev/ownership.rs
    title: String,
    text: String,
}

/// Pasta das skills: `O_POLIGONO_SKILLS` ou `skills/` ao lado do Cargo.toml.
fn dir() -> PathBuf {
    std::env::var("O_POLIGONO_SKILLS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/skills")))
}

fn walk(path: &Path, root: &Path, out: &mut Vec<Lesson>) {
    let Ok(entries) = std::fs::read_dir(path) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, root, out);
            continue;
        }
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        let readme = p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("readme"));
        if readme || !matches!(ext, "rs" | "md" | "txt" | "css" | "html" | "js" | "jsx" | "ts" | "tsx") {
            continue;
        }
        let Ok(body) = std::fs::read_to_string(&p) else { continue };
        let source = p.strip_prefix(root).unwrap_or(&p).display().to_string();
        split(&source, &body, out);
    }
}

/// Uma lição por título; o que vem antes do primeiro título é ignorado
/// (cabeçalho do arquivo).
fn split(source: &str, body: &str, out: &mut Vec<Lesson>) {
    let mut cur: Option<Lesson> = None;
    for line in body.lines() {
        let t = line.trim_start();
        let css = t.strip_prefix("/* # ").map(|x| x.trim_end().trim_end_matches("*/")) // lições em .css
            .or_else(|| t.strip_prefix("<!-- # ").map(|x| x.trim_end().trim_end_matches("-->"))); // e em .html
        let title = t.strip_prefix("// # ").or_else(|| t.strip_prefix("//! # ")).or_else(|| t.strip_prefix("# ")).or(css);
        if let Some(title) = title {
            out.extend(cur.take());
            cur = Some(Lesson { source: source.to_string(), title: title.trim().to_string(), text: String::new() });
            continue;
        }
        if let Some(l) = cur.as_mut() {
            l.text.push_str(line);
            l.text.push('\n');
        }
    }
    out.extend(cur);
}

/// O texto explicativo da lição: num .rs/.js/.ts, os comentários `//`; num .css, os
/// `/* */`; nos outros, tudo.
fn prose_of(l: &Lesson) -> String {
    if l.source.ends_with(".css") || l.source.ends_with(".html") {
        let (open, close) = if l.source.ends_with(".css") { ("/*", "*/") } else { ("<!--", "-->") };
        let mut out = String::new();
        for part in l.text.split(open).skip(1) {
            out.push_str(part.split(close).next().unwrap_or(""));
            out.push('\n');
        }
        return out;
    }
    let slashes = [".rs", ".js", ".jsx", ".ts", ".tsx"]; // comentários com //
    if !slashes.iter().any(|e| l.source.ends_with(e)) {
        return l.text.clone();
    }
    l.text.lines().filter_map(|x| x.trim_start().strip_prefix("//")).collect::<Vec<_>>().join("\n")
}

/// Uma área de skills/ para o mapa: pasta, força (0–1, se medida) e os ramos
/// (arquivo de lição: nome, lições, força antes/depois do treino).
pub struct Area {
    pub name: String,
    pub strength: Option<f64>,
    pub branches: Vec<(String, usize, Option<(f64, f64)>)>,
}

/// As áreas de skills/, com a força tirada de `skills/placar.json`:
/// {"css": {"teoria": [acertos, total], "pratica": [pontos, máximo], "ramos": {"grid": [antes, depois, perguntas]}}}.
pub fn inventory() -> Vec<Area> {
    let root = dir();
    let mut lessons = Vec::new();
    walk(&root, &root, &mut lessons);
    let score: serde_json::Value = std::fs::read_to_string(root.join("placar.json")).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut out: Vec<Area> = Vec::new();
    for l in &lessons {
        let rest = l.source.strip_prefix("dev/").unwrap_or(&l.source);
        let (area, file) = rest.split_once('/').unwrap_or((rest, rest));
        let file = file.rsplit_once('.').map_or(file, |f| f.0).to_string();
        let i = out.iter().position(|a| a.name == area).unwrap_or_else(|| {
            out.push(Area { name: area.to_string(), strength: None, branches: Vec::new() });
            out.len() - 1
        });
        match out[i].branches.iter_mut().find(|b| b.0 == file) {
            Some(b) => b.1 += 1,
            None => out[i].branches.push((file, 1, None)),
        }
    }
    for a in &mut out {
        let s = &score[a.name.as_str()];
        let part = |k: &str| Some(s[k][0].as_f64()? / s[k][1].as_f64().filter(|t| *t > 0.0)?);
        let parts: Vec<f64> = [part("teoria"), part("pratica")].into_iter().flatten().collect();
        a.strength = (!parts.is_empty()).then(|| parts.iter().sum::<f64>() / parts.len() as f64);
        for (name, v) in s["ramos"].as_object().into_iter().flatten() {
            let ba = (v[0].as_f64(), v[1].as_f64());
            let ba = match ba { (Some(x), Some(y)) => Some((x, y)), _ => None };
            match a.branches.iter_mut().find(|b| &b.0 == name) {
                Some(b) => b.2 = ba,
                None => a.branches.push((name.clone(), 0, ba)), // perguntas sem lição própria ("geral")
            }
        }
        // o mais forte agora em cima; empate: o que mais cresceu no treino
        a.branches.sort_by(|x, y| {
            let key = |b: &(String, usize, Option<(f64, f64)>)| b.2.map_or((-1.0, 0.0), |(b0, b1)| (b1, b1 - b0));
            key(y).partial_cmp(&key(x)).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    out
}

/// Receita de tarefa (passos com as ferramentas), e não explicação: só entra quando é tarefa.
fn recipe(l: &Lesson) -> bool {
    ["editar_arquivo", "ler_arquivo", "escrever_arquivo", "iniciar_servidor", "estrutura →", "estrutura ->"]
        .iter().any(|t| l.text.contains(t) || l.title.contains(t))
}

/// As lições relevantes para a pergunta, já formatadas, e de onde vieram.
/// Com assunto conhecido, só as pastas dele (`dev/react/`...) entram na busca.
pub fn consult(question: &str, scope: &super::scope::Scope) -> (String, Vec<String>) {
    let root = dir();
    let mut lessons = Vec::new();
    walk(&root, &root, &mut lessons);
    if !scope.domains.is_empty() {
        lessons.retain(|l| scope.domains.iter().any(|d| l.source.starts_with(&format!("dev/{d}/"))));
    }
    if !scope.task {
        lessons.retain(|l| !recipe(l));
    }
    let terms = text::tokens(question);
    if lessons.is_empty() || terms.is_empty() {
        return (String::new(), Vec::new());
    }
    // o título conta em dobro (ele resume a lição); do corpo, só a explicação:
    // palavras do código (let, string, fn) puxariam lições erradas
    let docs: Vec<String> = lessons.iter().map(|l| format!("{0} {0} {1}", l.title, prose_of(l))).collect();
    let ranked = text::rank(&terms, &[], &[], &docs);
    // uma palavra solta em comum não basta. Termos que estão em quase toda
    // lição ("rust") não contam; a lição precisa casar ~30% dos outros (mín. 2).
    let words: Vec<std::collections::HashSet<String>> = docs.iter().map(|d| text::tokens(d).into_iter().collect()).collect();
    let mut distinct = terms.clone();
    distinct.sort();
    distinct.dedup();
    let common = |t: &String| words.iter().filter(|w| w.contains(t)).count() * 5 > words.len() * 2; // > 40%
    let telling: Vec<&String> = distinct.iter().filter(|t| !common(t)).collect();
    let need = telling.len().min(2).max((telling.len() * 3).div_ceil(10));
    let ranked: Vec<(usize, f64)> = ranked
        .into_iter()
        .filter(|&(i, _)| need > 0 && telling.iter().filter(|t| words[i].contains(**t)).count() >= need)
        .collect();
    let Some(&(_, best)) = ranked.first() else { return (String::new(), Vec::new()) };
    let desk = super::os::desktop().display().to_string();
    let (mut out, mut sources) = (String::new(), Vec::new());
    for (i, score) in ranked {
        let l = &lessons[i];
        let body = l.text.trim().replace("<desktop>", &desk).replace("~/Desktop", &desk);
        let piece = format!("--- {} ({})\n{}\n", l.title, l.source, body);
        if score < best * RELATIVE || out.len() + piece.len() > BUDGET {
            if out.is_empty() && piece.len() > BUDGET {
                out.push_str(&piece[..floor(&piece, BUDGET)]); // lição enorme: entra o começo
                sources.push(format!("{} › {}", l.source, l.title));
            }
            continue;
        }
        out.push_str(&piece);
        sources.push(format!("{} › {}", l.source, l.title));
    }
    (out, sources)
}

/// Maior índice ≤ `i` que cai numa fronteira de caractere.
fn floor(s: &str, i: usize) -> usize {
    (0..=i.min(s.len())).rev().find(|&k| s.is_char_boundary(k)).unwrap_or(0)
}
