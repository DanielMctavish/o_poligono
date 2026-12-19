# Node.js CommonJS vs ES modules (ESM): require vs import, ativar "type": "module", .mjs/.cjs

Responda em JavaScript. CommonJS: `require` / `module.exports` (padrão em `.js`
sem configuração). ESM: `import` / `export`. Para ativar ESM no projeto inteiro
ponha `"type": "module"` no package.json (aí `.cjs` continua CommonJS); ou use
a extensão `.mjs` num arquivo só. NÃO existe mais `--experimental-modules`.
Em ESM: import relativo precisa da extensão (`./db.js`), não há `require`,
`__dirname`, `__filename` nem `module.exports`.

```js
// package.json: { "type": "module" }
import express from 'express';
import { lerNotas } from './repo.js';   // extensão obrigatória
export function soma(a, b) { return a + b; }
export default soma;
```

# Node.js __dirname e __filename em ES modules ("type": "module"): import.meta.dirname

`__dirname is not defined in ES module scope`: em ESM use
`import.meta.dirname` / `import.meta.filename` (Node 20.11+). Em versões
antigas, derive de `import.meta.url`. Use isso para abrir arquivos relativos ao
PRÓPRIO arquivo (não ao diretório onde o comando roda, `process.cwd()`).

```js
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = import.meta.dirname ?? path.dirname(fileURLToPath(import.meta.url));
const config = JSON.parse(await readFile(path.join(dir, 'config.json'), 'utf8'));
```

# Criar projeto Node ESM ("type": "module") que lê arquivo relativo ao próprio módulo: checklist

1) package.json com `"type": "module"` (sem ele, `import` dá "Cannot use import
statement outside a module"); 2) o arquivo de dados fica NA MESMA PASTA do
módulo que o lê (ex.: src/config.js lê src/config.json); 3) no módulo,
`path.join(import.meta.dirname, 'config.json')`; 4) import relativo com
extensão (`./src/config.js`); 5) RODE de outra pasta
(`cd ~ && node ~/Desktop/app/index.js`) e mostre a saída; erro? corrija e rode.

# Node.js ERR_REQUIRE_ESM: importar módulo ESM a partir de CommonJS (require de ESM, import() dinâmico)

Node 20.19+ / 22.12+: `require('./mod.mjs')` funciona para módulos ESM sem
top-level await. Em versões antigas (ou se o módulo usa top-level await) dá
ERR_REQUIRE_ESM: use `import()` dinâmico, que devolve uma Promise e funciona
em CommonJS. Pacotes só-ESM (node-fetch 3, chalk 5) têm o mesmo caso.

```js
// arquivo.cjs / CommonJS
async function main() {
  const { default: chalk } = await import('chalk');
  const { soma } = await import('./util.mjs');
  console.log(chalk.green(soma(1, 2)));
}
main();
```

# Node.js top-level await (await fora de função async)

Funciona sem flag (Node 14.8+), mas SÓ em ES modules: arquivo `.mjs` ou
projeto com `"type": "module"`. Em CommonJS dá SyntaxError: embrulhe numa
`async function main()`. A flag `--experimental-top-level-await` é obsoleta.

```js
// app.mjs
import { readFile } from 'node:fs/promises';
const dados = JSON.parse(await readFile('dados.json', 'utf8'));
console.log(dados);
```

# Node.js prefixo node: nos imports (node:fs, node:path, node:test)

`node:` diz que é módulo NATIVO do Node, nunca um pacote do npm com o mesmo
nome (ex.: um pacote malicioso "fs" em node_modules), deixa claro no código o
que é nativo, e alguns módulos só existem com prefixo: `node:test`,
`node:sqlite`, `node:sea`. Funciona em require e import. Prefira sempre:
`require('node:fs/promises')`, `import path from 'node:path'`.
