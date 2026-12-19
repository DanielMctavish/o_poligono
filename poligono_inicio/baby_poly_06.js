#!/usr/bin/env node

// ─── Config ────────────────────────────────────────────────────────────
const FPS = 60;
const ROTATE_SPEED = 0.5;
const SMOOTH = 0.18;

const LIGHT_POS = [3, 3, 3];
const AMBIENT = 0.10;
const DIFFUSE_STRENGTH = 1.2;
const SPECULAR_STRENGTH = 0.8;
const SPECULAR_POWER = 16;
const ATTEN_K = 0.05;

// ─── Cor ───────────────────────────────────────────────────────────────
// 'grayscale'  → R=G=B (mais compatível)
// 'warmcool'   → escuro = azul profundo, claro = branco quente (padrão shader)
// 'metallic'   → cinza azulado, tipo metal
const COLOR_SCHEME = 'warmcool';
const COLOR_LEVELS = 32;   // quantização p/ permitir batching de escapes

// Detecta suporte a truecolor (fallback para mono se não suportar)
const ct = (process.env.COLORTERM || '').toLowerCase();
const SUPPORTS_TRUECOLOR = ct.includes('truecolor') || ct.includes('24bit');
const MONO_MODE = process.argv.includes('--mono') || !SUPPORTS_TRUECOLOR;
// ───────────────────────────────────────────────────────────────────────

const rows = Math.max(process.stdout.rows || 40, 20);
const cols = Math.max(process.stdout.columns || 100, 50);

const H_INNER = rows - 3;
const W_INNER = cols - 2;
const SUB_W = W_INNER * 2;
const SUB_H = H_INNER * 4;
const SCALE = Math.min(SUB_W, SUB_H) * 0.28;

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
function project([x, y, z]) {
  return { sx: Math.round(x * SCALE + SUB_W/2), sy: Math.round(y * SCALE + SUB_H/2), z };
}

// ─── Bayer 4×4 (dither espacial dos dots) ─────────────────────────────
const BAYER = [
  [ 0,  8,  2, 10],
  [12,  4, 14,  6],
  [ 3, 11,  1,  9],
  [15,  7, 13,  5],
].map(r => r.map(v => (v + 0.5) / 16));

const BRAILLE_BITS = [
  [0x01, 0x08],
  [0x02, 0x10],
  [0x04, 0x20],
  [0x40, 0x80],
];

// ─── Buffer ────────────────────────────────────────────────────────────
function makeSubBuf() {
  return Array.from({ length: SUB_H }, () => new Float32Array(SUB_W));
}
function putSub(buf, x, y, v) {
  if (y >= 0 && y < SUB_H && x >= 0 && x < SUB_W) buf[y][x] = v;
}
function putSubMax(buf, x, y, v) {
  if (y >= 0 && y < SUB_H && x >= 0 && x < SUB_W && v > buf[y][x]) buf[y][x] = v;
}
function subLine(buf, x0, y0, x1, y1, v) {
  let dx = Math.abs(x1-x0), dy = Math.abs(y1-y0);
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

// ═══════════════════════════════════════════════════════════════════════
//  Shader Blinn-Phong (idêntico ao anterior)
// ═══════════════════════════════════════════════════════════════════════
function computeLight(px, py, pz, nx, ny, nz) {
  const lx = LIGHT_POS[0] - px, ly = LIGHT_POS[1] - py, lz = LIGHT_POS[2] - pz;
  const dist = Math.hypot(lx, ly, lz);
  if (dist < 1e-6) return 1;
  const Lx = lx/dist, Ly = ly/dist, Lz = lz/dist;
  const atten = 1 / (1 + ATTEN_K * dist * dist);
  const ndotl = Math.max(0, nx*Lx + ny*Ly + nz*Lz);
  const diffuse = ndotl * atten * DIFFUSE_STRENGTH;
  const Hx = Lx, Hy = Ly, Hz = Lz + 1;
  const Hlen = Math.hypot(Hx, Hy, Hz);
  let specular = 0;
  if (Hlen > 1e-6) {
    const Hxn = Hx/Hlen, Hyn = Hy/Hlen, Hzn = Hz/Hlen;
    const ndoth = Math.max(0, nx*Hxn + ny*Hyn + nz*Hzn);
    specular = Math.pow(ndoth, SPECULAR_POWER) * atten * SPECULAR_STRENGTH;
  }
  return Math.min(1, AMBIENT + diffuse + specular);
}

function fillSubTriLit(buf, pa, pb, pc, va, vb, vc, normal) {
  const denom = (pb.sy - pc.sy)*(pa.sx - pc.sx) + (pc.sx - pb.sx)*(pa.sy - pc.sy);
  if (Math.abs(denom) < 1e-6) return;
  const minX = Math.max(0, Math.floor(Math.min(pa.sx, pb.sx, pc.sx)));
  const maxX = Math.min(SUB_W-1, Math.ceil(Math.max(pa.sx, pb.sx, pc.sx)));
  const minY = Math.max(0, Math.floor(Math.min(pa.sy, pb.sy, pc.sy)));
  const maxY = Math.min(SUB_H-1, Math.ceil(Math.max(pa.sy, pb.sy, pc.sy)));

  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const w1 = ((pb.sy - pc.sy)*(x - pc.sx) + (pc.sx - pb.sx)*(y - pc.sy)) / denom;
      const w2 = ((pc.sy - pa.sy)*(x - pc.sx) + (pa.sx - pc.sx)*(y - pc.sy)) / denom;
      const w3 = 1 - w1 - w2;
      if (w1 < -0.001 || w2 < -0.001 || w3 < -0.001) continue;
      const x3 = w1*va[0] + w2*vb[0] + w3*vc[0];
      const y3 = w1*va[1] + w2*vb[1] + w3*vc[1];
      const z3 = w1*va[2] + w2*vb[2] + w3*vc[2];
      const b = computeLight(x3, y3, z3, normal[0], normal[1], normal[2]);
      putSub(buf, x, y, b);
    }
  }
}

