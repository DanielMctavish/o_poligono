//! Terminal: modo raw, moldura, barra de status e restauração ao sair.

mod panel;

use std::fmt::Write as _;
use std::io::{self, Write};

use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::{cursor, execute, terminal};

use crate::canvas::{Buffers, Dims};
use crate::config::{MIN_COLS, MIN_ROWS, STAGES, TITLE};
use crate::gfx;
use crate::state::State;

pub fn restore_terminal() {
    let mut o = io::stdout();
    if gfx::supported() {
        let _ = o.write_all(gfx::CLEAR_IMAGES.as_bytes());
    }
    let _ = o.write_all(b"\x1b[?7h");
    let _ = execute!(o, DisableMouseCapture, cursor::Show, terminal::LeaveAlternateScreen);
    let _ = terminal::disable_raw_mode();
}

/// Liga o modo de apresentação; desfaz tudo no `Drop`, até em caso de erro.
pub struct TermGuard;

impl TermGuard {
    pub fn new() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut o = io::stdout();
        execute!(o, terminal::EnterAlternateScreen, EnableMouseCapture, cursor::Hide)?;
        o.write_all(b"\x1b[?7l")?; // sem quebra automática de linha
        Ok(TermGuard)
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Monta o quadro inteiro (moldura + linhas + status) em `out`, reaproveitado.
pub fn compose(st: &State, b: &Buffers, threads: usize, out: &mut String) {
    let d = &b.d;
    out.clear();
    out.push_str("\x1b[?2026h");
    if st.clear {
        out.push_str("\x1b[2J");
        if st.gfx {
            out.push_str(gfx::CLEAR_IMAGES);
        }
    }
    let image = st.stage == 8 && st.gfx;

    let title_len = TITLE.chars().count();
    let _ = write!(out, "\x1b[1;1H┌─\x1b[1m{TITLE}\x1b[0m");
    push_repeat(out, '─', d.wi.saturating_sub(title_len + 1));
    out.push('┐');
    if image {
        // etapa 8: só as laterais da moldura; o miolo é a imagem
        for row in 2..d.hi + 2 {
            let _ = write!(out, "\x1b[{row};1H│\x1b[{row};{}H│", d.cols);
        }
        out.push_str("\x1b[2;2H");
        out.push_str(&b.hd.seq);
    } else {
        for (i, l) in b.lines.iter().enumerate() {
            let _ = write!(out, "\x1b[{};1H{}", i + 2, l);
        }
        for (row, col, text, [r, g, bl]) in &b.notes {
            let text: String = text.chars().take(d.wi - col).collect();
            let _ = write!(out, "\x1b[{};{}H\x1b[1;38;2;{r};{g};{bl}m{text}\x1b[0m", row + 2, col + 2);
        }
    }
    panel::draw(st, d, out); // o terminal do Polígono, ao vivo, por cima da parte de baixo
    let _ = write!(out, "\x1b[{};1H└", d.hi + 2);
    push_repeat(out, '─', d.wi);
    out.push('┘');

    let _ = write!(out, "\x1b[{};1H", d.hi + 3);
    push_status(st, d, threads, out);
    out.push_str("\x1b[?2026l");
}

fn push_status(st: &State, d: &Dims, threads: usize, out: &mut String) {
    if let Some(cmd) = st.llm.pending() {
        let line = format!(" ⚠ o Polígono quer {cmd}   (Enter aprova · a aprova tudo nesta resposta · Esc recusa)");
        return push_padded(out, &line, d.cols);
    }
    if st.booting() {
        let line = format!(" ◆ o Polígono está se formando: carregando a LLM… {}s   (enter libera quando ele se completar · q sai)", st.boot_secs());
        return push_padded(out, &line, d.cols);
    }
    if let Some(q) = &st.typing {
        let memory = match st.llm.turns() {
            0 => String::new(),
            n => format!(" [lembra {n}]"),
        };
        let line = format!(" › pergunte ao Polígono{memory}: {q}█   (Enter envia · Esc cancela · n nova conversa)");
        return push_padded(out, &line, d.cols);
    }
    if let Some(ch) = st.chart.as_ref().filter(|c| c.showing()) {
        let line = format!(" gráfico: {} │ enter pergunta · esc volta ao cubo · q sai", ch.title);
        return push_padded(out, &line, d.cols);
    }
    if let Some(s) = &st.sand {
        let (a, z, n) = s.position();
        let now = if !s.finished() { "escrevendo em areia…" } else { "pronto" };
        let esc = if st.llm.busy() { "esc interrompe" } else { "esc volta ao cubo" };
        let line = format!(
            " {} palavras · linhas {a}–{z} de {n} · {now} │ enter pergunta · {esc} · q sai",
            s.words()
        );
        return push_padded(out, &line, d.cols);
    }
    let mode = if st.parallel { format!("{threads} threads") } else { "1 thread".to_string() };
    let note = match (st.stage == 8 && !st.gfx, cfg!(target_os = "linux")) {
        (true, true) => " (terminal sem imagens: mostrando a 7 · ./instalar-graficos resolve)",
        (true, false) => " (terminal sem imagens: mostrando a 7)",
        _ => "",
    };
    let bevel = if st.stage >= 7 { format!(" · chanfro {:.0}%", st.bevel_size() * 100.0) } else { String::new() };
    let bevel = if st.paused { format!("{bevel} · pausado") } else { bevel };
    let bevel = match st.llm.notes.last().filter(|_| st.llm.busy()) {
        Some(n) => format!("{bevel} · {n}…"),
        None if st.llm.busy() => format!("{bevel} · pensando…"),
        None => bevel,
    };
    let gpu = crate::llm::gpu::badge().map_or(String::new(), |g| format!(" │ {g}"));
    let status = format!(
        " {}/{} {}{}{} │ {:.1} ms · {}{gpu} │ enter pergunta · q sai",
        st.stage,
        STAGES.len(),
        STAGES[st.stage - 1],
        note,
        bevel,
        st.ms,
        mode,
    );
    push_padded(out, &status, d.cols);
}

/// Escreve `text` cortado/completado para ocupar exatamente `cols` colunas.
fn push_padded(out: &mut String, text: &str, cols: usize) {
    let mut n = 0;
    for ch in text.chars().take(cols) {
        out.push(ch);
        n += 1;
    }
    push_repeat(out, ' ', cols - n);
}

fn push_repeat(out: &mut String, ch: char, n: usize) {
    out.extend(std::iter::repeat(ch).take(n));
}

pub fn too_small(d: &Dims, clear: bool, out: &mut String) {
    out.clear();
    if clear {
        out.push_str("\x1b[2J");
    }
    let _ = write!(
        out,
        "\x1b[H\x1b[2KTerminal pequeno demais ({}×{}). Aumente a janela: mínimo {}×{}. (q sai)",
        d.cols, d.rows, MIN_COLS, MIN_ROWS
    );
}
