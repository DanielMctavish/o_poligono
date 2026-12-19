// # Node.js async/await: tratar erros com try/catch e promise rejeitada sem catch (unhandledRejection)
// Em JavaScript (Node): await dentro de try/catch; o erro "sobe" como exceção.
// Promise rejeitada sem .catch/await: desde o Node 15 o processo ENCERRA com
// erro (unhandled rejection). Sempre faça await ou .catch em toda promise.
// Esquecer o await é bug comum: a função devolve uma Promise, não o valor.
const fs = require('node:fs/promises');

async function lerConfig(caminho) {
  try {
    const texto = await fs.readFile(caminho, 'utf8');
    return JSON.parse(texto);
  } catch (err) {
    if (err.code === 'ENOENT') return {}; // arquivo não existe: padrão
    throw err; // outros erros: repasse
  }
}
lerConfig('config.json').catch((err) => { console.error(err); process.exitCode = 1; });

// # Node.js: várias requisições em paralelo com async/await (Promise.all) em vez de uma por uma
// Em JavaScript (Node.js): await dentro de for = sequencial (lento).
// Crie todas as promises primeiro e espere juntas. Promise.all falha se UMA
// falhar; Promise.allSettled devolve {status, value|reason} de todas.
async function buscarTodos(urls) {
  const respostas = await Promise.all(urls.map((u) => fetch(u)));
  return Promise.all(respostas.map((r) => r.json()));
}
async function buscarSemFalhar(urls) {
  const res = await Promise.allSettled(urls.map((u) => fetch(u).then((r) => r.json())));
  return res.filter((r) => r.status === 'fulfilled').map((r) => r.value);
}

// # Node.js: limitar concorrência de promises (ex.: 5 requisições por vez), sem Promise.limit
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// Não existe Promise.limit. Use um pool de N "trabalhadores" que pegam o próximo
// item da fila (ou o pacote p-limit). Mantém a ordem dos resultados.
async function mapLimitado(itens, limite, fn) {
  const resultados = new Array(itens.length);
  let proximo = 0;
  async function trabalhador() {
    while (proximo < itens.length) {
      const i = proximo++;
      resultados[i] = await fn(itens[i], i);
    }
  }
  await Promise.all(Array.from({ length: Math.min(limite, itens.length) }, trabalhador));
  return resultados;
}
// uso: await mapLimitado(urls, 5, (u) => fetch(u).then((r) => r.json()))

module.exports = { lerConfig, buscarTodos, buscarSemFalhar, mapLimitado };
