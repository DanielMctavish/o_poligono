//! O que a pergunta pede, antes de chamar a LLM: se é uma TAREFA (mexer em
//! arquivos, rodar coisas: aí entram as ferramentas do terminal) ou uma
//! pergunta (só texto); de que ASSUNTO é (para buscar lições só na pasta
//! certa de skills/); e se cita um PROJETO (o mapa dele já vai junto, para o
//! modelo não gastar passos descobrindo onde estão as coisas).

use std::path::{Path, PathBuf};

use super::text;

pub struct Scope {
    pub task: bool,
    /// Pastas de `skills/dev/` que valem para a pergunta (vazio = todas as lições).
    pub domains: Vec<&'static str>,
    pub project: Option<PathBuf>,
}

/// Verbos de pedido e palavras de lugar que indicam trabalho no computador.
const ACTION: &[&str] = &[
    "crie", "cria", "criar", "edite", "edita", "editar", "altere", "altera", "alterar", "mude", "muda", "mudar",
    "troque", "troca", "trocar", "adicione", "adiciona", "adicionar", "acrescente", "coloque", "coloca", "colocar",
    "remova", "remove", "remover", "apague", "apaga", "apagar", "exclua", "exclui", "excluir", "delete", "deleta",
    "rode", "roda", "rodar", "execute", "executa", "executar", "instale", "instala", "instalar", "abra", "abre",
    "abrir", "inicie", "inicia", "iniciar", "suba", "sobe", "corrija", "corrige", "corrigir", "conserte", "conserta",
    "implemente", "implementa", "implementar", "refatore", "refatora", "salve", "salva", "salvar", "gere", "gera", "gerar",
    "monte", "monta", "montar", "liste", "lista", "listar", "mostre", "pare", "parar", "renomeie", "mova", "copie",
    "baixe", "compile", "teste", "testar", "confira", "verifique", "faca", "faz", "fazer", "configure", "integre",
    "extraia", "converta", "deixa", "deixe", "deixar", "melhora", "melhore", "melhorar", "estiliza", "estilize",
    "estilizar", "ajusta", "ajuste", "ajustar", "arruma", "arrume", "atualiza", "atualize", "modifica", "modifique",
    "aplica", "aplique", "refaz", "refaca", "escreva", "escreve", "escrever", "construa", "constroi", "construir",
    "desenvolva", "desenvolve", "desenvolver", "codifique", "codifica", "programe", "programa", "prepare", "prepara",
    "bota", "bote", "botar", "poe", "ponha", "joga", "jogue", "jogar", "manda", "mande", "quero", "preciso",
    "personalize", "transforme", "embeleze", "reescreva",
];
const PLACE: &[&str] = &[
    "arquivo", "arquivos", "pasta", "pastas", "terminal", "projeto", "desktop", "computador", "servidor", "navegador",
    "localhost", "diretorio", "app", "aplicacao", "api", "backend", "frontend", "front", "site", "web", "webapp",
    "loja", "portfolio", "portifolio", "dashboard", "calculadora", "jogo", "script", "programa", "sistema", "crud",
    "repositorio", "comando", "pagina", "paginas", "landing", "tela", "telas", "html", "htm", "css", "index",
    "layout", "visual", "codigo", "componente", "formulario", "secao", "estilizacao", "estilo", "design", "cores",
    "fonte", "botao", "cabecalho", "rodape", "menu", "hero", "navbar", "card", "cards", "banner", "depoimentos",
    "precos", "modal", "botoes", "maquina", "pc", "disco", "downloads", "documentos", "documents",
];
/// Crítica ao que foi feito ("ficou simples", "tá feio"): é um pedido para melhorar ou corrigir.
const VERDICT: &[&str] = &[
    "simples", "feio", "feia", "ruim", "basico", "basica", "pobre", "graca", "quebrado", "quebrada", "errado",
    "errada", "bugado", "bugada", "estranho", "estranha", "horrivel", "cru", "crua", "generico", "generica", "sumiu",
    "desalinhado", "desalinhada", "torto", "torta", "apagado", "apagada", "pequeno", "pequena", "grande", "escuro",
];

