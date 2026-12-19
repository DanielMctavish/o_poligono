//! Algoritmos de texto da busca: normalização, consultas com operadores
//! lógicos, ranqueamento BM25 (o mesmo dos buscadores clássicos), extração do
//! texto de páginas HTML e divisão em trechos.

use std::collections::HashMap;

const STOP: &[&str] = &[
    "de", "do", "da", "dos", "das", "que", "em", "um", "uma", "uns", "umas", "para", "pra", "com", "no", "na",
    "nos", "nas", "os", "as", "ao", "aos", "por", "se", "eu", "voce", "ele", "ela", "isso", "isto", "esse", "essa",
    "este", "esta", "como", "qual", "quais", "quando", "onde", "mais", "mas", "ou", "sobre", "ser", "tem", "ter",
    "the", "to", "of", "and", "in", "is", "it", "for", "on", "with", "what", "how", "are", "be", "an", "or", "this",
    "that", "by", "from", "at", "as", "me", "meu", "minha", "nao", "sim", "ja", "muito", "pelo", "pela", "sao",
];

/// Minúsculas e sem acento.
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Palavras relevantes (sem as vazias como "de", "the"). `_` fica dentro da
/// palavra (nomes de código como `read_to_string`).
pub fn tokens(s: &str) -> Vec<String> {
    words(s).iter().map(|w| stem(w)).collect()
}

/// As palavras inteiras (minúsculas, sem acento, sem as vazias): para mandar
/// às fontes de busca e para casar listas de palavras-chave.
pub fn words(s: &str) -> Vec<String> {
    normalize(s)
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.len() >= 2 && !STOP.contains(w))
        .map(str::to_string)
        .collect()
}

/// Radical simples (português e um pouco de inglês): tira plural, sufixos
/// verbais e a vogal final, para "mover/move", "erros/erro", "closures/closure"
/// casarem. Aplicado igual nos dois lados da busca, só precisa ser consistente.
fn stem(w: &str) -> String {
    if w.len() <= 3 || w.chars().any(|c| c.is_ascii_digit() || c == '_') {
        return w.to_string();
    }
    const SUFFIXES: &[&str] = &[
        "amente", "mente", "coes", "cao", "ando", "endo", "indo", "aram", "eram", "ados", "adas", "idos", "idas",
        "ado", "ada", "ido", "ida", "ar", "er", "ir", "es", "s",
    ];
    let mut s = w;
    for suf in SUFFIXES {
        if let Some(rest) = s.strip_suffix(suf) {
            if rest.len() >= 3 {
                s = rest;
                break;
            }
        }
    }
    if s.len() > 3 && s.ends_with(['a', 'e', 'o']) {
        s = &s[..s.len() - 1];
    }
    s.to_string()
}

/// Consulta com operadores: `"frase exata"`, `-excluir`, `A OR B`, `site:x`,
/// `intitle:x`, `filetype:x`. Os termos comuns são combinados (E lógico suave:
/// mais termos casados, melhor posição).
#[derive(Default, Debug)]
pub struct Query {
    pub terms: Vec<String>, // radicais, para o ranking
    pub words: Vec<String>, // as mesmas palavras inteiras, para as fontes
    pub phrases: Vec<String>,
    pub exclude: Vec<String>,
    pub site: Option<String>,
    pub intitle: Vec<String>,
}

impl Query {
    pub fn parse(q: &str) -> Self {
        let mut out = Query::default();
        let mut rest = String::new();
        let mut parts = q.split('"');
        while let Some(outside) = parts.next() {
            rest.push_str(outside);
            rest.push(' ');
            if let Some(inside) = parts.next() {
                let p = normalize(inside.trim());
                if !p.is_empty() {
                    out.terms.extend(tokens(&p));
                    out.words.extend(words(&p));
                    out.phrases.push(p);
                }
            }
        }
        for w in rest.split_whitespace() {
            if w == "OR" || w == "AND" || w == "|" {
                continue; // alternativas: qualquer termo pontua (BM25 já é um OU ponderado)
            } else if let Some(x) = w.strip_prefix('-').filter(|x| !x.is_empty()) {
                out.exclude.extend(words(x)); // inteiras: vão para as fontes
            } else if let Some(x) = w.strip_prefix("site:") {
                out.site = Some(x.trim_start_matches("www.").to_lowercase());
            } else if let Some(x) = w.strip_prefix("intitle:") {
                out.intitle.extend(words(x));
                out.terms.extend(tokens(x));
                out.words.extend(words(x));
            } else if !w.contains(':') {
                out.terms.extend(tokens(w));
                out.words.extend(words(w));
            }
        }
        out
    }
}

