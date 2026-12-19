//! O cubo, a projeção em perspectiva e as formas em tela (faces e arestas).

use crate::config::CAM_D;
use crate::math::{dot, rotate, Mat, V3};
use crate::mesh::{Facet, Mesh};

const S: f64 = 1.0;
pub const VERTS: [V3; 8] = [
    [-S, -S, -S], [S, -S, -S], [S, S, -S], [-S, S, -S],
    [-S, -S, S], [S, -S, S], [S, S, S], [-S, S, S],
];
pub const FACES: [([usize; 4], V3); 6] = [
    ([0, 1, 2, 3], [0.0, 0.0, -1.0]),
    ([4, 7, 6, 5], [0.0, 0.0, 1.0]),
    ([0, 4, 5, 1], [0.0, -1.0, 0.0]),
    ([3, 2, 6, 7], [0.0, 1.0, 0.0]),
    ([0, 3, 7, 4], [-1.0, 0.0, 0.0]),
    ([1, 5, 6, 2], [1.0, 0.0, 0.0]),
];

/// Arestas (sem repetição) das faces dadas.
pub fn edges_of(faces: impl IntoIterator<Item = usize>) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(12);
    for fi in faces {
        let v = FACES[fi].0;
        for i in 0..4 {
            let (a, b) = (v[i], v[(i + 1) % 4]);
            let key = (a.min(b), a.max(b));
            if !out.contains(&key) {
                out.push(key);
            }
        }
    }
    out
}

/// O cubo girado para o quadro atual.
pub struct Scene {
    pub rot: [V3; 8],
    pub normals: [V3; 6],
    pub visible: Vec<usize>,
    /// Polígonos visíveis da malha (chanfrada ou não) e arestas a realçar.
    pub facets: Vec<Facet>,
    pub outline: Vec<(V3, V3)>,
}

impl Scene {
    /// `bevel`: tamanho do chanfro (0 = cubo simples).
    pub fn new(m: &Mat, bevel: f64) -> Self {
        let rot: [V3; 8] = std::array::from_fn(|i| rotate(m, &VERTS[i]));
        let normals: [V3; 6] = std::array::from_fn(|i| rotate(m, &FACES[i].1));
        let visible = (0..6)
            .filter(|&i| {
                let mut c = [0.0; 3];
                for &k in &FACES[i].0 {
                    for a in 0..3 {
                        c[a] += rot[k][a] / 4.0;
                    }
                }
                dot(&normals[i], &[-c[0], -c[1], CAM_D - c[2]]) > 0.0
            })
            .collect();
        let (facets, outline) = Mesh::chamfered(bevel).visible(m, [0.0; 3]);
        Scene { rot, normals, visible, facets, outline }
    }

    /// Várias caixas `(centro, meias-medidas)` giradas juntas (o gráfico de barras).
    /// Só as etapas 7 e 8 desenham isso: elas resolvem quem está na frente.
    pub fn boxes(m: &Mat, boxes: &[(V3, V3)], bevel: f64) -> Self {
        let mut sc = Scene::new(m, 0.0);
        sc.facets.clear();
        sc.outline.clear();
        for &(at, h) in boxes {
            let (f, o) = Mesh::chamfered_box(h, bevel).visible(m, at);
            sc.facets.extend(f);
            sc.outline.extend(o);
        }
        sc
    }

    pub fn visible_edges(&self) -> Vec<(usize, usize)> {
        edges_of(self.visible.iter().copied())
    }
}

#[derive(Clone, Copy, Default)]
pub struct P2 {
    pub sx: f64,
    pub sy: f64,
}

/// Projeção em perspectiva para uma grade de `w × h` pixels.
#[derive(Clone, Copy)]
pub struct Proj {
    scale: f64,
    cx: f64,
    cy: f64,
}

