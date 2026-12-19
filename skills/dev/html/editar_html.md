# Deixar o HTML de uma página existente semântico (trocar div por header, nav, main, section, footer, h1, h2, button) sem mudar o visual

1. `ler_arquivo` ~/Desktop/<pasta>/index.html (e o .css ligado, para ver quais classes têm estilo).
2. Troque a TAG e mantenha a `class` (o CSS continua valendo): `<div class="topo">` → `<header class="topo">`, menu → `<nav class="menu">`, conteúdo → `<main class="conteudo">`, blocos com título → `<section class="bloco" id="...">`, rodapé → `<footer class="rodape">`. Feche com a tag nova (`</header>`, `</section>`...).
3. Texto que é título vira h1 (um só) / h2 / h3, mantendo a classe: `<div class="titulo">` → `<h1 class="titulo">`. Lista de itens repetidos pode virar `<ul>`/`<li>` ou `<article>`.
4. Nada de `onclick` em div/span: navegação vira `<a href="#programacao">`; ação vira `<button type="button">`. Mantenha a classe e o texto.
5. Faça com `editar_arquivo`, um bloco por vez (abertura E fechamento juntos no mesmo trecho), copiando o trecho exato do ler_arquivo. Não reescreva o arquivo nem mude textos.
6. Se a tag nova muda o visual padrão (h1 tem margem e tamanho próprios, button tem borda), acerte no .css com `editar_arquivo` (ex.: `.titulo { margin: 0; }`, `.botao { border: 0; font: inherit; }`).
7. Responda o que trocou (2–3 frases).

# Melhorar formulário existente sem labels (acessível e bonito): label for, type certo, required, autocomplete, botão submit

1. `ler_arquivo` o index.html e o .css ligado.
2. Para CADA campo, `editar_arquivo` trocando a linha do input por label + input: `<input type="text" name="email" placeholder="E-mail">` → `<div class="campo"><label for="email">E-mail</label><input id="email" name="email" type="email" autocomplete="email" required></div>`. id = name. Tipos: email, tel, date, number.
3. Checkbox solto vira `<label class="check"><input type="checkbox" name="termos" required> Aceito o regulamento</label>`; select ganha label também; botão vira `<button type="submit">`.
4. No .css (`editar_arquivo`), estilize .campo, label, input, select, button: campos de 3rem de altura, label em negrito em cima, foco visível, botão de destaque (veja "formulário de contato bonito").
5. Não mude nomes (name) nem a ação do form. Responda o que mudou.
