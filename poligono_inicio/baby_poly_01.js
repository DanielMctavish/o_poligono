#!/usr/bin/env node

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 30;
const ROTATE_EVERY_MS = 1000;
const ROTATE_STEP = Math.PI / 20;   // 9° por segundo em cada eixo
// ───────────────────────────────────────────────────────────────────────

const W = process.stdout.columns || 100;
const H = (process.stdout.rows || 40) - 2;

// ─── Cubo ──────────────────────────────────────────────────────────────
const S = 1;
const V = [
  [-S,-S,-S], [ S,-S,-S], [ S, S,-S], [-S, S,-S],  // trás  (0-3)
  [-S,-S, S], [ S,-S, S], [ S, S, S], [-S, S, S],  // frente (4-7)
];

// Faces: índice dos vértices + normal (em ordem anti-horária vista de fora)
const FACES = [
  { v: [0,1,2,3], n: [ 0, 0,-1] },  // trás
  { v: [4,7,6,5], n: [ 0, 0, 1] },  // frente
  { v: [0,4,5,1], n: [ 0,-1, 0] },  // baixo
  { v: [3,2,6,7], n: [ 0, 1, 0] },  // cima
  { v: [0,3,7,4], n: [-1, 0, 0] },  // esquerda
  { v: [1,5,6,2], n: [ 1, 0, 0] },  // direita
];

// Arestas derivadas das faces (cada face tem 4)
const EDGES = [];
const edgeSet = new Set();
for (const f of FACES) {
  for (let i = 0; i < 4; i++) {
    const a = f.v[i], b = f.v[(i+1) % 4];
    const key = a < b ? `${a}-${b}` : `${b}-${a}`;
    if (!edgeSet.has(key)) { edgeSet.add(key); EDGES.push([a, b, f]); }
  }
}

// ─── Rotação ───────────────────────────────────────────────────────────
let rx = 0.4, ry = 0.6, rz = 0;

function rotate([x, y, z]) {
  // X
  let c = Math.cos(rx), s = Math.sin(rx);
  let y1 = y*c - z*s, z1 = y*s + z*c, x1 = x;
  // Y
  c = Math.cos(ry); s = Math.sin(ry);
  let x2 = x1*c + z1*s, z2 = -x1*s + z1*c, y2 = y1;
  // Z
  c = Math.cos(rz); s = Math.sin(rz);
  let x3 = x2*c - y2*s, y3 = x2*s + y2*c, z3 = z2;
  return [x3, y3, z3];
}

// ─── Projeção perspectiva (corrigida) ──────────────────────────────────
const CAM_Z = 5;         // distância da câmera
const SCALE = 14;        // tamanho aparente do cubo em "unidades de célula"

function project([x, y, z]) {
  const zc = z + CAM_Z;              // profundidade > 0
  const k = SCALE / zc;              // fator de perspectiva
  // Aspecto: cada célula de terminal é ~2x mais alta que larga,
  // então multiplicamos Y por 2 para "esticar" e ficar proporcional
  const sx = Math.round(x * k * 2 + W / 2);
  const sy = Math.round(y * k     + H / 2);
  return { sx, sy, z: zc };
}

// ─── Buffer ────────────────────────────────────────────────────────────
function makeBuf() {
  return Array.from({ length: H }, () => new Array(W).fill(' '));
}
function px(buf, x, y, ch) {
  if (y >= 0 && y < H && x >= 0 && x < W) buf[y][x] = ch;
}

// ─── Linha de Bresenham ────────────────────────────────────────────────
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

