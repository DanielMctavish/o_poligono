//! `servers_live`: quais servidores estão rodando nesta máquina e em que porta.
//! Só lê: as portas TCP em escuta (no Linux direto de `/proc/net/tcp*`, no
//! macOS pelo `lsof`), o processo dono de cada uma (nome, comando, pasta) e se
//! a porta responde HTTP. Marca o que é a LLM do próprio Polígono e o que ele
//! iniciou com `iniciar_servidor`. Enquanto isso, o Polígono vira um rack.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use super::{note, Slot};

/// Quanto esperar cada porta responder ao teste de HTTP.
const PROBE: Duration = Duration::from_millis(500);

pub fn tools() -> Vec<Value> {
    vec![json!({ "type": "function", "function": {
        "name": "servers_live",
        "description": "Mostra quantos servidores estão rodando AGORA nesta máquina e em que porta: cada porta TCP \
            em escuta, o programa dono (pid, comando, pasta), se responde HTTP (com o endereço para abrir) e se é \
            acessível na rede ou só nesta máquina. Use quando o usuário perguntar o que está rodando, que portas \
            estão ocupadas ou abertas, ou antes de iniciar um servidor para ver se a porta está livre. Só lê, não muda nada.",
        "parameters": { "type": "object",
            "properties": { "porta": { "type": "integer", "description": "opcional: só esta porta, ex.: 3000" } } } } })]
}

/// Uma porta em escuta.
struct Listen {
    port: u16,
    addrs: Vec<String>, // 127.0.0.1, 0.0.0.0, ::...
    pid: Option<u32>,
}

/// Atende `servers_live`.
pub fn call(v: &Value, slot: &Slot) -> String {
    let only = v["porta"].as_u64().or_else(|| v["porta"].as_str().and_then(|s| s.trim().parse().ok()));
    let mut all = listening();
    if let Some(p) = only {
        all.retain(|l| u64::from(l.port) == p);
    }
    let (all, inner) = split(all);
    shown(&all, slot);
    if all.is_empty() && only.is_none() {
        return format!("NENHUM servidor rodando nesta máquina agora{}. Não invente servidores.", internal(&inner));
    }
    if all.is_empty() && inner.is_empty() {
        return match only {
            Some(p) => format!("NENHUM servidor escutando na porta {p}: ela está LIVRE. Não diga que algo está rodando nela."),
            None => "NENHUM servidor TCP escutando nesta máquina agora. Não invente servidores.".into(),
        };
    }
    let mut out = describe(&all) + &internal(&inner);
    out.push_str("Responda ao usuário com quantos são e a lista (porta, o que é e o endereço dos que respondem HTTP). \
                  Use só o que está aqui. \
                  Se o usuário pediu para PARAR um servidor, isto NÃO o parou: chame parar_servidor com a porta agora.");
    out
}

/// Separa os servidores das portas internas de programas (VS Code, o navegador, apps
/// do desktop): estas ficam na faixa efêmera do sistema e não são servidores do usuário.
fn split(all: Vec<Listen>) -> (Vec<Listen>, Vec<Listen>) {
    let from = ephemeral();
    let ours = super::servers::pids();
    all.into_iter().partition(|l| {
        let app = l.pid.is_some_and(|p| { let n = process(p).name.to_lowercase(); APPS.iter().any(|a| n == *a || n.starts_with(&format!("{a}-"))) });
        (l.port < from && !app) || Some(l.port) == llm_port() || l.pid.is_some_and(|p| ancestors(p).iter().any(|a| ours.contains(a)))
    })
}

/// Programas do desktop que abrem portas para uso próprio (não são servidores do usuário).
const APPS: &[&str] = &[
    "code", "code-oss", "codium", "cursor", "claude", "agy", "electron", "chrome", "chromium", "firefox", "brave",
    "slack", "discord", "spotify", "steam", "kdeconnectd", "zoom", "teams", "obsidian", "telegram-desktop",
];

/// Onde começa a faixa de portas efêmeras (Linux: ip_local_port_range; macOS: 49152).
fn ephemeral() -> u16 {
    if !super::os::LINUX {
        return 49152;
    }
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").ok()
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .unwrap_or(32768)
}

/// Uma linha só para as portas internas: quantas e de quais programas.
fn internal(inner: &[Listen]) -> String {
    if inner.is_empty() {
        return String::new();
    }
    let mut names: Vec<String> = inner.iter().filter_map(|l| l.pid).map(|p| process(p).name).collect();
    names.sort();
    names.dedup();
    let who = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
    format!("\n(Além disso, {} porta(s) interna(s) de programas abertos{who}: portas efêmeras que os apps usam entre si, \
             NÃO são servidores do usuário; só cite se ele perguntar por todas as portas.)\n", inner.len())
}

