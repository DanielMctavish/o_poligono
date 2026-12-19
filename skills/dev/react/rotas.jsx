// # Rotas com React Router (v7/v8, versão atual): BrowserRouter, Routes, Route, Link, useParams, useNavigate e página 404
// Pacote atual: react-router (de lá vêm BrowserRouter, Routes, Link...).
// BrowserRouter por fora; navegação com <Link to="/contato"> (NÃO <a href>,
// que recarrega a página inteira); <Routes> com uma <Route path element> por
// página e path="*" por último para o 404. Parâmetro: path="/produtos/:id" e
// useParams() na página (vem string). useNavigate() navega por código. NavLink
// marca o link ativo (classe "active"). Em projeto existente (há limite de
// ações; caminho EXATO ~/Desktop/<nome>): 1) `cd ~/Desktop/<nome> && npm install
// react-router` (uma vez só); 2) escrever_arquivo de cada página nova em
// ~/Desktop/<nome>/src/pages/ (quem usa Link importa de 'react-router');
// 3) ler_arquivo do App UMA vez e UMA editar_arquivo: imports + return com
// BrowserRouter/Routes; 4) `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { BrowserRouter, Routes, Route, Link, NavLink, useParams, useNavigate } from 'react-router';

function Home() { return <h1>Início</h1>; }
function Contato() { return <h1>Contato</h1>; }
function NaoEncontrada() { return <h1>404 — Página não encontrada <Link to="/">Voltar</Link></h1>; }

function Produto() {
  const { id } = useParams(); // string
  const navigate = useNavigate();
  return <button onClick={() => navigate('/')}>Produto {id} — voltar</button>;
}

export default function App() {
  return (
    <BrowserRouter>
      <header>
        <nav>
          <NavLink to="/" end>Início</NavLink> | <Link to="/contato">Contato</Link> | <Link to="/produtos/1">Produto 1</Link>
        </nav>
      </header>
      <main>
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/contato" element={<Contato />} />
          <Route path="/produtos/:id" element={<Produto />} />
          <Route path="*" element={<NaoEncontrada />} />
        </Routes>
      </main>
    </BrowserRouter>
  );
}
