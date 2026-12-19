//! Tratamento de erros: Result, ?, From.
#![allow(dead_code)]

// # Operador ? (interrogação): como propaga o erro e o papel do trait From
// `expr?` numa expressão Result<T, E>:
//   Ok(v)  -> o valor da expressão é v (desembrulha e continua);
//   Err(e) -> a função RETORNA na hora: return Err(From::from(e)).
// Ou seja, o erro E é convertido para o tipo de erro F da função com
// From<E> for F. É isso que deixa misturar io::Error e ParseIntError numa
// função que retorna Result<T, Box<dyn Error>> (existe From<E: Error> para
// Box<dyn Error>) ou um enum próprio com impl From<io::Error>.
// Em Option, `opt?` devolve None se for None. Só funciona em função que
// retorna Result (ou Option, ou outro tipo que implemente Try); em main use
// fn main() -> Result<(), Box<dyn Error>>.
use std::error::Error;
use std::num::ParseIntError;

fn dobro(s: &str) -> Result<i32, ParseIntError> {
    let n: i32 = s.trim().parse()?; // Err -> retorna o ParseIntError
    Ok(n * 2)
}

fn le_numero(caminho: &str) -> Result<i32, Box<dyn Error>> {
    let texto = std::fs::read_to_string(caminho)?; // io::Error -> Box<dyn Error>
    let n: i32 = texto.trim().parse()?; // ParseIntError -> Box<dyn Error>
    Ok(n)
}

fn primeira_letra_maiuscula(s: &str) -> Option<char> {
    let c = s.chars().next()?; // None -> retorna None
    Some(c.to_ascii_uppercase())
}
