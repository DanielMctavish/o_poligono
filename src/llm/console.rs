//! O que aparece no painel de terminal enquanto o Polígono roda um comando:
//! as últimas linhas da saída (ao vivo), a linha que está sendo reescrita
//! (barras de progresso usam `\r`) e o progresso, quando dá para saber.
//! Só para o usuário ver: o modelo recebe a saída limpa (`settle`).

use std::time::Instant;

/// Marcas no começo da linha que o painel pinta: removido, adicionado, apagado (dim).
pub const OLD: char = '\u{1}';
pub const NEW: char = '\u{2}';
pub const DIM: char = '\u{3}';

/// Linhas guardadas para o painel (o resto já saiu de cena).
const KEEP: usize = 300;

#[derive(Clone)]
pub struct Console {
    pub title: String,         // "~/Desktop/loja $ npm install"
    pub lines: Vec<String>,    // linhas terminadas, sem cores
    pub live: [String; 2],     // a linha em andamento de cada saída (stdout, stderr)
    pub progress: Option<f64>, // 0–1, se a saída disser (%, [2/4], 12/120)
    pub step: String,          // a etapa atual, se houver ("[2/4] Fetching packages...")
    pub started: Instant,
    pub done: Option<(String, Instant)>, // "concluído em 12 s" / "falhou (código 1)", e quando
    pub tall: bool,            // painel de trabalho (passo da tarefa): mais alto, com cores por linha
    pub log: Vec<String>,      // o que já passou nesta tarefa (passos e comandos anteriores, apagados), acima de `lines`
    pub ran: bool,             // este passo rodou um comando: a saída dele fica no histórico
    pub waiting: bool,         // esperando o usuário aprovar (Enter / Esc)
    pub cmd_at: Option<usize>, // a linha "$ comando" deste passo, enquanto o comando chega
    pub answering: Option<Instant>, // desde quando ele escreve texto (a resposta, ou um "vou criar..." antes da ferramenta)
    state: [(u8, bool); 2],
    keep: usize,               // quantas linhas guardar    // por saída: estado do filtro de ESC (0 texto, 1 ESC, 2 CSI, 3 OSC) e `\r` pendente
}

impl Console {
    pub fn new(title: String) -> Self {
        Console {
            title,
            lines: Vec::new(),
            live: Default::default(),
            progress: None,
            step: String::new(),
            started: Instant::now(),
            done: None,
            tall: false,
            log: Vec::new(),
            ran: false,
            waiting: false,
            answering: None,
            cmd_at: None,
            state: [(0, false); 2],
            keep: KEEP,
        }
    }

    /// Um pedaço de saída da saída `k` (0 stdout, 1 stderr), como chegou.
    pub fn feed(&mut self, k: usize, chunk: &str) {
        let k = k.min(1);
        for c in chunk.chars() {
            let (esc, cr) = &mut self.state[k];
            match (*esc, c) {
                (0, '\x1b') => *esc = 1,
                (1, '[') => *esc = 2,
                (1, ']') => *esc = 3,
                (1, _) => *esc = 0,
                // "volta ao começo da linha" (G) e "apaga a linha" (K): o spinner do npm se redesenha assim
                (2, 'G' | 'K') => {
                    *esc = 0;
                    *cr = true;
                }
                (2, c) if c.is_ascii_alphabetic() || c == '~' => *esc = 0,
                (2, _) => {}
                (3, '\x07') => *esc = 0,
                (3, _) => {}
                (_, '\n') => {
                    *cr = false;
                    let line = std::mem::take(&mut self.live[k]);
                    self.push(line);
                }
                (_, '\r') => *cr = true,
                (_, '\x08') => {
                    self.live[k].pop(); // backspace
                }
                (_, c) if c.is_control() && c != '\t' => {}
                (_, c) => {
                    if std::mem::take(cr) {
                        self.live[k].clear(); // \r: a linha é reescrita (barra de progresso)
                    }
                    self.live[k].push(c);
                }
            }
        }
        for k in 0..2 {
            if !self.live[k].is_empty() {
                let l = self.live[k].clone();
                self.read_progress(&l);
            }
        }
    }

