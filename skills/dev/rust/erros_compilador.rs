//! Erros comuns do borrow checker e como corrigir.
#![allow(dead_code, unused_variables, unused_mut)]

// # Erro E0502: cannot borrow as mutable because it is also borrowed as immutable
// Regra do empréstimo: num mesmo trecho, ou várias referências & (leitura),
// ou UMA &mut (escrita), nunca as duas. Com NLL (non-lexical lifetimes) um
// empréstimo só dura até o ÚLTIMO USO da referência, não até o fim do bloco.
// Por isso o erro só aparece se a referência imutável for usada DEPOIS do
// empréstimo mutável. `let r1 = &s; let r2 = &mut s;` sem usar r1 depois
// compila. drop(r1) numa referência não muda nada: o que conta é o uso.
// Correção: termine de usar a referência antes de mutar, ou copie/clone o
// valor que precisa (ex.: let primeiro = v[0]; em vez de &v[0]).
fn e0502() {
    let mut v = vec![1, 2, 3];

    // ERRO E0502:
    // let primeiro = &v[0];  // empréstimo imutável
    // v.push(4);             // empréstimo mutável enquanto `primeiro` vive
    // println!("{primeiro}"); // uso posterior mantém o & vivo

    // Correção 1: usar antes de mutar
    let primeiro = &v[0];
    println!("{primeiro}"); // último uso de `primeiro`
    v.push(4); // ok

    // Correção 2: copiar o valor (i32 é Copy), sem segurar referência
    let primeiro = v[0];
    v.push(5);
    println!("{primeiro}");
}

// # Erro E0597: borrowed value does not live long enough (valor não vive o suficiente)
// A referência é usada depois que o DONO do valor saiu de escopo (seria uma
// referência pendurada, dangling). Copiar o valor para outra variável
// DENTRO do mesmo bloco não resolve: ela morre junto no fim do bloco.
// Correções: (1) declarar o dono no escopo de fora, para viver tanto quanto
// a referência; (2) não guardar referência: guardar o valor (mover/copiar);
// (3) usar a referência só dentro do bloco.
fn e0597() {
    // ERRO: let r; { let x = 5; r = &x; } println!("{r}"); // x morre no }

    let x = 5; // correção 1: o dono vive no escopo de fora
    let r;
    {
        r = &x;
    }
    println!("{r}");

    let r2; // correção 2: guardar o valor, não a referência
    {
        let y = 5;
        r2 = y; // i32 é Copy (para String seria move)
    }
    println!("{r2}");
}

// # Erro E0499: cannot borrow as mutable more than once; split_at_mut
// Só pode existir UMA &mut viva por vez para o mesmo valor.
// CORREÇÃO do código com push: não use split_at_mut aqui. Use uma &mut por
// vez (com NLL a primeira morre no seu último uso), ou chame direto v.push.
// split_at_mut(meio) serve para OUTRA coisa: duas &mut a partes diferentes
// de um slice, sem sobreposição: devolve (&mut [T], &mut [T]).
// REGRA: slice não tem push. esq.push(3) NÃO COMPILA (push é do Vec). Com
// as metades dá para trocar elementos: esq[0] = .., swap, sort, iter_mut.
// Outros jeitos: iter_mut(), chunks_mut(), v.swap(i, j), ou campos
// diferentes de uma struct (&mut s.a e &mut s.b ao mesmo tempo é ok).
fn e0499() {
    let mut v = vec![1, 2];
    // ERRO: let a = &mut v; let b = &mut v; a.push(3); b.push(4);
    let a = &mut v;
    a.push(3); // último uso de `a`
    let b = &mut v; // agora pode
    b.push(4); // v = [1, 2, 3, 4]

    // duas &mut ao mesmo tempo, em partes separadas de um slice:
    let mut w = [1, 2, 3, 4];
    let (esq, dir) = w.split_at_mut(2); // esq = [1, 2], dir = [3, 4]
    esq[0] += dir[0]; // altera elementos: ok, w = [4, 2, 3, 4]
    std::mem::swap(&mut esq[1], &mut dir[1]);
    // esq.push(5); // ERRO E0599: no method named `push` for `&mut [i32]`
}
