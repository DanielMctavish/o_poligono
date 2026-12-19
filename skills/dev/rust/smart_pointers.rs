//! Smart pointers e interior mutability.
#![allow(dead_code, unused_variables)]

// # Box<T> vs Rc<T> vs Arc<T> (smart pointers)
// Box<T>: um dono só; o valor fica no HEAP e o Box (um ponteiro) fica onde
//   a variável estiver. Usos: tipo recursivo (lista, árvore), trait object
//   Box<dyn Trait>, mover um valor grande sem copiá-lo.
// Rc<T>: vários donos na MESMA thread; contador de referências não
//   atômico; Rc::clone só incrementa o contador. Dá só acesso & (leitura):
//   para mutar use Rc<RefCell<T>>. Não é Send.
// Arc<T>: como Rc, mas com contador atômico: vários donos entre threads.
//   Para mutar entre threads: Arc<Mutex<T>> ou Arc<RwLock<T>>.
// O valor é liberado quando o último dono (Rc/Arc) sai de escopo.
use std::rc::Rc;
use std::sync::Arc;

enum Lista {
    No(i32, Box<Lista>), // sem Box o tamanho seria infinito
    Fim,
}

fn uso() {
    let a = Rc::new(String::from("compartilhado"));
    let b = Rc::clone(&a);
    assert_eq!(Rc::strong_count(&a), 2);

    let n = Arc::new(5);
    let n2 = Arc::clone(&n);
    std::thread::spawn(move || println!("{n2}")).join().unwrap();
}

// # RefCell<T> e Cell<T>: interior mutability (mutabilidade interior)
// Permitem mutar através de uma referência &. RefCell checa as regras de
// empréstimo em TEMPO DE EXECUÇÃO: borrow() dá Ref (leitura), borrow_mut()
// dá RefMut (escrita). Dois borrow_mut() vivos ao mesmo tempo (ou borrow +
// borrow_mut) causam PANIC "already borrowed" (BorrowMutError); para não
// dar panic use try_borrow_mut(), que devolve Result.
// Cell<T> nunca entrega referência ao conteúdo: você copia o valor para
// fora com get() (só se T: Copy) e troca com set(), replace() ou take().
// Sem custo de contador; ideal para números e flags.
// Nenhum dos dois é Sync: entre threads use Mutex, RwLock ou atomics.
use std::cell::{Cell, RefCell};

fn interior() {
    let lista = RefCell::new(vec![1]);
    lista.borrow_mut().push(2); // RefMut temporário, já liberado
    {
        let _a = lista.borrow_mut();
        assert!(lista.try_borrow_mut().is_err()); // borrow_mut() aqui = panic
    }
    let contador = Cell::new(0);
    contador.set(contador.get() + 1);
}

// # Árvore com ponteiro para o pai: Rc, Weak e RefCell sem ciclo (vazamento)
// Filhos: Rc (o pai é DONO dos filhos). Pai: Weak (não é dono), senão pai
// e filho se mantêm vivos para sempre (ciclo de Rc = vazamento de memória).
// RefCell permite trocar `pai` e adicionar filhos depois de criar o nó.
// Rc::downgrade(&rc) cria o Weak; weak.upgrade() devolve Option<Rc<T>>
// (None se o pai já foi liberado).
mod arvore {
    use std::cell::RefCell;
    use std::rc::{Rc, Weak};

    struct No {
        valor: i32,
        pai: RefCell<Weak<No>>,
        filhos: RefCell<Vec<Rc<No>>>,
    }

    fn novo(valor: i32) -> Rc<No> {
        Rc::new(No { valor, pai: RefCell::new(Weak::new()), filhos: RefCell::new(vec![]) })
    }

    fn adiciona_filho(pai: &Rc<No>, filho: Rc<No>) {
        *filho.pai.borrow_mut() = Rc::downgrade(pai);
        pai.filhos.borrow_mut().push(filho);
    }

    fn arvore() {
        let raiz = novo(1);
        let folha = novo(2);
        adiciona_filho(&raiz, Rc::clone(&folha));
        let valor_pai = folha.pai.borrow().upgrade().map(|p| p.valor);
        assert_eq!(valor_pai, Some(1));
        assert_eq!(Rc::strong_count(&raiz), 1); // Weak não conta como dono
    }
}

// # Trait Drop: ordem de drop (variáveis e campos de struct) e std::mem::drop
// Variáveis locais: drop na ordem INVERSA da declaração (a última primeiro).
// Campos de struct, elementos de tupla e de Vec: na ordem de DECLARAÇÃO
// (o primeiro campo primeiro), depois do Drop::drop da própria struct.
// Chamar x.drop() direto é proibido (erro E0040 "explicit use of
// destructor method"), porque o compilador chamaria de novo no fim do
// escopo (double free). Para soltar antes: drop(x) (std::mem::drop, no
// prelude), que só recebe x por valor e deixa sair de escopo.
// Um tipo com Drop não pode ser Copy. mem::forget(x) evita o drop.
struct Fala(&'static str);

impl Drop for Fala {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Par {
    a: Fala,
    b: Fala,
}

fn ordem() {
    let _x = Fala("x");
    let _y = Fala("y");
    let _p = Par { a: Fala("a"), b: Fala("b") };
    let z = Fala("z");
    drop(z); // imprime "drop z" agora
    // fim: drop a, drop b (campos em ordem), depois drop y, drop x
}
