//! Respostas da LLM: curta (partículas), longa (areia), gráfico (barras 3D);
//! Esc, nova pergunta e ociosidade desfazem cada uma de volta no cubo.

use std::time::Instant;

use super::State;
use crate::canvas::Dims;
use crate::chart::{self, Chart};
use crate::config::{CHART_IDLE_SECS, IDLE_SECS, READ_IDLE_SECS};
use crate::geometry::{Proj, Scene};
use crate::llm::Poll;
use crate::morph::{sample_cube, Morph, HD_STEP, HELLO, STEP};
use crate::sand::{is_short, Sand};

impl State {
    /// Resposta parada por IDLE_SECS (texto longo: READ_IDLE_SECS) sem ninguém
    /// falar: volta a ser cubo e fica girando até a próxima pergunta.
    pub(super) fn check_idle(&mut self, d: &Dims, hd: (usize, usize)) {
        if self.typing.is_some() || self.llm.busy() {
            return;
        }
        let idle = self.last_input.elapsed().as_secs();
        if idle >= IDLE_SECS && self.morph.showing_text() {
            self.morph.to_cube();
            self.idle_spin = true;
            self.dirty = true;
        } else if idle >= READ_IDLE_SECS && self.sand.as_ref().is_some_and(Sand::finished) {
            self.close_sand(d, hd);
            self.idle_spin = true;
        } else if let Some(ch) = self.chart.as_mut().filter(|c| c.showing() && idle >= CHART_IDLE_SECS) {
            ch.close();
            self.idle_spin = true;
        }
    }

    /// Esc sem estar digitando: interrompe a resposta e/ou volta ao cubo. Devolve se tratou.
    pub fn back_to_cube(&mut self, d: &Dims, hd: (usize, usize)) -> bool {
        if self.close_skills(d, hd) {
            return true;
        }
        if self.llm.busy() {
            self.llm.cancel();
            self.cancelled = true; // o que ainda chegar é descartado (mas fica na memória)
        }
        if self.sand.is_some() {
            self.close_sand(d, hd);
            return true;
        }
        if let Some(ch) = self.chart.as_mut() {
            ch.close();
            self.dirty = true;
            return true;
        }
        if self.cancelled {
            self.dirty = true;
            return true;
        }
        if !self.morph.active() {
            return false;
        }
        self.morph.to_cube();
        self.dirty = true;
        true
    }

    /// Envia a pergunta. O texto atual volta a ser cubo, que "pensa" e depois
    /// se desmancha na resposta. Vazia: mostra o "Hello world" (ou volta ao cubo).
    pub fn submit(&mut self, d: &Dims, hd: (usize, usize)) {
        let q = self.typing.take().unwrap_or_default();
        if self.sand.is_some() {
            self.close_sand(d, hd);
        } else if let Some(ch) = self.chart.as_mut() {
            ch.close();
        } else if self.morph.active() {
            self.morph.to_cube();
        } else if q.trim().is_empty() && self.close_skills(d, hd) {
        } else if q.trim().is_empty() {
            self.start_morph(d, hd, HELLO);
        }
        if crate::llm::wants_skills(&q) && !self.llm.busy() {
            self.show_skills(d, hd);
        } else if let Some(a) = crate::llm::gpu::command(&q).filter(|_| !self.llm.busy()) {
            self.llm.say(q, a); // a placa e o modo resfriamento: na hora, sem a LLM
        } else if !q.trim().is_empty() {
            self.llm.ask(q);
        }
        self.dirty = true;
    }

    /// A resposta chegou? Curta: assim que o cubo estiver inteiro, ele se
    /// desmancha nela. Longa: o cubo vira areia que escreve letra por letra.
    pub fn poll_llm(&mut self, d: &Dims, hd: (usize, usize)) {
        self.check_idle(d, hd);
        match self.llm.poll() {
            Poll::Idle => {}
            Poll::Grew => {
                let shrank = self.llm.text.len() < self.streamed;
                self.streamed = self.llm.text.len();
                if shrank {
                    // o texto era o prefácio de uma ferramenta e saiu da tela: a areia que tinha
                    // começado volta a ser cubo (senão fica parada, e a forma do trabalho não aparece)
                    self.long_reply = false;
                    self.close_sand(d, hd);
                } else if !self.llm.task() {
                    // numa tarefa, só no fim se sabe o que é resposta (antes, é prefácio de ferramenta)
                    let t = &self.llm.text;
                    self.long_reply |= !self.cancelled && !is_short(t) && !chart::looks_like(t);
                }
            }
            Poll::Done(result) => {
                self.streamed = 0;
                self.last_input = Instant::now(); // o tempo de ociosidade conta do fim
                let data = result.as_deref().ok().and_then(chart::parse);
                let long = self.long_reply || result.as_ref().is_ok_and(|t| !is_short(t));
                match std::mem::take(&mut self.cancelled) {
                    true => {}
                    false if data.is_some() => self.chart_data = data,
                    false if long => self.long_reply = true,
                    false => self.answer = Some(result.unwrap_or_else(|e| e)),
                }
            }
        }
        if self.long_reply && self.sand.is_none() && !self.morph.active() && self.stage >= 3 {
            let grid = self.grid(d, hd, true);
            let res = self.screen(d, grid);
            self.sand = Some(Sand::new(grid, res, self.scheme));
        }
        let grid = self.grid(d, hd, true);
        if let Some(s) = self.sand.as_mut() {
            if s.grid != grid {
                *s = s.rebuild(grid, &self.llm.text); // trocou a etapa ou o tamanho da janela
            }
            s.update(&self.llm.text, !self.llm.busy());
        }
        self.chart_morph(d, hd);
        if !self.morph.active() && self.sand.is_none() && self.chart.is_none() {
            if let Some(text) = self.answer.take() {
                self.start_morph(d, hd, &text);
            }
        }
        self.activity(d, hd);
    }

