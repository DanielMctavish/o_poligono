//! Troca do modelo local em tempo de execução (`qwen3` ↔ `coder`).
//!
//! Quando o usuário pede ("troca pro modelo de código", "volta pro qwen3",
//! "qual modelo você tá usando?"), este módulo encerra o `llama-server`
//! atual (via `llm/server.pid` ou processo filho próprio) e sobe o novo
//! modelo em segundo plano, sem travar a animação do cubo.

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{note, Slot};

const PID_FILE: &str = "llm/server.pid";
const MODEL_FILE: &str = "llm/model";
const LOG_FILE: &str = "llm/server.log";
const DEFAULT_ADDR: &str = "127.0.0.1:8080";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Qwen3,
    Coder,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Qwen3 => "qwen3",
            Self::Coder => "coder",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Qwen3 => "Qwen3-8B (generalista)",
            Self::Coder => "Qwen2.5-Coder-7B-Instruct (programação)",
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            Self::Qwen3 => "llm/models/Qwen3-8B-Q4_K_M.gguf",
            Self::Coder => "llm/models/qwen2.5-coder-7b-instruct-q4_k_m.gguf",
        }
    }

    pub fn install_cmd(self) -> &'static str {
        match self {
            Self::Qwen3 => "./instalar-llm",
            Self::Coder => "./instalar-llm --coder",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Qwen3 => Self::Coder,
            Self::Coder => Self::Qwen3,
        }
    }

    pub fn installed(self) -> bool {
        Path::new(self.path()).is_file()
    }

    fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "coder" | "qwen2.5-coder" => Some(Self::Coder),
            "qwen3" | "geral" => Some(Self::Qwen3),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Status,
    Switch(Kind),
    Toggle,
}

/// Servidor iniciado diretamente por este processo (encerrado em `shutdown`).
static MANAGED: Mutex<Option<Child>> = Mutex::new(None);
/// Último modelo confirmado nesta sessão.
static CURRENT: Mutex<Option<Kind>> = Mutex::new(None);

/// Reconhece pedidos diretos de consulta ou troca do modelo local.
pub fn parse(raw: &str) -> Option<Action> {
    let q = super::text::normalize(raw);
    if q.split_whitespace().count() > 14 {
        return None;
    }
    let has = |ws: &[&str]| ws.iter().any(|w| q.contains(w));
    let about_model = has(&["modelo", "llm", "cerebro", "qwen", "coder"]);
    if !about_model {
        return None;
    }
    // Evita confundir com perguntas técnicas/web (MVC, banco de dados, modelos externos etc.).
    let not_local = has(&[
        "diferenca", "compar", "mvc", "dados", "tabela", "schema", "classe",
        "componente", "banco", "relatorio", "lancad", "mais recente", "anthropic",
        "openai", "claude", "llama", "deepseek", "gemini", "mistral", "gpt",
    ]);
    if not_local {
        return None;
    }

    let switch_verb = has(&[
        "troca", "troque", "muda", "mude", "altera", "altere", "alterna",
        "alterne", "volta", "volte", "usa ", "usar ", "ative", "ativa",
        "coloca", "coloque", "bota", "bote", "selecion",
    ]);
    let status_verb = has(&["qual", "quais", "lista", "mostr", "ativo", "atual", "usando", "carregad"]);

    if status_verb && !switch_verb && has(&["modelo", "llm", "cerebro"]) {
        return Some(Action::Status);
    }
    if !switch_verb {
        return None;
    }

    let wants_coder = has(&["coder", "codigo", "programacao", "programar", "qwen2.5", "qwen 2.5"]);
    let wants_qwen3 = has(&["qwen3", "qwen 3", "geral", "generalista", "padrao", "normal", "conversa"]);

    match (wants_coder, wants_qwen3) {
        (true, false) => Some(Action::Switch(Kind::Coder)),
        (false, true) => Some(Action::Switch(Kind::Qwen3)),
        (false, false)
            if has(&["troca", "troque", "alterna", "alterne", "muda", "mude", "invert"])
                && has(&["modelo", "llm", "cerebro"]) =>
        {
            Some(Action::Toggle)
        }
        _ => None,
    }
}

/// Apenas o Qwen3 usa modo thinking (`/no_think` e `enable_thinking`).
pub fn is_thinking() -> bool {
    current() == Kind::Qwen3
}

/// Descobre o modelo ativo (memória -> `llm/model` -> env -> `/props` -> padrão).
pub fn current() -> Kind {
    if let Some(k) = CURRENT.lock().ok().and_then(|c| *c) {
        return k;
    }
    if let Ok(s) = fs::read_to_string(MODEL_FILE) {
        if let Some(k) = Kind::from_key(&s) {
            return k;
        }
    }
    if let Ok(s) = std::env::var("O_POLIGONO_MODELO") {
        if let Some(k) = Kind::from_key(&s) {
            return k;
        }
    }
    if let Some(k) = probe_server_model() {
        return k;
    }
    Kind::Qwen3
}

