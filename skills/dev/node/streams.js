// # Node.js stream.pipeline vs .pipe(): por que usar pipeline (erros e limpeza)
// Em JavaScript (Node). .pipe() NÃO repassa erros: se a leitura falhar, a
// escrita fica aberta (vazamento de descritor) e o erro pode derrubar o
// processo. pipeline() liga os streams, propaga o erro de qualquer etapa,
// destrói todos e avisa no fim. Use a versão com promise (node:stream/promises).
// Etapas podem ser async generators (transformar sem criar classe).
const fs = require('node:fs');
const zlib = require('node:zlib');
const { pipeline } = require('node:stream/promises');

async function comprimir(origem, destino) {
  await pipeline(fs.createReadStream(origem), zlib.createGzip(), fs.createWriteStream(destino));
}
async function maiusculas(origem, destino) {
  await pipeline(
    fs.createReadStream(origem, 'utf8'),
    async function* (fonte) {
      for await (const pedaco of fonte) yield pedaco.toUpperCase();
    },
    fs.createWriteStream(destino),
  );
}

// # Node.js backpressure em streams: write() retorna false e evento 'drain'
// Backpressure = o destino (Writable) está mais lento que a origem. Sinal:
// writable.write(chunk) RETORNA false (buffer passou do highWaterMark). Quem
// ESCREVE deve parar e esperar o evento 'drain' antes de continuar. pipeline()
// e .pipe() fazem isso sozinhos; você só cuida manualmente quando chama
// write() num loop.
const { once } = require('node:events');
async function escreverMuitasLinhas(destino, total) {
  const out = fs.createWriteStream(destino);
  for (let i = 0; i < total; i++) {
    if (!out.write(`linha ${i}\n`)) await once(out, 'drain'); // respeita backpressure
  }
  out.end();
  await once(out, 'finish');
}

module.exports = { comprimir, maiusculas, escreverMuitasLinhas };
