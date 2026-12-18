#!/usr/bin/env node
// cubo.js — o cubo em 7 etapas (para apresentação)
//
//   node cubo.js 1   só os vértices
//   node cubo.js 2   mais pontos (arestas pontilhadas)
//   node cubo.js 3   mais pontos, com luz
//   node cubo.js 4   a animação
//   node cubo.js 5   luz e sombra mais suaves
//   node cubo.js 6   mais pontos, dando sensação de forma
//   node cubo.js 7   final, com bordas suavizadas
//
// Teclas: 1–7 troca de etapa · espaço pausa · c troca cor · +/- zoom · q sai
// Mouse (etapas 4–7): arrasta gira · scroll zoom · clique no cubo troca a cor
// Requer terminal com truecolor (COLORTERM=truecolor).

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 40;
const ROTATE_SPEED = 0.5;
const SMOOTH = 0.18;
const DRAG_K = 0.015;               // rad por pixel arrastado

const CAM_D = 5;                    // distância da câmera (perspectiva)
const BG = [14, 17, 24];            // fundo do "palco"

const LIGHT_POS = [3, 3, 4];
const AMBIENT = 0.08;
const DIFFUSE_STRENGTH = 1.2;
const FILL_STRENGTH = 0.18;
const SPECULAR_STRENGTH = 0.8;
const SPECULAR_POWER = 24;
const ATTEN_K = 0.03;

const DOT_SPACING = 3;              // espaçamento dos pontos nas faces (subpixels braille)
const SS = 3;                       // supersampling da etapa 7 (SS×SS amostras por pixel)
const EDGE_WIDTH = 1.0;             // largura da aresta (etapa 7), em pixels
const EDGE_STRENGTH = 0.6;

const COLOR_LEVELS = 64;
let COLOR_SCHEME = 'warmcool';
const SCHEMES = ['warmcool', 'metallic', 'grayscale'];

const STAGES = [
  'Vértices',
  'Mais pontos (arestas)',
  'Pontos com luz',
  'Animação',
  'Luz e sombra suaves',
  'Mais pontos, mais forma',
  'Final: bordas suaves',
];
let stage = clamp(
  parseInt(process.argv.slice(2).find(a => /^[1-7]$/.test(a)) || '7', 10), 1, 7);

// ─── Dimensões ─────────────────────────────────────────────────────────
const rows = Math.max(process.stdout.rows || 40, 20);
const cols = Math.max(process.stdout.columns || 100, 50);
const H_INNER = rows - 3;
const W_INNER = cols - 2;
const BW = W_INNER * 2, BH = H_INNER * 4;   // grade braille (etapas 1–6)
const PW = W_INNER, PH = H_INNER * 2;       // grade half-block (etapa 7)
const NC = W_INNER * H_INNER;
const NPIX = PW * PH;

let zoom = 1;
const scaleB = () => Math.min(BW, BH) * 0.2 * zoom;
const scaleP = () => Math.min(PW, PH) * 0.2 * zoom;

// ─── Cubo ──────────────────────────────────────────────────────────────
const S = 1;
const V = [
  [-S,-S,-S], [ S,-S,-S], [ S, S,-S], [-S, S,-S],
  [-S,-S, S], [ S,-S, S], [ S, S, S], [-S, S, S],
];
const FACES = [
  { v: [0,1,2,3], n: [ 0, 0,-1] },
  { v: [4,7,6,5], n: [ 0, 0, 1] },
  { v: [0,4,5,1], n: [ 0,-1, 0] },
  { v: [3,2,6,7], n: [ 0, 1, 0] },
  { v: [0,3,7,4], n: [-1, 0, 0] },
  { v: [1,5,6,2], n: [ 1, 0, 0] },
];
const EDGES = (() => {
  const seen = new Set(), out = [];
  for (const f of FACES) for (let i = 0; i < 4; i++) {
    const a = f.v[i], b = f.v[(i + 1) % 4];
    const key = a < b ? `${a}-${b}` : `${b}-${a}`;
    if (!seen.has(key)) { seen.add(key); out.push([a, b]); }
  }
  return out;
})();

