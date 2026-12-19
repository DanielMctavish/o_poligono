//! Textos longos em areia: o cubo vira um reservatório de grãos e cada letra
//! da resposta é formada por grãos que voam dele, da primeira à última, no
//! ritmo da escrita da LLM. A página rola sozinha acompanhando o fim.
//!
//! Coordenadas: `x` em fração da largura; `y` da folha em fração da altura
//! (passa de 1 quando o texto é maior que a tela; a rolagem desconta).

mod layout;

use rayon::prelude::*;

use crate::font;
use crate::light::{shade_smooth, Scheme};
use crate::morph::{Dot, Rng};
use layout::{Item, Layout};

/// Até aqui a resposta vira o efeito curto (4 linhas de 16 letras grandes).
const SHORT_CHARS: usize = 64;
const MAX_COLS: usize = 110; // letras por linha, no máximo
const CHAR_W: usize = 6; // pixels da fonte por letra (5 + espaço)
const LINE_H: usize = font::ROWS + 3;
const FLY: f64 = 0.9; // segundos de voo de cada grão
const RATE: f64 = 70.0; // letras por segundo (acelera se a LLM estiver na frente)
const WOBBLE: f64 = 0.00025; // tremor das letras paradas (menor que um pixel da fonte)
const CODE_INK: [f64; 3] = [150.0, 215.0, 180.0]; // código em verde-água, para separar do texto

pub fn is_short(text: &str) -> bool {
    text.chars().count() <= SHORT_CHARS && !text.contains('\n')
}

#[derive(Clone, Copy)]
struct Grain {
    src: [f64; 2],
    ctrl: [f64; 2],
    dst: [f64; 2], // na folha
    c0: [f64; 3],
    c1: [f64; 3],
    born: f64,
    phase: f64,
}

pub struct Sand {
    pub grid: (usize, usize, usize), // (largura, altura, pixels por pixel da fonte)
    scheme: Scheme,
    res: Vec<([f64; 2], [f64; 3])>, // o cubo em grãos (embaralhado)
    used: usize,                    // grãos do cubo já gastos
    grains: Vec<Grain>,
    rng: Rng,
    layout: Layout, // diagramação incremental (texto e blocos de código)
    rows: usize,    // linhas que cabem na tela
    x0: f64,
    y0: f64,
    released: usize,
    last_line: usize, // última linha com letra já liberada
    // tempo e rolagem
    clock: f64,
    acc: f64,
    done: bool,
    leftovers: bool,
    scroll: f64, // em linhas
    top: f64,
    follow: bool,
    pub dots: Vec<Dot>,
    pub size: f64,
}

impl Sand {
    /// `res`: pontos do cubo na tela, com a cor de cada um.
    pub fn new(grid: (usize, usize, usize), mut res: Vec<([f64; 2], [f64; 3])>, scheme: Scheme) -> Self {
        let (gw, gh, s) = grid;
        let cols = (gw as f64 * 0.92 / (CHAR_W * s) as f64).floor().clamp(8.0, MAX_COLS as f64) as usize;
        let y0 = (gh as f64 * 0.04).max(s as f64);
        let rows = (((gh as f64 - 2.0 * y0) / (LINE_H * s) as f64).floor() as usize).max(1);
        let x0 = ((gw as f64 - (cols * CHAR_W * s) as f64) / 2.0).max(0.0);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let mut rng = Rng(seed | 1);
        for i in (1..res.len()).rev() {
            res.swap(i, (rng.next() * (i + 1) as f64) as usize);
        }
        res.truncate(cols * rows * 5); // o cubo se gasta ao longo de ~1/3 da primeira página
        Sand {
            grid, scheme, res, used: 0, grains: Vec::new(), rng,
            layout: Layout::new(cols), rows, x0, y0, released: 0, last_line: 0,
            clock: 0.0, acc: 0.0, done: false, leftovers: false,
            scroll: 0.0, top: 0.0, follow: true, dots: Vec::new(), size: s as f64 / gw as f64,
        }
    }

    /// Mesma resposta numa grade nova (troca de etapa ou de tamanho):
    /// as letras já formadas reaparecem prontas, sem voo.
    pub fn rebuild(&self, grid: (usize, usize, usize), text: &str) -> Self {
        let mut s = Sand::new(grid, Vec::new(), self.scheme);
        s.update(text, self.done);
        for _ in 0..self.released {
            s.release_one(-10.0);
        }
        s.leftovers = true;
        s.follow = self.follow;
        s.top = self.top;
        s
    }

    /// Recebe o texto atual (só o que é novo é diagramado).
    pub fn update(&mut self, text: &str, done: bool) {
        self.done = done;
        self.layout.feed(text, done);
    }

    pub fn words(&self) -> usize {
        self.layout.words
    }

    /// Rolagem visível, em fração da altura.
    fn scroll_y(&self) -> f64 {
        self.scroll * (LINE_H * self.grid.2) as f64 / self.grid.1 as f64
    }