fn addr() -> String {
    std::env::var("O_POLIGONO_LLM").unwrap_or_else(|_| DEFAULT_ADDR.into())
}

fn is_local_default() -> bool {
    let a = addr();
    a == DEFAULT_ADDR || a == "localhost:8080"
}

fn health_ok() -> bool {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(1)).build();
    agent
        .get(&format!("http://{}/health", addr()))
        .call()
        .is_ok_and(|r| r.status() == 200)
}

fn probe_server_model() -> Option<Kind> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build();
    let text = agent.get(&format!("http://{}/props", addr())).call().ok()?.into_string().ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let mp = v["model_path"].as_str()?;
    let lower = mp.to_ascii_lowercase();
    if lower.contains("coder") {
        Some(Kind::Coder)
    } else if lower.contains("qwen3") {
        Some(Kind::Qwen3)
    } else {
        None
    }
}

/// Resposta imediata se não houver troca real a fazer; `Err(target)` se precisa reiniciar o servidor.
pub fn plan(action: Action) -> Result<String, Kind> {
    let cur = current();
    match action {
        Action::Status => {
            let state = |k: Kind| {
                let mut tags = Vec::new();
                if k == cur {
                    tags.push("ativo");
                }
                if k.installed() {
                    tags.push("instalado");
                } else {
                    tags.push("não baixado");
                }
                format!("- {} ({})", k.label(), tags.join(", "))
            };
            Ok(format!(
                "Modelo atual: {}.\n\nDisponíveis:\n{}\n{}\n\nPara alternar, peça: troca pro modelo de código, volta pro qwen3 ou alterna o modelo.",
                cur.label(),
                state(Kind::Qwen3),
                state(Kind::Coder)
            ))
        }
        Action::Switch(_) | Action::Toggle => {
            let target = match action {
                Action::Switch(t) => t,
                _ => cur.other(),
            };
            if !is_local_default() {
                return Ok(format!(
                    "Não posso trocar o servidor porque O_POLIGONO_LLM aponta para {} (servidor externo).",
                    addr()
                ));
            }
            if !target.installed() {
                return Ok(format!(
                    "O modelo {} ainda não está baixado em {}. Rode {} no terminal e depois peça de novo para alternar.",
                    target.label(),
                    target.path(),
                    target.install_cmd()
                ));
            }
            if target == cur && health_ok() {
                return Ok(format!("Já estou usando o {}.", target.label()));
            }
            if find_server().is_none() {
                return Ok(format!(
                    "Não encontrei o binário llama-server para reiniciar. Use O_POLIGONO_MODELO={} ./poligono no terminal.",
                    target.key()
                ));
            }
            Err(target)
        }
    }
}

/// Executa a troca real do servidor (chamado numa thread própria).
pub fn switch_to(target: Kind, slot: &Slot) -> Result<String, String> {
    let Some(srv) = find_server() else {
        return Err("Não encontrei o binário llama-server.".into());
    };
    note(slot, format!("trocando modelo: parando servidor atual..."));
    stop_existing();

    note(slot, format!("trocando modelo: iniciando {}...", target.label()));
    let ctx = start_server(&srv, target, slot)?;
    super::prompt::reset_ctx();
    let real_ctx = super::prompt::ctx();
    if let Ok(mut c) = CURRENT.lock() {
        *c = Some(target);
    }
    let _ = fs::write(MODEL_FILE, format!("{}\n", target.key()));
    let used_ctx = if real_ctx > 0 { real_ctx } else { ctx };
    Ok(format!(
        "Pronto! Agora estou usando o {} (contexto: {used_ctx} tokens).",
        target.label()
    ))
}

/// Encerra o servidor iniciado por `switch_to` (chamado ao sair do Polígono).
pub fn shutdown() {
    if let Ok(mut slot) = MANAGED.lock() {
        if let Some(mut child) = slot.take() {
            let pid = child.id();
            let _ = child.kill();
            let _ = child.wait();
            if fs::read_to_string(PID_FILE).ok().and_then(|s| s.trim().parse::<u32>().ok()) == Some(pid) {
                let _ = fs::remove_file(PID_FILE);
            }
        }
    }
}

struct ServerBin {
    path: PathBuf,
    envs: Vec<(String, String)>,
}

fn is_executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.is_file() && p.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

fn prepend_env(name: &str, dir: &Path) -> String {
    let dir_s = dir.to_string_lossy();
    match std::env::var(name) {
        Ok(old) if !old.is_empty() => format!("{dir_s}:{old}"),
        _ => dir_s.into_owned(),
    }
}

