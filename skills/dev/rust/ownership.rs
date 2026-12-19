//! Ownership (posse): move, Copy, &str e String.
#![allow(dead_code, unused_variables)]

// # Diferença entre mover (move) e copiar (Copy): por que depois de let b = a a String não pode mais ser usada e o i32 pode
// Atribuir ou passar um valor por valor faz um MOVE: a posse passa para b e
// a deixa de poder ser usado (erro E0382 "use of moved value"). Não tem a ver
// com o heap ser "liberado" no move: nada é liberado, só a posse muda.
// Tipos que implementam o trait Copy (i32, f64, bool, char, &T, tuplas e
// arrays de tipos Copy) são copiados bit a bit, e a continua válido.
// String não é Copy porque é dona de um buffer no heap: uma cópia bit a bit
// faria dois donos e o buffer seria liberado duas vezes (double free).
// Regra: um tipo com Drop (ou com campo que não é Copy) não pode ser Copy.
// Para duplicar uma String use .clone() (cópia profunda, explícita).
// Não confunda com a palavra-chave `move` das closures: é outro assunto.
fn move_vs_copy() {
    let a = String::from("oi");
    let b = a; // move: `a` não pode mais ser usado
    let c = b.clone(); // cópia profunda explícita: b e c válidos

    let x: i32 = 5;
    let y = x; // Copy: x e y válidos
    println!("{b} {c} {x} {y}");
}

#[derive(Debug, Clone, Copy)] // Copy exige Clone e todos os campos Copy
struct Ponto {
    x: i32,
    y: i32,
}

// # &str vs String: em parâmetros de função e em campos de struct
// String: texto dono do seu buffer no heap, pode crescer (push_str).
// &str: fatia emprestada (ponteiro + tamanho) de um texto que pertence a
// outro (uma String, um literal 'static, parte de um arquivo).
// Parâmetro: receba &str quando só vai ler; aceita &String (deref coercion)
// e literais. Receba String só quando a função vai guardar o texto.
// Campo de struct: use String (a struct é dona do texto). &str em campo
// exige lifetime (struct Nome<'a> { s: &'a str }) e prende a struct ao
// dono do texto; só vale a pena para structs temporárias, como parsers.
fn conta_letras(s: &str) -> usize {
    s.chars().count()
}

struct Usuario {
    nome: String, // dono: o caso normal
}

struct Token<'a> {
    texto: &'a str, // empréstimo: não pode viver mais que o texto original
}

fn uso() {
    let dono = String::from("ana");
    conta_letras(&dono); // &String vira &str sozinho
    conta_letras("literal");
    let u = Usuario { nome: dono };
}

// # Shadowing (sombreamento) vs variável mut: diferença
// REGRA 1: shadowing é um NOVO `let` com o mesmo nome, e funciona NO MESMO
// ESCOPO (o caso mais comum), não só em bloco interno.
// REGRA 2: a variável nova pode ter OUTRO TIPO (ex.: &str -> i32); com mut
// o tipo nunca muda.
// REGRA 3: a variável nova é imutável (salvo `let mut`); mut altera a MESMA
// variável por atribuição, sem `let`.
// Num bloco interno, a sombra vale só até o `}`; depois volta a antiga.
// ERRADO: dizer que shadowing só existe em escopo interno.
fn shadowing() {
    let entrada = "42"; // &str
    let entrada: i32 = entrada.parse().unwrap(); // novo tipo, mesmo nome
    let entrada = entrada * 2; // 84, ainda imutável

    let mut total = 0;
    total += entrada; // mut: mesma variável
    // total = "texto"; // erro: mut não muda o tipo
    {
        let total = "sombra"; // só dentro do bloco
    }
    println!("{total}"); // 84
}
