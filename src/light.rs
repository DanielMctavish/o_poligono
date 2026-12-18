//! Iluminação e paletas de cor.

use crate::config::{
    AMBIENT, ATTEN_K, CAM_D, COLOR_LEVELS, DIFFUSE_STRENGTH, FILL_DIR, FILL_STRENGTH, LIGHT_DIR,
    LIGHT_POS, SPECULAR_POWER, SPECULAR_STRENGTH,
};
use crate::math::{dot, len, V3};

#[derive(Clone, Copy, PartialEq)]
pub enum Scheme {
    WarmCool,
    Metallic,
    Grayscale,
}

impl Scheme {
    pub fn next(self) -> Self {
        match self {
            Scheme::WarmCool => Scheme::Metallic,
            Scheme::Metallic => Scheme::Grayscale,
            Scheme::Grayscale => Scheme::WarmCool,
        }
    }
}

/// Etapas 3–4: Lambert simples, luz direcional, 4 níveis (duro, "chapado").
pub fn light_hard(n: &V3) -> f64 {
    let d = dot(n, &LIGHT_DIR).max(0.0);
    let q = ((0.04 + d).min(1.0) * 4.0).round() / 4.0;
    q.max(0.2)
}

/// Etapas 5–7: Blinn-Phong com luz pontual, fill light, especular e gamma.
#[inline]
pub fn compute_light(p: &V3, n: &V3) -> f64 {
    let l = [LIGHT_POS[0] - p[0], LIGHT_POS[1] - p[1], LIGHT_POS[2] - p[2]];
    let dist = len(&l).max(1e-6);
    let ll = [l[0] / dist, l[1] / dist, l[2] / dist];
    let atten = 1.0 / (1.0 + ATTEN_K * dist * dist);
    let diffuse = dot(n, &ll).max(0.0) * atten * DIFFUSE_STRENGTH;
    let fill = dot(n, &FILL_DIR).max(0.0) * FILL_STRENGTH;

    let v = [-p[0], -p[1], CAM_D - p[2]];
    let vl = len(&v).max(1e-6);
    let h = [ll[0] + v[0] / vl, ll[1] + v[1] / vl, ll[2] + v[2] / vl];
    let hl = len(&h);
    let specular = if hl > 1e-6 {
        (dot(n, &h) / hl).max(0.0).powi(SPECULAR_POWER) * atten * SPECULAR_STRENGTH
    } else {
        0.0
    };
    (AMBIENT + diffuse + fill + specular).min(1.0).powf(0.8)
}

/// Cor da paleta, em 64 tons (etapas de texto: menos escapes ANSI).
pub fn shade_to_rgb(v: f64, s: Scheme) -> [f64; 3] {
    let q = (v.clamp(0.0, 1.0) * (COLOR_LEVELS - 1.0)).round() / (COLOR_LEVELS - 1.0);
    palette(q, s)
}

/// Cor da paleta, contínua (etapa 8: sem faixas visíveis).
pub fn shade_smooth(v: f64, s: Scheme) -> [f64; 3] {
    palette(v.clamp(0.0, 1.0), s)
}

#[inline]
fn palette(q: f64, s: Scheme) -> [f64; 3] {
    match s {
        Scheme::Grayscale => [q * 255.0; 3],
        Scheme::Metallic => [20.0 + q * 220.0, 25.0 + q * 225.0, 40.0 + q * 215.0],
        Scheme::WarmCool => [5.0 + q * 250.0, 10.0 + q * 230.0, 45.0 + q * 175.0],
    }
}

/// Passo 4: cores vizinhas viram a mesma, o que poupa escapes ANSI repetidos.
#[inline]
pub fn q4(v: f64) -> u8 {
    (((v.round() as i32) + 2) & !3).clamp(0, 255) as u8
}
