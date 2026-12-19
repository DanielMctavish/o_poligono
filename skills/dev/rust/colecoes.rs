//! Coleções, slices e ordenação.
#![allow(dead_code)]

// # Vec<T> vs slice &[T] vs array [T; N]; por que receber &[T] e não &Vec<T>
// [T; N]: tamanho fixo conhecido na compilação, faz parte do tipo
//   ([i32; 3] e [i32; 4] são tipos diferentes); fica onde a variável fica
//   (normalmente na pilha), sem heap.
// Vec<T>: buffer no heap que cresce (ponteiro, capacidade, tamanho).
// &[T]: slice = ponteiro + tamanho para elementos contíguos de QUALQUER
//   dono (array, Vec, parte deles: &v[1..3]). Pode ser &mut [T] também.
// Parâmetro &[T] aceita &Vec<T> (deref coercion), &[T; N] e sub-faixas;
// &Vec<T> só aceita Vec e não dá nenhum poder a mais (não pode crescer, é
// & imutável). Mesma ideia: &str em vez de &String.
fn soma(xs: &[i32]) -> i32 {
    xs.iter().sum()
}

fn uso() {
    let a = [1, 2, 3];
    let v = vec![4, 5, 6];
    soma(&a);
    soma(&v);
    soma(&v[1..]);
}

// # Ordenar Vec de structs por campo: sort_by_key, sort_by, cmp, then_with
// sort_by_key(|p| chave) precisa devolver um valor DONO: devolver p.nome
// (String) dá erro E0507 (cannot move out of borrowed). Para chave String
// use .clone() ou, sem alocar, sort_by com referências.
// Vários critérios: a.idade.cmp(&b.idade).then_with(|| a.nome.cmp(&b.nome)).
// Ordem decrescente: b.campo.cmp(&a.campo) ou std::cmp::Reverse(chave).
// f64 não é Ord: use a.x.total_cmp(&b.x). sort é estável; sort_unstable é
// mais rápido e não preserva a ordem dos empates.
use std::cmp::Reverse;

struct Pessoa {
    nome: String,
    idade: u32,
}

fn ordena(pessoas: &mut Vec<Pessoa>) {
    pessoas.sort_by_key(|p| p.idade); // u32 é Copy: ok
    pessoas.sort_by_key(|p| (p.idade, p.nome.clone())); // String: clone
    pessoas.sort_by(|a, b| a.idade.cmp(&b.idade).then_with(|| a.nome.cmp(&b.nome)));
    pessoas.sort_by_key(|p| Reverse(p.idade)); // mais velhos primeiro
}
