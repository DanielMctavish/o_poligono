//! `o-poligono --pergunta "..."`: pergunta ao Polígono sem abrir a tela, pelo
//! mesmo caminho do app (instruções, skills/, web e modelo). A resposta sai no
//! stdout; os passos (lições consultadas, buscas, páginas) no stderr.
//! Usado para testar e treinar o Polígono. O terminal só entra aqui com
//! `O_POLIGONO_TERMINAL=ask` (pergunta s/N no stdin) ou `=auto`.

use std::io::{self, Write};
use std::time::Duration;

use super::{shell, Llm, Poll};

pub fn run(question: &str) -> io::Result<()> {
    shell::IN_CLI.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut llm = Llm::default();
    llm.ask(question.to_string());
    let (mut printed, mut noted) = (0, 0);
    let mut out = io::stdout();
    loop {
        let state = llm.poll();
        for n in &llm.notes[noted..] {
            eprintln!("[{n}]");
        }
        noted = llm.notes.len();
        if let Some(cmd) = llm.pending() {
            eprint!("[executar? {cmd}  (s/N)] ");
            let mut line = String::new();
            let yes = io::stdin().read_line(&mut line).is_ok() && matches!(line.trim(), "s" | "S" | "sim" | "y");
            llm.approve(yes);
        }
        // só linhas completas enquanto chega (a limpeza da última ainda pode mudar)
        let done = matches!(state, Poll::Done(_));
        let text = &llm.text;
        let upto = if done { text.len() } else { text.rfind('\n').map_or(0, |i| i + 1) };
        if upto > printed && text.is_char_boundary(printed) {
            out.write_all(text[printed..upto].as_bytes())?;
            out.flush()?;
            printed = upto;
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
