// # React.memo continua re-renderizando quando passo objeto, array ou função como prop: useCallback e useMemo
// memo compara props por REFERÊNCIA (Object.is). Objeto {...}, array [...]
// e função () => {} escritos no corpo do pai são NOVOS a cada renderização,
// então o filho memo renderiza sempre. Estabilize: função com useCallback(fn,
// [deps]); objeto/array com useMemo(() => ..., [deps]); ou passe primitivos.
// useCallback/useMemo sem um filho memo (ou dependência de efeito) não ganha
// nada. Com o React Compiler ativado isso é automático.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { memo, useCallback, useMemo, useState } from 'react';

const Lista = memo(function Lista({ itens, filtro, onRemover }) {
  return itens.filter((i) => i.nome.includes(filtro.texto)).map((i) => (
    <button key={i.id} onClick={() => onRemover(i.id)}>{i.nome}</button>
  ));
});

export function Pagina({ itensIniciais }) {
  const [itens, setItens] = useState(itensIniciais);
  const [texto, setTexto] = useState('');
  const [contador, setContador] = useState(0); // mudar isto NÃO re-renderiza a Lista

  const onRemover = useCallback((id) => setItens((l) => l.filter((i) => i.id !== id)), []);
  const filtro = useMemo(() => ({ texto }), [texto]);
  // ERRADO: <Lista filtro={{ texto }} onRemover={(id) => ...} />  -> novo a cada render

  return (
    <>
      <input value={texto} onChange={(e) => setTexto(e.target.value)} />
      <button onClick={() => setContador(contador + 1)}>{contador}</button>
      <Lista itens={itens} filtro={filtro} onRemover={onRemover} />
    </>
  );
}

// # Context re-renderiza todos os componentes: memoizar o value do Provider e separar contextos
// Todo componente que usa useContext(X) re-renderiza quando o value muda
// (memo não impede). Evite: 1) value={{ a, b }} cria objeto novo a cada
// render do Provider: use useMemo; funções com useCallback; 2) separe em
// contextos menores (dados que mudam muito x ações/config que não mudam);
// 3) deixe o estado que muda rápido fora do Context (estado local ou store).
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { createContext, useCallback, useContext, useMemo, useState } from 'react';

const UsuarioContext = createContext(null);
const AcoesContext = createContext(null);

export function UsuarioProvider({ children }) {
  const [usuario, setUsuario] = useState(null);
  const entrar = useCallback((nome) => setUsuario({ nome }), []);
  const sair = useCallback(() => setUsuario(null), []);
  const acoes = useMemo(() => ({ entrar, sair }), [entrar, sair]); // nunca muda

  return (
    <AcoesContext.Provider value={acoes}>
      <UsuarioContext.Provider value={usuario}>{children}</UsuarioContext.Provider>
    </AcoesContext.Provider>
  );
}

export const useUsuario = () => useContext(UsuarioContext);
export const useAcoes = () => useContext(AcoesContext); // botão Sair não re-renderiza quando usuario muda

// # useTransition e useDeferredValue no React: manter o input rápido com lista pesada
// useDeferredValue(valor): devolve uma cópia "atrasada" do valor; a parte
// pesada renderiza com ela e o input continua respondendo (use quando você
// recebe o valor). useTransition(): [isPending, startTransition]; o que você
// põe em startTransition(() => setX(...)) vira atualização de baixa
// prioridade e pode ser interrompida (use quando você controla o setState,
// ex.: trocar de aba). Não servem para atrasar fetch (isso é debounce).
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { memo, useDeferredValue, useState, useTransition } from 'react';

const ListaPesada = memo(function ListaPesada({ busca }) {
  const itens = Array.from({ length: 5000 }, (_, i) => `Item ${i}`).filter((t) => t.includes(busca));
  return <ul>{itens.map((t) => <li key={t}>{t}</li>)}</ul>;
});

export function Busca() {
  const [busca, setBusca] = useState('');
  const buscaAtrasada = useDeferredValue(busca);
  const [aba, setAba] = useState('todos');
  const [isPending, startTransition] = useTransition();

  return (
    <>
      <input value={busca} onChange={(e) => setBusca(e.target.value)} />
      <button onClick={() => startTransition(() => setAba('favoritos'))}>Favoritos {isPending && '...'}</button>
      <p>Aba: {aba}</p>
      <div style={{ opacity: busca !== buscaAtrasada ? 0.5 : 1 }}>
        <ListaPesada busca={buscaAtrasada} />
      </div>
    </>
  );
}

// # Lista muito grande no React (10 mil itens) com boa performance: virtualização com react-window
// Virtualizar = renderizar só as linhas visíveis (+ algumas de folga) em vez
// de milhares de <li>. Instale `npm install react-window` (versão 2: o
// componente é List com rowComponent, rowCount, rowHeight e rowProps; a
// API antiga FixedSizeList/itemSize/itemCount é da v1). A linha recebe
// index, style (obrigatório aplicar) e ariaAttributes. A lista precisa de
// altura (style height). Alternativa: @tanstack/react-virtual. Com poucas
// centenas de itens não precisa. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { List } from 'react-window';

function Linha({ index, style, ariaAttributes, itens }) {
  return (
    <div style={style} {...ariaAttributes}>
      {itens[index].nome}
    </div>
  );
}

export function ListaGrande() {
  const itens = Array.from({ length: 10000 }, (_, i) => ({ id: i, nome: `Cliente ${i}` }));
  return (
    <List
      rowComponent={Linha}
      rowCount={itens.length}
      rowHeight={32}
      rowProps={{ itens }}
      style={{ height: 400 }}
    />
  );
}
