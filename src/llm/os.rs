//! O que muda entre macOS e Linux, num lugar só: abrir no navegador, o
//! terminal com pty (para as barras de progresso), a Lixeira, onde fica o
//! Chrome, a pasta do desktop (no Linux em português costuma ser
//! "Área de Trabalho") e o nome do sistema para o modelo.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub const LINUX: bool = cfg!(target_os = "linux");

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// "macOS, zsh" / "Linux, bash": como o modelo deve pensar nos comandos.
pub fn system() -> String {
    let shell = std::env::var("SHELL").ok().and_then(|s| s.rsplit('/').next().map(str::to_string)).unwrap_or_else(|| "sh".into());
    format!("{}, {shell}", if LINUX { "Linux" } else { "macOS" })
}

/// O comando que abre um endereço ou arquivo no programa padrão do usuário.
pub fn opener() -> &'static str {
    if LINUX { "xdg-open" } else { "open" }
}

/// Roda `script` num pty (o npm e o cargo mostram progresso como num terminal de verdade).
/// O `script` do macOS (BSD) e o do Linux (util-linux) recebem os argumentos de jeitos diferentes.
pub fn pty(shell: &str, script: &str) -> Command {
    let body = format!("stty cols 100 rows 30 2>/dev/null\n{script}");
    let mut c = Command::new("script");
    if LINUX {
        // script -q -e -c "<shell> -c '...'" /dev/null  (-e: devolve o código de saída do comando)
        let quoted = body.replace('\'', "'\\''");
        c.args(["-q", "-e", "-c", &format!("{shell} -c '{quoted}'"), "/dev/null"]);
    } else {
        c.args(["-q", "/dev/null", shell, "-c", &body]);
    }
    c.env("TERM", "xterm-256color");
    c
}

/// A pasta do desktop: no macOS, `~/Desktop`; no Linux, consulta `xdg-user-dir DESKTOP`
/// (e `~/.config/user-dirs.dirs`), e se `~/Desktop` não existir ou estiver vazia, procura
/// nomes localizados comuns como `Área de trabalho`.
pub fn desktop() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let h = home();
        let plain = h.join("Desktop");
        if !LINUX {
            return plain;
        }
        let xdg = xdg_desktop(&h);
        if let Some(ref p) = xdg {
            if *p != plain {
                return p.clone();
            }
        }
        if plain.is_dir() && !is_empty_dir(&plain) {
            return plain;
        }
        for name in ["Área de trabalho", "Área de Trabalho", "Area de trabalho", "Area de Trabalho", "Escritório", "Escritorio"] {
            let cand = h.join(name);
            if cand.is_dir() {
                return cand;
            }
        }
        xdg.unwrap_or(plain)
    }).clone()
}

fn is_empty_dir(p: &Path) -> bool {
    std::fs::read_dir(p).map_or(true, |mut it| it.next().is_none())
}

fn xdg_desktop(home: &Path) -> Option<PathBuf> {
    if let Some(p) = Command::new("xdg-user-dir").arg("DESKTOP").output().ok()
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .filter(|p| p.is_dir() && *p != home)
    {
        return Some(p);
    }
    let cfg = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok()?;
    let line = cfg.lines().find(|l| l.trim_start().starts_with("XDG_DESKTOP_DIR="))?;
    let val = line.split_once('=')?.1.trim().trim_matches('"');
    let expanded = val.replace("$HOME", &home.to_string_lossy());
    let p = PathBuf::from(expanded);
    (p.is_dir() && p != home).then_some(p)
}

/// Os navegadores (Chrome e parentes) que o Polígono sabe controlar, onde costumam estar.
pub fn browsers() -> &'static [&'static str] {
    if LINUX {
        &["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser",
          "/snap/bin/chromium", "/usr/bin/brave-browser", "/opt/google/chrome/chrome"]
    } else {
        &["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
          "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
          "/Applications/Chromium.app/Contents/MacOS/Chromium"]
    }
}

/// Pastas que nunca se apagam inteiras (a Lixeira de cada sistema entra aqui).
pub fn trash_dir() -> PathBuf {
    if LINUX { home().join(".local/share/Trash") } else { home().join(".Trash") }
}

/// Move para a Lixeira. macOS: `~/.Trash` (outro disco: pede ao Finder).
/// Linux: `gio trash`; sem ele, a Lixeira do padrão freedesktop, à mão.
pub fn trash(full: &Path) -> bool {
    let name = full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if LINUX {
        if Command::new("gio").arg("trash").arg(full).output().is_ok_and(|o| o.status.success()) {
            return true;
        }
        let (files, info) = (trash_dir().join("files"), trash_dir().join("info"));
        let _ = (std::fs::create_dir_all(&files), std::fs::create_dir_all(&info));
        let Some(dest) = (0..100).map(|i| if i == 0 { name.clone() } else { format!("{name}.{i}") }).find(|n| !files.join(n).exists()) else {
            return false;
        };
        let when = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let _ = std::fs::write(info.join(format!("{dest}.trashinfo")), format!("[Trash Info]\nPath={}\nDeletionDate={when}\n", full.display()));
        return std::fs::rename(full, files.join(&dest)).is_ok();
    }
    let bin = trash_dir();
    let dest = (0..100).map(|i| bin.join(if i == 0 { name.clone() } else { format!("{name} {i}") })).find(|p| !p.exists());
    dest.as_ref().is_some_and(|d| std::fs::rename(full, d).is_ok()) || finder_delete(full)
}

/// Outro disco (o rename não atravessa volumes): pede ao Finder.
fn finder_delete(p: &Path) -> bool {
    let quoted = p.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("tell application \"Finder\" to delete (POSIX file \"{quoted}\" as alias)");
    Command::new("osascript").args(["-e", &script]).output().is_ok_and(|o| o.status.success())
}
