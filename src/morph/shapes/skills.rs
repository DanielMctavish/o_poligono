//! "Me mostra suas skills": as partículas viram uma árvore. À esquerda, o
//! coração (a LLM), vermelho, batendo; no meio, um módulo por área de
//! skills/ (CSS, Node.js, React...), com as lições e a força; à direita, os
//! ramos de cada módulo (um por assunto treinado), do mais forte ao mais
//! fraco, com a barra de antes → depois do treino. A cada batida, energia
//! verde sai do coração e corre pelos galhos. Rola com o scroll do mouse ou
//! as setas; Esc (ou Enter vazio) volta ao cubo.

use super::super::text_in;
use super::{heart, Activity, Kind, Pts};
use crate::canvas::Dims;
use crate::font;
use crate::light::{shade_smooth, Scheme};

pub struct Branch {
    pub name: String,
    pub lessons: usize,
    /// Força antes e depois do treino (0–1), se o assunto foi medido.
    pub score: Option<(f64, f64)>,
}

pub struct Skill {
    pub name: String,
    pub lessons: usize,
    /// Força de 0 a 1 (média de teoria e prática nos treinos), se medida.
    pub strength: Option<f64>,
    pub branches: Vec<Branch>,
}

const GREEN: [f64; 3] = [90.0, 255.0, 140.0];
/// Linhas (de ramo) entre um módulo e o próximo.
const GAP: f64 = 1.6;

impl Activity {
    /// Rola o mapa de skills (em linhas de ramo), deslizando; `false` se não é o mapa.
    pub fn scroll_by(&mut self, delta: f64) -> bool {
        if self.kind != Kind::Skills {
            return false;
        }
        self.scroll = (self.scroll + delta).clamp(0.0, max_scroll(&self.skills, f64::from_bits(self.view.load(std::sync::atomic::Ordering::Relaxed))));
        true
    }

    /// Arrasta o mapa de skills: `cells` linhas do terminal (para baixo, positivo),
    /// num terminal de `hi` linhas; a árvore acompanha o mouse na hora.
    pub fn pan(&mut self, cells: f64, hi: usize, grid: (usize, usize, usize)) {
        let row = row_height(grid.2 as f64 / grid.1 as f64);
        let rows = cells / hi.max(1) as f64 / row;
        if self.scroll_by(-rows) {
            self.shown = self.scroll;
        }
    }
}

/// Altura de uma linha de ramo (fração da tela), para caber o texto.
pub fn row_height(spacing_y: f64) -> f64 {
    (spacing_y * 11.0).max(0.045)
}

/// Até onde dá para rolar, com `view` linhas na tela.
pub fn max_scroll(skills: &[Skill], view: f64) -> f64 {
    (rows(skills) - view + 1.0).max(0.0)
}

/// Altura total da árvore, em linhas de ramo.
pub fn rows(skills: &[Skill]) -> f64 {
    skills.iter().map(|s| (s.branches.len() as f64).max(3.0) + GAP).sum::<f64>() + 1.0
}

/// Tom `v` da paleta, misturado com o verde da energia na medida `e` (0–1).
fn tone(scheme: Scheme, v: f64, e: f64) -> [f64; 3] {
    let c = shade_smooth(v, scheme);
    std::array::from_fn(|k| c[k] + (GREEN[k] - c[k]) * e.clamp(0.0, 1.0))
}

struct Ink {
    out: Pts,
    spacing: [f64; 2],
    scheme: Scheme,
}

impl Ink {
    fn put(&mut self, x: f64, y: f64, rgb: [f64; 3]) {
        if (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y) {
            self.out.push(([x, y], rgb));
        }
    }

