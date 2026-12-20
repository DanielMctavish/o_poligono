//! A "caneta" das formas: pontos 3D girados, projetados como o cubo e
//! coloridos pela profundidade (mais perto, mais claro) e pelo brilho.

use crate::config::CAM_D;
use crate::geometry::Proj;
use crate::light::{shade_smooth, Scheme};
use crate::math::{rotate, Mat, V3};

use super::Pts;

pub struct Pen {
    pub pts: Pts,
    rot: Mat,
    pr: Proj,
    gw: f64,
    gh: f64,
    pub ds: f64, // espaçamento entre pontos, em unidades do mundo
    scheme: Scheme,
    flash: f64,
    /// Esfarelando há quanto tempo (s): cada ponto cai como areia depois de um atraso só dele.
    pub crumble: Option<f64>,
}

impl Pen {
    pub fn new(rot: Mat, scale: f64, (gw, gh, step): (usize, usize, usize), scheme: Scheme, flash: f64) -> Self {
        let ds = step as f64 / scale.max(1.0) * 0.6;
        Pen { pts: Vec::new(), rot, pr: Proj::new(scale, gw, gh), gw: gw as f64, gh: gh as f64, ds, scheme, flash, crumble: None }
    }

    /// Um ponto. `glow` 0 = cor da paleta; 1 = branco; negativo escurece.
    pub fn dot(&mut self, p: V3, glow: f64) {
        let q = rotate(&self.rot, &p);
        if q[2] >= CAM_D - 0.5 {
            return;
        }
        let s = self.pr.project(&q);
        let (mut sx, mut sy, mut glow) = (s.sx, s.sy, glow);
        if let Some(age) = self.crumble {
            // o atraso e o desvio de cada grão vêm da posição dele: o mesmo grão cai igual em todo quadro
            let h = (p[0] * 7919.0).to_bits() ^ (p[1] * 104_729.0).to_bits().rotate_left(21) ^ (p[2] * 1_299_709.0).to_bits().rotate_left(42);
            let mut rng = super::Rng(h | 1);
            let (delay, drift) = (rng.range(0.0, 0.8), rng.range(-1.0, 1.0));
            let f = (age - delay).max(0.0);
            sy += f * f * self.gh * 0.55; // gravidade, em alturas da tela por s²
            sx += drift * f * self.gw * 0.04;
            glow = if f > 0.0 { glow.min(0.3) - f * 0.5 } else { glow + 0.4 * (age * 9.0).sin().abs() }; // treme antes de cair
        }
        if sx < 0.0 || sy < 0.0 || sx >= self.gw || sy >= self.gh {
            return;
        }
        let depth = ((q[2] + 1.4) / 2.8).clamp(0.0, 1.0);
        let base = shade_smooth(0.3 + 0.6 * depth, self.scheme);
        let g = (glow + self.flash * 0.7).min(1.0);
        let rgb = if g >= 0.0 { base.map(|c| c + (255.0 - c) * g) } else { base.map(|c| c * (1.0 + g)) };
        self.pts.push(([sx / self.gw, sy / self.gh], rgb));
    }

    /// Um ponto com cor própria (`rgb`), escurecido no fundo como os outros.
    pub fn tint(&mut self, p: V3, rgb: [f64; 3]) {
        let q = rotate(&self.rot, &p);
        if q[2] >= CAM_D - 0.5 {
            return;
        }
        let s = self.pr.project(&q);
        if s.sx < 0.0 || s.sy < 0.0 || s.sx >= self.gw || s.sy >= self.gh {
            return;
        }
        let depth = ((q[2] + 1.4) / 2.8).clamp(0.0, 1.0);
        let k = 0.7 + 0.3 * depth;
        self.pts.push(([s.sx / self.gw, s.sy / self.gh], rgb.map(|c| (c * k).min(255.0))));
    }

    /// Curva `f(u)`, u em 0–1, com pontos a cada `ds`. `g(u, p)` dá o brilho de
    /// cada ponto, ou `None` para pular (recortes, como o olho entre as pálpebras).
    pub fn curve(&mut self, f: impl Fn(f64) -> V3, g: impl Fn(f64, &V3) -> Option<f64>) {
        let mut len = 0.0;
        let mut prev = f(0.0);
        for i in 1..=24 {
            let p = f(i as f64 / 24.0);
            len += (0..3).map(|k| (p[k] - prev[k]).powi(2)).sum::<f64>().sqrt();
            prev = p;
        }
        let n = ((len / self.ds).ceil() as usize).clamp(1, 20_000);
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let p = f(u);
            if let Some(glow) = g(u, &p) {
                self.dot(p, glow);
            }
        }
    }

    pub fn line(&mut self, a: V3, b: V3, glow: f64) {
        self.curve(|u| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u), |_, _| Some(glow));
    }

    /// Superfície `f(u, v)` de tamanho aproximado `w × h`, pontos a cada `gap × ds`.
    pub fn patch(&mut self, f: impl Fn(f64, f64) -> V3, (w, h): (f64, f64), gap: f64, glow: f64) {
        let s = self.ds * gap;
        let (nu, nv) = (((w / s).ceil() as usize).max(1), ((h / s).ceil() as usize).max(1));
        for j in 0..=nv {
            for i in 0..=nu {
                self.dot(f(i as f64 / nu as f64, j as f64 / nv as f64), glow);
            }
        }
    }

    /// As 12 arestas de uma caixa de centro `c` e meias-medidas `h`.
    pub fn boxed(&mut self, c: V3, h: V3, glow: f64) {
        let v = |i: usize| -> V3 { std::array::from_fn(|k| c[k] + if i >> k & 1 == 1 { h[k] } else { -h[k] }) };
        for i in 0..8 {
            for k in 0..3 {
                if i >> k & 1 == 0 {
                    self.line(v(i), v(i | 1 << k), glow);
                }
            }
        }
    }

    /// Bolinha brilhante (vértice, site aceso).
    pub fn spark(&mut self, p: V3, r: f64, glow: f64) {
        self.dot(p, glow);
        for k in 0..8 {
            let a = k as f64 * std::f64::consts::FRAC_PI_4;
            self.dot([p[0] + r * a.cos(), p[1] + r * a.sin(), p[2]], glow * 0.8);
        }
    }
}
