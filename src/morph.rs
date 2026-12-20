//! O efeito "Hello world": o cubo se desmancha em partículas que voam e
//! formam o texto; Enter de novo e elas voltam a montar o cubo.
//!
//! Tudo em coordenadas normalizadas (0–1 da área interna), então o efeito
//! sobrevive a trocas de etapa, zoom e redimensionamento no meio do voo.

pub mod shapes;

use rayon::prelude::*;

use crate::canvas::Dims;
use crate::font;
use crate::geometry::{Poly, Proj, Scene};
use crate::light::{compute_light, shade_smooth, Scheme};

pub const HELLO: &str = "Hello world";
const MAX_LINE: usize = 16; // letras por linha do texto
const DURATION: f64 = 1.0; // segundos da ida (e da volta)
const MAX_DELAY: f64 = 0.2; // fração da animação usada para escalonar as saídas
pub const STEP: usize = 2; // amostragem nas etapas 3–7, em subpixels braille
pub const HD_STEP: usize = 3; // amostragem na etapa 8, em pixels reais (muito mais partículas)
const WOBBLE: f64 = 0.0018; // tremor das letras paradas

/// Gerador pseudoaleatório xorshift (sem dependências).
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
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
    handoff: bool, // ao chegar, some e deixa o desenho sólido assumir (gráfico)
    hold: Option<f64>, // teto do progresso: a montagem da abertura espera a LLM aqui
    dur: Option<f64>,  // duração própria (a abertura é mais lenta que o efeito)
}

impl Morph {
    pub fn active(&self) -> bool {
        !self.parts.is_empty()
    }

    /// As partículas voltam a montar o cubo (de onde estiverem).
    pub fn to_cube(&mut self) {
        self.dir = -1.0;
    }

    /// Há texto na tela (ou indo para ela)?
    pub fn showing_text(&self) -> bool {
        self.active() && self.dir > 0.0
    }

    /// Desmancha o que está na tela (`srcs`: o cubo ou a forma da atividade)
    /// rumo ao texto. `grid` é a grade de amostragem (largura, altura, passo).
    pub fn start(srcs: &[([f64; 2], [f64; 3])], d: &Dims, grid: (usize, usize, usize), scheme: Scheme, text: &str) -> Self {
        let (gw, gh, step) = grid;
        let spacing = [step as f64 / gw as f64, step as f64 / gh as f64];
        let (tgts, colors) = text_targets(d, spacing, scheme, text);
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
        let mut m = Morph { parts, p: 0.0, dir: 1.0, clock: 0.0, dots: Vec::new(), size: spacing[0], handoff: false, hold: None, dur: None };
        m.step(0.0);
        m
    }

    /// O caminho de volta da areia: os grãos `dots` (texto longo) remontam o cubo.
    pub fn gather(sc: &Scene, pr: Proj, grid: (usize, usize, usize), scheme: Scheme, dots: &[Dot]) -> Self {
        let srcs = sample_cube(sc, pr, grid, scheme);
        if srcs.is_empty() || dots.is_empty() {
            return Morph::default();
        }
        let mut rng = Rng(dots.len() as u64 * 2654435761 | 1);
        let n = srcs.len().max(dots.len());
        let parts = (0..n)
            .map(|i| {
                let (src, c0) = srcs[(rng.next() * srcs.len() as f64) as usize % srcs.len()];
                let d = dots[i % dots.len()];
                let ctrl = [(src[0] + d.x) / 2.0 + rng.range(-0.15, 0.15), (src[1] + d.y) / 2.0 + rng.range(-0.2, 0.1)];
                Particle { src, ctrl, dst: [d.x, d.y], c0, c1: d.rgb, delay: rng.next() * MAX_DELAY, phase: rng.range(0.0, 6.283) }
            })
            .collect();
        let size = grid.2 as f64 / grid.0 as f64;
        let mut m = Morph { parts, p: 1.0, dir: -1.0, clock: 0.0, dots: Vec::new(), size, handoff: false, hold: None, dur: None };
        m.step(0.0);
        m
    }

