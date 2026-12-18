//! Etapa 6: faces preenchidas em braille, com dither Bayer (densidade = luz).

use rayon::prelude::*;

use crate::canvas::{bayer, braille, push_fg, Buffers, BRAILLE_BITS};
use crate::config::BG_SEQ;
use crate::geometry::{Proj, Poly, Scene, P2};
use crate::light::{compute_light, q4, shade_to_rgb, Scheme};

pub fn stage6(b: &mut Buffers, sc: &Scene, pr: Proj, scheme: Scheme) {
    let d = b.d;
    let qs = Poly::build(sc, pr);

    // 1. luz por subpixel, uma linha da grade por tarefa
    b.face_s.par_chunks_mut(d.bw).enumerate().for_each(|(y, row)| {
        let py = y as f64 + 0.5;
        let row_qs: Vec<&Poly> = qs.iter().filter(|q| q.spans_row(py, 1.0)).collect();
        for (x, cell) in row.iter_mut().enumerate() {
            let px = x as f64 + 0.5;
            *cell = row_qs
                .iter()
                .find(|q| q.near(px, py, 1.0) && q.dist(px, py) >= -0.01)
                .map_or(-1.0, |q| compute_light(&q.point(px, py), &q.n) as f32);
        }
    });

    // 2. arestas com Bresenham (poucos pixels: sequencial)
    b.edge_s.fill(0);
    for (i, j) in sc.visible_edges() {
        let (a, c) = (pr.project(&sc.rot[i]), pr.project(&sc.rot[j]));
        sub_line(&mut b.edge_s, d.bw, d.bh, a, c);
    }

    // 3. junta 2×4 subpixels por célula e escreve as linhas
    let (face_s, edge_s) = (&b.face_s, &b.edge_s);
    b.lines
        .par_iter_mut()
        .zip(b.cov.par_chunks_mut(d.wi))
        .enumerate()
        .for_each(|(cy, (line, cov))| {
            line.clear();
            line.push('│');
            line.push_str(BG_SEQ);
            let mut last: Option<[u8; 3]> = None;
            for (cx, cv) in cov.iter_mut().enumerate() {
                let (mut n, mut sum, mut dcode, mut ecode) = (0u32, 0.0f64, 0u8, 0u8);
                for (dy, bits) in BRAILLE_BITS.iter().enumerate() {
                    for (dx, &bit) in bits.iter().enumerate() {
                        let (sx, sy) = (cx * 2 + dx, cy * 4 + dy);
                        let idx = sy * d.bw + sx;
                        let f = face_s[idx] as f64;
                        if f >= 0.0 {
                            n += 1;
                            sum += f;
                            if f > bayer(sx, sy) {
                                dcode |= bit;
                            }
                        }
                        if edge_s[idx] != 0 {
                            ecode |= bit;
                        }
                    }
                }
                if n == 0 && ecode == 0 {
                    line.push(' ');
                    continue;
                }
                *cv = 1;
                let shade = if n > 0 { sum / n as f64 } else { 0.5 };
                let shade = if ecode != 0 { (shade * 0.5 + 0.6).min(1.0) } else { shade };
                let rgb = shade_to_rgb(shade, scheme).map(q4);
                if last != Some(rgb) {
                    push_fg(line, rgb);
                    last = Some(rgb);
                }
                line.push(braille(dcode | ecode));
            }
            line.push_str("\x1b[0m│");
        });
}

fn sub_line(edge: &mut [u8], bw: usize, bh: usize, a: P2, b: P2) {
    let (mut x0, mut y0) = (a.sx.round() as i64, a.sy.round() as i64);
    let (x1, y1) = (b.sx.round() as i64, b.sy.round() as i64);
    let (dx, dy) = ((x1 - x0).abs(), (y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let mut err = dx - dy;
    loop {
        if x0 >= 0 && (x0 as usize) < bw && y0 >= 0 && (y0 as usize) < bh {
            edge[y0 as usize * bw + x0 as usize] = 1;
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
}
