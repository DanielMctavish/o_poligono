// # React 19: ref é uma prop comum, forwardRef não é mais necessário (componente Input que recebe ref)
// No React 19 o componente de função recebe `ref` direto nas props:
// function Input({ ref, ...props }) e repassa para o elemento. forwardRef
// ainda funciona (código antigo, React 18) mas não é mais preciso e vai ser
// descontinuado. No React 18 era obrigatório: forwardRef((props, ref) => ...).
// O pai cria a ref com useRef(null) e usa ref.current.focus().
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useRef } from 'react';

function Input({ ref, rotulo, ...props }) {
  return (
    <label>
      {rotulo} <input ref={ref} {...props} />
    </label>
  );
}

export function Formulario() {
  const nomeRef = useRef(null);
  return (
    <>
      <Input ref={nomeRef} rotulo="Nome" />
      <button onClick={() => nomeRef.current.focus()}>Focar</button>
    </>
  );
}

// # React 19 hook use(): ler uma Promise com Suspense e ler Context (pode ficar dentro de if)
// use(recurso) lê o valor de uma Promise ou de um Context. Com Promise: o
// componente "suspende" até resolver e o <Suspense fallback> mais próximo
// aparece; erro vai para o Error Boundary. A Promise NÃO pode ser criada
// dentro do componente que chama use (seria nova a cada render): crie fora
// (no pai, num loader, ou em cache) e passe por prop. Diferente dos outros
// hooks, use() pode ser chamado dentro de if/loop. use(MeuContext) faz o
// mesmo que useContext. Não serve para "criar hooks". Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { createContext, use, Suspense } from 'react';

const TemaContext = createContext('claro');

function Comentarios({ comentariosPromise, mostrar }) {
  const comentarios = use(comentariosPromise); // suspende até resolver
  if (mostrar) {
    const tema = use(TemaContext); // permitido dentro de if
    return <ul className={tema}>{comentarios.map((c) => <li key={c.id}>{c.texto}</li>)}</ul>;
  }
  return <p>{comentarios.length} comentários</p>;
}

const comentariosPromise = fetch('/api/comentarios').then((r) => r.json()); // criada fora

export function Post() {
  return (
    <Suspense fallback={<p>Carregando...</p>}>
      <Comentarios comentariosPromise={comentariosPromise} mostrar />
    </Suspense>
  );
}

// # React 19 useActionState e form action: formulário com action, FormData, isPending e erro
// <form action={formAction}> chama a função com FormData ao enviar (sem
// e.preventDefault, sem onSubmit, sem useState por campo; inputs precisam de
// name). useActionState(acao, estadoInicial) devolve [estado, formAction,
// isPending]; acao(estadoAnterior, formData) pode ser async e o que ela
// retorna vira o novo estado (mensagem de erro/sucesso). Import de 'react'.
// Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useActionState } from 'react';

async function salvarNome(anterior, formData) {
  const nome = formData.get('nome');
  if (!nome) return { erro: 'Nome obrigatório', ok: false };
  await fetch('/api/nome', { method: 'POST', body: formData });
  return { erro: null, ok: true };
}

export function FormNome() {
  const [estado, formAction, isPending] = useActionState(salvarNome, { erro: null, ok: false });
  return (
    <form action={formAction}>
      <input name="nome" />
      <button disabled={isPending}>{isPending ? 'Salvando...' : 'Salvar'}</button>
      {estado.erro && <p role="alert">{estado.erro}</p>}
      {estado.ok && <p>Salvo!</p>}
    </form>
  );
}

// # React 19 useFormStatus: botão de enviar sabe se o form pai está enviando (pending)
// useFormStatus vem de 'react-dom' (não de 'react') e devolve { pending,
// data, method, action } do <form action={...}> PAI. Só funciona num
// componente renderizado DENTRO do form (chamar no mesmo componente que
// renderiza o <form> não funciona). Não faz validação nem guarda erros
// (para isso, useActionState). Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useFormStatus } from 'react-dom';

function BotaoEnviar() {
  const { pending } = useFormStatus(); // lê o form pai
  return <button disabled={pending}>{pending ? 'Enviando...' : 'Enviar'}</button>;
}

async function enviar(formData) {
  await fetch('/api/contato', { method: 'POST', body: formData });
}

export function FormContato() {
  return (
    <form action={enviar}>
      <input name="email" type="email" />
      <BotaoEnviar />
    </form>
  );
}

// # React 19 useOptimistic: mostrar a mudança na hora (otimista) enquanto o servidor responde
// useOptimistic(estadoReal, (atual, valor) => novo) devolve
// [estadoOtimista, addOtimista]. Chame addOtimista(valor) DENTRO de uma
// action (form action) ou de startTransition: a tela mostra o valor na hora e,
// quando a action termina, volta ao estado real (já atualizado ou não, se
// falhou). Passe o VALOR, não uma função. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import { useOptimistic, useState } from 'react';

async function salvarNoServidor(texto) {
  await new Promise((r) => setTimeout(r, 1000));
  return { id: crypto.randomUUID(), texto };
}

export function Mensagens() {
  const [mensagens, setMensagens] = useState([]);
  const [otimistas, addOtimista] = useOptimistic(mensagens, (atual, texto) => [
    ...atual,
    { id: 'temp', texto, enviando: true },
  ]);

  async function enviar(formData) {
    const texto = formData.get('texto');
    addOtimista(texto); // aparece na hora
    const salva = await salvarNoServidor(texto);
    setMensagens((m) => [...m, salva]);
  }

  return (
    <form action={enviar}>
      <ul>{otimistas.map((m) => <li key={m.id}>{m.texto}{m.enviando && ' (enviando...)'}</li>)}</ul>
      <input name="texto" />
      <button>Enviar</button>
    </form>
  );
}
