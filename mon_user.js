#!/usr/bin/env node
 
// ─── Config ────────────────────────────────────────────────────────────
const FPS = 40;
const ROTATE_SPEED = 0.5;
const SMOOTH = 0.18;
 
const SS = 3;                       // supersampling: SS×SS amostras por pixel (antialias)
const BG = [14, 17, 24];            // cor de fundo do "palco" (RGB)
const EDGE_WIDTH = 1.0;             // largura da aresta, em pixels
const EDGE_STRENGTH = 0.6;          // 0..1: quanto a aresta clareia
 
const CAM_D = 5;                    // distância da câmera (perspectiva)
const LIGHT_POS = [3, 3, 4];
const AMBIENT = 0.08;
const DIFFUSE_STRENGTH = 1.2;
const FILL_STRENGTH = 0.18;         // luz de preenchimento
const SPECULAR_STRENGTH = 0.8;
const SPECULAR_POWER = 24;
const ATTEN_K = 0.03;
 
// 'grayscale' | 'warmcool' | 'metallic'
let COLOR_SCHEME = 'warmcool';
const SCHEMES = ['warmcool', 'metallic', 'grayscale'];
const COLOR_LEVELS = 64;
 
const ct = (process.env.COLORTERM || '').toLowerCase();
const SUPPORTS_TRUECOLOR = ct.includes('truecolor') || ct.includes('24bit');
const MONO_MODE = process.argv.includes('--mono') || !SUPPORTS_TRUECOLOR;
// ───────────────────────────────────────────────────────────────────────
 
const rows = Math.max(process.stdout.rows || 40, 20);
const cols = Math.max(process.stdout.columns || 100, 50);
 
const H_INNER = rows - 3;
const W_INNER = cols - 2;
const PW = W_INNER;                 // 1 pixel por coluna
const PH = H_INNER * 2;             // 2 pixels por linha (half-block)
const NPIX = PW * PH;
const BASE_SCALE = Math.min(PW, PH) * 0.2;
let SCALE = BASE_SCALE;
let zoom = 1;
const DRAG_K = 0.015;               // rad por pixel arrastado
 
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
 
// ─── Orientação (matriz 3×3) ───────────────────────────────────────────
// Guarda a orientação do cubo; arrasto/auto-rotação entram como rotações
// em torno dos eixos da TELA, então a direção nunca inverte.
const mul = (A, B) => {
  const R = new Array(9);
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++)
    R[i*3 + j] = A[i*3]*B[j] + A[i*3 + 1]*B[3 + j] + A[i*3 + 2]*B[6 + j];
  return R;
};
const RX = a => { const c = Math.cos(a), s = Math.sin(a); return [1,0,0, 0,c,-s, 0,s,c]; };
const RY = a => { const c = Math.cos(a), s = Math.sin(a); return [c,0,s, 0,1,0, -s,0,c]; };
const RZ = a => { const c = Math.cos(a), s = Math.sin(a); return [c,-s,0, s,c,0, 0,0,1]; };
 
function orthonormalize(M) {          // evita deriva numérica
  let [a, b, c, d, e, f, g, h, i] = M;
  let l = Math.hypot(a, b, c); a /= l; b /= l; c /= l;
  const dot = a*d + b*e + c*f; d -= dot*a; e -= dot*b; f -= dot*c;
  l = Math.hypot(d, e, f); d /= l; e /= l; f /= l;
  g = b*f - c*e; h = c*d - a*f; i = a*e - b*d;
  return [a, b, c, d, e, f, g, h, i];
}
 
let M = mul(RZ(0.0), mul(RY(0.8), RX(0.5)));   // orientação inicial
let pendX = 0, pendY = 0, pendZ = 0;           // rotação ainda por aplicar (suavização)
let lastT = Date.now();
let dragging = false, paused = false;
let velX = 0, velY = 0;                        // inércia após soltar (rad/s)
 
function advanceTarget() {
  const now = Date.now();
  const dt = Math.min(0.1, (now - lastT) / 1000);
  lastT = now;
  if (dragging) return;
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
  M = orthonormalize(mul(RZ(fz), mul(RY(fy), mul(RX(fx), M))));
}
function rotate([x, y, z]) {
  return [
    M[0]*x + M[1]*y + M[2]*z,
    M[3]*x + M[4]*y + M[5]*z,
    M[6]*x + M[7]*y + M[8]*z,
  ];
}
function project([x, y, z]) {
  const k = CAM_D / (CAM_D - z);
  return { sx: x * k * SCALE + PW / 2, sy: y * k * SCALE + PH / 2, z };
}
 
