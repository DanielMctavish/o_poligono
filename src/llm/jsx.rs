//! Confere um arquivo React depois de gravado ou editado: componentes usados
//! em JSX (`<Modal />`) e hooks (`useState(`) que não foram importados nem
//! declarados. O `vite build` não acusa isso, e a tela fica branca no navegador.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Roda `vite build` no projeto do arquivo (se for um projeto Vite) e devolve o resultado em uma linha.
pub fn build(path: &Path) -> String {
    let Some(root) = path.ancestors().skip(1).find(|d| d.join("package.json").is_file()) else { return String::new() };
    let pkg = std::fs::read_to_string(root.join("package.json")).unwrap_or_default();
    if !pkg.contains("\"vite\"") || !root.join("node_modules/.bin/vite").exists() {
        return String::new();
    }
    let log = std::env::temp_dir().join(format!("o-poligono-build-{}.log", std::process::id()));
    let Ok(out) = std::fs::File::create(&log) else { return String::new() };
    let child = Command::new(root.join("node_modules/.bin/vite"))
        .args(["build", "--logLevel", "error", "--outDir", "node_modules/.o-poligono-build", "--emptyOutDir"])
        .current_dir(root).stdin(Stdio::null()).stdout(out.try_clone().map_or(Stdio::null(), Stdio::from)).stderr(Stdio::from(out))
        .spawn();
    let Ok(mut child) = child else { return String::new() };
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if start.elapsed() < Duration::from_secs(60) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                break None;
            }
        }
    };
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_file(&log);
    match status {
        Some(st) if st.success() => " BUILD OK (vite build passou).".into(),
        Some(_) => {
            let err: String = text.lines().filter(|l| !l.trim().is_empty()).take(12).collect::<Vec<_>>().join("\n");
            let err: String = err.chars().take(900).collect();
            format!(" BUILD FALHOU (vite build), o projeto está QUEBRADO:\n{err}\nLeia o trecho com ler_arquivo e corrija \
                     com editar_arquivo (se ainda falta uma edição planejada, faça-a). Não diga que terminou com o build falhando.")
        }
        None => String::new(),
    }
}

/// Aviso para o modelo (vazio quando está tudo declarado ou não é JS/TS).
pub fn check(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !matches!(ext, "jsx" | "tsx" | "js" | "ts") {
        return String::new();
    }
    let Ok(body) = std::fs::read_to_string(path) else { return String::new() };
    let declared = declared(&body);
    let mut missing: Vec<String> = Vec::new();
    for (name, hook) in used(&body) {
        let known = declared.contains(&name) || (!hook && free(&body, &name));
        if !known && !missing.contains(&name) {
            missing.push(name);
        }
    }
    if missing.is_empty() {
        return String::new();
    }
    format!(
        " ATENÇÃO: {} usa {} sem import nem declaração (a tela fica branca). Acrescente o import no topo \
         (ex.: import {{ useState }} from 'react'; import Modal from './components/Modal') ou declare o estado \
         (const [valor, setValor] = useState(...)) com editar_arquivo.",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("o arquivo"),
        missing.join(", ")
    )
}

fn ident(s: &str) -> String {
    s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$').collect()
}

/// Nomes importados (`import X, { a, b as c } from`) e declarados (function/const/let/var/class).
fn declared(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("import ") {
        let seg = &rest[i + 7..];
        let end = seg.find(" from").or_else(|| seg.find(';')).unwrap_or(seg.len().min(300));
        out.extend(seg[..end].split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$')).filter(|w| !w.is_empty()).map(str::to_string));
        rest = &seg[end..];
    }
    for kw in ["function ", "const ", "let ", "var ", "class "] {
        let mut rest = body;
        while let Some(i) = rest.find(kw) {
            rest = &rest[i + kw.len()..];
            let t = rest.trim_start();
            if let Some(close) = t.strip_prefix(['[', '{']).and_then(|r| r.find([']', '}']).map(|e| &r[..e])) {
                // const [valor, setValor] / const { a, b: c }
                out.extend(close.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$')).filter(|w| !w.is_empty()).map(str::to_string));
            } else if !ident(t).is_empty() {
                out.push(ident(t));
            }
        }
    }
    out
}

/// Componentes (`<Nome`), hooks (`useAlgo(`) e setters (`setAlgo(`) usados; `true` = precisa estar declarado.
fn used(body: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for (i, _) in body.match_indices('<') {
        let name = ident(&body[i + 1..]);
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            out.push((name, false));
        }
    }
    for (i, _) in body.match_indices("set") {
        let before = body[..i].chars().next_back().unwrap_or(' ');
        let name = ident(&body[i..]);
        let setter = name.len() > 3 && name[3..].starts_with(|c: char| c.is_ascii_uppercase());
        if setter && !(before.is_ascii_alphanumeric() || before == '_' || before == '.') && body[i + name.len()..].starts_with('(') {
            out.push((name, true));
        }
    }
    for (i, _) in body.match_indices("use") {
        let before = body[..i].chars().next_back().unwrap_or(' ');
        let name = ident(&body[i..]);
        let hook = name.len() > 3 && name[3..].starts_with(|c: char| c.is_ascii_uppercase());
        if hook && !(before.is_ascii_alphanumeric() || before == '_' || before == '.') && body[i + name.len()..].starts_with('(') {
            out.push((name, true));
        }
    }
    out
}

/// O nome aparece fora de uma tag (ex.: parâmetro `({ Icone })`): então vem de algum lugar.
fn free(body: &str, name: &str) -> bool {
    body.match_indices(name).any(|(i, _)| {
        let before = body[..i].chars().next_back().unwrap_or(' ');
        let after = body[i + name.len()..].chars().next().unwrap_or(' ');
        before != '<' && before != '/' && !before.is_ascii_alphanumeric() && !after.is_ascii_alphanumeric()
    })
}

#[cfg(test)]
mod tests {
    fn run(src: &str) -> String {
        let p = std::env::temp_dir().join(format!("jsx-teste-{}.jsx", src.len()));
        std::fs::write(&p, src).unwrap();
        let r = super::check(&p);
        let _ = std::fs::remove_file(&p);
        r
    }

    #[test]
    fn acusa_o_que_falta() {
        let r = run("export default function App() {\n  const [a, setA] = useState(0);\n  return <div><Modal aberto={a} /></div>;\n}\n");
        assert!(r.contains("Modal") && r.contains("useState"), "{r}");
    }

    #[test]
    fn acusa_setter_sem_estado() {
        let r = run("import { useState } from 'react'\nexport default function App() {\n  const [itens] = useState([]);\n  return <button onClick={() => setItens([])}>x</button>;\n}\n");
        assert!(r.contains("setItens"), "{r}");
    }

    #[test]
    fn aceita_imports_e_declaracoes() {
        let src = "import { useState, useEffect as uE } from 'react';\nimport Modal from './Modal';\nimport {\n  Link,\n  Routes\n} from 'react-router';\n\
                   function Item({ Icone }) { return <li><Icone /></li>; }\nconst Ctx = createContext();\n\
                   export default function App() {\n  const [a] = useState(0); uE(() => {}, []);\n  return <Ctx.Provider value={a}><Routes /><Link /><Modal /><Item /></Ctx.Provider>;\n}\n";
        assert_eq!(run(src), "");
    }
}
