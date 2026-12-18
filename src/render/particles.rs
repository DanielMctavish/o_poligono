//! Desenha as partículas do efeito "Hello world" em qualquer etapa:
//! braille (3–6), half-block (7) ou imagem em pixels reais (8).

use rayon::prelude::*;

use crate::canvas::{push_bg, push_fg, push_fg_bg, Buffers};
use crate::config::BG;
use crate::morph::Dot;
use crate::state::State;

pub fn render(b: &mut Buffers, st: &State) {
    let (dots, size) = (&st.morph.dots, st.morph.size);
    match st.stage {
        8 if st.gfx => image(b, dots, size),
        7 | 8 => halfblock(b, dots, size),
        _ => braille(b, dots),
    }
}

fn braille(b: &mut Buffers, dots: &[Dot]) {
    b.clear_cells();
    let (bw, bh) = (b.d.bw as f64, b.d.bh as f64);
    for d in dots {
        b.plot(d.x * bw, d.y * bh, d.rgb);
    }
    b.cells_to_lines();
}

fn image(b: &mut Buffers, dots: &[Dot], size: f64) {
    let hd = &mut b.hd;
    hd.ensure();
    let (w, h) = (hd.w, hd.h);
    splat(&mut hd.rgb, w, h, dots, (size * w as f64 * 0.55).max(0.8));
    hd.encode(b.d.wi, b.d.hi);
}

fn halfblock(b: &mut Buffers, dots: &[Dot], size: f64) {
    let (w, h) = (b.d.pw, b.d.ph);
    b.pix.resize(w * h * 3, 0);
    splat(&mut b.pix, w, h, dots, (size * w as f64 * 0.5).max(0.5));
    let pix = &b.pix;
    let get = |x: usize, y: usize| {
        let i = (y * w + x) * 3;
        [pix[i], pix[i + 1], pix[i + 2]]
    };
    b.lines.par_iter_mut().enumerate().for_each(|(cy, line)| {
        line.clear();
        line.push('│');
        let (mut last_fg, mut last_bg): (Option<[u8; 3]>, Option<[u8; 3]>) = (None, None);
        for cx in 0..w {
            let (top, bot) = (get(cx, cy * 2), get(cx, cy * 2 + 1));
            match (last_fg != Some(top), last_bg != Some(bot)) {
                (true, true) => push_fg_bg(line, top, bot),
                (true, false) => push_fg(line, top),
                (false, true) => push_bg(line, bot),
                (false, false) => {}
            }
            last_fg = Some(top);
            last_bg = Some(bot);
            line.push('▀');
        }
        line.push_str("\x1b[0m│");
    });
}

/// Pinta o fundo e cada partícula como um disco de borda suave.
fn splat(buf: &mut [u8], w: usize, h: usize, dots: &[Dot], r: f64) {
    let bg = BG.map(|v| v as u8);
    buf.par_chunks_mut(w * 3).for_each(|row| {
        for px in row.chunks_exact_mut(3) {
            px.copy_from_slice(&bg);
        }
    });
    for d in dots {
        let (cx, cy) = (d.x * w as f64, d.y * h as f64);
        let x0 = (cx - r - 1.0).floor().max(0.0) as usize;
        let y0 = (cy - r - 1.0).floor().max(0.0) as usize;
        let x1 = ((cx + r + 1.0).ceil().max(0.0) as usize).min(w);
        let y1 = ((cy + r + 1.0).ceil().max(0.0) as usize).min(h);
        for y in y0..y1 {
            for x in x0..x1 {
                let dist = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                let a = (r + 0.5 - dist).clamp(0.0, 1.0);
                if a > 0.0 {
                    let i = (y * w + x) * 3;
                    for k in 0..3 {
                        let v = buf[i + k] as f64 * (1.0 - a) + d.rgb[k].clamp(0.0, 255.0) * a;
                        buf[i + k] = v.round() as u8;
                    }
                }
            }
        }
    }
}
