//! Testes com cargo test.
#![allow(dead_code)]

// # Testes unitários: #[cfg(test)], #[test], assert_eq!, #[should_panic], cargo test nome
// Os testes ficam num módulo `#[cfg(test)] mod tests` no mesmo arquivo,
// com `use super::*;` para ver as funções (inclusive privadas).
// #[should_panic(expected = "trecho")] passa se o teste der panic com essa
// mensagem. Um teste também pode retornar Result<(), String> e usar ?.
// Comandos:
//   cargo test               roda tudo
//   cargo test soma          roda os testes cujo nome CONTÉM "soma" (filtro)
//   cargo test -- --exact tests::soma_simples  só esse nome
//   cargo test -- --nocapture           mostra os println! dos testes
//   cargo test --test api    roda o teste de INTEGRAÇÃO tests/api.rs (não é
//                            filtro de nome de função)
// Cuidado: `5 / 0` com literais nem compila (lint unconditional_panic);
// para testar panic use um valor vindo de parâmetro.
pub fn divide(a: i32, b: i32) -> i32 {
    if b == 0 {
        panic!("divisão por zero");
    }
    a / b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soma_simples() {
        assert_eq!(divide(10, 2), 5);
    }

    #[test]
    #[should_panic(expected = "divisão por zero")]
    fn divide_por_zero() {
        divide(1, 0);
    }

    #[test]
    fn com_result() -> Result<(), String> {
        let n: i32 = "42".parse().map_err(|e| format!("{e}"))?;
        assert_eq!(n, 42);
        Ok(())
    }
}
