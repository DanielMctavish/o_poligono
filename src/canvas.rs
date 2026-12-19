//! Dimensões da tela, buffers reaproveitados entre quadros e a grade braille.

use std::fmt::Write as _;

use rayon::prelude::*;

use crate::config::{BG_SEQ, MIN_COLS, MIN_ROWS};
use crate::geometry::Proj;
use crate::gfx::{self, HdFrame};
use crate::light::q4;
use crate::math::V3;

pub const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

#[inline]
pub fn bayer(x: usize, y: usize) -> f64 {
    (BAYER[y & 3][x & 3] as f64 + 0.5) / 16.0
}

#[inline]
pub fn braille(code: u8) -> char {
    char::from_u32(0x2800 | code as u32).unwrap_or(' ')
}

// ─── Escapes de cor ────────────────────────────────────────────────────
#[inline]
pub fn push_fg(line: &mut String, c: [u8; 3]) {
    let _ = write!(line, "\x1b[38;2;{};{};{}m", c[0], c[1], c[2]);
}

#[inline]
pub fn push_bg(line: &mut String, c: [u8; 3]) {
    let _ = write!(line, "\x1b[48;2;{};{};{}m", c[0], c[1], c[2]);
}

#[inline]
pub fn push_fg_bg(line: &mut String, f: [u8; 3], b: [u8; 3]) {
    let _ = write!(line, "\x1b[38;2;{};{};{};48;2;{};{};{}m", f[0], f[1], f[2], b[0], b[1], b[2]);
}

// ─── Dimensões ─────────────────────────────────────────────────────────
#[derive(Clone, Copy)]
pub struct Dims {
    pub cols: usize,
    pub rows: usize,
    pub wi: usize, // células internas (largura)
    pub hi: usize, // células internas (altura)
    pub bw: usize, // grade braille (etapas 1–6)
    pub bh: usize,
    pub pw: usize, // grade half-block (etapa 7)
    pub ph: usize,
    pub cell_px: (f64, f64), // tamanho de uma célula em pixels reais (etapa 8)
}

impl Dims {
    pub fn new(cols: u16, rows: u16, cell_px: (f64, f64)) -> Self {
        let (cols, rows) = (cols as usize, rows as usize);
        let wi = cols.saturating_sub(2);
        let hi = rows.saturating_sub(3);
        Dims { cols, rows, wi, hi, bw: wi * 2, bh: hi * 4, pw: wi, ph: hi * 2, cell_px }
    }

    /// Tamanho atual do terminal, em células e em pixels.
    pub fn query() -> std::io::Result<Self> {
        let (c, r) = crossterm::terminal::size()?;
        Ok(Dims::new(c, r, gfx::cell_px()))
    }

    pub fn ok(&self) -> bool {
        self.cols >= MIN_COLS && self.rows >= MIN_ROWS
    }
}

// ─── Buffers ───────────────────────────────────────────────────────────
/// Tudo o que um quadro precisa, alocado uma vez por tamanho de tela.
pub struct Buffers {
    pub d: Dims,
    // etapas 1–5: pontos braille com cor média por célula
    pub code: Vec<u8>,
    pub cr: Vec<f32>,
    pub cg: Vec<f32>,
    pub cb: Vec<f32>,
    pub cn: Vec<u16>,
    pub dots: Vec<(f64, f64, [f64; 3])>,
    // etapa 6: luz por subpixel e arestas
    pub face_s: Vec<f32>,
    pub edge_s: Vec<u8>,
    // células cobertas no último quadro (hit-test do clique)
    pub cov: Vec<u8>,
    // texto de cada linha interna, reaproveitado
    pub lines: Vec<String>,
    // etapa 8: imagem em pixels reais
    pub hd: HdFrame,
    // etapa 7: pixels das partículas (efeito Hello world)
    pub pix: Vec<u8>,
    // rótulos em texto do terminal por cima do quadro: (linha, coluna, texto, cor)
    pub notes: Vec<(usize, usize, String, [u8; 3])>,
}

