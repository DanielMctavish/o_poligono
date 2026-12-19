#!/usr/bin/env node

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 60;                        // render suave
const ROTATE_SPEED = 0.35;             // rad/s (velocidade angular alvo)
const SMOOTH = 0.15;                   // 0..1 — suavização (menor = mais inércia)
// ───────────────────────────────────────────────────────────────────────

const W = process.stdout.columns || 100;
const H = (process.stdout.rows || 40) - 2;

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

// ─── Estado da rotação (atual + alvo) ──────────────────────────────────
let curRx = 0.4, curRy = 0.6, curRz = 0.0;
let tgtRx = 0.4, tgtRy = 0.6, tgtRz = 0.0;

// Alvo gira em velocidade constante
let lastT = Date.now();
function advanceTarget() {
  const now = Date.now();
  const dt = (now - lastT) / 1000;
  lastT = now;
  tgtRx += ROTATE_SPEED * dt * 0.7;
  tgtRy += ROTATE_SPEED * dt * 1.1;
  tgtRz += ROTATE_SPEED * dt * 0.4;
}

// Suavização: ângulo atual persegue o alvo
function smoothAngles() {
  curRx += (tgtRx - curRx) * SMOOTH;
  curRy += (tgtRy - curRy) * SMOOTH;
  curRz += (tgtRz - curRz) * SMOOTH;
}

// ─── Rotação ───────────────────────────────────────────────────────────
function rotate([x, y, z], ax, ay, az) {
  let c, s;
  c = Math.cos(ax); s = Math.sin(ax);
  let y1 = y*c - z*s, z1 = y*s + z*c, x1 = x;
  c = Math.cos(ay); s = Math.sin(ay);
  let x2 = x1*c + z1*s, z2 = -x1*s + z1*c, y2 = y1;
  c = Math.cos(az); s = Math.sin(az);
  let x3 = x2*c - y2*s, y3 = x2*s + y2*c, z3 = z2;
  return [x3, y3, z3];
}

// ─── Projeção ──────────────────────────────────────────────────────────
const CAM_Z = 5;
const SCALE = 14;

function project([x, y, z]) {
  const zc = z + CAM_Z;
  const k = SCALE / zc;
  return {
    sx: Math.round(x * k * 2 + W / 2),
    sy: Math.round(y * k     + H / 2),
    z: zc,
  };
}

// ─── Buffer + helpers ──────────────────────────────────────────────────
function makeBuf() {
  return Array.from({ length: H }, () => new Array(W).fill(' '));
}
function px(buf, x, y, ch) {
  if (y >= 0 && y < H && x >= 0 && x < W) buf[y][x] = ch;
}

// ─── Linha contínua (Bresenham, char único) ────────────────────────────
// Usa char '•' fixo — nada de trocar por direção, garante linha contínua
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

// ─── Fill triangle ─────────────────────────────────────────────────────
function fillTri(buf, p1, p2, p3, ch) {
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
      const x0 = Math.floor(Math.min(xs[0], xs[1]));
      const x1 = Math.ceil(Math.max(xs[0], xs[1]));
      for (let x = x0; x <= x1; x++) px(buf, x, y, ch);
    }
  }
}

// ─── Render ────────────────────────────────────────────────────────────
// Luz vinda de cima-esquerda-frente
const LIGHT = (() => {
  const l = [-0.4, -0.6, 0.7];
  const m = Math.hypot(...l);
  return l.map(v => v / m);
})();

// 5 níveis de shading (face muito iluminada → muito escura)
const SHADE_CHARS = ['█', '▓', '▒', '░', '·'];

function render() {
  const buf = makeBuf();

  const rot = V.map(v => rotate(v, curRx, curRy, curRz));
  const proj = rot.map(project);
  const rotNormals = FACES.map(f => rotate(f.n, curRx, curRy, curRz));

  // Back-face culling
  const visible = [];
  for (let i = 0; i < FACES.length; i++) {
    if (rotNormals[i][2] > 0) visible.push(i);
  }

  // Ordena por profundidade (mais longe primeiro)
  visible.sort((a, b) => {
    const za = FACES[a].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    const zb = FACES[b].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    return zb - za;
  });

  // 1) Preenche faces visíveis
  for (const fi of visible) {
    const f = FACES[fi];
    const n = rotNormals[fi];
    const dot = n[0]*LIGHT[0] + n[1]*LIGHT[1] + n[2]*LIGHT[2]; // -1..1
    // dot alto (perto da luz) → índice baixo → char denso (█)
    // dot baixo (longe da luz) → índice alto → char leve (·)
    const idx = Math.min(SHADE_CHARS.length - 1,
                Math.max(0, Math.floor((1 - dot) / 2 * SHADE_CHARS.length)));
    const fillCh = SHADE_CHARS[idx];

    const p = f.v.map(i => proj[i]);
    fillTri(buf, p[0], p[1], p[2], fillCh);
    fillTri(buf, p[0], p[2], p[3], fillCh);
  }

  // 2) Arestas: char único '#' (contínuo), desenhado por cima
  const drawnEdges = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i+1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawnEdges.has(key)) continue;
      drawnEdges.add(key);

      const pa = proj[a], pb = proj[b];
      // Char fixo '•' ou '#' — não muda com direção, mantém continuidade
      line(buf, pa.sx, pa.sy, pb.sx, pb.sy, '#');
    }
  }

  // 3) Vértices
  for (const p of proj) px(buf, p.sx, p.sy, 'O');

  // ─── Compõe a tela ──────────────────────────────────────────────────
  const out = [];
  out.push('┌' + '─'.repeat(W - 2) + '┐');
  for (let y = 0; y < H; y++) {
    out.push('│' + buf[y].join('').slice(0, W - 2) + '│');
  }
  out.push('└' + '─'.repeat(W - 2) + '┘');

  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  out.push(` X:${deg(curRx).toFixed(1).padStart(5)}°  Y:${deg(curRy).toFixed(1).padStart(5)}°  Z:${deg(curRz).toFixed(1).padStart(5)}°  │  faces: ${visible.length}/6  │  Ctrl+C sai`);

  // Move cursor pro topo (sem limpar), escreve frame inteiro de uma vez
  process.stdout.write('\x1B[H' + out.join('\n') + '\n');
}

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
  process.stdout.write('\x1B[2J\x1B[?25l');

  process.on('SIGINT', () => {
    process.stdout.write('\x1B[2J\x1B[H\x1B[?25h');
    console.log('Cubo encerrado 👋');
    process.exit(0);
  });
  process.on('exit', () => process.stdout.write('\x1B[?25h'));

  // Loop único: atualiza alvo, suaviza atual, renderiza
  function tick() {
    advanceTarget();
    smoothAngles();
    render();
    setTimeout(tick, 1000 / FPS);
  }
  tick();
}

main();