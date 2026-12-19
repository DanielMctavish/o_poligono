//! O painel de terminal: enquanto o Polígono roda um comando, a parte de
//! baixo da tela mostra o comando, as últimas linhas da saída ao vivo e uma
//! barra de progresso (a porcentagem real quando a saída diz; senão, uma
//! barra que corre). Some uns segundos depois que o comando termina.

use std::fmt::Write;
use std::time::Duration;

use crate::canvas::Dims;
use crate::llm::console::{seconds, Console, DIM as FAINT, NEW, OLD};
use crate::state::State;

const BG: [u8; 3] = [16, 19, 26];
const EDGE: [u8; 3] = [78, 88, 108];
const TEXT: [u8; 3] = [196, 202, 212];
const DIM: [u8; 3] = [120, 128, 142];
const GREEN: [u8; 3] = [90, 220, 130];
const RED: [u8; 3] = [235, 95, 95];
const YELLOW: [u8; 3] = [230, 200, 95];
/// Quanto tempo o painel fica depois que o comando termina.
const LINGER: Duration = Duration::from_millis(2500);

/// O console a mostrar agora, se houver.
fn current(st: &State) -> Option<Console> {
    if !st.llm.busy() {
        return None;
    }
    st.llm.console().filter(|c| c.done.as_ref().is_none_or(|(_, at)| at.elapsed() < LINGER))
}

/// Desenha o painel por cima das últimas linhas da área (em `out`, depois do quadro).
pub fn draw(st: &State, d: &Dims, out: &mut String) {
    if let Some(c) = current(st) {
        render(&c, d, out);
    }
}

fn render(c: &Console, d: &Dims, out: &mut String) {
    // o painel de trabalho (código sendo escrito) é mais alto que o do terminal
    let h = if c.tall { (d.hi / 3).clamp(8, 16) } else { (d.hi / 4).clamp(6, 10) }.min(d.hi);
    let w = d.wi.saturating_sub(4);
    if w < 30 {
        return;
    }
    let (top, left) = (d.hi + 2 - h, 3); // linha e coluna (1-based) do canto de cima
    let row = |i: usize, out: &mut String| {
        let _ = write!(out, "\x1b[{};{}H", top + i, left);
    };
    // moldura de cima, com o comando
    row(0, out);
    let title: String = c.title.chars().take(w.saturating_sub(6)).collect();
    paint(out, EDGE, "╭─ ");
    let _ = write!(out, "\x1b[1m");
    paint(out, TEXT, &title);
    let _ = write!(out, "\x1b[22m");
    paint(out, EDGE, &format!(" {}╮", "─".repeat(w.saturating_sub(title.chars().count() + 5))));
    // a saída: as últimas linhas
    let body = h - 3;
    let lines = c.tail(body);
    for i in 0..body {
        row(1 + i, out);
        paint(out, EDGE, "│ ");
        // as linhas ficam embaixo, perto da barra (a mais nova por último)
        let text = (i + lines.len()).checked_sub(body).and_then(|j| lines.get(j)).copied().unwrap_or("");
        let mark = text.chars().next().filter(|m| [OLD, NEW, FAINT].contains(m));
        let text = mark.map_or(text, |m| &text[m.len_utf8()..]);
        let text: String = text.replace('\t', "  ").chars().take(w - 4).collect();
        let low = text.to_lowercase();
        let color = if let Some(m) = mark {
            if m == OLD { RED } else if m == NEW { GREEN } else { DIM }
        } else if c.tall {
            TEXT // código sendo escrito: "error" no meio do código não é erro
        } else if low.contains("err") || low.contains("fatal") || low.contains("failed") {
            RED
        } else if low.contains("warn") || low.contains("deprecated") {
            YELLOW
        } else {
            TEXT
        };
        paint(out, color, &format!("{text:<width$}", width = w - 4));
        paint(out, EDGE, " │");
    }
    // a barra de progresso e o estado
    row(h - 2, out);
    paint(out, EDGE, "│ ");
    let bar_w = (w / 3).clamp(10, 40);
    let (bar, label) = progress(c, bar_w);
    let _ = write!(out, "\x1b[48;2;{};{};{}m", BG[0], BG[1], BG[2]);
    out.push_str(&bar);
    let label: String = label.chars().take(w.saturating_sub(bar_w + 5)).collect();
    let rest = w.saturating_sub(bar_w + 5);
    let color = if c.done.as_ref().is_some_and(|(l, _)| l.starts_with("falhou")) { RED } else { DIM };
    paint(out, color, &format!(" {label:<rest$}"));
    paint(out, EDGE, " │");
    // moldura de baixo, com o tempo
    row(h - 1, out);
    let time = format!(" {} ", seconds(c.started.elapsed().as_secs_f64()));
    let time = if c.done.is_some() { String::new() } else { time };
    paint(out, EDGE, &format!("╰{}{}╯", "─".repeat(w.saturating_sub(time.chars().count() + 2)), time));
    out.push_str("\x1b[0m");
}

/// A barra (já colorida) e o texto ao lado: porcentagem e etapa, ou o resultado.
fn progress(c: &Console, n: usize) -> (String, String) {
    let mut s = String::new();
    let cell = |s: &mut String, on: bool| {
        let col = if on { GREEN } else { [44, 50, 62] };
        let _ = write!(s, "\x1b[38;2;{};{};{}m{}", col[0], col[1], col[2], if on { '█' } else { '░' });
    };
    if let Some((label, _)) = &c.done {
        let ok = !label.starts_with("falhou") && !label.starts_with("interrompido");
        for i in 0..n {
            cell(&mut s, ok || i < (c.progress.unwrap_or(0.0) * n as f64) as usize);
        }
        return (s, label.clone());
    }
    match c.progress {
        Some(p) => {
            let k = (p * n as f64).round() as usize;
            for i in 0..n {
                cell(&mut s, i < k);
            }
            (s, format!("{:>3.0}%  {}", p * 100.0, c.step))
        }
        None => {
            // sem número na saída: um bloco que vai e volta (está trabalhando)
            let t = c.started.elapsed().as_secs_f64();
            let span = n.saturating_sub(6).max(1) as f64;
            let at = ((t * 0.8).rem_euclid(2.0) - 1.0).abs() * span;
            for i in 0..n {
                cell(&mut s, (i as f64) >= at && (i as f64) < at + 6.0);
            }
            (s, if c.step.is_empty() { "trabalhando...".into() } else { c.step.clone() })
        }
    }
}

fn paint(out: &mut String, fg: [u8; 3], text: &str) {
    let _ = write!(out, "\x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m{text}", BG[0], BG[1], BG[2], fg[0], fg[1], fg[2]);
}
