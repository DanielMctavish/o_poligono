//! Depois de gravar o .css ou o .html de um site: o CSS chega mesmo na página? Um arquivo que nenhum HTML liga,
//! ou com classes que não existem no HTML, não muda nada na tela, e o modelo precisa saber disso.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn check(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let Some(dir) = path.parent() else { return String::new() };
    // projeto com package.json (React, Vite...): o CSS entra pelo JS (import), não por <link>
    if !matches!(ext, "css" | "html") || dir.ancestors().take(3).any(|a| a.join("package.json").is_file()) {
        return String::new();
    }
    let pages = pages(dir);
    let mut out = String::new();
    if ext == "css" {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let linked: Vec<&(PathBuf, String)> = pages.iter().filter(|(_, t)| links(t).iter().any(|h| h.ends_with(name))).collect();
        if pages.is_empty() {
            return out;
        }
        if linked.is_empty() {
            out.push_str(&format!("\nCSS NÃO APLICADO: nenhum .html liga {name}, então ele não muda nada na tela. Ponha \
                <link rel=\"stylesheet\" href=\"{name}\"> no <head> do HTML (editar_arquivo), e tire do <style> do HTML as \
                regras velhas que brigam com ele."));
        }
        let css = std::fs::read_to_string(path).unwrap_or_default();
        let html: String = if linked.is_empty() { pages.iter().map(|(_, t)| t.as_str()).collect() } else { linked.iter().map(|(_, t)| t.as_str()).collect() };
        out.push_str(&unmatched(&css, &html));
        if !linked.is_empty() && linked.iter().any(|(_, t)| t.contains("<style")) {
            out.push_str("\nATENÇÃO: o HTML também tem um <style> próprio; regras dele sobre os mesmos elementos podem anular as do arquivo.");
        }
    } else {
        let html = std::fs::read_to_string(path).unwrap_or_default();
        for h in links(&html).into_iter().filter(|h| !h.starts_with("http") && !h.starts_with("//")) {
            if !dir.join(&h).is_file() {
                out.push_str(&format!("\nCSS NÃO APLICADO: o HTML liga {h}, mas esse arquivo não existe na pasta."));
            }
        }
    }
    out
}

/// Fatos do HTML, para o modelo não afirmar o contrário ("já está semântico"): o que falta
/// de estrutura e de acessibilidade. Vazio se não for .html.
pub fn audit(path: &Path) -> String {
    if path.extension().is_none_or(|e| e != "html") {
        return String::new();
    }
    let Ok(html) = std::fs::read_to_string(path) else { return String::new() };
    let low = html.to_lowercase();
    let count = |tag: &str| low.matches(&format!("<{tag}")).count();
    let tag = |t: &str| low.matches(&format!("<{t}>")).count() + low.matches(&format!("<{t} ")).count();
    let mut bad = Vec::new();
    let missing: Vec<&str> = ["header", "nav", "main", "footer"].into_iter().filter(|t| tag(t) == 0).collect();
    if !missing.is_empty() {
        bad.push(format!("sem <{}>", missing.join(">, <")));
    }
    let divs = tag("div");
    if divs >= 6 && tag("section") + tag("article") == 0 {
        bad.push(format!("{divs} <div> e nenhum <section>/<article>"));
    }
    match tag("h1") {
        0 => bad.push("nenhum <h1>".into()),
        1 => {}
        n => bad.push(format!("{n} <h1> (o normal é 1)")),
    }
    if low.contains("<html") && !low.split("<html").nth(1).unwrap_or("").split('>').next().unwrap_or("").contains("lang=") {
        bad.push("<html> sem lang".into());
    }
    if !low.contains("name=\"viewport\"") {
        bad.push("sem <meta name=\"viewport\">".into());
    }
    let imgs = low.split("<img").skip(1).filter(|t| !t.split('>').next().unwrap_or("").contains("alt=")).count();
    if imgs > 0 {
        bad.push(format!("{imgs} <img> sem alt"));
    }
    let fields = low.split("<input").skip(1).filter(|t| {
        let t = t.split('>').next().unwrap_or("");
        !["hidden", "submit", "button"].iter().any(|k| t.contains(&format!("type=\"{k}\"")))
    }).count() + count("textarea") + count("select");
    if fields > tag("label") {
        bad.push(format!("{fields} campos de formulário e {} <label>", tag("label")));
    }
    if bad.is_empty() {
        "\nAUDITORIA HTML (fatos do arquivo): estrutura semântica ok (header, nav, main, footer; um h1; lang; viewport).".into()
    } else {
        format!("\nAUDITORIA HTML (fatos do arquivo, não diga o contrário): {}.", bad.join("; "))
    }
}

