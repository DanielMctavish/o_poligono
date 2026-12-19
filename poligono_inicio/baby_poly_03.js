#!/usr/bin/env node

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 60;
const ROTATE_SPEED = 0.5;     // rad/s
const SMOOTH = 0.18;          // 0..1 (menor = mais inércia)
const CHAR_ASPECT = 2;        // altura/largura do char (2 = padrão monospace)
// ───────────────────────────────────────────────────────────────────────

const W = process.stdout.columns || 100;
const H = (process.stdout.rows || 40) - 2;

// ─── Cubo ──────────────────────────────────────────────────────────────
const S = 1;
const V = [
  [-S,-S,-S], [ S,-S,-S], [ S, S,-S], [-S, S,-S],
  [-S,-S, S], [ S,-S, S], [ S, S, S], [-S, S, S],
];

// Faces com normal EXTERNA (aponta pra fora do cubo)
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

// ─── Projeção ORTOGRÁFICA ──────────────────────────────────────────────
// Sem divisão por profundidade → faces SEMPRE paralelogramos,
// independente do ângulo. A 3D vem de culling + shading, não de perspectiva.
const SCALE = Math.min(W / (6 * CHAR_ASPECT), H / 6);

function project([x, y, z]) {
  return {
    sx: Math.round(x * SCALE * CHAR_ASPECT + W / 2),
    sy: Math.round(y * SCALE + H / 2),
    z: z,  // só pra ordenar
  };
}

// ─── Buffer ────────────────────────────────────────────────────────────
function makeBuf() {
  return Array.from({ length: H }, () => new Array(W).fill(' '));
}
function px(buf, x, y, ch) {
  if (y >= 0 && y < H && x >= 0 && x < W) buf[y][x] = ch;
}

// ─── Linha contínua (Bresenham, char único) ────────────────────────────
function line(buf, x0, y0, x1, y1, ch) {
  let dx = Math.abs(x1 - x0), dy = Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx - dy;
  while (true) {
    px(buf, x0, y0, ch);
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * err;
    if (e2 > -dy) { err -= dy; x0 += sx; }
    if (e2 <  dx) { err += dx; y0 += sy; }
  }
}

// ─── Fill triângulo (scanline robusto) ─────────────────────────────────
function fillTri(buf, p1, p2, p3, ch) {
  // Ignora triângulo degenerado (face edge-on)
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
      for (let x = x0; x <= x1; x++) px(buf, x, y, ch);
    }
  }
}

// ─── Iluminação direcional ─────────────────────────────────────────────
// Luz vinda de cima-esquerda-frente
const LIGHT = (() => {
  const l = [-0.5, -0.7, 0.5];
  const m = Math.hypot(...l);
  return l.map(v => v / m);
})();

// 5 níveis: face iluminada → escura
const SHADE_CHARS = ['█', '▓', '▒', '░', '·'];

// ─── Render ────────────────────────────────────────────────────────────
function render() {
  const buf = makeBuf();

  // Rotaciona vértices e normais
  const rot = V.map(v => rotate(v, curRx, curRy, curRz));
  const proj = rot.map(project);
  const rotNormals = FACES.map(f => rotate(f.n, curRx, curRy, curRz));

  // Back-face culling: câmera em +z olhando pra -z
  // Face visível se normal aponta pra câmera (componente z > 0)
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

  // 1) Preenche faces visíveis com shading por ângulo da luz
  for (const fi of visible) {
    const f = FACES[fi];
    const n = rotNormals[fi];
    const dot = n[0]*LIGHT[0] + n[1]*LIGHT[1] + n[2]*LIGHT[2]; // -1..1
    const idx = Math.min(
      SHADE_CHARS.length - 1,
      Math.max(0, Math.floor((1 - dot) / 2 * SHADE_CHARS.length))
    );
    const fillCh = SHADE_CHARS[idx];

    const p = f.v.map(i => proj[i]);
    fillTri(buf, p[0], p[1], p[2], fillCh);
    fillTri(buf, p[0], p[2], p[3], fillCh);
  }

  // 2) Arestas visíveis por cima (char único '#' → linha contínua)
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i + 1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      line(buf, proj[a].sx, proj[a].sy, proj[b].sx, proj[b].sy, '#');
    }
  }

  // 3) Vértices
  for (const p of proj) px(buf, p.sx, p.sy, 'O');

  // ─── Compõe ──────────────────────────────────────────────────────────
  const out = [];
  out.push('┌' + '─'.repeat(W - 2) + '┐');
  for (let y = 0; y < H; y++) {
    out.push('│' + buf[y].join('').slice(0, W - 2) + '│');
  }
  out.push('└' + '─'.repeat(W - 2) + '┘');

  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  out.push(
    ` X:${deg(curRx).toFixed(1).padStart(5)}°` +
    ` Y:${deg(curRy).toFixed(1).padStart(5)}°` +
    ` Z:${deg(curRz).toFixed(1).padStart(5)}°` +
    ` │ faces: ${visible.length}/6 │ Ctrl+C`
  );

  process.stdout.write('\x1B[H' + out.join('\n') + '\n');
}

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
  process.stdout.write('\x1B[2J\x1B[?25l');

  process.on('SIGINT', () => {
    process.stdout.write('\x1B[2J\x1B[H\x1B[?25h');
    console.log('Encerrado 👋');
    process.exit(0);
  });
  process.on('exit', () => process.stdout.write('\x1B[?25h'));

  function tick() {
    advanceTarget();
    smoothAngles();
    render();
    setTimeout(tick, 1000 / FPS);
  }
  tick();
}

main();