    fn push(&mut self, line: String) {
        let line = line.trim_end().to_string();
        // a marca interna da pasta final (shell.rs) e linhas que são só spinner (⠙⠹⠸, |/-\)
        let spinner = line.chars().all(|c| c.is_whitespace() || ('\u{2800}'..='\u{28FF}').contains(&c) || "|/-\\".contains(c));
        if line.contains("__POLIGONO_PWD__") || (spinner && !line.is_empty()) {
            return;
        }
        if line.is_empty() && self.lines.last().is_some_and(String::is_empty) {
            return; // linhas vazias seguidas viram uma
        }
        self.read_progress(&line);
        self.lines.push(line);
        if self.lines.len() > self.keep {
            self.lines.drain(..self.lines.len() - self.keep);
        }
    }

    /// Procura sinais de progresso: "63%", "[2/4] Etapa", "(12/120)", "Receiving objects: 63% (10/16)".
    fn read_progress(&mut self, line: &str) {
        let t = line.trim();
        if t.starts_with('[') && t[1..].split(']').next().is_some_and(|f| fraction(f).is_some()) {
            self.step = t.chars().take(60).collect();
        }
        if let Some(p) = percent(t).or_else(|| t.split(|c: char| c.is_whitespace() || "()[]:,".contains(c)).rev().find_map(fraction)) {
            self.progress = Some(p.clamp(0.0, 1.0));
        }
    }

    pub fn finish(&mut self, code: Option<i32>) {
        for k in 0..2 {
            let line = std::mem::take(&mut self.live[k]);
            if !line.trim().is_empty() {
                self.push(line);
            }
        }
        let secs = self.started.elapsed().as_secs_f64();
        let label = match code {
            Some(0) => {
                self.progress = Some(1.0);
                format!("concluído em {}", seconds(secs))
            }
            Some(c) => format!("falhou (código {c}) em {}", seconds(secs)),
            None => format!("interrompido em {}", seconds(secs)),
        };
        self.done = Some((label, Instant::now()));
    }

    /// Um comando começa neste painel (o de trabalho continua o mesmo: a saída entra
    /// embaixo do "$ comando", como num terminal, e o que veio antes fica acima).
    pub fn begin_command(&mut self, cmd: &str) {
        let line = format!("{NEW}$ {cmd}");
        match self.cmd_at.take().filter(|&i| i < self.lines.len()) {
            Some(i) => self.lines[i] = line,
            None => self.lines.push(line),
        }
        self.live = Default::default();
        self.state = [(0, false); 2];
        self.progress = None;
        self.done = None;
        self.waiting = false;
        self.ran = true;
        self.started = Instant::now();
        self.step = "rodando…".into();
    }

    /// Para o painel: o histórico, as linhas terminadas e as que estão em andamento (as últimas `n`).
    pub fn tail(&self, n: usize) -> Vec<&str> {
        let live = self.live.iter().map(String::as_str).filter(|l| !l.trim().is_empty() && !l.contains("__POLIGONO_PWD__"));
        let all: Vec<&str> = self.log.iter().chain(&self.lines).map(String::as_str).chain(live).collect();
        all[all.len().saturating_sub(n)..].to_vec()
    }
}

pub fn seconds(s: f64) -> String {
    if s < 60.0 { format!("{s:.0} s") } else { format!("{}min{:02}s", (s / 60.0) as u64, (s % 60.0) as u64) }
}

/// A última porcentagem da linha ("45%", "45.3%").
fn percent(t: &str) -> Option<f64> {
    let i = t.rfind('%')?;
    let num: String = t[..i].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    let v: f64 = num.parse().ok()?;
    (v <= 100.0).then_some(v / 100.0)
}

/// "12/120" → 0,1 (só frações que parecem progresso, não datas nem caminhos).
fn fraction(w: &str) -> Option<f64> {
    let (a, b) = w.split_once('/')?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (b >= 2.0 && b <= 100_000.0 && a <= b && !w.contains('.')).then_some(a / b)
}

/// A saída para o modelo, como ficaria na tela no fim: barras de progresso e
/// spinners só no estado final, sem cores nem códigos de cursor.
pub fn settle(text: &str) -> String {
    let mut c = Console::new(String::new());
    c.keep = usize::MAX; // o modelo recebe tudo (o corte de começo e fim é do shell.rs)
    c.feed(0, text);
    for k in 0..2 {
        let line = std::mem::take(&mut c.live[k]);
        c.push(line);
    }
    c.lines.join("\n")
}
