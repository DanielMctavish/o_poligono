//! Traits, generics, impl Trait e trait objects.
#![allow(dead_code)]

// # impl Trait no argumento vs genérico <T: Trait> vs impl Trait no retorno
// No ARGUMENTO, `fn f(x: impl Trait)` é açúcar para `fn f<T: Trait>(x: T)`:
// mesmo desempenho (monomorfização). Diferenças: com impl Trait não dá para
// usar turbofish (f::<i32>) nem obrigar dois argumentos a ter o MESMO tipo;
// com <T> dá: fn f<T: Trait>(a: T, b: T).
// No RETORNO o sentido inverte: `fn f() -> impl Trait` quer dizer que a
// FUNÇÃO escolhe um tipo concreto, único e escondido (ex.: um iterador ou
// closure, cujo tipo não dá para escrever). Já `fn f<T: Trait>() -> T` deixa
// o CHAMADOR escolher o tipo. impl Trait no retorno não pode devolver tipos
// diferentes em ramos diferentes: para isso use Box<dyn Trait>.
use std::fmt::Display;

fn mostra(x: impl Display) -> String {
    format!("[{x}]")
}

fn iguais<T: PartialEq>(a: T, b: T) -> bool {
    a == b // os dois do mesmo tipo T
}

fn pares(limite: u32) -> impl Iterator<Item = u32> {
    (0..limite).filter(|n| n % 2 == 0) // tipo concreto escondido
}

fn padrao<T: Default>() -> T {
    T::default() // quem chama escolhe: let x: i32 = padrao();
}

// # Lista de tipos diferentes com o mesmo trait: Vec<Box<dyn Trait>>
// Um Vec só guarda um tipo. Para misturar Circulo e Retangulo, guarde trait
// objects: Vec<Box<dyn Forma>>. ANOTE o tipo do Vec: sem a anotação,
// vec![Box::new(Circulo{..}), Box::new(Retangulo{..})] infere
// Vec<Box<Circulo>> pelo primeiro item e dá erro E0308 no segundo.
// A função recebe &[Box<dyn Forma>]; a chamada do método é dinâmica (vtable).
trait Forma {
    fn area(&self) -> f64;
}

struct Circulo {
    raio: f64,
}

struct Retangulo {
    largura: f64,
    altura: f64,
}

impl Forma for Circulo {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.raio * self.raio
    }
}

impl Forma for Retangulo {
    fn area(&self) -> f64 {
        self.largura * self.altura
    }
}

fn soma_areas(formas: &[Box<dyn Forma>]) -> f64 {
    formas.iter().map(|f| f.area()).sum()
}

fn uso() -> f64 {
    let formas: Vec<Box<dyn Forma>> = vec![
        Box::new(Circulo { raio: 1.0 }),
        Box::new(Retangulo { largura: 2.0, altura: 3.0 }),
    ];
    soma_areas(&formas)
}

// # Deref e deref coercion; por que não usar Deref para simular herança
// impl Deref for W { type Target = T; fn deref(&self) -> &T } faz *w virar
// *Deref::deref(&w), e o compilador aplica deref coercion sozinho: &W vira
// &T (e &T vira &U se T: Deref<Target = U>) em argumentos e chamadas de
// método. Ex.: &String -> &str, &Vec<i32> -> &[i32], &Box<T> -> &T.
// DerefMut faz o mesmo para &mut. Deref não dá Debug/Display ao wrapper:
// derive ou implemente.
// Anti-padrão: usar Deref como "herança" (Meu se passa por Vec). Os métodos
// do alvo aparecem no wrapper sem controle, não há polimorfismo (Meu não
// implementa os traits do Vec, nem dá para sobrescrever nada) e confunde a
// leitura. Deref é para smart pointers e wrappers transparentes; para
// reaproveitar comportamento use composição + métodos que delegam, ou traits.
use std::ops::Deref;

#[derive(Debug)]
struct Meu(Vec<i32>);

