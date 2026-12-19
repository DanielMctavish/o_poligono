//! Gráfico de barras 3D: o cubo explode em partículas que pousam formando a
//! base e as barras baixinhas; aí o gráfico sólido assume e as barras crescem
//! uma a uma até o valor de cada uma. Na volta elas encolhem e as partículas
//! remontam o cubo. Os dados vêm da LLM em JSON.

use crate::geometry::{Proj, Scene};
use crate::math::{mul, rotate, rx, ry, Mat, V3};

const GROW: f64 = 1.3; // segundos de crescimento de cada barra
const STAGGER: f64 = 0.18; // atraso entre uma barra e a próxima
const BASE_Y: f64 = 1.15; // chão das barras (y cresce para baixo na tela)
const MAX_H: f64 = 2.3; // altura da maior barra
const WIDTH: f64 = 3.6;
const FLAT: f64 = 0.02; // meia-altura da barra antes de crescer
const MAX_BARS: usize = 8;

/// (título, unidade, barras), como veio da LLM.
pub type Data = (String, String, Vec<Bar>);

pub struct Bar {
    pub name: String,
    pub value: f64,
}

pub struct Label {
    pub text: String,
    pub x: f64, // centro, em fração da largura
    pub y: f64, // centro, em fração da altura
    pub size: f64, // altura da letra, em fração da altura
    pub rgb: [f64; 3],
}

pub struct Chart {
    pub title: String,
    unit: String,
    bars: Vec<Bar>,
    t: f64,
    dir: f64,
    pub from: Mat, // pose do cubo quando virou gráfico (volta a ela no fim)
}

/// Pose do gráfico: um pouco de cima e de lado, para ver o 3D das barras.
pub fn view() -> Mat {
    mul(&rx(-0.32), &ry(-0.42))
}

/// Lê `{"grafico": {"titulo", "unidade", "barras": [{"nome", "valor"}]}}`
/// em qualquer lugar do texto. Valores podem vir como número ou "12.500,50".
pub fn parse(text: &str) -> Option<Data> {
    let (i, j) = (text.find('{')?, text.rfind('}')?);
    let v: serde_json::Value = serde_json::from_str(text.get(i..=j)?).ok()?;
    let g = v.get("grafico").unwrap_or(&v);
    let num = |x: &serde_json::Value| {
        x.as_f64().or_else(|| {
            let s: String = x.as_str()?.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '-')).collect();
            s.replace(',', ".").parse().ok()
        })
    };
    let bars: Vec<Bar> = g["barras"]
        .as_array()?
        .iter()
        .filter_map(|b| Some(Bar { name: b["nome"].as_str()?.to_string(), value: num(&b["valor"])?.max(0.0) }))
        .take(MAX_BARS)
        .collect();
    if bars.is_empty() {
        return None;
    }
    let field = |k: &str| g[k].as_str().unwrap_or("").trim().to_string();
    Some((field("titulo"), field("unidade"), bars))
}

/// A resposta em andamento parece um gráfico (JSON)? Então não vira texto em areia.
pub fn looks_like(text: &str) -> bool {
    let t = text.trim_start().trim_start_matches("json").trim_start();
    t.starts_with('{') || text.contains("\"grafico\"")
}

fn ease_out(x: f64) -> f64 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

impl Chart {
    pub fn new((title, unit, bars): Data, from: Mat) -> Self {
        Chart { title, unit, bars, t: 0.0, dir: 1.0, from }
    }

    fn end(&self) -> f64 {
        GROW + STAGGER * (self.bars.len() - 1) as f64
    }

    /// Avança: as barras crescem (ou, na volta, encolhem até ficarem baixinhas).
    pub fn step(&mut self, dt: f64) {
        self.t = (self.t + self.dir * dt * if self.dir < 0.0 { 2.0 } else { 1.0 }).max(0.0);
    }

    pub fn showing(&self) -> bool {
        self.dir > 0.0
    }

    /// Encolheu tudo na volta: hora das partículas levarem ao cubo.
    pub fn folded(&self) -> bool {
        self.dir < 0.0 && self.t <= 0.0
    }