impl Proj {
    pub fn new(scale: f64, w: usize, h: usize) -> Self {
        Proj { scale, cx: w as f64 / 2.0, cy: h as f64 / 2.0 }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    #[inline]
    pub fn project(&self, p: &V3) -> P2 {
        let k = CAM_D / (CAM_D - p[2]);
        P2 { sx: p[0] * k * self.scale + self.cx, sy: p[1] * k * self.scale + self.cy }
    }
}

/// Um polígono convexo visível em tela (3 ou 4 lados). Guarda as bordas como
/// retas de distância com sinal (positivo = dentro) e o plano 3D, para achar o
/// ponto 3D exato de qualquer pixel (interpolação correta em perspectiva).
pub struct Poly {
    pub n: V3,
    plane_d: f64,
    lines: [[f64; 3]; 4],
    proj: Proj,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Poly {
    pub fn build(sc: &Scene, proj: Proj) -> Vec<Poly> {
        sc.facets.iter().map(|f| Poly::new(f, proj)).collect()
    }

    fn new(f: &Facet, proj: Proj) -> Self {
        let pts: Vec<P2> = f.pts.iter().map(|p| proj.project(p)).collect();
        let k = pts.len();
        let (cx, cy) = pts.iter().fold((0.0, 0.0), |(x, y), p| (x + p.sx / k as f64, y + p.sy / k as f64));
        let lines = std::array::from_fn(|i| {
            if i >= k {
                return [0.0, 0.0, 1e9]; // triângulo: 4ª borda nunca limita
            }
            let (a, b) = (pts[i], pts[(i + 1) % k]);
            let (ex, ey) = (b.sx - a.sx, b.sy - a.sy);
            let l = ex.hypot(ey);
            if l < 1e-9 {
                return [0.0, 0.0, 1e9]; // borda degenerada: nunca limita
            }
            let (nx, ny) = (-ey / l, ex / l);
            let c = -(nx * a.sx + ny * a.sy);
            let s = if nx * cx + ny * cy + c < 0.0 { -1.0 } else { 1.0 };
            [nx * s, ny * s, c * s]
        });
        Poly {
            n: f.n,
            plane_d: dot(&f.n, &f.pts[0]),
            lines,
            proj,
            min_x: pts.iter().map(|p| p.sx).fold(f64::INFINITY, f64::min),
            max_x: pts.iter().map(|p| p.sx).fold(f64::NEG_INFINITY, f64::max),
            min_y: pts.iter().map(|p| p.sy).fold(f64::INFINITY, f64::min),
            max_y: pts.iter().map(|p| p.sy).fold(f64::NEG_INFINITY, f64::max),
        }
    }

    /// Teste barato de caixa envolvente.
    #[inline]
    pub fn near(&self, x: f64, y: f64, pad: f64) -> bool {
        x >= self.min_x - pad && x <= self.max_x + pad && y >= self.min_y - pad && y <= self.max_y + pad
    }

    /// A face cruza a linha y? Filtra as faces uma vez por linha.
    #[inline]
    pub fn spans_row(&self, y: f64, pad: f64) -> bool {
        y >= self.min_y - pad && y <= self.max_y + pad
    }

    /// Distância com sinal (em pixels) até a borda mais próxima; ≥ 0 é dentro.
    #[inline]
    pub fn dist(&self, x: f64, y: f64) -> f64 {
        self.lines.iter().map(|l| l[0] * x + l[1] * y + l[2]).fold(f64::INFINITY, f64::min)
    }

    /// Ponto 3D da face que aparece no pixel (sx, sy).
    #[inline]
    pub fn point(&self, sx: f64, sy: f64) -> V3 {
        let p = &self.proj;
        let (x, y) = ((sx - p.cx) / p.scale, (sy - p.cy) / p.scale);
        let s = self.n[0] * x + self.n[1] * y;
        let den = self.n[2] - s / CAM_D;
        let z = if den.abs() < 1e-9 { 0.0 } else { (self.plane_d - s) / den };
        let f = (CAM_D - z) / CAM_D;
        [x * f, y * f, z]
    }
}

/// Segmento de aresta suave (etapas 7 e 8), com largura em pixels.
pub struct Seg {
    a: P2,
    z: (f64, f64), // profundidade nas pontas (para não aparecer atrás de outra caixa)
    width: f64,
    dx: f64,
    dy: f64,
    len2: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Seg {
    /// `z`: profundidade das pontas (para sumir atrás de outra caixa).
    pub fn new(a: P2, b: P2, width: f64, z: (f64, f64)) -> Self {
        let (dx, dy) = (b.sx - a.sx, b.sy - a.sy);
        let pad = width + 1.0;
        Seg {
            a,
            z,
            width,
            dx,
            dy,
            len2: (dx * dx + dy * dy).max(1e-6),
            min_x: a.sx.min(b.sx) - pad,
            max_x: a.sx.max(b.sx) + pad,
            min_y: a.sy.min(b.sy) - pad,
            max_y: a.sy.max(b.sy) + pad,
        }
    }

    /// Intensidade da aresta no ponto (0 = longe, 1 = em cima), só se ela não
    /// estiver atrás de uma face mais próxima (`front`: z da face da frente).
    #[inline]
    pub fn value(&self, cx: f64, cy: f64, front: f64) -> f64 {
        if cx < self.min_x || cx > self.max_x || cy < self.min_y || cy > self.max_y {
            return 0.0;
        }
        let t = (((cx - self.a.sx) * self.dx + (cy - self.a.sy) * self.dy) / self.len2).clamp(0.0, 1.0);
        if self.z.0 + (self.z.1 - self.z.0) * t < front - 0.04 {
            return 0.0;
        }
        let d = (cx - (self.a.sx + t * self.dx)).hypot(cy - (self.a.sy + t * self.dy));
        1.0 - d / self.width
    }
}
