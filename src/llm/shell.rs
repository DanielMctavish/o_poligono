//! Ferramenta `terminal`: o Polígono roda comandos no shell do sistema e lê
//! a saída (stdout, stderr e o código de saída).
//!
//! Segurança: por padrão cada comando espera o usuário aprovar (Enter
//! executa, Esc recusa; no `--pergunta`, s/N no stdin). `O_POLIGONO_TERMINAL`:
//! `ask` (padrão na tela), `auto` (sem perguntar), `off` (sem a ferramenta).
//! No `--pergunta` ela só existe se a variável for definida.
//!
//! Cada comando roda em `$SHELL -c` (zsh no macOS, bash no Linux, em geral), sem stdin, sem cor e sem
//! paginador, com tempo limite; `cd` vale para os comandos seguintes.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use super::{note, Slot};

/// Tempo máximo de um comando.
const TIMEOUT: Duration = Duration::from_secs(180); // npm install pode demorar
/// Letras da saída devolvidas ao modelo: o começo e o fim, se for longa.
const HEAD: usize = 3000;
const TAIL: usize = 2500;
/// Marca que separa a saída da pasta final (para o `cd` persistir).
const MARK: &str = "__POLIGONO_PWD__";

/// Ligado pelo `--pergunta`: lá a ferramenta só existe com a variável definida.
pub static IN_CLI: AtomicBool = AtomicBool::new(false);
/// A pasta atual da "sessão" de terminal do Polígono.
static CWD: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Off,
    Ask,
    Auto,
}

pub fn mode() -> Mode {
    match std::env::var("O_POLIGONO_TERMINAL").as_deref() {
        Ok("off") => Mode::Off,
        Ok("auto") => Mode::Auto,
        Ok(_) => Mode::Ask,
        Err(_) if IN_CLI.load(Ordering::Relaxed) => Mode::Off,
        Err(_) => Mode::Ask,
    }
}

/// Executa `cmd` (depois da aprovação) e devolve o relatório para o modelo.
pub fn run(cmd: &str, slot: &Slot) -> String {
    if cmd.trim().is_empty() {
        return "Comando vazio.".into();
    }
    if let Some(why) = super::scope::misfit(cmd, &cwd()) {
        note(slot, format!("não executou (stack errada): {cmd}"));
        return why;
    }
    if let Some(p) = server(cmd) {
        note(slot, format!("não executou (servidor): {cmd}"));
        return format!(
            "NÃO EXECUTADO: `{p}` inicia um servidor ou programa que fica rodando, e o terminal espera cada \
             comando terminar. Faça a instalação (ex.: npm install) aqui no terminal, separada, e depois \
             chame iniciar_servidor só com `{p}` e a pasta do projeto: ela o deixa rodando em segundo plano \
             e devolve a URL."
        );
    }
    if let Some(why) = harmful(cmd) {
        note(slot, format!("não executou: {cmd}"));
        return format!("NÃO EXECUTADO: {why}");
    }
    if mode() == Mode::Ask && !approved(&format!("executar no terminal:  {cmd}"), slot) {
        note(slot, format!("recusado: {cmd}"));
        return format!("O usuário RECUSOU executar `{cmd}`. Não tente de novo; explique ou pergunte o que ele prefere.");
    }
    note(slot, format!("executando: {cmd}"));
    exec(cmd, slot)
}

/// Comandos que destroem o que existe: recusados sempre (para apagar há a ferramenta apagar, que usa a Lixeira).
fn harmful(cmd: &str) -> Option<&'static str> {
    let words: Vec<&str> = cmd.split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|').filter(|w| !w.is_empty()).collect();
    let rm = words.windows(2).any(|w| w[0] == "rm" && w[1].starts_with('-') && w[1].contains(['r', 'R']));
    if rm {
        return Some("rm -r apaga sem volta. Num projeto existente não apague nem recrie nada: mude só o necessário com \
                     editar_arquivo. Se o usuário pediu para apagar, use a ferramenta apagar (vai para a Lixeira).");
    }
    words.contains(&"create-react-app").then_some(
        "create-react-app é obsoleto. Projeto existente: não recrie, edite os arquivos. Projeto novo: \
         npm create vite@latest nome -- --template react, numa pasta que ainda não existe.")
}