// ─── Buffers por pixel ─────────────────────────────────────────────────
const accR = new Float32Array(NPIX);
const accG = new Float32Array(NPIX);
const accB = new Float32Array(NPIX);
const accC = new Float32Array(NPIX);   // cobertura acumulada
const edgeB = new Float32Array(NPIX);  // intensidade de aresta
 
// ═══════════════════════════════════════════════════════════════════════
//  Shader Blinn-Phong + fill light
// ═══════════════════════════════════════════════════════════════════════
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
  const q = Math.round(Math.max(0, Math.min(1, v)) * (COLOR_LEVELS - 1)) / (COLOR_LEVELS - 1);
  if (COLOR_SCHEME === 'grayscale') {
    const c = q * 255;
    return [c, c, c];
  }
  if (COLOR_SCHEME === 'metallic') {
    return [20 + q * 220, 25 + q * 225, 40 + q * 215];
  }
  // warmcool
  return [5 + q * 250, 10 + q * 230, 45 + q * 175];
}
 
// ═══════════════════════════════════════════════════════════════════════
//  Rasterização com supersampling
// ═══════════════════════════════════════════════════════════════════════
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
      accR[idx] += rgb[0] * c;
      accG[idx] += rgb[1] * c;
      accB[idx] += rgb[2] * c;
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
      let t = ((cx - a.sx)*dx + (cy - a.sy)*dy) / len2;
      t = t < 0 ? 0 : t > 1 ? 1 : t;
      const d = Math.hypot(cx - (a.sx + t*dx), cy - (a.sy + t*dy));
      const v = 1 - d / EDGE_WIDTH;
      if (v > 0) {
        const idx = y * PW + x;
        if (v > edgeB[idx]) edgeB[idx] = v;
      }
    }
  }
}
 
// ─── Pixel final (cor composta) ────────────────────────────────────────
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
    r += ((r + (255 - r)*0.65) - r) * e;
    g += ((g + (255 - g)*0.65) - g) * e;
    b += ((b + (255 - b)*0.65) - b) * e;
  }
  const q = v => Math.min(255, (Math.round(v) + 2) & ~3);   // passo de 4: ajuda o batching
  px3[0] = q(r); px3[1] = q(g); px3[2] = q(b);
  return px3;
}
 
const RAMP = ' .:-=+*#%@';
const BG_L = (BG[0] + BG[1] + BG[2]) / 3;
function monoLevel(i) {
  const p = getPix(i);
  const l = ((p[0] + p[1] + p[2]) / 3 - BG_L) / (255 - BG_L);
  return Math.max(0, Math.min(1, l));
}
 
// ═══════════════════════════════════════════════════════════════════════
//  Render
// ═══════════════════════════════════════════════════════════════════════
function render() {
  accR.fill(0); accG.fill(0); accB.fill(0); accC.fill(0); edgeB.fill(0);
 
  const rot = V.map(v => rotate(v));
  const proj = rot.map(project);
  const rotNormals = FACES.map(f => rotate(f.n));
 
  const visible = [];
  for (let i = 0; i < FACES.length; i++) {
    const c = [0, 0, 0];
    for (const k of FACES[i].v) { c[0] += rot[k][0]/4; c[1] += rot[k][1]/4; c[2] += rot[k][2]/4; }
    const n = rotNormals[i];
    if (n[0]*(0-c[0]) + n[1]*(0-c[1]) + n[2]*(CAM_D-c[2]) > 0) visible.push(i);
  }
 
  for (const fi of visible) {
    const f = FACES[fi];
    fillFace(f.v.map(k => proj[k]), f.v.map(k => rot[k]), rotNormals[fi]);
  }
 
  const drawn = new Set();
  for (const fi of visible) {
    const f = FACES[fi];
    for (let i = 0; i < 4; i++) {
      const a = f.v[i], b = f.v[(i+1) % 4];
      const key = a < b ? `${a}-${b}` : `${b}-${a}`;
      if (drawn.has(key)) continue;
      drawn.add(key);
      drawEdge(proj[a], proj[b]);
    }
  }
 
  // ─── Saída: ▀ com fg = pixel de cima, bg = pixel de baixo ──────────
  const out = ['┌' + '─'.repeat(W_INNER) + '┐'];
  for (let cy = 0; cy < H_INNER; cy++) {
    let line = '│', last = '';
    const top = cy * 2 * PW, bot = (cy * 2 + 1) * PW;
    for (let cx = 0; cx < W_INNER; cx++) {
      if (MONO_MODE) {
        const l = (monoLevel(top + cx) + monoLevel(bot + cx)) / 2;
        line += RAMP[Math.min(RAMP.length - 1, Math.floor(l * RAMP.length))];
      } else {
        const t = getPix(top + cx); const tr = t[0], tg = t[1], tb = t[2];
        const b = getPix(bot + cx);
        const seq = `\x1B[38;2;${tr};${tg};${tb};48;2;${b[0]};${b[1]};${b[2]}m`;
        if (seq !== last) { line += seq; last = seq; }
        line += '▀';
      }
    }
    if (!MONO_MODE) line += '\x1B[0m';
    out.push(line + '│');
  }
  out.push('└' + '─'.repeat(W_INNER) + '┘');
 
  const deg = r => ((r * 180 / Math.PI) % 360 + 360) % 360;
  const mode = MONO_MODE ? 'mono' : `cor/${COLOR_SCHEME}`;
  out.push((
    ` zoom:${zoom.toFixed(1)}x` +
    ` │ ${mode} │ arrasta·clica·scroll·espaço·q`
  ).slice(0, cols).padEnd(cols, ' '));
 
  process.stdout.write('\x1B[?2026h\x1B[H' + out.join('\n') + '\x1B[?2026l');
}
 
