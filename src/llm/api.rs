//! Conferência de API: um frontend que acabou de ser escrito chama rotas que
//! existem no servidor que está rodando? Os modelos pequenos chutam o endereço
//! (`fetch('/materiais')`) sem ler o servidor: aqui as rotas reais (lidas do
//! código Express dos servidores rodando) são comparadas com cada `fetch` /
//! `axios` do arquivo, e o que não bate volta para o modelo corrigir.

use std::path::{Path, PathBuf};

/// Uma rota de um servidor: método ("GET"...; "*" para app.use) e caminho com `:parâmetros`.
#[derive(Debug, PartialEq)]
struct Route {
    method: String,
    path: String,
}

/// Um servidor rodando com as rotas que o código dele declara.
struct Backend {
    port: u16,
    routes: Vec<Route>,
}

/// Confere o arquivo; vazio se está tudo certo (ou se não chama API nenhuma).
pub fn check(file: &Path) -> String {
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !matches!(ext, "js" | "jsx" | "ts" | "tsx" | "html" | "vue" | "svelte") {
        return String::new();
    }
    let Ok(code) = std::fs::read_to_string(file) else { return String::new() };
    let calls = calls(&code);
    if calls.is_empty() {
        return String::new();
    }
    let here = project(file);
    // o próprio projeto é um servidor (a página é servida pelo Express dele): as chamadas relativas vão para ele
    let own = here.as_deref().map(routes_in).unwrap_or_default();
    let own_port = here.as_deref().and_then(super::live::serving).unwrap_or(0);
    let mut backends: Vec<Backend> = Vec::new();
    if !own.is_empty() {
        backends.push(Backend { port: own_port, routes: own });
    }
    // outros servidores: só os que o Polígono iniciou (programas do usuário não têm relação com a tarefa)
    backends.extend(super::live::servers_dirs().into_iter()
        .filter(|(_, dir)| here.as_deref() != Some(dir.as_path()))
        .filter_map(|(port, dir)| { let routes = routes_in(&dir); (!routes.is_empty()).then_some(Backend { port, routes }) }));
    if backends.is_empty() {
        return String::new(); // nenhum servidor com rotas conhecidas: nada a comparar
    }
    let vite = here.as_deref().is_some_and(is_vite);
    let proxied = here.as_deref().is_some_and(has_proxy);
    let mut issues = Vec::new();
    for url in &calls {
        let (port, path) = split_url(url);
        let target = match port {
            Some(p) => backends.iter().find(|b| b.port == p || (b.port == 0 && Some(p) != super::live::llm())),
            None if vite && !proxied => {
                issues.push(format!("`{url}` é relativo: no Vite ele vai para o próprio Vite (5173), NÃO para o servidor. \
                    Use o endereço completo do servidor, ex.: http://localhost:{}{path}", backends[0].port));
                continue;
            }
            None => backends.first(),
        };
        let Some(b) = target else { continue };
        if !b.routes.iter().any(|r| same(&r.path, &path) || (r.method == "*" && path.starts_with(&r.path))) {
            issues.push(format!("`{url}`: a rota {path} NÃO EXISTE no servidor da porta {}", b.port));
        }
    }
    if issues.is_empty() {
        return String::new();
    }
    let list: Vec<String> = backends.iter().map(|b| format!("{}: {}", if b.port == 0 { "este projeto".into() } else { format!("porta {}", b.port) },
        b.routes.iter().filter(|r| r.method != "*").map(|r| format!("{} {}", r.method, r.path)).collect::<Vec<_>>().join(", "))).collect();
    format!("\nAPI NÃO CONFERE (o frontend não vai funcionar assim):\n- {}\nAS ROTAS QUE O SERVIDOR TEM DE VERDADE: {}.\n\
        Corrija os endereços com editar_arquivo usando essas rotas (método e caminho exatos, com http://localhost:PORTA), \
        e não diga que funciona antes disso.\n", issues.join("\n- "), list.join(" | "))
}

/// Os endereços passados a fetch( / axios.x( no código (só os que começam com / ou http://localhost).
fn calls(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["fetch(", "axios.get(", "axios.post(", "axios.put(", "axios.patch(", "axios.delete(", "axios("] {
        let mut rest = code;
        while let Some(i) = rest.find(key) {
            rest = &rest[i + key.len()..];
            let t = rest.trim_start();
            let Some(q) = t.chars().next().filter(|c| matches!(c, '\'' | '"' | '`')) else { continue };
            let Some(end) = t[1..].find(q) else { continue };
            let url = &t[1..1 + end];
            let local = url.starts_with('/') || url.contains("//localhost:") || url.contains("//127.0.0.1:");
            if local && !out.iter().any(|u| u == url) {
                out.push(url.to_string());
            }
        }
    }
    out
}