/// Comandos que sobem servidores ou ficam observando arquivos (nunca terminam).
const SERVERS: &[&str] = &[
    "npm start", "npm run dev", "npm run start", "npm run serve", "npm run watch", "yarn start", "yarn dev",
    "pnpm start", "pnpm dev", "bun run dev", "bun dev", "nodemon", "http.server", "flask run", "uvicorn",
    "gunicorn", "rails s", "rails server", "php -S", "live-server", "next dev", "vite", "ng serve",
    "manage.py runserver", "cargo watch", "docker compose up", "docker-compose up", "tail -f", "top", "htop",
];

/// O trecho do comando que sobe um servidor, se houver (e não estiver em segundo plano com &).
fn server(cmd: &str) -> Option<&'static str> {
    let c = cmd.trim();
    if c.ends_with('&') || c.contains("nohup") {
        return None;
    }
    let words: Vec<&str> = c.split(|ch: char| ch.is_whitespace() || ch == ';' || ch == '&' || ch == '|').filter(|w| !w.is_empty()).collect();
    let flat = words.join(" ");
    SERVERS.iter().find(|s| {
        let s = **s;
        flat == s || flat.starts_with(&format!("{s} ")) || flat.contains(&format!(" {s} ")) || flat.ends_with(&format!(" {s}"))
    }).copied()
}

/// `gone` foi apagada: se o terminal estava dentro dela, sobe para a pasta de cima.
pub fn leave(gone: &std::path::Path) {
    let mut c = CWD.lock().unwrap_or_else(|e| e.into_inner());
    if c.as_ref().is_some_and(|p| p.starts_with(gone)) {
        *c = gone.parent().map(std::path::Path::to_path_buf);
    }
}

/// A pasta atual da sessão de terminal (onde caminhos relativos caem).
pub fn cwd() -> PathBuf {
    let mut c = CWD.lock().unwrap_or_else(|e| e.into_inner());
    // começa no HOME, nunca na pasta de onde o programa foi aberto (o repositório do Polígono)
    c.get_or_insert_with(|| std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)).clone()
}

/// Pede a aprovação de `what` e espera a resposta (ou o cancelamento da
/// pergunta). Se o usuário já aprovou tudo nesta resposta, passa direto.
pub fn approved(what: &str, slot: &Slot) -> bool {
    {
        let Ok(mut s) = slot.lock() else { return false };
        if s.trust {
            return true;
        }
        s.ask = Some(what.to_string());
        s.answer = None;
        let at = s.at;
        if let Some(c) = s.console.as_mut() {
            // o painel diz que é a vez do usuário (não que está trabalhando)
            c.waiting = true;
            if c.tall {
                c.title = format!("passo {} de {} · esperando você aprovar", at.0, at.1);
            }
        }
    }
    loop {
        thread::sleep(Duration::from_millis(40));
        let Ok(mut s) = slot.lock() else { return false };
        if s.cancel {
            s.ask = None;
            return false;
        }
        if let Some(yes) = s.answer.take() {
            s.ask = None;
            if let Some(c) = s.console.as_mut() {
                c.waiting = false;
                c.step = if yes { "aprovado".into() } else { "recusado".into() };
            }
            return yes;
        }
    }
}

/// Instalações e builds rodam num pseudo-terminal (`script`): assim npm, yarn,
/// pip, cargo e git desenham o progresso, que o painel mostra. O resto não:
/// num terminal, `npm create` e afins fazem perguntas e ficariam esperando.
fn wants_pty(cmd: &str) -> bool {
    let w: Vec<&str> = cmd.split(|c: char| c.is_whitespace() || ";&|".contains(c)).filter(|x| !x.is_empty()).collect();
    let pair = |a: &[&str], b: &[&str]| w.windows(2).any(|p| a.contains(&p[0]) && b.contains(&p[1]));
    pair(&["npm", "pnpm", "bun"], &["install", "i", "ci", "add", "update"])
        || pair(&["yarn"], &["install", "add"]) || w.last() == Some(&"yarn")
        || pair(&["pip", "pip3"], &["install"]) || pair(&["cargo"], &["build", "install", "fetch"])
        || pair(&["git"], &["clone", "pull", "fetch"]) || pair(&["brew"], &["install", "upgrade"])
}

