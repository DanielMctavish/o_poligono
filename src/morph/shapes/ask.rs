//! O pedido de aprovação em partículas: a pergunta grande ("Posso executar?")
//! e, embaixo, menor, do que se trata (o comando, o arquivo, o endereço),
//! com maiúsculas e minúsculas como são.

use super::super::text_in;
use super::Pts;
use crate::canvas::Dims;
use crate::font;
use crate::light::Scheme;

/// A pergunta curta para cada tipo de pedido (os textos vêm de shell, files,
/// project, servers e net).
pub fn question(p: &str) -> &'static str {
    match p {
        p if p.starts_with("executar") => "Posso executar?",
        p if p.starts_with("apagar") => "Posso apagar?",
        p if p.starts_with("criar") => "Posso criar?",
        p if p.starts_with("SOBRESCREVER") => "Posso substituir?",
        p if p.starts_with("editar") => "Posso editar?",
        p if p.starts_with("ler") => "Posso ler?",
        p if p.starts_with("iniciar") => "Posso iniciar?",
        p if p.starts_with("abrir") => "Posso abrir?",
        p if p.starts_with("clicar") => "Posso clicar?",
        p if p.starts_with("digitar") => "Posso digitar?",
        _ => "Posso continuar?",
    }
}

/// Do que se trata, curto: o comando, o arquivo (e a linha), o endereço.
pub fn detail(p: &str) -> String {
    let after = p.split_once(":  ").map_or(p, |(_, r)| r).trim();
    let text = match p {
        p if p.starts_with("criar") || p.starts_with("SOBRESCREVER") => match after.split_once("  (") {
            Some((path, rest)) => format!("{} ({}", short(path), rest.trim()),
            None => short(after),
        },
        p if p.starts_with("editar ") => {
            let head = p["editar ".len()..].split_once(":  ").map_or(p, |(h, _)| h);
            let (path, line) = head.split_once(" (").map_or((head, ""), |(a, b)| (a, b));
            let change = after.replace("  →  ", " -> ");
            format!("{} ({}: {}", short(path), line, clip(&change, 60))
        }
        p if p.starts_with("iniciar") => match after.split_once("  (em ") {
            Some((cmd, dir)) => format!("{cmd} em {}", short(dir.trim_end_matches(')'))),
            None => after.to_string(),
        },
        p if p.starts_with("ler") => short(after),
        p if p.starts_with("apagar") => match after.split_once("  (") {
            Some((path, rest)) => format!("{} ({}", short(path), rest.trim()),
            None => short(after),
        },
        p if p.starts_with("clicar em ") => p["clicar em ".len()..].trim_end_matches(" no navegador").to_string(),
        p if p.starts_with("digitar ") => p["digitar ".len()..].replace(" do navegador", ""),
        _ => after.to_string(),
    };
    clip(&text, 110)
}

/// Caminho longo: só as três últimas partes.
fn short(path: &str) -> String {
    let parts: Vec<&str> = path.trim().split('/').collect();
    if parts.len() <= 4 {
        return path.trim().to_string();
    }
    format!(".../{}", parts[parts.len() - 3..].join("/"))
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    format!("{}...", s.chars().take(max).collect::<String>())
}

/// A pergunta com um brilho que passa e, embaixo, o detalhe mais apagado.
pub fn render(d: &Dims, (gw, gh, step): (usize, usize, usize), scheme: Scheme, q: &str, detail: &str, t: f64) -> Pts {
    let spacing = [step as f64 / gw as f64, step as f64 / gh as f64];
    let title_box = if detail.is_empty() { [0.07, 0.1, 0.86, 0.8] } else { [0.07, 0.12, 0.86, 0.4] };
    let (pts, colors) = text_in(d, spacing, scheme, font::layout(q, 16), title_box);
    let mut out: Pts = pts
        .into_iter()
        .zip(colors)
        .map(|(p, c)| {
            let g = 0.6 * (p[0] * 9.0 - t * 3.0).sin().max(0.0).powi(4);
            (p, c.map(|v| v + (255.0 - v) * g))
        })
        .collect();
    if !detail.is_empty() {
        let layout = font::layout_as(detail, 44, false);
        let lines = ((layout.2 + 3.0) / 13.0).round().max(1.0);
        let (pts, colors) = text_in(d, spacing, scheme, layout, [0.06, 0.6, 0.88, (0.085 * lines).min(0.3)]);
        out.extend(pts.into_iter().zip(colors).map(|(p, c)| (p, c.map(|v| v * 0.85))));
    }
    out
}
