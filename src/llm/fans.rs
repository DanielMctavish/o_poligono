//! Ventoinhas no Linux (no macOS o driver não deixa): a da placa de vídeo AMD
//! (`amdgpu`) e as da placa-mãe — processador e gabinete — pelo driver do chip
//! dela (nct6775, it87...). Tudo em /sys/class/hwmon: `pwmN_enable` = 1 é o
//! controle manual e `pwmN` vai de 0 a 255. O modo automático de antes fica
//! guardado para voltar a ele.
//!
//! Gravar ali exige root: o Polígono tenta direto (se uma regra do udev deu
//! permissão), depois `sudo -n` (sem senha) e por fim o `pkexec`, que pede a
//! senha numa janela do sistema.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    Gpu,
    Board, // processador e gabinete (ventoinhas ligadas na placa-mãe)
    All,
}

struct Fan {
    pwm: PathBuf,    // .../pwm1
    gpu: bool,
    chip: String,    // "amdgpu", "nct6798"...
}

/// O modo de cada ventoinha antes de irmos ao máximo (pwmN_enable).
static SAVED: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn enable(pwm: &Path) -> PathBuf {
    PathBuf::from(format!("{}_enable", pwm.display()))
}

/// As ventoinhas que dá para controlar (têm pwmN e pwmN_enable).
fn fans() -> Vec<Fan> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") else { return out };
    for dir in rd.flatten().map(|e| e.path()) {
        let chip = read(&dir.join("name")).unwrap_or_default();
        // sensores que não têm ventoinha nenhuma
        if ["k10temp", "coretemp", "nvme", "acpitz", "iwlwifi", "pch", "nouveau"].iter().any(|c| chip.starts_with(c)) {
            continue;
        }
        for i in 1..=7 {
            let pwm = dir.join(format!("pwm{i}"));
            if pwm.exists() && enable(&pwm).exists() {
                out.push(Fan { pwm, gpu: chip == "amdgpu", chip: chip.clone() });
            }
        }
    }
    out
}

/// Grava os pares (arquivo, valor): direto; senão `sudo -n`; senão `pkexec` (janela de senha).
fn write_all(writes: &[(PathBuf, String)], ask: bool) -> Result<(), String> {
    if writes.iter().all(|(p, v)| std::fs::write(p, v).is_ok()) {
        return Ok(());
    }
    if !ask {
        return Err("sem permissão".into());
    }
    let script: String = writes.iter().map(|(p, v)| format!("echo {v} > '{}'\n", p.display())).collect();
    let ok = |c: &mut Command| c.output().is_ok_and(|o| o.status.success());
    if ok(Command::new("sudo").args(["-n", "sh", "-c", &script])) || ok(Command::new("pkexec").args(["sh", "-c", &script])) {
        Ok(())
    } else {
        Err("o sistema não deu permissão (a senha foi recusada ou não há pkexec/sudo)".into())
    }
}

/// Ventoinhas no máximo (`max`) ou de volta ao automático. `ask`: pode pedir a senha.
pub fn set(which: Which, max: bool, ask: bool) -> Result<String, String> {
    let fans: Vec<Fan> = fans().into_iter().filter(|f| which == Which::All || (which == Which::Gpu) == f.gpu).collect();
    if fans.is_empty() {
        return Err(match which {
            Which::Gpu => "Não achei a ventoinha da placa para controlar (só a AMD, pelo driver amdgpu, deixa).".into(),
            _ => "Não achei ventoinhas da placa-mãe para controlar: o driver do chip dela não está carregado. \
                  Rode `sudo sensors-detect` (pacote lm-sensors) e reinicie, ou `sudo modprobe nct6775`.".into(),
        });
    }
    let mut saved = SAVED.lock().map_err(|_| "falhou")?;
    let saved = saved.get_or_insert_with(HashMap::new);
    let mut writes = Vec::new();
    for f in &fans {
        let en = enable(&f.pwm);
        if max {
            if let Some(now) = read(&en).filter(|v| v != "1") {
                saved.entry(en.clone()).or_insert(now); // o automático de antes, para voltar
            }
            writes.push((en, "1".to_string()));
            writes.push((f.pwm.clone(), "255".to_string()));
        } else {
            // o modo de antes; sem ele: 2 (automático do amdgpu), 5 (Smart Fan IV dos nct), 2 nos outros
            let auto = saved.remove(&en).unwrap_or_else(|| if f.chip.starts_with("nct") { "5".into() } else { "2".into() });
            writes.push((en, auto));
        }
    }
    write_all(&writes, ask)?;
    let gpu = fans.iter().filter(|f| f.gpu).count();
    let board = fans.len() - gpu;
    let what = match (gpu, board) {
        (0, b) => format!("{b} ventoinha(s) da placa-mãe (processador e gabinete)"),
        (_, 0) => "a ventoinha da placa de vídeo".to_string(),
        (_, b) => format!("a ventoinha da placa de vídeo e {b} da placa-mãe (processador e gabinete)"),
    };
    Ok(if max { format!("Pronto: {what} no máximo (100%).") } else { format!("Pronto: {what} de volta ao automático.") })
}

/// Para o modo resfriamento: sobe tudo ao máximo só se der sem pedir senha.
pub fn boost() -> bool {
    super::os::LINUX && set(Which::All, true, false).is_ok()
}

pub fn relax() {
    let _ = set(Which::All, false, false);
}

/// O pedido em português: qual ventoinha e para onde. None se não for sobre ventoinha.
pub fn wants(q: &str) -> Option<(Which, bool)> {
    let has = |ws: &[&str]| ws.iter().any(|w| q.contains(w));
    if !has(&["ventoinha", "ventilador", "cooler", "fan ", "fans", " fan"]) && !q.ends_with("fan") {
        return None;
    }
    // "desliga a ventoinha" volta ao automático: parar a ventoinha nunca é uma opção
    let max = if has(&["automatic", "normal", "volta", "padrao", "abaixa", "diminui", "reduz", "desliga", "desativa"]) {
        false
    } else if has(&["maximo", "100", "total", "forte", "aumenta", "sobe", "acelera", "liga"]) {
        true
    } else {
        return None;
    };
    let gpu = has(&["placa de video", "gpu", "video", "rx "]);
    let board = has(&["processador", "cpu", "gabinete", "placa mae", "placa-mae"]);
    Some((if gpu && !board { Which::Gpu } else if board && !gpu { Which::Board } else { Which::All }, max))
}

#[cfg(test)]
mod tests {
    use super::{wants, Which};

    #[test]
    fn entende_o_pedido() {
        let n = |s: &str| crate::llm::text::normalize(s);
        assert!(wants(&n("coloca a ventoinha da placa de vídeo no máximo")) == Some((Which::Gpu, true)));
        assert!(wants(&n("aumenta as ventoinhas do processador")) == Some((Which::Board, true)));
        assert!(wants(&n("volta as ventoinhas pro automático")) == Some((Which::All, false)));
        assert!(wants(&n("fan 100%")) == Some((Which::All, true)));
        assert!(wants(&n("desliga a ventoinha da gpu")) == Some((Which::Gpu, false)));
        assert!(wants(&n("como tá a temperatura da placa?")).is_none());
    }
}