    /// Curva suave de `a` a `b` (sai e chega na horizontal), com a cor de cada trecho `u`.
    fn link(&mut self, a: [f64; 2], b: [f64; 2], gap: f64, color: impl Fn(f64) -> [f64; 3]) {
        let mid = (a[0] + b[0]) / 2.0;
        let at = |u: f64| {
            let w = [(1.0 - u).powi(3), 3.0 * u * (1.0 - u).powi(2), 3.0 * u * u * (1.0 - u), u.powi(3)];
            [w[0] * a[0] + (w[1] + w[2]) * mid + w[3] * b[0], (w[0] + w[1]) * a[1] + (w[2] + w[3]) * b[1]]
        };
        let len = ((b[0] - a[0]) / self.spacing[0]).hypot((b[1] - a[1]) / self.spacing[1]) * 1.15;
        let n = (len / gap).ceil().max(2.0) as usize;
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let p = at(u);
            self.put(p[0], p[1], color(u));
        }
    }

    fn line(&mut self, a: [f64; 2], b: [f64; 2], rgb: [f64; 3]) {
        let n = ((b[0] - a[0]) / self.spacing[0]).hypot((b[1] - a[1]) / self.spacing[1]).ceil().max(1.0) as usize;
        for i in 0..=n {
            let u = i as f64 / n as f64;
            self.put(a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, rgb);
        }
    }

    fn frame(&mut self, [x, y, w, h]: [f64; 4], rgb: [f64; 3]) {
        self.line([x, y], [x + w, y], rgb);
        self.line([x + w, y], [x + w, y + h], rgb);
        self.line([x + w, y + h], [x, y + h], rgb);
        self.line([x, y + h], [x, y], rgb);
    }

    /// Faixa cheia de `x0` a `x1` na altura [y, y + h].
    fn fill(&mut self, x0: f64, x1: f64, y: f64, h: f64, rgb: [f64; 3]) {
        let rows = ((h / self.spacing[1]).round() as usize).max(1);
        for r in 0..=rows {
            if x1 > x0 {
                let yy = y + h * r as f64 / rows as f64;
                self.line([x0, yy], [x1, yy], rgb);
            }
        }
    }

    /// Texto dentro da caixa, centralizado ou alinhado à esquerda.
    fn text(&mut self, d: &Dims, s: &str, area: [f64; 4], dim: f64, left: bool) {
        let (pts, colors) = text_in(d, self.spacing, self.scheme, font::layout_as(s, 40, false), area);
        let shift = if left { pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min) - area[0] } else { 0.0 };
        for (p, c) in pts.into_iter().zip(colors) {
            self.put(p[0] - shift, p[1], c.map(|k| k * dim));
        }
    }
}

/// Brilho de um pulso na posição `at` de uma ligação (u em 0–1).
fn pulse(u: f64, at: f64) -> f64 {
    if !(-0.1..=1.1).contains(&at) {
        return 0.0;
    }
    (-((u - at) / 0.06).powi(2)).exp()
}

/// Energia das últimas batidas no trecho `u` de uma ligação que começa
/// `delay` segundos depois da batida e leva `travel` segundos para ser percorrida.
fn energy(t: f64, u: f64, delay: f64, travel: f64) -> f64 {
    heart::beats(t, 3).map(|age| pulse(u, (age - delay) / travel)).fold(0.0, f64::max)
}

