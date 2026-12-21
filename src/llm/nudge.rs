//! Segundas chances: quando a resposta final do modelo não bate com o que ele de fato fez.

use serde_json::{json, Value};

use super::Slot;

pub const FAILED: &str = "ATENÇÃO: a sua ÚLTIMA ação FALHOU (veja o resultado da ferramenta): o que você disse \
    não aconteceu. Não diga que fez e NÃO passe o trabalho ao usuário. Leia o erro, investigue (terminal com ls na \
    pasta, ler_arquivo) e tente de novo por outro caminho: editar_arquivo com um trecho_antigo de 1 a 3 linhas \
    copiadas do ler_arquivo; se o build falhou, corrija o erro; se o comando não serve para essa pasta, use o que \
    serve (site estático: abrir_no_navegador com o .html). Só se for impossível para você, diga o que NÃO foi \
    feito e por quê.";

pub const HANDED: &str = "ATENÇÃO: você passou o trabalho ao USUÁRIO (deu passos, instruções ou código para ele \
    aplicar), mas quem faz é VOCÊ: você tem as ferramentas. Faça agora: veja a pasta (terminal com ls), leia com \
    ler_arquivo, mude com editar_arquivo ou escrever_arquivo, rode com terminal ou iniciar_servidor, abra com \
    abrir_no_navegador. Depois diga em poucas linhas o que você FEZ.";

/// Mandou o usuário fazer ("verifique se...", "abra o...", "inclua o código...") em vez de fazer?
pub fn handed(text: &str) -> bool {
    let t = text.to_lowercase();
    const TOLD: [&str; 20] = ["verifique se", "abra o ", "abra-o", "abra a ", "inclua ", "adicione o", "adicione a",
        "adicionando o", "seguintes códigos", "o seguinte código", "siga os passos", "execute o comando", "rode o comando",
        "no seu terminal", "copie ", "cole ", "forneça mais detalhes", "me mostrar o código", "me mostre o código",
        "você mesmo"];
    // código na tela (um bloco de 6+ linhas) sem ter mudado nenhum arquivo: era para aplicar, não para mostrar
    let code = t.split("```").skip(1).step_by(2).any(|block| block.lines().count() >= 7);
    code || TOLD.iter().any(|w| t.contains(w))
}

/// A ação mudou ou abriu algo de fato? (ler e listar não contam.)
pub fn acted(name: &str, result: &str) -> bool {
    match name {
        "escrever_arquivo" | "editar_arquivo" | "apagar" | "abrir_no_navegador" | "iniciar_servidor" | "parar_servidor" => !result.starts_with('N') && !result.starts_with("O usuário"),
        "terminal" => result.contains("CÓDIGO DE SAÍDA: 0") && !result.lines().next().is_some_and(|l| {
            let cmd = l.trim_start_matches("COMANDO: ");
            ["ls", "cat", "pwd", "find", "grep", "rg", "head", "tail", "echo", "which", "tree", "wc", "file", "stat",
             "curl", "wget", "ps", "ss", "lsof", "netstat", "env", "printenv", "du", "df"]
                .iter().any(|r| cmd.split(&['&', ';', '|'][..]).last().unwrap_or("").trim().split_whitespace().next() == Some(*r))
        }),
        "requests_http" => result.starts_with("STATUS 2"),
        _ => false,
    }
}

/// Falhou? Recusa ("NÃO ..."), build quebrado ou comando com código de saída ≠ 0 (grep/diff/test sem achar não contam).
pub fn bad(name: &str, result: &str) -> bool {
    let quiet = ["COMANDO: grep", "COMANDO: rg", "COMANDO: diff", "COMANDO: test", "COMANDO: ["].iter().any(|c| result.starts_with(c));
    result.starts_with("NÃO ") || result.contains("BUILD FALHOU") || result.contains("CSS NÃO APLICADO") || result.contains("API NÃO CONFERE")
        || (name == "terminal" && !quiet && result.contains("CÓDIGO DE SAÍDA: ") && !result.contains("CÓDIGO DE SAÍDA: 0\n"))
}