// ═══════════════════════════════════════════════════════════════════════
//  Cor — mapeia brilho (0..1) → RGB
// ═══════════════════════════════════════════════════════════════════════
function shadeToRGB(v) {
  const q = Math.round(Math.max(0, Math.min(1, v)) * (COLOR_LEVELS - 1)) / (COLOR_LEVELS - 1);
  if (COLOR_SCHEME === 'grayscale') {
    const c = Math.round(q * 255);
    return [c, c, c];
  }
  if (COLOR_SCHEME === 'warmcool') {
    // escuro: azul profundo (10, 15, 50) → claro: branco quente (255, 240, 220)
    const r = Math.round(10 + q * 245);
    const g = Math.round(15 + q * 225);
    const b = Math.round(50 + q * 170);
    return [r, g, b];
  }
  if (COLOR_SCHEME === 'metallic') {
    // cinza-azulado
    const r = Math.round(20 + q * 220);
    const g = Math.round(25 + q * 225);
    const b = Math.round(40 + q * 215);
    return [r, g, b];
  }
  return [255, 255, 255];
}

// ═══════════════════════════════════════════════════════════════════════
//  Render
// ═══════════════════════════════════════════════════════════════════════
function render() {
  const sub = makeSubBuf();

  const rot = V.map(v => rotate(v, curRx, curRy, curRz));
  const proj = rot.map(project);
  const rotNormals = FACES.map(f => rotate(f.n, curRx, curRy, curRz));

  const visible = [];
  for (let i = 0; i < FACES.length; i++) if (rotNormals[i][2] > 0) visible.push(i);
  visible.sort((a, b) => {
    const za = FACES[a].v.reduce((s,i) => s + proj[i].z, 0) / 4;
    const zb = FACES[b].v.reduce((s,i) => s + proj[i].z, 0) / 4;
    return za - zb;
  });

  // Shading
  for (const fi of visible) {
    const f = FACES[fi];
    const n = rotNormals[fi];
    const [i0,i1,i2,i3] = f.v;
    fillSubTriLit(sub, proj[i0], proj[i1], proj[i2], rot[i0], rot[i1], rot[i2], n);
    fillSubTriLit(sub, proj[i0], proj[i2], proj[i3], rot[i0], rot[i2], rot[i3], n);
  }

  // Arestas
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i+1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      const pa = proj[a], pb = proj[b];
      subLine(sub, pa.sx,     pa.sy,     pb.sx,     pb.sy,     1.0);
      subLine(sub, pa.sx + 1, pa.sy + 1, pb.sx + 1, pb.sy + 1, 1.0);
    }
  }

  // Vértices
  for (const p of proj)
    for (let dy = 0; dy < 2; dy++)
      for (let dx = 0; dx < 2; dx++)
        putSubMax(sub, p.sx + dx, p.sy + dy, 1.0);

  // ─── Codifica em braille + cor ─────────────────────────────────────
  const out = [];
  out.push('┌' + '─'.repeat(W_INNER) + '┐');

  for (let cy = 0; cy < H_INNER; cy++) {
    let line = '│';
    let lastColorSeq = '';

    for (let cx = 0; cx < W_INNER; cx++) {
      let code = 0x2800;
      let maxV = 0;

      for (let dy = 0; dy < 4; dy++) {
        for (let dx = 0; dx < 2; dx++) {
          const sx = cx * 2 + dx;
          const sy = cy * 4 + dy;
          if (sx >= SUB_W || sy >= SUB_H) continue;
          const v = sub[sy][sx];
          if (v > maxV) maxV = v;

          // Threshold com dither Bayer → pattern dos dots
          if (v > BAYER[sy % 4][sx % 4]) code |= BRAILLE_BITS[dy][dx];
        }
      }

      if (!MONO_MODE) {
        const [r, g, b] = shadeToRGB(maxV);
        const colorSeq = `\x1B[38;2;${r};${g};${b}m`;
        if (colorSeq !== lastColorSeq) {
          line += colorSeq;
          lastColorSeq = colorSeq;
        }
      }
      line += String.fromCharCode(code);
    }

    if (!MONO_MODE) line += '\x1B[0m';
    line += '│';
    out.push(line);
  }
  out.push('└' + '─'.repeat(W_INNER) + '┘');

  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  const mode = MONO_MODE ? 'mono' : `cor/${COLOR_SCHEME}`;
  const footer = (
    ` X:${deg(curRx).toFixed(1).padStart(5)}°` +
    ` Y:${deg(curRy).toFixed(1).padStart(5)}°` +
    ` Z:${deg(curRz).toFixed(1).padStart(5)}°` +
    ` │ ${mode} │ Ctrl+C`
  ).slice(0, cols).padEnd(cols, ' ');
  out.push(footer);

  process.stdout.write('\x1B[H' + out.join('\n'));
}

// ─── Loop ──────────────────────────────────────────────────────────────
function main() {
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