//! Etapa 8: alta definição. O cubo é desenhado numa imagem em pixels reais
//! (uma linha da imagem por tarefa) e enviado ao terminal como PNG.

use rayon::prelude::*;

use super::raster::Raster;
use crate::canvas::{bayer, Buffers};
use crate::chart::Chart;
use crate::math::Mat;
use crate::config::{HD_EDGE_PX, HD_SS};
use crate::geometry::{Proj, Scene};
use crate::light::Scheme;

/// `chart`: com um gráfico na tela, carimba os rótulos sobre a imagem.
pub fn stage8(b: &mut Buffers, sc: &Scene, zoom: f64, scheme: Scheme, chart: Option<(&Chart, &Mat)>) {
    let d = b.d;
    let hd = &mut b.hd;
    hd.ensure();
    let (w, h) = (hd.w, hd.h);
    let pr = Proj::new(w.min(h) as f64 * 0.2 * zoom, w, h);
    let edge_w = (h as f64 / 1000.0 * HD_EDGE_PX).max(1.0);
    let r = Raster::new(sc, pr, scheme, HD_SS, edge_w, true);

    hd.rgb.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for (x, px) in row.chunks_exact_mut(3).enumerate() {
            let (c, _) = r.pixel(x, y);
            // dither ordenado de ±½ tom: some com as faixas dos degradês
            let t = bayer(x, y) - 0.5;
            for k in 0..3 {
                px[k] = (c[k] + t).round().clamp(0.0, 255.0) as u8;
            }
        }
    });

    // células cobertas (para o clique), pelo centro de cada célula
    let (sx, sy) = (w as f64 / d.wi as f64, h as f64 / d.hi as f64);
    b.cov.par_chunks_mut(d.wi).enumerate().for_each(|(cy, row)| {
        for (cx, cv) in row.iter_mut().enumerate() {
            *cv = u8::from(r.covers((cx as f64 + 0.5) * sx, (cy as f64 + 0.5) * sy));
        }
    });

    if let Some((ch, rot)) = chart {
        for l in ch.labels(rot, &pr, w, h) {
            super::chart::stamp(&mut b.hd.rgb, w, h, &l);
        }
    }
    b.hd.encode(d.wi, d.hi);
}
