//! Instruções fixas (`instrucoes/`): o que o Polígono precisa saber de um assunto
//! (um sistema, um cliente), e não treino. Cada arquivo começa com uma linha
//! `gatilhos: a, b, c d` e entra INTEIRO no contexto quando a pergunta (ou uma das
//! duas anteriores, para "e a listagem?") cita um gatilho, ou quando o projeto
//! aberto tem o nome do arquivo no caminho (instrucoes/angelcor.md ↔ .../angelcor-api).
//! Relidos a cada pergunta: editar o arquivo vale na hora.

use std::path::{Path, PathBuf};

use super::text;

/// Pasta das instruções: `O_POLIGONO_INSTRUCOES` ou `instrucoes/` ao lado do Cargo.toml.
fn dir() -> PathBuf {
    std::env::var("O_POLIGONO_INSTRUCOES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/instrucoes")))
}

/// Quanto cabe (letras): ~6 mil com 8192 de contexto, ~18 mil com 24576.
fn room() -> usize {
    super::prompt::ctx() * 3 / 4
}

/// As instruções que valem para esta pergunta (texto pronto) e de onde vieram.
pub fn of(question: &str, history: &[(String, String)], project: Option<&Path>) -> (String, Vec<String>) {
    let mut asked = vec![question.to_string()];
    asked.extend(history.iter().rev().take(2).map(|(q, _)| q.clone()));
    let said: Vec<String> = asked.iter().map(|q| format!(" {} ", text::words(q).join(" "))).collect();
    let place = project.map(|p| text::normalize(&p.display().to_string())).unwrap_or_default();
    let Ok(rd) = std::fs::read_dir(dir()) else { return (String::new(), Vec::new()) };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    files.sort();
    let (mut out, mut sources) = (String::new(), Vec::new());
    for p in files {
        let Ok(body) = std::fs::read_to_string(&p) else { continue };
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        let (first, rest) = body.split_once('\n').unwrap_or((&body, ""));
        let Some(keys) = first.trim().strip_prefix("gatilhos:") else { continue };
        let hit = keys.split(',').map(|k| text::words(k).join(" ")).filter(|k| !k.is_empty())
            .any(|k| said.iter().any(|s| s.contains(&format!(" {k} "))));
        if !hit && (stem.is_empty() || !place.contains(&stem)) {
            continue;
        }
        let rest = rest.trim();
        let left = room().saturating_sub(out.len());
        if left < 500 {
            break;
        }
        let cut = if rest.len() > left { &rest[..floor(rest, left)] } else { rest };
        out.push_str(&format!("=== {stem} (instrucoes/{stem}.md)\n{cut}\n"));
        sources.push(format!("instrucoes/{stem}.md"));
    }
    (out, sources)
}

/// Maior índice ≤ `i` que cai numa fronteira de caractere.
fn floor(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entra_pelo_gatilho_pelo_historico_e_pelo_projeto() {
        let d = std::env::temp_dir().join(format!("poligono-instrucoes-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("angelcor.md"), "gatilhos: angelcor, contrato\n# Contratos\nstatus: rascunho → ativo\n").unwrap();
        std::env::set_var("O_POLIGONO_INSTRUCOES", &d);
        assert!(of("como crio um Contrato?", &[], None).0.contains("rascunho"));
        assert!(of("e a listagem?", &[("fluxo da AngelCor".into(), "...".into())], None).0.contains("rascunho"));
        assert!(of("ajusta a rota", &[], Some(Path::new("/home/x/angelcor-api"))).0.contains("rascunho"));
        assert!(of("como centralizar uma div?", &[], None).0.is_empty());
        std::fs::remove_dir_all(&d).ok();
    }
}