fn exec(cmd: &str, slot: &Slot) -> String {
    let cwd = cwd();
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let script = format!("{cmd}\n__s=$?\nprintf '\\n{MARK}%s' \"$(pwd)\"\nexit $__s");
    let pty = wants_pty(cmd);
    let title = format!("{} $ {cmd}", super::files::pretty(&cwd));
    if let Ok(mut s) = slot.lock() {
        let what = format!("rodando no terminal · {}", super::files::pretty(&cwd));
        super::work::command(&mut s, title, cmd, &what);
    }
    let mut command = if pty {
        super::os::pty(&shell, &script)
    } else {
        let mut c = Command::new(&shell);
        c.arg("-c").arg(&script).env("TERM", "dumb");
        c
    };
    command
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_COLOR", "1")
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat");
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return format!("Não consegui iniciar o shell {shell}: {e}"),
    };
    // lê aos poucos: cada pedaço vai para o painel (ao vivo) e para o relatório do modelo
    let reader = |r: Option<Box<dyn Read + Send>>, k: usize, slot: Slot| {
        thread::spawn(move || {
            let (mut buf, mut chunk, mut shown) = (Vec::new(), [0u8; 4096], 0);
            let Some(mut r) = r else { return String::new() };
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if buf.len() < 4_000_000 {
                    buf.extend_from_slice(&chunk[..n]);
                }
                // só o que já é UTF-8 completo (uma letra pode vir partida entre dois pedaços)
                let ok = match std::str::from_utf8(&buf[shown..]) {
                    Ok(s) => s.len(),
                    Err(e) => e.valid_up_to(),
                };
                if let (Ok(text), Ok(mut s)) = (std::str::from_utf8(&buf[shown..shown + ok]), slot.lock()) {
                    if let Some(c) = s.console.as_mut() {
                        c.feed(k, text);
                    }
                }
                shown += ok;
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = reader(child.stdout.take().map(|r| Box::new(r) as Box<dyn Read + Send>), 0, slot.clone());
    let err = reader(child.stderr.take().map(|r| Box::new(r) as Box<dyn Read + Send>), 1, slot.clone());
    let start = Instant::now();
    let mut why = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        let cancelled = slot.lock().map_or(true, |s| s.cancel);
        if cancelled || start.elapsed() > TIMEOUT {
            why = Some(if cancelled {
                "o comando foi interrompido pelo usuário e ENCERRADO"
            } else {
                "o comando passou do limite de 3 min e foi ENCERRADO: ele NÃO está mais rodando. Programas que não \
                 terminam (servidores, watch) vão pela ferramenta iniciar_servidor"
            });
            // o grupo inteiro: o shell e o que ele iniciou
            let _ = Command::new("kill").args(["-9", &format!("-{}", child.id())]).status();
            let _ = child.kill();
            break child.wait().ok();
        }
        thread::sleep(Duration::from_millis(30));
    };
    let mut stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if let Some(i) = stdout.rfind(MARK) {
        let dir = stdout[i + MARK.len()..].trim().to_string();
        stdout.truncate(i);
        if !dir.is_empty() {
            *CWD.lock().unwrap_or_else(|e| e.into_inner()) = Some(PathBuf::from(dir));
        }
    }
    let exit = status.and_then(|s| s.code());
    if let Ok(mut s) = slot.lock() {
        if let Some(c) = s.console.as_mut() {
            c.finish(if why.is_some() { None } else { exit });
        }
    }
    let stdout = super::console::settle(&stdout); // barras de progresso: só o estado final
    let code = exit.map_or("?".to_string(), |c| c.to_string());
    let mut rep = format!("COMANDO: {cmd}\nPASTA: {}\n", cwd.display());
    if let Some(w) = why {
        rep.push_str(&format!("ATENÇÃO: {w}.\n"));
    }
    rep.push_str(&format!("CÓDIGO DE SAÍDA: {code}\n"));
    for (name, text) in [("SAÍDA", stdout), ("ERROS (stderr)", stderr)] {
        let text = clip(&strip_ansi(text.trim_end()));
        if !text.is_empty() {
            rep.push_str(&format!("{name}:\n{text}\n"));
        }
    }
    if !rep.contains("SAÍDA:") && !rep.contains("ERROS") {
        rep.push_str("(sem saída)\n");
    }
    rep
}

/// Começo e fim de uma saída longa, com o tamanho do que foi cortado.
fn clip(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= HEAD + TAIL {
        return text.to_string();
    }
    let head: String = chars[..HEAD].iter().collect();
    let tail: String = chars[chars.len() - TAIL..].iter().collect();
    format!("{head}\n[... {} letras cortadas ...]\n{tail}", chars.len() - HEAD - TAIL)
}

/// Remove sequências de cor/cursor (ESC [ ... letra) que alguns programas mandam mesmo assim.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() || d == '~' {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' || (c.is_control() && c != '\n' && c != '\t') {
            continue;
        }
        out.push(c);
    }
    out
}
