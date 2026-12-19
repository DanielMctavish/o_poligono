# Node.js com TypeScript: tsx vs ts-node e node arquivo.ts (type stripping)

`tsx` é uma FERRAMENTA (npm, esbuild) que executa arquivos .ts direto — não
tem nada a ver com arquivos `.tsx` do React. Rápido, aceita ESM e CommonJS,
não checa tipos. `ts-node` faz o mesmo, é mais lento e chato com ESM. Nenhum
dos dois checa tipos de verdade no dia a dia: rode `tsc --noEmit` para isso.
Node 22.18+/23.6+: `node app.ts` já roda (type stripping) se o código só usa
sintaxe "apagável" (sem enum, namespace, parameter properties) e os imports
locais têm extensão `.ts`. Em produção: compile com `tsc` para JS, ou use o
type stripping do Node.

```sh
npm install -D typescript tsx @types/node
npx tsx src/index.ts          # rodar
npx tsx watch src/index.ts    # reinicia ao salvar
npx tsc --noEmit              # checar tipos
node src/index.ts             # Node 23.6+: sem ferramenta
```

```json
{ "scripts": { "dev": "tsx watch src/index.ts", "build": "tsc", "start": "node dist/index.js" } }
```

# Prisma com Node.js: instalar, prisma init, schema, migrate e primeira consulta

Instale LOCAL (não -g): `npm install -D prisma` e `npm install @prisma/client`.
`npx prisma init` cria prisma/schema.prisma e .env (DATABASE_URL). Depois de
editar o schema: `npx prisma migrate dev --name init` (cria tabelas e gera o
client); se só mudou o schema sem migrar: `npx prisma generate`. Use os
métodos tipados (findMany, create); $queryRaw só para SQL cru. No Prisma 7+
o `prisma init` usa o generator `prisma-client` com `output`: importe o client
do caminho gerado (veja o schema), não invente.

```prisma
model Usuario {
  id    Int    @id @default(autoincrement())
  email String @unique
  nome  String?
}
```

```js
const { PrismaClient } = require('@prisma/client');
const prisma = new PrismaClient(); // UMA instância para o app todo
async function main() {
  await prisma.usuario.create({ data: { email: 'a@a.com', nome: 'Ana' } });
  console.log(await prisma.usuario.findMany({ where: { nome: { contains: 'An' } } }));
}
main().finally(() => prisma.$disconnect());
```
