//! Pensando: um processador no soquete, visto de cima e inclinado. Peça
//! sólida e arredondada: a base verde-escura e, em cima, a tampa de metal
//! (o dissipador) com bordas boleadas, que reflete uma luz que gira devagar.
//! Do soquete saem trilhas verdes de circuito em todas as direções (reta,
//! dobra de 45°, reta) até ilhas na placa; bits correm por elas nos dois
//! sentidos, e o brilho do metal pulsa no ritmo do "clock".

use super::draw::Pen;
use super::Rng;
use crate::math::V3;

const PINS: usize = 8; // pinos (e trilhas) por lado
const CHIP: f64 = 0.42; // meia largura do encapsulamento
const LID: f64 = 0.33; // meia largura da tampa de metal
const SOCKET: f64 = 0.56; // meia largura do soquete
const K: f64 = 1.75; // escala do desenho todo (as medidas acima são do chip unitário)

fn big(p: V3) -> V3 {
    p.map(|c| c * K)
}

/// Uma trilha: os pontos da linha quebrada (no plano da placa, z = 0).
fn traces() -> Vec<Vec<[f64; 2]>> {
    let mut rng = Rng(0x5EED_C0DE_1234_5678);
    let mut out = Vec::new();
    for side in 0..4 {
        // direção para fora (d) e ao longo do lado (e)
        let (d, e) = [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0]), ([-1.0, 0.0], [0.0, -1.0]), ([0.0, -1.0], [1.0, 0.0])][side];
        for i in 0..PINS {
            let o = -0.33 + 0.66 * i as f64 / (PINS - 1) as f64;
            let at = |r: f64, s: f64| [d[0] * r + e[0] * s, d[1] * r + e[1] * s];
            let mut pts = vec![at(SOCKET, o)];
            // reta para fora, dobra de 45° abrindo em leque, reta de novo
            let r1 = SOCKET + 0.08 + rng.range(0.0, 0.22);
            pts.push(at(r1, o));
            let fan = o.signum() * (o.abs() * 1.3 + rng.range(0.0, 0.12));
            let r2 = r1 + fan.abs();
            pts.push(at(r2, o + fan));
            pts.push(at(r2 + rng.range(0.25, 0.7), o + fan));
            out.push(pts);
        }
    }
    out
}

/// Ponto na fração `u` (0–1) do comprimento de uma linha quebrada.
fn along(pts: &[[f64; 2]], u: f64) -> V3 {
    let lens: Vec<f64> = pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).collect();
    let mut left = u * lens.iter().sum::<f64>();
    for (w, len) in pts.windows(2).zip(&lens) {
        if left <= *len {
            let k = (left / len.max(1e-9)).min(1.0);
            return [w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k, 0.0];
        }
        left -= len;
    }
    let p = pts[pts.len() - 1];
    [p[0], p[1], 0.0]
}

/// Brilho de um bit (pacote curto) na posição `at` da trilha.
fn bit(u: f64, at: f64) -> f64 {
    let d = (u - at.rem_euclid(1.0)).abs();
    (-(d.min(1.0 - d) / 0.035).powi(2)).exp()
}

const TRACE: [f64; 3] = [30.0, 150.0, 75.0]; // verde de placa de circuito
const BIT: [f64; 3] = [190.0, 255.0, 210.0]; // o bit aceso
const GOLD: [f64; 3] = [210.0, 175.0, 90.0]; // pinos

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0))
}

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|c| c / l)
}

fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Distância (para dentro) até a borda de um quadrado de meia largura `h` com cantos de raio `r`.
fn inside(x: f64, y: f64, h: f64, r: f64) -> f64 {
    let (qx, qy) = (x.abs() - (h - r), y.abs() - (h - r));
    let out = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    -out
}

/// Uma peça sólida: quadrado de cantos arredondados (meia largura `h`, raio `r`),
/// do chão `z0` ao topo `top`, com a borda de cima boleada (raio `edge`).
/// `paint(normal, ponto)` dá a cor de cada ponto. Desenha as laterais e depois o topo.
fn slab(pen: &mut Pen, h: f64, r: f64, z0: f64, top: f64, edge: f64, paint: impl Fn(V3, V3) -> [f64; 3]) {
    let ds = pen.ds / K * 0.95;
    // laterais: o contorno repetido em várias alturas
    let per = 8.0 * (h - r) + std::f64::consts::TAU * r;
    let n = (per / ds).ceil() as usize;
    let levels = (((top - edge - z0) / ds).ceil() as usize).max(1);
    for i in 0..n {
        let s = i as f64 / n as f64 * per;
        let (p, nrm) = contour(s, h, r);
        for l in 0..=levels {
            let z = z0 + (top - edge - z0) * l as f64 / levels as f64;
            pen.tint(big([p[0], p[1], z]), paint([nrm[0], nrm[1], 0.0], [p[0], p[1], z]));
        }
    }
    // topo boleado
    let steps = (2.0 * h / ds).ceil() as usize;
    for j in 0..=steps {
        for i in 0..=steps {
            let (x, y) = (-h + 2.0 * h * i as f64 / steps as f64, -h + 2.0 * h * j as f64 / steps as f64);
            let d = inside(x, y, h, r);
            if d < 0.0 {
                continue;
            }
            let k = ((edge - d) / edge).clamp(0.0, 1.0); // 0 no plano, 1 na borda
            let z = top - edge + edge * (1.0 - k * k).sqrt();
            // normal: inclina para fora perto da borda (direção do gradiente da borda)
            let g = [inside(x + 1e-4, y, h, r) - d, inside(x, y + 1e-4, h, r) - d];
            let gl = g[0].hypot(g[1]).max(1e-12);
            let tilt = k / (1.0 - k * k).max(1e-3).sqrt();
            let nrm = norm([-g[0] / gl * tilt, -g[1] / gl * tilt, 1.0]);
            pen.tint(big([x, y, z]), paint(nrm, [x, y, z]));
        }
    }
}

