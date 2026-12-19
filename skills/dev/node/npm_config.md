# npm package.json: o que significam ^ e ~ nas versões (semver)

Versão = MAJOR.MINOR.PATCH. `^1.4.2` aceita qualquer 1.x.x ≥ 1.4.2 (muda minor
e patch, nunca o major). `~1.4.2` aceita só patch: 1.4.x ≥ 1.4.2. `1.4.2` fixo.
Exceção: com major 0, `^0.3.1` só aceita 0.3.x. O package-lock.json grava a
versão exata instalada; `npm ci` instala exatamente o lock.
NÃO invente versões no package.json (ex.: multer ^1.5.2 não existe → npm
ERR! ETARGET). Para adicionar dependência rode `npm install express multer`
sem versão: o npm escolhe a atual e escreve o package.json sozinho.

# npm scripts no package.json e npm run; reiniciar ao salvar com node --watch (sem nodemon)

`npm start` e `npm test` rodam sem "run"; os outros: `npm run dev`. Scripts
enxergam os binários de node_modules/.bin. O Node 18.11+ tem `--watch`
nativo: reinicia ao salvar, não precisa instalar nodemon.

```json
{
  "scripts": {
    "start": "node --env-file-if-exists=.env src/server.js",
    "dev": "node --watch --env-file-if-exists=.env src/server.js",
    "test": "node --test"
  }
}
```

# Node.js variáveis de ambiente com --env-file e process.loadEnvFile (sem dotenv); process.env

O Node 20.6+ lê .env sozinho — nada é carregado "automaticamente", você passa
a flag: `node --env-file=.env app.js` (erro se faltar o arquivo) ou
`--env-file-if-exists=.env` (Node 22.9+). No código: `process.loadEnvFile()`
(Node 21.7+). Valores chegam como STRING: converta (`Number(process.env.PORT)`).
dotenv só é necessário em Node antigo. Num projeto existente, passos pequenos
(uma ferramenta por vez): 1) `.env` e `.env.example` (mesmas chaves, sem
segredos); 2) `.gitignore` com a linha `.env` (NÃO ignore o .env.example);
3) editar_arquivo no server.js trocando valores fixos por process.env;
4) editar_arquivo nos scripts do package.json (`--env-file-if-exists=.env`).

```js
// .env:  PORT=4000   NOME_LOJA=Minha Loja
const PORT = Number(process.env.PORT) || 3000;
const NOME = process.env.NOME_LOJA ?? 'Loja';
if (!process.env.JWT_SECRET) throw new Error('defina JWT_SECRET no .env');
```

# Qual versão do Node.js usar em produção: LTS (Active LTS, Maintenance) e versões pares

Versões PARES (20, 22, 24, 26) viram LTS em outubro e têm ~30 meses de
suporte; ímpares (23, 25) duram ~6 meses: não use em produção. Em produção use
a "Active LTS" mais nova (ou a Maintenance LTS se suas dependências ainda não
suportam). Confira `node --version` e o calendário em
nodejs.org/en/about/previous-releases; fixe a versão em `.nvmrc` ou em
`"engines": { "node": ">=22" }`.
