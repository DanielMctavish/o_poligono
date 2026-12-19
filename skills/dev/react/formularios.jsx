// # Formulário controlado com validação no React: campo obrigatório, email válido, senha mínima e erro embaixo de cada campo
// Um objeto no estado para os valores e outro para os erros; cada input tem
// value + onChange (controlado) e name. validar() devolve os erros; no
// onSubmit: e.preventDefault(), se não há erros chama a função do pai
// (onEnviar/adicionar, recebida por prop) e limpa os campos. Erro vai num
// <p> logo abaixo do input. Em projeto existente são 2 passos:
// (pasta = o caminho EXATO da pergunta, com Desktop: ~/Desktop/nome; nunca ~/nome)
// 1) escrever_arquivo ~/Desktop/<nome>/src/components/FormContato.jsx (este código);
// 2) ler_arquivo do App e UMA editar_arquivo com trecho antigo = da 1ª linha
//    do arquivo até a linha onde o form entra (copiadas iguais); novo = as
//    mesmas linhas com `import FormContato from './components/FormContato'`
//    no topo e `<FormContato onEnviar={adicionar} />` no lugar. Sem o import
//    a tela fica branca (o build NÃO avisa). Depois `cd ~/Desktop/<nome> && npm run build`.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useState } from 'react';

const VAZIO = { nome: '', email: '', senha: '' };

function validar(v) {
  const erros = {};
  if (!v.nome.trim()) erros.nome = 'Nome é obrigatório';
  if (!/^[^@ ]+@[^@ ]+[.][^@ ]+$/.test(v.email)) erros.email = 'E-mail inválido';
  if (v.senha.length < 6) erros.senha = 'A senha precisa ter pelo menos 6 caracteres';
  return erros;
}

export default function FormContato({ onEnviar }) {
  const [valores, setValores] = useState(VAZIO);
  const [erros, setErros] = useState({});

  function mudar(e) {
    setValores((v) => ({ ...v, [e.target.name]: e.target.value }));
  }

  function enviar(e) {
    e.preventDefault();
    const novos = validar(valores);
    setErros(novos);
    if (Object.keys(novos).length > 0) return;
    onEnviar({ nome: valores.nome, email: valores.email });
    setValores(VAZIO); // limpa o formulário
  }

  return (
    <form onSubmit={enviar} noValidate>
      <label>Nome <input name="nome" value={valores.nome} onChange={mudar} /></label>
      {erros.nome && <p className="erro">{erros.nome}</p>}
      <label>E-mail <input name="email" type="email" value={valores.email} onChange={mudar} /></label>
      {erros.email && <p className="erro">{erros.email}</p>}
      <label>Senha <input name="senha" type="password" value={valores.senha} onChange={mudar} /></label>
      {erros.senha && <p className="erro">{erros.senha}</p>}
      <button type="submit">Enviar</button>
    </form>
  );
}
