// # Node.js: ler o body de uma requisição POST no módulo http puro (sem Express, sem req.body)
// O req do node:http NÃO tem req.body: o corpo chega em pedaços (é um stream).
// Junte os chunks com for await, converta para texto e faça JSON.parse dentro
// de try (JSON malformado -> responda 400). Escreva esta função na resposta:
const http = require('node:http');

async function lerBody(req) {
  const partes = [];
  for await (const chunk of req) partes.push(chunk);
  const texto = Buffer.concat(partes).toString('utf8');
  return texto ? JSON.parse(texto) : {};
}
// uso: http.createServer(async (req, res) => { const body = await lerBody(req); ... })

// # Node.js: servidor HTTP simples sem Express (módulo node:http, createServer, rotas e JSON)
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// Responda com writeHead(status, headers) + end. Roteie por req.method e
// pela URL (new URL(req.url, base).pathname).
function enviar(res, status, dados) {
  res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' });
  res.end(JSON.stringify(dados));
}

const itens = [];
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, `http://${req.headers.host}`); // url.pathname, url.searchParams
  try {
    if (req.method === 'GET' && url.pathname === '/itens') return enviar(res, 200, itens);
    if (req.method === 'POST' && url.pathname === '/itens') {
      const body = await lerBody(req);
      if (!body.nome) return enviar(res, 400, { erro: 'nome é obrigatório' });
      itens.push(body);
      return enviar(res, 201, body);
    }
    enviar(res, 404, { erro: 'não encontrado' });
  } catch (err) {
    enviar(res, err instanceof SyntaxError ? 400 : 500, { erro: err.message });
  }
});
if (require.main === module) server.listen(Number(process.env.PORT) || 3000, () => console.log('http://localhost:3000'));

module.exports = { server, lerBody };
