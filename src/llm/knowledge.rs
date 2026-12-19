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
        if readme || !matches!(ext, "rs" | "md" | "txt") {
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
        let title = t.strip_prefix("// # ").or_else(|| t.strip_prefix("//! # ")).or_else(|| t.strip_prefix("# "));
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

/// O texto explicativo da lição: num .rs, os comentários; nos outros, tudo.
fn prose_of(l: &Lesson) -> String {
    if !l.source.ends_with(".rs") {
        return l.text.clone();
    }
    l.text.lines().filter_map(|x| x.trim_start().strip_prefix("//")).collect::<Vec<_>>().join("\n")
}

/// As lições relevantes para a pergunta, já formatadas, e de onde vieram.
pub fn consult(question: &str) -> (String, Vec<String>) {
    let root = dir();
    let mut lessons = Vec::new();
    walk(&root, &root, &mut lessons);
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
    let (mut out, mut sources) = (String::new(), Vec::new());
    for (i, score) in ranked {
        let l = &lessons[i];
        let piece = format!("--- {} ({})\n{}\n", l.title, l.source, l.text.trim());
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
