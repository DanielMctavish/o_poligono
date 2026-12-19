// # Context API no React: tema claro/escuro (dark mode) com ThemeProvider, useContext e localStorage
// O contexto exporta com NOME (export nomeado) o Provider e um hook useTema. Envolva o App com <ThemeProvider> (no main.jsx
// ou no App) e use useTema() em qualquer componente (ex.: botão no Header).
// O tema vira classe/atributo no <html> e o CSS muda as cores
// ([data-tema="escuro"] .app {...}). O estado inicial lê o localStorage e um
// efeito salva quando muda. Em projeto existente (caminho EXATO ~/Desktop/<nome>):
// 1) escrever_arquivo ~/Desktop/<nome>/src/ThemeContext.jsx (este código,
//    com BotaoTema; no topo `import './tema.css'`) e ~/Desktop/<nome>/src/tema.css
//    (a regra CSS do fim); 2) ler_arquivo ~/Desktop/<nome>/src/App.jsx; 1ª linha import -> + `import { ThemeProvider }
//    from './ThemeContext'`; e `<Header />` -> `<ThemeProvider><Header /></ThemeProvider>`;
// 3) o Header JÁ existe (caminho no import do App, ex. ~/Desktop/<nome>/src/components/Header.jsx;
//    escrever_arquivo cria cópia inútil): editar_arquivo de UMA
//    linha sem `;` a mais: `export default function Header() {` -> `import { BotaoTema }
//    from '../ThemeContext'` + a mesma linha; `<h1>Blog</h1>` -> `<h1>Blog</h1> <BotaoTema />`;
// 4) `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { createContext, useContext, useEffect, useState } from 'react';

const ThemeContext = createContext(null);

export function ThemeProvider({ children }) {
  const [tema, setTema] = useState(() => localStorage.getItem('tema') ?? 'claro');

  useEffect(() => {
    localStorage.setItem('tema', tema);
    document.documentElement.dataset.tema = tema; // <html data-tema="escuro">
  }, [tema]);

  const alternar = () => setTema((t) => (t === 'claro' ? 'escuro' : 'claro'));
  return <ThemeContext.Provider value={{ tema, alternar }}>{children}</ThemeContext.Provider>;
}

export function useTema() {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error('useTema precisa estar dentro de <ThemeProvider>');
  return ctx;
}

// Em Header.jsx: import { useTema } from '../ThemeContext';
export function BotaoTema() {
  const { tema, alternar } = useTema();
  return <button onClick={alternar}>{tema === 'claro' ? '🌙 Escuro' : '☀️ Claro'}</button>;
}
// CSS: [data-tema="escuro"] body, [data-tema="escuro"] .app { background: #111; color: #eee; }

// # Custom hook useDebounce no React: busca que só dispara depois que a pessoa para de digitar
// Um custom hook é uma função que começa com "use" e chama outros hooks.
// useDebounce(valor, ms) devolve o valor só depois de `ms` sem mudanças
// (setTimeout + clearTimeout na limpeza). O input usa o valor imediato; o
// fetch usa o valor "debounced". Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect, useState } from 'react';

export function useDebounce(valor, ms = 500) {
  const [atrasado, setAtrasado] = useState(valor);
  useEffect(() => {
    const id = setTimeout(() => setAtrasado(valor), ms);
    return () => clearTimeout(id); // digitou de novo: cancela
  }, [valor, ms]);
  return atrasado;
}

export function BuscaUsuarios() {
  const [texto, setTexto] = useState('');
  const [resultados, setResultados] = useState([]);
  const busca = useDebounce(texto, 400);

  useEffect(() => {
    if (!busca) {
      setResultados([]);
      return;
    }
    const controle = new AbortController();
    fetch(`/api/usuarios?q=${encodeURIComponent(busca)}`, { signal: controle.signal })
      .then((r) => r.json())
      .then(setResultados)
      .catch((e) => { if (e.name !== 'AbortError') console.error(e); });
    return () => controle.abort();
  }, [busca]);

  return (
    <>
      <input value={texto} onChange={(e) => setTexto(e.target.value)} placeholder="Buscar" />
      <ul>{resultados.map((u) => <li key={u.id}>{u.nome}</li>)}</ul>
    </>
  );
}

// # useId no React: id único para ligar label e input (htmlFor, aria-describedby)
// useId() gera um id estável e único por componente (igual no servidor e no
// cliente). Use para htmlFor/id e aria-*, assim o componente pode aparecer
// várias vezes na página sem ids repetidos. NÃO use para key de lista (use o
// id do dado). Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useId } from 'react';

export function CampoSenha({ rotulo = 'Senha' }) {
  const id = useId();
  return (
    <div>
      <label htmlFor={id}>{rotulo}</label>
      <input id={id} type="password" aria-describedby={`${id}-dica`} />
      <p id={`${id}-dica`}>Mínimo de 6 caracteres.</p>
    </div>
  );
}

// # useSyncExternalStore no React: assinar estado de fora (online/offline, largura da janela)
// useSyncExternalStore(subscribe, getSnapshot) lê um valor que vive fora do
// React e re-renderiza quando ele muda. subscribe(callback) registra o
// listener e devolve a função que remove; getSnapshot() devolve o valor atual
// (primitivo, ou o mesmo objeto se não mudou). Defina as funções FORA do
// componente. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useSyncExternalStore } from 'react';

function assinarOnline(callback) {
  window.addEventListener('online', callback);
  window.addEventListener('offline', callback);
  return () => {
    window.removeEventListener('online', callback);
    window.removeEventListener('offline', callback);
  };
}

function assinarResize(callback) {
  window.addEventListener('resize', callback);
  return () => window.removeEventListener('resize', callback);
}

export function useOnline() {
  return useSyncExternalStore(assinarOnline, () => navigator.onLine);
}

export function useLargura() {
  return useSyncExternalStore(assinarResize, () => window.innerWidth);
}

export function Status() {
  const online = useOnline();
  const largura = useLargura();
  return <p>{online ? '✅ Online' : '❌ Offline'} — {largura}px</p>;
}
