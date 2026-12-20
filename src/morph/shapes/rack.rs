//! O Polígono como servidor: um rack com uma gaveta por porta em escuta
//! (`servers_live`). Cada gaveta tem a porta escrita na frente, LEDs piscando
//! e um pulso de tráfego. Gaveta de servidor parado vira areia e cai; as
//! outras deslizam e fecham o buraco.

use super::draw::Pen;
use crate::font;

/// Uma gaveta do rack.
pub struct Unit {
    pub label: String,      // a porta
    pub born: f64,          // quando entra (desliza da direita)
    pub died: Option<f64>,  // quando começa a virar areia
    pub slot: f64,          // a posição atual (em gavetas), deslizando até o índice dela
}

/// Quanto dura a areia caindo: depois disso a gaveta sai da lista.
pub const FALL: f64 = 2.2;

pub fn draw(pen: &mut Pen, t: f64, units: &[Unit]) {
    let n = units.len().max(1) as f64;
    let (hw, hd) = (0.85, 0.62);
    let uh = (2.0 / n).min(0.34); // gaveta mais fina quando são muitas
    let gap = uh * 0.22;
    let pad = 0.12;
    let hh = (n * (uh + gap) - gap) / 2.0 + pad;
    // o gabinete: as arestas, os trilhos e o pé
    pen.boxed([0.0; 3], [hw, hh, hd], 0.15);
    for x in [-hw + 0.06, hw - 0.06] {
        pen.line([x, -hh, hd], [x, hh, hd], 0.05);
    }
    pen.boxed([0.0, hh + 0.07, 0.0], [hw * 0.9, 0.04, hd * 0.9], 0.0);
    for (i, u) in units.iter().enumerate() {
        let age = t - u.born;
        if age < 0.0 {
            continue;
        }
        let ease = 1.0 - (1.0 - (age / 0.6).min(1.0)).powi(3);
        let x = (1.0 - ease) * 2.2;
        let y = -hh + pad + uh / 2.0 + u.slot * (uh + gap);
        pen.crumble = u.died.map(|d| t - d).filter(|&a| a >= 0.0);
        unit(pen, t, i, &u.label, [x, y], (hw - 0.09, uh / 2.0, hd - 0.04), 0.1 + 0.8 * (1.0 - age / 0.8).max(0.0));
        pen.crumble = None;
    }
}

fn unit(pen: &mut Pen, t: f64, i: usize, label: &str, [x, y]: [f64; 2], (w, h, d): (f64, f64, f64), glow: f64) {
    pen.boxed([x, y, 0.0], [w, h, d], glow);
    pen.patch(|u, v| [x - w + 2.0 * w * u, y - h + 2.0 * h * v, d], (2.0 * w, 2.0 * h), 4.5, glow - 0.45);
    // a porta escrita na frente, à esquerda
    let (px, tw, th) = font::layout_as(label, 8, false);
    let ps = (h * 1.1) / th;
    let (x0, y0) = (x - w + 0.12, y - th * ps / 2.0);
    let _ = tw;
    let k = ((ps / pen.ds).ceil() as usize).clamp(1, 4);
    for (fx, fy) in px {
        for j in 0..k {
            for c in 0..k {
                let (fx, fy) = (fx + (c as f64 + 0.5) / k as f64, fy + (j as f64 + 0.5) / k as f64);
                pen.dot([x0 + fx * ps, y0 + fy * ps, d + 0.01], 0.9);
            }
        }
    }
    // LEDs à direita: um aceso fixo (ligado) e um que pisca (tráfego)
    let led = h * 0.28;
    pen.spark([x + w - 0.14, y, d + 0.01], led, 0.95);
    let blink = ((t * 3.1 + i as f64 * 1.7).sin() * (t * 7.3 + i as f64).sin()).abs();
    pen.spark([x + w - 0.3, y, d + 0.01], led, 0.2 + 0.8 * blink);
    // o pulso de tráfego correndo pela borda de baixo
    let at = (t * 0.7 + i as f64 * 0.37).rem_euclid(1.0);
    pen.curve(
        |u| [x - w + 2.0 * w * u, y + h, d],
        |u, _| { let dd = (u - at).abs(); Some(0.1 + 0.8 * (-(dd / 0.07).powi(2)).exp()) },
    );
}