// ─── Orientação (matriz 3×3, rotações em eixos da tela) ────────────────
const mul = (A, B) => {
  const R = new Array(9);
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++)
    R[i*3 + j] = A[i*3]*B[j] + A[i*3 + 1]*B[3 + j] + A[i*3 + 2]*B[6 + j];
  return R;
};
const RX = a => { const c = Math.cos(a), s = Math.sin(a); return [1,0,0, 0,c,-s, 0,s,c]; };
const RY = a => { const c = Math.cos(a), s = Math.sin(a); return [c,0,s, 0,1,0, -s,0,c]; };
const RZ = a => { const c = Math.cos(a), s = Math.sin(a); return [c,-s,0, s,c,0, 0,0,1]; };

function orthonormalize(M) {
  let [a, b, c, d, e, f] = M;
  let l = Math.hypot(a, b, c); a /= l; b /= l; c /= l;
  const dot = a*d + b*e + c*f; d -= dot*a; e -= dot*b; f -= dot*c;
  l = Math.hypot(d, e, f); d /= l; e /= l; f /= l;
  return [a, b, c, d, e, f, b*f - c*e, c*d - a*f, a*e - b*d];
}

const INIT = mul(RZ(0.0), mul(RY(0.8), RX(0.5)));
let M = INIT;
let pendX = 0, pendY = 0, pendZ = 0;     // rotação ainda por aplicar (suavização)
let velX = 0, velY = 0;                  // inércia (rad/s)
let lastT = Date.now();
let dragging = false, paused = false, dirty = true;

function advanceTarget() {
  const now = Date.now();
  const dt = Math.min(0.1, (now - lastT) / 1000);
  lastT = now;
  if (stage < 4 || dragging) return;
  const auto = paused ? 0 : ROTATE_SPEED;
  pendX += (auto * 0.7 + velX) * dt;
  pendY += (auto * 1.0 + velY) * dt;
  pendZ += auto * 0.3 * dt;
  const decay = Math.exp(-3 * dt);
  velX *= decay; velY *= decay;
}
function smoothAngles() {
  const fx = pendX * SMOOTH, fy = pendY * SMOOTH, fz = pendZ * SMOOTH;
  pendX -= fx; pendY -= fy; pendZ -= fz;
  if (fx || fy || fz) M = orthonormalize(mul(RZ(fz), mul(RY(fy), mul(RX(fx), M))));
}
function rotate([x, y, z]) {
  return [
    M[0]*x + M[1]*y + M[2]*z,
    M[3]*x + M[4]*y + M[5]*z,
    M[6]*x + M[7]*y + M[8]*z,
  ];
}
function projectTo([x, y, z], scale, w, h) {
  const k = CAM_D / (CAM_D - z);
  return { sx: x * k * scale + w / 2, sy: y * k * scale + h / 2, z };
}

// ─── Luz ───────────────────────────────────────────────────────────────
const LD = (() => { const l = Math.hypot(...LIGHT_POS); return LIGHT_POS.map(x => x / l); })();

// Etapas 3–4: Lambert simples, luz direcional, 4 níveis (duro, "chapado")
function lightHard(n) {
  const d = Math.max(0, n[0]*LD[0] + n[1]*LD[1] + n[2]*LD[2]);
  const q = Math.round(Math.min(1, 0.04 + d) * 4) / 4;
  return Math.max(0.2, q);
}

// Etapas 5–7: Blinn-Phong com luz pontual, fill light, especular e gamma
const FILL_DIR = (() => {
  const v = [-1, -0.6, 0.8], l = Math.hypot(...v);
  return v.map(x => x / l);
})();