/// Palavras que apontam o assunto (pasta em skills/dev/).
const DOMAINS: &[(&str, &[&str])] = &[
    ("react", &["react", "reactjs", "jsx", "tsx", "usestate", "useeffect", "usememo", "usecallback", "usereducer",
        "usecontext", "useref", "hook", "hooks", "componente", "componentes", "props", "vite", "nextjs", "redux",
        "zustand", "vitest"]),
    ("node", &["node", "nodejs", "express", "npm", "fastify", "require", "commonjs", "middleware", "jwt", "bcrypt",
        "multer", "sqlite", "prisma", "postgres", "mysql", "mongoose", "mongodb", "eventemitter", "stream", "streams",
        "dotenv", "worker_threads"]),
    ("css", &["css", "flexbox", "flex", "grid", "tailwind", "seletor", "seletores", "estilo", "estilos", "estilizar",
        "estilizacao", "centralizar", "responsivo", "responsiva", "animacao", "animacoes", "cor", "cores", "sass",
        "scss", "breakpoint", "layout"]),
    ("html", &["html", "semantica", "semantico", "semanticas", "tag", "tags", "formulario", "formularios", "input",
        "inputs", "label", "acessibilidade", "acessivel", "aria", "seo", "meta", "dialog", "details", "tabela"]),
    ("design", &["design", "ux", "ui", "bonito", "bonita", "bonitos", "bonitas", "chamativo", "chamativa", "moderno",
        "moderna", "profissional", "elegante", "landing", "hero", "cta", "paleta", "tipografia", "visual",
        "identidade", "simples", "feio", "feia", "basico", "basica", "sofisticado", "sofisticada", "premium"]),
    ("rust", &["rust", "cargo", "borrow", "ownership", "trait", "traits", "lifetime", "lifetimes", "crate", "crates",
        "tokio", "serde", "rustc", "clippy"]),
];

/// A pasta do projeto em que a última tarefa mexeu de verdade (gravou, editou ou subiu servidor):
/// "adicione uma seção no frontend" depois continua nela, sem procurar de novo.
pub static LAST_PROJECT: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Lembra o projeto de `path` (um arquivo ou uma pasta): a pasta acima com package.json/.git/requirements.
pub fn touched(path: &Path) {
    let dir = if path.is_dir() { path } else { match path.parent() { Some(p) => p, None => return } };
    let marks = ["package.json", ".git", "requirements.txt", "pyproject.toml", "Cargo.toml"];
    let root = dir.ancestors().take(5).find(|d| marks.iter().any(|m| d.join(m).exists())).unwrap_or(dir);
    let (desk, home) = (super::os::desktop(), super::os::home());
    if root == desk || root == home || !root.starts_with(&home) {
        return;
    }
    if let Ok(mut l) = LAST_PROJECT.lock() {
        *l = Some(root.to_path_buf());
    }
}

/// Uma pasta da área de trabalho citada pelo nome ("o cadastro-materiais").
fn named(question: &str) -> Option<PathBuf> {
    let q = question.to_lowercase();
    std::fs::read_dir(super::os::desktop()).ok()?.flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path()))
        .filter(|(n, _)| n.chars().count() >= 5 && !n.starts_with('.') && n != "poligono")
        .find(|(n, _)| q.contains(n.as_str()))
        .map(|(_, p)| p)
}

