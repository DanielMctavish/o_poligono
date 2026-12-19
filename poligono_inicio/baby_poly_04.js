#!/usr/bin/env node

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 60;
const ROTATE_SPEED = 0.5;     // rad/s
const SMOOTH = 0.18;          // 0..1 (menor = mais inércia)
const SHADE_RANGE = 0.35;     // contraste do shading (0.15..0.85 efetivo)
// ───────────────────────────────────────────────────────────────────────

// ─── Dimensões (braille: 2 pontos horizontais × 4 verticais por char) ──
const rows = Math.max(process.stdout.rows || 40, 20);
const cols = Math.max(process.stdout.columns || 100, 50);

const H_INNER = rows - 3;          // borda topo + conteúdo + borda base + footer
const W_INNER = cols - 2;          // │ conteúdo │

const SUB_W = W_INNER * 2;         // 2 dots braille por char
const SUB_H = H_INNER * 4;         // 4 dots braille por char

// ─── Cubo ──────────────────────────────────────────────────────────────
const S = 1;
const V = [
  [-S,-S,-S], [ S,-S,-S], [ S, S,-S], [-S, S,-S],
  [-S,-S, S], [ S,-S, S], [ S, S, S], [-S, S, S],
];

const FACES = [
  { v: [0,1,2,3], n: [ 0, 0,-1] },  // trás
  { v: [4,7,6,5], n: [ 0, 0, 1] },  // frente
  { v: [0,4,5,1], n: [ 0,-1, 0] },  // baixo
  { v: [3,2,6,7], n: [ 0, 1, 0] },  // cima
  { v: [0,3,7,4], n: [-1, 0, 0] },  // esquerda
  { v: [1,5,6,2], n: [ 1, 0, 0] },  // direita
];

// ─── Rotação suave ─────────────────────────────────────────────────────
let curRx = 0.5, curRy = 0.8, curRz = 0.0;
let tgtRx = 0.5, tgtRy = 0.8, tgtRz = 0.0;
let lastT = Date.now();

function advanceTarget() {
  const now = Date.now();
  const dt = (now - lastT) / 1000;
  lastT = now;
  tgtRx += ROTATE_SPEED * dt * 0.7;
  tgtRy += ROTATE_SPEED * dt * 1.0;
  tgtRz += ROTATE_SPEED * dt * 0.3;
}

function smoothAngles() {
  curRx += (tgtRx - curRx) * SMOOTH;
  curRy += (tgtRy - curRy) * SMOOTH;
  curRz += (tgtRz - curRz) * SMOOTH;
}

function rotate([x, y, z], ax, ay, az) {
  let c, s;
  c = Math.cos(ax); s = Math.sin(ax);
  const y1 = y*c - z*s, z1 = y*s + z*c, x1 = x;
  c = Math.cos(ay); s = Math.sin(ay);
  const x2 = x1*c + z1*s, z2 = -x1*s + z1*c, y2 = y1;
  c = Math.cos(az); s = Math.sin(az);
  const x3 = x2*c - y2*s, y3 = x2*s + y2*c, z3 = z2;
  return [x3, y3, z3];
}

// ─── Projeção ortográfica (dots braille são quadrados → sem correção) ──
const SCALE = Math.min(SUB_W, SUB_H) * 0.28;

function project([x, y, z]) {
  return {
    sx: Math.round(x * SCALE + SUB_W / 2),
    sy: Math.round(y * SCALE + SUB_H / 2),
    z,
  };
}

// ─── Dithering ordenado (Bayer 4×4) ────────────────────────────────────
const BAYER = [
  [ 0,  8,  2, 10],
  [12,  4, 14,  6],
  [ 3, 11,  1,  9],
  [15,  7, 13,  5],
].map(row => row.map(v => (v + 0.5) / 16));

// ─── Mapa de bits braille: (dx,dy) → bit ───────────────────────────────
// Posições na grade 2×4:
//   (0,0) (1,0)   → bits 0x01, 0x08
//   (0,1) (1,1)   → bits 0x02, 0x10
//   (0,2) (1,2)   → bits 0x04, 0x20
//   (0,3) (1,3)   → bits 0x40, 0x80
const BRAILLE_BITS = [
  [0x01, 0x08],
  [0x02, 0x10],
  [0x04, 0x20],
  [0x40, 0x80],
];

// ─── Buffer de subpixels ───────────────────────────────────────────────
function makeSubBuf() {
  return Array.from({ length: SUB_H }, () => new Float32Array(SUB_W));
}

function putSub(buf, x, y, v) {
  if (y >= 0 && y < SUB_H && x >= 0 && x < SUB_W) buf[y][x] = v;
}

function putSubMax(buf, x, y, v) {
  if (y >= 0 && y < SUB_H && x >= 0 && x < SUB_W) {
    if (v > buf[y][x]) buf[y][x] = v;
  }
}

// ─── Linha contínua (Bresenham) em subpixels ───────────────────────────
function subLine(buf, x0, y0, x1, y1, v) {
  let dx = Math.abs(x1 - x0), dy = Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx - dy;
  while (true) {
    putSubMax(buf, x0, y0, v);
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * err;
    if (e2 > -dy) { err -= dy; x0 += sx; }
    if (e2 <  dx) { err += dx; y0 += sy; }
  }
}

