//! O navegador do Polígono: um Chrome (ou Brave) de verdade, controlado pelo
//! Chrome DevTools Protocol (o mesmo do Puppeteer). Roda escondido (headless);
//! a janela só aparece quando o usuário pede (`mostrar_navegador`) ou com
//! `O_POLIGONO_NAVEGADOR_VISIVEL=1`. Ao sair do Polígono, ele fecha junto.
//! Ele carrega páginas com JavaScript, pesquisa no Google como uma pessoa,
//! clica e digita.
//!
//! - Perfil próprio (`llm/navegador`), separado do navegador do usuário: não
//!   está logado em nada dele.
//! - Clicar e digitar pedem aprovação, como o terminal.
//! - Se o Google pedir a verificação de "não sou um robô", o Polígono para e
//!   avisa: quem resolve é o usuário, com a janela visível. Nada aqui tenta
//!   evitar isso nem esconder que o navegador é automatizado.
//!
//! `O_POLIGONO_NAVEGADOR`: `on`/`off` (padrão: ligado na tela se houver
//! Chrome; no `--pergunta`, só com `on`). `O_POLIGONO_CHROME`: o executável.

use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

mod scripts;

use scripts::{encode, CLICK_JS, FOCUS_JS, GOOGLE_JS};

use super::shell;

const PORT: u16 = 9223;
const BROWSERS: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];

struct Cdp {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    id: u64,
}

static TAB: Mutex<Option<Cdp>> = Mutex::new(None);
/// O navegador foi aberto por nós (então fechamos ao sair).
static LAUNCHED: AtomicBool = AtomicBool::new(false);
/// Janela visível (`None` = ainda não decidido: vale a variável de ambiente).
static VISIBLE: Mutex<Option<bool>> = Mutex::new(None);

fn visible() -> bool {
    *VISIBLE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| std::env::var("O_POLIGONO_NAVEGADOR_VISIVEL").is_ok_and(|v| v == "1"))
}

fn binary() -> Option<String> {
    std::env::var("O_POLIGONO_CHROME").ok().or_else(|| BROWSERS.iter().find(|b| Path::new(b).exists()).map(|b| b.to_string()))
}

pub fn enabled() -> bool {
    match std::env::var("O_POLIGONO_NAVEGADOR").as_deref() {
        Ok("off") => false,
        Ok("on") => binary().is_some(),
        _ => !shell::IN_CLI.load(Ordering::Relaxed) && binary().is_some(),
    }
}