    /// Grade de amostragem: pixels reais na etapa 8, meio-blocos na 7, braille
    /// nas outras. `sand`: um pixel da fonte por grão (letras pequenas, muitas).
    pub(crate) fn grid(&self, d: &Dims, hd: (usize, usize), sand: bool) -> (usize, usize, usize) {
        match self.stage {
            8 if self.gfx => (hd.0, hd.1, if sand { 3 } else { HD_STEP }),
            7 | 8 if sand => (d.pw, d.ph, 1),
            _ => (d.bw, d.bh, if sand { 1 } else { STEP }),
        }
    }

    pub(super) fn proj(&self, (gw, gh, _): (usize, usize, usize)) -> Proj {
        // mesma escala do desenho do cubo, para os grãos saírem do lugar certo
        Proj::new(gw.min(gh) as f64 * 0.2 * self.zoom, gw, gh)
    }

    /// Desmancha o cubo em `text`. `hd`: tamanho da imagem da etapa 8
    /// (lá a amostragem é em pixels reais).
    fn start_morph(&mut self, d: &Dims, hd: (usize, usize), text: &str) {
        if self.stage < 3 || self.morph.active() {
            return;
        }
        let grid = self.grid(d, hd, false);
        let from = self.screen(d, grid);
        self.morph = Morph::start(&from, d, grid, self.scheme, text);
        self.last_input = Instant::now(); // o texto fica IDLE_SECS inteiros na tela
        self.pend = [0.0; 3];
        self.vel = [0.0; 2];
        self.dirty = true;
    }

    /// Fecha o texto longo: os grãos na tela voltam a montar o cubo.
    fn close_sand(&mut self, d: &Dims, hd: (usize, usize)) {
        self.long_reply = false;
        let Some(sand) = self.sand.take() else { return };
        let grid = self.grid(d, hd, false);
        if self.stage >= 3 {
            let sc = Scene::new(&self.m, self.bevel_size());
            self.morph = Morph::gather(&sc, self.proj(grid), grid, self.scheme, &sand.dots);
        }
        self.dirty = true;
    }

    /// Rola o texto longo; devolve false se não há texto aberto.
    pub fn scroll(&mut self, delta: isize) -> bool {
        // no mapa de skills, cada clique da rodinha (±3) anda uma linha só
        let rows = if delta.abs() == 3 { delta.signum() } else { delta.clamp(-1_000, 1_000) };
        if self.act.as_mut().is_some_and(|a| a.scroll_by(rows as f64)) {
            self.dirty = true;
            return true;
        }
        let Some(s) = self.sand.as_mut() else { return false };
        s.scroll_by(delta);
        self.dirty = true;
        true
    }

    /// Arraste com o botão do meio (ou o esquerdo) no mapa de skills; `false` se não é o mapa.
    pub fn pan(&mut self, cells: i32, d: &Dims, hd: (usize, usize)) -> bool {
        if !self.act.as_ref().is_some_and(|a| a.kind == crate::morph::shapes::Kind::Skills) {
            return false;
        }
        let grid = self.grid(d, hd, false);
        if let Some(a) = self.act.as_mut() {
            a.pan(cells as f64, d.hi, grid);
        }
        self.dirty = true;
        true
    }

    pub fn page(&self) -> isize {
        if self.act.as_ref().is_some_and(|a| a.kind == crate::morph::shapes::Kind::Skills) {
            return 12; // linhas de ramo por página do mapa de skills
        }
        self.sand.as_ref().map_or(1, Sand::page) // linhas por página do texto longo
    }


    /// Gráfico ↔ cubo, sempre por partículas. Ida: o cubo explode e as partículas
    /// pousam no gráfico com as barras baixinhas (depois elas crescem). Volta:
    /// com as barras encolhidas, o gráfico vira partículas que remontam o cubo.
    fn chart_morph(&mut self, d: &Dims, hd: (usize, usize)) {
        if self.morph.active() || self.sand.is_some() || self.stage < 3 {
            return;
        }
        let grid = self.grid(d, hd, false);
        let (pr, bevel) = (self.proj(grid), self.bevel_size());
        let cube = |m| sample_cube(&Scene::new(m, bevel), pr, grid, self.scheme);
        if self.chart.as_ref().is_some_and(Chart::folded) {
            let ch = self.chart.take().expect("checado acima");
            let shape = sample_cube(&ch.scene(&self.m, bevel), pr, grid, self.scheme);
            self.m = ch.from; // o cubo volta na pose de antes
            self.morph = Morph::between(&cube(&self.m), &shape, grid, false);
            self.dirty = true;
        } else if self.chart.is_none() {
            let Some(data) = self.chart_data.take() else { return };
            let ch = Chart::new(data, self.m);
            let view = chart::view();
            let shape = sample_cube(&ch.scene(&view, bevel), pr, grid, self.scheme);
            let from = self.screen(d, grid); // o cubo, ou a forma do que ele fazia
            self.morph = Morph::between(&from, &shape, grid, true);
            self.chart = Some(ch);
            self.m = view; // daqui em diante `m` é a pose do gráfico (o mouse gira)
            self.pend = [0.0; 3];
            self.vel = [0.0; 2];
            self.last_input = Instant::now();
            self.dirty = true;
        }
    }
}
