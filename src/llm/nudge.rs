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
        "escrever_arquivo" | "editar_arquivo" | "apagar" | "abrir_no_navegador" | "iniciar_servidor" => !result.starts_with('N') && !result.starts_with("O usuário"),
        "terminal" => result.contains("CÓDIGO DE SAÍDA: 0") && !result.lines().next().is_some_and(|l| {
            let cmd = l.trim_start_matches("COMANDO: ");
            ["ls", "cat", "pwd", "find", "grep", "rg", "head", "tail", "echo", "which", "tree", "wc", "file", "stat"]
                .iter().any(|r| cmd.split(&['&', ';', '|'][..]).last().unwrap_or("").trim().split_whitespace().next() == Some(*r))
        }),
        _ => false,
    }
}

/// Falhou? Recusa ("NÃO ..."), build quebrado ou comando com código de saída ≠ 0 (grep/diff/test sem achar não contam).
pub fn bad(name: &str, result: &str) -> bool {
    let quiet = ["COMANDO: grep", "COMANDO: rg", "COMANDO: diff", "COMANDO: test", "COMANDO: ["].iter().any(|c| result.starts_with(c));
    result.starts_with("NÃO ") || result.contains("BUILD FALHOU") || result.contains("CSS NÃO APLICADO")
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
    let cleaned = super::clean(&said);
    let kept = if cleaned.len() > 300 {
        "[Resposta descartada: você escreveu código/texto em vez de chamar a ferramenta.]".to_string()
    } else {
        cleaned
    };
    let msg = if super::model::is_thinking() {
        format!("{warning} /no_think")
    } else {
        warning.to_string()
    };
    msgs.push(json!({ "role": "assistant", "content": kept }));
    msgs.push(json!({ "role": "user", "content": msg }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::promised;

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
