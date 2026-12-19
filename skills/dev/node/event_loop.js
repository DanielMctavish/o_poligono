// # Node.js event loop: ordem de process.nextTick, Promise.then (microtask), setTimeout 0 e setImmediate
// Exemplo em JavaScript (Node.js). Ordem real:
// 1. código síncrono; 2. fila do process.nextTick; 3. microtasks (Promise.then,
// queueMicrotask); 4. fases do event loop: timers (setTimeout/setInterval) ->
// pending callbacks -> poll (I/O) -> check (setImmediate) -> close callbacks.
// Depois de CADA callback, o Node esvazia nextTick e microtasks de novo.
// setTimeout(0) vs setImmediate no módulo principal: ordem NÃO determinística
// (depende de quanto demorou o boot). Dentro de um callback de I/O (fs.readFile),
// setImmediate sai SEMPRE antes do setTimeout.
console.log('1 sync');
setTimeout(() => console.log('timeout'), 0);
setImmediate(() => console.log('immediate'));
Promise.resolve().then(() => console.log('3 promise'));
process.nextTick(() => console.log('2 nextTick'));
// saída: 1 sync, 2 nextTick, 3 promise, depois timeout/immediate (qualquer ordem)

// # O que é o event loop do Node.js e quais são suas fases (na ordem certa)
// Event loop = o laço que, numa única thread JavaScript, pega callbacks prontos
// e os executa; o I/O (rede, disco) é feito pelo sistema/libuv em paralelo.
// As 6 fases, SEMPRE nesta ordem, em cada volta:
//   1) timers: callbacks de setTimeout/setInterval vencidos;
//   2) pending callbacks: alguns erros de I/O adiados (ex.: TCP);
//   3) idle/prepare: uso interno;
//   4) poll: espera e executa callbacks de I/O (fs, rede);
//   5) check: callbacks de setImmediate;
//   6) close callbacks: socket.on('close').
// process.nextTick e microtasks (Promise.then) NÃO são fase: rodam entre um
// callback e outro, antes de seguir. Não diga que timers rodam na poll.
const fases = ['timers', 'pending callbacks', 'idle/prepare', 'poll', 'check', 'close callbacks'];

// # process.nextTick trava o event loop (starvation); quando usar nextTick, queueMicrotask ou setImmediate
// nextTick roda ANTES de qualquer I/O e de promises. Se um nextTick agenda outro
// nextTick (recursão), o loop nunca chega na fase de I/O: o servidor para de
// responder. Mesmo vale para promises encadeadas sem fim. Use nextTick só para
// emitir um evento/erro depois que o chamador registrou os listeners. Para
// "dividir trabalho" e deixar o I/O respirar, use setImmediate.
function processarEmPartes(itens, fazer, fim) {
  let i = 0;
  function lote() {
    const limite = Math.min(i + 1000, itens.length);
    for (; i < limite; i++) fazer(itens[i]);
    if (i < itens.length) setImmediate(lote); // libera o loop entre lotes
    else fim();
  }
  lote();
}

module.exports = { processarEmPartes, fases };
