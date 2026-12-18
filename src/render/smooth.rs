//! Etapa 7: half-block (2 pixels por célula), supersampling e arestas suaves.

use rayon::prelude::*;

use super::raster::Raster;
use crate::canvas::{push_bg, push_fg, push_fg_bg, Buffers};
use crate::config::{EDGE_WIDTH, SS};
use crate::geometry::{Proj, Scene};
use crate::light::{q4, Scheme};

pub fn stage7(b: &mut Buffers, sc: &Scene, pr: Proj, scheme: Scheme) {
    let d = b.d;
    let r = Raster::new(sc, pr, scheme, SS, EDGE_WIDTH, false);

    b.lines
        .par_iter_mut()
        .zip(b.cov.par_chunks_mut(d.wi))
        .enumerate()
        .for_each(|(cy, (line, cov))| {
            line.clear();
            line.push('│');
            // só reenvia a cor (frente ou fundo) que mudou: menos bytes por quadro
            let (mut last_fg, mut last_bg): (Option<[u8; 3]>, Option<[u8; 3]>) = (None, None);
            for (cx, cv) in cov.iter_mut().enumerate() {
                let (top, ct) = r.pixel(cx, cy * 2);
                let (bot, cb) = r.pixel(cx, cy * 2 + 1);
                let (top, bot) = (top.map(q4), bot.map(q4));
                if ct > 0.5 || cb > 0.5 {
                    *cv = 1;
                }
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
