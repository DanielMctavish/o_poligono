// # Tipar props de componente React com TypeScript: type Props, união de strings, prop opcional, children e evento
// Declare `type Props = {...}` e use em `function Botao({ ... }: Props)`.
// União para valores fixos: variante: 'primario' | 'perigo'. Opcional com
// `?` (desabilitado?: boolean). Função: aoRemover: (id: number) => void.
// children: React.ReactNode; evento: React.MouseEvent<HTMLButtonElement>.
// Objeto de dado: um type próprio (type Item = { id: number; titulo: string }).
// Estado que começa null: useState<Item | null>(null); array: useState<Item[]>([]).
// Em projeto existente, poucos passos (limite de ações; sem procurar à toa):
// 1ª ação: ler_arquivo ~/Desktop/<nome>/src/components/X.tsx (com Desktop;
// sem estrutura/procurar) de cada um; UMA
// editar_arquivo em cada componente: trecho antigo = as 2 primeiras linhas
// (`// @ts-nocheck` + a linha `export default function X({ ... }) {`), novo =
// o type Props + a função tipada; no fim `cd ~/Desktop/<nome> && npm run build`.
// Não precisa de React.FC. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).
import type { ReactNode, MouseEvent } from 'react';

type Variante = 'primario' | 'perigo';

type BotaoProps = {
  texto: string;
  variante: Variante;
  onClick: (e: MouseEvent<HTMLButtonElement>) => void;
  desabilitado?: boolean;
  children?: ReactNode;
};

export function Botao({ texto, variante, onClick, desabilitado = false, children }: BotaoProps) {
  return (
    <button className={`botao botao--${variante}`} onClick={onClick} disabled={desabilitado}>
      {texto}
      {children}
    </button>
  );
}

type Produto = { id: number; titulo: string; quantidade: number };

export function ItemProduto({ item, aoRemover }: { item: Produto; aoRemover: (id: number) => void }) {
  return (
    <li>
      {item.titulo} ({item.quantidade}) <button onClick={() => aoRemover(item.id)}>x</button>
    </li>
  );
}