/// "http://localhost:3001/material/${id}?x=1" → (Some(3001), "/material/:p").
fn split_url(url: &str) -> (Option<u16>, String) {
    let (port, path) = match url.split_once("//") {
        Some((_, rest)) => {
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            (host.rsplit(':').next().and_then(|p| p.parse().ok()), format!("/{path}"))
        }
        None => (None, url.to_string()),
    };
    let path = path.split(['?', '#']).next().unwrap_or("/").to_string();
    // ${id} e pedaços montados viram um parâmetro
    let segs: Vec<String> = path.split('/').map(|s| if s.contains("${") || s.starts_with(':') { ":p".into() } else { s.to_string() }).collect();
    let mut p = segs.join("/");
    if p.len() > 1 {
        p = p.trim_end_matches('/').to_string();
    }
    (port, if p.is_empty() { "/".into() } else { p })
}

/// O caminho bate com a rota (`:id` aceita qualquer pedaço)?
fn same(route: &str, path: &str) -> bool {
    let r: Vec<&str> = route.trim_end_matches('/').split('/').collect();
    let p: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    r.len() == p.len() && r.iter().zip(&p).all(|(a, b)| a.starts_with(':') || *b == ":p" || a == b)
}

/// As rotas Express (app.get('/x'), router.post(...), app.use('/api', ...)) dos .js da pasta (e de src/, routes/).
fn routes_in(dir: &Path) -> Vec<Route> {
    let mut out = Vec::new();
    for sub in ["", "src", "routes", "src/routes", "server"] {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if !p.extension().is_some_and(|x| x == "js" || x == "ts" || x == "mjs" || x == "cjs") {
                continue;
            }
            let Ok(code) = std::fs::read_to_string(&p) else { continue };
            for method in ["get", "post", "put", "patch", "delete", "use"] {
                for obj in ["app", "router", "server"] {
                    let key = format!("{obj}.{method}(");
                    let mut rest = code.as_str();
                    while let Some(i) = rest.find(&key) {
                        rest = &rest[i + key.len()..];
                        let t = rest.trim_start();
                        let Some(q) = t.chars().next().filter(|c| matches!(c, '\'' | '"' | '`')) else { continue };
                        let Some(end) = t[1..].find(q) else { continue };
                        let path = t[1..1 + end].to_string();
                        if path.starts_with('/') {
                            let method = if method == "use" { "*".into() } else { method.to_uppercase() };
                            out.push(Route { method, path });
                        }
                    }
                }
            }
        }
    }
    out
}

/// As rotas do servidor da pasta, numa linha ("GET /, POST /material/:id"); vazio se não achar.
pub fn route_list(dir: &Path) -> String {
    routes_in(dir).iter().filter(|r| r.method != "*").map(|r| format!("{} {}", r.method, r.path)).collect::<Vec<_>>().join(", ")
}

/// A pasta do projeto do arquivo (onde está o package.json).
fn project(file: &Path) -> Option<PathBuf> {
    file.ancestors().skip(1).take(5).find(|d| d.join("package.json").is_file()).map(Path::to_path_buf)
}

fn is_vite(dir: &Path) -> bool {
    ["vite.config.js", "vite.config.ts", "vite.config.mjs"].iter().any(|f| dir.join(f).is_file())
}

fn has_proxy(dir: &Path) -> bool {
    ["vite.config.js", "vite.config.ts", "vite.config.mjs"].iter()
        .any(|f| std::fs::read_to_string(dir.join(f)).is_ok_and(|c| c.contains("proxy")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enderecos_e_rotas() {
        let code = "fetch('/materiais'); fetch(`http://localhost:3001/material/${id}/quantidade`, {method:'PUT'}); axios.get(\"https://api.x.com/a\")";
        assert_eq!(calls(code), ["/materiais", "http://localhost:3001/material/${id}/quantidade"]);
        assert_eq!(split_url("http://localhost:3001/material/${id}/quantidade"), (Some(3001), "/material/:p/quantidade".into()));
        assert_eq!(split_url("/materiais?x=1"), (None, "/materiais".into()));
        assert!(same("/material/:id/quantidade", "/material/:p/quantidade"));
        assert!(same("/material/:id", "/material/7"));
        assert!(!same("/", "/materiais"));
    }
}

