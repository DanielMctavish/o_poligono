# O Polígono

Um cubo 3D desenhado no terminal que também é um assistente de programação com
uma LLM que roda **no seu computador**. Você conversa com ele em português, e ele
pode criar projetos, rodar comandos, subir servidores, pesquisar na internet e
abrir o resultado no navegador. Tudo passa pela sua aprovação.

Escrito em Rust, sem interface gráfica: só o terminal.

<p align="center">
  <img src="docs/imagens/abertura.gif" alt="Partículas se juntam e montam o cubo enquanto a LLM carrega" width="720">
  <br><sub>Ao abrir, as partículas montam o cubo enquanto o modelo carrega.</sub>
</p>

## O que ele faz

### O cubo

O desenho evolui em 8 etapas, cada uma uma técnica de renderização:

| Etapa | O que aparece |
|---|---|
| 1 | vértices |
| 2 | mais pontos (arestas) |
| 3 | pontos com luz |
| 4 | animação |
| 5 | luz e sombra suaves |
| 6 | mais pontos, mais forma |
| 7 | bordas suaves (meio-bloco Unicode) |
| 8 | alta definição, em pixels de verdade (protocolo gráfico do kitty) |

<p align="center">
  <img src="docs/imagens/etapas.png" alt="As etapas 2, 4, 6 e 7 do cubo" width="720">
  <br><sub>Etapas 2, 4, 6 e 7.</sub>
</p>

A renderização é paralela (uma thread por núcleo, com `rayon`). Ao abrir, as
partículas se juntam e formam o cubo enquanto a LLM carrega. Quando o Polígono
trabalha, o desenho muda: vira um rack de servidores quando há servidores
rodando, e um servidor parado se desmancha em areia.

### O assistente

Aperte **Enter** (da etapa 3 em diante) e faça um pedido, por exemplo:

> crie um servidor simples de cadastro de materiais escolares em nodejs
> agora crie um frontend consumindo esse servidor e abra no navegador
> quantos servidores estão rodando?
> para o servidor da porta 3001

A resposta é escrita em areia, no lugar do cubo:

<p align="center">
  <img src="docs/imagens/resposta.gif" alt="A resposta sobre o borrow checker do Rust escrita em letras de areia" width="720">
</p>