/// A forma de rack acompanha esta nota: uma gaveta por porta ("nenhum": volta a ser o cubo).
fn shown(all: &[Listen], slot: &Slot) {
    let ports: Vec<String> = all.iter().map(|l| l.port.to_string()).collect();
    note(slot, format!("servidores: {}", if ports.is_empty() { "nenhum".into() } else { ports.join(", ") }));
}

/// Uma linha por porta: endereço, se responde HTTP, quem é o dono.
fn describe(all: &[Listen]) -> String {
    // o teste de HTTP de todas as portas ao mesmo tempo (cada uma espera até PROBE)
    let probes: Vec<_> = all.iter().map(|l| { let p = l.port; std::thread::spawn(move || http(p)) }).collect();
    let http: Vec<Option<String>> = probes.into_iter().map(|h| h.join().ok().flatten()).collect();
    let (llm, ours) = (llm_port(), super::servers::pids());
    let mut out = format!("{} servidor(es) escutando (TCP):\n", all.len());
    for (l, h) in all.iter().zip(&http) {
        let public = l.addrs.iter().any(|a| a == "0.0.0.0" || a == "::");
        let mut line = format!("- porta {}", l.port);
        match h {
            Some(status) => line.push_str(&format!(" · http://localhost:{} (responde {status})", l.port)),
            None => line.push_str(" · não responde HTTP (outro protocolo: banco, SSH, ...)"),
        }
        line.push_str(if public { " · aberta na rede" } else { " · só nesta máquina" });
        match l.pid {
            Some(pid) => {
                let p = process(pid);
                line.push_str(&format!(" · {} (pid {pid})", p.name));
                if !p.cmd.is_empty() && p.cmd != p.name {
                    line.push_str(&format!(" `{}`", p.cmd));
                }
                if let Some(cwd) = p.cwd {
                    line.push_str(&format!(" em {cwd}"));
                }
                if ancestors(pid).iter().any(|a| ours.contains(a)) {
                    line.push_str(" · INICIADO PELO POLÍGONO (parar_servidor encerra)");
                }
            }
            None => line.push_str(" · processo de outro usuário ou do sistema (sem permissão para ver qual)"),
        }
        if Some(l.port) == llm {
            line.push_str(" · é a LLM do próprio Polígono (não pare)");
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// `parar_servidor` com a porta: encerra o programa que escuta nela (com a aprovação do
/// usuário). No rack, a gaveta dele vira areia; sem nenhum servidor sobrando, volta o cubo.
pub fn stop_port(port: u16, slot: &Slot) -> String {
    let all = listening();
    let Some(l) = all.iter().find(|l| l.port == port).map(|l| Listen { port: l.port, addrs: l.addrs.clone(), pid: l.pid }) else {
        shown(&split(all).0, slot);
        return format!("NENHUM servidor escutando na porta {port}: não há o que parar. Diga isso ao usuário \
                        (use servers_live para ver as portas que estão rodando).");
    };
    let mut before = split(all).0;
    if !before.iter().any(|b| b.port == port) {
        before.push(Listen { port, addrs: l.addrs.clone(), pid: l.pid }); // uma porta alta, mas foi ela que o usuário pediu
    }
    shown(&before, slot); // o rack aparece com todas as gavetas, inclusive a que vai sair
    if Some(port) == llm_port() {
        return format!("NÃO PARADO: a porta {port} é a LLM do próprio Polígono (sou eu). Diga ao usuário que não dá para parar por aqui.");
    }
    let Some(pid) = l.pid else {
        return format!("NÃO PARADO: a porta {port} é de um processo de outro usuário ou do sistema, sem permissão. \
                        Diga ao usuário para parar com: sudo fuser -k {port}/tcp");
    };
    if pid == std::process::id() {
        return format!("NÃO PARADO: a porta {port} é do próprio Polígono.");
    }
    let p = process(pid);
    let what = format!("parar o servidor na porta {port}:  {} (pid {pid})  {}", p.name, p.cmd);
    use super::shell::{approved, mode, Mode};
    if mode() == Mode::Off {
        return format!("NÃO PARADO: o terminal está desligado (O_POLIGONO_TERMINAL=off), então não encerro programas. \
                        Diga ao usuário para parar com: kill {pid}");
    }
    if mode() == Mode::Ask && !approved(&what, slot) {
        note(slot, format!("recusado: parar a porta {port}"));
        return format!("O usuário RECUSOU parar o servidor da porta {port}. Ele continua rodando.");
    }
    note(slot, format!("parando: porta {port}"));
    // iniciado pelo Polígono: encerra o grupo inteiro (npm e o node que ele subiu); senão, só o dono da porta
    if !super::servers::stop_pids(&ancestors(pid)) {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        if !freed(port, 40) {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
    }
    let ok = freed(port, 20);
    let after: Vec<Listen> = split(listening()).0;
    shown(&after, slot);
    let mut rep = if ok {
        format!("PARADO: o servidor da porta {port} ({}, pid {pid}) foi encerrado; a porta está livre.\n", p.name)
    } else {
        format!("NÃO PARADO: a porta {port} continua ocupada depois de encerrar o pid {pid}. Diga ao usuário.\n")
    };
    if after.is_empty() {
        rep.push_str("Nenhum outro servidor está rodando agora.\n");
    } else {
        rep.push_str(&format!("Continuam rodando:\n{}", describe(&after)));
    }
    rep + "Diga ao usuário o resultado, em uma ou duas frases."
}

/// Espera a porta ficar livre, em passos de 100 ms; `true` se ficou.
fn freed(port: u16, steps: usize) -> bool {
    for _ in 0..steps {
        if !listening().iter().any(|l| l.port == port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// As portas em escuta, uma vez cada (v4 e v6 juntas), em ordem.
fn listening() -> Vec<Listen> {
    let raw = if super::os::LINUX { proc_net() } else { lsof() };
    let mut by: BTreeMap<u16, Listen> = BTreeMap::new();
    for (port, addr, pid) in raw {
        let l = by.entry(port).or_insert(Listen { port, addrs: Vec::new(), pid: None });
        if !l.addrs.contains(&addr) {
            l.addrs.push(addr);
        }
        l.pid = l.pid.or(pid);
    }
    by.into_values().collect()
}

/// Linux: `/proc/net/tcp` e `tcp6` (estado 0A = LISTEN); o dono vem do inode do socket.
fn proc_net() -> Vec<(u16, String, Option<u32>)> {
    let mut found = Vec::new();
    for (file, v6) in [("/proc/net/tcp", false), ("/proc/net/tcp6", true)] {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 10 || f[3] != "0A" {
                continue;
            }
            let Some((ip, port)) = f[1].split_once(':') else { continue };
            let Ok(port) = u16::from_str_radix(port, 16) else { continue };
            found.push((port, hex_ip(ip, v6), f[9].parse::<u64>().unwrap_or(0)));
        }
    }
    let owners = socket_owners();
    found.into_iter().map(|(port, ip, inode)| (port, ip, owners.get(&inode).copied())).collect()
}

/// O endereço em hexadecimal do /proc (palavras de 32 bits em little-endian).
fn hex_ip(hex: &str, v6: bool) -> String {
    let words: Vec<[u8; 4]> = (0..hex.len() / 8)
        .filter_map(|i| u32::from_str_radix(&hex[i * 8..i * 8 + 8], 16).ok())
        .map(|w| w.to_le_bytes())
        .collect();
    if !v6 {
        return words.first().map_or_else(|| hex.into(), |b| std::net::Ipv4Addr::from(*b).to_string());
    }
    let bytes: Vec<u8> = words.concat();
    <[u8; 16]>::try_from(bytes).map_or_else(|_| hex.into(), |b| std::net::Ipv6Addr::from(b).to_string())
}

/// inode do socket → pid, olhando os descritores de cada processo (só os que dá para ler).
fn socket_owners() -> HashMap<u64, u32> {
    let mut map = HashMap::new();
    let Ok(dir) = std::fs::read_dir("/proc") else { return map };
    for e in dir.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Ok(fds) = std::fs::read_dir(e.path().join("fd")) else { continue };
        for fd in fds.flatten() {
            let Ok(link) = std::fs::read_link(fd.path()) else { continue };
            let link = link.to_string_lossy();
            if let Some(inode) = link.strip_prefix("socket:[").and_then(|s| s.strip_suffix(']')).and_then(|s| s.parse().ok()) {
                map.entry(inode).or_insert(pid);
            }
        }
    }
    map
}

/// macOS: `lsof -nP -iTCP -sTCP:LISTEN -F pn` (linhas p<pid> e n<endereço:porta>).
fn lsof() -> Vec<(u16, String, Option<u32>)> {
    let Ok(out) = Command::new("lsof").args(["-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pn"]).output() else { return Vec::new() };
    let mut found = Vec::new();
    let mut pid = None;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.parse().ok();
        } else if let Some((addr, port)) = line.strip_prefix('n').and_then(|n| n.rsplit_once(':')) {
            if let Ok(port) = port.parse() {
                let addr = match addr.trim_matches(['[', ']']) { "*" => "0.0.0.0", a => a };
                found.push((port, addr.to_string(), pid));
            }
        }
    }
    found
}

struct Proc {
    name: String,
    cmd: String,
    cwd: Option<String>,
}

fn process(pid: u32) -> Proc {
    if super::os::LINUX {
        let base = format!("/proc/{pid}");
        let name = std::fs::read_to_string(format!("{base}/comm")).unwrap_or_default().trim().to_string();
        let cmd = std::fs::read(format!("{base}/cmdline")).unwrap_or_default();
        let cmd = String::from_utf8_lossy(&cmd).split('\0').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let cwd = std::fs::read_link(format!("{base}/cwd")).ok().map(|p| super::files::pretty(&p));
        return Proc { name, cmd: short(&cmd), cwd };
    }
    let ps = |field: &str| {
        Command::new("ps").args(["-o", field, "-p", &pid.to_string()]).output().ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().nth(1).unwrap_or("").trim().to_string()).unwrap_or_default()
    };
    let cmd = ps("command=");
    let name = cmd.split_whitespace().next().and_then(|c| c.rsplit('/').next()).unwrap_or("?").to_string();
    Proc { name, cmd: short(&cmd), cwd: None }
}

fn short(s: &str) -> String {
    if s.chars().count() <= 140 { s.to_string() } else { s.chars().take(137).collect::<String>() + "..." }
}

/// O pid e os pais dele, até o init (para saber se veio de um servidor que o Polígono iniciou).
fn ancestors(pid: u32) -> Vec<u32> {
    let mut out = vec![pid];
    let mut at = pid;
    for _ in 0..32 {
        let parent = if super::os::LINUX {
            // /proc/<pid>/stat: "pid (nome) estado ppid ..."; o nome pode ter espaços e parênteses
            std::fs::read_to_string(format!("/proc/{at}/stat")).ok()
                .and_then(|s| s.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)?.parse::<u32>().ok()))
        } else {
            Command::new("ps").args(["-o", "ppid=", "-p", &at.to_string()]).output().ok()
                .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        };
        match parent {
            Some(p) if p > 1 && !out.contains(&p) => {
                out.push(p);
                at = p;
            }
            _ => break,
        }
    }
    out
}

