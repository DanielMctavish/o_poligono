//! O contexto do modelo é curto (8192 tokens): o histórico da tarefa vai ficando leve
//! enquanto ela anda, e se mesmo assim a LLM recusar o tamanho, é espremido de vez.

use serde_json::Value;

use super::files;

/// Letras a partir das quais o histórico é espremido antes de mandar (≈ contexto − saída):
/// 16 mil com 8192 tokens de contexto, e cresce junto com ele.
fn room() -> usize {
    (super::prompt::ctx() * 3 / 2).max(16_000)
}

/// Histórico leve (o contexto é curto): só as 2 últimas gravações de arquivo
/// ficam inteiras; as anteriores saem e viram uma lista com o esqueleto no
/// fim das instruções (nunca um resumo no lugar do conteúdo, que o modelo
/// imitaria). Saídas antigas do terminal ficam só com o começo e o fim.
pub fn lighten(msgs: &mut Vec<Value>, base: &str, written: &mut Vec<String>) {
    let called = |m: &Value| m["tool_calls"][0]["function"]["name"].as_str().map(str::to_string);
    let writes: Vec<usize> = (0..msgs.len()).filter(|&i| called(&msgs[i]).as_deref() == Some("escrever_arquivo")).collect();
    if writes.len() > 2 {
        let i = writes[0];
        let args = msgs[i]["tool_calls"][0]["function"]["arguments"].as_str().unwrap_or("{}").to_string();
        let v: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
        written.push(files::summary(&v));
        msgs.drain(i..(i + 2).min(msgs.len()));
        msgs[0]["content"] = Value::String(format!(
            "{base}\n\nARQUIVOS QUE VOCÊ JÁ GRAVOU NESTA TAREFA (o conteúdo saiu do contexto; para reler, use terminal com cat):\n{}",
            written.join("\n")
        ));
    }
    let reads = ["terminal", "ler_arquivo", "procurar", "estrutura"];
    let runs: Vec<usize> = (0..msgs.len()).filter(|&i| called(&msgs[i]).is_some_and(|n| reads.contains(&n.as_str()))).collect();
    for &i in runs.iter().rev().skip(1) {
        if let Some(text) = msgs.get(i + 1).and_then(|m| m["content"].as_str()).map(str::to_string) {
            msgs[i + 1]["content"] = Value::String(files::shrink(&text, 900 * super::prompt::ctx() / 8192));
        }
    }
    fit(msgs);
}

/// Espreme tudo que já foi usado: saídas antigas bem curtas e os textos longos das
/// chamadas antigas de escrever/editar cortados (o arquivo já está gravado no disco).
pub fn squeeze(msgs: &mut [Value]) {
    let calls: Vec<usize> = (0..msgs.len()).filter(|&i| msgs[i]["tool_calls"].is_array()).collect();
    for &i in calls.iter().rev().skip(1) {
        if let Some(text) = msgs.get(i + 1).and_then(|m| m["content"].as_str()).map(str::to_string) {
            msgs[i + 1]["content"] = Value::String(files::shrink(&text, 400));
        }
        let args = msgs[i]["tool_calls"][0]["function"]["arguments"].as_str().unwrap_or("{}").to_string();
        if let Ok(Value::Object(mut o)) = serde_json::from_str::<Value>(&args) {
            for v in o.values_mut() {
                if let Some(t) = v.as_str().filter(|t| t.chars().count() > 300) {
                    *v = Value::String(format!("{}…(cortado: já está no arquivo)", t.chars().take(200).collect::<String>()));
                }
            }
            msgs[i]["tool_calls"][0]["function"]["arguments"] = Value::String(Value::Object(o).to_string());
        }
    }
}

/// Passou do espaço? Espreme antes de mandar, em vez de esperar a LLM recusar (erro 400).
pub fn fit(msgs: &mut [Value]) {
    if msgs.iter().map(|m| m.to_string().len()).sum::<usize>() > room() {
        squeeze(msgs);
    }
}