fn find_server() -> Option<ServerBin> {
    let cwd = std::env::current_dir().ok()?;
    let mut envs = Vec::new();

    if cfg!(target_os = "macos") {
        let vk_server = cwd.join("llm/llama.cpp/build-vulkan/bin/llama-server");
        let backend = std::env::var("O_POLIGONO_BACKEND").unwrap_or_else(|_| "vulkan".into());
        if is_executable(&vk_server) && backend == "vulkan" {
            let vk_sdk = cwd.join("llm/vulkan-sdk");
            envs.push((
                "VK_ICD_FILENAMES".into(),
                vk_sdk
                    .join("Applications/vkcube.app/Contents/Resources/vulkan/icd.d/MoltenVK_icd.json")
                    .to_string_lossy()
                    .into_owned(),
            ));
            let lib = vk_sdk.join("macOS/lib");
            envs.push(("DYLD_LIBRARY_PATH".into(), prepend_env("DYLD_LIBRARY_PATH", &lib)));
            envs.push(("DYLD_FRAMEWORK_PATH".into(), prepend_env("DYLD_FRAMEWORK_PATH", &lib)));
            return Some(ServerBin { path: vk_server, envs });
        }
    }

    let local = cwd.join("llm/llama.cpp/build/bin/llama-server");
    if is_executable(&local) {
        if cfg!(target_os = "linux") {
            if let Some(dir) = local.parent() {
                envs.push(("LD_LIBRARY_PATH".into(), prepend_env("LD_LIBRARY_PATH", dir)));
            }
        }
        return Some(ServerBin { path: local, envs });
    }

    // Fallback: llama-server instalado no PATH do sistema (Linux).
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("llama-server");
            if is_executable(&cand) {
                return Some(ServerBin { path: cand, envs });
            }
        }
    }
    None
}

fn server_args_of(pid: u32) -> Option<String> {
    let out = Command::new("ps").args(["-p", &pid.to_string(), "-o", "args="]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn child_pids(pid: u32) -> Vec<u32> {
    let Ok(out) = Command::new("pgrep").args(["-P", &pid.to_string()]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse::<u32>().ok())
        .collect()
}

fn kill_pid(pid: u32, force: bool) {
    let sig = if force { "-KILL" } else { "-TERM" };
    let _ = Command::new("kill").args([sig, &pid.to_string()]).status();
}

fn stop_existing() {
    // 1. Se fomos nós que subimos o último servidor, encerra direto.
    if let Ok(mut slot) = MANAGED.lock() {
        if let Some(mut child) = slot.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    // 2. Se o servidor veio do script `poligono`, para primeiro o vigia e depois os filhos.
    let mut tracked = Vec::new();
    if let Ok(s) = fs::read_to_string(PID_FILE) {
        if let Ok(pid) = s.trim().parse::<u32>() {
            let cmd = server_args_of(pid).unwrap_or_default();
            if cmd.contains("llama-server") || cmd.contains("poligono") {
                let kids = child_pids(pid);
                kill_pid(pid, false);
                tracked.push(pid);
                for k in kids {
                    kill_pid(k, false);
                    tracked.push(k);
                }
            }
        }
    }
    let _ = fs::remove_file(PID_FILE);

    // 3. Espera a porta 8080 liberar (escalando para SIGKILL se necessário).
    let start = Instant::now();
    let mut forced = false;
    while health_ok() && start.elapsed() < Duration::from_secs(8) {
        if !forced && start.elapsed() >= Duration::from_secs(3) {
            forced = true;
            for pid in &tracked {
                kill_pid(*pid, true);
            }
        }
        thread::sleep(Duration::from_millis(150));
    }
    // Pequena folga para o driver da GPU liberar a VRAM.
    thread::sleep(Duration::from_millis(400));
}

fn read_setting(env_name: &str, file_path: &str, default: &str) -> String {
    if let Ok(v) = std::env::var(env_name) {
        if !v.trim().is_empty() {
            return v.trim().to_string();
        }
    }
    if let Ok(s) = fs::read_to_string(file_path) {
        if !s.trim().is_empty() {
            return s.trim().to_string();
        }
    }
    default.to_string()
}

fn kv_flags(srv: &ServerBin, ctx: &mut usize) -> Vec<&'static str> {
    if *ctx <= 8192 {
        return Vec::new();
    }
    let mut cmd = Command::new(&srv.path);
    cmd.arg("--help");
    for (k, v) in &srv.envs {
        cmd.env(k, v);
    }
    let help = cmd
        .output()
        .map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
        .unwrap_or_default();
    if help.contains("flash-attn") && help.contains("on|off|auto") {
        vec!["-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0"]
    } else if help.contains("--flash-attn") {
        vec!["-fa", "-ctk", "q8_0", "-ctv", "q8_0"]
    } else {
        *ctx = 16384;
        Vec::new()
    }
}

fn spawn_once(srv: &ServerBin, target: Kind, ngl: &str, ctx: usize, kv: &[&str], append: bool) -> Result<Child, String> {
    let log: File = if append {
        OpenOptions::new().create(true).append(true).open(LOG_FILE)
    } else {
        File::create(LOG_FILE)
    }
    .map_err(|e| format!("Não consegui abrir {LOG_FILE}: {e}"))?;
    let log_err = log.try_clone().map_err(|e| format!("Não consegui abrir {LOG_FILE}: {e}"))?;

    let mut cmd = Command::new(&srv.path);
    cmd.args(["-m", target.path(), "--port", "8080", "-c", &ctx.to_string()])
        .args(kv)
        .args(["-np", "1", "-ngl", ngl, "--jinja"])
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err));
    for (k, v) in &srv.envs {
        cmd.env(k, v);
    }
    cmd.spawn().map_err(|e| format!("Não consegui iniciar o llama-server: {e}"))
}