function computeLight(px, py, pz, nx, ny, nz) {
  const lx = LIGHT_POS[0]-px, ly = LIGHT_POS[1]-py, lz = LIGHT_POS[2]-pz;
  const dist = Math.hypot(lx, ly, lz) || 1e-6;
  const Lx = lx/dist, Ly = ly/dist, Lz = lz/dist;
  const atten = 1 / (1 + ATTEN_K * dist * dist);
  const diffuse = Math.max(0, nx*Lx + ny*Ly + nz*Lz) * atten * DIFFUSE_STRENGTH;
  const fill = Math.max(0, nx*FILL_DIR[0] + ny*FILL_DIR[1] + nz*FILL_DIR[2]) * FILL_STRENGTH;

  let vx = -px, vy = -py, vz = CAM_D - pz;
  const vl = Math.hypot(vx, vy, vz) || 1e-6;
  vx /= vl; vy /= vl; vz /= vl;
  const hx = Lx+vx, hy = Ly+vy, hz = Lz+vz, hl = Math.hypot(hx, hy, hz);
  let specular = 0;
  if (hl > 1e-6) {
    const ndoth = Math.max(0, (nx*hx + ny*hy + nz*hz) / hl);
    specular = Math.pow(ndoth, SPECULAR_POWER) * atten * SPECULAR_STRENGTH;
  }
  return Math.pow(Math.min(1, AMBIENT + diffuse + fill + specular), 0.8);
}

function shadeToRGB(v) {
  const q = Math.round(clamp(v, 0, 1) * (COLOR_LEVELS - 1)) / (COLOR_LEVELS - 1);
  if (COLOR_SCHEME === 'grayscale') { const c = q * 255; return [c, c, c]; }
  if (COLOR_SCHEME === 'metallic') return [20 + q * 220, 25 + q * 225, 40 + q * 215];
  return [5 + q * 250, 10 + q * 230, 45 + q * 175];   // warmcool
}

const q4 = v => Math.min(255, (Math.round(v) + 2) & ~3);   // passo 4: ajuda o batching de escapes
const BG_SEQ = `\x1B[48;2;${BG[0]};${BG[1]};${BG[2]}m`;

// ─── Braille ───────────────────────────────────────────────────────────
const BRAILLE_BITS = [
  [0x01, 0x08],
  [0x02, 0x10],
  [0x04, 0x20],
  [0x40, 0x80],
];
const BAYER = [
  [ 0,  8,  2, 10],
  [12,  4, 14,  6],
  [ 3, 11,  1,  9],
  [15,  7, 13,  5],
].map(r => r.map(v => (v + 0.5) / 16));
const brailleChar = code => String.fromCharCode(0x2800 | code);

const cellCov = new Uint8Array(NC);    // células cobertas no último frame (hit-test do clique)

// ─── Etapas 1–5: pontos braille, cor por célula ────────────────────────
const cCode = new Uint8Array(NC);
const cR = new Float32Array(NC), cG = new Float32Array(NC), cB = new Float32Array(NC);
const cN = new Uint16Array(NC);
let SB = 1;                            // escala braille do frame atual

function clearCells() {
  cCode.fill(0); cR.fill(0); cG.fill(0); cB.fill(0); cN.fill(0);
}
function plotDot(sx, sy, rgb) {
  const x = Math.floor(sx), y = Math.floor(sy);
  if (x < 0 || x >= BW || y < 0 || y >= BH) return;
  const ci = (y >> 2) * W_INNER + (x >> 1);
  cCode[ci] |= BRAILLE_BITS[y & 3][x & 1];
  cR[ci] += rgb[0]; cG[ci] += rgb[1]; cB[ci] += rgb[2]; cN[ci]++;
}
function plotCluster(p, rgb) {          // vértice: bolinha 2×2
  for (let dy = 0; dy < 2; dy++) for (let dx = 0; dx < 2; dx++)
    plotDot(p.sx - 1 + dx, p.sy - 1 + dy, rgb);
}
function depthColor(z) {
  const t = clamp((z + 1.8) / 3.6, 0, 1);
  const v = Math.round(90 + 165 * t);
  return [v, v, Math.min(255, v + 10)];
}
function dotLine3D(Pa, Pb, step, colorOf) {
  const pa = projectTo(Pa, SB, BW, BH), pb = projectTo(Pb, SB, BW, BH);
  const n = Math.max(1, Math.ceil(Math.hypot(pb.sx - pa.sx, pb.sy - pa.sy) / step));
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const P = [Pa[0] + t*(Pb[0]-Pa[0]), Pa[1] + t*(Pb[1]-Pa[1]), Pa[2] + t*(Pb[2]-Pa[2])];
    const p = projectTo(P, SB, BW, BH);
    plotDot(p.sx, p.sy, colorOf ? colorOf(P) : [235, 235, 245]);
  }
}

