//! Estado da apresentação: etapa, orientação do cubo, zoom, cor e mouse.

use std::time::Instant;

use crate::config::{BEVELS, DEFAULT_BEVEL, START_PAUSED, ROTATE_SPEED, SMOOTH, STAGES, ZOOM_MAX, ZOOM_MIN};
use crate::canvas::Dims;
use crate::geometry::{Proj, Scene};
use crate::light::Scheme;
use crate::llm::Llm;
use crate::morph::{Morph, HD_STEP, HELLO, STEP};
use crate::math::{mul, orthonormalize, rx, ry, rz, Mat};

pub struct Mouse {
    pub pressed: bool,
    pub last: (i32, i32),
    pub down: (i32, i32),
    pub moved: bool,
    pub last_move: Instant,
}

pub struct State {
    pub stage: usize,
    pub scheme: Scheme,
    pub zoom: f64,
    pub bevel: usize, // índice em BEVELS
    pub m: Mat,
    pub pend: [f64; 3], // rotação ainda por aplicar (suavização)
    pub vel: [f64; 2],  // inércia (rad/s)
    last_t: Instant,
    pub dragging: bool,
    pub paused: bool,
    pub dirty: bool,
    pub clear: bool,
    pub parallel: bool,
    pub gfx: bool, // terminal mostra imagens (etapa 8)
    pub ms: f64, // tempo médio de cálculo do quadro
    pub mouse: Mouse,
    pub morph: Morph, // efeito Hello world (Enter, etapas 3+)
    pub typing: Option<String>, // pergunta sendo digitada
    pub llm: Llm,
}

fn initial_pose() -> Mat {
    mul(&rz(0.0), &mul(&ry(0.8), &rx(0.5)))
}

impl State {
    pub fn new(stage: usize) -> Self {
        let now = Instant::now();
        State {
            stage: stage.clamp(1, STAGES.len()),
            scheme: Scheme::WarmCool,
            zoom: 1.0,
            bevel: DEFAULT_BEVEL,
            m: initial_pose(),
            pend: [0.0; 3],
            vel: [0.0; 2],
            last_t: now,
            dragging: false,
            paused: START_PAUSED,
            dirty: true,
            clear: true,
            parallel: true,
            gfx: crate::gfx::supported(),
            ms: 0.0,
            morph: Morph::default(),
            typing: None,
            llm: Llm::default(),
            mouse: Mouse { pressed: false, last: (0, 0), down: (0, 0), moved: false, last_move: now },
        }
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.dirty = true; // atualiza a barra de status
    }

    /// Acumula a rotação automática e a inércia do arraste (todas as etapas).
    pub fn advance(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_t).as_secs_f64().min(0.1);
        self.last_t = now;
        if self.morph.step(dt) {
            self.dirty = true;
        }
        if self.dragging || self.morph.active() {
            return; // o cubo fica congelado enquanto vira texto
        }
        // pensando: gira 4× mais rápido, mesmo pausado
        let auto = if self.llm.busy() { ROTATE_SPEED * 4.0 } else if self.paused { 0.0 } else { ROTATE_SPEED };
        self.pend[0] += (auto * 0.7 + self.vel[0]) * dt;
        self.pend[1] += (auto + self.vel[1]) * dt;
        self.pend[2] += auto * 0.3 * dt;
        let decay = (-3.0 * dt).exp();
        self.vel = self.vel.map(|v| if v.abs() < 1e-4 { 0.0 } else { v * decay });
    }

    /// Aplica uma fração da rotação pendente (movimento suave). Quando o que
    /// falta é imperceptível, zera: com o cubo parado não há quadro novo.
    pub fn smooth(&mut self) {
        if self.morph.active() || self.pend.iter().all(|p| p.abs() < 1e-5) {
            self.pend = [0.0; 3];
            return;
        }
        let f = self.pend.map(|p| p * SMOOTH);
        for (p, d) in self.pend.iter_mut().zip(f) {
            *p -= d;
        }
        self.m = orthonormalize(&mul(&rz(f[2]), &mul(&ry(f[1]), &mul(&rx(f[0]), &self.m))));
        self.dirty = true;
    }

    pub fn set_stage(&mut self, n: usize) {
        self.stage = n.clamp(1, STAGES.len()); // mantém a pose: a troca é contínua
        if self.stage < 3 {
            self.morph = Morph::default(); // o efeito só existe da etapa 3 em diante
        }
        self.dirty = true;
        self.clear = true; // limpa texto e imagens da etapa anterior
    }

    pub fn set_zoom(&mut self, z: f64) {
        self.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
        self.dirty = true;
    }

    /// Tamanho do chanfro em uso (só as etapas 7 e 8 desenham chanfrado).
    pub fn bevel_size(&self) -> f64 {
        if self.stage >= 7 { BEVELS[self.bevel] } else { 0.0 }
    }

    pub fn cycle_bevel(&mut self) {
        self.bevel = (self.bevel + 1) % BEVELS.len();
        self.dirty = true;
    }

    /// Enter: desmancha o cubo em "Hello world", ou desfaz (também no meio do voo).
    /// Enter: abre a pergunta; com o texto na tela, desfaz (também no meio do voo).
    pub fn on_enter(&mut self) {
        if self.stage < 3 || self.llm.busy() {
            return;
        }
        if self.morph.active() {
            self.morph.reverse();
        } else {
            self.typing = Some(String::new());
        }
        self.dirty = true;
    }

    /// Envia a pergunta digitada; vazia mostra o "Hello world" de sempre.
    pub fn submit(&mut self, d: &Dims, hd: (usize, usize)) {
        let q = self.typing.take().unwrap_or_default();
        if q.trim().is_empty() {
            self.start_morph(d, hd, HELLO);
        } else {
            self.llm.ask(q);
        }
        self.dirty = true;
    }

    /// A resposta chegou? Então o cubo se desmancha nela.
    pub fn poll_llm(&mut self, d: &Dims, hd: (usize, usize)) {
        if let Some(answer) = self.llm.poll() {
            let text = answer.unwrap_or_else(|e| e);
            self.start_morph(d, hd, &text);
        }
    }

    /// Desmancha o cubo em `text`. `hd`: tamanho da imagem da etapa 8
    /// (lá a amostragem é em pixels reais).
    fn start_morph(&mut self, d: &Dims, hd: (usize, usize), text: &str) {
        if self.stage < 3 || self.morph.active() {
            return;
        }
        let sc = Scene::new(&self.m, self.bevel_size());
        let grid = if self.stage == 8 && self.gfx { (hd.0, hd.1, HD_STEP) } else { (d.bw, d.bh, STEP) };
        let pr = Proj::new(grid.0.min(grid.1) as f64 * 0.2 * self.zoom, grid.0, grid.1);
        self.morph = Morph::start(&sc, pr, d, grid, self.scheme, text);
        self.pend = [0.0; 3];
        self.vel = [0.0; 2];
        self.dirty = true;
    }

    pub fn cycle_color(&mut self) {
        self.scheme = self.scheme.next();
        self.dirty = true;
    }

    pub fn toggle_parallel(&mut self) {
        self.parallel = !self.parallel;
        self.ms = 0.0;
        self.dirty = true;
    }

    /// Média móvel do tempo de cálculo, para a barra de status.
    pub fn record_ms(&mut self, ms: f64) {
        self.ms = if self.ms == 0.0 { ms } else { self.ms * 0.9 + ms * 0.1 };
    }
}
