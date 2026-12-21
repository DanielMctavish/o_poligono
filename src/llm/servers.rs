//! Servidores em segundo plano: o Polígono sobe o app que criou (npm run dev,
//! node index.js, flask run...), espera a porta responder e abre o endereço
//! no navegador do usuário para ele testar.
//!
//! Cada servidor roda no seu próprio grupo de processos, com a saída num log
//! (`llm/servidores/`). Ficam rodando enquanto o Polígono estiver aberto; ao
//! sair, ou com `parar_servidor`, são encerrados. Só os que ele mesmo iniciou.

use std::fs::File;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{note, shell, Slot};

/// Quanto esperar o servidor ficar pronto.
const READY: Duration = Duration::from_secs(40);

struct Server {
    cmd: String,
    child: Child,
    log: PathBuf,
}

static RUNNING: Mutex<Vec<Server>> = Mutex::new(Vec::new());

pub fn tools() -> Vec<Value> {
    let desk = super::os::desktop();
    let desk_s = desk.display();
    vec![
        json!({ "type": "function", "function": {
            "name": "iniciar_servidor",
            "description": "Inicia em segundo plano um servidor ou app que fica rodando (npm run dev, npm start, \
                node index.js, python app.py, flask run...), na pasta atual do terminal, espera ficar pronto e \
                devolve o endereço (URL) e o começo do log. Instale as dependências antes, com terminal.",
            "parameters": { "type": "object", "required": ["comando"],
                "properties": {
                    "comando": { "type": "string", "description": "ex.: npm run dev" },
                    "pasta": { "type": "string", "description": format!("pasta do projeto (opcional), ex.: {desk_s}/meu-app") } } } } }),
        json!({ "type": "function", "function": {
            "name": "abrir_no_navegador",
            "description": format!("Abre no navegador do próprio usuário, para ele ver e testar: um site estático (só \
                HTML/CSS/JS, sem package.json) pelo caminho do arquivo (ex.: {desk_s}/site/index.html, sem servidor), \
                ou o endereço de um app que iniciar_servidor confirmou estar RODANDO (ex.: http://localhost:5173)."),
            "parameters": { "type": "object", "required": ["url"],
                "properties": { "url": { "type": "string", "description": "caminho do .html, ou http://..." } } } } }),
        stop_tool(),
    ]
}

/// `parar_servidor`: oferecido sempre (com `servers_live`), não só nas tarefas.
pub fn stop_tool() -> Value {
    json!({ "type": "function", "function": {
            "name": "parar_servidor",
            "description": "Para um servidor. Com `porta`: encerra o programa que escuta nessa porta, qualquer que \
                seja (veja as portas com servers_live; o usuário aprova antes). Sem porta: para os servidores que você \
                iniciou (todos, ou só o do comando dado).",
            "parameters": { "type": "object",
                "properties": {
                    "porta": { "type": "integer", "description": "a porta do servidor a parar, ex.: 3000" },
                    "comando": { "type": "string", "description": "opcional, sem porta: qual dos seus parar" } } } } })
}

