// # Componente Modal reutilizável no React com createPortal: fechar com Esc, clicar fora, confirmar exclusão
// Pai controla aberto/onFechar; fechado = return null. createPortal (de
// 'react-dom') desenha no body. Esc = keydown no useEffect com limpeza; fora
// = onClick no fundo + stopPropagation na caixa. Em projeto existente (pasta
// EXATA da pergunta), sem mudar dados nem o resto: 1) escrever_arquivo
// ~/Desktop/<nome>/src/components/Modal.jsx; 2) no App, editar_arquivo na 1ª
// linha import: + `import Modal from './components/Modal'`; 3) na linha do
// useState que já existe: + `const [alvo, setAlvo] = useState(null)`;
// 4) botão Excluir: onClick={() => setAlvo(item)}; 5) antes de `</main>`:
// o <Modal> de baixo. `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect } from 'react';
import { createPortal } from 'react-dom';

export default function Modal({ aberto, onFechar, titulo, children }) {
  useEffect(() => {
    if (!aberto) return;
    const tecla = (e) => e.key === 'Escape' && onFechar();
    document.addEventListener('keydown', tecla);
    return () => document.removeEventListener('keydown', tecla);
  }, [aberto, onFechar]);
  if (!aberto) return null;
  return createPortal(
    <div className="modal-fundo" onClick={onFechar}>
      <div className="modal" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{titulo}</h2>
        {children}
      </div>
    </div>,
    document.body,
  );
}
// CSS: .modal-fundo { position: fixed; inset: 0; background: #0008; display: grid; place-items: center }
//      .modal { background: #fff; padding: 1.5rem; border-radius: 8px }
// Passo 5, no App:
// <Modal aberto={alvo !== null} onFechar={() => setAlvo(null)} titulo="Confirmar exclusão">
//   <p>Excluir {alvo}?</p>
//   <button onClick={() => { excluir(alvo); setAlvo(null); }}>Sim, excluir</button>
//   <button onClick={() => setAlvo(null)}>Cancelar</button>
// </Modal>

// # Error Boundary no React: capturar erro de renderização e mostrar tela de fallback
// Ainda é só com componente de CLASSE (não existe hook useErrorBoundary no
// React). getDerivedStateFromError troca para o fallback; componentDidCatch
// registra o erro. Pega erros de renderização dos filhos, inclusive de
// componentes React.lazy e de use(promise) rejeitada. NÃO pega erro em
// handler de evento (onClick: use try/catch), setTimeout ou fetch fora da
// renderização. Pronto para usar: pacote react-error-boundary. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { Component } from 'react';

export class ErrorBoundary extends Component {
  state = { erro: null };

  static getDerivedStateFromError(erro) {
    return { erro };
  }

  componentDidCatch(erro, info) {
    console.error('Erro capturado:', erro, info.componentStack);
  }

  render() {
    if (this.state.erro) {
      return this.props.fallback ?? <p>Algo deu errado: {this.state.erro.message}</p>;
    }
    return this.props.children;
  }
}

// Uso: <ErrorBoundary fallback={<p>Erro ao carregar</p>}><Painel /></ErrorBoundary>

// # Componente composto (compound components) no React: <Tabs><Tabs.List><Tabs.Tab> com Context
// O pai (Tabs) guarda o estado num Context; os filhos (Tabs.List, Tabs.Tab,
// Tabs.Panel) leem com useContext. Pendure os filhos como propriedades
// da função: Tabs.Tab = Tab (sem isso <Tabs.Tab> é undefined e quebra).
// Quem usa monta a estrutura livremente. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { createContext, useContext, useState } from 'react';

const TabsContext = createContext(null);

export function Tabs({ inicial, children }) {
  const [ativa, setAtiva] = useState(inicial);
  return <TabsContext.Provider value={{ ativa, setAtiva }}>{children}</TabsContext.Provider>;
}

function List({ children }) {
  return <div role="tablist">{children}</div>;
}

function Tab({ id, children }) {
  const { ativa, setAtiva } = useContext(TabsContext);
  return <button role="tab" aria-selected={ativa === id} onClick={() => setAtiva(id)}>{children}</button>;
}

function Panel({ id, children }) {
  const { ativa } = useContext(TabsContext);
  return ativa === id ? <div role="tabpanel">{children}</div> : null;
}

Tabs.List = List;
Tabs.Tab = Tab;
Tabs.Panel = Panel;

export function Exemplo() {
  return (
    <Tabs inicial="perfil">
      <Tabs.List>
        <Tabs.Tab id="perfil">Perfil</Tabs.Tab>
        <Tabs.Tab id="config">Configurações</Tabs.Tab>
      </Tabs.List>
      <Tabs.Panel id="perfil">Dados do perfil</Tabs.Panel>
      <Tabs.Panel id="config">Preferências</Tabs.Panel>
    </Tabs>
  );
}