    /// Solta a próxima letra da fila: seus grãos saem do cubo rumo à folha.
    fn release_one(&mut self, born: f64) {
        let Some(Item { c, line, col, code }) = self.layout.queue.pop_front() else { return };
        self.released += 1;
        self.last_line = line;
        let (gw, gh, s) = self.grid;
        let sy = self.scroll_y();
        for (fx, fy) in font::glyph(c).1 {
            let gx = self.x0 + ((col * CHAR_W + fx) * s) as f64 + s as f64 / 2.0;
            let gy = self.y0 + ((line * LINE_H + fy) * s) as f64 + s as f64 / 2.0;
            let dst = [gx / gw as f64, gy / gh as f64];
            let light = 0.95 - 0.45 * fy as f64 / font::ROWS as f64;
            let c1 = if code { CODE_INK.map(|v| v * (0.55 + 0.45 * light)) } else { shade_smooth(light, self.scheme) };
            self.spawn(dst, c1, born, sy);
        }
    }

    /// Um grão: do cubo (enquanto houver) ou de onde o cubo estava.
    fn spawn(&mut self, dst: [f64; 2], c1: [f64; 3], born: f64, sy: f64) {
        let (src, c0) = if self.used < self.res.len() {
            self.used += 1;
            self.res[self.used - 1]
        } else if !self.res.is_empty() {
            self.res[(self.rng.next() * self.res.len() as f64) as usize % self.res.len()]
        } else {
            ([0.5, 1.05], c1)
        };
        let (tx, ty) = (dst[0], dst[1] - sy);
        let k = self.rng.range(0.2, 0.7);
        let ctrl = [
            (src[0] + tx) / 2.0 + (src[0] - 0.5) * k + self.rng.range(-0.08, 0.08),
            (src[1] + ty) / 2.0 - self.rng.range(0.0, 0.2),
        ];
        let born = born + self.rng.next() * 0.12;
        let phase = self.rng.range(0.0, 6.283);
        self.grains.push(Grain { src, ctrl, dst, c0, c1, born, phase });
    }

    /// Avança o tempo: solta letras, rola a página e recalcula os grãos.
    pub fn step(&mut self, dt: f64) {
        self.clock += dt;
        self.acc += (RATE + self.layout.queue.len() as f64 * 0.5) * dt;
        while self.acc >= 1.0 && !self.layout.queue.is_empty() {
            self.acc -= 1.0;
            self.release_one(self.clock);
        }
        if self.layout.queue.is_empty() {
            self.acc = 0.0;
            if self.done && !self.leftovers {
                self.pour_leftovers();
            }
        }
        let target = if self.follow { self.max_top() } else { self.top };
        self.scroll += (target - self.scroll) * (dt * 6.0).min(1.0);

        let (clock, sy) = (self.clock, self.scroll_y());
        let mut dots: Vec<Dot> = self.grains.par_iter().filter_map(|g| g.at(clock, sy)).collect();
        // o que sobra do cubo continua lá, tremendo de leve
        dots.extend(self.res[self.used..].iter().map(|&(p, rgb)| Dot { x: p[0], y: p[1], rgb }));
        self.dots = dots;
    }

    /// Texto pronto e o cubo ainda tem grãos: eles escorrem para dentro das letras.
    fn pour_leftovers(&mut self) {
        self.leftovers = true;
        let n = self.grains.len();
        if n == 0 {
            return;
        }
        let sy = self.scroll_y();
        while self.used < self.res.len() {
            let g = self.grains[(self.rng.next() * n as f64) as usize % n];
            let born = self.clock + self.rng.next() * 0.6;
            self.spawn(g.dst, g.c1, born, sy);
        }
    }

    fn max_top(&self) -> f64 {
        (self.last_line + 1).saturating_sub(self.rows) as f64
    }

    /// Rola `delta` linhas (negativo sobe). Chegando ao fim, volta a acompanhar.
    pub fn scroll_by(&mut self, delta: isize) {
        let max = self.max_top();
        let from = if self.follow { max } else { self.top };
        self.top = (from + delta as f64).clamp(0.0, max);
        self.follow = self.top >= max;
    }

    pub fn page(&self) -> isize {
        self.rows.saturating_sub(2).max(1) as isize
    }

    /// (primeira linha visível, última, total) para a barra de status.
    pub fn position(&self) -> (usize, usize, usize) {
        let total = if self.released == 0 { 0 } else { self.last_line + 1 };
        let first = self.scroll.round() as usize;
        ((first + 1).min(total), (first + self.rows).min(total), total)
    }

    /// Terminou de escrever e todos os grãos pousaram?
    pub fn finished(&self) -> bool {
        self.done && self.layout.queue.is_empty() && self.grains.iter().all(|g| self.clock - g.born >= FLY)
    }
}

impl Grain {
    /// Posição na tela (None se estiver fora dela).
    fn at(&self, clock: f64, sy: f64) -> Option<Dot> {
        let lp = ((clock - self.born) / FLY).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - lp).powi(3); // sai rápido, pousa devagar
        let u = 1.0 - e;
        let dst = [self.dst[0], self.dst[1] - sy];
        let bez = |k: usize| u * u * self.src[k] + 2.0 * u * e * self.ctrl[k] + e * e * dst[k];
        let wob = WOBBLE * e.powi(4);
        let x = bez(0) + wob * (clock * 3.1 + self.phase).sin();
        let y = bez(1) + wob * (clock * 2.3 + self.phase * 1.7).cos();
        if !(-0.02..=1.02).contains(&y) {
            return None;
        }
        let glow = (std::f64::consts::PI * e).sin() * 0.5;
        let rgb = std::array::from_fn(|k| {
            let c = self.c0[k] * u + self.c1[k] * e;
            c + (255.0 - c) * glow
        });
        Some(Dot { x, y, rgb })
    }
}
