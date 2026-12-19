# Deixar página ou site existente mais bonito, profissional, chamativo: editar o CSS da página que já existe (estilização simples, feia, trocar as cores ou o tema, melhorar o visual)

CSS que a página não carrega, ou com classes que ela não tem, não muda nada na tela.

1. `ler_arquivo` ~/Desktop/<pasta>/index.html (e o .css do `<link>`, se houver). Anote onde está o CSS e as classes e tags que EXISTEM (ex.: header, .introducao, .servico, .botao, footer).
2. CSS novo SÓ para essas classes e tags, com a paleta do nicho e o "checklist para deixar mais bonito". Nada de classes inventadas (.card, .hero); não mude os textos.
3. Grave:
   - CSS num `<style>` do HTML: `escrever_arquivo` styles.css (novo, completo) + `editar_arquivo` no index.html trocando o bloco `<style>` … `</style>` por `<link rel="stylesheet" href="styles.css">`.
   - HTML sem CSS: `escrever_arquivo` styles.css + `editar_arquivo` trocando `</head>` por `<link rel="stylesheet" href="styles.css">` + `</head>`.
   - Já tem .css ligado (não pode ser regravado): `editar_arquivo` nele, uma regra por vez; trecho_antigo = UMA regra copiada IGUAL do ler_arquivo. A 1ª edição troca a regra do body por `@import` + `:root` da paleta + body novo.
4. Pedido pontual ("botão mais chamativo", "troca as cores"): `editar_arquivo` só nas regras daquilo.
5. "CSS NÃO APLICADO" na resposta da ferramenta: corrija o `<link>`/as classes.
6. Grave você mesmo (nunca CSS para o usuário colar) e responda em 2–3 frases o que mudou.

# Deixar página existente responsiva pro celular (mobile): meta viewport, tirar largura fixa em px, float para grid, imagens fluidas

1. `ler_arquivo` o index.html e o .css ligado. Procure: falta `<meta name="viewport" ...>`? larguras fixas em px (`width: 960px`)? `float`? `height` fixo em imagem?
2. Sem viewport: `editar_arquivo` no index.html trocando `<meta charset="UTF-8">` por ela + `<meta name="viewport" content="width=device-width, initial-scale=1">`.
3. No .css, `editar_arquivo` em cada regra culpada (mantenha os seletores do arquivo):
   - container: `width: 960px` → `max-width: 960px; width: 100%; padding-inline: 1rem;`
   - itens lado a lado com float → no PAI: `display: grid; gap: 1.5rem; grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr));` e nos itens tire float/width/margin-right.
   - duas colunas (foto + texto) → pai `display: flex; flex-wrap: wrap; gap: 2rem;`, filhos `flex: 1 1 18rem;` sem width fixa.
   - imagens: `max-width: 100%; height: auto;` (ou `width: 100%; aspect-ratio: 3/2; object-fit: cover;`).
   - header com float → `display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 1rem;` e tire height fixa.
   - clear: both pode ficar ou sair.
4. Nada de inventar classes; só as regras que existem. Teste: em 375px não pode haver rolagem lateral.
5. Responda o que mudou (2–3 frases).