fn start_server(srv: &ServerBin, target: Kind, slot: &Slot) -> Result<usize, String> {
    let ngl = read_setting("O_POLIGONO_NGL", "llm/ngl", "99");
    let mut ctx: usize = read_setting("O_POLIGONO_CTX", "llm/ctx", "24576").parse().unwrap_or(24576);
    let kv = kv_flags(srv, &mut ctx);

    let mut child = spawn_once(srv, target, &ngl, ctx, &kv, false)?;
    let _ = fs::write(PID_FILE, format!("{}\n", child.id()));
    let mut active_ctx = ctx;
    let mut tried_fallback = false;
    let started = Instant::now();

    loop {
        if slot.lock().is_ok_and(|s| s.cancel) {
            if let Ok(mut m) = MANAGED.lock() {
                *m = Some(child);
            }
            return Err("Troca cancelada (o novo modelo continua carregando em segundo plano).".into());
        }
        if health_ok() {
            if let Ok(mut m) = MANAGED.lock() {
                *m = Some(child);
            }
            return Ok(active_ctx);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let log = fs::read_to_string(LOG_FILE).unwrap_or_default();
            if !tried_fallback && active_ctx > 8192 && !log.contains("model loaded") {
                tried_fallback = true;
                active_ctx = 8192;
                note(slot, "trocando modelo: tentando novamente com contexto 8192...".into());
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(LOG_FILE) {
                    use std::io::Write;
                    let _ = writeln!(f, "[não subiu com -c {ctx}: voltando a -c 8192]");
                }
                child = spawn_once(srv, target, &ngl, 8192, &[], true)?;
                let _ = fs::write(PID_FILE, format!("{}\n", child.id()));
                continue;
            }
            let _ = fs::remove_file(PID_FILE);
            return Err(format!(
                "O modelo {} não conseguiu subir (código {:?}). Veja {LOG_FILE}.",
                target.label(),
                status.code()
            ));
        }
        if started.elapsed() > Duration::from_secs(90) {
            if let Ok(mut m) = MANAGED.lock() {
                *m = Some(child);
            }
            return Err(format!(
                "Tempo esgotado esperando o {} carregar. Veja {LOG_FILE}.",
                target.label()
            ));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, Action, Kind};

    #[test]
    fn entende_pedidos_de_troca_e_status() {
        assert_eq!(parse("troca pro modelo de código"), Some(Action::Switch(Kind::Coder)));
        assert_eq!(parse("muda para o coder"), Some(Action::Switch(Kind::Coder)));
        assert_eq!(parse("Polígono, usa o modelo de programação"), Some(Action::Switch(Kind::Coder)));
        assert_eq!(parse("volta pro qwen3"), Some(Action::Switch(Kind::Qwen3)));
        assert_eq!(parse("muda pro modelo generalista"), Some(Action::Switch(Kind::Qwen3)));
        assert_eq!(parse("alterna o modelo"), Some(Action::Toggle));
        assert_eq!(parse("troca o modelo"), Some(Action::Toggle));
        assert_eq!(parse("qual modelo você tá usando?"), Some(Action::Status));
        assert_eq!(parse("quais modelos você tem?"), Some(Action::Status));
        assert_eq!(parse("qual o modelo atual"), Some(Action::Status));
    }

    #[test]
    fn nao_confunde_com_outras_perguntas() {
        assert_eq!(parse("cria um modelo de dados em Rust"), None);
        assert_eq!(parse("o que é o modelo MVC?"), None);
        assert_eq!(parse("qual a diferença entre Qwen3 e Qwen2.5-Coder?"), None);
        assert_eq!(parse("busca os modelos mais recentes da Anthropic"), None);
        assert_eq!(parse("muda o modelo da tabela de usuários"), None);
        assert_eq!(parse("me mostra um exemplo de código em JS"), None);
        assert_eq!(parse("como tá a temperatura da placa de vídeo?"), None);
    }
}
