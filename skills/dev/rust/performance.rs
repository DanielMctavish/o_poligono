//! Desempenho e alocação.
#![allow(dead_code)]

// # Evitar alocações: Vec::with_capacity, Cow<str>, &str, iteradores sem collect
// Vec::with_capacity(n) ALOCA UMA VEZ, já com espaço para n itens: os push
// seguintes não realocam (sem with_capacity o Vec dobra e copia várias
// vezes). Mesmo para String::with_capacity. reserve(n) faz o mesmo depois.
// Receber &str / &[T] em vez de String / Vec<T> evita forçar o chamador a
// alocar ou clonar.
// Cow<'a, str> (clone on write): devolve Cow::Borrowed(&str) quando não
// precisa mudar nada e Cow::Owned(String) só quando muda: aloca só se
// necessário.
// Iteradores são preguiçosos: encadeie map/filter e termine em sum/count/
// for. Cada collect() intermediário aloca um Vec à toa.
// Outros: reutilizar buffers (clear() mantém a capacidade), evitar
// clone() desnecessário, preferir &x a x.to_string() em comparações.
use std::borrow::Cow;

fn sem_espacos(s: &str) -> Cow<'_, str> {
    if s.contains(' ') {
        Cow::Owned(s.replace(' ', "_")) // aloca só aqui
    } else {
        Cow::Borrowed(s) // nada alocado
    }
}

fn quadrados(n: usize) -> Vec<usize> {
    let mut v = Vec::with_capacity(n); // uma alocação só
    for i in 0..n {
        v.push(i * i);
    }
    v
}

fn soma_pares_dobrados(xs: &[i32]) -> i32 {
    // sem Vec intermediário: nada é alocado
    xs.iter().filter(|x| *x % 2 == 0).map(|x| x * 2).sum()
}