impl Deref for Meu {
    type Target = Vec<i32>;
    fn deref(&self) -> &Vec<i32> {
        &self.0
    }
}

fn total(xs: &[i32]) -> i32 {
    xs.iter().sum()
}

fn deref_uso() {
    let m = Meu(vec![1, 2, 3]);
    let n = m.len(); // método de Vec via auto-deref
    let t = total(&m); // &Meu -> &Vec<i32> -> &[i32]
    println!("{m:?} {n} {t}");
}

// # Trait objects (dyn Trait), vtable e dyn compatibility (object safety)
// &dyn Trait / Box<dyn Trait> é um ponteiro GORDO: ponteiro para os dados +
// ponteiro para a vtable (tabela com os métodos do tipo concreto, drop,
// size e align). A chamada é indireta, decidida em execução.
// Para virar dyn, o trait precisa ser dyn compatible (antes "object
// safe"): métodos sem parâmetros de tipo genéricos, sem retornar Self, com
// receptor &self/&mut self/Box<Self>..., sem funções associadas sem self,
// sem const associada, e o trait não pode exigir Self: Sized.
// Por que método genérico proíbe: fn f<T>(&self, t: T) é monomorfizado,
// uma versão por T; a vtable teria de ter uma entrada para cada T possível
// (infinitas), então não existe. Saída: `where Self: Sized` no método
// (fica fora da vtable e não pode ser chamado via dyn) ou receber &dyn Any.
trait Desenha {
    fn desenha(&self) -> String;
    fn com<T: std::fmt::Debug>(&self, t: T) -> String
    where
        Self: Sized, // tira o genérico da vtable: o trait continua dyn
    {
        format!("{} {t:?}", self.desenha())
    }
}

// # Dispatch estático (generics, monomorfização) vs dinâmico (dyn Trait): desempenho e tamanho do binário
// Estático: fn f<T: Trait>(x: T) gera UMA CÓPIA da função para cada tipo
// usado (monomorfização). Chamada direta e inlining: mais rápido, mas
// binário MAIOR e compilação mais lenta.
// Dinâmico: fn f(x: &dyn Trait) gera UMA versão só; a chamada passa pela
// vtable (indireta, sem inlining): um pouco mais lento, binário MENOR.
// Também permite coleções mistas (Vec<Box<dyn Trait>>).
// Escolha: generics no caminho quente e quando o tipo é conhecido na
// compilação; dyn para coleções heterogêneas, plugins, reduzir tamanho de
// código ou tempo de compilação. A diferença de velocidade costuma ser
// pequena; meça antes de otimizar.
fn estatico<T: std::fmt::Display>(x: T) -> String {
    x.to_string() // uma cópia para i32, outra para &str...
}

fn dinamico(x: &dyn std::fmt::Display) -> String {
    x.to_string() // uma versão só, chamada via vtable
}

// # Orphan rule (regra do órfão), coerência e o padrão newtype
// Você só pode escrever `impl Trait for Tipo` se o TRAIT ou o TIPO for
// definido na SUA crate (pelo menos um dos dois é local). Pode
// impl MeuTrait for Vec<i32> e impl Display for MeuTipo, mas não
// impl Display for Vec<i32> (os dois são da std): erro E0117.
// Motivo (coerência): garantir que exista no máximo UMA impl de cada trait
// para cada tipo no programa inteiro; se duas crates pudessem implementar
// Display para Vec<i32>, não daria para escolher qual.
// Saída: newtype, uma struct tupla local que embrulha o tipo; custo zero
// em execução. Implemente Deref ou métodos para acessar o conteúdo.
use std::fmt;

struct Lista(Vec<i32>);

impl fmt::Display for Lista {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let partes: Vec<String> = self.0.iter().map(|x| x.to_string()).collect();
        write!(f, "[{}]", partes.join(", "))
    }
}

trait Resumo {
    fn resumo(&self) -> String;
}

impl Resumo for Vec<i32> {
    // permitido: o trait Resumo é local
    fn resumo(&self) -> String {
        format!("{} itens", self.len())
    }
}