/// Páginas .html da pasta (e da de cima, para css/ ou styles/), com o texto.
fn pages(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for d in [Some(dir), dir.parent().filter(|_| dir.join("index.html").is_file() == false)].into_iter().flatten() {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for p in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "html")) {
            if let Ok(t) = std::fs::read_to_string(&p) {
                out.push((p, t));
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

/// Os href de <link ... stylesheet ...>.
fn links(html: &str) -> Vec<String> {
    html.split("<link").skip(1).filter_map(|tag| {
        let tag = tag.split('>').next()?;
        if !tag.contains("stylesheet") {
            return None;
        }
        let at = tag.find("href=")? + 5;
        let q = tag[at..].chars().next()?;
        let rest = &tag[at + 1..];
        Some(rest[..rest.find(q)?].to_string())
    }).collect()
}

/// Classes usadas nos seletores do CSS (fora dos blocos { }, sem comentários).
fn css_classes(css: &str) -> BTreeSet<String> {
    let mut clean = String::new();
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        clean.push_str(&rest[..i]);
        rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
    }
    clean.push_str(rest);
    let mut out = BTreeSet::new();
    let mut buf = String::new();
    for c in clean.chars() {
        match c {
            '{' => {
                if !buf.trim_start().starts_with('@') {
                    let b: Vec<char> = buf.chars().collect();
                    for (i, _) in b.iter().enumerate().filter(|(_, ch)| **ch == '.') {
                        let name: String = b[i + 1..].iter().take_while(|ch| ch.is_alphanumeric() || **ch == '-' || **ch == '_').collect();
                        if name.chars().next().is_some_and(|ch| ch.is_alphabetic() || ch == '_') {
                            out.insert(name);
                        }
                    }
                }
                buf.clear();
            }
            '}' | ';' => buf.clear(),
            _ => buf.push(c),
        }
    }
    out
}

/// Classes dos atributos class="..." do HTML.
fn html_classes(html: &str) -> BTreeSet<String> {
    html.split("class=").skip(1).filter_map(|s| {
        let q = s.chars().next()?;
        let rest = &s[1..];
        Some(rest[..rest.find(q)?].split_whitespace().map(String::from).collect::<Vec<_>>())
    }).flatten().collect()
}

/// A maioria das classes do CSS não existe no HTML? Então o CSS foi feito para outra página.
fn unmatched(css: &str, html: &str) -> String {
    let (want, have) = (css_classes(css), html_classes(html));
    let missing: Vec<&String> = want.iter().filter(|c| !have.contains(*c)).collect();
    if want.is_empty() || missing.len() * 2 < want.len() {
        return String::new();
    }
    let show = |v: Vec<&String>| v.iter().take(10).map(|c| format!(".{c}")).collect::<Vec<_>>().join(", ");
    format!("\nCSS NÃO APLICADO: {} de {} classes do CSS não existem no HTML ({}). O HTML usa: {}. Escreva o CSS para \
        as classes e tags que a página TEM (leia o HTML com ler_arquivo), ou mude o HTML para usar essas classes.",
        missing.len(), want.len(), show(missing), if have.is_empty() { "nenhuma classe, só tags".into() } else { show(have.iter().collect()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_sem_link_e_classes_de_outra_pagina() {
        let d = std::env::temp_dir().join(format!("o-poligono-style-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.html"), "<head><style>body{}</style></head><div class=\"introducao\"></div><div class=\"servicos\">").unwrap();
        std::fs::write(d.join("styles.css"), "/* .x */ :root{--a:0.5rem} .card{padding:0.5rem} .card__header h2{margin:0} @media (min-width: 30rem){.card{}}").unwrap();
        let r = check(&d.join("styles.css"));
        assert!(r.contains("nenhum .html liga styles.css"), "{r}");
        assert!(r.contains(".card, .card__header") && r.contains(".introducao"), "{r}");
        std::fs::write(d.join("index.html"), "<head><link rel=\"stylesheet\" href=\"styles.css\"></head><div class=\"card\"><p class='card__header'>").unwrap();
        assert_eq!(check(&d.join("styles.css")), "");
        std::fs::write(d.join("index.html"), "<link href=\"css/site.css\" rel=\"stylesheet\">").unwrap();
        assert!(check(&d.join("index.html")).contains("css/site.css"));
        std::fs::write(d.join("e.html"), "<html><body><div><div>x</div><div></div><div></div><div></div><div></div></div><input id=a></body></html>").unwrap();
        let a = audit(&d.join("e.html"));
        assert!(a.contains("sem <header>, <nav>, <main>, <footer>") && a.contains("6 <div>") && a.contains("sem lang") && a.contains("1 campos"), "{a}");
        std::fs::write(d.join("ok.html"), "<html lang=\"pt-BR\"><meta name=\"viewport\"><header><nav></nav></header><main><h1>x</h1></main><footer></footer></html>").unwrap();
        assert!(audit(&d.join("ok.html")).contains("ok"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