function cellsToLines() {
  const lines = [];
  for (let cy = 0; cy < H_INNER; cy++) {
    let line = '│' + BG_SEQ, last = '';
    for (let cx = 0; cx < W_INNER; cx++) {
      const ci = cy * W_INNER + cx, code = cCode[ci];
      if (!code) { line += ' '; continue; }
      const n = cN[ci];
      const seq = `\x1B[38;2;${q4(cR[ci]/n)};${q4(cG[ci]/n)};${q4(cB[ci]/n)}m`;
      if (seq !== last) { line += seq; last = seq; }
      line += brailleChar(code);
      cellCov[ci] = 1;
    }
    lines.push(line + '\x1B[0m│');
  }
  return lines;
}

function renderStage1(rot) {
  for (const P of rot) plotCluster(projectTo(P, SB, BW, BH), depthColor(P[2]));
}
function renderStage2(rot) {
  for (const [a, b] of EDGES)
    dotLine3D(rot[a], rot[b], DOT_SPACING, P => depthColor(P[2]));
  for (const P of rot) plotCluster(projectTo(P, SB, BW, BH), depthColor(P[2]));
}
function renderPoints(rot, normals, visible, soft) {
  const G = clamp(Math.round(2 * SB / DOT_SPACING), 4, 80);
  for (const fi of visible) {
    const f = FACES[fi], n = normals[fi];
    const A = rot[f.v[0]], B = rot[f.v[1]], D = rot[f.v[3]];
    const hard = soft ? 0 : lightHard(n);
    for (let i = 0; i < G; i++) for (let j = 0; j < G; j++) {
      const u = (i + 0.5) / G, w = (j + 0.5) / G;
      const P = [
        A[0] + u*(B[0]-A[0]) + w*(D[0]-A[0]),
        A[1] + u*(B[1]-A[1]) + w*(D[1]-A[1]),
        A[2] + u*(B[2]-A[2]) + w*(D[2]-A[2]),
      ];
      const p = projectTo(P, SB, BW, BH);
      const sh = soft ? computeLight(P[0], P[1], P[2], n[0], n[1], n[2]) : hard;
      plotDot(p.sx, p.sy, shadeToRGB(sh));
    }
  }
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i + 1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      dotLine3D(rot[a], rot[b], 1.2, null);
    }
  }
}

// ─── Etapa 6: preenchimento denso com dither Bayer (densidade = luz) ───
const faceS = new Float32Array(BW * BH);
const edgeS = new Uint8Array(BW * BH);

