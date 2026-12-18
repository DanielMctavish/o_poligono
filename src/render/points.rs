//! Etapas 1–5: pontos braille (vértices, arestas e faces pontilhadas).

use rayon::prelude::*;

use crate::canvas::Buffers;
use crate::config::DOT_SPACING;
use crate::geometry::{edges_of, Proj, Scene, FACES};
use crate::light::{compute_light, light_hard, shade_to_rgb, Scheme};
use crate::math::V3;

const EDGE_COLOR: [f64; 3] = [235.0, 235.0, 245.0];

fn depth_color(z: f64) -> [f64; 3] {
    let t = ((z + 1.8) / 3.6).clamp(0.0, 1.0);
    let v = (90.0 + 165.0 * t).round();
    [v, v, (v + 10.0).min(255.0)]
}

/// Etapa 1: só os vértices.
pub fn stage1(b: &mut Buffers, sc: &Scene, pr: &Proj) {
    for p in &sc.rot {
        let q = pr.project(p);
        b.cluster(q.sx, q.sy, depth_color(p[2]));
    }
}

/// Etapa 2: as 12 arestas pontilhadas, com cor pela profundidade.
pub fn stage2(b: &mut Buffers, sc: &Scene, pr: &Proj) {
    for (i, j) in edges_of(0..6) {
        b.dot_line(&sc.rot[i], &sc.rot[j], DOT_SPACING, pr, &|p| depth_color(p[2]));
    }
    stage1(b, sc, pr);
}

/// Etapas 3–5: grade de pontos em cada face visível, iluminada.
/// `soft` liga o Blinn-Phong por ponto (etapa 5); senão a luz é chapada.
pub fn lit(b: &mut Buffers, sc: &Scene, pr: &Proj, soft: bool, scheme: Scheme) {
    let g = (2.0 * pr.scale() / DOT_SPACING).round().clamp(4.0, 80.0) as usize;

    // a luz de cada ponto é calculada em paralelo; o vetor é reaproveitado
    let mut dots = std::mem::take(&mut b.dots);
    dots.clear();
    dots.par_extend(sc.visible.par_iter().flat_map_iter(|&fi| {
        let v = FACES[fi].0;
        let n = sc.normals[fi];
        let (a, bb, dd) = (sc.rot[v[0]], sc.rot[v[1]], sc.rot[v[3]]);
        let hard = if soft { 0.0 } else { light_hard(&n) };
        (0..g * g).map(move |k| {
            let u = ((k / g) as f64 + 0.5) / g as f64;
            let w = ((k % g) as f64 + 0.5) / g as f64;
            let p: V3 = std::array::from_fn(|i| a[i] + u * (bb[i] - a[i]) + w * (dd[i] - a[i]));
            let q = pr.project(&p);
            let sh = if soft { compute_light(&p, &n) } else { hard };
            (q.sx, q.sy, shade_to_rgb(sh, scheme))
        })
    }));
    for &(x, y, rgb) in &dots {
        b.plot(x, y, rgb);
    }
    b.dots = dots;

    for (i, j) in sc.visible_edges() {
        b.dot_line(&sc.rot[i], &sc.rot[j], 1.2, pr, &|_| EDGE_COLOR);
    }
}
