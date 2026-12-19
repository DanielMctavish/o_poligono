// # API REST CRUD completa com Express: validação, status 201/204/400/404 e JSON inválido (checklist)
// Em JavaScript. Checklist: express.json() (sem body-parser); req.params.id é
// STRING -> Number(); uma função valida o body para POST e PUT/PATCH (tipos com
// typeof e trim, booleano com typeof === 'boolean', inteiro com
// Number.isInteger); POST 201, DELETE 204, id inexistente 404, dados ruins 400;
// 404 de rota e handler de erro (JSON malformado = 400) no FIM; req.body ?? {}
// (Express 5 deixa undefined sem body). Persistir? use sqlite em arquivo.
const express = require('express');
const app = express();
app.use(express.json());

let proximoId = 1;
const tarefas = [];

function validar(body, parcial = false) {
  const { titulo, feita } = body ?? {};
  if (!parcial || titulo !== undefined) {
    if (typeof titulo !== 'string' || !titulo.trim()) return 'titulo deve ser texto não vazio';
  }
  if (feita !== undefined && typeof feita !== 'boolean') return 'feita deve ser true/false';
  return null;
}
const acharTarefa = (req) => tarefas.find((t) => t.id === Number(req.params.id));

app.get('/tarefas', (req, res) => res.json(tarefas));
// GET /tarefas/:id igual ao início do PATCH: acharTarefa ou 404
app.post('/tarefas', (req, res) => {
  const erro = validar(req.body);
  if (erro) return res.status(400).json({ erro });
  const t = { id: proximoId++, titulo: req.body.titulo.trim(), feita: req.body.feita ?? false };
  tarefas.push(t);
  res.status(201).json(t);
});
app.patch('/tarefas/:id', (req, res) => {
  const t = acharTarefa(req);
  if (!t) return res.status(404).json({ erro: 'tarefa não encontrada' });
  const erro = validar(req.body, true);
  if (erro) return res.status(400).json({ erro });
  const { titulo, feita } = req.body;
  if (titulo !== undefined) t.titulo = titulo.trim();
  if (feita !== undefined) t.feita = feita;
  res.json(t);
});
app.delete('/tarefas/:id', (req, res) => {
  const i = tarefas.findIndex((t) => t.id === Number(req.params.id));
  if (i === -1) return res.status(404).json({ erro: 'tarefa não encontrada' });
  tarefas.splice(i, 1);
  res.status(204).end();
});
// rotas acima; abaixo 404 e erro (sempre por último)

app.use((req, res) => res.status(404).json({ erro: 'rota não existe' }));
app.use((err, req, res, next) => { // eslint-disable-line no-unused-vars
  if (err.type === 'entity.parse.failed') return res.status(400).json({ erro: 'JSON inválido' });
  res.status(500).json({ erro: 'erro interno' });
});
// SEM app.listen o processo termina na hora e nada fica rodando: nunca esqueça.
const PORT = Number(process.env.PORT) || 3000;
if (require.main === module) app.listen(PORT, () => console.log(`API em http://localhost:${PORT}`));

module.exports = { app };
