//! Vetores 3D e matrizes de rotação 3×3.

pub type V3 = [f64; 3];
pub type Mat = [f64; 9];

#[inline]
pub fn dot(a: &V3, b: &V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn len(v: &V3) -> f64 {
    dot(v, v).sqrt()
}

pub fn norm(v: V3) -> V3 {
    let l = len(&v);
    [v[0] / l, v[1] / l, v[2] / l]
}

pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut r = [0.0; 9];
    for i in 0..3 {
        for j in 0..3 {
            r[i * 3 + j] = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j];
        }
    }
    r
}

pub fn rx(t: f64) -> Mat {
    let (s, c) = t.sin_cos();
    [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c]
}

pub fn ry(t: f64) -> Mat {
    let (s, c) = t.sin_cos();
    [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
}

pub fn rz(t: f64) -> Mat {
    let (s, c) = t.sin_cos();
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}

/// Gram-Schmidt nas duas primeiras linhas; a terceira é o produto vetorial.
/// Evita que erros de arredondamento deformem o cubo com o tempo.
pub fn orthonormalize(m: &Mat) -> Mat {
    let a = norm([m[0], m[1], m[2]]);
    let d0 = [m[3], m[4], m[5]];
    let k = dot(&a, &d0);
    let d = norm([d0[0] - k * a[0], d0[1] - k * a[1], d0[2] - k * a[2]]);
    [
        a[0], a[1], a[2],
        d[0], d[1], d[2],
        a[1] * d[2] - a[2] * d[1],
        a[2] * d[0] - a[0] * d[2],
        a[0] * d[1] - a[1] * d[0],
    ]
}

#[inline]
pub fn rotate(m: &Mat, v: &V3) -> V3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}
