// # Node.js CLI: ler argumentos da linha de comando com process.argv e util.parseArgs (sem yargs)
// process.argv[0] é o node, [1] o script; os argumentos começam em [2].
// util.parseArgs (nativo, Node 18.3+) entende --flag, -f e valores. Saia com
// process.exitCode = 1 em erro (mensagem no stderr com console.error).
const { parseArgs } = require('node:util');
function lerArgs() {
  const { values, positionals } = parseArgs({
    options: { saida: { type: 'string', short: 'o' }, verbose: { type: 'boolean', short: 'v' } },
    allowPositionals: true,
  });
  return { arquivo: positionals[0], ...values }; // node resumo.js vendas.csv -o out.json -v
}

// # Node.js: ler CSV e somar/agrupar (total por produto): cabeçalho, aspas, linhas vazias
// Antes de escrever o parser, LEIA o arquivo (ler_arquivo) para ver colunas e
// separador. Ache as colunas pelo NOME do cabeçalho, não pela posição. split(',')
// quebra campos com vírgula entre aspas ("Caderno, capa dura"): use um parser
// que respeita aspas (abaixo) ou o pacote csv-parse. Ignore linhas vazias e
// \r. Template string usa crase `${x}`, não aspas simples. Depois RODE e confira
// a saída; se estiver errada, corrija e rode de novo.
const fs = require('node:fs');
function linhaCsv(linha) {
  const campos = [];
  let atual = '', aspas = false;
  for (let i = 0; i < linha.length; i++) {
    const c = linha[i];
    if (c === '"' && aspas && linha[i + 1] === '"') { atual += '"'; i++; }
    else if (c === '"') aspas = !aspas;
    else if (c === ',' && !aspas) { campos.push(atual); atual = ''; }
    else atual += c;
  }
  campos.push(atual);
  return campos;
}
function resumir(caminho) {
  const linhas = fs.readFileSync(caminho, 'utf8').split(/\r?\n/).filter((l) => l.trim());
  const cab = linhaCsv(linhas[0]).map((c) => c.trim());
  const iProd = cab.indexOf('produto'), iQtd = cab.indexOf('quantidade'), iPreco = cab.indexOf('preco');
  const totais = {};
  for (const l of linhas.slice(1)) {
    const c = linhaCsv(l);
    totais[c[iProd]] = (totais[c[iProd]] ?? 0) + Number(c[iQtd]) * Number(c[iPreco]);
  }
  for (const [p, v] of Object.entries(totais)) console.log(`${p}: R$ ${v.toFixed(2)}`);
  const geral = Object.values(totais).reduce((a, b) => a + b, 0);
  console.log(`Total geral: R$ ${geral.toFixed(2)}`);
}
if (require.main === module) {
  const { arquivo } = lerArgs();
  if (!arquivo) { console.error('uso: node resumo.js arquivo.csv'); process.exitCode = 1; }
  else resumir(arquivo);
}

module.exports = { lerArgs, linhaCsv, resumir };