/// A mesma busca de novo, ou buscas demais: não roda, e manda agir com o que já tem.
pub fn again(name: &str, args: &str, seen: &mut Vec<String>) -> Option<String> {
    if !matches!(name, "procurar" | "estrutura") {
        return None;
    }
    let key = format!("{name} {}", args.split_whitespace().collect::<String>().to_lowercase());
    if seen.contains(&key) {
        return Some(format!("NÃO REPETIDO: você já chamou {name} exatamente assim nesta tarefa; o resultado é o mesmo \
            que está acima. Use o que já tem: ler_arquivo no arquivo certo e editar_arquivo."));
    }
    let n = seen.iter().filter(|k| k.starts_with("procurar ")).count();
    seen.push(key);
    (name == "procurar" && n >= 4).then(|| "NÃO EXECUTADO: você já procurou 4 vezes nesta tarefa. Pare de procurar: \
        leia o arquivo com ler_arquivo e faça a mudança com editar_arquivo (ou escrever_arquivo, se o arquivo for novo).".into())
}

pub const REFUSED: &str = "ATENÇÃO: você TEM acesso real ao computador do usuário pelas ferramentas escrever_arquivo, \
    terminal, iniciar_servidor e abrir_no_navegador. NUNCA diga que não pode criar arquivos físicos ou que é apenas \
    um assistente. Execute AGORA a tarefa chamando escrever_arquivo com o caminho completo (cria as pastas que faltarem) \
    e, se for site/HTML, abra com abrir_no_navegador.";

/// O modelo negou falsamente ter acesso a arquivos/ferramentas quando elas estão disponíveis?
pub fn refused(text: &str) -> bool {
    let t = super::text::normalize(text);
    const DENY: &[&str] = &[
        "nao tenho a capacidade", "nao tenho capacidade", "nao tenho acesso", "nao tenho permissao",
        "arquivos fisicos", "arquivo fisico", "nao consigo criar arquivo", "nao posso criar arquivo",
        "nao consigo escrever arquivo", "nao posso escrever arquivo", "nao consigo salvar arquivo",
        "nao posso salvar arquivo", "nao consigo acessar", "nao posso acessar", "nao e possivel criar arquivo",
        "como assistente", "como uma ia", "sou apenas um modelo", "sou uma ia",
    ];
    DENY.iter().any(|w| t.contains(w))
}

pub const WEB: &str = "ATENÇÃO: você TEM acesso real à internet pelas ferramentas buscar e abrir, e respondeu sem \
    usá-las. Sua memória parou em 2024 e está desatualizada. Chame AGORA buscar com poucas palavras-chave sobre o \
    que foi perguntado; depois responda só com o que vier nos resultados, citando as fontes.";

/// A pergunta pede a internet, ou um dado que muda com o tempo? (Modelos menos treinados em
/// ferramentas respondem isso de memória se não forem empurrados.)
pub fn needs_web(question: &str) -> bool {
    let t = super::text::normalize(question);
    const ASKED: &[&str] = &["pesquis", "na internet", "na web", "no google", "busca na", "busque ",
        "buscar na", "procure na", "procura na", "procurar na", "site oficial"];
    const FRESH: &[&str] = &["hoje", "noticia", "cotacao", "preco d", "previsao do tempo", "clima", "mais recente",
        "mais nova", "mais novo", "ultima versao", "versao atual", "lancamento", "lancou", "quem ganhou",
        "resultado do jogo", "placar", "atualmente", "neste momento", "esta semana", "este mes", "este ano"];
    // um ano de 2025 em diante: depois do que o modelo conhece
    let year = t.split(|c: char| !c.is_ascii_digit()).any(|w| w.len() == 4 && w.parse::<u32>().is_ok_and(|y| (2025..2100).contains(&y)));
    year || ASKED.iter().chain(FRESH).any(|w| t.contains(w))
}

