//! Desenha as partículas do efeito "Hello world" em qualquer etapa:
//! braille (3–6), half-block (7) ou imagem em pixels reais (8).

use rayon::prelude::*;

use crate::canvas::{push_bg, push_fg, push_fg_bg, Buffers};
use crate::config::BG;
use crate::morph::Dot;
use crate::state::State;

pub fn render(b: &mut Buffers, st: &State, dots: &[Dot], size: f64) {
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
    pix_lines(b);
}

/// Converte `b.pix` (pw × ph) em linhas de meio-blocos ▀ (2 pixels por célula).
pub(super) fn pix_lines(b: &mut Buffers) {
    let (w, h) = (b.d.pw, b.d.ph);
    let pix = &b.pix[..w * h * 3];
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

const BAND: usize = 16; // linhas por faixa no desenho paralelo

/// Pinta o fundo e cada partícula como um disco de borda suave. A imagem é
/// dividida em faixas horizontais; cada thread pinta só as partículas que
/// tocam a sua faixa (dezenas de milhares de partículas na etapa 8).
fn splat(buf: &mut [u8], w: usize, h: usize, dots: &[Dot], r: f64) {
    let bands = h.div_ceil(BAND).max(1);
    let mut bins: Vec<Vec<u32>> = vec![Vec::new(); bands];
    for (i, d) in dots.iter().enumerate() {
        let cy = d.y * h as f64;
        let b0 = ((cy - r - 1.0).max(0.0) as usize / BAND).min(bands - 1);
        let b1 = ((cy + r + 1.0).max(0.0) as usize / BAND).min(bands - 1);
        for bin in &mut bins[b0..=b1] {
            bin.push(i as u32);
        }
    }
    let bg = BG.map(|v| v as u8);
    buf.par_chunks_mut(w * 3 * BAND).zip(bins.par_iter()).enumerate().for_each(|(bi, (band, bin))| {
        for px in band.chunks_exact_mut(3) {
            px.copy_from_slice(&bg);
        }
        let top = bi * BAND;
        let rows = band.len() / (w * 3);
        for &i in bin {
            disc(band, w, top, rows, &dots[i as usize], r, h);
        }
    });
}

/// Um disco, recortado às linhas `top..top+rows` da imagem.
fn disc(band: &mut [u8], w: usize, top: usize, rows: usize, d: &Dot, r: f64, h: usize) {
    let (cx, cy) = (d.x * w as f64, d.y * h as f64);
    let x0 = (cx - r - 1.0).floor().max(0.0) as usize;
    let x1 = ((cx + r + 1.0).ceil().max(0.0) as usize).min(w);
    let y0 = ((cy - r - 1.0).floor().max(0.0) as usize).max(top);
    let y1 = ((cy + r + 1.0).ceil().max(0.0) as usize).min(top + rows);
    let rgb = d.rgb.map(|v| v.clamp(0.0, 255.0));
    for y in y0..y1 {
        for x in x0..x1 {
            let dist = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
            let a = (r + 0.5 - dist).clamp(0.0, 1.0);
            if a > 0.0 {
                let i = ((y - top) * w + x) * 3;
                for k in 0..3 {
                    band[i + k] = (band[i + k] as f64 * (1.0 - a) + rgb[k] * a).round() as u8;
                }
            }
        }
    }
}