pub fn of(question: &str, history: &[(String, String)]) -> Scope {
    let words = text::words(question);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let mut project = path_in(question).filter(|p| p.is_dir());
    let q = text::normalize(question);
    // "como criar um arquivo em node?" é pergunta; "crie pra mim" / "no meu projeto" é pedido
    let asks = ["como ", "o que ", "qual ", "quais ", "por que ", "porque ", "quando ", "onde ", "existe ", "da pra "]
        .iter().any(|a| q.trim_start().starts_with(a));
    let mine = ["pra mim", "para mim", "no meu", "na minha", "nos meus", "nas minhas"].iter().any(|m| q.contains(m));
    let explicit_local = q.contains("area de trabalho")
        || has(&["desktop", "computador", "pasta", "diretorio", "arquivo", "arquivos", "terminal", "maquina", "pc", "downloads", "documentos", "documents"]);
    let has_place = has(PLACE) || explicit_local;
    let can_do = q.trim_start().starts_with("da pra ");
    let mut task = project.is_some() || question.contains("~/")
        || (has(ACTION) && has_place && (!asks || mine || (can_do && explicit_local)))
        || (has(VERDICT) && has_place && !asks) || q.contains("nao funciona") || q.contains("nao abre") || q.contains("nao abriu");
    // "sim", "pode rodar", "e agora?" ou "deixa ela mais bonita": continua a tarefa anterior
    let before = history.last().is_some_and(|(q, _)| of(q, &[]).task);
    if !task && before && (!asks || mine) && (words.len() <= 6 || has(ACTION) || has(VERDICT)) {
        task = true;
    }
    // "edite o arquivo que você fez": o projeto é o citado na conversa recente
    if task && project.is_none() {
        project = named(question)
            .or_else(|| history.iter().rev().take(3).find_map(|(q, a)| path_in(a).or_else(|| path_in(q))).filter(|p| p.is_dir()))
            .or_else(|| if history.is_empty() { None } else { LAST_PROJECT.lock().ok()?.clone().filter(|p| p.is_dir()) });
    }
    let mut domains: Vec<&'static str> = DOMAINS.iter().filter(|(_, keys)| has(keys)).map(|(d, _)| *d).collect();
    if let Some(p) = &project {
        for d in stack(p) {
            if !domains.contains(&d) {
                domains.push(d);
            }
        }
    }
    if text::normalize(question).contains("event loop") && !domains.contains(&"node") {
        domains.push("node");
    }
    // design se faz com CSS: as lições de CSS valem junto
    if domains.contains(&"design") && !domains.contains(&"css") {
        domains.push("css");
    }
    Scope { task, domains, project }
}

/// O primeiro caminho citado (`~/Desktop/loja`, `/Users/...`), já resolvido.
fn path_in(question: &str) -> Option<PathBuf> {
    let edge = |c: char| matches!(c, ',' | '.' | ';' | ':' | '(' | ')' | '?' | '!' | '"' | '\'' | '`' | '*');
    let word = question.split_whitespace().map(|w| w.trim_matches(edge)).find(|w| w.starts_with("~/") || w.starts_with("/Users/") || w.starts_with("/home/"))?;
    let p = super::files::resolve(word);
    // "~/Desktop/loja/src/App.jsx": o projeto é a pasta
    Some(if p.is_file() { p.parent()?.to_path_buf() } else { p })
}

/// Raiz do projeto: a pasta (ou a de cima) com package.json ou Cargo.toml.
fn root(p: &Path) -> &Path {
    p.ancestors().take(4).find(|d| d.join("package.json").is_file() || d.join("Cargo.toml").is_file()).unwrap_or(p)
}

/// Assuntos que o próprio projeto revela (dependências do package.json, Cargo.toml).
fn stack(p: &Path) -> Vec<&'static str> {
    let r = root(p);
    if r.join("Cargo.toml").is_file() {
        return vec!["rust"];
    }
    let pkg = std::fs::read_to_string(r.join("package.json")).unwrap_or_default();
    let mut out = Vec::new();
    if pkg.is_empty() {
        // site estático: só HTML/CSS/JS na pasta
        let web = std::fs::read_dir(r).map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x == "html" || x == "css")));
        return if web.unwrap_or(false) { vec!["html", "css", "design"] } else { out };
    }
    if pkg.contains("\"react\"") {
        out.push("react");
    }
    if ["\"express\"", "\"fastify\"", "\"koa\"", "\"better-sqlite3\""].iter().any(|d| pkg.contains(d)) || (!pkg.is_empty() && out.is_empty()) {
        out.push("node");
    }
    out
}

