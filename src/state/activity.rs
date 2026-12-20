//! Enquanto ele trabalha, o cubo vira a forma do que está fazendo
//! (`morph/shapes.rs`) e troca de forma a cada passo. No fim, essa forma é
//! que se desmancha na resposta; sem resposta (Esc, erro), volta a ser cubo.

use super::State;
use crate::canvas::Dims;
use crate::geometry::Scene;
use crate::morph::shapes::{Activity, Kind, Pts};
use crate::morph::{sample_cube, Morph};

impl State {
    /// O que está na tela agora, em pontos: a forma da atividade (que sai de
    /// cena) ou o cubo. É daí que partem as partículas da resposta.
    pub(super) fn screen(&mut self, d: &Dims, grid: (usize, usize, usize)) -> Pts {
        match self.act.take() {
            Some(a) => a.sample(d, grid, self.zoom, self.scheme),
            None => self.cube_pts(grid),
        }
    }

    pub(super) fn cube_pts(&self, grid: (usize, usize, usize)) -> Pts {
        sample_cube(&Scene::new(&self.m, self.bevel_size()), self.proj(grid), grid, self.scheme)
    }

    /// "Me mostra suas skills": o que está na tela vira o fluxograma das skills.
    pub(super) fn show_skills(&mut self, d: &Dims, hd: (usize, usize)) {
        if self.stage < 3 {
            self.set_stage(3); // o mapa é feito de partículas
        }
        let grid = self.grid(d, hd, false);
        let from = self.screen(d, grid);
        let mut a = Activity::new(Kind::Skills);
        a.skills = crate::llm::skills();
        self.morph = Morph::between(&from, &a.sample(d, grid, self.zoom, self.scheme), grid, true);
        self.act = Some(a);
        self.pend = [0.0; 3];
        self.vel = [0.0; 2];
        self.dirty = true;
    }

    /// Fecha o mapa de skills: as partículas voltam a ser o cubo.
    pub(super) fn close_skills(&mut self, d: &Dims, hd: (usize, usize)) -> bool {
        if !self.act.as_ref().is_some_and(|a| a.kind == Kind::Skills) || self.morph.active() {
            return false;
        }
        let grid = self.grid(d, hd, false);
        let shape = self.screen(d, grid);
        self.morph = Morph::between(&self.cube_pts(grid), &shape, grid, false);
        self.dirty = true;
        true
    }

    /// Cubo → forma, forma → outra forma, ou forma → cubo, sempre por partículas.
    pub(super) fn activity(&mut self, d: &Dims, hd: (usize, usize)) {
        if self.stage < 3 {
            self.act = None;
            return;
        }
        let grid = self.grid(d, hd, false);
        if self.act.as_ref().is_some_and(|a| a.kind == Kind::Skills) && !self.llm.busy() {
            return; // o mapa fica até Esc, Enter vazio ou uma pergunta nova
        }
        let working = self.llm.busy() && !self.cancelled && !self.long_reply && self.sand.is_none() && self.chart.is_none();
        if !working {
            // ninguém vai usar a forma (resposta interrompida ou com erro): volta ao cubo
            let waiting = self.answer.is_some() || self.chart_data.is_some() || self.long_reply;
            if self.act.is_some() && !self.morph.active() && !waiting {
                let shape = self.screen(d, grid);
                self.morph = Morph::between(&self.cube_pts(grid), &shape, grid, false);
                self.dirty = true;
            }
            return;
        }
        let pending = self.llm.pending();
        let kind = Kind::of(&self.llm.notes, pending.as_deref());
        if kind == Kind::Cube {
            // o último servidor parou: o rack se desmancha direto no cubo, que segue girando
            if self.act.is_some() && !self.morph.active() {
                let shape = self.screen(d, grid);
                self.morph = Morph::between(&self.cube_pts(grid), &shape, grid, false);
                self.dirty = true;
            }
            return;
        }
        if self.act.is_none() && kind == Kind::Think && !self.llm.deep() {
            return; // pergunta simples: o cubo fica e vai direto para a resposta
        }
        let detail = pending.as_deref().map(crate::morph::shapes::detail).unwrap_or_default();
        if let Some(a) = self.act.as_mut() {
            a.sync(&self.llm.notes);
            if !detail.is_empty() {
                a.detail.clone_from(&detail); // ao sair do pedido, o texto antigo fica até a forma sumir
            }
        }
        if self.morph.active() {
            return; // espera o voo atual pousar antes de mudar de novo
        }
        let (zoom, scheme) = (self.zoom, self.scheme);
        match self.act.as_mut() {
            Some(a) if a.kind == kind => return,
            Some(a) => {
                let from = a.sample(d, grid, zoom, scheme);
                a.detail = detail;
                a.set_kind(kind);
                a.sync(&self.llm.notes);
                self.morph = Morph::between(&from, &a.sample(d, grid, zoom, scheme), grid, true);
            }
            None => {
                let mut a = Activity::new(kind);
                a.sync(&self.llm.notes);
                a.detail = detail;
                self.morph = Morph::between(&self.cube_pts(grid), &a.sample(d, grid, zoom, scheme), grid, true);
                self.act = Some(a);
                self.pend = [0.0; 3];
                self.vel = [0.0; 2];
            }
        }
        self.dirty = true;
    }
}
