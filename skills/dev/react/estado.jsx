// # Regras dos hooks no React: useState/useEffect dentro de if, loop ou depois de return (Rules of Hooks)
// Hooks (useState, useEffect, useContext, useRef, custom hooks useAlgo) só no
// TOPO do componente ou de outro hook, sempre na mesma ordem a cada render.
// Proibido: hook dentro de if/for/função interna, e hook DEPOIS de um
// `if (...) return` (o return antecipado vem depois de todos os hooks).
// Para "estado condicional", chame o hook sempre e coloque o if no uso.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState, useEffect } from 'react';

export function Perfil({ usuario }) {
  // ERRADO: if (usuario) { const [aberto, setAberto] = useState(false) }
  const [aberto, setAberto] = useState(false); // sempre chamado
  useEffect(() => {
    if (!usuario) return; // o if fica DENTRO do efeito
    document.title = usuario.nome;
  }, [usuario]);

  if (!usuario) return <p>Sem usuário</p>; // return antecipado DEPOIS dos hooks
  return <button onClick={() => setAberto(!aberto)}>{usuario.nome}</button>;
}

// # React setState não muda na hora: console.log mostra valor antigo; atualizar com o valor anterior (prev => prev + 1)
// O estado é uma "foto" daquela renderização: setCount(count + 1) agenda a
// próxima renderização; o `count` da função atual continua o antigo, então o
// console.log logo depois mostra o valor velho (não é bug; não precisa de
// useEffect para isso). Para usar o valor novo, guarde numa variável.
// Chamar setCount(count + 1) 3 vezes soma só 1 (as 3 leem o mesmo count).
// Quando o novo valor depende do anterior, passe uma FUNÇÃO (updater):
// setCount(c => c + 1) — cada chamada recebe o valor mais recente.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

export function Contador() {
  const [count, setCount] = useState(0);

  function somarTres() {
    setCount((c) => c + 1);
    setCount((c) => c + 1);
    setCount((c) => c + 1); // soma 3
  }

  function somarUm() {
    const novo = count + 1;
    setCount(novo);
    console.log(count, novo); // count ainda é o antigo; use `novo`
  }

  return (
    <>
      <p>{count}</p>
      <button onClick={somarTres}>+3</button>
      <button onClick={somarUm}>+1</button>
    </>
  );
}

// # Atualizar objeto ou array no estado do React sem mutar: spread, map, filter (adicionar, editar, remover)
// Nunca mude o estado direto (lista.push, obj.campo = x, lista[i] = ...):
// mesma referência = o React não re-renderiza. Crie um NOVO objeto/array:
// adicionar [...lista, novo]; remover lista.filter; editar lista.map com
// { ...item, campo }; objeto { ...obj, campo }; objeto aninhado copia cada
// nível. Use a forma setX(prev => ...) para não perder atualizações.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

export function Tarefas() {
  const [tarefas, setTarefas] = useState([{ id: 1, texto: 'Estudar', feita: false }]);
  const [form, setForm] = useState({ nome: '', endereco: { cidade: '' } });

  const adicionar = (texto) => setTarefas((t) => [...t, { id: crypto.randomUUID(), texto, feita: false }]);
  const remover = (id) => setTarefas((t) => t.filter((x) => x.id !== id));
  const alternar = (id) => setTarefas((t) => t.map((x) => (x.id === id ? { ...x, feita: !x.feita } : x)));
  const mudarCidade = (cidade) => setForm((f) => ({ ...f, endereco: { ...f.endereco, cidade } }));

  return (
    <ul>
      {tarefas.map((t) => (
        <li key={t.id} onClick={() => alternar(t.id)}>
          {t.texto} <button onClick={() => remover(t.id)}>x</button>
        </li>
      ))}
      <button onClick={() => adicionar('Nova')}>Adicionar</button>
      <input value={form.endereco.cidade} onChange={(e) => mudarCidade(e.target.value)} />
    </ul>
  );
}

// # Passar dados do filho para o pai e levantar o estado (lifting state up) no React
// Dados descem por props; para o filho avisar o pai, o PAI passa uma função
// como prop (onMudar, onAdicionar) e o filho a chama com o valor. Quando dois
// irmãos precisam do mesmo dado, o estado sobe para o pai comum ("levantar o
// estado") e desce para os dois por props. O filho não tem cópia do estado.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

function CampoBusca({ valor, onMudar }) {
  return <input value={valor} onChange={(e) => onMudar(e.target.value)} />;
}

function Resultado({ termo }) {
  return <p>Buscando por: {termo}</p>;
}

export function PaginaBusca() {
  const [termo, setTermo] = useState(''); // estado no pai comum
  return (
    <>
      <CampoBusca valor={termo} onMudar={setTermo} />
      <Resultado termo={termo} />
    </>
  );
}

// # Refatorar vários useState para useReducer em componente React existente (ações, dispatch, reducer)
// Leia o arquivo UMA vez, com caminho ~/Desktop/<nome>/src/... (reler enche o contexto) e faça edições PEQUENAS
// com editar_arquivo: 1) import -> `import { useReducer } from 'react'`;
// 2) acima do `export default function`, cole `const inicial` e o reducer
// (um case por ação, sempre objeto NOVO); 3) as linhas de useState viram
// `const [estado, dispatch] = useReducer(reducer, inicial)` +
// `const { itens, cupom } = estado` (o JSX continua igual); 4) o corpo de
// cada função vira um dispatch({ type, ... }). `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useReducer } from 'react';

const inicial = { itens: [], cupom: '' };

function reducer(estado, acao) {
  switch (acao.type) {
    case 'adicionar':
      return { ...estado, itens: [...estado.itens, acao.item] };
    case 'remover':
      return { ...estado, itens: estado.itens.filter((i) => i.id !== acao.id) };
    case 'cupom':
      return { ...estado, cupom: acao.texto };
    case 'limpar':
      return inicial;
    default:
      throw new Error(`ação desconhecida: ${acao.type}`);
  }
}

export default function Pedido({ produto }) {
  const [estado, dispatch] = useReducer(reducer, inicial);
  const { itens, cupom } = estado;
  function adicionar() {
    dispatch({ type: 'adicionar', item: produto }); // era setItens([...itens, produto])
  }
  return (
    <div>
      <button onClick={adicionar}>Adicionar</button> {itens.length} itens
      <input value={cupom} onChange={(e) => dispatch({ type: 'cupom', texto: e.target.value })} />
      <button onClick={() => dispatch({ type: 'limpar' })}>Limpar</button>
    </div>
  );
}