/// O que a pasta é e como se roda, numa linha: o modelo escolhe a ferramenta por isto, sem adivinhar.
pub fn kind(dir: &Path) -> String {
    let r = root(dir);
    let at = |f: &str| r.join(f).is_file();
    if at("Cargo.toml") {
        return "projeto Rust (Cargo.toml): cargo build, cargo run".into();
    }
    if at("package.json") {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(r.join("package.json")).unwrap_or_default()).unwrap_or_default();
        let scripts: Vec<String> = v["scripts"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let run = ["dev", "start"].iter().find(|s| scripts.iter().any(|x| x == *s))
            .map_or("veja os scripts".to_string(), |s| format!("iniciar_servidor com npm run {s}"));
        let fresh = if r.join("node_modules").is_dir() { "" } else { "; ainda sem node_modules: npm install antes" };
        return format!("projeto Node (package.json){fresh}; para rodar: {run}");
    }
    if at("requirements.txt") || at("pyproject.toml") {
        return "projeto Python (requirements.txt/pyproject.toml): pip install -r requirements.txt, python3 <arquivo>".into();
    }
    let html = std::fs::read_dir(r).ok().and_then(|rd| {
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "html")).collect();
        v.sort_by_key(|p| !p.ends_with("index.html"));
        v.into_iter().next()
    });
    match html {
        Some(h) => format!("SITE ESTÁTICO (HTML/CSS/JS, sem package.json): NÃO use npm, yarn nem iniciar_servidor. Para ver: \
            abrir_no_navegador com {}. Para mudar: ler_arquivo e editar_arquivo.", super::files::pretty(&h)),
        None => "pasta sem projeto reconhecido (sem package.json, Cargo.toml nem .html)".into(),
    }
}

/// Recusa, antes de rodar, ferramenta de uma stack numa pasta que não é dela (npm sem package.json, cargo sem Cargo.toml).
pub fn misfit(cmd: &str, cwd: &Path) -> Option<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut dir = cwd.to_path_buf();
    for part in cmd.split("&&").flat_map(|p| p.split(';')) {
        let owned = words(part);
        let w: Vec<&str> = owned.iter().map(String::as_str).collect();
        let (file, wrong) = match w.as_slice() {
            ["cd", d, ..] => {
                let p = super::files::resolve(d);
                dir = if p.is_absolute() { p } else { dir.join(d) };
                continue;
            }
            [tool @ ("npm" | "yarn" | "pnpm" | "bun"), rest @ ..] => {
                let args: Vec<&&str> = rest.iter().filter(|a| !a.starts_with('-')).collect();
                let global = rest.iter().any(|a| *a == "-g" || *a == "--global");
                let wrong = match args.first().map(|a| **a) {
                    None => *tool == "yarn", // "yarn" sozinho instala
                    Some("install" | "i" | "ci") => args.len() == 1 && !global, // sem pacotes: instala o que o package.json pede
                    Some("run" | "start" | "test" | "dev" | "build" | "preview") => true,
                    _ => false,
                };
                ("package.json", wrong)
            }
            ["cargo", sub, ..] => ("Cargo.toml", matches!(*sub, "build" | "run" | "test" | "check")),
            _ => continue,
        };
        let found = dir.ancestors().take_while(|a| *a != home.as_path()).take(4).any(|a| a.join(file).is_file());
        if wrong && !found {
            return Some(format!("NÃO EXECUTADO: {} não tem {file}, então `{}` não serve aí. O que a pasta é: {}",
                super::files::pretty(&dir), part.trim(), kind(&dir)));
        }
    }
    None
}

/// As palavras de um comando como o shell as vê: aspas juntam ("Área de trabalho" é uma
/// palavra só) e somem; `\ ` é um espaço dentro da palavra.
pub fn words(cmd: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote, mut any) = (Vec::new(), String::new(), None, false);
    let mut chars = cmd.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '"' | '\'') => { quote = Some(c); any = true; }
            (Some(q), c) if c == q => quote = None,
            (None, '\\') => { if let Some(n) = chars.next() { cur.push(n); any = true; } }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
                any = false;
            }
            (_, c) => { cur.push(c); any = true; }
        }
    }
    if any || !cur.is_empty() { out.push(cur); }
    out
}

const SKIP: &[&str] = &["node_modules", ".git", "dist", "build", ".next", "target", ".vite", "coverage", ".cache"];

