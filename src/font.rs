//! Fonte bitmap 5×7 em maiúsculas, com acentos do português, e o layout de
//! texto em várias linhas centralizadas (para as partículas).

/// Linhas de uma célula: 2 para o acento, 7 da letra, 1 para a cedilha.
pub const ROWS: usize = 10;
const LINE_GAP: usize = 3; // linhas vazias entre linhas de texto

fn base(c: char) -> Option<[&'static str; 7]> {
    Some(match c {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        '0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
        '1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        '3' => ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        '5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
        '6' => [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."],
        '7' => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
        '8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        '9' => [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."],
        '.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
        ',' => [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."],
        '!' => ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
        '?' => [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
        ':' => [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."],
        ';' => [".....", ".##..", ".##..", ".....", ".##..", "..#..", ".#..."],
        '-' => [".....", ".....", ".....", ".###.", ".....", ".....", "....."],
        '\'' => ["..#..", "..#..", ".....", ".....", ".....", ".....", "....."],
        '"' => [".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."],
        '(' => ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
        ')' => [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
        '/' => ["....#", "...#.", "...#.", "..#..", ".#...", ".#...", "#...."],
        '+' => [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
        '=' => [".....", ".....", "#####", ".....", "#####", ".....", "....."],
        '%' => ["##..#", "##.#.", "...#.", "..#..", ".#...", ".#.##", "#..##"],
        _ => return None,
    })
}

/// Separa a letra do acento: 'Ã' → ('A', til).
fn split_accent(c: char) -> (char, Option<[&'static str; 2]>, bool) {
    const ACUTE: [&str; 2] = ["...#.", "..#.."];
    const GRAVE: [&str; 2] = [".#...", "..#.."];
    const CIRC: [&str; 2] = ["..#..", ".#.#."];
    const TILDE: [&str; 2] = [".##.#", "#..#."];
    const UMLAUT: [&str; 2] = [".#.#.", "....."];
    match c {
        'Á' => ('A', Some(ACUTE), false),
        'À' => ('A', Some(GRAVE), false),
        'Â' => ('A', Some(CIRC), false),
        'Ã' => ('A', Some(TILDE), false),
        'Ä' => ('A', Some(UMLAUT), false),
        'É' => ('E', Some(ACUTE), false),
        'È' => ('E', Some(GRAVE), false),
        'Ê' => ('E', Some(CIRC), false),
        'Í' => ('I', Some(ACUTE), false),
        'Ó' => ('O', Some(ACUTE), false),
        'Ô' => ('O', Some(CIRC), false),
        'Õ' => ('O', Some(TILDE), false),
        'Ú' => ('U', Some(ACUTE), false),
        'Ü' => ('U', Some(UMLAUT), false),
        'Ç' => ('C', None, true),
        'Ñ' => ('N', Some(TILDE), false),
        _ => (c, None, false),
    }
}

/// Largura da letra em pixels da fonte e os pixels acesos (coluna, linha).
fn glyph(c: char) -> (usize, Vec<(usize, usize)>) {
    if c == ' ' {
        return (3, Vec::new());
    }
    let (b, accent, cedilla) = split_accent(c);
    let rows = base(b).unwrap_or_else(|| base('?').unwrap_or([""; 7]));
    let mut px = Vec::new();
    let mut put = |pattern: &str, row: usize| {
        px.extend(pattern.chars().enumerate().filter(|&(_, ch)| ch == '#').map(|(col, _)| (col, row)));
    };
    for (r, line) in rows.iter().enumerate() {
        put(line, r + 2);
    }
    if let Some(a) = accent {
        put(a[0], 0);
        put(a[1], 1);
    }
    if cedilla {
        put("..##.", 9);
    }
    (5, px)
}

/// Maiúsculas (com acento) e quebra em linhas de até `max_chars` letras.
fn wrap(text: &str, max_chars: usize) -> Vec<Vec<char>> {
    let mut lines: Vec<Vec<char>> = vec![Vec::new()];
    for word in text.split_whitespace() {
        let word: Vec<char> = word.chars().flat_map(char::to_uppercase).collect();
        for piece in word.chunks(max_chars) {
            let line = lines.last_mut().expect("sempre há uma linha");
            if !line.is_empty() && line.len() + 1 + piece.len() > max_chars {
                lines.push(piece.to_vec());
            } else {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.extend_from_slice(piece);
            }
        }
    }
    lines
}

/// Pixels do texto em unidades da fonte, cada linha centralizada.
/// Devolve (pixels, largura total, altura total).
pub fn layout(text: &str, max_chars: usize) -> (Vec<(f64, f64)>, f64, f64) {
    let lines: Vec<Vec<(usize, Vec<(usize, usize)>)>> =
        wrap(text, max_chars).iter().map(|l| l.iter().map(|&c| glyph(c)).collect()).collect();
    let width_of = |l: &[(usize, Vec<(usize, usize)>)]| l.iter().map(|g| g.0 + 1).sum::<usize>().saturating_sub(1);
    let total_w = lines.iter().map(|l| width_of(l)).max().unwrap_or(0).max(1);
    let mut out = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let mut x = (total_w - width_of(line)) / 2;
        let y = li * (ROWS + LINE_GAP);
        for (w, px) in line {
            out.extend(px.iter().map(|&(c, r)| ((x + c) as f64, (y + r) as f64)));
            x += w + 1;
        }
    }
    let total_h = lines.len() * (ROWS + LINE_GAP) - LINE_GAP;
    (out, total_w as f64, total_h as f64)
}