/// A porta da LLM (`O_POLIGONO_LLM`, padrão 127.0.0.1:8080).
fn llm_port() -> Option<u16> {
    let addr = std::env::var("O_POLIGONO_LLM").unwrap_or_else(|_| "127.0.0.1:8080".into());
    addr.rsplit(':').next()?.trim_matches('/').parse().ok()
}

/// A porta responde HTTP? Devolve a linha de status ("HTTP 200", "HTTP 404"...).
fn http(port: u16) -> Option<String> {
    let addrs: [SocketAddr; 2] = [([127, 0, 0, 1], port).into(), (std::net::Ipv6Addr::LOCALHOST, port).into()];
    let mut s = addrs.iter().find_map(|a| TcpStream::connect_timeout(a, PROBE).ok())?;
    s.set_read_timeout(Some(PROBE)).ok()?;
    s.set_write_timeout(Some(PROBE)).ok()?;
    s.write_all(format!("HEAD / HTTP/1.0\r\nHost: localhost:{port}\r\n\r\n").as_bytes()).ok()?;
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).ok()?;
    let head = String::from_utf8_lossy(&buf[..n]);
    let code = head.strip_prefix("HTTP/")?.split_whitespace().nth(1)?;
    Some(format!("HTTP {code}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enderecos_do_proc() {
        assert_eq!(hex_ip("0100007F", false), "127.0.0.1");
        assert_eq!(hex_ip("00000000", false), "0.0.0.0");
        assert_eq!(hex_ip("00000000000000000000000001000000", true), "::1");
    }

    #[test]
    fn acha_uma_porta_aberta_agora() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let all = listening();
        let me = all.iter().find(|x| x.port == port).expect("a porta aberta pelo teste");
        assert_eq!(me.pid, Some(std::process::id()));
    }
}