// ─── Fill triângulo (scanline) em subpixels ────────────────────────────
function fillSubTri(buf, p1, p2, p3, v) {
  const area = Math.abs(
    (p2.sx - p1.sx) * (p3.sy - p1.sy) - (p3.sx - p1.sx) * (p2.sy - p1.sy)
  );
  if (area < 0.5) return;

  const minY = Math.floor(Math.min(p1.sy, p2.sy, p3.sy));
  const maxY = Math.ceil(Math.max(p1.sy, p2.sy, p3.sy));

  for (let y = minY; y <= maxY; y++) {
    const xs = [];
    for (const [a, b] of [[p1,p2],[p2,p3],[p3,p1]]) {
      if ((a.sy <= y && b.sy > y) || (b.sy <= y && a.sy > y)) {
        const t = (y - a.sy) / (b.sy - a.sy);
        xs.push(a.sx + t * (b.sx - a.sx));
      }
    }
    if (xs.length >= 2) {
      const x0 = Math.floor(Math.min(...xs));
      const x1 = Math.ceil(Math.max(...xs));
      for (let x = x0; x <= x1; x++) putSub(buf, x, y, v);
    }
  }
}

// ─── Iluminação ────────────────────────────────────────────────────────
const LIGHT = (() => {
  const l = [-0.5, -0.7, 0.5];
  const m = Math.hypot(...l);
  return l.map(v => v / m);
})();

// ─── Render ────────────────────────────────────────────────────────────
function render() {
  const sub = makeSubBuf();

  const rot = V.map(v => rotate(v, curRx, curRy, curRz));
  const proj = rot.map(project);
  const rotNormals = FACES.map(f => rotate(f.n, curRx, curRy, curRz));

  // Back-face culling
  const visible = [];
  for (let i = 0; i < FACES.length; i++) {
    if (rotNormals[i][2] > 0) visible.push(i);
  }

  // Ordena por z ascendente (mais longe primeiro)
  visible.sort((a, b) => {
    const za = FACES[a].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    const zb = FACES[b].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    return za - zb;
  });

  // 1) Preenche faces (shade em 0.15..0.85)
  for (const fi of visible) {
    const f = FACES[fi];
    const n = rotNormals[fi];
    const dot = n[0]*LIGHT[0] + n[1]*LIGHT[1] + n[2]*LIGHT[2];
    const shade = 0.5 + dot * SHADE_RANGE;
    const p = f.v.map(i => proj[i]);
    fillSubTri(sub, p[0], p[1], p[2], shade);
    fillSubTri(sub, p[0], p[2], p[3], shade);
  }

  // 2) Arestas (2px de espessura, valor 1.0 → sempre visível)
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i + 1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      const pa = proj[a], pb = proj[b];
      subLine(sub, pa.sx,     pa.sy,     pb.sx,     pb.sy,     1.0);
      subLine(sub, pa.sx + 1, pa.sy + 1, pb.sx + 1, pb.sy + 1, 1.0);
    }
  }

  // 3) Vértices (bloco 2×2)
  for (const p of proj) {
    for (let dy = 0; dy < 2; dy++) {
      for (let dx = 0; dx < 2; dx++) {
        putSubMax(sub, p.sx + dx, p.sy + dy, 1.0);
      }
    }
  }

  // ─── Codifica em braille com dithering ─────────────────────────────
  const out = [];
  out.push('┌' + '─'.repeat(W_INNER) + '┐');

  for (let cy = 0; cy < H_INNER; cy++) {
    let row = '│';
    for (let cx = 0; cx < W_INNER; cx++) {
      let code = 0x2800;
      for (let dy = 0; dy < 4; dy++) {
        for (let dx = 0; dx < 2; dx++) {
          const sx = cx * 2 + dx;
          const sy = cy * 4 + dy;
          if (sx >= SUB_W || sy >= SUB_H) continue;
          const v = sub[sy][sx];
          if (v > BAYER[sy % 4][sx % 4]) code |= BRAILLE_BITS[dy][dx];
        }
      }
      row += String.fromCharCode(code);
    }
    row += '│';
    out.push(row);
  }
  out.push('└' + '─'.repeat(W_INNER) + '┘');

  // Footer
  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  const footer = (
    ` X:${deg(curRx).toFixed(1).padStart(5)}°` +
    ` Y:${deg(curRy).toFixed(1).padStart(5)}°` +
    ` Z:${deg(curRz).toFixed(1).padStart(5)}°` +
    ` │ ${SUB_W}×${SUB_H} dots │ Ctrl+C`
  ).slice(0, cols).padEnd(cols, ' ');
  out.push(footer);

  process.stdout.write('\x1B[H' + out.join('\n'));
}

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
  // 2J=limpa tela, ?25l=esconde cursor, ?7l=desabilita auto-wrap
  process.stdout.write('\x1B[2J\x1B[?25l\x1B[?7l');

  process.on('SIGINT', () => {
    process.stdout.write('\x1B[?7h\x1B[2J\x1B[H\x1B[?25h');
    console.log('Encerrado 👋');
    process.exit(0);
  });
  process.on('exit', () => process.stdout.write('\x1B[?7h\x1B[?25h'));

  function tick() {
    advanceTarget();
    smoothAngles();
    render();
    setTimeout(tick, 1000 / FPS);
  }
  tick();
}

main();