function subLine(x0, y0, x1, y1) {
  x0 = Math.round(x0); y0 = Math.round(y0); x1 = Math.round(x1); y1 = Math.round(y1);
  const dx = Math.abs(x1-x0), dy = Math.abs(y1-y0);
  const sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx - dy;
  while (true) {
    if (x0 >= 0 && x0 < BW && y0 >= 0 && y0 < BH) edgeS[y0 * BW + x0] = 1;
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * err;
    if (e2 > -dy) { err -= dy; x0 += sx; }
    if (e2 <  dx) { err += dx; y0 += sy; }
  }
}
function fillSubTri(pa, pb, pc, va, vb, vc, n) {
  const denom = (pb.sy - pc.sy)*(pa.sx - pc.sx) + (pc.sx - pb.sx)*(pa.sy - pc.sy);
  if (Math.abs(denom) < 1e-6) return;
  const minX = Math.max(0, Math.floor(Math.min(pa.sx, pb.sx, pc.sx)));
  const maxX = Math.min(BW-1, Math.ceil(Math.max(pa.sx, pb.sx, pc.sx)));
  const minY = Math.max(0, Math.floor(Math.min(pa.sy, pb.sy, pc.sy)));
  const maxY = Math.min(BH-1, Math.ceil(Math.max(pa.sy, pb.sy, pc.sy)));
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5, py = y + 0.5;
      const w1 = ((pb.sy - pc.sy)*(px - pc.sx) + (pc.sx - pb.sx)*(py - pc.sy)) / denom;
      const w2 = ((pc.sy - pa.sy)*(px - pc.sx) + (pa.sx - pc.sx)*(py - pc.sy)) / denom;
      const w3 = 1 - w1 - w2;
      if (w1 < -0.001 || w2 < -0.001 || w3 < -0.001) continue;
      const x3 = w1*va[0] + w2*vb[0] + w3*vc[0];
      const y3 = w1*va[1] + w2*vb[1] + w3*vc[1];
      const z3 = w1*va[2] + w2*vb[2] + w3*vc[2];
      faceS[y * BW + x] = computeLight(x3, y3, z3, n[0], n[1], n[2]);
    }
  }
}

function renderStage6(rot, ps, normals, visible) {
  faceS.fill(-1); edgeS.fill(0);
  for (const fi of visible) {
    const [i0, i1, i2, i3] = FACES[fi].v, n = normals[fi];
    fillSubTri(ps[i0], ps[i1], ps[i2], rot[i0], rot[i1], rot[i2], n);
    fillSubTri(ps[i0], ps[i2], ps[i3], rot[i0], rot[i2], rot[i3], n);
  }
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i + 1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      subLine(ps[a].sx, ps[a].sy, ps[b].sx, ps[b].sy);
    }
  }

  const lines = [];
  for (let cy = 0; cy < H_INNER; cy++) {
    let line = '│' + BG_SEQ, last = '';
    for (let cx = 0; cx < W_INNER; cx++) {
      let cov = 0, sum = 0, dcode = 0, ecode = 0;
      for (let dy = 0; dy < 4; dy++) for (let dx = 0; dx < 2; dx++) {
        const sx = cx*2 + dx, sy = cy*4 + dy, idx = sy * BW + sx;
        const f = faceS[idx];
        if (f >= 0) {
          cov++; sum += f;
          if (f > BAYER[sy & 3][sx & 3]) dcode |= BRAILLE_BITS[dy][dx];
        }
        if (edgeS[idx]) ecode |= BRAILLE_BITS[dy][dx];
      }
      if (!cov && !ecode) { line += ' '; continue; }
      cellCov[cy * W_INNER + cx] = 1;
      const shade = cov ? sum / cov : 0.5;
      const rgb = ecode ? shadeToRGB(Math.min(1, shade * 0.5 + 0.6)) : shadeToRGB(shade);
      const seq = `\x1B[38;2;${q4(rgb[0])};${q4(rgb[1])};${q4(rgb[2])}m`;
      if (seq !== last) { line += seq; last = seq; }
      line += brailleChar(dcode | ecode);
    }
    lines.push(line + '\x1B[0m│');
  }
  return lines;
}

// ─── Etapa 7: half-block, supersampling e arestas suaves ───────────────
const accR = new Float32Array(NPIX), accG = new Float32Array(NPIX);
const accB = new Float32Array(NPIX), accC = new Float32Array(NPIX);
const edgeB = new Float32Array(NPIX);

let W1 = 0, W2 = 0, W3 = 0;
function bary(a, b, c, px, py, inv) {
  W1 = ((b.sy - c.sy)*(px - c.sx) + (c.sx - b.sx)*(py - c.sy)) * inv;
  W2 = ((c.sy - a.sy)*(px - c.sx) + (a.sx - c.sx)*(py - c.sy)) * inv;
  W3 = 1 - W1 - W2;
  return W1 >= 0 && W2 >= 0 && W3 >= 0;
}

