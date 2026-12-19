// Lições de busca: ler datas e marcas (LTS, fim do suporte) em relação a hoje.

// # Datas, LTS e fim do suporte: ler os resultados comparando com hoje
// Antes de responder, compare cada data recebida com a data de hoje (está
// nas suas instruções).
// - Data antes de hoje: o fato já aconteceu. Um evento de 2025 ou 2026 com
//   data passada já tem resultado: busque o resultado, não diga "ainda não ocorreu".
// - "Próxima" versão ou evento: só o que tem data depois de hoje.
// - Nos dados de endoflife.date, a primeira linha é o ciclo mais novo, e
//   só os ciclos marcados "(LTS)" são LTS. Para "versão LTS atual", pegue a
//   linha mais nova que tem "(LTS)", não a primeira linha.
// - "fim do suporte: não" quer dizer que ainda tem suporte.
// - Ubuntu: as LTS são sempre as versões AA.04 de anos pares (22.04, 24.04,
//   26.04...). Uma versão .10 nunca é LTS.
// - Fim do suporte de um ciclo antigo (Ubuntu 22.04, Python 3.10): a busca só
//   mostra os 5 mais novos. Chame abrir com a URL que tem /api/ no caminho:
//   https://endoflife.date/api/ubuntu/22.04.json (sem /api/ dá erro 404).
//   "eol" é o fim do suporte padrão, e "extendedSupport" é o suporte estendido (ESM).
// Diga sempre a data exata que recebeu, nunca uma estimativa.

// # Nome da versão do macOS, codinome, codename de uma versão (Ubuntu, Android)
// A busca mostra o número da versão, mas não o codinome. Depois de saber o
// número (ex.: macOS 27, Ubuntu 26.04), chame abrir com
// https://endoflife.date/api/macos/27.json (ou /api/ubuntu/26.04.json): o
// campo "codename" é o nome. Responda com o número e o nome.
