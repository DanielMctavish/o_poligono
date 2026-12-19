// # Node.js: requisição HTTP GET e POST com fetch nativo (sem axios, sem node-fetch, sem https.get)
// Node 18+ tem fetch global: não instale nada e não use o módulo https/http
// para isso (https.get com URL http:// dá erro "Protocol not supported").
// fetch NÃO rejeita em 404/500: confira res.ok / res.status. Rejeita só em
// erro de rede (TypeError: fetch failed) ou abort.
async function getJson(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`HTTP ${res.status} em ${url}`);
  return res.json();
}
async function postJson(url, dados) {
  const res = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(dados),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}: ${await res.text()}`);
  return res.json();
}

// # Script Node que baixa JSON de uma URL com fetch, filtra e salva em arquivo (sem instalar pacotes)
// fetch é global: funciona com http:// e https:// (não use require('https')).
// Trate os dois erros: rede (fetch rejeita, ex.: ECONNREFUSED) e status != 200
// (res.ok false). Salve formatado com JSON.stringify(dados, null, 2). Rode com
// `node baixar.js` e mostre o arquivo gerado (cat saida.json).
const fsp = require('node:fs/promises');
async function baixarEFiltrar(url, destino, filtro = () => true) {
  let res;
  try {
    res = await fetch(url, { signal: AbortSignal.timeout(10_000) });
  } catch (err) {
    console.error('erro de rede:', err.cause?.code ?? err.message);
    process.exitCode = 1;
    return;
  }
  if (res.status !== 200) {
    console.error(`HTTP ${res.status}`);
    process.exitCode = 1;
    return;
  }
  const lista = await res.json();
  const filtrados = lista.filter(filtro);
  await fsp.writeFile(destino, JSON.stringify(filtrados, null, 2) + '\n');
  console.log(`salvou ${filtrados.length} itens em ${destino}`);
}
// CHAME a função no fim do script (sem esta linha o script não faz nada):
if (require.main === module) baixarEFiltrar('http://localhost:4000/produtos.json', 'baratos.json', (p) => p.preco < 10);

// # Node.js fetch com timeout: AbortSignal.timeout e AbortController (cancelar requisição)
// Jeito curto: AbortSignal.timeout(ms) — erro err.name === 'TimeoutError'.
// AbortController é para cancelar manualmente (botão, outra condição); se usar
// setTimeout para abortar, faça clearTimeout no finally (senão o timer segura
// o processo aberto). Juntar sinais: AbortSignal.any([s1, s2]).
async function comTimeout(url, ms = 5000) {
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(ms) });
    return await res.json();
  } catch (err) {
    if (err.name === 'TimeoutError') throw new Error(`demorou mais de ${ms} ms`);
    throw err; // AbortError = cancelado manualmente
  }
}
async function cancelavel(url, controller = new AbortController()) {
  const timer = setTimeout(() => controller.abort(), 5000);
  try {
    return await (await fetch(url, { signal: controller.signal })).json();
  } finally {
    clearTimeout(timer);
  }
}

// # Node.js: retry com backoff exponencial em fetch (tentar de novo com espera crescente)
// Sem biblioteca: tente, e em erro de rede ou 5xx/429 espere 2^n * base (+ jitter).
// Não repita 4xx (erro do cliente). Use fetch nativo.
const { setTimeout: esperar } = require('node:timers/promises');
async function fetchComRetry(url, { tentativas = 5, base = 300 } = {}) {
  for (let n = 0; ; n++) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(10_000) });
      if (res.ok) return res.json();
      if (res.status < 500 && res.status !== 429) throw Object.assign(new Error(`HTTP ${res.status}`), { final: true });
      throw new Error(`HTTP ${res.status}`);
    } catch (err) {
      if (err.final || n + 1 >= tentativas) throw err;
      await esperar(base * 2 ** n + Math.random() * 100);
    }
  }
}

module.exports = { baixarEFiltrar, getJson, postJson, comTimeout, cancelavel, fetchComRetry };
