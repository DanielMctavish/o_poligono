//! Terminal: modo raw, moldura, barra de status e restauração ao sair.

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
    }
    let _ = write!(out, "\x1b[{};1H└", d.hi + 2);
    push_repeat(out, '─', d.wi);
    out.push('┘');

    let _ = write!(out, "\x1b[{};1H", d.hi + 3);
    push_status(st, d, threads, out);
    out.push_str("\x1b[?2026l");
}

fn push_status(st: &State, d: &Dims, threads: usize, out: &mut String) {
    if let Some(q) = &st.typing {
        let line = format!(" › pergunte ao Polígono: {q}█   (Enter envia · vazio = Hello world · Esc cancela)");
        return push_padded(out, &line, d.cols);
    }
    let mode = if st.parallel { format!("{threads} threads") } else { "1 thread".to_string() };
    let note = if st.stage == 8 && !st.gfx { " (terminal sem imagens: mostrando a 7)" } else { "" };
    let bevel = if st.stage >= 7 { format!(" · chanfro {:.0}%", st.bevel_size() * 100.0) } else { String::new() };
    let bevel = if st.paused { format!("{bevel} · pausado") } else { bevel };
    let bevel = if st.llm.busy() { format!("{bevel} · pensando…") } else { bevel };
    let status = format!(
        " {}/{} {}{}{} │ {:.1} ms · {} │ 1-{} etapas · arrasta · scroll · espaço pausa · c cor · b chanfro · enter pergunta · +/- zoom · m threads · q sai",
        st.stage,
        STAGES.len(),
        STAGES[st.stage - 1],
        note,
        bevel,
        st.ms,
        mode,
        STAGES.len(),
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