O modelo é o **Granite 4.2 8B** (IBM), rodando localmente pelo
[llama.cpp](https://github.com/ggml-org/llama.cpp). Nenhuma conversa vai para
serviços de IA externos.

Ferramentas que a LLM pode usar:

| Ferramenta | Para quê |
|---|---|
| `terminal` | rodar comandos no shell (com aprovação) |
| `escrever_arquivo`, `editar_arquivo`, `apagar` | criar, mudar e remover arquivos |
| `estrutura`, `procurar`, `ler_arquivo` | entender um projeto que já existe |
| `iniciar_servidor`, `parar_servidor` | subir e derrubar servidores em segundo plano |
| `servers_live` | listar os servidores e as portas em uso na máquina |
| `abrir_no_navegador` | mostrar o resultado no seu navegador |
| `buscar`, `abrir` | pesquisar na internet e ler páginas |
| `mostrar_navegador`, `clicar`, `digitar` | usar um navegador controlado |
| `requests_http` | chamar APIs que você cadastrou (veja *Chaves*) |

Pergunte "quantos servidores estão rodando?" e o desenho passa pelo chip (o
modelo trabalhando) e vira um rack, uma gaveta por servidor:

<p align="center">
  <img src="docs/imagens/servidores.gif" alt="A resposta vira areia, depois um chip, e por fim um rack de servidores" width="720">
</p>

Mande "para o servidor da porta 4200" e a gaveta dele sai do rack e se desfaz
em areia. Os outros servidores continuam:

<p align="center">
  <img src="docs/imagens/areia.gif" alt="A gaveta do servidor parado se desmancha em areia e o rack se refaz" width="720">
</p>

### As proteções

Um modelo de 8B erra bastante, e o Polígono foi construído em volta disso: o
programa confere o que o modelo faz e devolve um aviso quando algo não bate.
Alguns exemplos:

- Todo comando, gravação e servidor pede sua aprovação antes de acontecer.
- Ele não mata processos pelo terminal e não para um servidor que não foi ele que
  iniciou, a não ser que você mande.
- Porta ocupada: ele sobe o app em outra porta livre em vez de mexer no que já está
  rodando.
- Não instala pacotes globais (`npm -g`) nem usa um banco de dados que você não pediu.
- Diz "testei" sem ter testado? É cobrado. Um curl que volta 404 conta como falha.
- Editou o backend com o servidor no ar? O servidor é reiniciado com o código novo.
- O frontend chama uma rota que o servidor não tem? Ele recebe a lista das rotas
  reais e precisa corrigir.

## Instalação

Funciona no **Linux** (testado no Manjaro) e no **macOS**. O instalador da LLM é
só para Linux.

```sh
git clone https://github.com/DanielMctavish/o_poligono.git poligono
cd poligono
./instalar-llm      # llama.cpp para a sua placa + o modelo Granite (≈ 5,5 GB)
./poligono          # abre o Polígono
```

- O `./poligono` instala o Rust (rustup) se faltar, pergunta antes, e recompila
  sozinho sempre que o código muda. Ele também sobe o servidor do modelo e o
  desliga ao sair.
- O `./instalar-llm` pode ser rodado de novo: pula o que já está pronto, e um
  download interrompido continua de onde parou. Use `--cpu` se não houver placa de
  vídeo; fica mais lento, mas funciona.
- Para a etapa 8, o terminal precisa entender o protocolo gráfico do kitty (kitty,
  WezTerm ou Ghostty). O `./instalar-graficos` instala o kitty e abre o Polígono
  nele. Nos outros terminais, a etapa 7 aparece no lugar.

Para usar a placa de vídeo, o modelo precisa de cerca de 6 GB de memória de vídeo
com o contexto padrão.

## Uso

```sh
./poligono          # abre na etapa 8
./poligono 5        # abre em outra etapa (1 a 8)
```

| Tecla | Ação |
|---|---|
| `1`–`8` | troca de etapa |
| espaço | pausa a rotação |
| `c` | cor |
| `b` | chanfro |
| `+` / `-` ou mouse | zoom |
| mouse | gira o cubo |
| `m` | liga/desliga as várias threads |
| Enter | pergunta à LLM |
| `q` | sai |

Sem abrir a tela, para testar ou usar em scripts:

```sh
./target/release/o-poligono --pergunta "como funciona o borrow checker?"
```

## Configuração

### Chaves (`chaves.env`)

Copie `chaves.env.exemplo` para `chaves.env` e preencha só o que for usar. O
arquivo fica fora do git.

- **Busca na internet:** Serper.dev, Google Custom Search, Brave Search ou um
  SearXNG próprio.
- **APIs para o `requests_http`:** `O_POLIGONO_API_<NOME>_URL` e `_TOKEN`. GET roda
  direto; POST, PUT, PATCH e DELETE só com a sua aprovação. O endereço e o token
  nunca passam pelo modelo.

### Variáveis de ambiente

| Variável | Efeito |
|---|---|
| `O_POLIGONO_TERMINAL=off\|auto` | desliga o terminal, ou roda sem pedir aprovação (o padrão é pedir) |
| `O_POLIGONO_WEB=off` | desliga a busca na internet |
| `O_POLIGONO_NGL=0` | roda o modelo na CPU/RAM em vez da placa |
| `O_POLIGONO_CTX=8192` | contexto menor, para placas com menos memória (padrão 24576) |
| `O_POLIGONO_LLM=host:porta` | usa outro servidor compatível com a API da OpenAI (padrão `127.0.0.1:8080`) |
| `O_POLIGONO_GFX=kitty\|off` | força ou desliga a etapa 8 |
| `O_POLIGONO_DEBUG=1` | mostra o resultado bruto de cada ferramenta |
| `O_POLIGONO_LOG=arquivo` | grava a conversa, as ferramentas e as aprovações num arquivo |

## Skills: o material de consulta

A pasta [`skills/`](skills/) tem lições curtas (Rust, Node, React, CSS, HTML,
como pesquisar na web, como usar o terminal...). A cada pergunta, o Polígono
ranqueia essas lições por relevância (BM25) e põe as melhores no prompt do
modelo. Não é preciso recompilar: salvou, já vale na próxima pergunta. O formato
está em [`skills/README.md`](skills/README.md).

## Estrutura do código

```
src/
  main.rs            laço principal: entrada, renderização e quadro
  render/, mesh.rs,  o cubo: geometria, luz, rasterização e as 8 etapas
  light.rs, gfx.rs
  morph/, sand/      as animações (partículas, rack de servidores, areia)
  term/              o desenho na tela, os painéis e a faixa de aprovação
  llm.rs             a conversa com a LLM (streaming numa thread própria)
  llm/
    net.rs           o laço das ferramentas e as cobranças ao modelo
    nudge.rs         quando e como cobrar ("você disse que testou e não testou")
    prompt.rs        as instruções e o histórico
    knowledge.rs     a busca nas skills
    shell.rs         o terminal: aprovação, cwd, comandos recusados
    servers.rs       iniciar/parar servidores em segundo plano
    live.rs          servers_live: portas e processos via /proc
    api.rs           confere as rotas que o frontend chama
    web.rs, browser/ busca e navegador
skills/              o material de consulta
instalar-llm         instala o llama.cpp e o modelo
instalar-graficos    instala um terminal com protocolo gráfico
poligono             o atalho que compila e abre tudo
```

Testes: `cargo test --release`.
