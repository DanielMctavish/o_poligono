//! O núcleo do mapa de skills: um coração 3D vermelho que balança devagar e
//! bate (tum-tum, pausa). A cada batida sai uma onda de energia verde pelos
//! galhos (`beats` diz há quanto tempo foram as últimas).

use std::f64::consts::{PI, TAU};

/// Um batimento por segundo: o "tum" forte e, logo depois, o "tum" fraco.
pub const PERIOD: f64 = 1.0;

/// Quanto o coração está inchado agora (0 em repouso).
pub fn beat(t: f64) -> f64 {
    let p = t.rem_euclid(PERIOD);
    let bump = |at: f64, amp: f64| if p >= at { amp * (-(p - at) * 14.0).exp() } else { 0.0 };
    bump(0.0, 0.16) + bump(0.22, 0.09)
}

/// Há quantos segundos foram as últimas `n` batidas (a mais recente primeiro).
pub fn beats(t: f64, n: usize) -> impl Iterator<Item = f64> {
    let last = t.rem_euclid(PERIOD);
    (0..n).map(move |k| last + k as f64 * PERIOD).filter(move |&age| age <= t)
}

/// Pontos do coração: (x, y) em coordenadas normalizadas e a cor de cada um.
/// `c` é o centro, `r` = [raio na largura, raio na altura], `ds` = espaçamento.
pub fn points(c: [f64; 2], r: [f64; 2], ds: [f64; 2], t: f64, grow: f64) -> Vec<([f64; 2], [f64; 3])> {
    let s = (1.0 + beat(t)) * grow;
    let (sin_a, cos_a) = (0.6 * (t * 0.6).sin()).sin_cos(); // balança em torno do eixo vertical (de lado ele some)
    let flash = beat(t) / 0.16;
    let mut out = Vec::new();
    // o contorno 2D clássico do coração, "inflado" em camadas de profundidade
    let outline = |th: f64| {
        let x = 16.0 * th.sin().powi(3);
        let y = 13.0 * th.cos() - 5.0 * (2.0 * th).cos() - 2.0 * (3.0 * th).cos() - (4.0 * th).cos();
        [x / 17.0, -y / 17.0]
    };
    let layers = 11;
    for l in 0..=layers {
        let v = -1.0 + 2.0 * l as f64 / layers as f64; // -1 (trás) a 1 (frente)
        let k = (1.0 - v * v).max(0.0).powf(0.35);
        let z = v * 0.42;
        let n = ((TAU * r[1] * k * s / ds[1]).ceil() as usize).clamp(8, 400);
        for i in 0..n {
            let th = TAU * i as f64 / n as f64;
            let [x, y] = outline(th);
            let (x, y) = (x * k, y * k + 0.08);
            // gira e projeta com um pouco de perspectiva
            let (xr, zr) = (x * cos_a + z * sin_a, -x * sin_a + z * cos_a);
            let p = 1.0 / (1.0 - zr * 0.25);
            let depth = ((zr + 0.6) / 1.2).clamp(0.0, 1.0);
            let red = 110.0 + 145.0 * depth;
            let glow = (flash * 0.5 * depth).min(1.0);
            let rgb = [red + (255.0 - red) * glow * 0.4, 25.0 + 90.0 * glow * depth, 35.0 + 60.0 * glow * depth];
            out.push(([c[0] + xr * r[0] * s * p, c[1] + y * r[1] * s * p], rgb));
        }
    }
    // meridianos: ligam as camadas para o volume aparecer
    for m in 0..10 {
        let th = PI * 0.1 + TAU * m as f64 / 10.0;
        for l in 0..=40 {
            let v = -1.0 + 2.0 * l as f64 / 40.0;
            let k = (1.0 - v * v).max(0.0).powf(0.35);
            let [x, y] = outline(th);
            let (x, y, z) = (x * k, y * k + 0.08, v * 0.42);
            let (xr, zr) = (x * cos_a + z * sin_a, -x * sin_a + z * cos_a);
            let p = 1.0 / (1.0 - zr * 0.25);
            let depth = ((zr + 0.6) / 1.2).clamp(0.0, 1.0);
            out.push(([c[0] + xr * r[0] * s * p, c[1] + y * r[1] * s * p], [90.0 + 120.0 * depth, 18.0, 28.0]));
        }
    }
    out
}