/// Lembrete junto da pergunta (a última mensagem): busque antes de responder.
pub fn hint_web(msgs: &mut [Value]) {
    let Some(last) = msgs.last_mut() else { return };
    let Some(text) = last["content"].as_str() else { return };
    const HINT: &str = "\n(Isto pede dados atuais ou da internet: chame a ferramenta buscar antes de responder; \
        sua memória parou em 2024.)";
    last["content"] = Value::String(format!("{text}{HINT}"));
}

/// A pergunta manda parar um servidor? ("para o servidor da 3000", "derruba a porta 5173").
/// O "para" também é preposição: só conta com o verbo logo antes de servidor/porta.
pub fn wants_stop(question: &str) -> bool {
    let t = super::text::normalize(question);
    const VERB: &[&str] = &["para", "pare", "parar", "derruba", "derrube", "derrubar", "mata", "mate", "matar",
        "encerra", "encerre", "encerrar", "desliga", "desligue", "desligar", "fecha", "feche", "fechar", "finaliza",
        "finalize", "kill", "stop", "libera", "libere", "liberar"];
    const WHAT: &[&str] = &["servidor", "servidores", "server", "servers", "porta", "portas", "tudo", "todos"];
    const SKIP: &[&str] = &["o", "a", "os", "as", "esse", "essa", "esses", "este", "esta", "aquele", "meu", "meus", "da", "do", "de"];
    const LEAD: &[&str] = &["pode", "por", "favor", "agora", "e", "entao", "ja", "voce", "vc", "consegue", "tem", "como"];
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    (0..w.len()).any(|i| {
        let lead = w[..i].iter().all(|x| LEAD.contains(x)); // o verbo abre a frase ("pode parar...")
        let mut rest = w[i + 1..].iter().skip_while(|x| SKIP.contains(x));
        lead && VERB.contains(&w[i]) && rest.next().is_some_and(|x| WHAT.contains(x) || x.parse::<u16>().is_ok_and(|p| p > 0))
    })
}

/// Lembrete junto da pergunta: é para PARAR, não para olhar.
pub fn hint_stop(msgs: &mut [Value]) {
    let Some(last) = msgs.last_mut() else { return };
    let Some(text) = last["content"].as_str() else { return };
    const HINT: &str = "\n(Isto pede para PARAR um servidor: chame parar_servidor com a porta dele. Se não sabe a porta, \
        veja com servers_live e então chame parar_servidor; o usuário aprova antes.)";
    last["content"] = Value::String(format!("{text}{HINT}"));
}

/// A resposta nega ter internet, ou empurra o usuário a procurar sozinho?
pub fn denied_web(text: &str) -> bool {
    let t = super::text::normalize(text);
    const DENY: &[&str] = &["acesso a internet", "acessar a internet", "navegar na internet", "navegar na web",
        "pesquisar na internet", "fazer pesquisas", "realizar pesquisas", "em tempo real", "data de corte",
        "meu conhecimento", "minha base de conhecimento", "meus dados de treinamento", "recomendo verificar",
        "recomendo consultar", "verifique em fontes", "consulte fontes", "verificar a pagina oficial",
        "nao encontrei informac", "nao tenho informac", "ainda nao aconteceu", "ainda vai acontecer"];
    DENY.iter().any(|w| t.contains(w))
}

pub const CLAIMED: &str = "ATENÇÃO: você disse que criou, alterou ou apagou algo, mas NENHUMA requisição foi \
    feita: nada mudou no sistema. Se o usuário deu todos os dados, chame requests_http agora. Se falta algum, diga \
    a ele que ainda NÃO criou nada e pergunte só o que falta.";

/// O usuário falou em banco de dados?
pub fn wants_db(said: &str) -> bool {
    let t = super::text::normalize(said);
    ["banco", "database", "mongo", "mysql", "postgres", "sqlite", "sql", "redis", "prisma", "sequelize", "firebase", "supabase"]
        .iter().any(|w| t.contains(w))
}

