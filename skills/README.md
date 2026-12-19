# Treinamento do Polígono (skills)

Material de consulta do Polígono. A cada pergunta, o programa relê esta pasta
inteira (com subpastas), ranqueia as lições por BM25 contra a pergunta e põe as
mais relevantes (até ~3600 letras) no prompt do modelo, como "MATERIAL DE
CONSULTA". Não é preciso recompilar: salvou o arquivo, já vale na próxima pergunta.

## Pastas

- `dev/rust/` — programação em Rust. Outras linguagens: `dev/<linguagem>/`
  (`dev/css/`, `dev/node/`, `dev/react/`, `dev/html/`, `dev/design/`...).
- `web/` — como pesquisar e acessar a internet com as ferramentas `buscar` e `abrir`.
- `terminal/` — como usar a ferramenta `terminal` (comandos do macOS/zsh, encadear passos, ler saídas).

## Formato

Arquivos `.rs`, `.js`, `.jsx`, `.ts`, `.tsx` (título `// # ...`, explicação em
comentários `//`), `.css` (título `/* # ... */`, explicação em `/* */`), `.html` (título `<!-- # ... -->`,
explicação em `<!-- -->`), ou
`.md`/`.txt` (título `# ...`). Cada lição começa numa linha de título:

```rust
// # Título curto com as palavras que a pergunta usaria
// Explicação em comentários, direta, em português.

fn exemplo() -> u32 {
    42 // código de verdade: o arquivo precisa compilar
}
```

Regras:

- Uma lição = do `// # Título` até o próximo `// # `. Uma lição curta e
  focada (até ~1500 letras) funciona melhor que um texto longo: só as
  relevantes cabem no prompt.
- O título conta em dobro na busca: use os termos que alguém digitaria
  (em português e em inglês, como "borrow checker / empréstimo").
- Os `.rs` de `dev/rust/` precisam compilar sozinhos:
  `rustc --edition 2021 --crate-type lib --emit=metadata -o /tmp/x arquivo.rs`.
  Use `#![allow(dead_code)]` no topo do arquivo, se precisar.
- Em `web/`, as lições são orientação (quais fontes, quais operadores, quando
  abrir uma página), escritas em comentários `//`.

## Testar sem abrir a tela

```sh
./target/release/o-poligono --pergunta "como funciona o borrow checker?"
```

No stderr aparecem as lições consultadas e as buscas feitas. Com
`O_POLIGONO_DEBUG=1`, o resultado bruto de cada ferramenta também aparece.

## Placar (`placar.json`)

A força de cada área no mapa de skills ("me mostra suas skills"). Para cada
pasta (`css`, `node`, `react`, `rust`, `web`...):
`"teoria": [acertos, total de perguntas]`, `"pratica": [pontos, máximo]` e `"ramos": {"grid": [antes, depois, perguntas]}` (força de 0 a 1 de cada assunto antes e depois do treino)
(cada tarefa prática vale 0, 1 ou 2). A força é a média das duas porcentagens.
Área sem placar aparece com a ligação tracejada. Atualize depois de cada treino.