/// BM25 (k1 = 1,2; b = 0,75) dos `docs` para os `terms`. Bônus para frases
/// exatas; docs com palavra excluída ficam de fora. Devolve (índice, nota) em
/// ordem decrescente, sem os que não casaram nada.
pub fn rank(terms: &[String], phrases: &[String], exclude: &[String], docs: &[String]) -> Vec<(usize, f64)> {
    let toks: Vec<Vec<String>> = docs.iter().map(|d| tokens(d)).collect();
    let n = toks.len().max(1) as f64;
    let avg = toks.iter().map(Vec::len).sum::<usize>() as f64 / n;
    let mut df: HashMap<&str, f64> = HashMap::new();
    for t in toks.iter() {
        let mut seen: Vec<&str> = t.iter().map(String::as_str).collect();
        seen.sort_unstable();
        seen.dedup();
        for w in seen {
            *df.entry(w).or_default() += 1.0;
        }
    }
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if exclude.iter().any(|x| t.contains(&stem(x))) {
            continue;
        }
        let mut tf: HashMap<&str, f64> = HashMap::new();
        for w in t {
            *tf.entry(w.as_str()).or_default() += 1.0;
        }
        let len = t.len() as f64;
        let mut score = 0.0;
        let mut distinct = std::collections::HashSet::new();
        for q in terms {
            let Some(&f) = tf.get(q.as_str()) else { continue };
            distinct.insert(q);
            let d = df.get(q.as_str()).copied().unwrap_or(0.0);
            let idf = ((n - d + 0.5) / (d + 0.5) + 1.0).ln();
            score += idf * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * len / avg.max(1.0)));
        }
        if !phrases.is_empty() {
            let norm = normalize(&docs[i]);
            score += 2.5 * phrases.iter().filter(|p| norm.contains(p.as_str())).count() as f64;
        }
        // cobertura: casar mais termos diferentes vale mais que repetir um só
        score *= 1.0 + distinct.len() as f64 / terms.len().max(1) as f64;
        if score > 0.0 {
            out.push((i, score));
        }
    }
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// Texto legível de uma página HTML: tira scripts, estilos e menus, quebra
/// linha nos blocos e decodifica as entidades comuns.
pub fn html_text(html: &str) -> String {
    const SKIP: &[&str] = &["script", "style", "noscript", "svg", "head", "nav", "footer", "form", "iframe"];
    const BLOCK: &[&str] = &["p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "pre", "section", "article", "td"];
    let mut out = String::with_capacity(html.len() / 3);
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else { break };
        let inner = &rest[1..gt];
        let closing = inner.starts_with('/');
        let name = inner.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let name = name.to_ascii_lowercase();
        rest = &rest[gt + 1..];
        if !closing && !inner.ends_with('/') && SKIP.contains(&name.as_str()) {
            // pula o conteúdo inteiro até o fechamento (sem diferenciar maiúsculas)
            rest = find_ci(rest, &format!("</{name}")).map_or("", |i| &rest[i..]);
            continue;
        }
        if BLOCK.contains(&name.as_str()) {
            out.push('\n');
        } else {
            out.push(' ');
        }
    }
    out.push_str(rest); // o texto depois da última tag (ou tudo, se não houver tag)
    let text = decode(&out);
    let mut clean = String::with_capacity(text.len());
    for line in text.lines() {
        let l = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() {
            clean.push_str(&l);
            clean.push('\n');
        }
    }
    clean
}

/// Posição de `needle` (ASCII, minúsculo) em `hay`, sem diferenciar maiúsculas.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    (0..h.len().saturating_sub(n.len() - 1)).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let Some(e) = end else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..e];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            "middot" => Some('·'),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "hellip" => Some('…'),
            "lsquo" | "rsquo" => Some('\''),
            "ldquo" | "rdquo" | "laquo" | "raquo" => Some('"'),
            "copy" => Some('©'),
            "deg" => Some('°'),
            "euro" => Some('€'),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Divide em trechos de ~`size` letras, respeitando parágrafos e frases.
pub fn passages(text: &str, size: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for para in text.lines().filter(|l| l.trim().len() > 1) {
        let pieces: Vec<&str> = if para.len() > size * 2 { para.split_inclusive(". ").collect() } else { vec![para] };
        for piece in pieces {
            if !cur.is_empty() && cur.len() + piece.len() > size {
                out.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(piece.trim());
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