fn http(path: &str) -> Result<Value, String> {
    let r = ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build().get(&format!("http://127.0.0.1:{PORT}{path}")).call();
    let r = match r {
        Err(ureq::Error::Status(405, _)) => ureq::put(&format!("http://127.0.0.1:{PORT}{path}")).call(),
        r => r,
    };
    let text = r.map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Abre o navegador (se ainda não estiver aberto) e conecta numa aba.
fn connect() -> Result<Cdp, String> {
    if http("/json/version").is_err() {
        let bin = binary().ok_or("nenhum Chrome/Brave instalado")?;
        let profile = concat!(env!("CARGO_MANIFEST_DIR"), "/llm/navegador");
        let mut args = vec![
            format!("--remote-debugging-port={PORT}"),
            format!("--user-data-dir={profile}"),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--window-size=1200,900".into(),
        ];
        if !visible() {
            args.push("--headless=new".into()); // por trás do palco
        }
        args.push("about:blank".into());
        LAUNCHED.store(true, Ordering::Relaxed);
        Command::new(bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("não consegui abrir o navegador: {e}"))?;
        let start = Instant::now();
        while http("/json/version").is_err() {
            if start.elapsed() > Duration::from_secs(15) {
                return Err("o navegador não respondeu".into());
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
    let list = http("/json/list")?;
    let page = list.as_array().and_then(|a| a.iter().find(|t| t["type"] == "page").cloned());
    let page = match page {
        Some(p) => p,
        None => http("/json/new?about:blank")?,
    };
    let url = page["webSocketDebuggerUrl"].as_str().ok_or("aba sem endereço de controle")?;
    let (mut ws, _) = tungstenite::connect(url).map_err(|e| format!("controle do navegador: {e}"))?;
    if let MaybeTlsStream::Plain(s) = ws.get_mut() {
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    }
    Ok(Cdp { ws, id: 0 })
}

impl Cdp {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let id = self.id;
        let msg = json!({ "id": id, "method": method, "params": params }).to_string();
        self.ws.send(Message::text(msg)).map_err(|e| e.to_string())?;
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(25) {
                return Err(format!("{method}: o navegador demorou demais"));
            }
            match self.ws.read() {
                Ok(Message::Text(t)) => {
                    let v: Value = serde_json::from_str(t.as_str()).unwrap_or(Value::Null);
                    if v["id"].as_u64() == Some(id) {
                        if let Some(e) = v.get("error") {
                            return Err(format!("{method}: {}", e["message"].as_str().unwrap_or("erro")));
                        }
                        return Ok(v["result"].clone());
                    }
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    fn eval(&mut self, js: &str) -> Result<Value, String> {
        let r = self.call("Runtime.evaluate", json!({ "expression": js, "returnByValue": true, "awaitPromise": true }))?;
        if let Some(ex) = r.get("exceptionDetails") {
            return Err(format!("erro no script da página: {}", ex["text"].as_str().unwrap_or("?")));
        }
        Ok(r["result"]["value"].clone())
    }

    /// Espera a página terminar de carregar (e um respiro para o JavaScript).
    fn settle(&mut self) {
        let start = Instant::now();
        thread::sleep(Duration::from_millis(400));
        while start.elapsed() < Duration::from_secs(15) {
            if self.eval("document.readyState").ok().as_ref().and_then(Value::as_str) == Some("complete") {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        thread::sleep(Duration::from_millis(700));
    }

    fn here(&mut self) -> String {
        let v = self.eval("JSON.stringify([document.title, location.href])").unwrap_or(Value::Null);
        let pair: Vec<String> = serde_json::from_str(v.as_str().unwrap_or("[]")).unwrap_or_default();
        format!("{} — {}", pair.first().map_or("", |s| s.as_str()), pair.get(1).map_or("", |s| s.as_str()))
    }
}

/// Fecha o navegador inteiro (pela conexão de controle do próprio navegador).
fn close_browser() {
    *TAB.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let Some(url) = http("/json/version").ok().and_then(|v| v["webSocketDebuggerUrl"].as_str().map(str::to_string)) else { return };
    if let Ok((mut ws, _)) = tungstenite::connect(url.as_str()) {
        let _ = ws.send(Message::text(json!({ "id": 1, "method": "Browser.close" }).to_string()));
        let _ = ws.read();
    }
    let start = Instant::now();
    while http("/json/version").is_ok() && start.elapsed() < Duration::from_secs(5) {
        thread::sleep(Duration::from_millis(150));
    }
}

/// Ao sair do Polígono: fecha o navegador se fomos nós que abrimos.
pub fn shutdown() {
    if LAUNCHED.swap(false, Ordering::Relaxed) {
        close_browser();
    }
}

/// Mostra ou esconde a janela: reabre o navegador no outro modo (mesmo perfil,
/// então cookies e verificações resolvidas continuam) na mesma página.
pub fn show(on: bool) -> Result<String, String> {
    let running = http("/json/version").is_ok();
    if running && visible() == on {
        return Ok(if on { "A janela do navegador já está visível." } else { "O navegador já está escondido." }.into());
    }
    let page = if running { with_tab(|c| Ok(c.eval("location.href")?.as_str().unwrap_or("").to_string())).unwrap_or_default() } else { String::new() };
    if running {
        close_browser();
    }
    *VISIBLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(on);
    let page = if page.starts_with("http") { page } else { "about:blank".to_string() };
    with_tab(|c| {
        c.call("Page.navigate", json!({ "url": page }))?;
        c.settle();
        Ok(())
    })?;
    Ok(if on {
        format!("A janela do navegador está visível agora, em {page}. O usuário pode interagir com ela.")
    } else {
        "O navegador voltou a rodar escondido.".to_string()
    })
}

/// Roda `f` na aba do Polígono, reconectando uma vez se a conexão caiu.
fn with_tab<T>(f: impl Fn(&mut Cdp) -> Result<T, String>) -> Result<T, String> {
    let mut tab = TAB.lock().unwrap_or_else(|e| e.into_inner());
    for attempt in 0..2 {
        if tab.is_none() {
            *tab = Some(connect()?);
        }
        let cdp = tab.as_mut().ok_or("sem aba")?;
        match f(cdp) {
            Ok(v) => return Ok(v),
            Err(e) if attempt == 0 && !e.contains("script da página") => *tab = None, // aba fechada: abre de novo
            Err(e) => return Err(e),
        }
    }
    Err("o navegador não respondeu".into())
}

/// Abre `url` e devolve o texto da página já renderizada.
pub fn page_text(url: &str) -> Result<String, String> {
    with_tab(|c| {
        c.call("Page.navigate", json!({ "url": url }))?;
        c.settle();
        Ok(c.eval("document.body ? document.body.innerText : ''")?.as_str().unwrap_or("").to_string())
    })
}

/// Abre `url` (seguindo redirecionamentos feitos por JavaScript) e devolve o
/// endereço final e o texto da página.
pub fn visit(url: &str) -> Result<(String, String), String> {
    with_tab(|c| {
        c.call("Page.navigate", json!({ "url": url }))?;
        let start = Instant::now();
        loop {
            c.settle();
            let here = c.eval("location.href")?.as_str().unwrap_or("").to_string();
            if !here.contains("google.com/goto") && !here.contains("google.com/url?") {
                let text = c.eval("document.body ? document.body.innerText : ''")?.as_str().unwrap_or("").to_string();
                return Ok((here, text));
            }
            if start.elapsed() > Duration::from_secs(10) {
                return Err("o link não redirecionou".into());
            }
        }
    })
}

/// Um resultado do Google: título, endereço e o trecho.
pub type Found = (String, String, String);

/// Pesquisa no Google pela janela do navegador. Devolve o destaque do topo
/// (resposta ou painel, se houver) e os resultados.
pub fn google(q: &str) -> Result<(String, Vec<Found>), String> {
    let url = format!("https://www.google.com/search?hl=pt-BR&q={}", encode(q));
    with_tab(|c| {
        c.call("Page.navigate", json!({ "url": url }))?;
        c.settle();
        let v = c.eval(GOOGLE_JS)?;
        let v: Value = serde_json::from_str(v.as_str().unwrap_or("{}")).unwrap_or(Value::Null);
        if v["captcha"] == true {
            return Err("CAPTCHA".into());
        }
        let found = v["r"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| Some((r["t"].as_str()?.to_string(), r["u"].as_str()?.to_string(), r["s"].as_str().unwrap_or("").to_string())))
            .collect();
        Ok((v["top"].as_str().unwrap_or("").to_string(), found))
    })
}

/// Clica no elemento visível cujo texto (ou rótulo) é `label`.
pub fn click(label: &str) -> Result<String, String> {
    with_tab(|c| {
        let js = format!("({CLICK_JS})({})", json!(label));
        let hit = c.eval(&js)?;
        let hit = hit.as_str().unwrap_or("");
        if hit == "NAO_ACHEI" {
            return Err(format!("não achei nada clicável com o texto \"{label}\" na página {}", c.here()));
        }
        c.settle();
        Ok(format!("Cliquei em \"{hit}\". PÁGINA AGORA: {}\n{}", c.here(), snippet(c)))
    })
}

/// Digita `text` no campo cujo rótulo/placeholder tem `field` (ou no primeiro
/// campo visível) e, se `submit`, aperta Enter.
pub fn type_in(field: &str, text: &str, submit: bool) -> Result<String, String> {
    with_tab(|c| {
        let js = format!("({FOCUS_JS})({})", json!(field));
        let name = c.eval(&js)?;
        let name = name.as_str().unwrap_or("").to_string();
        if name == "NAO_ACHEI" {
            return Err(format!("não achei campo de texto na página {}", c.here()));
        }
        c.call("Input.insertText", json!({ "text": text }))?;
        if submit {
            for kind in ["keyDown", "keyUp"] {
                c.call("Input.dispatchKeyEvent", json!({ "type": kind, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r" }))?;
            }
            c.settle();
        }
        let sent = if submit { " e apertei Enter" } else { "" };
        Ok(format!("Digitei no campo \"{name}\"{sent}. PÁGINA AGORA: {}\n{}", c.here(), snippet(c)))
    })
}

/// O começo do texto da página atual (para o modelo ver o efeito da ação).
fn snippet(c: &mut Cdp) -> String {
    let t = c.eval("document.body ? document.body.innerText : ''").unwrap_or(Value::Null);
    t.as_str().unwrap_or("").chars().take(1800).collect()
}