    /// Cubo (`cube`) ↔ outra forma amostrada (`shape`, ex.: o gráfico). `to_shape`:
    /// o cubo explode e as partículas pousam na forma, e somem ao chegar (a forma
    /// sólida assume); senão a forma vira partículas que remontam o cubo.
    pub fn between(cube: &[([f64; 2], [f64; 3])], shape: &[([f64; 2], [f64; 3])], grid: (usize, usize, usize), to_shape: bool) -> Self {
        if cube.is_empty() || shape.is_empty() {
            return Morph::default();
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let mut rng = Rng(seed | 1);
        let mut perm: Vec<usize> = (0..shape.len()).collect();
        for i in (1..perm.len()).rev() {
            perm.swap(i, (rng.next() * (i + 1) as f64) as usize);
        }
        let n = cube.len().max(shape.len());
        let parts = (0..n)
            .map(|i| {
                let (src, c0) = cube[i % cube.len()];
                let (dst, c1) = shape[perm[i % shape.len()]];
                let k = rng.range(0.6, 1.8);
                let ctrl = [
                    (src[0] + dst[0]) / 2.0 + (src[0] - 0.5) * k + rng.range(-0.18, 0.18),
                    (src[1] + dst[1]) / 2.0 + (src[1] - 0.5) * k + rng.range(-0.25, 0.25),
                ];
                Particle { src, ctrl, dst, c0, c1, delay: rng.next() * MAX_DELAY, phase: rng.range(0.0, 6.283) }
            })
            .collect();
        let (p, dir) = if to_shape { (0.0, 1.0) } else { (1.0, -1.0) };
        let size = grid.2 as f64 / grid.0 as f64;
        let mut m = Morph { parts, p, dir, clock: 0.0, dots: Vec::new(), size, handoff: to_shape, hold: None, dur: None };
        m.step(0.0);
        m
    }

    /// A abertura: partículas entram pelas bordas, num redemoinho, e montam o cubo
    /// (`cube`, os pontos dele na tela). Ao chegar, somem e o cubo sólido assume.
    /// Com `set_hold`, a montagem para antes do fim (o cubo incompleto) até a LLM carregar.
    pub fn assemble(cube: &[([f64; 2], [f64; 3])], grid: (usize, usize, usize)) -> Self {
        if cube.is_empty() {
            return Morph::default();
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let mut rng = Rng(seed | 1);
        let parts = cube
            .iter()
            .map(|&(dst, c1)| {
                // de um anel em volta do centro, boa parte fora da tela
                let (a, r) = (rng.range(0.0, std::f64::consts::TAU), rng.range(0.55, 0.95));
                let src = [0.5 + r * a.cos(), 0.5 + r * a.sin()];
                // o controle gira o caminho: elas chegam em espiral
                let (ca, cr) = (a + rng.range(0.9, 1.6), r * rng.range(0.35, 0.6));
                let ctrl = [0.5 + cr * ca.cos(), 0.5 + cr * ca.sin()];
                Particle { src, ctrl, dst, c0: c1.map(|c| c * 0.35), c1, delay: rng.next() * MAX_DELAY, phase: rng.range(0.0, 6.283) }
            })
            .collect();
        let size = grid.2 as f64 / grid.0 as f64;
        let mut m = Morph { parts, p: 0.0, dir: 1.0, clock: 0.0, dots: Vec::new(), size, handoff: true, hold: None, dur: Some(2.8) };
        m.step(0.0);
        m
    }

    /// Teto do progresso (0–1), ou `None` para terminar.
    pub fn set_hold(&mut self, hold: Option<f64>) {
        self.hold = hold;
    }

    /// Avança o tempo e recalcula as posições (em paralelo).
    /// Devolve `true` se há algo novo para desenhar.
    pub fn step(&mut self, dt: f64) -> bool {
        if !self.active() {
            return false;
        }
        self.clock += dt;
        self.p = (self.p + self.dir * dt / self.dur.unwrap_or(DURATION)).clamp(0.0, 1.0);
        if let Some(cap) = self.hold.filter(|_| self.dir > 0.0) {
            self.p = self.p.min(cap); // esperando: não passa do teto
        }
        if (self.p <= 0.0 && self.dir < 0.0) || (self.p >= 1.0 && self.handoff) {
            *self = Morph::default(); // voltou a ser cubo (ou a forma sólida assumiu)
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

/// Pontos do cubo visível, com a cor que têm na tela (uma linha por tarefa).
pub fn sample_cube(sc: &Scene, pr: Proj, (gw, gh, step): (usize, usize, usize), scheme: Scheme) -> Vec<([f64; 2], [f64; 3])> {
    let polys = Poly::build(sc, pr);
    let rows: Vec<usize> = (0..gh).step_by(step).collect();
    rows.par_iter()
        .flat_map_iter(|&y| {
            let polys = &polys;
            (0..gw).step_by(step).filter_map(move |x| {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                // a face mais próxima da câmera (várias caixas no gráfico)
                let (q, p) = polys
                    .iter()
                    .filter(|q| q.near(px, py, 0.0) && q.dist(px, py) >= 0.0)
                    .map(|q| (q, q.point(px, py)))
                    .max_by(|a, b| a.1[2].total_cmp(&b.1[2]))?;
                let rgb = shade_smooth(compute_light(&p, &q.n), scheme);
                Some(([px / gw as f64, py / gh as f64], rgb))
            })
        })
        .collect()
}

/// Pontos que desenham o texto, centralizado e em várias linhas, e a cor de cada um.
fn text_targets(d: &Dims, spacing: [f64; 2], scheme: Scheme, text: &str) -> (Vec<[f64; 2]>, Vec<[f64; 3]>) {
    text_in(d, spacing, scheme, font::layout(text, MAX_LINE), [0.07, 0.1, 0.86, 0.8])
}

/// Pontos de um texto já diagramado (`font::layout`), o maior possível dentro
/// da caixa [x, y, largura, altura] (frações da área) e centralizado nela.
fn text_in(d: &Dims, spacing: [f64; 2], scheme: Scheme, (px, cols, rows): (Vec<(f64, f64)>, f64, f64), [bx, by, bw, bh]: [f64; 4]) -> (Vec<[f64; 2]>, Vec<[f64; 3]>) {
    // proporção física da área (largura / altura), para os pixels da fonte saírem quadrados
    let aspect = (d.wi as f64 * d.cell_px.0) / (d.hi as f64 * d.cell_px.1).max(1.0);
    let mut sx = bw / cols;
    let mut sy = sx * aspect;
    if rows * sy > bh {
        sy = bh / rows;
        sx = sy / aspect;
    }
    let (x0, y0) = (bx + (bw - cols * sx) / 2.0, by + (bh - rows * sy) / 2.0);
    let kx = (sx / spacing[0]).round().max(1.0) as usize;
    let ky = (sy / spacing[1]).round().max(1.0) as usize;

    let (mut pts, mut colors) = (Vec::new(), Vec::new());
    for &(c, r) in &px {
        for j in 0..ky {
            for i in 0..kx {
                let fy = r + (j as f64 + 0.5) / ky as f64;
                pts.push([x0 + (c + (i as f64 + 0.5) / kx as f64) * sx, y0 + fy * sy]);
                // degradê por linha de texto: topo de cada letra mais claro
                let local = (fy % (font::ROWS as f64 + 3.0)) / font::ROWS as f64;
                colors.push(shade_smooth(0.95 - 0.45 * local.min(1.0), scheme));
            }
        }
    }
    (pts, colors)
}

#[cfg(test)]
mod tests {
    use super::Morph;

    #[test]
    fn abertura_espera_a_llm() {
        let cube: Vec<([f64; 2], [f64; 3])> = (0..50).map(|i| ([0.4 + i as f64 * 0.004, 0.5], [200.0, 120.0, 80.0])).collect();
        let mut m = Morph::assemble(&cube, (100, 100, 2));
        assert!(m.active());
        m.set_hold(Some(0.9));
        for _ in 0..400 {
            m.step(0.05); // 20 s esperando: nunca completa
        }
        assert!(m.active() && (m.p - 0.9).abs() < 1e-9);
        m.set_hold(None); // a LLM carregou
        for _ in 0..40 {
            m.step(0.05);
        }
        assert!(!m.active(), "montada, as partículas somem e o cubo sólido assume");
    }
}
