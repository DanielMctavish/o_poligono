//! `o-poligono --pergunta "..."`: pergunta ao Polígono sem abrir a tela, pelo
//! mesmo caminho do app (instruções, skills/, web e modelo). A resposta sai no
//! stdout; os passos (lições consultadas, buscas, páginas) no stderr.
//! Usado para testar e treinar o Polígono. `--consultar "..."` mostra só as
//! lições que seriam escolhidas, sem chamar a LLM; `--buscar "consulta"` e
//! `--abrir "url"`, o que as ferramentas da web devolveriam. O terminal só entra aqui com
//! `O_POLIGONO_TERMINAL=ask` (pergunta s/N no stdin) ou `=auto`.

use std::io::{self, Write};
use std::time::Duration;

use super::{shell, Llm, Poll};

pub fn run(flag: &str, question: &str) -> io::Result<()> {
    if flag == "--buscar" || flag == "--abrir" {
        // só a web, sem a LLM: o texto exato que o modelo receberia
        println!("{}", super::web::tool_only(flag, question));
        super::browser::shutdown();
        return Ok(());
    }
    if flag == "--consultar" {
        // só a busca de lições, sem a LLM: para ajustar títulos de skills/
        let scope = super::scope::of(question, &[]);
        println!("[modo: {}; assuntos: {:?}]", if scope.task { "tarefa" } else { "pergunta" }, scope.domains);
        let (material, mut sources) = super::knowledge::consult(question, &scope);
        sources.extend(super::brief::of(question, &[], scope.project.as_deref()).1);
        for s in &sources {
            println!("[consultou: {s}]");
        }
        println!("({} letras de material)", material.len());
        return Ok(());
    }
    shell::IN_CLI.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut llm = Llm::default();
    llm.ask(question.to_string());
    let (mut printed, mut noted) = (0, 0);
    let mut shown = String::new(); // o que já saiu no stdout
    let mut out = io::stdout();
    loop {
        let state = llm.poll();
        for n in &llm.notes[noted..] {
            eprintln!("[{n}]");
        }
        noted = llm.notes.len();
        if let Some(cmd) = llm.pending() {
            eprint!("[{cmd}?  (s = sim, t = todos, N = não)] ");
            let mut line = String::new();
            let _ = io::stdin().read_line(&mut line);
            match line.trim() {
                "t" | "T" | "todos" => llm.approve_all(),
                "s" | "S" | "sim" | "y" => llm.approve(true),
                _ => llm.approve(false),
            }
        }
        // só linhas completas enquanto chega (a limpeza da última ainda pode mudar)
        let done = matches!(state, Poll::Done(_));
        let text = &llm.text;
        if !text.starts_with(&shown) {
            // o texto mudou por baixo (a chamada de ferramenta saiu, ou foi pedido de novo): recomeça
            out.write_all(b"\n")?;
            (printed, shown) = (0, String::new());
        }
        let upto = if done { text.len() } else { text.rfind('\n').map_or(0, |i| i + 1) };
        if upto > printed && text.is_char_boundary(printed) {
            out.write_all(text[printed..upto].as_bytes())?;
            out.flush()?;
            printed = upto;
            shown = text[..upto].to_string();
        }
        match state {
            Poll::Done(Err(e)) => {
                eprintln!("[erro: {e}]");
                std::process::exit(1);
            }
            Poll::Done(Ok(_)) => break,
            _ => std::thread::sleep(Duration::from_millis(30)),
        }
    }
    writeln!(out)
}
