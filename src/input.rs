//! Teclado, mouse e redimensionamento.

use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use crate::canvas::{Buffers, Dims};
use crate::config::{DRAG_K, STAGES};

const MAX_QUESTION: usize = 120;
use crate::state::State;

pub enum Flow {
    Continue,
    Quit,
}

pub fn handle(st: &mut State, b: &mut Buffers, ev: Event) -> Flow {
    match ev {
        Event::Key(k) if k.kind == KeyEventKind::Press => {
            if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                return Flow::Quit;
            }
            if st.typing.is_some() {
                type_key(st, b, k.code); // digitando: as teclas viram texto
                return Flow::Continue;
            }
            match k.code {
                KeyCode::Char(c) if c.is_ascii_digit() => {
                    let n = c as usize - '0' as usize;
                    if (1..=STAGES.len()).contains(&n) {
                        st.set_stage(n);
                    }
                }
                KeyCode::Char('q') | KeyCode::Esc => return Flow::Quit,
                KeyCode::Char(' ') => st.toggle_pause(),
                KeyCode::Char('c') => st.cycle_color(),
                KeyCode::Char('b') => st.cycle_bevel(),
                KeyCode::Enter => st.on_enter(),
                KeyCode::Char('+') | KeyCode::Char('=') => st.set_zoom(st.zoom * 1.1),
                KeyCode::Char('-') => st.set_zoom(st.zoom / 1.1),
                KeyCode::Char('m') => st.toggle_parallel(),
                _ => {}
            }
        }
        Event::Mouse(me) => mouse(st, b, me),
        Event::Resize(..) => {
            if let Ok(d) = Dims::query() {
                *b = Buffers::new(d);
            }
            st.dirty = true;
            st.clear = true;
        }
        _ => {}
    }
    Flow::Continue
}

/// Quadro a quadro: rotação, suavização e a resposta da LLM.
pub fn tick(st: &mut State, b: &Buffers) {
    st.advance();
    st.smooth();
    st.poll_llm(&b.d, (b.hd.w, b.hd.h));
}

fn type_key(st: &mut State, b: &Buffers, code: KeyCode) {
    let Some(buf) = st.typing.as_mut() else { return };
    match code {
        KeyCode::Enter => st.submit(&b.d, (b.hd.w, b.hd.h)),
        KeyCode::Esc => st.typing = None,
        KeyCode::Backspace => {
            buf.pop();
        }
        KeyCode::Char(c) if buf.chars().count() < MAX_QUESTION => buf.push(c),
        _ => {}
    }
    st.dirty = true;
}

fn mouse(st: &mut State, b: &Buffers, me: MouseEvent) {
    let (x, y) = (me.column as i32, me.row as i32);
    match me.kind {
        MouseEventKind::ScrollUp => st.set_zoom(st.zoom * 1.1),
        MouseEventKind::ScrollDown => st.set_zoom(st.zoom / 1.1),
        MouseEventKind::Down(MouseButton::Left) => {
            st.mouse.pressed = true;
            st.mouse.moved = false;
            st.mouse.down = (x, y);
            st.mouse.last = (x, y);
            st.mouse.last_move = Instant::now();
            st.dragging = true;
            st.vel = [0.0; 2];
        }
        MouseEventKind::Drag(MouseButton::Left) if st.mouse.pressed => drag(st, x, y),
        MouseEventKind::Up(MouseButton::Left) => {
            if st.dragging && st.mouse.last_move.elapsed() > Duration::from_millis(120) {
                st.vel = [0.0; 2];
            }
            st.dragging = false;
            if st.mouse.pressed && !st.mouse.moved && hit_cube(b, x, y) {
                st.cycle_color();
            }
            st.mouse.pressed = false;
        }
        _ => {}
    }
}

fn drag(st: &mut State, x: i32, y: i32) {
    let (dx, dy) = (x - st.mouse.last.0, y - st.mouse.last.1);
    if dx == 0 && dy == 0 {
        return;
    }
    let now = Instant::now();
    let dt = (now - st.mouse.last_move).as_secs_f64().max(0.008);
    st.mouse.last_move = now;
    st.mouse.last = (x, y);
    if (x - st.mouse.down.0).abs() + (y - st.mouse.down.1).abs() > 1 {
        st.mouse.moved = true;
    }
    if st.dragging && !st.morph.active() {
        let ay = dx as f64 * DRAG_K;
        let ax = -(dy as f64) * 2.0 * DRAG_K;
        st.pend[1] += ay;
        st.pend[0] += ax;
        st.vel[1] = (0.6 * st.vel[1] + 0.4 * (ay / dt)).clamp(-8.0, 8.0);
        st.vel[0] = (0.6 * st.vel[0] + 0.4 * (ax / dt)).clamp(-8.0, 8.0);
    }
}

/// Coluna/linha 0 é a moldura; aceita 1 célula de tolerância (etapas de pontos).
fn hit_cube(b: &Buffers, col: i32, row: i32) -> bool {
    let (cx, cy) = (col - 1, row - 1);
    (-1..=1).any(|dy| (-1..=1).any(|dx| b.covered(cx + dx, cy + dy)))
}
