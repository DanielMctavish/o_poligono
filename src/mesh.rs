//! Malha do cubo chanfrado: 6 faces, 12 chanfros de aresta e 8 cantos.
//!
//! Com chanfro `c` (fração do meio-lado), a face +x vira o quadrado
//! x = 1, |y|,|z| ≤ 1 − c; cada aresta vira uma faixa inclinada a 45° e cada
//! canto um triângulo. Com `c = 0` é o cubo simples de 6 faces.

use crate::config::CAM_D;
use crate::geometry::{FACES, VERTS};
use crate::math::{dot, norm, rotate, Mat, V3};

/// Polígono visível, já girado, pronto para os rasterizadores.
pub struct Facet {
    pub pts: Vec<V3>,
    pub n: V3,
}

pub struct Mesh {
    verts: Vec<V3>,
    polys: Vec<(Vec<usize>, V3)>, // índices dos vértices e normal
}

#[inline]
fn sgn(bit: usize) -> f64 {
    if bit == 1 { 1.0 } else { -1.0 }
}

impl Mesh {
    /// Caixa simples de meias-medidas `h`.
    pub fn cube(h: V3) -> Self {
        Mesh {
            verts: VERTS.iter().map(|v| [v[0] * h[0], v[1] * h[1], v[2] * h[2]]).collect(),
            polys: FACES.iter().map(|(v, n)| (v.to_vec(), *n)).collect(),
        }
    }

    pub fn chamfered(c: f64) -> Self {
        Mesh::chamfered_box([1.0; 3], c)
    }

    /// Caixa de meias-medidas `h` com chanfro de tamanho absoluto `c` (os
    /// chanfros ficam a 45° mesmo numa caixa comprida, como as barras do gráfico).
    pub fn chamfered_box(h: V3, c: f64) -> Self {
        let c = c.min(h[0].min(h[1]).min(h[2]) * 0.5);
        if c <= 1e-4 {
            return Mesh::cube(h);
        }
        let k = [h[0] - c, h[1] - c, h[2] - c];
        // canto i (bits x,y,z) gera 3 vértices, um em cada face que o toca
        let vid = |corner: usize, axis: usize| corner * 3 + axis;
        let mut verts = Vec::with_capacity(24);
        for i in 0..8 {
            let s = [sgn(i & 1), sgn(i >> 1 & 1), sgn(i >> 2 & 1)];
            for a in 0..3 {
                let mut p = [s[0] * k[0], s[1] * k[1], s[2] * k[2]];
                p[a] = s[a] * h[a];
                verts.push(p);
            }
        }

        let mut polys = Vec::with_capacity(26);
        for a in 0..3 {
            let (b, d) = ((a + 1) % 3, (a + 2) % 3);
            // face principal no eixo a, lados − e +
            for s in 0..2 {
                let corner = |bb: usize, dd: usize| (s << a) | (bb << b) | (dd << d);
                let idx = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                let mut n = [0.0; 3];
                n[a] = sgn(s);
                polys.push((idx.iter().map(|&ci| vid(ci, a)).collect(), n));
            }
            // chanfros das 4 arestas paralelas ao eixo a
            for bb in 0..2 {
                for dd in 0..2 {
                    let c0 = (bb << b) | (dd << d);
                    let c1 = c0 | (1 << a);
                    let mut n = [0.0; 3];
                    n[b] = sgn(bb);
                    n[d] = sgn(dd);
                    polys.push((vec![vid(c0, b), vid(c1, b), vid(c1, d), vid(c0, d)], norm(n)));
                }
            }
        }
        // cantos
        for i in 0..8 {
            let n = norm([sgn(i & 1), sgn(i >> 1 & 1), sgn(i >> 2 & 1)]);
            polys.push((vec![vid(i, 0), vid(i, 1), vid(i, 2)], n));
        }
        Mesh { verts, polys }
    }

    /// Gira a malha e devolve os polígonos virados para a câmera e as arestas
    /// a realçar: todas as visíveis no cubo simples; só o contorno no chanfrado
    /// (lá os próprios chanfros já desenham as arestas, com luz).
    /// `at`: posição da malha antes de girar (as barras ficam lado a lado).
    pub fn visible(&self, m: &Mat, at: V3) -> (Vec<Facet>, Vec<(V3, V3)>) {
        let rot: Vec<V3> = self.verts.iter().map(|v| rotate(m, &[v[0] + at[0], v[1] + at[1], v[2] + at[2]])).collect();
        let mut facets = Vec::with_capacity(self.polys.len() / 2 + 1);
        let mut edges: Vec<((usize, usize), u8, u8)> = Vec::with_capacity(48); // aresta, total, visíveis
        for (idx, n) in &self.polys {
            let n = rotate(m, n);
            let k = idx.len() as f64;
            let c = idx.iter().fold([0.0; 3], |c, &i| [c[0] + rot[i][0] / k, c[1] + rot[i][1] / k, c[2] + rot[i][2] / k]);
            let vis = dot(&n, &[-c[0], -c[1], CAM_D - c[2]]) > 0.0;
            for e in 0..idx.len() {
                let (a, b) = (idx[e], idx[(e + 1) % idx.len()]);
                let key = (a.min(b), a.max(b));
                match edges.iter_mut().find(|(k, _, _)| *k == key) {
                    Some(entry) => {
                        entry.1 += 1;
                        entry.2 += u8::from(vis);
                    }
                    None => edges.push((key, 1, u8::from(vis))),
                }
            }
            if vis {
                facets.push(Facet { pts: idx.iter().map(|&i| rot[i]).collect(), n });
            }
        }
        let simple = self.polys.len() == FACES.len();
        let outline = edges
            .into_iter()
            .filter(|&(_, total, v)| if simple { v >= 1 } else { total == 2 && v == 1 })
            .map(|((a, b), _, _)| (rot[a], rot[b]))
            .collect();
        (facets, outline)
    }
}
