// # Você não precisa de useEffect: estado derivado calculado na renderização (filtro, total, nome completo)
// Se um valor pode ser CALCULADO a partir de props/estado, calcule direto no
// corpo do componente: nada de useState + useEffect para "sincronizar" (isso
// renderiza 2x e cria bugs). Exemplos: lista filtrada, total do carrinho,
// nome completo, contagem. Cálculo muito pesado: useMemo. Reação a um clique
// vai no handler do evento, não num efeito. useEffect é só para sincronizar
// com coisas FORA do React (fetch, timer, DOM, localStorage, socket).
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

export function Lista({ itens }) {
  const [busca, setBusca] = useState('');
  // ERRADO: const [filtrados, setFiltrados] = useState([]);
  //         useEffect(() => setFiltrados(itens.filter(...)), [itens, busca]);
  const filtrados = itens.filter((i) => i.nome.toLowerCase().includes(busca.toLowerCase()));
  const total = filtrados.reduce((s, i) => s + i.preco, 0);

  function comprar(item) {
    alert(`Comprou ${item.nome}`); // efeito de clique: no handler
  }

  return (
    <>
      <input value={busca} onChange={(e) => setBusca(e.target.value)} />
      <p>{filtrados.length} itens, R$ {total.toFixed(2)}</p>
      {filtrados.map((i) => (
        <button key={i.id} onClick={() => comprar(i)}>{i.nome}</button>
      ))}
    </>
  );
}

// # Resetar (zerar) o estado de um componente quando uma prop muda no React: use key, sem useEffect
// Para recomeçar o estado de um componente quando muda o "dono" dos dados
// (outro usuário, outro id), dê uma key com esse valor: <Editor key={id} />.
// Key diferente = o React desmonta o antigo e monta um novo, com todo o
// estado inicial de novo (inclusive filhos). Não use useEffect(() =>
// setTexto(''), [id]): renderiza com o valor velho primeiro. A mesma regra
// explica por que key errada em lista "embaralha" estado.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

function Editor({ contato }) {
  const [texto, setTexto] = useState(''); // começa vazio para cada contato
  return <textarea value={texto} onChange={(e) => setTexto(e.target.value)} placeholder={`Mensagem para ${contato.nome}`} />;
}

export function Conversa({ contato }) {
  return <Editor key={contato.id} contato={contato} />; // trocou o contato -> estado zerado
}

// # useLayoutEffect vs useEffect no React: medir o DOM antes de pintar a tela
// useEffect roda DEPOIS que o navegador pintou a tela (não bloqueia; use por
// padrão). useLayoutEffect roda depois do React mudar o DOM mas ANTES da
// pintura, bloqueando: use só para medir o DOM (getBoundingClientRect) e
// reposicionar algo sem "piscar" (tooltip, scroll). Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useLayoutEffect, useRef, useState } from 'react';

export function Dica({ children }) {
  const ref = useRef(null);
  const [altura, setAltura] = useState(0);
  useLayoutEffect(() => {
    setAltura(ref.current.getBoundingClientRect().height); // antes de pintar
  }, [children]);
  return <div ref={ref} style={{ marginTop: -altura }}>{children}</div>;
}
