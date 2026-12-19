//! Threads, Send/Sync, locks.
#![allow(dead_code)]

// # std::thread::scope (scoped threads): emprestar dados da pilha sem Arc
// thread::spawn exige closure 'static, então não pode pegar &local.
// thread::scope(|s| { s.spawn(..); }) garante que TODAS as threads criadas
// com s.spawn terminam (join automático) antes de scope retornar. Como as
// threads não podem viver mais que as variáveis locais, elas podem pegar
// REFERÊNCIAS (& e até &mut) aos dados da função, sem Arc e sem copiar.
// Nada é "transferido para a pilha da thread": a thread lê os dados no
// lugar original, por referência. As regras de empréstimo continuam: várias
// threads com & ao mesmo dado, ou uma só com &mut.
use std::thread;

fn soma_paralela(dados: &[i32]) -> i32 {
    let (esq, dir) = dados.split_at(dados.len() / 2);
    let mut total_esq = 0;
    thread::scope(|s| {
        s.spawn(|| total_esq = esq.iter().sum()); // &mut total_esq, &esq
        let h = s.spawn(|| dir.iter().sum::<i32>());
        let d = h.join().unwrap(); // pode dar join manual para pegar o valor
        d
    }) + total_esq
}
