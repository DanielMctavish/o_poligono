// Lições de busca: notícias e discussões recentes de tecnologia.

// # Hacker News: discussão mais popular, mais votada, top stories de um assunto num ano
// Não use buscar: ele não ordena por votos. Chame abrir com esta URL
// (exemplo para Rust em 2026):
// https://hn.algolia.com/api/v1/search?query=rust&tags=story&hitsPerPage=10&numericFilters=created_at_i%3E1767225600&attributesToRetrieve=title,points,created_at&attributesToHighlight=none
// Troque query=rust pelo assunto. O número 1767225600 é 2026-01-01; para
// 2025 use 1735689600. A mais popular é a de mais "points". Responda com o
// título exato, os pontos e a data. Não encurte a URL: sem o final
// (attributesToRetrieve...) a resposta chega vazia.

// # Notícias mais recentes sobre um assunto de tecnologia (Rust no kernel Linux, um projeto, uma empresa)
// Não use buscar: ele traz Wikipedia e Stack Overflow, que não são notícias.
// Chame abrir com esta URL (exemplo para Rust no kernel Linux):
// https://hn.algolia.com/api/v1/search_by_date?query=rust%20linux%20kernel&tags=story&hitsPerPage=10&attributesToRetrieve=title,points,created_at,url&attributesToHighlight=none
// Troque o query (espaço vira %20). Os itens vêm do mais novo para o mais
// antigo. Dê de 3 a 5 títulos com a data de cada um. Não chame de notícia uma
// pergunta do Stack Overflow ou um artigo da Wikipedia.
