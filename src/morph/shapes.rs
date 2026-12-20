//! Enquanto o Polígono trabalha, as partículas tomam a forma do que ele está
//! fazendo: pensando (processador no soquete, bits correndo pelas trilhas),
//! buscando (globo com sites acesos), abrindo página (folha com texto correndo), terminal (bloco com
//! `>_`), criando arquivos (pasta com blocos empilhados), navegador visível
//! (olho), pedindo aprovação (a pergunta escrita em partículas) e servidores
//! rodando (um rack, uma gaveta por porta).

mod ask;
mod cpu;
mod draw;
mod heart;
mod rack;
mod skills;

pub use ask::detail;
pub use skills::{Branch, Skill};

use std::f64::consts::{PI, TAU};

use super::Rng;
use crate::canvas::Dims;
use crate::font;
use crate::light::Scheme;
use crate::math::{mul, rx, ry, V3};
use draw::Pen;

/// Pontos em coordenadas normalizadas (0–1 da área) com a cor de cada um.
pub type Pts = Vec<([f64; 2], [f64; 3])>;

const PAGES_PER_SEARCH: usize = 4; // a busca lê até 4 páginas: um site aceso por página

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Think,
    Search,
    Page,
    Term,
    Files,
    Eye,
    Ask(&'static str),
    Skills,
    Server,
    Cube, // nenhuma forma: volta a ser o cubo (o último servidor parou)
}

impl Kind {
    /// O que ele está fazendo agora: o pedido de aprovação, ou o último passo.
    pub fn of(notes: &[String], pending: Option<&str>) -> Kind {
        if let Some(p) = pending {
            return Kind::Ask(ask::question(p));
        }
        for n in notes.iter().rev() {
            return match n.as_str() {
                "servidores: nenhum" => Kind::Cube,
                n if n.starts_with("servidores:") => Kind::Server,
                n if n.starts_with("buscando:") => Kind::Search,
                n if n.starts_with("abrindo:") => Kind::Page,
                n if n.starts_with("requisição:") => Kind::Search,
                n if n.starts_with("executando:") || n.starts_with("servidor:") => Kind::Term,
                n if n.starts_with("abrindo no seu navegador") => Kind::Eye,
                n if n.starts_with("escreveu:") || n.starts_with("editou:") => Kind::Files,
                n if n.starts_with("lendo:") || n.starts_with("procurando:") || n.starts_with("estrutura:") => Kind::Page,
                "mostrando o navegador" => Kind::Eye,
                n if n.starts_with("clicar em") || n.starts_with("digitar ") => Kind::Eye,
                "escondendo o navegador" => Kind::Think,
                _ => continue, // lições consultadas, recusas: não mudam a forma
            };
        }
        Kind::Think
    }

    /// Quantos itens a forma mostra: sites acesos, comandos, arquivos.
    fn items(self, notes: &[String]) -> usize {
        let n = |p: &str| notes.iter().filter(|x| x.starts_with(p)).count();
        match self {
            Kind::Search => n("buscando:") * PAGES_PER_SEARCH,
            Kind::Term => n("executando:"),
            Kind::Files => n("escreveu:") + n("editou:"),
            _ => 0,
        }
    }
}

pub struct Activity {
    pub kind: Kind,
    clock: f64,     // só anda com a forma parada na tela (não durante o voo)
    flash: f64,     // piscada geral a cada comando novo
    born: Vec<f64>, // quando cada item apareceu
    pub detail: String, // no pedido de aprovação: o comando, o arquivo, o endereço
    pub skills: Vec<Skill>, // no mapa de skills: as áreas
    scroll: f64,            // no mapa de skills: até onde rolar (linhas de ramo)
    shown: f64,             // ... e onde a tela está agora (desliza até `scroll`)
    view: std::sync::atomic::AtomicU64, // ... quantas linhas cabem na tela (f64, do último desenho)
    units: Vec<rack::Unit>, // no rack: as gavetas (uma por porta)
}

impl Activity {
    pub fn new(kind: Kind) -> Self {
        Activity { kind, clock: 0.0, flash: 0.0, born: Vec::new(), detail: String::new(), skills: Vec::new(), scroll: 0.0, shown: 0.0, view: 10f64.to_bits().into(), units: Vec::new() }
    }