/// Código, package.json ou comando que depende de um banco de dados externo (que nem deve estar instalado).
pub fn uses_db(text: &str) -> Option<&'static str> {
    const LIBS: &[&str] = &["mongoose", "mongodb", "mysql2", "mysql", "pg", "sequelize", "typeorm", "knex", "redis", "ioredis"];
    for lib in LIBS {
        let req = [format!("require('{lib}')"), format!("require(\"{lib}\")"), format!("from '{lib}'"), format!("from \"{lib}\""), format!("\"{lib}\":")];
        if req.iter().any(|r| text.contains(r.as_str())) {
            return Some(lib);
        }
    }
    let first = text.split(['&', ';', '|']).filter_map(|p| p.split_whitespace().next()).find(|w| matches!(*w, "mongod" | "mysqld" | "postgres" | "pg_ctl" | "redis-server"));
    first.map(|_| "um servidor de banco de dados")
}

pub const NO_DB: &str = "NÃO EXECUTADO: o usuário não pediu banco de dados, e um banco externo (MongoDB, MySQL, \
    Postgres...) provavelmente nem está instalado aqui. Guarde os dados em memória (um array) ou num arquivo JSON \
    (fs.readFileSync / fs.writeFileSync), sem dependências de banco. Reescreva sem isso.";

/// O pedido manda criar ou mudar alguma coisa (arquivo, página, rota, seção)?
pub fn makes(question: &str) -> bool {
    let t = super::text::normalize(question);
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).collect();
    ["crie", "cria", "criar", "faca", "faz", "fazer", "gere", "gera", "monte", "monta", "adicione", "adiciona", "adicionar",
     "acrescente", "acrescenta", "coloque", "coloca", "implemente", "implementa", "escreva", "escreve"].iter().any(|v| w.contains(v))
}

pub const MADE: &str = "ATENÇÃO: o usuário pediu para CRIAR ou MUDAR algo e você não gravou nem editou NENHUM arquivo: \
    nada foi feito. Faça agora: escrever_arquivo para arquivos novos (completos), editar_arquivo para mudar os que existem. \
    Não repita a resposta anterior.";

/// segunda cobrança: ele olhou de novo e respondeu de novo sobre o que já existia
pub fn made_again(question: &str) -> String {
    format!("ATENÇÃO, SEGUNDA VEZ: você de novo NÃO criou nada e só descreveu o que já existe. O pedido do usuário é: «{}». \
        Isso é um trabalho NOVO, não o anterior. A sua próxima chamada TEM de ser escrever_arquivo com o arquivo novo completo \
        (ou editar_arquivo, se o pedido é mudar um arquivo que existe).", question.trim())
}

pub const VERIFY: &str = "ATENÇÃO: você afirmou que testou, verificou ou que algo está rodando, mas NÃO chamou \
    nenhuma ferramenta nesta resposta: não viu nada. Confira de verdade agora (servers_live para ver o que está rodando; \
    iniciar_servidor para rodar; terminal com curl para testar uma rota) e só então responda com o que viu.";

/// A resposta afirma ter conferido algo ("testei", "está rodando")?
pub fn checked(text: &str) -> bool {
    let t = super::text::normalize(text);
    tested(text) || ["verifiquei", "conferi", "esta rodando", "ja rodando", "rodando em http", "funcionando em http", "esta no ar"]
        .iter().any(|w| t.contains(w))
}

/// A resposta diz que testou ("testei com curl", "respondem corretamente")?
pub fn tested(text: &str) -> bool {
    let t = super::text::normalize(text);
    ["testado", "testei", "testada", "com curl", "curl interno", "respondem corretamente", "respostas consistentes", "responde corretamente"]
        .iter().any(|w| t.contains(w))
}

pub const STOP: &str = "ATENÇÃO: o usuário mandou PARAR um servidor e você ainda NÃO parou nada: ele continua \
    rodando. Chame parar_servidor agora com a porta dele (o usuário aprova antes). Não responda sem chamar.";