/// Atende as três ferramentas; `None` se `name` não é delas.
pub fn call(name: &str, v: &Value, slot: &Slot) -> Option<String> {
    let arg = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let ask = |what: String| shell::mode() != shell::Mode::Ask || shell::approved(&what, slot);
    Some(match name {
        "iniciar_servidor" => {
            let (mut cmd, dir) = (arg("comando"), arg("pasta"));
            let dir = if dir.is_empty() { shell::cwd() } else { super::files::resolve(&dir) };
            if cmd.is_empty() {
                return Some("Comando vazio.".into());
            }
            if let Some(why) = super::scope::misfit(&cmd, &dir) {
                note(slot, format!("não iniciou (stack errada): {cmd}"));
                return Some(why);
            }
            if !ask(format!("iniciar em segundo plano:  {cmd}  (em {})", super::files::pretty(&dir))) {
                note(slot, format!("recusado: {cmd}"));
                return Some(format!("O usuário RECUSOU iniciar `{cmd}`. Diga a ele o comando para rodar."));
            }
            // o código mudou depois que o servidor subiu: ele roda a versão antiga; reinicia na mesma porta
            let restarted = super::live::stale(&dir).and_then(|(port, pid)| {
                super::live::stop_ours(pid).then_some(port)
            });
            if let Some(port) = restarted {
                note(slot, format!("reiniciando: porta {port}"));
                if !cmd.contains("PORT=") {
                    cmd = format!("PORT={port} {cmd}");
                }
            }
            if let Some(port) = super::live::serving(&dir).filter(|_| restarted.is_none()) {
                // o servidor deste projeto já está no ar: outra cópia só bateria na mesma porta
                note(slot, format!("já rodando: porta {port}"));
                return Some(format!("JÁ ESTÁ RODANDO: o servidor deste projeto ({}) já está no ar em http://localhost:{port}. \
                    NÃO inicie outro nem mude a porta: siga com o pedido do usuário usando esse endereço.", super::files::pretty(&dir)));
            }
            note(slot, format!("servidor: {cmd}"));
            super::scope::touched(&dir);
            let first = start(&cmd, dir.clone(), slot);
            let first = match restarted {
                Some(port) => format!("REINICIADO: o código mudou depois que o servidor da porta {port} subiu (ele rodava a \
                    versão ANTIGA); parei essa versão e iniciei de novo com o código novo. Teste agora as rotas.\n{first}"),
                None => first,
            };
            // porta ocupada por outro programa: tenta uma vez numa porta livre (o código lê process.env.PORT)
            // (o Express 5 não lança EADDRINUSE: diz "rodando em :3000" e sai; a porta é de outro programa)
            let silent = || first.contains("O PROCESSO TERMINOU").then(|| find_url(&first)).flatten()
                .and_then(|u| u.split(':').nth(2).and_then(|p| p.split('/').next()?.parse::<u16>().ok()))
                .filter(|&p| answers(&format!("http://localhost:{p}")));
            match super::live::busy_port(&first).or_else(silent).filter(|&p| !cmd.contains("PORT=") && !super::live::taken_by_us(p)) {
                Some(busy) => {
                    let free = super::live::free_port(busy);
                    let again = format!("PORT={free} {cmd}");
                    let second = start(&again, dir, slot);
                    if second.contains("ESTADO: RODANDO") {
                        format!("A porta {busy} estava ocupada por outro programa (não mexi nele), então iniciei na porta {free} \
                            com `{again}`.\n{second}")
                    } else {
                        first
                    }
                }
                None => first,
            }
        }
        "abrir_no_navegador" => {
            let mut url = arg("url").trim().to_string();
            let web = url.starts_with("http://") || url.starts_with("https://");
            if !web {
                // um arquivo (site estático): abre direto, sem servidor; uma pasta abre o index.html dela
                let p = super::files::resolve(url.trim_start_matches("file://"));
                let p = if p.is_dir() { p.join("index.html") } else { p };
                if !p.is_file() {
                    return Some(format!("NÃO ABERTO: {} não existe. Dê o caminho de um arquivo .html que exista, ou um endereço http://.", super::files::pretty(&p)));
                }
                url = p.display().to_string();
            }
            let local = ["//localhost", "//127.0.0.1", "//0.0.0.0", "//[::1]"].iter().any(|h| url.contains(h));
            if web && local && !answers(&url) {
                note(slot, format!("nada responde em {url}"));
                return Some(format!("NÃO ABERTO: nada responde em {url} — NENHUM servidor está rodando nessa porta, então \
                    não diga que está rodando. Site estático (só HTML/CSS/JS, sem package.json)? Abra o arquivo direto: \
                    abrir_no_navegador com o caminho do index.html. Projeto com package.json? Inicie com iniciar_servidor e \
                    use a URL que ele devolver."));
            }
            if web && local {
                if let Some(code) = http_status(&url).filter(|c| *c == 404) {
                    note(slot, format!("{url} responde {code}"));
                    return Some(format!("NÃO ABERTO: {url} responde {code} (não há página nesse endereço; o usuário veria um erro). \
                        Abra um endereço que tenha página: o frontend (o index.html, pelo caminho do arquivo, ou a rota que o \
                        servidor usa para ele) ou uma rota da API que existe (ex.: /api/...)."));
                }
            }
            if !ask(format!("abrir no seu navegador:  {url}")) {
                note(slot, format!("recusado: {url}"));
                return Some(format!("O usuário RECUSOU abrir {url}."));
            }
            note(slot, format!("abrindo no seu navegador: {url}"));
            if shell::IN_CLI.load(std::sync::atomic::Ordering::Relaxed) {
                return Some(format!("Sem tela (--pergunta): não abri. Diga ao usuário para abrir {url}."));
            }
            match Command::new(super::os::opener()).arg(&url).status() {
                Ok(s) if s.success() => format!("Aberto no navegador do usuário: {url}. Diga a ele que já pode ver."),
                _ => format!("Não consegui abrir {url}; diga ao usuário para abrir o endereço."),
            }
        }
        "parar_servidor" => {
            let port = v["porta"].as_u64().or_else(|| arg("porta").parse().ok()).and_then(|p| u16::try_from(p).ok());
            if let Some(p) = port.filter(|&p| p > 0) {
                return Some(super::live::stop_port(p, slot));
            }
            note(slot, "parando servidor".into());
            stop(&arg("comando"))
        }
        _ => return None,
    })
}