    pub fn set_kind(&mut self, kind: Kind) {
        if kind != self.kind {
            self.kind = kind;
            self.born.clear();
            self.units.clear();
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.clock += dt;
        self.shown += (self.scroll - self.shown) * (1.0 - (-dt * 14.0).exp()); // rolagem que desliza
        self.flash = (self.flash - dt * 1.5).max(0.0);
        // rack: a gaveta que virou areia sai; as de cima deslizam e fecham o buraco
        let now = self.clock;
        self.units.retain(|u| u.died.is_none_or(|d| now - d < rack::FALL));
        for (i, u) in self.units.iter_mut().enumerate() {
            u.slot += (i as f64 - u.slot) * (1.0 - (-dt * 6.0).exp());
        }
    }

    /// Acompanha os itens novos; os que chegam juntos acendem um após o outro.
    pub fn sync(&mut self, notes: &[String]) {
        if self.kind == Kind::Server {
            self.sync_rack(notes);
        }
        let n = self.kind.items(notes);
        let first = self.born.len();
        if n > first && first > 0 && self.kind == Kind::Term {
            self.flash = 1.0;
        }
        for i in first..n {
            self.born.push(self.clock + (i - first) as f64 * 0.45);
        }
    }

    /// As gavetas seguem as notas "servidores: ...": porta nova entra, porta que sumiu
    /// (servidor parado) vira areia. Quem já tinha parado ao chegar aqui aparece e logo cai.
    fn sync_rack(&mut self, notes: &[String]) {
        let lists: Vec<Vec<&str>> = notes.iter()
            .filter_map(|n| n.strip_prefix("servidores: "))
            .map(|l| if l == "nenhum" { Vec::new() } else { l.split(", ").collect() })
            .collect();
        let Some(now) = lists.last() else { return };
        let (t, mut k) = (self.clock, 0.0);
        for list in &lists {
            for &p in list {
                if !self.units.iter().any(|u| u.label == p) {
                    let born = t + k * 0.25;
                    k += 1.0;
                    let died = (!now.contains(&p)).then_some(born + 1.2);
                    self.units.push(rack::Unit { label: p.to_string(), born, died, slot: self.units.len() as f64 });
                }
            }
        }
        for u in self.units.iter_mut().filter(|u| u.died.is_none() && !now.contains(&u.label.as_str())) {
            u.died = Some((t + 0.3).max(u.born + 0.8));
        }
    }

    pub fn sample(&self, d: &Dims, grid: (usize, usize, usize), zoom: f64, scheme: Scheme) -> Pts {
        let t = self.clock;
        if let Kind::Ask(text) = self.kind {
            return ask::render(d, grid, scheme, text, &self.detail, t);
        }
        if self.kind == Kind::Skills {
            let view = 1.0 / skills::row_height(grid.2 as f64 / grid.1 as f64);
            self.view.store(view.to_bits(), std::sync::atomic::Ordering::Relaxed);
            return skills::render(d, grid, scheme, &self.skills, t, self.shown);
        }
        let rot = match self.kind {
            Kind::Think => mul(&rx(-0.62 + 0.06 * (t * 0.5).sin()), &ry(0.3 * (t * 0.35).sin())),
            Kind::Search => mul(&rx(0.4), &ry(t * 0.5)),
            Kind::Page => mul(&rx(-0.2 + 0.08 * (t * 0.6).sin()), &ry(0.35 * (t * 0.4).sin())),
            Kind::Term => mul(&rx(0.28), &ry(-0.45 + 0.35 * (t * 0.5).sin())),
            Kind::Files => mul(&rx(0.35), &ry(0.3 + 0.6 * (t * 0.35).sin())),
            Kind::Server => mul(&rx(0.22), &ry(-0.5 + 0.3 * (t * 0.4).sin())),
            _ => mul(&rx(0.1 * (t * 0.5).sin()), &ry(0.25 * (t * 0.4).sin())),
        };
        let scale = grid.0.min(grid.1) as f64 * 0.2 * zoom;
        let mut pen = Pen::new(rot, scale, grid, scheme, self.flash);
        match self.kind {
            Kind::Think => cpu::draw(&mut pen, t),
            Kind::Search => globe(&mut pen, t, &self.born),
            Kind::Page => page(&mut pen, t),
            Kind::Term => terminal(&mut pen, t, self.flash),
            Kind::Files => files(&mut pen, t, &self.born),
            Kind::Server => rack::draw(&mut pen, t, &self.units),
            _ => eye(&mut pen, t),
        }
        pen.pts
    }
}

/// Brilho de um pulso que corre por uma curva (u em 0–1).
fn pulse(u: f64, at: f64) -> f64 {
    let d = (u - at.rem_euclid(1.0)).abs();
    (-(d.min(1.0 - d) / 0.06).powi(2)).exp()
}

fn sphere(lat: f64, lon: f64, r: f64) -> V3 {
    [r * lat.cos() * lon.cos(), r * lat.sin(), r * lat.cos() * lon.sin()]
}

fn globe(pen: &mut Pen, t: f64, born: &[f64]) {
    let r = 1.3;
    for lat in [-60.0f64, -30.0, 0.0, 30.0, 60.0] {
        pen.curve(|u| sphere(lat.to_radians(), u * TAU, r), |_, _| Some(-0.1));
    }
    for k in 0..6 {
        let lon = k as f64 * PI / 6.0;
        pen.curve(|u| sphere(u * TAU, lon, r), |_, _| Some(-0.1));
    }
    // cada site nasce perto do anterior: os arcos são saltos curtos pelo globo
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut lat, mut lon) = (0.3, 0.0);
    let sites: Vec<V3> = (0..born.len())
        .map(|_| {
            lat = (lat + rng.range(-0.5, 0.5)).clamp(-1.0, 1.0);
            lon += rng.range(0.45, 0.9);
            sphere(lat, lon, r)
        })
        .collect();
    for (i, &b) in born.iter().enumerate() {
        let age = t - b;
        if age < 0.0 {
            continue;
        }
        let p = sites[i];
        let grow = (age / 1.0).min(1.0);
        let at = t * 0.6 + i as f64 * 0.3;
        if i == 0 {
            // o primeiro site manda um feixe para fora
            pen.curve(|u| p.map(|c| c * (1.0 + 0.5 * u * grow)), |u, _| Some(0.4 + 0.5 * pulse(u, at)));
        } else {
            // os outros: um arco que sobe do site anterior e pousa neste
            let q = sites[i - 1];
            pen.curve(
                |u| {
                    let u = u * grow;
                    let m: V3 = std::array::from_fn(|k| q[k] + (p[k] - q[k]) * u);
                    let len = m.iter().map(|c| c * c).sum::<f64>().sqrt().max(1e-6);
                    m.map(|c| c / len * (r + 0.45 * (PI * u).sin()))
                },
                |u, _| Some(0.4 + 0.5 * pulse(u, at)),
            );
        }
        pen.spark(p, pen.ds * 2.5, 0.6 + 0.4 * (t * 4.0 + i as f64).sin().abs());
    }
}

