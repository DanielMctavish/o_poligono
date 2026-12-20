//! O catálogo de ferramentas oferecido ao modelo, no formato de funções da
//! API (o Granite foi treinado nisso): web, terminal, arquivos, projeto,
//! servidores e navegador.

use serde_json::{json, Value};

use super::{browser, files};

/// As ferramentas, no formato de funções da API (o Granite foi treinado nisso).
pub fn tools(web: bool, term: bool) -> Value {
    let mut all = Vec::new();
    if web {
        all.extend(web_tools().as_array().cloned().unwrap_or_default());
    }
    all.extend(super::http::tools()); // vazio sem API cadastrada em chaves.env
    all.extend(super::live::tools()); // só lê: as portas em escuta
    if !term {
        all.push(super::servers::stop_tool()); // "para o servidor da 3000" não chega a ser uma tarefa
    }
    if term {
        let desk = super::os::desktop();
        let desk_s = desk.display();
        all.push(json!({ "type": "function", "function": {
            "name": "terminal",
            "description": format!("Executa um comando no terminal do sistema do usuário ({}) e devolve a saída, \
                os erros e o código de saída. O usuário aprova cada comando antes. `cd` vale para os comandos \
                seguintes. Sempre coloque caminhos com espaço ou acento entre aspas duplas (ex.: cd \"{desk_s}/meu-projeto\"). \
                Não use programas interativos (vim, top, less) nem servidores (para eles: iniciar_servidor); limite de 3 min.", super::os::system()),
            "parameters": { "type": "object", "required": ["comando"],
                "properties": { "comando": { "type": "string", "description": format!("a linha de comando, ex.: ls -la \"{desk_s}\"") } } } } }));
        all.push(json!({ "type": "function", "function": {
            "name": "escrever_arquivo",
            "description": format!("Cria (ou substitui) um arquivo de texto com o conteúdo exato dado, criando as pastas que \
                faltarem. Use para escrever código e projetos: um arquivo por chamada, conteúdo completo. \
                Caminho absoluto (ex.: {desk_s}/servidor/index.js), com ~ ou relativo à pasta atual do terminal."),
            "parameters": { "type": "object", "required": ["caminho", "conteudo"],
                "properties": {
                    "caminho": { "type": "string", "description": format!("onde salvar, ex.: {desk_s}/servidor/package.json") },
                    "conteudo": { "type": "string", "description": "o texto completo do arquivo" } } } } }));
        all.extend(super::project::tools());
        all.push(files::trash_tool());
        all.extend(super::servers::tools());
        if browser::enabled() {
            all.push(json!({ "type": "function", "function": {
                "name": "mostrar_navegador",
                "description": "Mostra (true) ou esconde (false) a janela do navegador, que normalmente roda escondido. \
                    Use só quando o usuário pedir para ver o navegador, ou para ele resolver uma verificação do Google.",
                "parameters": { "type": "object", "required": ["mostrar"],
                    "properties": { "mostrar": { "type": "boolean" } } } } }));
            all.push(json!({ "type": "function", "function": {
                "name": "clicar",
                "description": "Clica, na página aberta no navegador, no link ou botão com esse texto visível.",
                "parameters": { "type": "object", "required": ["texto"],
                    "properties": { "texto": { "type": "string", "description": "o texto do link ou botão, ex.: Próxima página" } } } } }));
            all.push(json!({ "type": "function", "function": {
                "name": "digitar",
                "description": "Digita num campo da página aberta no navegador (achado pelo rótulo ou placeholder) e, \
                    se enviar for true, aperta Enter.",
                "parameters": { "type": "object", "required": ["campo", "texto"],
                    "properties": {
                        "campo": { "type": "string", "description": "rótulo ou placeholder do campo, ex.: Pesquisar" },
                        "texto": { "type": "string" },
                        "enviar": { "type": "boolean" } } } } }));
        }
    }
    Value::Array(all)
}

fn web_tools() -> Value {
    json!([
        { "type": "function", "function": {
            "name": "buscar",
            "description": "Busca na internet e devolve os resultados e os trechos mais relevantes das páginas. Use poucas palavras-chave, em inglês para tecnologia (ex.: rust latest version). \
                Aceita operadores: \"frase exata\", -excluir, A OR B, site:dominio.com, intitle:palavra.",
            "parameters": { "type": "object", "required": ["consulta"],
                "properties": { "consulta": { "type": "string", "description": "poucas palavras-chave, com operadores se ajudar" } } } } },
        { "type": "function", "function": {
            "name": "abrir",
            "description": "Abre uma página da internet pelo endereço e devolve o texto dela mais ligado à pergunta. \
                Só com um endereço que veio dos resultados de buscar, do usuário ou do material de consulta: não \
                adivinhe URLs (para achar a página, use buscar primeiro).",
            "parameters": { "type": "object", "required": ["url"],
                "properties": { "url": { "type": "string", "description": "endereço completo, com https://" } } } } }
    ])
}
