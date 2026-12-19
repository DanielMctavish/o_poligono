# Criar do zero um app (projeto) React novo com Vite em ~/Desktop (create-react-app descontinuado): npm create vite, componentes, build

Vale para qualquer app novo do zero (app de compras com quantidade,
comprado e quantos faltam; cronômetro; contador). create-react-app foi
descontinuado (fev/2025): não use. React = JSX com
`useState` (não Vue, não HTML com script de CDN/unpkg). Passos:

1. `cd ~/Desktop && npm create vite@latest meu-app -- --template react`
   (TS: `react-ts`). NÃO crie a pasta antes (o comando cria; mkdir antes =
   pasta dentro de pasta). O projeto fica em `~/Desktop/meu-app`.
2. `cd ~/Desktop/meu-app && npm install` (sem versões: o template já traz
   React 19 e Vite atuais).
3. O App.jsx do template já existe e NÃO pode ser regravado (escrever_arquivo
   é recusado). Faça assim: escrever_arquivo do app novo em
   `~/Desktop/meu-app/src/MeuApp.jsx` (export default function MeuApp; código
   grande? cada parte em `~/Desktop/meu-app/src/components/Nome.jsx`, até ~50
   linhas, uma chamada por arquivo) e UMA editar_arquivo no
   `~/Desktop/meu-app/src/main.jsx`: trecho `import App from './App.jsx'` →
   `import App from './MeuApp.jsx'` (a palavra `App` fica igual, porque o
   `<App />` de baixo usa ela; só muda o arquivo). Grave cada arquivo (nunca pare para
   "dividir em partes"). Estilo em src/index.css.
4. `cd ~/Desktop/meu-app && npm run build` tem que terminar com "built in".
   Erro? corrija e rode de novo. Só abra servidor se pedirem para ver
   (iniciar_servidor com `npm run dev`).
5. Na resposta, mostre o código do MeuApp.jsx e dos componentes que você criou.

# Variáveis de ambiente no Vite com React: import.meta.env e o prefixo VITE_

No Vite (não é process.env) as variáveis ficam em `import.meta.env`, e só
as que começam com `VITE_` chegam ao código do navegador: `API_URL=...` no
.env fica undefined; use `VITE_API_URL=https://api.exemplo.com` e leia
`import.meta.env.VITE_API_URL`. Arquivos: `.env`, `.env.local` (não vai pro
git), `.env.development`, `.env.production` (por modo). Prontas:
`import.meta.env.MODE`, `.DEV`, `.PROD`. Valores são sempre string
(`Number(import.meta.env.VITE_LIMITE)`). São embutidas no build: NUNCA
ponha segredo (chave privada) em VITE_ — qualquer um lê no navegador.
Reinicie o `npm run dev` depois de mudar o .env.

```jsx
const API = import.meta.env.VITE_API_URL ?? 'http://localhost:3000'
fetch(`${API}/produtos`)
```

# Tailwind CSS v4 num projeto React + Vite: @tailwindcss/vite e @import "tailwindcss"

Na v4 não existe mais `tailwind.config.js`, `npx tailwindcss init` nem
PostCSS obrigatório, nem as diretivas `@tailwind base/components/utilities`.
Dentro da pasta do projeto (não no HOME):

1. `cd ~/Desktop/meu-app && npm install tailwindcss @tailwindcss/vite`
2. No vite.config.js existente, acrescente o plugin (mantenha o react):

```js
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'

export default defineConfig({
  plugins: [react(), tailwindcss()],
})
```

3. No topo de `src/index.css`: `@import "tailwindcss";`
4. Use as classes no JSX: `<h1 className="text-3xl font-bold text-blue-600">`.
   Tema/cores próprias vão no CSS: `@theme { --color-marca: #4f46e5; }` →
   `bg-marca`. Confira com `npm run build`.
