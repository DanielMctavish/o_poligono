// # Depurar Node.js com Chrome DevTools: node --inspect, chrome://inspect e breakpoints
// Não é o "Inspecionar" de uma página: o código roda no Node, não no navegador.
// 1) rode `node --inspect app.js` (ou --inspect-brk para parar na 1ª linha;
//    via npm: NODE_OPTIONS=--inspect npm start);
// 2) abra chrome://inspect no Chrome e clique "inspect" no alvo (ou no ícone
//    verde do Node no DevTools); 3) Sources: breakpoints, watch, call stack.
// No código, `debugger;` para ali quando o inspector está ligado. VS Code: aba
// Run and Debug / "JavaScript Debug Terminal". Só em 127.0.0.1 (padrão).
function calcular(x) {
  debugger; // pausa aqui com --inspect
  return x * 2;
}

// # Node.js vazamento de memória (memory leak): detectar com heap snapshot, --inspect e causas comuns
// Sinal: process.memoryUsage().heapUsed só cresce sob carga constante.
// Investigar: rode com --inspect, aba Memory do DevTools, tire 2-3 heap
// snapshots com tempo entre eles e use "Comparison" para ver o que acumula; ou
// `node --heapsnapshot-signal=SIGUSR2 app.js` e `kill -USR2 <pid>`.
// Causas comuns: cache/Map/array global que nunca esvazia, listeners
// adicionados a cada requisição (MaxListenersExceededWarning), setInterval
// não limpo, closures segurando objetos grandes. Limite caches (LRU/TTL).
setInterval(() => {
  const { heapUsed, rss } = process.memoryUsage();
  console.log(`heap ${(heapUsed / 1e6).toFixed(1)} MB, rss ${(rss / 1e6).toFixed(1)} MB`);
}, 30_000).unref();

// # Logging estruturado em produção no Node.js: pino (JSON, níveis), não só console.log
// console.log é síncrono em alguns destinos, sem níveis e sem formato. Em
// produção use log em JSON (uma linha por evento) com níveis: pino é o mais
// rápido (winston também serve). morgan só loga requisições HTTP, não é
// logger geral. Inclua contexto (ids), nunca senhas/tokens. Com Express:
// pino-http. Em dev: `node app.js | npx pino-pretty`.
const pino = require('pino');
const log = pino({ level: process.env.LOG_LEVEL || 'info', redact: ['req.headers.authorization', 'senha'] });
log.info({ pedidoId: 42, valor: 99.9 }, 'pedido criado');
log.error({ err: new Error('falhou') }, 'erro ao pagar');

module.exports = { calcular, log };
