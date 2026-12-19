//! Gráfico de barras 3D nas etapas 3–7 (meio-blocos, 2 pixels por célula) e
//! os rótulos carimbados em pixels, usados também pela etapa 8.

use rayon::prelude::*;

use super::particles::pix_lines;
use super::raster::Raster;
use crate::canvas::Buffers;
use crate::chart::{Chart, Label};
use crate::config::{EDGE_WIDTH, SS};
use crate::font;
use crate::geometry::{Proj, Scene};
use crate::light::Scheme;
use crate::math::Mat;

pub fn halfblock(b: &mut Buffers, sc: &Scene, zoom: f64, scheme: Scheme, ch: &Chart, rot: &Mat) {
    let (w, h) = (b.d.pw, b.d.ph);
    let pr = Proj::new(w.min(h) as f64 * 0.2 * zoom, w, h);
    let r = Raster::new(sc, pr, scheme, SS, EDGE_WIDTH, false);
    b.pix.resize(w * h * 3, 0);
    b.pix.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for (x, px) in row.chunks_exact_mut(3).enumerate() {
            let (c, _) = r.pixel(x, y);
            for k in 0..3 {
                px[k] = c[k].round().clamp(0.0, 255.0) as u8;
            }
        }
    });
    pix_lines(b);
    // meio-blocos: uma célula por pixel na horizontal, então o texto do próprio
    // terminal é bem mais fino que a fonte de bitmap
    let d = b.d;
    for l in ch.labels(rot, &pr, w, h) {
        let n = l.text.chars().count();
        let row = ((l.y * d.hi as f64) as usize).min(d.hi - 1);
        let col = ((l.x * d.wi as f64) as usize).saturating_sub(n / 2).min(d.wi.saturating_sub(n));
        b.notes.push((row, col, l.text, l.rgb.map(|v| v as u8)));
    }
}

/// Escreve o rótulo com a fonte de bitmap, centralizado em (x, y).
pub fn stamp(buf: &mut [u8], w: usize, h: usize, l: &Label) {
    let (pts, tw, th) = font::layout(&l.text, 200);
    let ps = (l.size * h as f64 / font::ROWS as f64).round().max(1.0);
    let x0 = (l.x * w as f64 - tw * ps / 2.0).round();
    let y0 = (l.y * h as f64 - th * ps / 2.0).round();
    let rgb = l.rgb.map(|v| v.clamp(0.0, 255.0) as u8);
    let n = ps as i64;
    for (fx, fy) in pts {
        let (px, py) = ((x0 + fx * ps) as i64, (y0 + fy * ps) as i64);
        for y in py.max(0)..(py + n).min(h as i64) {
            for x in px.max(0)..(px + n).min(w as i64) {
                let i = (y as usize * w + x as usize) * 3;
                buf[i..i + 3].copy_from_slice(&rgb);
            }
        }
    }
}