function fillFace(pp, vv, n) {
  const T = [[0,1,2],[0,2,3]].map(([a,b,c]) => {
    const A = pp[a], B = pp[b], C = pp[c];
    const d = (B.sy - C.sy)*(A.sx - C.sx) + (C.sx - B.sx)*(A.sy - C.sy);
    return { A, B, C, va: vv[a], vb: vv[b], vc: vv[c], inv: Math.abs(d) < 1e-9 ? 0 : 1 / d };
  });
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
  for (const p of pp) {
    if (p.sx < minX) minX = p.sx; if (p.sx > maxX) maxX = p.sx;
    if (p.sy < minY) minY = p.sy; if (p.sy > maxY) maxY = p.sy;
  }
  minX = Math.max(0, Math.floor(minX)); maxX = Math.min(PW - 1, Math.ceil(maxX));
  minY = Math.max(0, Math.floor(minY)); maxY = Math.min(PH - 1, Math.ceil(maxY));

  const total = SS * SS;
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      let count = 0, best = null, b1 = 0, b2 = 0, b3 = 0;
      for (let j = 0; j < SS; j++) {
        for (let i = 0; i < SS; i++) {
          const px = x + (i + 0.5) / SS, py = y + (j + 0.5) / SS;
          let hit = null;
          for (let k = 0; k < 2; k++) {
            const t = T[k];
            if (t.inv && bary(t.A, t.B, t.C, px, py, t.inv)) { hit = t; break; }
          }
          if (hit) {
            count++;
            if (!best) { best = hit; b1 = W1; b2 = W2; b3 = W3; }
          }
        }
      }
      if (!count) continue;
      const x3 = b1*best.va[0] + b2*best.vb[0] + b3*best.vc[0];
      const y3 = b1*best.va[1] + b2*best.vb[1] + b3*best.vc[1];
      const z3 = b1*best.va[2] + b2*best.vb[2] + b3*best.vc[2];
      const rgb = shadeToRGB(computeLight(x3, y3, z3, n[0], n[1], n[2]));
      const c = count / total, idx = y * PW + x;
      accR[idx] += rgb[0] * c; accG[idx] += rgb[1] * c; accB[idx] += rgb[2] * c;
      accC[idx] += c;
    }
  }
}

function drawEdge(a, b) {
  const pad = Math.ceil(EDGE_WIDTH) + 1;
  const minX = Math.max(0, Math.floor(Math.min(a.sx, b.sx)) - pad);
  const maxX = Math.min(PW - 1, Math.ceil(Math.max(a.sx, b.sx)) + pad);
  const minY = Math.max(0, Math.floor(Math.min(a.sy, b.sy)) - pad);
  const maxY = Math.min(PH - 1, Math.ceil(Math.max(a.sy, b.sy)) + pad);
  const dx = b.sx - a.sx, dy = b.sy - a.sy;
  const len2 = dx*dx + dy*dy || 1e-6;
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const cx = x + 0.5, cy = y + 0.5;
      const t = clamp(((cx - a.sx)*dx + (cy - a.sy)*dy) / len2, 0, 1);
      const d = Math.hypot(cx - (a.sx + t*dx), cy - (a.sy + t*dy));
      const v = 1 - d / EDGE_WIDTH;
      if (v > 0) { const idx = y * PW + x; if (v > edgeB[idx]) edgeB[idx] = v; }
    }
  }
}

const px3 = [0, 0, 0];
function getPix(i) {
  const raw = accC[i];
  const s = raw > 1 ? 1 / raw : 1;
  const c = Math.min(1, raw);
  let r = accR[i]*s + BG[0]*(1 - c);
  let g = accG[i]*s + BG[1]*(1 - c);
  let b = accB[i]*s + BG[2]*(1 - c);
  const e = edgeB[i] * EDGE_STRENGTH;
  if (e > 0) {
    r += (255 - r) * 0.65 * e;
    g += (255 - g) * 0.65 * e;
    b += (255 - b) * 0.65 * e;
  }
  px3[0] = q4(r); px3[1] = q4(g); px3[2] = q4(b);
  return px3;
}

