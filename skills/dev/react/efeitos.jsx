// # useEffect array de dependências: [] vazio, sem array, [valor]; função de limpeza (cleanup) com setInterval e evento
// Sem array: o efeito roda depois de TODA renderização. []: só ao montar
// (e a limpeza ao desmontar). [a, b]: ao montar e sempre que a ou b mudar.
// Liste tudo que o efeito usa de props/estado. O `return () => {...}` é a
// limpeza: roda antes do próximo efeito e ao desmontar — use para
// clearInterval, removeEventListener, abort(). Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect, useState } from 'react';

export function Relogio() {
  const [agora, setAgora] = useState(new Date());
  useEffect(() => {
    const id = setInterval(() => setAgora(new Date()), 1000);
    return () => clearInterval(id); // limpeza
  }, []);
  return <p>{agora.toLocaleTimeString('pt-BR')}</p>;
}

export function Largura() {
  const [largura, setLargura] = useState(window.innerWidth);
  useEffect(() => {
    const aoMudar = () => setLargura(window.innerWidth);
    window.addEventListener('resize', aoMudar);
    return () => window.removeEventListener('resize', aoMudar);
  }, []);
  return <p>{largura}px</p>;
}

// # useEffect em loop infinito no React (requisições sem parar): causas e correção
// Causas: 1) o efeito faz setX e X está nas dependências; 2) dependência é
// objeto/array/função criado no corpo do componente (novo a cada render,
// `const filtros = { id }`): depende do valor primitivo (id), não do objeto;
// 3) sem array de dependências + setState dentro. Correção: dependa só de
// primitivos (ids, strings); use setX(prev => ...) para não precisar de X nas
// deps; tire do efeito o que não é efeito.
// Em projeto existente (~/Desktop/<nome>): ler_arquivo e CORRIJA o arquivo com
// (pasta = o caminho EXATO da pergunta, com Desktop: ~/Desktop/nome; nunca ~/nome)
// editar_arquivo (não só mostre o código): troque a linha `}, [...])` por
// `}, [categoria])` (só o valor primitivo) e o setX(...) por setX(prev => ...);
// `cd ~/Desktop/<nome> && npm run build`. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect, useState } from 'react';

export function Produtos({ categoria }) {
  const [produtos, setProdutos] = useState([]);
  const [info, setInfo] = useState({ ordem: 'nome' });

  useEffect(() => {
    // ERRADO: const busca = { categoria } no corpo + }, [busca, info])
    // -> busca é objeto novo a cada render e info muda aqui dentro = loop
    fetch(`/api/produtos?categoria=${categoria}`)
      .then((r) => r.json())
      .then((dados) => {
        setProdutos(dados);
        setInfo((i) => ({ ...i, carregado: true })); // updater: info fora das deps
      });
  }, [categoria]); // só o primitivo

  return <ul>{produtos.map((p) => <li key={p.id}>{p.nome}</li>)}{info.carregado && <li>fim</li>}</ul>;
}

// # Por que o useEffect roda duas vezes em desenvolvimento no React (StrictMode)
// Em desenvolvimento, com <StrictMode> (vem no main.jsx do Vite), o React
// monta, desmonta e monta de novo cada componente: o efeito roda 2x de
// propósito para revelar efeito sem limpeza. Em produção (npm run build)
// roda 1x. Não tire o StrictMode: escreva a limpeza (clearInterval,
// removeEventListener, AbortController) para que montar 2x não tenha efeito
// visível. Para buscar dados, use o AbortController e ignore o AbortError.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect } from 'react';

export function Chat({ sala }) {
  useEffect(() => {
    const conexao = { ligar() { console.log('liga', sala); }, desligar() { console.log('desliga', sala); } };
    conexao.ligar();
    return () => conexao.desligar(); // dev: liga, desliga, liga
  }, [sala]);
  return <h1>Sala {sala}</h1>;
}

// # Stale closure no React: setInterval dentro do useEffect sempre vê o valor antigo do estado
// O callback do setInterval criado com [] "fotografou" o count da primeira
// renderização (closure velha): setCount(count + 1) fica sempre 0 + 1.
// Solução 1 (melhor): updater setCount(c => c + 1), não precisa de count.
// Solução 2: pôr o valor nas dependências (o intervalo é recriado).
// Solução 3: guardar o valor mais recente num useRef quando só precisa LER
// (ref não re-renderiza a tela). Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect, useRef, useState } from 'react';

export function Cronometro({ passo }) {
  const [count, setCount] = useState(0);
  const passoRef = useRef(passo);
  useEffect(() => { passoRef.current = passo; }, [passo]); // valor mais recente

  useEffect(() => {
    // ERRADO: setInterval(() => setCount(count + 1), 1000) com [] -> trava em 1
    const id = setInterval(() => setCount((c) => c + passoRef.current), 1000);
    return () => clearInterval(id);
  }, []);

  return <p>{count}</p>;
}

// # Buscar dados com fetch no useEffect no React: carregando (loading), erro e AbortController
// Três estados: dados, carregando, erro. fetch NÃO rejeita em 404/500:
// cheque r.ok e lance erro. AbortController na limpeza cancela a requisição
// ao desmontar ou quando o id muda (evita resposta velha sobrescrever a nova,
// race condition, e o efeito duplo do StrictMode); ignore o AbortError.
// Arquivo em public/ (public/dados.json) é buscado como '/dados.json'.
// Em projeto existente (caminho EXATO ~/Desktop/<nome>/src), 2 passos:
// 1) escrever_arquivo ~/Desktop/<nome>/src/components/ListaPosts.jsx (este código; ou o nome pedido);
// 2) ler_arquivo do App e UMA editar_arquivo: trecho antigo = da 1ª linha até
//    a linha do texto provisório (ex. `<p>... vai aqui.</p>`), copiadas iguais;
//    novo = `import ListaPosts from './components/ListaPosts'` no topo + as
//    mesmas linhas com `<ListaPosts />` no lugar do texto. Sem o import nada
//    aparece (o build NÃO avisa). Depois `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useEffect, useState } from 'react';

export default function ListaPosts({ autorId }) {
  const [posts, setPosts] = useState([]);
  const [carregando, setCarregando] = useState(true);
  const [erro, setErro] = useState(null);

  useEffect(() => {
    const controle = new AbortController();
    setCarregando(true);
    setErro(null);
    fetch(`/api/posts?autor=${autorId}`, { signal: controle.signal })
      .then((r) => {
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
        return r.json();
      })
      .then(setPosts)
      .catch((e) => { if (e.name !== 'AbortError') setErro(e.message); })
      .finally(() => { if (!controle.signal.aborted) setCarregando(false); });
    return () => controle.abort();
  }, [autorId]);

  if (carregando) return <p>Carregando...</p>;
  if (erro) return <p role="alert">Erro ao carregar: {erro}</p>;
  return <ul>{posts.map((p) => <li key={p.id}>{p.titulo}</li>)}</ul>;
}
