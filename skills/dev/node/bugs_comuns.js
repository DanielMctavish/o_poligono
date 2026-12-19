// # Corrigir bug em projeto Node/Express: rota devolve {} vazio, sempre 404, undefined (await faltando, string vs número)
// Antes de responder, LEIA os arquivos envolvidos (procurar a rota, ler_arquivo)
// e CORRIJA com editar_arquivo — não só explique. Depois rode/teste.
// Causas mais comuns:
// 1) await faltando: função async devolve Promise; res.json(promise) manda {}.
//    Conserte as DUAS coisas na mesma rota: `(req, res) => {` vira
//    `async (req, res) => {` e `lerNotas()` vira `await lerNotas()`. await
//    fora de função async é SyntaxError. Não tire o await das rotas que já têm.
// 2) req.params / req.query são SEMPRE string: n.id === req.params.id compara
//    1 === '1' -> false -> 404. Converta: Number(req.params.id).
// 3) req.body undefined: faltou app.use(express.json()) ou o header
//    Content-Type: application/json (Express 5: req.body ?? {}).
// 4) rota registrada depois do 404 ou de outra que casa antes ('/:id' antes de
//    '/novos'): mova para cima.
// 5) esqueceu return depois de res.status(...).json(): "Cannot set headers
//    after they are sent".
async function lerNotas() { return [{ id: 1, texto: 'pão' }]; }

// ERRADO:  app.get('/notas', (req, res) => { const notas = lerNotas(); res.json(notas); });
// ERRADO:  notas.find((n) => n.id === req.params.id)
async function listar(req, res) {
  const notas = await lerNotas(); // await!
  res.json(notas);
}
async function buscar(req, res) {
  const notas = await lerNotas();
  const nota = notas.find((n) => n.id === Number(req.params.id)); // número com número
  if (!nota) return res.status(404).json({ erro: 'nota não encontrada' });
  res.json(nota);
}

// # Adicionar rota ou campo em projeto Express existente: seguir o padrão, editar_arquivo, validar inteiro
// Veja a estrutura, ache o router do recurso (procurar), leia o arquivo e copie
// o estilo dele (mesmo formato de erro { erro }, mesmo db, mesmo Router). Insira
// a rota nova com editar_arquivo, sem reescrever o arquivo e SEM apagar as
// rotas que já existem (GET/POST continuam). Truque para inserir no fim: use
// como trecho antigo a linha `module.exports = router;` e como trecho novo a
// rota nova seguida da mesma linha `module.exports = router;`.
// Inteiro: Number.isInteger(x) (typeof x === 'number' aceita 1.5 e NaN).
// Body pode faltar: const { quantidade } = req.body ?? {}. Valide 404 antes
// de 400 quando a regra depende do recurso (ex.: estoque não pode ficar negativo).
function patchEstoque(db) {
  return (req, res) => {
    const produto = db.buscar(Number(req.params.id));
    if (!produto) return res.status(404).json({ erro: 'produto não encontrado' });
    const { quantidade } = req.body ?? {};
    if (!Number.isInteger(quantidade)) return res.status(400).json({ erro: 'quantidade deve ser inteiro' });
    if (produto.estoque + quantidade < 0) return res.status(400).json({ erro: 'estoque ficaria negativo' });
    produto.estoque += quantidade;
    res.json(produto);
  };
}
// router.patch('/:id/estoque', patchEstoque(db));

module.exports = { listar, buscar, patchEstoque };
