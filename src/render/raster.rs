//! Rasterizador compartilhado das etapas 7 e 8: cobertura com supersampling
//! só nas bordas, luz no plano exato da face e arestas suaves.

use crate::config::{BG, EDGE_STRENGTH};
use crate::geometry::{Proj, Poly, Scene, Seg};
use crate::light::{compute_light, shade_smooth, shade_to_rgb, Scheme};

/// Meia diagonal de um pixel: além disso, o pixel está todo dentro ou todo fora.
const HALF_DIAG: f64 = std::f64::consts::FRAC_1_SQRT_2;

pub struct Raster {
    qs: Vec<Poly>,
    segs: Vec<Seg>,
    scheme: Scheme,
    ss: usize,
    smooth: bool,
}

impl Raster {
    /// `ss`: amostras por lado nas bordas · `edge_w`: largura da aresta em
    /// pixels · `smooth`: cor contínua (etapa 8) em vez de 64 tons.
    pub fn new(sc: &Scene, pr: Proj, scheme: Scheme, ss: usize, edge_w: f64, smooth: bool) -> Self {
        let segs = sc
            .outline
            .iter()
            .map(|(a, b)| Seg::new(pr.project(a), pr.project(b), edge_w))
            .collect();
        Raster { qs: Poly::build(sc, pr), segs, scheme, ss, smooth }
    }

    /// O ponto (x, y) está sobre alguma face?
    pub fn covers(&self, x: f64, y: f64) -> bool {
        self.qs.iter().any(|q| q.dist(x, y) >= 0.0)
    }

    /// Fração do pixel coberta pela face. Pixels longe da borda (o caso comum)
    /// saem com um teste só; só os da borda pagam as ss×ss amostras.
    #[inline]
    fn coverage(&self, q: &Poly, fx: f64, fy: f64) -> f64 {
        let dc = q.dist(fx + 0.5, fy + 0.5);
        if dc <= -HALF_DIAG {
            return 0.0;
        }
        if dc >= HALF_DIAG {
            return 1.0;
        }
        let ss = self.ss;
        let mut count = 0usize;
        for j in 0..ss {
            let py = fy + (j as f64 + 0.5) / ss as f64;
            for i in 0..ss {
                let px = fx + (i as f64 + 0.5) / ss as f64;
                if q.dist(px, py) >= 0.0 {
                    count += 1;
                }
            }
        }
        count as f64 / (ss * ss) as f64
    }

    /// Cor final do pixel (x, y) e quanto dele o cubo cobre (0–1).
    pub fn pixel(&self, x: usize, y: usize) -> ([f64; 3], f64) {
        let (fx, fy) = (x as f64, y as f64);
        let (cx, cy) = (fx + 0.5, fy + 0.5);
        let mut acc = [0.0f64; 3];
        let mut cov = 0.0;
        for q in self.qs.iter().filter(|q| q.near(cx, cy, 1.0)) {
            let c = self.coverage(q, fx, fy);
            if c == 0.0 {
                continue;
            }
            // luz no centro do pixel, no plano exato da face
            let light = compute_light(&q.point(cx, cy), &q.n);
            let rgb = if self.smooth {
                shade_smooth(light, self.scheme)
            } else {
                shade_to_rgb(light, self.scheme)
            };
            for k in 0..3 {
                acc[k] += rgb[k] * c;
            }
            cov += c;
        }

        let s = if cov > 1.0 { 1.0 / cov } else { 1.0 };
        let c = cov.min(1.0);
        let mut rgb: [f64; 3] = std::array::from_fn(|k| acc[k] * s + BG[k] * (1.0 - c));
        let e = self.segs.iter().map(|g| g.value(cx, cy)).fold(0.0, f64::max) * EDGE_STRENGTH;
        if e > 0.0 {
            for v in &mut rgb {
                *v += (255.0 - *v) * 0.65 * e;
            }
        }
        (rgb, cov)
    }
}