// ─── Interação (mouse + teclado) ───────────────────────────────────────
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
 
function setZoom(z) { zoom = clamp(z, 0.4, 2.5); SCALE = BASE_SCALE * zoom; }
function cycleColor() {
  COLOR_SCHEME = SCHEMES[(SCHEMES.indexOf(COLOR_SCHEME) + 1) % SCHEMES.length];
}
 
// hit-test: usa a cobertura do último frame renderizado
function hitCube(x, y) {
  const px = x - 2, py = (y - 2) * 2;    // borda ocupa col 1 / linha 1 (1-based)
  if (px < 0 || px >= PW || py < 0 || py + 1 >= PH) return false;
  return accC[py * PW + px] > 0.5 || accC[(py + 1) * PW + px] > 0.5;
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
  process.stdin.setRawMode(true);        // Ctrl+C chega como \x03
  process.stdin.setEncoding('utf8');
  process.stdin.resume();
  process.stdout.write('\x1B[?1002h\x1B[?1006h');   // mouse: clique+arrasto, formato SGR
 
  let lastX = 0, lastY = 0, downX = 0, downY = 0, moved = false, lastMoveT = 0;
 
  process.stdin.on('data', (s) => {
    if (s.includes('\x03')) return quit();
 
    const re = /\x1B\[<(\d+);(\d+);(\d+)([Mm])/g;
    let m, hadMouse = false;
    while ((m = re.exec(s))) {
      hadMouse = true;
      const b = +m[1], x = +m[2], y = +m[3], release = m[4] === 'm';
 
      if (b === 64 || b === 65) { setZoom(zoom * (b === 64 ? 1.1 : 1 / 1.1)); continue; }
      if ((b & 3) !== 0) continue;                  // só botão esquerdo
      const motion = (b & 32) !== 0;
 
      if (!release && !motion) {                    // press
        dragging = true; moved = false;
        downX = lastX = x; downY = lastY = y;
        velX = velY = 0; lastMoveT = Date.now();
      } else if (!release && motion && dragging) {  // arrasto
        const dx = x - lastX, dy = y - lastY;
        if (dx || dy) {
          const now = Date.now();
          const dt = Math.max(0.008, (now - lastMoveT) / 1000);
          lastMoveT = now; lastX = x; lastY = y;
          if (Math.abs(x - downX) + Math.abs(y - downY) > 1) moved = true;
          const ay = dx * DRAG_K, ax = -dy * 2 * DRAG_K;   // 1 linha = 2 pixels
          pendY += ay; pendX += ax;
          velY = clamp(0.6 * velY + 0.4 * (ay / dt), -8, 8);
          velX = clamp(0.6 * velX + 0.4 * (ax / dt), -8, 8);
        }
      } else if (release) {                         // soltou
        dragging = false;
        if (Date.now() - lastMoveT > 120) velX = velY = 0;   // parou antes de soltar: sem inércia
        if (!moved && hitCube(x, y)) cycleColor();           // clique no cubo
      }
    }
    if (hadMouse || s.startsWith('\x1B')) return;
 
    for (const ch of s) {
      if (ch === 'q') return quit();
      if (ch === ' ') paused = !paused;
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
    render();
    setTimeout(tick, 1000 / FPS);
  }
  tick();
}
 
main();
 