/// A resposta diz que mudou dados ("criei", "criado com sucesso", "atualizei")?
pub fn claims(text: &str) -> bool {
    let t = super::text::normalize(text);
    ["criei", "foi criado", "criado com sucesso", "atualizei", "foi atualizado", "atualizado com sucesso", "alterei",
        "foi alterado", "apaguei", "foi apagado", "excluido com sucesso", "removido com sucesso", "cadastrei"]
        .iter().any(|w| t.contains(w))
}

/// O aviso que cabe a uma resposta final, se ela não bate com o que foi feito.
pub fn why(text: &str, acted: bool) -> Option<&'static str> {
    if promised(text) {
        Some(PROMISED)
    } else if !acted && refused(text) {
        Some(REFUSED)
    } else if !acted && handed(text) {
        Some(HANDED)
    } else {
        None
    }
}

pub const PROMISED: &str = "ATENÇÃO: você disse que IA FAZER algo, mas NÃO chamou nenhuma ferramenta, então nada \
    aconteceu. Chame AGORA a ferramenta que faz isso (ex.: abrir_no_navegador com o caminho do index.html ou a URL; \
    terminal; escrever_arquivo; iniciar_servidor). Se não for possível, diga ao usuário que NÃO fez.";

/// Termina prometendo uma ação ("vou abrir...", "abrindo agora") em vez de fazê-la?
pub fn promised(text: &str) -> bool {
    let t = text.to_lowercase();
    let chars: Vec<char> = t.chars().collect();
    let end: String = chars[chars.len().saturating_sub(220)..].iter().collect();
    // oferta ao usuário ("se quiser, vou...", "posso...?") não é promessa
    if ["se quiser", "se você quiser", "se preferir", "posso ", "quer que", "deseja"].iter().any(|w| end.contains(w)) || end.trim_end().ends_with('?') {
        return false;
    }
    const VERBS: [&str; 16] = ["abrir", "iniciar", "rodar", "criar", "executar", "instalar", "editar", "escrever",
        "colocar", "corrigir", "ajustar", "verificar", "ler", "subir", "gerar", "fazer"];
    let soon = ["vou ", "irei ", "vamos ", "agora vou ", "já vou "];
    VERBS.iter().any(|v| soon.iter().any(|s| end.contains(&format!("{s}{v}")))) || ["abrindo agora", "iniciando agora", "aguarde"].iter().any(|w| end.contains(w))
}