fn page(pen: &mut Pen, t: f64) {
    let (w, h) = (0.85, 1.1);
    let z = |x: f64| 0.12 * (1.7 * x + t * 1.3).sin() - 0.25 * (x / w).powi(2);
    let at = |x: f64, y: f64| [x, y, z(x)];
    pen.patch(|u, v| at(-w + 2.0 * w * u, -h + 2.0 * h * v), (2.0 * w, 2.0 * h), 3.5, -0.45);
    for (a, b) in [((-w, -h), (w, -h)), ((w, -h), (w, h)), ((w, h), (-w, h)), ((-w, h), (-w, -h))] {
        pen.curve(|u| at(a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u), |_, _| Some(0.25));
    }
    // linhas de texto subindo pela folha, como uma página sendo lida
    let lh = 0.15;
    let shift = t * 0.22;
    let first = (shift / lh).floor() as i64;
    for k in 0..16 {
        let y = -h + 0.14 + k as f64 * lh - shift.rem_euclid(lh);
        if y < -h + 0.1 || y > h - 0.1 {
            continue;
        }
        let mut rng = Rng(((first + k) as u64).wrapping_mul(2_654_435_761) ^ 0xA5A5 | 1);
        let end = if rng.next() < 0.2 { rng.range(-0.3, 0.4) } else { w - 0.12 };
        let mut x = -w + 0.12;
        while x < end {
            let e = (x + rng.range(0.08, 0.3)).min(end);
            pen.curve(|u| at(x + (e - x) * u, y), |_, _| Some(0.5));
            x = e + 0.06;
        }
    }
}