function renderStage7(rot, normals, visible) {
  accR.fill(0); accG.fill(0); accB.fill(0); accC.fill(0); edgeB.fill(0);
  const sp = scaleP();
  const ps = rot.map(v => projectTo(v, sp, PW, PH));
  for (const fi of visible) {
    const f = FACES[fi];
    fillFace(f.v.map(k => ps[k]), f.v.map(k => rot[k]), normals[fi]);
  }
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i + 1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      drawEdge(ps[a], ps[b]);
    }
  }
  const lines = [];
  for (let cy = 0; cy < H_INNER; cy++) {
    let line = '│', last = '';
    const top = cy * 2 * PW, bot = (cy * 2 + 1) * PW;
    for (let cx = 0; cx < W_INNER; cx++) {
      if (accC[top + cx] > 0.5 || accC[bot + cx] > 0.5) cellCov[cy * W_INNER + cx] = 1;
      const t = getPix(top + cx); const tr = t[0], tg = t[1], tb = t[2];
      const b = getPix(bot + cx);
      const seq = `\x1B[38;2;${tr};${tg};${tb};48;2;${b[0]};${b[1]};${b[2]}m`;
      if (seq !== last) { line += seq; last = seq; }
      line += '▀';
    }
    lines.push(line + '\x1B[0m│');
  }
  return lines;
}

// ═══════════════════════════════════════════════════════════════════════
//  Render
// ═══════════════════════════════════════════════════════════════════════
function render() {
  cellCov.fill(0);
  const rot = V.map(v => rotate(v));
  const normals = FACES.map(f => rotate(f.n));

  const visible = [];
  for (let i = 0; i < FACES.length; i++) {
    const c = [0, 0, 0];
    for (const k of FACES[i].v) { c[0] += rot[k][0]/4; c[1] += rot[k][1]/4; c[2] += rot[k][2]/4; }
    const n = normals[i];
    if (n[0]*(0-c[0]) + n[1]*(0-c[1]) + n[2]*(CAM_D-c[2]) > 0) visible.push(i);
  }

  let lines;
  if (stage === 7) {
    lines = renderStage7(rot, normals, visible);
  } else {
    SB = scaleB();
    if (stage === 6) {
      const ps = rot.map(v => projectTo(v, SB, BW, BH));
      lines = renderStage6(rot, ps, normals, visible);
    } else {
      clearCells();
      if (stage === 1) renderStage1(rot);
      else if (stage === 2) renderStage2(rot);
      else renderPoints(rot, normals, visible, stage === 5);   // 3,4 duro · 5 suave
      lines = cellsToLines();
    }
  }

  const out = ['┌' + '─'.repeat(W_INNER) + '┐', ...lines, '└' + '─'.repeat(W_INNER) + '┘'];
  out.push((
    ` ${stage}/7 ${STAGES[stage - 1]}` +
    ` │ 1-7 etapas · arrasta · scroll · c cor · q sai`
  ).slice(0, cols).padEnd(cols, ' '));

  process.stdout.write('\x1B[?2026h\x1B[H' + out.join('\n') + '\x1B[?2026l');
}

// ─── Interação ─────────────────────────────────────────────────────────
function setZoom(z) { zoom = clamp(z, 0.4, 2.5); dirty = true; }
function cycleColor() {
  COLOR_SCHEME = SCHEMES[(SCHEMES.indexOf(COLOR_SCHEME) + 1) % SCHEMES.length];
  dirty = true;
}
function setStage(n) {
  stage = n;
  if (n < 4) {                         // etapas 1–3 são estáticas: volta à pose inicial
    M = INIT; pendX = pendY = pendZ = 0; velX = velY = 0; dragging = false;
  }
  dirty = true;
}