/// A árvore no instante `t` (segundos desde que pousou), rolada `scroll` linhas.
pub fn render(d: &Dims, (gw, gh, step): (usize, usize, usize), scheme: Scheme, skills: &[Skill], t: f64, scroll: f64) -> Pts {
    let aspect = (d.wi as f64 * d.cell_px.0) / (d.hi as f64 * d.cell_px.1).max(1.0);
    let mut ink = Ink { out: Vec::new(), spacing: [step as f64 / gw as f64, step as f64 / gh as f64], scheme };
    let row = row_height(ink.spacing[1]);
    let view = 1.0 / row;
    let total = rows(skills);
    let scroll = scroll.clamp(0.0, max_scroll(skills, view));
    let y_of = |r: f64| (r - scroll + 0.6) * row;

    let hc = [0.1, 0.5];
    let hr = [0.075 / aspect.max(0.5) * 1.6, 0.15];
    let ds = ink.spacing;
    for (p, c) in heart::points(hc, hr, ds, t, (t / 0.7).clamp(0.0, 1.0)) {
        ink.put(p[0], p[1], c);
    }

    let (bx, bw) = (0.24, 0.2); // coluna dos módulos
    let (rx, rw) = (0.52, 0.46); // coluna dos ramos
    let mut r0 = 0.0;
    for (i, s) in skills.iter().enumerate() {
        let height = (s.branches.len() as f64).max(3.0);
        let (span, mid) = (r0, y_of(r0 + height / 2.0 - 0.5));
        r0 += height + GAP;
        let age = t - 0.6 - i as f64 * 0.35;
        if age <= 0.0 {
            continue;
        }
        let force = s.strength.unwrap_or(0.4);
        // coração → módulo (a ligação cresce; a energia leva 0,7 s)
        let from = [hc[0] + hr[0] * 0.55, hc[1]];
        let grown = ((age - 0.1) / 0.5).clamp(0.0, 1.0);
        let to = [from[0] + (bx - from[0]) * grown, from[1] + (mid - from[1]) * grown];
        let gap = if s.strength.is_some() { 1.0 } else { 2.2 }; // sem placar: tracejada
        ink.link(from, to, gap, |u| tone(scheme, 0.3 + 0.3 * force, energy(t, u, 0.0, 0.7) * (0.5 + 0.5 * force)));
        let bh = row * 2.6;
        if grown < 1.0 || mid + bh < 0.0 || mid - bh > 1.0 {
            continue; // ainda chegando, ou fora da tela
        }
        let rect = [bx, mid - bh / 2.0, bw, bh];
        ink.frame(rect, tone(scheme, 0.8, (energy(t, 1.0, 0.0, 0.7) * 2.0).min(0.7)));
        ink.text(d, &s.name, [bx + 0.012, rect[1] + bh * 0.1, bw - 0.024, bh * 0.42], 1.0, false);
        let stats = match s.strength {
            Some(f) => format!("{}  {}%", lessons(s.lessons), (f * 100.0).round()),
            None => lessons(s.lessons),
        };
        ink.text(d, &stats, [bx + 0.012, rect[1] + bh * 0.6, bw - 0.024, bh * 0.25], 0.8, false);
        // módulo → ramos (a energia continua depois de chegar ao módulo)
        for (j, b) in s.branches.iter().enumerate() {
            let y = y_of(span + j as f64);
            if age - 0.6 - j as f64 * 0.04 <= 0.0 || !(-row..1.0 + row).contains(&y) {
                continue;
            }
            let after = b.score.map_or(0.0, |s| s.1);
            ink.link([bx + bw, mid], [rx - 0.008, y], 1.3, |u| tone(scheme, 0.22 + 0.35 * after, energy(t, u, 0.7, 0.6) * (0.3 + 0.7 * after)));
            branch(&mut ink, d, b, [rx, y - row * 0.42, rw, row * 0.84], t);
        }
    }
    if total > view {
        scrollbar(&mut ink, scroll / (total - view + 1.0), view / total);
    }
    ink.out
}

/// Um ramo: nome, barra (antes apagado, o ganho do treino em verde) e "antes% > depois%".
fn branch(ink: &mut Ink, d: &Dims, b: &Branch, [x, y, w, h]: [f64; 4], t: f64) {
    let name_w = w * 0.42;
    let s = ink.scheme;
    ink.text(d, &b.name, [x, y, name_w, h * 0.8], 0.95, true);
    let bar = [x + name_w + 0.01, y + h * 0.3, w * 0.3, h * 0.36];
    ink.frame(bar, tone(s, 0.4, 0.0));
    let label = match b.score {
        Some((before, after)) => {
            ink.fill(bar[0], bar[0] + bar[2] * before, bar[1], bar[3], tone(s, 0.5, 0.0));
            let shine = 0.55 + 0.35 * (t * 2.0 + y * 9.0).sin().max(0.0);
            ink.fill(bar[0] + bar[2] * before, bar[0] + bar[2] * after, bar[1], bar[3], tone(s, 0.75, shine));
            let (was, now) = ((before * 100.0).round(), (after * 100.0).round());
            if now > was { format!("{was}% > {now}%") } else { format!("{now}%") } // antes > depois do treino
        }
        None => lessons(b.lessons),
    };
    ink.text(d, &label, [bar[0] + bar[2] + 0.012, y + h * 0.1, w - name_w - bar[2] - 0.022, h * 0.7], 0.85, true);
}

fn lessons(n: usize) -> String {
    if n == 1 { "1 LIÇÃO".into() } else { format!("{n} LIÇÕES") }
}

/// A barrinha da direita: onde a tela está na árvore inteira.
fn scrollbar(ink: &mut Ink, at: f64, size: f64) {
    let (x, s) = (0.993, ink.scheme);
    ink.line([x, 0.02], [x, 0.98], tone(s, 0.25, 0.0));
    let top = 0.02 + 0.96 * (1.0 - size) * at;
    ink.line([x, top], [x, top + 0.96 * size], tone(s, 0.85, 0.2));
}
