// # Renderizar lista com map no React e a prop key (id, não o índice)
// Use itens.map(item => <li key={item.id}>...) dentro do JSX. A key vai no
// elemento mais de fora retornado pelo map (no <li> ou no <Componente />),
// precisa ser única entre irmãos e ESTÁVEL: use o id do dado. Índice como key
// quebra estado/inputs ao inserir, remover ou reordenar; só serve para lista
// fixa. Sem id? gere ao criar o item: crypto.randomUUID(). Nunca key={Math.random()}.
// Lista vazia: mostre uma mensagem. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
export function ListaProdutos({ produtos }) {
  if (produtos.length === 0) return <p>Nenhum produto.</p>;
  return (
    <ul>
      {produtos.map((p) => (
        <li key={p.id}>
          {p.nome} — R$ {p.preco.toFixed(2)}
        </li>
      ))}
    </ul>
  );
}

// # Renderização condicional no React: &&, ternário, return null e o bug do número 0 aparecendo na tela
// {cond && <X />} mostra X se cond for verdadeiro. Cuidado: se cond for o
// NÚMERO 0, o React renderiza "0" na tela. Use comparação booleana:
// {itens.length > 0 && ...} ou ternário {cond ? <A /> : <B />}. Para não
// renderizar nada, retorne null. Não existe componente <If> ou <Conditional>
// no React. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
export function Caixa({ mensagens, logado, carregando }) {
  if (carregando) return <p>Carregando...</p>;
  return (
    <div>
      {/* ERRADO: {mensagens.length && <span>...</span>} mostra 0 */}
      {mensagens.length > 0 && <span>{mensagens.length} novas</span>}
      {logado ? <button>Sair</button> : <button>Entrar</button>}
    </div>
  );
}

// # Corrigir bug React: item adicionado não aparece na lista (push no estado) e aviso "Each child in a list should have a unique key"
// Em projeto existente (~/Desktop/<nome>/src/App.jsx): ler_arquivo e
// (pasta = o caminho EXATO da pergunta, com Desktop: ~/Desktop/nome; nunca ~/nome)
// editar_arquivo só nas linhas do bug. 1) `lista.push(x); setLista(lista)`
// muta o array e passa a MESMA referência: o React não re-renderiza. Troque
// por `setLista((l) => [...l, x])` (nunca push/splice/sort no estado).
// 2) Aviso de key: o elemento de fora do map (<li>) precisa de key={item.id}.
// Depois `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

export function Notas() {
  const [notas, setNotas] = useState([{ id: 1, texto: 'Primeira' }]);
  const [texto, setTexto] = useState('');

  function adicionar(e) {
    e.preventDefault();
    if (!texto.trim()) return;
    // ERRADO: notas.push({ id: Date.now(), texto }); setNotas(notas);
    setNotas((n) => [...n, { id: Date.now(), texto }]);
    setTexto('');
  }

  return (
    <form onSubmit={adicionar}>
      <input value={texto} onChange={(e) => setTexto(e.target.value)} />
      <button>Adicionar</button>
      <ul>
        {notas.map((n) => (
          <li key={n.id}>{n.texto}</li>
        ))}
      </ul>
    </form>
  );
}

// # Campo de busca que filtra a lista no React enquanto digita (sem diferenciar maiúsculas/minúsculas) e "nenhum resultado"
// Um useState para o texto digitado; a lista filtrada é CALCULADA na
// renderização (sem useEffect e sem guardar a lista filtrada no estado):
// item.nome.toLowerCase().includes(busca.toLowerCase()). Lista vazia =
// mensagem. Em projeto existente: 1ª ação ler_arquivo ~/Desktop/<nome>/src/App.jsx
// (com Desktop; sem estrutura/procurar), depois 4 editar_arquivo de UMA linha cada (sem `;` a mais):
// 1) 1ª linha import -> `import { useState } from 'react'` + ela mesma;
// 2) `export default function App() {` -> ela + `const [busca, setBusca] =
//    useState('')` + `const filtrados = lista.filter(...)` (como abaixo);
// 3) `<ul>` -> o <input> + `{filtrados.length === 0 && <p>Nenhum encontrado</p>}` + `<ul>`;
// 4) `{lista.map((c) => (` -> `{filtrados.map((c) => (`. Depois `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

const pessoas = [
  { id: 1, nome: 'Maria Silva' },
  { id: 2, nome: 'João Souza' },
];

export function ListaPessoas() {
  const [busca, setBusca] = useState('');
  const filtradas = pessoas.filter((p) => p.nome.toLowerCase().includes(busca.toLowerCase()));

  return (
    <>
      <input type="search" placeholder="Buscar por nome" value={busca} onChange={(e) => setBusca(e.target.value)} />
      {filtradas.length === 0 ? (
        <p>Nenhuma pessoa encontrada</p>
      ) : (
        <ul>
          {filtradas.map((p) => (
            <li key={p.id}>{p.nome}</li>
          ))}
        </ul>
      )}
    </>
  );
}
