//! Escolhe o renderizador da etapa atual.
//!
//! Todos seguem o mesmo padrão de paralelismo: o quadro é dividido por linhas
//! e o rayon distribui as linhas entre as threads do pool ativo.

mod chart;
mod dense;
mod hd;
mod particles;
mod points;
mod raster;
mod smooth;

use crate::canvas::Buffers;
use crate::geometry::{Proj, Scene};
use crate::morph::Dot;
use crate::state::State;

pub fn render(st: &State, b: &mut Buffers) {
    b.cov.fill(0);
    b.notes.clear();
    if let Some(s) = &st.sand {
        particles::render(b, st, &s.dots, s.size); // texto longo em areia
        return;
    }
    if st.morph.active() {
        particles::render(b, st, &st.morph.dots, st.morph.size); // efeito curto no lugar do cubo
        return;
    }
    if let Some(a) = st.act.as_ref().filter(|_| st.stage >= 3) {
        // a forma do que ele está fazendo (globo, folha, terminal...), viva
        let grid = st.grid(&b.d, (b.hd.w, b.hd.h), false);
        let dots: Vec<Dot> = a.sample(&b.d, grid, st.zoom, st.scheme).into_iter().map(|(p, rgb)| Dot { x: p[0], y: p[1], rgb }).collect();
        particles::render(b, st, &dots, grid.2 as f64 / grid.0 as f64);
        return;
    }
    if let Some(ch) = &st.chart {
        // gráfico de barras: caixas com teste de profundidade (raster das etapas 7 e 8)
        let sc = ch.scene(&st.m, st.bevel_size());
        match st.stage {
            8 if st.gfx => hd::stage8(b, &sc, st.zoom, st.scheme, Some((ch, &st.m))),
            _ => chart::halfblock(b, &sc, st.zoom, st.scheme, ch, &st.m),
        }
        return;
    }
    let sc = Scene::new(&st.m, st.bevel_size());
    let d = b.d;
    match st.stage {
        8 if st.gfx => hd::stage8(b, &sc, st.zoom, st.scheme, None),
        7 | 8 => {
            let pr = Proj::new(d.pw.min(d.ph) as f64 * 0.2 * st.zoom, d.pw, d.ph);
            smooth::stage7(b, &sc, pr, st.scheme);
        }
        stage => {
            let pr = Proj::new(d.bw.min(d.bh) as f64 * 0.2 * st.zoom, d.bw, d.bh);
            if stage == 6 {
                dense::stage6(b, &sc, pr, st.scheme);
                return;
            }
            b.clear_cells();
            match stage {
                1 => points::stage1(b, &sc, &pr),
                2 => points::stage2(b, &sc, &pr),
                _ => points::lit(b, &sc, &pr, stage == 5, st.scheme), // 3,4 duro · 5 suave
            }
            b.cells_to_lines();
        }
    }
}