/// Mapa curto do projeto: as dependências e os arquivos (até 3 níveis).
pub fn map(p: &Path) -> String {
    let r = root(p);
    let mut out = format!("PROJETO CITADO: {}\nTIPO: {}\n", super::files::pretty(r), kind(r));
    if let Ok(pkg) = std::fs::read_to_string(r.join("package.json")) {
        let v: serde_json::Value = serde_json::from_str(&pkg).unwrap_or_default();
        let deps: Vec<String> = ["dependencies", "devDependencies"].iter()
            .flat_map(|k| v[*k].as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default())
            .collect();
        if !deps.is_empty() {
            out.push_str(&format!("dependências: {}\n", deps.join(", ")));
        }
        if let Some(s) = v["scripts"].as_object() {
            out.push_str(&format!("scripts: {}\n", s.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
    let mut files = Vec::new();
    walk(r, r, 0, &mut files);
    out.push_str("arquivos: ");
    out.push_str(&files.join(", "));
    let mut out: String = out.chars().take(1100).collect();
    out.push('\n');
    out
}

fn walk(d: &Path, r: &Path, level: usize, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if SKIP.contains(&name) || name.starts_with('.') || name == "package-lock.json" || out.len() >= 60 {
            continue;
        }
        if p.is_dir() {
            if level < 2 {
                walk(&p, r, level + 1, out);
            }
        } else {
            out.push(p.strip_prefix(r).unwrap_or(&p).display().to_string());
        }
    }
}

#[cfg(test)]
mod tests_words {
    #[test]
    fn aspas_juntam_o_caminho() {
        assert_eq!(super::words(r#"cd "/home/a/Área de trabalho/x" && ls"#), ["cd", "/home/a/Área de trabalho/x", "&&", "ls"]);
        assert_eq!(super::words(r"cd /home/a/Área\ de\ trabalho"), ["cd", "/home/a/Área de trabalho"]);
        let tmp = std::env::temp_dir().join("poligono teste scope");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("package.json"), "{}").unwrap();
        let cmd = format!("cd \"{}\" && npm install", tmp.display());
        assert_eq!(super::misfit(&cmd, std::path::Path::new("/")), None);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn continua_a_tarefa() {
        let h = vec![("abre a landing page do advogado no navegador".to_string(), "Abri `~/Desktop/x/index.html`.".to_string())];
        assert!(of("agora estiliza melhor ela", &h).task);
        assert!(of("deixa o cabeçalho com um degradê e os cards com sombra suave", &h).task);
        assert!(!of("o que é um degradê em css e como ele funciona nos navegadores?", &h).task);
        assert!(of("pode deixar a pagina mais bonita?", &[]).task);
        assert!(!of("o que é flexbox?", &[]).task);
        assert!(of("a estilização do projeto tá muito simples", &[]).task);
        assert!(of("o site tá muito básico", &[]).task);
        assert!(of("ficou sem graça, as cores estão apagadas e o cabeçalho está desalinhado", &h).task);
        assert!(!of("qual estilo de layout é mais simples para iniciantes?", &[]).task);
        assert!(of("faz uma api e coloca no meu desktop", &[]).task);
        assert!(of("faz uma api e coloca na minha área de trabalho", &[]).task);
        assert!(of("da pra criar um html na area de trabalho?", &[]).task);
        assert!(of("cria uma loja de perfumes", &[]).task);
        assert!(!of("o que é uma api?", &[]).task);
    }

    #[test]
    fn confere_a_stack() {
        let d = std::env::temp_dir().join(format!("o-poligono-stack-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.html"), "<h1>oi</h1>").unwrap();
        let cd = format!("cd {} && npm install", d.display());
        assert!(super::misfit(&cd, &d).is_some_and(|m| m.contains("SITE ESTÁTICO")));
        assert!(super::misfit("npm run dev", &d).is_some());
        assert!(super::misfit("cargo run", &d).is_some());
        assert!(super::misfit("npm install express", &d).is_none()); // cria o package.json
        assert!(super::misfit("npm create vite@latest app", &d).is_none());
        assert!(super::misfit("npx serve", &d).is_none());
        std::fs::write(d.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
        assert!(super::misfit(&cd, &d).is_none());
        assert!(super::kind(&d).contains("npm run dev"));
        let _ = std::fs::remove_dir_all(&d);
    }

}