    /// As barras encolhem; depois as partículas remontam o cubo.
    pub fn close(&mut self) {
        self.dir = -1.0;
        self.t = self.t.min(self.end());
    }

    fn grow(&self, i: usize) -> f64 {
        ease_out((self.t - i as f64 * STAGGER) / GROW)
    }

    /// (x do centro, meia-largura, meia-profundidade, meia-altura final) de cada barra.
    fn slots(&self) -> impl Iterator<Item = (f64, f64, f64, f64)> + '_ {
        let n = self.bars.len() as f64;
        let slot = WIDTH / n;
        let hx = (slot * 0.3).min(0.5);
        let max = self.bars.iter().map(|b| b.value).fold(0.0, f64::max).max(1e-9);
        self.bars.iter().enumerate().map(move |(i, b)| {
            let x = -WIDTH / 2.0 + slot * (i as f64 + 0.5);
            (x, hx, hx.min(0.45), (MAX_H * b.value / max / 2.0).max(FLAT))
        })
    }

    /// Caixas `(centro, meias-medidas)`: a base e as barras na altura atual.
    pub fn boxes(&self) -> Vec<(V3, V3)> {
        let hz = self.slots().map(|q| q.2).fold(0.0, f64::max);
        let mut out = vec![([0.0, BASE_Y + 0.05, 0.0], [WIDTH / 2.0 + 0.15, 0.05, hz + 0.25])];
        for (i, (x, hx, hz, hy)) in self.slots().enumerate() {
            let h = FLAT + (hy - FLAT) * self.grow(i);
            out.push(([x, BASE_Y - h, 0.0], [hx, h, hz]));
        }
        out
    }

    /// A cena 3D do gráfico na pose `m` (chanfro menor que o do cubo: barras finas).
    pub fn scene(&self, m: &Mat, bevel: f64) -> Scene {
        Scene::boxes(m, &self.boxes(), bevel * 0.3)
    }

    /// Título, valor no topo de cada barra (contando junto com ela) e nome embaixo.
    pub fn labels(&self, rot: &Mat, pr: &Proj, w: usize, h: usize) -> Vec<Label> {
        let at = |p: V3| {
            let q = pr.project(&rotate(rot, &p));
            (q.sx / w as f64, q.sy / h as f64)
        };
        let text = [235.0, 230.0, 220.0];
        let dim = [170.0, 170.0, 185.0];
        let mut out = vec![Label { text: self.title.clone(), x: 0.5, y: 0.07, size: 0.04, rgb: text }];
        let hz = self.slots().map(|q| q.2).fold(0.0, f64::max);
        for (i, (x, _, z, hy)) in self.slots().enumerate() {
            let g = self.grow(i);
            let top = BASE_Y - 2.0 * (FLAT + (hy - FLAT) * g);
            let (tx, ty) = at([x, top, -z]); // aresta de trás do topo: o rótulo não encosta na barra
            let value = fmt(self.bars[i].value * g, &self.unit);
            out.push(Label { text: value, x: tx, y: ty - 0.045, size: 0.028, rgb: text });
            let (nx, ny) = at([x, BASE_Y + 0.1, hz + 0.25]);
            out.push(Label { text: self.bars[i].name.clone(), x: nx, y: ny + 0.045, size: 0.028, rgb: dim });
        }
        out
    }
}

/// Número no jeito brasileiro (12.500 · 3,5) com a unidade no lugar certo.
fn fmt(v: f64, unit: &str) -> String {
    let int = v.trunc() as i64;
    let mut digits = int.abs().to_string();
    let mut i = digits.len() as isize - 3;
    while i > 0 {
        digits.insert(i as usize, '.');
        i -= 3;
    }
    let frac = ((v.abs() - v.abs().trunc()) * 10.0).round() as i64;
    let num = if v.abs() < 100.0 && frac > 0 && frac < 10 { format!("{digits},{frac}") } else { digits };
    match unit {
        "R$" | "US$" | "$" => format!("{unit} {num}"),
        "%" => format!("{num}%"),
        "" => num,
        u => format!("{num} {u}"),
    }
}
