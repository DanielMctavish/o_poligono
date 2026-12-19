# React Compiler: memoização automática no lugar de useMemo, useCallback e React.memo (ativar no Vite)

O React Compiler é estável (1.0 desde out/2025, funciona com React 17, 18 e
19) e memoiza componentes e valores automaticamente na hora do build. Com ele,
código novo quase não precisa de useMemo/useCallback/memo; os que já existem
podem ficar (não quebram). Ainda precisa seguir as regras do React (não mutar
props/estado, hooks no topo). Ativar num projeto Vite (plugin-react 6):

```sh
npm install -D @rolldown/plugin-babel @babel/core babel-plugin-react-compiler
```

```js
// vite.config.js
import { defineConfig } from 'vite'
import babel from '@rolldown/plugin-babel'
import react, { reactCompilerPreset } from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react(), babel({ presets: [reactCompilerPreset()] })],
})
```

Com @vitejs/plugin-react 4/5 o jeito era `react({ babel: { plugins:
['babel-plugin-react-compiler'] } })`. Confira com `npm run build`. No React
DevTools, componentes otimizados aparecem com o selo "Memo ✨".

# React DevTools Profiler: achar o componente lento e por que ele renderizou

1. Instale a extensão React Developer Tools (Chrome/Firefox/Edge) e abra o
   app em modo dev (`npm run dev`).
2. DevTools do navegador → aba **Profiler** → engrenagem → marque
   "Record why each component rendered while profiling".
3. Clique em **Record** (bolinha) PRIMEIRO, depois faça a ação lenta
   (digitar, clicar), depois **Stop**.
4. Veja o **Flamegraph** / **Ranked**: barras largas e amarelas = mais tempo
   de renderização. Clique no componente: mostra quantas vezes renderizou e
   o motivo ("props changed: onClick", "hook 1 changed", "parent rendered").
5. Corrija a causa: estado subindo demais (mova para baixo), prop
   objeto/função nova a cada render (useCallback/useMemo + memo, ou React
   Compiler), lista enorme (virtualização), cálculo pesado (useMemo).
6. Meça de novo. Em código, `<Profiler id="Lista" onRender={(id, fase,
   duracao) => console.log(id, fase, duracao)}>` (import { Profiler } from
   'react') mede uma parte específica.
