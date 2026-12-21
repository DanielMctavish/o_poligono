//! O painel de trabalho: numa tarefa, o usuário vê o que o Polígono está
//! fazendo em cada passo, ao vivo: o passo, o arquivo sendo escrito linha a
//! linha (os argumentos da ferramenta chegam em streaming), a edição como
//! antes → depois, o que ele leu ou achou, e o resultado. Usa o mesmo painel
//! do terminal; nada disso vai para o modelo.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::console::{Console, DIM, NEW, OLD};
use super::gpu;
use super::{Slot, Stream};


/// Linhas de histórico guardadas no painel de trabalho.
const LOG: usize = 120;

/// Começo de um passo: o modelo ainda está lendo o contexto. O que o passo anterior
/// fez continua no painel, apagado, acima: a saída de um comando inteira; um arquivo
/// escrito, lido ou editado, numa linha só.
pub fn begin(slot: &Slot, step: usize, limit: usize) {
    if let Ok(mut s) = slot.lock() {
        if s.work {
            let mut c = Console::new(format!("passo {} de {} · lendo o contexto…", step + 1, limit));
            c.tall = true;
            c.step = "pensando…".into();
            if let Some(p) = s.console.take().filter(|p| p.tall) {
                c.log = p.log;
                let label = p.done.as_ref().map(|(l, _)| format!("  {l}"));
                if p.ran {
                    c.log.extend(p.lines.iter().map(|l| dim(l)));
                } else if let Some(what) = p.title.split_once(" · ").map(|(_, w)| w).filter(|w| !w.ends_with('…')) {
                    c.log.push(format!("{DIM}• {what}"));
                }
                c.log.extend(label.map(|l| format!("{DIM}{l}")));
                let extra = c.log.len().saturating_sub(LOG);
                c.log.drain(..extra);
            }
            s.console = Some(c);
            s.at = (step + 1, limit);
        }
    }
}

/// A linha, apagada (sem a marca de cor que tinha).
fn dim(line: &str) -> String {
    let t = line.strip_prefix([OLD, NEW, DIM]).unwrap_or(line);
    format!("{DIM}{t}")
}

/// Um comando (ou servidor) começa: numa tarefa, no mesmo painel, embaixo do que veio
/// antes; fora dela, num painel próprio com `title`.
pub fn command(s: &mut Stream, title: String, cmd: &str, what: &str) {
    match s.console.as_mut().filter(|c| c.tall) {
        Some(c) if s.work => {
            c.title = format!("passo {} de {} · {what}", s.at.0, s.at.1);
            c.begin_command(cmd);
        }
        _ => s.console = Some(Console::new(title)),
    }
}

/// A chamada de ferramenta chegando (nome e argumentos parciais): mostra o que ela vai fazer.
pub fn live(s: &mut Stream, name: &str, args: &str) {
    let Some(c) = s.console.as_mut().filter(|c| c.tall && c.done.is_none()) else { return };
    c.answering = None; // era só o prefácio: a ferramenta chegou
    let path = partial(args, "caminho").or_else(|| partial(args, "pasta")).unwrap_or_default();
    let short = super::files::pretty(&super::files::resolve(path.trim()));
    let (step, limit) = s.at;
    let head = |what: String| format!("passo {step} de {limit} · {what}");
    match name {
        "escrever_arquivo" => {
            let body = partial(args, "conteudo").unwrap_or_default();
            c.title = head(format!("escrevendo {short}"));
            c.lines = body.lines().map(str::to_string).collect();
            c.step = format!("{} linhas", c.lines.len());
        }
        "editar_arquivo" => {
            let old = partial(args, "trecho_antigo").unwrap_or_default();
            let new = partial(args, "trecho_novo").unwrap_or_default();
            c.title = head(format!("editando {short}"));
            c.lines = old.lines().map(|l| format!("{OLD}- {l}")).chain(new.lines().map(|l| format!("{NEW}+ {l}"))).collect();
            c.step = format!("−{} +{} linhas", old.lines().count(), new.lines().count());
        }
        "terminal" => {
            c.title = head("montando o comando".into());
            c.step = "montando o comando…".into();
            let line = format!("{NEW}$ {}", partial(args, "comando").unwrap_or_default());
            match c.cmd_at.filter(|&i| i < c.lines.len()) {
                Some(i) => c.lines[i] = line,
                None => {
                    c.lines.push(line);
                    c.cmd_at = Some(c.lines.len() - 1);
                }
            }
        }
        "iniciar_servidor" => c.title = head(format!("vai iniciar: {}", partial(args, "comando").unwrap_or_default())),
        "ler_arquivo" => c.title = head(format!("lendo {short}")),
        "procurar" => c.title = head(format!("procurando \"{}\" em {short}", partial(args, "texto").unwrap_or_default())),
        "estrutura" => c.title = head(format!("vendo a estrutura de {short}")),
        "abrir_no_navegador" => c.title = head(format!("abrindo no navegador: {}", partial(args, "url").unwrap_or_default())),
        "apagar" => c.title = head(format!("apagando {short} (vai para a Lixeira)")),
        other => c.title = head(other.replace('_', " ")),
    }
}

