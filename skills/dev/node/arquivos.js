// # Node.js path.join vs path.resolve: juntar caminhos de arquivo (JavaScript, módulo node:path)
// path.join só concatena com o separador certo e normaliza ('..'): o resultado
// pode ser relativo. path.resolve monta um caminho ABSOLUTO, da direita para a
// esquerda, usando process.cwd() se nenhum argumento for absoluto; um argumento
// absoluto no meio "zera" o que veio antes. Para arquivo do projeto, junte com
// __dirname (CommonJS) — nunca concatene strings com '/'.
const path = require('node:path');
path.join('a', 'b', '../c.txt'); // 'a/c.txt'
path.resolve('a', 'b'); // '/diretorio/atual/a/b'
path.resolve('/x', 'y', '/z'); // '/z'
const arquivo = path.join(__dirname, 'dados', 'notas.json'); // relativo a ESTE arquivo
path.basename(arquivo); // 'notas.json'; path.extname -> '.json'; path.dirname

// # Node.js: ler arquivo grande linha por linha sem carregar tudo na memória (readline + stream)
// Não existe fs.readLine. Use node:readline com fs.createReadStream e
// for await. crlfDelay: Infinity trata \r\n como uma quebra só.
const fs = require('node:fs');
const readline = require('node:readline');
async function contarLinhas(caminho) {
  const rl = readline.createInterface({ input: fs.createReadStream(caminho), crlfDelay: Infinity });
  let n = 0;
  for await (const linha of rl) {
    if (linha.trim()) n++;
  }
  return n;
}

// # Node.js Buffer: converter para string, base64, hex e voltar (Buffer.from, toString)
// Buffer = bytes. Texto -> Buffer: Buffer.from(texto, 'utf8'). Buffer -> texto:
// buf.toString('utf8'). base64 nos dois sentidos com 'base64' (ou 'base64url').
// Tamanho em bytes ≠ tamanho da string: Buffer.byteLength('ção') === 5.
const buf = Buffer.from('olá mundo', 'utf8');
const b64 = buf.toString('base64'); // 'b2zDoSBtdW5kbw=='
const deVolta = Buffer.from(b64, 'base64').toString('utf8'); // 'olá mundo'
const hex = buf.toString('hex');
const junto = Buffer.concat([buf, Buffer.from('!')]);

module.exports = { arquivo, contarLinhas, deVolta, hex, junto };