fn terminal(pen: &mut Pen, t: f64, flash: f64) {
    let (hw, hh, hd) = (1.1, 0.72, 0.28);
    pen.boxed([0.0; 3], [hw, hh, hd], 0.2);
    pen.patch(|u, v| [-hw + 2.0 * hw * u, -hh + 2.0 * hh * v, hd], (2.0 * hw, 2.0 * hh), 4.0, -0.35);
    // ">_" gravado na frente; o cursor pisca (mais rápido logo após um comando)
    let (px, _, th) = font::layout(">_", 8);
    let ps = 0.7 / th;
    let (x0, y0) = (-hw + 0.3, -th * ps / 2.0);
    let on = if flash > 0.0 { (t * 8.0).fract() < 0.5 } else { (t * 2.2).fract() < 0.55 };
    let k = ((ps / pen.ds).ceil() as usize).clamp(1, 6);
    for (fx, fy) in px {
        let cursor = fx >= 6.0;
        if cursor && !on {
            continue;
        }
        for j in 0..k {
            for i in 0..k {
                let (x, y) = (fx + (i as f64 + 0.5) / k as f64, fy + (j as f64 + 0.5) / k as f64);
                pen.dot([x0 + x * ps, y0 + y * ps, hd + 0.01], if cursor { 1.0 } else { 0.85 });
            }
        }
    }
}

fn files(pen: &mut Pen, t: f64, born: &[f64]) {
    let n = born.len();
    let bh = if n <= 6 { 0.22 } else { 1.4 / n as f64 };
    let gap = bh * 0.25;
    let stack = n as f64 * (bh + gap);
    let base = (0.32 + stack) / 2.0 - 0.16; // centro da base: tudo centralizado na altura
    // a pasta: uma bandeja com o fundo em pé e a aba no alto
    pen.boxed([0.0, base, 0.0], [1.0, 0.16, 0.65], 0.25);
    pen.boxed([0.0, base - 0.66, -0.62], [1.0, 0.5, 0.03], 0.05);
    pen.boxed([-0.6, base - 1.21, -0.62], [0.3, 0.05, 0.03], 0.05);
    for (i, &b) in born.iter().enumerate() {
        let age = t - b;
        if age < 0.0 {
            continue;
        }
        let fall = (1.0 - age / 0.7).max(0.0);
        let y = base - 0.16 - gap - bh / 2.0 - i as f64 * (bh + gap) - fall * fall * 2.2;
        let glow = 0.1 + 0.9 * (1.0 - age / 1.2).max(0.0);
        let hw = 0.7 - (i % 2) as f64 * 0.06;
        pen.boxed([0.0, y, 0.0], [hw, bh / 2.0, 0.45], glow);
        pen.patch(|u, v| [-hw + 2.0 * hw * u, y - bh / 2.0, -0.45 + 0.9 * v], (2.0 * hw, 0.9), 2.5, glow - 0.2);
    }
}

fn eye(pen: &mut Pen, t: f64) {
    let (w, h) = (1.5, 0.62);
    let ph = t.rem_euclid(3.7);
    let open = if ph < 0.3 { (1.0 - (PI * ph / 0.3).sin()).max(0.05) } else { 1.0 };
    let lid = move |x: f64| h * open * (1.0 - (x / w).powi(2)).max(0.0);
    let bulge = |x: f64, y: f64| 0.35 * (1.0 - (x / w).powi(2) - (y / h).powi(2)).max(0.0);
    for s in [-1.0, 1.0] {
        pen.curve(|u| { let x = -w + 2.0 * w * u; [x, s * lid(x), bulge(x, 0.0)] }, |_, _| Some(0.45));
    }
    for k in 1..8 {
        let x = -w + 2.0 * w * k as f64 / 8.0;
        let (y, out) = (-lid(x), 0.12 + 0.05 * (k % 2) as f64);
        pen.line([x, y, 0.1], [x * 1.08, y - out * open, 0.1], 0.3); // cílios
    }
    let c = [0.35 * (t * 0.6).sin(), 0.08 * (t * 0.9).sin()];
    let inside = move |p: &V3| p[1].abs() <= lid(p[0]) - 0.01;
    let disc = |r: f64, a: f64| { let (x, y) = (c[0] + r * a.cos(), c[1] + r * a.sin()); [x, y, bulge(x, y) + 0.05] };
    for (r, g) in [(0.2, 0.75), (0.28, 0.2), (0.36, 0.2), (0.45, 0.35)] {
        pen.curve(|u| disc(r, u * TAU), |_, p| inside(p).then_some(g));
    }
    for k in 0..24 {
        let a = k as f64 * TAU / 24.0;
        pen.curve(|u| disc(0.2 + 0.25 * u, a), |_, p| inside(p).then_some(0.1));
    }
    let glint = [c[0] - 0.1, c[1] - 0.1, 0.45];
    if inside(&glint) {
        pen.spark(glint, pen.ds * 2.0, 1.0);
    }
}
