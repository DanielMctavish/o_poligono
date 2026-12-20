# App Express com frontend estático (pasta public, index.html + app.js com fetch) e API /api no mesmo servidor

Estrutura: `server.js`, `public/index.html`, `public/app.js`, package.json.
Crie a pasta (`mkdir -p "<desktop>/mural/public"`), ou passe o caminho completo direto em `escrever_arquivo`, depois cada
.js/.html com escrever_arquivo, `npm install express` e rode com
iniciar_servidor. express.static serve public em `/` (index.html sozinho);
API em `/api/...`, registrada antes do 404. No front, `fetch('/api/recados')`
com caminho relativo (mesma origem: não precisa de CORS). Use textContent (não
innerHTML) para mostrar texto do usuário.

```js
// server.js
const express = require('express');
const path = require('node:path');
const app = express();
app.use(express.json());
app.use(express.static(path.join(__dirname, 'public')));
const recados = [];
app.get('/api/recados', (req, res) => res.json(recados));
app.post('/api/recados', (req, res) => {
  const texto = req.body?.texto;
  if (typeof texto !== 'string' || !texto.trim()) return res.status(400).json({ erro: 'texto obrigatório' });
  const r = { id: recados.length + 1, texto: texto.trim() };
  recados.push(r);
  res.status(201).json(r);
});
app.listen(process.env.PORT || 3000);
```

```js
// public/app.js  (no index.html: <form id="f"><input name="texto"></form><ul id="lista"></ul>
//                 <script src="app.js"></script>)
const lista = document.querySelector('#lista');
function mostrar(r) { const li = document.createElement('li'); li.textContent = r.texto; lista.append(li); }
fetch('/api/recados').then((r) => r.json()).then((rs) => rs.forEach(mostrar));
document.querySelector('#f').addEventListener('submit', async (e) => {
  e.preventDefault(); // não recarrega a página
  const texto = e.target.texto.value;
  const res = await fetch('/api/recados', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ texto }) });
  if (res.ok) { mostrar(await res.json()); e.target.reset(); }
});
```
