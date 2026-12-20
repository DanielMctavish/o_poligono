# Criar projeto Node.js / Express do zero com as ferramentas: pasta, npm install, código, rodar e testar

1. Pasta e arquivos: use sempre o caminho exato do desktop informado nas instruções (entre aspas duplas no terminal quando tiver espaço ou acento, ex.: `mkdir -p "<desktop>/app/src"`). `escrever_arquivo` já cria as pastas que faltarem ao receber o caminho completo do arquivo (não passe só o caminho da pasta, nem grave comandos de shell nele).
2. Dependências: terminal `cd "<desktop>/app" && npm init -y && npm install
   express`. TODO comando do projeto começa com `cd "<desktop>/app" &&` (o
   terminal não abre na pasta do projeto: sem cd o npm instala no lugar
   errado). Pacotes SEM versão (versão inventada dá ETARGET). Leia a saída: se
   deu "npm ERR", corrija e rode de novo.
3. Escreva cada .js completo com escrever_arquivo (index.js etc.) e ponha
   `"start": "node index.js"` nos scripts. Confira: `node --check index.js`.
4. Rode com iniciar_servidor (nunca node/npm start no terminal). Estado não é
   RODANDO? leia o log, corrija com editar_arquivo, tente de novo.
5. Se pediram para testar: com o servidor rodando, use o terminal com curl em
   CADA rota, inclusive os erros (400, 404), e mostre o resultado.
6. Script que gera um .json/.txt: depois de rodar, `ls` e `cat` o resultado; se
   não imprimiu nada ou a saída não existe, algo falhou (ex.: função nunca
   chamada). Só diga "pronto" depois que o código existe e o teste passou. Nunca
   termine com "vamos corrigir" ou "o script não funcionou": corrija e rode.

# Quando um comando ou script Node falha: ler o erro, corrigir e rodar de novo (não parar)

Erro na saída do terminal = continue trabalhando. Leia a mensagem e a linha,
corrija o código com editar_arquivo (trecho exato) e rode o MESMO comando de
novo, até a saída estar certa. Erros comuns: `__dirname is not defined in ES
module scope` (use import.meta.dirname), `Protocol "http:" not supported`
(usou https para URL http: use fetch), `Cannot find module` (falta npm install
ou caminho errado), `EADDRINUSE` (porta ocupada: use outra PORT), ETARGET
(versão que não existe no package.json: npm install pacote sem versão). Não
repita o mesmo comando sem mudar nada.

# Rodar projeto Node existente e mostrar funcionando: npm install, iniciar_servidor e curl nas rotas reais

1. Leia o package.json (scripts start/dev, dependências) e procure as rotas de
   verdade (procurar "router." / "app.get" e ler_arquivo do server): não
   chute caminhos como /api/... — use os prefixos do app.use do projeto.
2. Sem node_modules: terminal `cd "<desktop>/projeto" && npm install`.
3. Suba com iniciar_servidor (`npm start`), nunca pelo terminal.
4. "Me mostre funcionando" = VOCÊ testa: com o servidor rodando, terminal
   `curl -s localhost:3000/produtos` e `curl -s -X POST localhost:3000/produtos
   -H 'Content-Type: application/json' -d '{"nome":"Teste","preco":10}'`, e
   mostre as respostas num bloco. Não mande o usuário rodar o curl.
