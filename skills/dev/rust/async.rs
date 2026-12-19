//! async/await, Future, Pin.
#![allow(dead_code)]

// # Pin e Unpin: por que Futures (async) precisam de Pin (self-referential)
// Uma async fn vira uma máquina de estados (um struct gerado pelo
// compilador) que guarda as variáveis locais vivas entre os .await. Se uma
// local é emprestada através de um .await (let r = &buf; algo.await; uso de
// r), o struct guarda um ponteiro para DENTRO DE SI MESMO: é autorreferencial.
// Mover esse struct de lugar deixaria o ponteiro apontando para a posição
// antiga. Pin<P> (ex.: Pin<&mut F>, Pin<Box<F>>) promete que o valor
// apontado NÃO será mais movido, por isso Future::poll recebe
// self: Pin<&mut Self>.
// Unpin é um auto trait: "mover é seguro mesmo pinado". Quase todo tipo é
// Unpin (i32, String, Vec). Um tipo autorreferencial não pode ser Unpin
// (é !Unpin, via PhantomPinned): ele só fica seguro porque o Pin o impede de
// mover. Os futures de async geralmente são !Unpin.
// Para T: Unpin, Pin não restringe nada (Pin::new, get_mut).
// Para pinar um future !Unpin: Box::pin(fut) (heap) ou std::pin::pin!(fut)
// (pilha). Pin não tem a ver com cancelamento nem com threads.
use std::future::Future;
use std::pin::Pin;

fn guarda(fut: impl Future<Output = u32> + 'static) -> Pin<Box<dyn Future<Output = u32>>> {
    Box::pin(fut) // agora pode ser movido à vontade: o future fica fixo no heap
}

async fn exemplo() -> u32 {
    let buf = [1u32, 2, 3];
    let r = &buf; // referência a uma local...
    std::future::ready(()).await; // ...que atravessa um .await
    r.iter().sum() // => o future gerado é autorreferencial
}

// # MutexGuard através de .await no tokio::spawn: future is not Send
// tokio::spawn exige um future Send (ele pode trocar de thread a cada
// .await). std::sync::MutexGuard NÃO é Send. Se o guard ainda está vivo
// quando o código chega num .await, ele vira parte do estado do future e o
// compilador diz: "future cannot be sent between threads safely ... within
// ... the trait `Send` is not implemented for `MutexGuard<'_, T>`" e aponta
// "await occurs here, with `guard` maybe used later".
// Soluções: (1) solte o guard ANTES do .await, fechando um bloco { } ou com
// drop(guard) (a regra olha o escopo, então prefira o bloco); (2) se
// precisa segurar o lock durante o .await, use tokio::sync::Mutex, cujo
// lock() é async: let g = m.lock().await; (3) mande mensagens por canal.
// Segurar lock síncrono em await também pode travar (deadlock) o executor.
use std::sync::{Arc, Mutex};

async fn tarefa(dados: Arc<Mutex<Vec<u32>>>) {
    let n = {
        let mut g = dados.lock().unwrap();
        g.push(1);
        g.len() // o guard morre no fim deste bloco
    };
    std::future::ready(n).await; // nenhum guard vivo aqui: future é Send
}

fn exige_send<F: std::future::Future + Send>(_: F) {}

fn checa() {
    exige_send(tarefa(Arc::new(Mutex::new(vec![])))); // compila: é Send
}
// Com tokio (crate externa): tokio::spawn só funciona DENTRO de um runtime,
// então main precisa ser #[tokio::main] async fn main():
//   #[tokio::main]
//   async fn main() {
//       let d = Arc::new(Mutex::new(vec![]));
//       tokio::spawn(tarefa(d)).await.unwrap();
//   }
// Segurando o lock através do await: tokio::sync::Mutex
//   let m = Arc::new(tokio::sync::Mutex::new(0));
//   let mut g = m.lock().await; *g += 1; outra_coisa().await;
