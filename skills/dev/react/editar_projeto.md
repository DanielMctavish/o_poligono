# No projeto React em ~/Desktop: adicione, crie componente, corrija bug, extraia, refatore ou converta (projeto Vite existente) — passos rápidos

1. Há limite de ~12 ações: não procure o que já sabe (App é
   `~/Desktop/projeto/src/App.jsx`: leia direto). `estrutura`/`procurar` só
   com pasta `~/Desktop/projeto/src` (o caminho EXATO da pergunta; sem pasta
   varre o HOME e não acha nada). Nunca repita uma busca.
2. Caminho COMPLETO sempre: `~/Desktop/projeto/src/components/Nome.jsx`
   (relativo `src/...` grava no HOME ou em src/src).
3. Arquivo que já existe (App.jsx, Header.jsx...): escrever_arquivo é RECUSADO
   e, na 2ª recusa, as ferramentas acabam. Use só `editar_arquivo`, trecho antigo de 1 a 3 linhas
   copiadas EXATAS (sem acrescentar `;` se o arquivo não usa; várias edições
   pequenas; nunca reescrever). "NÃO EDITADO"? use um trecho menor. Arquivo novo:
   escrever_arquivo uma vez.
4. Componente novo no App: acrescente `import Nome from './components/Nome'`
   (editar_arquivo na 1ª linha import). Variável nova no JSX precisa de
   `const [x, setX] = useState(...)` e do import. Sem isso: tela branca e o
   build NÃO avisa. Não apague o que não foi pedido.
5. O projeto JÁ existe e funciona: só edite arquivos de `src/`; nada de
   apagar ou recriar. Arquivo não achado? ele está em `~/Desktop/projeto/src/`.
   Pacote novo: `cd ~/Desktop/projeto && npm install nome` (sem versão).
6. Confira: `cd ~/Desktop/projeto && grep -n import src/App.jsx && npm run build`
   (componente novo sem import = tela branca, e o build não avisa). Falhou? corrija você
   mesmo e rode de novo (nunca peça para a pessoa corrigir). Resposta curta.

# Adicionar prop nova (opcional) em componente React existente e usar no App

Edições pequenas com editar_arquivo, nesta ordem (caminho completo):
1. Assinatura: trecho antigo = a linha `export default function Card({ nome, preco }) {`;
   novo = a mesma com a prop e valor padrão `({ nome, preco, desconto = 0 }) {`
   + na linha de baixo o que for calcular (`const final = ...`).
2. JSX: trecho antigo = só o elemento que muda (o `<p>` do preço); novo = o
   ternário abaixo. Sem a prop, o componente mostra o mesmo de antes.
   Número com `> 0` (com `&&` o 0 aparece na tela). Riscado: `<s>`.
3. App: para CADA uso pedido, trecho antigo = a linha `<Card nome=... />`
   inteira; novo = a mesma linha com `desconto={10}`. Não crie outro App
   nem outro `export default`.
4. `cd ~/Desktop/projeto && npm run build`. Erro? leia, corrija você mesmo
   com editar_arquivo e rode de novo (não peça para a pessoa corrigir).

```jsx
export default function Card({ nome, preco, desconto = 0 }) {
  const final = preco * (1 - desconto / 100)
  return (
    <div className="card">
      <h3>{nome}</h3>
      {desconto > 0 ? (
        <p>
          <s>R$ {preco.toFixed(2)}</s> <strong>R$ {final.toFixed(2)}</strong> ({desconto}% off)
        </p>
      ) : (
        <p>R$ {preco.toFixed(2)}</p>
      )}
    </div>
  )
}
```

# Extrair componente de um App.jsx grande no React (refatorar sem mudar o comportamento)

1. ler_arquivo do App UMA vez. Para cada bloco (ex.: o `<ul>` com o map; o
   `<aside>` do detalhe), escrever_arquivo com caminho COMPLETO
   `~/Desktop/projeto/src/components/Lista.jsx`: o bloco IGUAL (mesmas
   classes e textos); variável do App vira prop; todo setX usado no bloco
   vira prop de função (`onSelecionar(u)`, `onFechar()`): o componente não
   enxerga o estado do App.
2. Logo depois, editar_arquivo na 1ª linha import do App: + as linhas
   `import Lista from './components/Lista'` e `import Detalhe from './components/Detalhe'`.
3. Uma editar_arquivo POR BLOCO (só as linhas do bloco, do `<ul ...>` até o
   `</ul>`; nada antes ou depois) → `<Lista usuarios={visiveis} onSelecionar={setSelecionado} />`.
   Bloco que estava em `{selecionado && (...)}`: mantenha a condição:
   `{selecionado && <Detalhe usuario={selecionado} onFechar={() => setSelecionado(null)} />}`.
4. `cd ~/Desktop/projeto && grep -n import src/App.jsx && npm run build`: cada
   componente novo tem que aparecer num import (o build NÃO acusa a falta).

```jsx
// ~/Desktop/projeto/src/components/Detalhe.jsx
export default function Detalhe({ usuario, onFechar }) {
  return (
    <aside className="detalhe">
      <h2>{usuario.nome}</h2>
      <button onClick={onFechar}>Fechar</button>
    </aside>
  )
}
```

# Botão no projeto React existente: excluir/remover item da lista, adicionar ao carrinho e mostrar quantos itens

Pasta = o caminho EXATO da pergunta: `~/Desktop/loja/src/App.jsx` (com
Desktop; nunca `~/loja`). Leia o App direto, uma vez, e faça editar_arquivo
de 1 linha por vez (sem `;` a mais):
1. 1ª linha import → `import { useState } from 'react'` + ela mesma.
2. Lista que vem de import/const não muda sozinha: na linha
   `export default function App() {` acrescente
   `const [lista, setLista] = useState(contatos)` e troque `{contatos.map(`
   por `{lista.map(`.
3. Excluir, dentro do `<li>` (antes de `</li>`):
   `<button onClick={() => setLista((l) => l.filter((x) => x.id !== c.id))}>Excluir</button>`
4. Carrinho: no App `const [carrinho, setCarrinho] = useState([])`; em cada
   card `onAdicionar={() => setCarrinho((c) => [...c, 'Camiseta'])}`; no
   componente do card (assinatura `({ nome, preco, onAdicionar })`) o botão
   `<button onClick={onAdicionar}>Adicionar ao carrinho</button>`; no topo do
   App `<p>Itens no carrinho: {carrinho.length}</p>`.
5. `cd ~/Desktop/loja && npm run build` (pasta exata da pergunta).