/// Chegou texto (a resposta, ou um "vou criar..." antes da ferramenta): diz isso no painel.
pub fn answering(s: &mut Stream) {
    if let Some(c) = s.console.as_mut().filter(|c| c.tall && c.done.is_none()) {
        c.title = format!("passo {} de {} · escrevendo a resposta", s.at.0, s.at.1);
        c.step = "respondendo…".into();
        c.answering.get_or_insert_with(std::time::Instant::now);
    }
}

/// O resultado da ferramenta: o que ele leu ou achou, e se deu certo.
pub fn result(slot: &Slot, name: &str, result: &str) {
    let Ok(mut s) = slot.lock() else { return };
    let Some(c) = s.console.as_mut().filter(|c| c.tall) else { return };
    if c.ran {
        return; // o comando já disse como terminou (concluído / falhou, com o código)
    }
    if matches!(name, "ler_arquivo" | "procurar" | "estrutura") {
        c.lines = result.lines().take(200).map(|l| format!("{DIM}{l}")).collect();
    }
    let first = result.lines().next().unwrap_or("").trim();
    let checks: Vec<&str> = ["BUILD OK", "BUILD FALHOU", "CSS NÃO APLICADO", "AUDITORIA HTML"]
        .into_iter().filter(|k| result.contains(k)).collect();
    let bad = result.starts_with("NÃO ") || result.contains("BUILD FALHOU") || result.contains("CSS NÃO APLICADO") || result.contains("API NÃO CONFERE");
    let mut label = if bad {
        format!("falhou: {}", first.chars().take(70).collect::<String>())
    } else {
        format!("feito em {}", super::console::seconds(c.started.elapsed().as_secs_f64()))
    };
    if !checks.is_empty() {
        label.push_str(&format!(" · {}", checks.join(" · ")));
    }
    if bad {
        c.lines.push(format!("{OLD}{}", first));
    }
    c.progress = Some(1.0);
    c.done = Some((label, std::time::Instant::now()));
}

/// Modo resfriamento: antes de um passo, se a placa está quente, espera esfriar.
pub fn cool(slot: &Slot) {
    if !gpu::COOLING.load(Ordering::Relaxed) || gpu::read().is_none_or(|g| g.temp < gpu::HOT) {
        return;
    }
    super::note(slot, "esfriando a placa de vídeo".into());
    let boosted = super::fans::boost(); // Linux com permissão: ventoinhas no máximo enquanto esfria
    let mut c = Console::new("esfriando a placa de vídeo antes do próximo passo".into());
    c.tall = true;
    while let Some(g) = gpu::read().filter(|g| g.temp > gpu::COOL) {
        let Ok(mut s) = slot.lock() else { break };
        if s.cancel {
            break; // cancelou: sai, mas as ventoinhas ainda voltam ao automático
        }
        c.step = format!("{} °C → {} °C · ventoinha {}%{}", g.temp, gpu::COOL, g.fan, if boosted { " (no máximo)" } else { "" });
        c.progress = Some(((gpu::HOT + 10).saturating_sub(g.temp) as f64 / (gpu::HOT + 10 - gpu::COOL) as f64).clamp(0.0, 1.0));
        s.console = Some(c.clone());
        drop(s);
        std::thread::sleep(Duration::from_secs(3));
    }
    if boosted {
        super::fans::relax();
    }
}

/// O valor (texto) de `key` num JSON que ainda está chegando: `{"conteudo":"<html>\n<bo`.
pub fn partial(json: &str, key: &str) -> Option<String> {
    let at = json.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = json[at..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push_str("    "),
                Some('r') | None => {}
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                Some(other) => out.push(other), // \" \\ \/
            },
            c => out.push(c),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::partial;

    #[test]
    fn le_json_pela_metade() {
        let a = r#"{"caminho": "~/Desktop/x/index.html", "conteudo": "<h1 class=\"t\">Oi</h1>\n<p>ol\u00e1"#;
        assert_eq!(partial(a, "caminho").as_deref(), Some("~/Desktop/x/index.html"));
        assert_eq!(partial(a, "conteudo").as_deref(), Some("<h1 class=\"t\">Oi</h1>\n<p>olá"));
        assert_eq!(partial(a, "trecho_novo"), None);
        assert_eq!(partial(r#"{"comando":"#, "comando"), None);
    }
}