/// Tira do slot o que o modelo ia dizer, guarda no histórico e pede de novo com o aviso.
/// Respostas longas (código despejado na tela) são resumidas para não reforçar o erro no modelo.
pub fn retry(msgs: &mut Vec<Value>, slot: &Slot, warning: &str) -> Result<(), String> {
    let said = std::mem::take(&mut slot.lock().map_err(|_| "A LLM falhou")?.raw);
    super::trace(&format!("[cobrança: {}]\n[ele tinha escrito: {}]", warning.chars().take(90).collect::<String>(),
        super::clean(&said).chars().take(200).collect::<String>()));
    let cleaned = super::clean(&said);
    let kept = if cleaned.len() > 300 {
        "[Resposta descartada: você escreveu código/texto em vez de chamar a ferramenta.]".to_string()
    } else {
        cleaned
    };
    msgs.push(json!({ "role": "assistant", "content": kept }));
    msgs.push(json!({ "role": "user", "content": warning }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{promised, uses_db, wants_db, wants_stop};

    #[test]
    fn banco_so_se_pediu() {
        assert_eq!(uses_db(r#"{"conteudo":"const mongoose = require('mongoose');"}"#), Some("mongoose"));
        assert_eq!(uses_db("mongod --db x --port 27017 &"), Some("um servidor de banco de dados"));
        assert_eq!(uses_db(r#""dependencies": { "express": "^4" }"#), None);
        assert!(!wants_db("crie um servidor simples de cadastro de materiais escolares em nodejs"));
        assert!(wants_db("faça com mongodb"));
    }

    #[test]
    fn manda_parar_servidor() {
        for q in ["para o servidor da porta 3000", "pare o servidor do vite", "derruba a 5173", "mata o servidor node",
                  "desliga os servidores", "encerra a porta 8000"] {
            assert!(wants_stop(q), "{q}");
        }
        for q in ["quantos servidores estão rodando?", "para que serve um servidor?", "cria um servidor para o meu site",
                  "a porta 3000 está ocupada?", "manda um email para o servidor"] {
            assert!(!wants_stop(q), "{q}");
        }
    }

    #[test]
    fn precisa_da_web() {
        assert!(super::needs_web("quem ganhou a copa do mundo de 2026?"));
        assert!(super::needs_web("pesquisa na internet a cotação do dólar"));
        assert!(super::needs_web("qual a versão mais recente do node?"));
        assert!(!super::needs_web("como funciona o borrow checker?"));
        assert!(!super::needs_web("agora muda a cor do botão para azul"));
        assert!(super::denied_web("Não tenho acesso à internet em tempo real."));
        assert!(super::denied_web("Recomendo verificar a página oficial da FIFA."));
        assert!(!super::denied_web("O Rust 1.100 saiu em 12/11/2026. Fonte: endoflife.date"));
    }

    #[test]
    fn promessa_sem_acao() {
        assert!(promised("O arquivo index.html está no caminho ~/Desktop/x. Vou abrir ele no navegador para você."));
        assert!(promised("Certo! Agora vou instalar as dependências."));
        assert!(!promised("Pronto: abri o index.html no seu navegador."));
        assert!(!promised("Criei a página. Se quiser, vou adicionar um formulário de contato."));
        assert!(!promised("Quer que eu abra no navegador?"));
    }

    #[test]
    fn passou_para_o_usuario() {
        let t = "1. Verifique se há um arquivo index.html. 2. Abra o arquivo index.html com o navegador. \
            A. Inclua o CSS adicionando os seguintes códigos no arquivo index.html:";
        assert_eq!(super::why(t, false), Some(super::HANDED));
        assert_eq!(super::why("Pronto: mudei o tema para escuro e abri a página.", true), None);
        assert_eq!(
            super::why("Como assistente, não tenho a capacidade de criar arquivos físicos no seu computador. No entanto, posso te ajudar a escrever o código HTML e CSS para uma loja de perfumes.", false),
            Some(super::REFUSED)
        );
        assert_eq!(
            super::why("Pronto: criei o index.html. Não tenho acesso ao seu servidor remoto.", true),
            None
        );
        let css = "Aqui está:\n```css\n.card {\n  padding: 1rem;\n  color: #fff;\n}\n.a {\n  margin: 0;\n}\n```";
        assert_eq!(super::why(css, false), Some(super::HANDED));
        assert!(super::acted("terminal", "COMANDO: cd x && npm install\nPASTA: /\nCÓDIGO DE SAÍDA: 0\n"));
        assert!(!super::acted("terminal", "COMANDO: cd x && ls -la\nPASTA: /\nCÓDIGO DE SAÍDA: 0\n"));
        assert!(super::bad("terminal", "COMANDO: npm install\nPASTA: /\nCÓDIGO DE SAÍDA: 254\n"));
        assert!(!super::bad("terminal", "COMANDO: grep -r x .\nPASTA: /\nCÓDIGO DE SAÍDA: 1\n"));
        let mut seen = Vec::new();
        assert!(super::again("procurar", r#"{"texto":"cabecalho"}"#, &mut seen).is_none());
        assert!(super::again("procurar", r#"{"texto": "cabecalho"}"#, &mut seen).is_some_and(|r| r.starts_with("NÃO REPETIDO")));
        for t in ["a", "b", "c"] {
            assert!(super::again("procurar", &format!(r#"{{"texto":"{t}"}}"#), &mut seen).is_none());
        }
        assert!(super::again("procurar", r#"{"texto":"d"}"#, &mut seen).is_some_and(|r| r.contains("4 vezes")));
    }
}
