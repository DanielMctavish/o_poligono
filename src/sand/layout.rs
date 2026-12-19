//! Diagramação incremental do texto em areia. Texto corrido: quebra gulosa
//! por palavras, em maiúsculas (o começo nunca muda quando o texto cresce).
//! Blocos de código (entre ```): linha por linha, com o recuo preservado,
//! maiúsculas e minúsculas como estão e uma margem à esquerda.

use std::collections::VecDeque;

const CODE_MARGIN: usize = 2; // colunas de recuo do bloco de código
const TAB: usize = 4;

/// Uma letra no lugar dela na folha.
#[derive(Clone, Copy)]
pub struct Item {
    pub c: char,
    pub line: usize,
    pub col: usize,
    pub code: bool,
}

pub struct Layout {
    cols: usize,
    parsed: usize, // bytes do texto já diagramados
    line: usize,
    col: usize,
    newlines: usize, // quebras de linha esperando a próxima palavra
    code: bool,      // dentro de um bloco ```
    bol: bool,       // no começo de uma linha do texto
    started: bool,
    pub words: usize,
    pub queue: VecDeque<Item>,
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

impl Layout {
    pub fn new(cols: usize) -> Self {
        Layout {
            cols, parsed: 0, line: 0, col: 0, newlines: 0, code: false, bol: true, started: false,
            words: 0, queue: VecDeque::new(),
        }
    }

    /// Diagrama o que chegou de novo em `text`. Enquanto a LLM escreve, só
    /// entram palavras completas (e, no código, linhas completas).
    pub fn feed(&mut self, text: &str, done: bool) {
        while self.parsed < text.len() {
            let rest = &text[self.parsed..];
            if self.code {
                let (l, used) = match rest.find('\n') {
                    Some(i) => (&rest[..i], i + 1),
                    None if done => (rest, rest.len()),
                    None => break,
                };
                self.parsed += used;
                if is_fence(l) {
                    self.code = false; // fim do bloco: a próxima palavra pula uma linha
                    self.newlines = 1;
                    self.bol = true;
                } else {
                    self.code_line(l);
                }
                continue;
            }
            if self.bol {
                let t = rest.trim_start_matches([' ', '\t']);
                if t.starts_with("```") {
                    match rest.find('\n') {
                        Some(i) => {
                            self.parsed += i + 1; // a linha da cerca (com a linguagem) não aparece
                            self.enter_code();
                        }
                        None if done => self.parsed = text.len(),
                        None => break,
                    }
                    continue;
                }
                if !done && (t.is_empty() || "```".starts_with(t)) {
                    break; // pode ser o começo de uma cerca: espera mais texto
                }
            }
            let c = rest.chars().next().unwrap_or(' ');
            if c.is_whitespace() {
                self.parsed += c.len_utf8();
                if c == '\n' {
                    self.newlines += 1;
                    self.bol = true;
                }
                continue;
            }
            let w = match rest.find(char::is_whitespace) {
                Some(e) => &rest[..e],
                None if done => rest,
                None => break, // palavra ainda pode crescer
            };
            self.parsed += w.len();
            self.bol = false;
            self.word(w);
        }
    }

    fn push(&mut self, c: char, code: bool) {
        self.queue.push_back(Item { c, line: self.line, col: self.col, code });
        self.col += 1;
    }

    fn word(&mut self, word: &str) {
        let chars: Vec<char> = word.chars().flat_map(char::to_uppercase).collect();
        if self.newlines > 0 && self.started {
            self.line += self.newlines.min(2);
            self.col = 0;
        }
        self.newlines = 0;
        for piece in chars.chunks(self.cols) {
            if self.col > 0 && self.col + 1 + piece.len() > self.cols {
                self.line += 1;
                self.col = 0;
            } else if self.col > 0 {
                self.col += 1;
            }
            for &c in piece {
                self.push(c, false);
            }
        }
        self.started = true;
        self.words += 1;
    }

    /// Começo de um bloco de código: linha em branco antes, se houver texto.
    fn enter_code(&mut self) {
        if self.started {
            self.line += if self.col > 0 { 2 } else { 1 };
        }
        self.col = 0;
        self.newlines = 0;
        self.code = true;
        self.started = true;
    }

    /// Uma linha de código: recuo preservado (tab = 4), e se não couber,
    /// continua na linha de baixo um pouco mais recuada.
    fn code_line(&mut self, l: &str) {
        let mut chars: Vec<char> = Vec::with_capacity(l.len());
        for c in l.trim_end().chars() {
            match c {
                '\t' => chars.extend(std::iter::repeat(' ').take(TAB - chars.len() % TAB)),
                c => chars.push(c),
            }
        }
        let indent = chars.iter().take_while(|&&c| c == ' ').count();
        let hang = (CODE_MARGIN + indent + 2).min(self.cols / 2);
        self.col = CODE_MARGIN + indent.min(self.cols / 2);
        for &c in &chars[indent..] {
            if self.col >= self.cols {
                self.line += 1;
                self.col = hang;
            }
            if c == ' ' {
                self.col += 1;
            } else {
                self.push(c, true);
            }
        }
        self.words += chars[indent..].split(|&c| c == ' ').filter(|w| !w.is_empty()).count();
        self.line += 1;
        self.col = 0;
    }
}
