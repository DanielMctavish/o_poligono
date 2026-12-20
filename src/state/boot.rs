//! A abertura: enquanto a LLM carrega, partículas entram e montam o Polígono, mas
//! ele não se completa (e o Enter não abre pergunta) até o servidor responder.
//! Carregou: a montagem termina, o cubo sólido assume e começa a girar sozinho.
//!
//! Uma thread vigia o `/health` do llama-server (503 enquanto carrega). Sem LLM
//! nenhuma (nenhum servidor subindo, sem `llm/server.pid`), desiste em poucos
//! segundos; com servidor subindo, espera até `GIVE_UP`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::State;
use crate::canvas::Dims;
use crate::morph::Morph;

/// Quanto esperar um servidor que está subindo, no máximo.
const GIVE_UP: Duration = Duration::from_secs(180);
/// Sem servidor nenhum (porta fechada e sem `llm/server.pid`): desiste depois disto.
const NO_SERVER: Duration = Duration::from_secs(3);
/// Até onde a montagem vai enquanto espera (fração do caminho das partículas).
const HOLD_MAX: f64 = 0.9;

pub struct Boot {
    ready: Arc<AtomicBool>, // a LLM respondeu (ou desistimos de esperar: sem LLM, perguntar avisa "LLM desligada")
    started: Instant,
}

impl Boot {
    pub fn new() -> Self {
        let ready = Arc::new(AtomicBool::new(false));
        let r = ready.clone();
        thread::spawn(move || {
            let started = Instant::now();
            let addr = std::env::var("O_POLIGONO_LLM").unwrap_or_else(|_| "127.0.0.1:8080".into());
            let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(1)).build();
            let pid = concat!(env!("CARGO_MANIFEST_DIR"), "/llm/server.pid");
            loop {
                match agent.get(&format!("http://{addr}/health")).call() {
                    Ok(_) => break,
                    Err(ureq::Error::Status(..)) => {} // 503: o modelo ainda está carregando
                    Err(_) if started.elapsed() > NO_SERVER && !std::path::Path::new(pid).exists() => break,
                    Err(_) => {}
                }
                if started.elapsed() > GIVE_UP {
                    break;
                }
                thread::sleep(Duration::from_millis(300));
            }
            r.store(true, Ordering::Relaxed);
        });
        Boot { ready, started: Instant::now() }
    }

    fn ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }
}

impl State {
    /// Ainda na abertura (a LLM carregando)?
    pub fn booting(&self) -> bool {
        self.boot.is_some()
    }

    /// Segundos de espera da abertura, para a barra de status.
    pub fn boot_secs(&self) -> u64 {
        self.boot.as_ref().map_or(0, |b| b.started.elapsed().as_secs())
    }

    /// Um quadro da abertura: monta (ou remonta, se trocaram de etapa) as partículas,
    /// segura a montagem enquanto a LLM carrega e, carregada, deixa o cubo assumir.
    pub fn boot_step(&mut self, d: &Dims, hd: (usize, usize)) {
        let Some(boot) = &self.boot else { return };
        let ready = boot.ready();
        let t = boot.started.elapsed().as_secs_f64();
        if !ready && self.stage >= 3 && d.ok() && !self.morph.active() {
            // a abertura (ou uma etapa nova): as partículas entram e montam o cubo
            let grid = self.grid(d, hd, false);
            self.morph = Morph::assemble(&self.cube_pts(grid), grid);
            self.dirty = true;
        }
        if ready {
            if !self.morph.active() {
                // pronto: o cubo sólido já assumiu; agora gira sozinho
                self.boot = None;
                self.paused = false;
                self.dirty = true;
                return;
            }
            self.morph.set_hold(None); // termina a montagem
        } else {
            // a montagem avança devagar, sem chegar ao fim enquanto espera
            self.morph.set_hold(Some(HOLD_MAX * (1.0 - (-t / 4.0).exp())));
        }
    }
}