impl Buffers {
    pub fn new(d: Dims) -> Self {
        let nc = d.wi * d.hi;
        let ns = d.bw * d.bh;
        Buffers {
            d,
            code: vec![0; nc],
            cr: vec![0.0; nc],
            cg: vec![0.0; nc],
            cb: vec![0.0; nc],
            cn: vec![0; nc],
            dots: Vec::new(),
            face_s: vec![-1.0; ns],
            edge_s: vec![0; ns],
            cov: vec![0; nc],
            lines: (0..d.hi).map(|_| String::with_capacity(d.wi * 32)).collect(),
            hd: HdFrame::new(d.wi, d.hi, d.cell_px),
            pix: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn clear_cells(&mut self) {
        self.code.fill(0);
        self.cr.fill(0.0);
        self.cg.fill(0.0);
        self.cb.fill(0.0);
        self.cn.fill(0);
    }

    pub fn covered(&self, cx: i32, cy: i32) -> bool {
        cx >= 0
            && cy >= 0
            && (cx as usize) < self.d.wi
            && (cy as usize) < self.d.hi
            && self.cov[cy as usize * self.d.wi + cx as usize] != 0
    }

    pub fn plot(&mut self, sx: f64, sy: f64, rgb: [f64; 3]) {
        let (x, y) = (sx.floor(), sy.floor());
        if x < 0.0 || y < 0.0 || x >= self.d.bw as f64 || y >= self.d.bh as f64 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let ci = (y >> 2) * self.d.wi + (x >> 1);
        self.code[ci] |= BRAILLE_BITS[y & 3][x & 1];
        self.cr[ci] += rgb[0] as f32;
        self.cg[ci] += rgb[1] as f32;
        self.cb[ci] += rgb[2] as f32;
        self.cn[ci] = self.cn[ci].saturating_add(1);
    }

    /// Vértice: bolinha 2×2.
    pub fn cluster(&mut self, sx: f64, sy: f64, rgb: [f64; 3]) {
        for dy in 0..2 {
            for dx in 0..2 {
                self.plot(sx - 1.0 + dx as f64, sy - 1.0 + dy as f64, rgb);
            }
        }
    }

    pub fn dot_line(&mut self, pa: &V3, pb: &V3, step: f64, pr: &Proj, color: &dyn Fn(&V3) -> [f64; 3]) {
        let (a, b) = (pr.project(pa), pr.project(pb));
        let n = ((b.sx - a.sx).hypot(b.sy - a.sy) / step).ceil().max(1.0) as usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let p: V3 = std::array::from_fn(|k| pa[k] + t * (pb[k] - pa[k]));
            let q = pr.project(&p);
            self.plot(q.sx, q.sy, color(&p));
        }
    }

    /// Converte as células braille em linhas de texto, uma linha por tarefa.
    pub fn cells_to_lines(&mut self) {
        let wi = self.d.wi;
        let (code, cr, cg, cb, cn) = (&self.code, &self.cr, &self.cg, &self.cb, &self.cn);
        self.lines
            .par_iter_mut()
            .zip(self.cov.par_chunks_mut(wi))
            .enumerate()
            .for_each(|(cy, (line, cov))| {
                line.clear();
                line.push('│');
                line.push_str(BG_SEQ);
                let mut last: Option<[u8; 3]> = None;
                for (cx, cv) in cov.iter_mut().enumerate() {
                    let ci = cy * wi + cx;
                    let c = code[ci];
                    if c == 0 {
                        line.push(' ');
                        continue;
                    }
                    let n = cn[ci] as f64;
                    let rgb = [q4(cr[ci] as f64 / n), q4(cg[ci] as f64 / n), q4(cb[ci] as f64 / n)];
                    if last != Some(rgb) {
                        push_fg(line, rgb);
                        last = Some(rgb);
                    }
                    line.push(braille(c));
                    *cv = 1;
                }
                line.push_str("\x1b[0m│");
            });
    }
}
