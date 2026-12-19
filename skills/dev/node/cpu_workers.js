// # Node.js: cálculo pesado (CPU, loop síncrono) bloqueia o servidor: worker_threads
// Responda em JavaScript (Node). Código síncrono pesado trava o event loop:
// nenhuma outra requisição é atendida. Para CPU use worker_threads (thread no
// mesmo processo, barato, troca mensagens). child_process é para rodar OUTRO
// programa; cluster é para várias cópias do servidor HTTP (uma por núcleo).
// Em produção, use um pool (ex.: piscina) em vez de criar worker por requisição.
const { Worker, isMainThread, parentPort, workerData } = require('node:worker_threads');

function calcularNoWorker(n) {
  return new Promise((resolve, reject) => {
    const w = new Worker(__filename, { workerData: n });
    w.once('message', resolve);
    w.once('error', reject);
    w.once('exit', (code) => code !== 0 && reject(new Error('worker saiu ' + code)));
  });
}

if (!isMainThread) {
  let soma = 0;
  for (let i = 0; i < workerData; i++) soma += i; // trabalho pesado aqui
  parentPort.postMessage(soma);
}
// na rota: app.get('/calc', async (req, res) => res.json({ r: await calcularNoWorker(1e9) }))

// # Node.js worker_threads: compartilhar dados entre threads (postMessage, SharedArrayBuffer, Atomics)
// No Node cada worker tem sua memória. Formas de trocar dados:
// 1) postMessage(obj): o objeto é COPIADO (structured clone);
// 2) transferir um ArrayBuffer: postMessage(buf, [buf]) move sem copiar;
// 3) SharedArrayBuffer: memória realmente compartilhada; use Atomics para
//    ler/escrever sem condição de corrida.
const compartilhado = new SharedArrayBuffer(4);
const contador = new Int32Array(compartilhado);
// new Worker('./w.js', { workerData: compartilhado }) e no worker:
// c = new Int32Array(workerData); Atomics.add(c, 0, 1);
Atomics.add(contador, 0, 1);

module.exports = { calcularNoWorker };
