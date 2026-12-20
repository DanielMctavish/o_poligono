//! Estado da apresentação: etapa, orientação do cubo, zoom, cor e mouse.
//! As respostas da LLM (texto, areia e gráfico) ficam em `state/reply.rs`.

mod activity;
mod boot;
mod reply;

use std::time::Instant;

use crate::chart::Chart;
use crate::config::{BEVELS, DEFAULT_BEVEL, START_PAUSED, ROTATE_SPEED, SMOOTH, STAGES, ZOOM_MAX, ZOOM_MIN};
use crate::light::Scheme;
use crate::input::Mouse;
use crate::llm::Llm;
use crate::morph::Morph;
use crate::math::{mul, orthonormalize, rx, ry, rz, Mat};
use crate::sand::Sand;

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
    pub act: Option<crate::morph::shapes::Activity>, // forma do que ele está fazendo
    pub typing: Option<String>, // pergunta sendo digitada
    pub llm: Llm,
    pub sand: Option<Sand>, // resposta longa escrita em areia
    pub chart: Option<Chart>, // gráfico de barras 3D (a pose dele é `m`)
    chart_data: Option<crate::chart::Data>, // gráfico esperando o cubo ficar livre
    long_reply: bool,       // a resposta em andamento é longa
    streamed: usize,        // o tamanho do texto da resposta no último quadro (encolheu: era prefácio de ferramenta)
    cancelled: bool,             // Esc no meio da resposta: descarta o que chegar
    answer: Option<String>, // resposta esperando o cubo se remontar
    last_input: Instant,     // última tecla ou mexida de mouse
    idle_spin: bool,         // voltou a ser cubo por ociosidade: gira até falarem de novo
    boot: Option<boot::Boot>, // a abertura: as partículas montam o cubo enquanto a LLM carrega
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
            act: None,
            typing: None,
            llm: Llm::default(),
            sand: None,
            chart: None,
            chart_data: None,
            long_reply: false,
            streamed: 0,
            cancelled: false,
            answer: None,
            last_input: now,
            idle_spin: false,
            boot: Some(boot::Boot::new()),
            mouse: Mouse { pressed: false, last: (0, 0), down: (0, 0), moved: false, last_move: now, panning: None },
        }
    }

    pub fn toggle_pause(&mut self) {
        // girando por ociosidade conta como "rodando": o espaço para
        self.paused = if self.idle_spin { true } else { !self.paused };
        self.idle_spin = false;
        self.dirty = true; // atualiza a barra de status
    }

    /// Alguém mexeu no teclado ou no mouse.
    pub fn touch(&mut self) {
        self.last_input = Instant::now();
    }

    /// Acumula a rotação automática e a inércia do arraste (todas as etapas).
    pub fn advance(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_t).as_secs_f64().min(0.1);
        self.last_t = now;
        if self.morph.step(dt) {
            self.dirty = true;
        }
        if let Some(a) = self.act.as_mut() {
            if !self.morph.active() {
                a.step(dt); // a forma só se mexe depois de pousar
            }
            self.dirty = true;
        }
        if let Some(s) = self.sand.as_mut() {
            s.step(dt);
            self.dirty = true;
        }
        if let Some(ch) = self.chart.as_mut().filter(|_| !self.morph.active()) {
            ch.step(dt); // as barras só crescem depois que as partículas pousam
            self.dirty = true;
        }
        if self.dragging || self.morph.active() || self.sand.is_some() || self.chart.is_some() {
            return; // o cubo fica congelado enquanto vira texto
        }
        // pensando: gira 4× mais rápido, mesmo pausado
        let auto = if self.llm.busy() {
            ROTATE_SPEED * 4.0
        } else if self.paused && !self.idle_spin {
            0.0
        } else {
            ROTATE_SPEED
        };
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
            self.act = None;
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

    /// Enter: abre a próxima pergunta (com o cubo ou com a resposta na tela).
    pub fn on_enter(&mut self) {
        if self.stage < 3 || self.llm.busy() || self.booting() {
            return;
        }
        self.typing = Some(String::new());
        self.idle_spin = false; // voltaram a conversar
        self.dirty = true;
    }

    /// Nova conversa: a LLM esquece tudo (tecla n).
    pub fn forget(&mut self) {
        self.llm.forget();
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