function hitCube(x, y) {               // aceita 1 célula de tolerância (etapas de pontos)
  const cx = x - 2, cy = y - 2;
  for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
    const xx = cx + dx, yy = cy + dy;
    if (xx >= 0 && xx < W_INNER && yy >= 0 && yy < H_INNER && cellCov[yy * W_INNER + xx]) return true;
  }
  return false;
}

function cleanup() {
  process.stdout.write('\x1B[?1002l\x1B[?1006l\x1B[?7h\x1B[2J\x1B[H\x1B[?25h');
  if (process.stdin.isTTY) { try { process.stdin.setRawMode(false); } catch {} }
}
function quit() {
  cleanup();
  console.log('Encerrado 👋');
  process.exit(0);
}

function setupInput() {
  if (!process.stdin.isTTY) return;
  process.stdin.setRawMode(true);
  process.stdin.setEncoding('utf8');
  process.stdin.resume();
  process.stdout.write('\x1B[?1002h\x1B[?1006h');

  let pressed = false, lastX = 0, lastY = 0, downX = 0, downY = 0, moved = false, lastMoveT = 0;

  process.stdin.on('data', (s) => {
    if (s.includes('\x03')) return quit();

    const re = /\x1B\[<(\d+);(\d+);(\d+)([Mm])/g;
    let m, hadMouse = false;
    while ((m = re.exec(s))) {
      hadMouse = true;
      const b = +m[1], x = +m[2], y = +m[3], release = m[4] === 'm';

      if (b === 64 || b === 65) { setZoom(zoom * (b === 64 ? 1.1 : 1 / 1.1)); continue; }
      if ((b & 3) !== 0) continue;
      const motion = (b & 32) !== 0;

      if (!release && !motion) {
        pressed = true; moved = false; dragging = stage >= 4;
        downX = lastX = x; downY = lastY = y;
        velX = velY = 0; lastMoveT = Date.now();
      } else if (!release && motion && pressed) {
        const dx = x - lastX, dy = y - lastY;
        if (dx || dy) {
          const now = Date.now();
          const dt = Math.max(0.008, (now - lastMoveT) / 1000);
          lastMoveT = now; lastX = x; lastY = y;
          if (Math.abs(x - downX) + Math.abs(y - downY) > 1) moved = true;
          if (dragging) {
            const ay = dx * DRAG_K, ax = -dy * 2 * DRAG_K;
            pendY += ay; pendX += ax;
            velY = clamp(0.6 * velY + 0.4 * (ay / dt), -8, 8);
            velX = clamp(0.6 * velX + 0.4 * (ax / dt), -8, 8);
          }
        }
      } else if (release) {
        if (dragging && Date.now() - lastMoveT > 120) velX = velY = 0;
        dragging = false;
        if (pressed && !moved && hitCube(x, y)) cycleColor();
        pressed = false;
      }
    }
    if (hadMouse || s.startsWith('\x1B')) return;

    for (const ch of s) {
      if (ch >= '1' && ch <= '7') setStage(+ch);
      else if (ch === 'q') return quit();
      else if (ch === ' ') paused = !paused;
      else if (ch === 'c') cycleColor();
      else if (ch === '+' || ch === '=') setZoom(zoom * 1.1);
      else if (ch === '-') setZoom(zoom / 1.1);
    }
  });
}

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
  process.stdout.write('\x1B[2J\x1B[?25l\x1B[?7l');
  process.on('SIGINT', quit);
  process.on('exit', () => process.stdout.write('\x1B[?1002l\x1B[?1006l\x1B[?7h\x1B[?25h'));
  setupInput();

  function tick() {
    advanceTarget();
    smoothAngles();
    if (stage >= 4 || dirty) { render(); dirty = false; }   // etapas 1–3 só redesenham ao mudar
    setTimeout(tick, 1000 / FPS);
  }
  tick();
}

main();