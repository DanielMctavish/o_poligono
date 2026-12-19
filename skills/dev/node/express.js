// # Express: middleware, next() e a ordem de execução (app.use, rotas, 404 e erro por último)
// Em JavaScript. Tudo roda na ORDEM em que foi registrado: cada middleware recebe
// (req, res, next) e ou responde ou chama next(). Ordem correta do arquivo:
// 1) app.use(express.json()) e outros globais; 2) rotas; 3) 404; 4) erro (4 args).
// O 404 é um middleware comum no FIM (não existe "notFound()" do Express): só é
// alcançado se nenhuma rota respondeu. Middleware de erro tem EXATAMENTE 4
// parâmetros (err, req, res, next) e vem depois de tudo.
const express = require('express');
const app = express();

app.use(express.json());
app.use((req, res, next) => {
  const inicio = Date.now();
  res.on('finish', () => console.log(req.method, req.originalUrl, res.statusCode, Date.now() - inicio + 'ms'));
  next(); // sem next() a requisição fica pendurada
});

// (rotas aqui; ver lição de req.params/req.query abaixo)
app.use((req, res) => res.status(404).json({ erro: `rota ${req.method} ${req.path} não existe` }));

// eslint-disable-next-line no-unused-vars
app.use((err, req, res, next) => {
  if (err.type === 'entity.parse.failed') return res.status(400).json({ erro: 'JSON inválido' });
  console.error(err);
  res.status(err.status || 500).json({ erro: err.status ? err.message : 'erro interno' });
});

// # Express: retornar 404 para rotas que não existem (middleware no fim) — código
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// Coloque DEPOIS de todas as rotas um app.use sem caminho: se chegou nele,
// nenhuma rota respondeu. Não existe notFound() pronto no Express.
//   app.use((req, res) => res.status(404).json({ erro: 'rota não existe' }));
// Item inexistente numa rota que existe (GET /itens/99): a própria rota
// responde return res.status(404).json({ erro: 'item não encontrado' }).

// # Express: pegar parâmetros da rota (req.params) e query string (req.query) e body (req.body)
// Em JavaScript (Node.js). /itens/:id -> req.params.id;
// /itens?ordem=desc -> req.query.ordem; JSON enviado -> req.body (precisa de
// express.json()). params e query são SEMPRE string: converta e valide.
const router = express.Router();
router.get('/itens/:id', (req, res) => {
  const id = Number(req.params.id); // params e query são SEMPRE string
  const { ordem = 'asc', pagina = '1' } = req.query; // /itens/7?ordem=desc&pagina=2
  if (!Number.isInteger(id)) return res.status(400).json({ erro: 'id inválido' });
  res.json({ id, ordem, pagina: Number(pagina) });
});
router.post('/itens', (req, res) => {
  const { nome } = req.body ?? {};
  if (typeof nome !== 'string' || !nome.trim()) return res.status(400).json({ erro: 'nome obrigatório' });
  res.status(201).json({ nome });
});
// app.use('/api', router);  // antes do 404

// # Express 4 vs Express 5: erros em rotas async (async/await), next(err) e asyncHandler
// Express 4 NÃO pega promise rejeitada: um throw/await que falha dentro de rota
// async vira unhandledRejection (requisição pendura ou processo cai). Faça
// try/catch + next(err), ou embrulhe com asyncHandler. Express 5 (npm install
// express hoje instala a 5) repassa a rejeição para o middleware de erro sozinho.
// No 5 também: req.body é undefined sem body (use req.body ?? {}), e rotas com
// curinga mudaram: '/*' virou '/*splat'.
const asyncHandler = (fn) => (req, res, next) => Promise.resolve(fn(req, res, next)).catch(next);
const rotaLenta = asyncHandler(async (req, res) => {
  const dados = await Promise.resolve({ ok: true }); // se rejeitar, vai para o handler de erro
  res.json(dados);
});
// app.get('/lento', rotaLenta);  // registre ANTES do 404 e do handler de erro

module.exports = { app, router, asyncHandler, rotaLenta };
