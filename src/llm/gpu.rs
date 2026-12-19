//! A placa de vídeo: temperatura, ventoinha, consumo e uso, lidos do macOS
//! (`ioreg`, as estatísticas que o driver da AMD publica) numa thread que
//! relê a cada 2 s. Só leitura: a ventoinha quem controla é o driver.
//!
//! O modo resfriamento: numa tarefa longa, se a placa passar de `HOT`, o
//! Polígono pausa entre um passo e outro até ela baixar de `COOL`.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const HOT: u32 = 85;
pub const COOL: u32 = 75;

#[derive(Clone, Copy, Default)]
pub struct Gpu {
    pub temp: u32,  // °C
    pub fan: u32,   // % da ventoinha
    pub rpm: u32,
    pub watts: u32,
    pub busy: u32,  // % de uso
}

static NOW: Mutex<Option<Gpu>> = Mutex::new(None);
static STARTED: OnceLock<()> = OnceLock::new();
/// Modo resfriamento (ligado de começo; "desliga o modo resfriamento" desliga).
pub static COOLING: AtomicBool = AtomicBool::new(true);

/// A última leitura (a primeira chamada liga a thread que lê).
pub fn now() -> Option<Gpu> {
    STARTED.get_or_init(|| {
        std::thread::spawn(|| loop {
            let g = read();
            if let Ok(mut n) = NOW.lock() {
                *n = g;
            }
            std::thread::sleep(Duration::from_secs(2));
        });
    });
    NOW.lock().ok().and_then(|n| *n)
}

/// Lê agora (o ioreg leva uns milissegundos): a placa mais quente, se houver várias.
pub fn read() -> Option<Gpu> {
    if super::os::LINUX {
        return linux();
    }
    let out = Command::new("ioreg").args(["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split("\"PerformanceStatistics\" = {").skip(1).filter_map(|block| {
        let block = block.split('}').next()?;
        let get = |key: &str| -> Option<u32> {
            let at = block.find(&format!("\"{key}\"="))? + key.len() + 3;
            block[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
        };
        Some(Gpu {
            temp: get("Temperature(C)")?,
            fan: get("Fan Speed(%)").unwrap_or(0),
            rpm: get("Fan Speed(RPM)").unwrap_or(0),
            watts: get("Total Power(W)").unwrap_or(0),
            busy: get("GPU Activity(%)").or_else(|| get("Device Utilization %")).unwrap_or(0),
        })
    }).max_by_key(|g| g.temp)
}

/// Linux: a AMD pelo /sys (amdgpu); a NVIDIA pelo nvidia-smi.
fn linux() -> Option<Gpu> {
    let num = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().and_then(|s| s.trim().parse::<u64>().ok());
    let amd = std::fs::read_dir("/sys/class/hwmon").ok()?.flatten().map(|e| e.path())
        .find(|d| std::fs::read_to_string(d.join("name")).is_ok_and(|n| n.trim() == "amdgpu"));
    if let Some(d) = amd {
        let dev = d.join("device");
        return Some(Gpu {
            temp: (num(d.join("temp1_input"))? / 1000) as u32, // milésimos de grau, sensor "edge"
            fan: num(d.join("pwm1")).map_or(0, |p| (p * 100 / 255) as u32),
            rpm: num(d.join("fan1_input")).unwrap_or(0) as u32,
            watts: num(d.join("power1_average")).or_else(|| num(d.join("power1_input"))).map_or(0, |w| (w / 1_000_000) as u32),
            busy: num(dev.join("gpu_busy_percent")).unwrap_or(0) as u32,
        });
    }
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=temperature.gpu,fan.speed,power.draw,utilization.gpu", "--format=csv,noheader,nounits"])
        .output().ok()?;
    let v: Vec<u32> = String::from_utf8_lossy(&out.stdout).lines().next()?.split(',')
        .map(|x| x.trim().parse::<f64>().map_or(0, |f| f as u32)).collect();
    Some(Gpu { temp: *v.first()?, fan: v.get(1).copied().unwrap_or(0), rpm: 0, watts: v.get(2).copied().unwrap_or(0), busy: v.get(3).copied().unwrap_or(0) })
}

/// Para a barra de status: "GPU 72 °C · fan 45%" (com ⚠ quando quente).
pub fn badge() -> Option<String> {
    let g = now()?;
    let warn = if g.temp >= HOT { " ⚠" } else { "" };
    Some(format!("GPU {} °C · fan {}%{warn}", g.temp, g.fan))
}

/// Perguntas sobre a placa e o modo resfriamento, respondidas sem a LLM.
pub fn command(q: &str) -> Option<String> {
    let q = super::text::normalize(q);
    let has = |ws: &[&str]| ws.iter().any(|w| q.contains(w));
    if q.split_whitespace().count() > 14 {
        return None;
    }
    if let Some((which, max)) = super::fans::wants(&q) {
        if !super::os::LINUX {
            return Some("No macOS eu não consigo mexer na ventoinha: quem controla é o driver da placa, e ele não deixa \
                nenhum programa mudar. No Linux eu consigo. Aqui, o que eu faço é o modo resfriamento: pauso as \
                tarefas longas quando a placa esquenta.".into());
        }
        return Some(super::fans::set(which, max, true).unwrap_or_else(|e| format!("Não consegui: {e}")));
    }
    if has(&["resfriamento", "resfriar"]) && has(&["liga", "ativa", "desliga", "desativa", "on", "off"]) {
        let off = has(&["desliga", "desativa", "off"]);
        COOLING.store(!off, Ordering::Relaxed);
        return Some(if off {
            "Modo resfriamento desligado: nas tarefas longas eu não pauso mais para a placa esfriar.".into()
        } else {
            format!("Modo resfriamento ligado: numa tarefa longa, se a placa passar de {HOT} °C, eu pauso entre os passos até ela baixar de {COOL} °C.")
        });
    }
    let card = has(&["placa de video", "placa", "gpu", "rx 6600", "video"]);
    let how = has(&["temperatura", "como ta", "como esta", "quente", "esquent", "ventoinha", "fan", "graus", "status"]);
    if !(card && how) {
        return None;
    }
    let Some(g) = read() else {
        return Some("Não consegui ler a placa: o macOS não publicou a temperatura dela.".into());
    };
    let state = match g.temp {
        t if t >= HOT => "quente: está no limite de uma carga pesada contínua",
        t if t >= COOL => "morna: normal enquanto eu gero texto",
        t if t >= 55 => "tranquila",
        _ => "fria, praticamente em repouso",
    };
    let mode = if COOLING.load(Ordering::Relaxed) { "ligado" } else { "desligado" };
    Some(format!(
        "A placa está a {} °C ({state}). Ventoinha em {}% ({} RPM), consumo de {} W e uso de {}%. \
         Modo resfriamento {mode}: pauso as tarefas longas acima de {HOT} °C até baixar de {COOL} °C.",
        g.temp, g.fan, g.rpm, g.watts, g.busy
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn entende_os_pedidos() {
        assert!(super::command("como tá a temperatura da placa de vídeo?").is_some());
        assert!(super::command("Polígono, a gpu tá quente?").is_some());
        assert!(super::command("desliga o modo resfriamento").is_some_and(|r| r.contains("desligado")));
        assert!(super::command("liga o modo resfriamento").is_some_and(|r| r.contains("ligado")));
        assert!(super::command("cria uma landing page de placas solares").is_none());
        assert!(super::command("o que é flexbox?").is_none());
    }
}
