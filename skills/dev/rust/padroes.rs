//! Pattern matching: if let, while let, let else.
#![allow(dead_code)]

// # if let, while let e let else (let-else)
// if let PADRÃO = expr { .. } else { .. }: executa o bloco se o padrão casar.
// while let PADRÃO = expr { .. }: repete ENQUANTO casar; a expressão precisa
//   mudar até parar de casar (ex.: pilha.pop() devolve None no fim).
// let else (desde 1.65): `let PADRÃO = expr else { DIVERGE };`. Se casar,
//   as variáveis do padrão ficam disponíveis no resto da função; se não, o
//   bloco else PRECISA divergir: return, break, continue ou panic!.
//   Não é `let x = if let .. else ..`: let else não tem valor padrão.
fn soma_pilha(mut pilha: Vec<i32>) -> i32 {
    let mut total = 0;
    while let Some(topo) = pilha.pop() {
        total += topo; // para quando pop() devolver None
    }
    total
}

fn porta(texto: &str) -> Option<u16> {
    let Some((_, p)) = texto.split_once(':') else {
        return None; // o else tem de sair da função (divergir)
    };
    let Ok(porta) = p.parse::<u16>() else {
        return None;
    };
    Some(porta) // `porta` vale aqui, fora de qualquer bloco
}

fn descreve(x: Option<i32>) -> String {
    if let Some(v) = x {
        format!("valor {v}")
    } else {
        "nada".to_string()
    }
}