fn start(cmd: &str, dir: PathBuf, slot: &Slot) -> String {
    let logs = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/llm/servidores"));
    let _ = std::fs::create_dir_all(&logs);
    let n = RUNNING.lock().map_or(0, |r| r.len());
    let log = logs.join(format!("servidor-{}-{n}.log", std::process::id()));
    let Ok((out, err)) = File::create(&log).and_then(|f| Ok((f.try_clone()?, f))) else {
        return format!("Não consegui criar o log em {}", log.display());
    };
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let mut command = Command::new(&shell);
    command
        .arg("-c")
        .arg(cmd)
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .env("BROWSER", "none"); // quem abre o navegador é o Polígono, com a aprovação do usuário
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return format!("Não consegui iniciar: {e}"),
    };
    let t0 = Instant::now();
    if let Ok(mut s) = slot.lock() {
        let title = format!("{} $ {cmd}  (servidor)", super::files::pretty(&dir));
        super::work::command(&mut s, title, cmd, &format!("iniciando o servidor · {}", super::files::pretty(&dir)));
    }
    let mut fed = 0; // o log vai para o painel aos poucos
    let (url, status) = loop {
        thread::sleep(Duration::from_millis(300));
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        if let (Some(new), Ok(mut s)) = (text.get(fed..), slot.lock()) {
            if let Some(c) = s.console.as_mut() {
                c.feed(0, new);
            }
            fed = text.len();
        }
        if let Ok(Some(st)) = child.try_wait() {
            break (None, format!("O PROCESSO TERMINOU (código {}) — o servidor NÃO está rodando. Leia o erro no log e corrija.", st.code().unwrap_or(-1)));
        }
        if let Some(url) = find_url(&text).filter(|u| answers(u)) {
            break (Some(url), "RODANDO em segundo plano.".to_string());
        }
        if slot.lock().map_or(true, |s| s.cancel) || t0.elapsed() > READY {
            let why = if t0.elapsed() > READY { "ainda rodando, mas não achei uma porta respondendo no log" } else { "interrompido" };
            break (None, format!("{why}."));
        }
    };
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    let alive = matches!(child.try_wait(), Ok(None));
    if let Ok(mut s) = slot.lock() {
        if let Some(c) = s.console.as_mut() {
            c.feed(0, text.get(fed..).unwrap_or(""));
            c.finish(if alive { Some(0) } else { child.try_wait().ok().flatten().and_then(|st| st.code()) });
            if let (true, Some(u)) = (alive, &url) {
                c.done = Some((format!("rodando em {u}"), Instant::now()));
            }
        }
    }
    if alive {
        if let Ok(mut r) = RUNNING.lock() {
            r.push(Server { cmd: cmd.to_string(), child, log: log.clone() });
        }
    }
    let mut rep = format!("COMANDO: {cmd}\nPASTA: {}\nESTADO: {status}\n", dir.display());
    if let Some(u) = &url {
        rep.push_str(&format!("URL: {u}\nUse abrir_no_navegador com essa URL para o usuário testar.\n"));
    }
    rep.push_str(&format!("LOG ({}; para ler mais: terminal com tail -n 40 nesse arquivo):\n{}\n", log.display(), tail(&text, 2500)));
    if alive {
        rep.push_str("Ele continua rodando enquanto o Polígono estiver aberto; parar_servidor encerra.\n");
    }
    rep.push_str(&super::live::busy_hint(&text));
    rep
}