/// Ponto e normal (para fora) no contorno, a `s` do começo (perímetro total 8(h−r) + 2πr).
fn contour(s: f64, h: f64, r: f64) -> ([f64; 2], [f64; 2]) {
    let side = 2.0 * (h - r);
    let arc = std::f64::consts::FRAC_PI_2 * r;
    let mut s = s;
    for q in 0..4 {
        let rot = |v: [f64; 2]| match q { 0 => v, 1 => [-v[1], v[0]], 2 => [-v[0], -v[1]], _ => [v[1], -v[0]] };
        if s <= side {
            return (rot([h, -(h - r) + s]), rot([1.0, 0.0]));
        }
        s -= side;
        if s <= arc || q == 3 {
            let a = (s / r.max(1e-9)).min(std::f64::consts::FRAC_PI_2);
            let c = rot([h - r, h - r]);
            let n = rot([a.cos(), a.sin()]);
            return ([c[0] + r * n[0], c[1] + r * n[1]], n);
        }
        s -= arc;
    }
    ([h, 0.0], [1.0, 0.0])
}

pub fn draw(pen: &mut Pen, t: f64) {
    let tick = (-(t * 3.0).fract() * 6.0).exp(); // o "clock": um pulso a cada 1/3 s
    // a placa: trilhas verdes com bits indo e vindo, e uma ilha na ponta
    for (k, tr) in traces().iter().enumerate() {
        let speed = 0.35 + (k % 5) as f64 * 0.08;
        let out = k % 3 != 0; // a maioria sai do chip; algumas trazem dados de volta
        let at = |u: f64| {
            let a = t * speed + k as f64 * 0.37;
            let a = if out { a } else { 1.0 - a };
            bit(u, a).max(bit(u, a + 0.5) * 0.6)
        };
        let len: f64 = tr.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        let n = ((len * K / pen.ds).ceil() as usize).max(2);
        for i in 0..=n {
            let u = i as f64 / n as f64;
            pen.tint(big(along(tr, u)), mix(TRACE, BIT, at(u)));
        }
        let end = big(along(tr, 1.0));
        for a in 0..10 {
            let a = a as f64 * std::f64::consts::TAU / 10.0;
            let r = pen.ds * 1.8;
            pen.tint([end[0] + r * a.cos(), end[1] + r * a.sin(), end[2]], mix(TRACE, BIT, at(1.0) + 0.2));
        }
    }
    // a luz que se reflete no metal gira devagar; a "câmera" olha de cima, inclinada
    let light = norm([0.7 * (t * 0.45).cos(), 0.7 * (t * 0.45).sin(), 0.75]);
    let view = norm([0.0, -0.55, 0.85]);
    let half = norm([light[0] + view[0], light[1] + view[1], light[2] + view[2]]);
    // soquete: um anel escuro e fino em volta
    slab(pen, SOCKET, 0.08, -0.03, 0.0, 0.01, |n, _| mix([45.0, 48.0, 52.0], [95.0, 100.0, 105.0], dot3(n, light)));
    // pinos dourados, da base até o soquete
    for side in 0..4 {
        let (d, e) = [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0]), ([-1.0, 0.0], [0.0, -1.0]), ([0.0, -1.0], [1.0, 0.0])][side];
        for i in 0..PINS {
            let o = -0.33 + 0.66 * i as f64 / (PINS - 1) as f64;
            let p = |r: f64| big([d[0] * r + e[0] * o, d[1] * r + e[1] * o, 0.005]);
            let n = ((SOCKET - CHIP) * K / pen.ds).ceil() as usize;
            for k in 0..=n {
                let (a, b) = (p(CHIP), p(SOCKET));
                let u = k as f64 / n as f64;
                pen.tint(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * u), GOLD);
            }
        }
    }
    // base (substrato) verde-escura, e a tampa de metal reflexiva em cima
    slab(pen, CHIP, 0.06, 0.0, 0.05, 0.015, |n, _| mix([18.0, 70.0, 40.0], [40.0, 120.0, 70.0], dot3(n, light)));
    slab(pen, LID, 0.07, 0.05, 0.13, 0.05, |n, p| {
        let diffuse = dot3(n, light).max(0.0);
        let spec = dot3(n, half).max(0.0).powi(48);
        // reflexo do "ambiente": faixas claras e escuras que deslizam com a normal
        // (no espelho, o que se vê muda com o ponto e com a normal): uma faixa clara atravessa a tampa
        let refl = [2.0 * n[0] * n[2] + p[0] * 1.6, 2.0 * n[1] * n[2] + p[1] * 0.9];
        let sweep = ((refl[0] + refl[1]) * 2.2 - (t * 0.5).rem_euclid(1.0) * 6.0 + 3.0).abs();
        let env = 0.35 + 0.25 * (refl[0] * 9.0 - refl[1] * 4.0).sin() + 0.8 * (-sweep * sweep * 4.0).exp();
        let v = 70.0 + 70.0 * diffuse + 45.0 * env + 255.0 * spec + 25.0 * tick;
        [v * 0.95, v * 0.97, v].map(|c| c.min(255.0))
    });
}
