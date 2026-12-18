//! O efeito "Hello world": o cubo se desmancha em partículas que voam e
//! formam o texto; Enter de novo e elas voltam a montar o cubo.
//!
//! Tudo em coordenadas normalizadas (0–1 da área interna), então o efeito
//! sobrevive a trocas de etapa, zoom e redimensionamento no meio do voo.

use rayon::prelude::*;

use crate::canvas::Dims;
use crate::geometry::{Poly, Proj, Scene};
use crate::light::{compute_light, shade_smooth, Scheme};

pub const TEXT: &str = "Hello world";
const DURATION: f64 = 2.4; // segundos da ida (e da volta)
const MAX_DELAY: f64 = 0.35; // fração da animação usada para escalonar as saídas
const STEP: usize = 2; // amostragem do cubo, em subpixels braille
const WOBBLE: f64 = 0.0018; // tremor das letras paradas

/// Fonte bitmap 5×7 só com as letras necessárias.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'e' => [".....", ".....", ".###.", "#...#", "#####", "#....", ".###."],
        'l' => [".##..", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'o' => [".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###."],
        'w' => [".....", ".....", "#...#", "#...#", "#.#.#", "#.#.#", ".#.#."],
        'r' => [".....", ".....", "#.##.", "##..#", "#....", "#....", "#...."],
        'd' => ["....#", "....#", ".##.#", "#..##", "#...#", "#...#", ".####"],
        _ => ["...", "...", "...", "...", "...", "...", "..."],
    }
}

/// Gerador pseudoaleatório xorshift (sem dependências).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

#[derive(Clone, Copy)]
struct Particle {
    src: [f64; 2],
    ctrl: [f64; 2],
    dst: [f64; 2],
    c0: [f64; 3],
    c1: [f64; 3],
    delay: f64,
    phase: f64,
}

/// Uma partícula pronta para desenhar.
#[derive(Clone, Copy)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub rgb: [f64; 3],
}

#[derive(Default)]
pub struct Morph {
    parts: Vec<Particle>,
    p: f64,   // progresso 0 (cubo) → 1 (texto)
    dir: f64, // +1 indo para o texto, −1 voltando ao cubo
    clock: f64,
    pub dots: Vec<Dot>,
    pub size: f64, // espaçamento entre partículas (fração da largura)
}

impl Morph {
    pub fn active(&self) -> bool {
        !self.parts.is_empty()
    }

    /// Inverte o sentido (Enter no meio do voo faz as partículas voltarem).
    pub fn reverse(&mut self) {
        self.dir = -self.dir;
    }