// ─── Render ────────────────────────────────────────────────────────────
function render() {
  const buf = makeBuf();

  // Rotaciona vértices
  const rot = V.map(rotate);
  const proj = rot.map(project);

  // Rotaciona as normais (só rotação, sem translação)
  const rotNormals = FACES.map(f => rotate(f.n));

  // Back-face culling: só desenha faces cuja normal aponta para a câmera
  // Normal "para a câmera" = componente Z da normal apontando para +Z
  // (câmera está em +Z olhando para -Z)
  const visible = [];
  for (let i = 0; i < FACES.length; i++) {
    const n = rotNormals[i];
    if (n[2] > 0) visible.push(i);
  }

  // Ordena faces visíveis por profundidade (mais longe primeiro)
  visible.sort((a, b) => {
    const za = FACES[a].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    const zb = FACES[b].v.reduce((s, i) => s + proj[i].z, 0) / 4;
    return zb - za;
  });

  // Char de sombreamento: baseado no ângulo entre a normal e a luz
  // Luz vinda de (-1, -1, -1) normalizada ≈ (-0.58, -0.58, -0.58)
  // Mas como a câmera está em +Z, usamos luz vinda de cima-esquerda-frente
  const light = [-0.4, -0.6, 0.7];
  const ll = Math.hypot(...light);
  const lightN = light.map(v => v / ll);

  const shadeChars = ['▒', '░', '·', ' '];  // face escura → clara (usaremos fill mais denso para escuro)

  // 1) Preenche faces visíveis com shading (mais longe → mais perto)
  for (const fi of visible) {
    const f = FACES[fi];
    const n = rotNormals[fi];

    // Produto escalar entre normal e luz → -1 (oposta) a +1 (alinhada)
    const dot = n[0]*lightN[0] + n[1]*lightN[1] + n[2]*lightN[2];
    // Mapeia para char: dot alto (perto da luz) → char mais claro/espaçado
    // Usamos um char "médio" pra dar sensação de superfície, mas variando
    const shadeIdx = Math.min(3, Math.max(0, Math.floor((dot + 1) / 2 * 3.999)));
    const fillCh = ['▓', '▒', '░', '·'][3 - shadeIdx];  // face iluminada = '.' (mais clara)

    // Preenche o quad (2 triângulos) com o char
    const p = f.v.map(i => proj[i]);
    fillTri(buf, p[0], p[1], p[2], fillCh);
    fillTri(buf, p[0], p[2], p[3], fillCh);
  }

  // 2) Desenha as arestas visíveis por cima (só as que pertencem a faces visíveis)
  const drawnEdges = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i+1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawnEdges.has(key)) continue;
      drawnEdges.add(key);

      const pa = proj[a], pb = proj[b];
      // Char de aresta baseado na direção (dá sensação de "traço" contínuo)
      const dx = pb.sx - pa.sx, dy = pb.sy - pa.sy;
      let edgeCh = '#';
      if (Math.abs(dx) > Math.abs(dy) * 2) edgeCh = '─';
      else if (Math.abs(dy) > Math.abs(dx) * 2) edgeCh = '│';
      else if ((dx > 0) === (dy > 0)) edgeCh = '\\';
      else edgeCh = '/';

      line(buf, pa.sx, pa.sy, pb.sx, pb.sy, edgeCh);
    }
  }

  // 3) Destaca os vértices
  for (const p of proj) px(buf, p.sx, p.sy, '●');

  // ─── Compõe a tela ──────────────────────────────────────────────────
  const out = [];
  out.push('┌' + '─'.repeat(W - 2) + '┐');
  for (let y = 0; y < H; y++) {
    out.push('│' + buf[y].join('').slice(0, W - 2) + '│');
  }
  out.push('└' + '─'.repeat(W - 2) + '┘');
  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  out.push(` X:${deg(rx).toFixed(0).padStart(3)}° Y:${deg(ry).toFixed(0).padStart(3)}° Z:${deg(rz).toFixed(0).padStart(3)}° │ faces visíveis: ${visible.length}/6 │ Ctrl+C sai`);

  process.stdout.write('\x1B[H' + out.join('\n') + '\n');
}

// ─── Fill triangle (scanline robusto) ──────────────────────────────────
function fillTri(buf, p1, p2, p3, ch) {
  const minY = Math.floor(Math.min(p1.sy, p2.sy, p3.sy));
  const maxY = Math.ceil(Math.max(p1.sy, p2.sy, p3.sy));

  for (let y = minY; y <= maxY; y++) {
    const xs = [];
    const edges = [[p1,p2],[p2,p3],[p3,p1]];
    for (const [a, b] of edges) {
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

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
  process.stdout.write('\x1B[2J\x1B[?25l');

  const stop = () => {
    process.stdout.write('\x1B[2J\x1B[H\x1B[?25h');
    console.log('Cubo encerrado 👋');
    process.exit(0);
  };
  process.on('SIGINT', stop);
  process.on('exit', () => process.stdout.write('\x1B[?25h'));

  setInterval(() => { rx += ROTATE_STEP; }, ROTATE_EVERY_MS);
  setInterval(() => { ry += ROTATE_STEP * 1.3; }, ROTATE_EVERY_MS);
  setInterval(() => { rz += ROTATE_STEP * 0.4; }, ROTATE_EVERY_MS);
  setInterval(render, 1000 / FPS);
}

main();