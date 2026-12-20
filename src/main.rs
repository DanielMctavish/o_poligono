//! O Polígono — o cubo em etapas, no terminal. Uso: `./poligono [etapa]`.
//! Etapas: 1 vértices · 2 arestas · 3–5 pontos com luz · 6 faces · 7 bordas suaves · 8 alta
//! definição (Ghostty/Kitty). Abre na 8: as partículas montam o cubo enquanto a LLM carrega
//! (o Enter espera), e formado ele gira sozinho. Teclas: 1–8 etapa · espaço pausa · c cor
//! · b chanfro · +/- zoom · m threads · q sai · mouse gira/zoom · Enter (3+): pergunte à LLM.

mod canvas;
mod chart;
mod config;
mod font;
mod geometry;
mod gfx;
mod input;
mod light;
mod llm;
mod math;
mod mesh;
mod morph;
mod sand;
mod render;
mod state;
mod term;

use std::io::{self, Write};
use std::time::{Duration, Instant};

use crossterm::event;
use rayon::{ThreadPool, ThreadPoolBuilder};

use canvas::{Buffers, Dims};
use config::{DEFAULT_STAGE, FPS, STAGES};
use input::Flow;
use state::State;

/// Pool de threads; `0` = uma por núcleo.
fn pool(threads: usize) -> io::Result<ThreadPool> {
    ThreadPoolBuilder::new().num_threads(threads).build().map_err(io::Error::other)
}

fn run(stage: usize) -> io::Result<()> {
    let (multi, single) = (pool(0)?, pool(1)?);
    let threads = multi.current_num_threads();

    let mut buf = Buffers::new(Dims::query()?);
    let mut st = State::new(stage);
    let mut frame = String::new();
    let mut out = io::stdout();
    let period = Duration::from_millis(1000 / FPS);
    loop {
        let deadline = Instant::now() + period;
        input::tick(&mut st, &buf);

        if st.dirty {
            if buf.d.ok() {
                let pool = if st.parallel { &multi } else { &single };
                let t0 = Instant::now();
                pool.install(|| render::render(&st, &mut buf));
                st.record_ms(t0.elapsed().as_secs_f64() * 1000.0);
                term::compose(&st, &buf, threads, &mut frame);
            } else {
                term::too_small(&buf.d, st.clear, &mut frame);
            }
            out.write_all(frame.as_bytes())?;
            out.flush()?;
            st.dirty = false;
            st.clear = false;
        }

        // espera o próximo quadro atendendo teclado e mouse; se o quadro
        // atrasou, ainda assim esvazia os eventos pendentes (poll com 0)
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if !event::poll(left)? {
                break;
            }
            if let Flow::Quit = input::handle(&mut st, &mut buf, event::read()?) {
                return Ok(());
            }
        }
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(flag) = args.first().filter(|a| ["--pergunta", "--consultar", "--buscar", "--abrir"].contains(&a.as_str())) {
        return llm::cli(flag, &args[1..].join(" ")); // sem tela: para testar e treinar
    }
    let stage = args.iter().find_map(|a| a.parse().ok().filter(|n| (1..=STAGES.len()).contains(n))).unwrap_or(DEFAULT_STAGE);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        term::restore_terminal();
        default_hook(info);
    }));

    let result = {
        let _guard = term::TermGuard::new()?;
        run(stage)
    };
    println!("Encerrado 👋");
    result
}
