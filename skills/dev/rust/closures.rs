//! Closures: Fn, FnMut, FnOnce e move.
#![allow(dead_code, unused_variables)]

// # Closures: diferença entre Fn, FnMut e FnOnce
// O trait depende do que a closure faz com o que CAPTUROU do ambiente
// (não com os parâmetros):
// Fn: só lê o capturado. Pode ser chamada várias vezes, até em paralelo.
// FnMut: modifica o capturado. Pode ser chamada VÁRIAS vezes, mas precisa
//   de acesso exclusivo: a variável da closure tem de ser `let mut`.
// FnOnce: consome (move para fora) algo capturado. Só pode ser chamada
//   uma vez.
// Toda Fn também é FnMut, e toda FnMut também é FnOnce. Por isso, ao
// RECEBER uma closure, peça o mais fraco que basta: FnOnce se chama uma vez,
// FnMut se chama várias e ela muda estado, Fn se precisa compartilhar.
fn chama_duas<F: FnMut()>(mut f: F) {
    f();
    f();
}

fn exemplos() {
    let nome = String::from("ana");
    let saudar = || println!("oi {nome}"); // Fn: só lê `nome`
    saudar();
    saudar();

    let mut contador = 0;
    let mut incrementa = || contador += 1; // FnMut: altera `contador`
    incrementa();
    incrementa(); // pode chamar de novo, sem problema
    chama_duas(&mut incrementa);
    println!("{contador}"); // 4

    let dados = vec![1, 2, 3];
    let consome = move || drop(dados); // FnOnce: entrega `dados` ao drop
    consome();
    // consome(); // erro: closure FnOnce já foi chamada (valor movido)
}

// # move em closure com thread::spawn: erro E0373 (closure may outlive the current function)
// Sem `move`, a closure captura por REFERÊNCIA tudo que der (mesmo um i32,
// que é Copy). thread::spawn exige closure 'static, porque a thread pode
// viver mais que a função; uma referência à variável local não é 'static,
// então o compilador dá E0373: "closure may outlive the current function,
// but it borrows `x`". Isso acontece com QUALQUER tipo, Copy ou não.
// Com `move || ...`, a closure captura por VALOR: tipos Copy são copiados,
// os outros (String, Vec) são movidos e não podem mais ser usados fora.
// Para usar o dado nas duas threads, clone antes (ou use Arc e clone o Arc).
use std::thread;

fn com_move() {
    let x = 5;
    let v = vec![1, 2, 3];
    // thread::spawn(|| println!("{x}")); // E0373: empresta `x`
    let h = thread::spawn(move || {
        println!("{x} {v:?}"); // x copiado, v movido para a thread
    });
    h.join().unwrap();
    println!("{x}"); // ok: i32 foi copiado
    // println!("{v:?}"); // E0382: v foi movido para a closure
}
