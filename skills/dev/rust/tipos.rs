//! Sistema de tipos: PhantomData, variância, const generics, GATs.
#![allow(dead_code, unused_variables)]

// # PhantomData e o padrão typestate (tipos-estado)
// PhantomData<T> é um campo de tamanho ZERO que diz ao compilador "este
// tipo se comporta como se tivesse um T", sem guardar nenhum T. Usos:
// (1) parâmetro de tipo que não aparece em nenhum campo (senão: erro E0392
// "parameter T is never used"); (2) typestate: o estado é um tipo, e só
// existem os métodos válidos naquele estado, checado na compilação;
// (3) ligar uma lifetime: PhantomData<&'a T> em tipos com ponteiro bruto.
use std::marker::PhantomData;

struct Aberta;
struct Fechada;

struct Porta<Estado> {
    nome: String,
    _estado: PhantomData<Estado>, // custo zero em memória
}

impl Porta<Fechada> {
    fn nova(nome: &str) -> Self {
        Porta { nome: nome.to_string(), _estado: PhantomData }
    }
    fn abrir(self) -> Porta<Aberta> {
        Porta { nome: self.nome, _estado: PhantomData }
    }
}

impl Porta<Aberta> {
    fn entrar(&self) -> &str {
        &self.nome
    }
    fn fechar(self) -> Porta<Fechada> {
        Porta { nome: self.nome, _estado: PhantomData }
    }
}

fn uso() {
    let p = Porta::nova("sala").abrir();
    p.entrar();
    let p = p.fechar();
    // p.entrar(); // erro de compilação: Porta<Fechada> não tem entrar()
}

// # Variância (variance): covariante, contravariante, invariante; &mut T invariante
// REGRA 1: em Rust, subtipo só existe entre LIFETIMES: 'longo é subtipo de
// 'curto, então &'static str serve onde se pede &'a str. String NÃO é
// subtipo de &str (&String -> &str é deref coercion, outra coisa).
// REGRA 2: covariante = F<'longo> serve onde se pede F<'curto>:
//   &'a T, &T em T, Box<T>, Vec<T>, *const T.
// REGRA 3: contravariante = o inverso; só o ARGUMENTO de fn(T): uma
//   fn(&'a str) (aceita qualquer vida) serve onde se pede fn(&'static str).
// REGRA 4: invariante = tem de ser exatamente igual: &mut T em T, Cell<T>,
//   RefCell<T>, UnsafeCell<T>, *mut T.
// Por que &mut T é invariante: se &mut &'static str aceitasse um
// &mut &'a str, daria para ESCREVER por ele uma referência curta num lugar
// que o resto do código acha que é 'static; quando o dado curto morresse,
// sobraria uma referência pendurada (dangling). &T só lê, então tratar
// &'static como &'a (encurtar) é sempre seguro: covariante.
// ERRADO: usar &String/&str ou String/str como exemplo de variância. Os
// exemplos certos usam lifetimes ('static vs 'a), como o código abaixo.
fn mais_curta<'a>(x: &'a str, _y: &'a str) -> &'a str {
    x
}

fn covariancia() {
    let fixo: &'static str = "literal";
    let local = String::from("local");
    mais_curta(fixo, &local); // &'static vira &'a: covariância
}

fn invariancia<'a>(alvo: &mut &'a str, valor: &'a str) {
    *alvo = valor; // se &mut fosse covariante, 'a poderia ser curto demais
}


// # GATs (generic associated types): exemplo de LendingIterator
// GAT = tipo associado com parâmetros próprios, ex.: type Item<'a>. Estável
// desde 1.65. Caso clássico: um iterador que EMPRESTA de si mesmo
// (lending/streaming iterator), em que cada item é &'a mut [T] ligado ao
// empréstimo de &'a mut self em next. O Iterator normal não consegue,
// porque Item não pode depender da lifetime da chamada de next.
// O `where Self: 'a` na declaração do GAT é exigido pelo compilador.
// Limitação: não funciona com for (só while let), pois não é Iterator.
// AO RESPONDER: copie o trait e o exemplo JanelasMut num bloco de código;
// quem perguntou NÃO vê este material, então não diga "o código mostrado".
trait LendingIterator {
    type Item<'a>
    where
        Self: 'a;
    fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>;
}

/// Janelas mutáveis sobrepostas de um buffer: impossível com Iterator.
struct JanelasMut<'b> {
    buf: &'b mut [i32],
    pos: usize,
    tam: usize,
}

impl<'b> LendingIterator for JanelasMut<'b> {
    type Item<'a> = &'a mut [i32] where Self: 'a;
    fn next<'a>(&'a mut self) -> Option<&'a mut [i32]> {
        let ini = self.pos;
        if ini + self.tam > self.buf.len() {
            return None;
        }
        self.pos += 1;
        Some(&mut self.buf[ini..ini + self.tam])
    }
}

fn usa_janelas() {
    let mut dados = [1, 2, 3, 4];
    let mut it = JanelasMut { buf: &mut dados, pos: 0, tam: 2 };
    while let Some(j) = it.next() {
        j[0] += 10; // cada janela é usada antes de pedir a próxima
    }
}

// # Tipo associado (type Item) vs parâmetro genérico no trait (From<T>): quando usar
// Parâmetro genérico (trait From<T>): um tipo pode implementar o trait
// VÁRIAS vezes, uma por T: impl From<i32> for X e impl From<&str> for X.
// Quem usa escolhe (ou a inferência escolhe) qual.
// Tipo associado (trait Iterator { type Item; }): UMA implementação por
// tipo; o implementador fixa o Item, que vira uma "saída" determinada pelo
// tipo. Vantagem: não precisa anotar (I: Iterator, não Iterator<u32>
// obrigatório) e a inferência funciona melhor.
// Regra: "para cada tipo existe só uma resposta faz sentido" -> associado
// (Iterator::Item, Deref::Target, Add::Output). "O tipo pode se relacionar
// com vários outros" -> genérico (From<T>, Add<Rhs>, PartialEq<Rhs>).
struct Metros(f64);

impl From<i32> for Metros {
    fn from(v: i32) -> Self {
        Metros(v as f64)
    }
}

impl From<f64> for Metros {
    fn from(v: f64) -> Self {
        Metros(v) // segunda impl do MESMO trait genérico: permitido
    }
}