    /// Desmancha o cubo da cena atual rumo ao texto.
    pub fn start(sc: &Scene, pr: Proj, d: &Dims, scheme: Scheme) -> Self {
        let srcs = sample_cube(sc, pr, d, scheme);
        let spacing = [STEP as f64 / d.bw as f64, STEP as f64 / d.bh as f64];
        let (tgts, colors) = text_targets(d, spacing, scheme);
        if srcs.is_empty() || tgts.is_empty() {
            return Morph::default();
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let mut rng = Rng(seed | 1);

        // destinos embaralhados: cada pedaço do cubo vai para um lugar qualquer do texto
        let mut perm: Vec<usize> = (0..tgts.len()).collect();
        for i in (1..perm.len()).rev() {
            perm.swap(i, (rng.next() * (i + 1) as f64) as usize);
        }
        let n = srcs.len().max(tgts.len());
        let parts = (0..n)
            .map(|i| {
                let (src, c0) = srcs[i % srcs.len()];
                let t = perm[i % tgts.len()];
                let dst = tgts[t];
                // ponto de controle: empurrado para fora do centro (explosão) e sacudido
                let k = rng.range(0.6, 1.8);
                let ctrl = [
                    (src[0] + dst[0]) / 2.0 + (src[0] - 0.5) * k + rng.range(-0.18, 0.18),
                    (src[1] + dst[1]) / 2.0 + (src[1] - 0.5) * k + rng.range(-0.25, 0.25),
                ];
                Particle { src, ctrl, dst, c0, c1: colors[t], delay: rng.next() * MAX_DELAY, phase: rng.range(0.0, 6.283) }
            })
            .collect();
        let mut m = Morph { parts, p: 0.0, dir: 1.0, clock: 0.0, dots: Vec::new(), size: spacing[0] };
        m.step(0.0);
        m
    }

    /// Avança o tempo e recalcula as posições (em paralelo).
    /// Devolve `true` se há algo novo para desenhar.
    pub fn step(&mut self, dt: f64) -> bool {
        if !self.active() {
            return false;
        }
        self.clock += dt;
        self.p = (self.p + self.dir * dt / DURATION).clamp(0.0, 1.0);
        if self.p <= 0.0 && self.dir < 0.0 {
            *self = Morph::default(); // voltou a ser cubo
            return true;
        }
        let (p, clock) = (self.p, self.clock);
        self.parts.par_iter().map(|q| q.at(p, clock)).collect_into_vec(&mut self.dots);
        true
    }
}

impl Particle {
    fn at(&self, p: f64, clock: f64) -> Dot {
        let lp = ((p - self.delay) / (1.0 - MAX_DELAY)).clamp(0.0, 1.0);
        let e = if lp < 0.5 { 4.0 * lp * lp * lp } else { 1.0 - (-2.0 * lp + 2.0).powi(3) / 2.0 };
        let u = 1.0 - e;
        let bez = |k: usize| u * u * self.src[k] + 2.0 * u * e * self.ctrl[k] + e * e * self.dst[k];
        let wob = WOBBLE * e.powi(4);
        let x = bez(0) + wob * (clock * 3.1 + self.phase).sin();
        let y = bez(1) + wob * (clock * 2.3 + self.phase * 1.7).cos();
        // no meio do voo as partículas brilham
        let glow = (std::f64::consts::PI * e).sin() * 0.45;
        let rgb = std::array::from_fn(|k| {
            let c = self.c0[k] * u + self.c1[k] * e;
            c + (255.0 - c) * glow
        });
        Dot { x, y, rgb }
    }
}

/// Pontos do cubo visível, com a cor que têm na tela.
fn sample_cube(sc: &Scene, pr: Proj, d: &Dims, scheme: Scheme) -> Vec<([f64; 2], [f64; 3])> {
    let polys = Poly::build(sc, pr);
    let mut out = Vec::new();
    for y in (0..d.bh).step_by(STEP) {
        for x in (0..d.bw).step_by(STEP) {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            if let Some(q) = polys.iter().find(|q| q.near(px, py, 0.0) && q.dist(px, py) >= 0.0) {
                let rgb = shade_smooth(compute_light(&q.point(px, py), &q.n), scheme);
                out.push(([px / d.bw as f64, py / d.bh as f64], rgb));
            }
        }
    }
    out
}

/// Pontos que desenham o texto, centralizado, e a cor de cada um.
fn text_targets(d: &Dims, spacing: [f64; 2], scheme: Scheme) -> (Vec<[f64; 2]>, Vec<[f64; 3]>) {
    let glyphs: Vec<[&str; 7]> = TEXT.chars().map(glyph).collect();
    let cols: usize = glyphs.iter().map(|g| g[0].len() + 1).sum::<usize>() - 1;
    // proporção física da área (largura / altura), para os pixels da fonte saírem quadrados
    let aspect = (d.wi as f64 * d.cell_px.0) / (d.hi as f64 * d.cell_px.1).max(1.0);
    let mut sx = 0.84 / cols as f64;
    let mut sy = sx * aspect;
    if 7.0 * sy > 0.45 {
        sy = 0.45 / 7.0;
        sx = sy / aspect;
    }
    let (x0, y0) = ((1.0 - cols as f64 * sx) / 2.0, (1.0 - 7.0 * sy) / 2.0);
    let kx = (sx / spacing[0]).round().max(1.0) as usize;
    let ky = (sy / spacing[1]).round().max(1.0) as usize;

    let (mut pts, mut colors) = (Vec::new(), Vec::new());
    let mut col0 = 0;
    for g in &glyphs {
        for (row, line) in g.iter().enumerate() {
            for (c, ch) in line.chars().enumerate() {
                if ch != '#' {
                    continue;
                }
                for j in 0..ky {
                    for i in 0..kx {
                        let fy = row as f64 + (j as f64 + 0.5) / ky as f64;
                        pts.push([x0 + ((col0 + c) as f64 + (i as f64 + 0.5) / kx as f64) * sx, y0 + fy * sy]);
                        colors.push(shade_smooth(0.95 - 0.45 * fy / 7.0, scheme)); // topo mais claro
                    }
                }
            }
        }
        col0 += g[0].len() + 1;
    }
    (pts, colors)
}