/// Os pids dos servidores que o Polígono iniciou (o shell de cada um).
pub fn pids() -> Vec<u32> {
    RUNNING.lock().map(|r| r.iter().map(|s| s.child.id()).collect()).unwrap_or_default()
}

/// Encerra o servidor iniciado cujo pid está em `pids` (o grupo inteiro); `false` se não é nenhum deles.
pub fn stop_pids(pids: &[u32]) -> bool {
    let Some(cmd) = RUNNING.lock().ok().and_then(|r| r.iter().find(|s| pids.contains(&s.child.id())).map(|s| s.cmd.clone())) else {
        return false;
    };
    stop(&cmd);
    true
}

/// Encerra os servidores iniciados (o grupo inteiro de cada um).
pub fn stop(which: &str) -> String {
    let Ok(mut r) = RUNNING.lock() else { return "Nada a parar.".into() };
    let (go, keep): (Vec<Server>, Vec<Server>) = r.drain(..).partition(|s| which.is_empty() || s.cmd.contains(which));
    *r = keep;
    if go.is_empty() {
        return "Nenhum servidor seu rodando com esse comando.".into();
    }
    let mut names = Vec::new();
    for mut s in go {
        let pg = format!("-{}", s.child.id());
        let _ = Command::new("kill").args(["-TERM", &pg]).status();
        thread::sleep(Duration::from_millis(300));
        let _ = Command::new("kill").args(["-9", &pg]).stderr(Stdio::null()).status();
        let _ = s.child.wait();
        let _ = std::fs::remove_file(&s.log);
        names.push(s.cmd);
    }
    format!("Parado: {}", names.join(", "))
}

/// O primeiro endereço local que aparece no log (ou a porta citada).
fn find_url(log: &str) -> Option<String> {
    for word in log.split(|c: char| c.is_whitespace() || c == '\'' || c == '"' || c == '(' || c == ')') {
        let w = word.trim_end_matches(['.', ',', ';', '/']);
        for host in ["localhost", "127.0.0.1", "0.0.0.0", "[::]", "[::1]"] {
            if let Some(i) = w.find(&format!("{host}:")) {
                let port: String = w[i + host.len() + 1..].chars().take_while(char::is_ascii_digit).collect();
                if !port.is_empty() {
                    let path = if w.starts_with("http") { &w[i + host.len() + 1 + port.len()..] } else { "" };
                    return Some(format!("http://localhost:{port}{path}"));
                }
            }
        }
    }
    // "listening on port 3000", "porta 3000"
    let low = log.to_lowercase();
    for key in ["port ", "porta ", "port: "] {
        if let Some(i) = low.find(key) {
            let port: String = low[i + key.len()..].chars().take_while(char::is_ascii_digit).collect();
            if port.len() >= 2 {
                return Some(format!("http://localhost:{port}"));
            }
        }
    }
    None
}

/// O código HTTP de um GET no endereço (local), se responder.
fn http_status(url: &str) -> Option<u16> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).redirects(5).build();
    match agent.get(url).call() {
        Ok(r) => Some(r.status()),
        Err(ureq::Error::Status(code, _)) => Some(code),
        Err(_) => None,
    }
}

/// A porta do endereço aceita conexão?
fn answers(url: &str) -> bool {
    let port = match url.split(':').nth(2) {
        Some(p) => p.split('/').next().and_then(|p| p.parse::<u16>().ok()),
        None => Some(80), // http://localhost sem porta
    };
    port.is_some_and(|p| {
        ["127.0.0.1", "[::1]"].iter().any(|h| {
            format!("{h}:{p}").parse::<SocketAddr>().is_ok_and(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).is_ok())
        })
    })
}

fn tail(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let from = chars.len().saturating_sub(max);
    let s: String = chars[from..].iter().collect();
    if from > 0 { format!("[...]\n{s}") } else if s.trim().is_empty() { "(vazio)".into() } else { s }
}
