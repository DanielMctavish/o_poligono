// Lições de busca: decisões e resultados oficiais (Copom, eleições, cargos).

// # Copom: decisão da última reunião, Selic mantida, corte ou alta de juros
// Não use buscar: para a decisão da última reunião do Copom, chame abrir com
// https://www.bcb.gov.br/api/servico/sitebcb/copom/comunicados?quantidade=1
// O "titulo" diz a decisão (ex.: "mantém a taxa Selic em X% a.a.") e
// "dataReferencia" diz a data. Com quantidade=3 vêm as 3 últimas reuniões,
// para comparar (manteve, cortou ou subiu). Fonte: bcb.gov.br.

// # Quem venceu, quem ganhou, campeão, resultado: eleição, Copa do Mundo, evento de 2025 ou 2026
// Compare a data do evento com hoje. Se a data já passou, o evento ACONTECEU
// e tem resultado, mesmo que a sua memória diga "programado para". Nunca
// responda "ainda não foi realizado" para uma data anterior a hoje.
// Se buscar falhar ou não mostrar o vencedor, chame abrir com o artigo da
// Wikipedia do evento (espaços viram _), por exemplo:
// https://pt.wikipedia.org/wiki/Copa_do_Mundo_FIFA_de_2026
// https://pt.wikipedia.org/wiki/Eleição_presidencial_no_Brasil_em_2026
// Procure "Campeão", "eleito", "vencedor" ou "segundo turno". Sites oficiais
// como fifa.com costumam chegar vazios. Se não achar, diga que não encontrou.

// # Quem dirige uma organização: diretor executivo, CEO, presidente de fundação ou empresa
// Abra a página "about", "team" ou "leadership" do site da própria
// organização, não o site do produto. Exemplo: a Rust Foundation fica em
// https://rustfoundation.org/about/ e não em rust-lang.org. Se o site oficial
// não disser, abra o artigo da organização na Wikipedia.

// # Cotação oficial do Banco Central do Brasil: PTAX do dólar e do euro
// A cotação automática da busca vem do Banco Central Europeu, não do Banco
// Central do Brasil. Se pedirem "segundo o Banco Central" ou "PTAX", chame
// abrir com a data de hoje no formato MM-DD-AAAA (mês primeiro: 18/12/2026
// vira 12-18-2026):
// https://olinda.bcb.gov.br/olinda/servico/PTAX/versao/v1/odata/CotacaoMoedaDia(moeda=@moeda,dataCotacao=@dataCotacao)?@moeda='EUR'&@dataCotacao='MM-DD-AAAA'&$format=json
// Para o dólar, use moeda='USD'. Use o item "Fechamento PTAX" (ou o último):
// "cotacaoVenda" é o valor. Sábado, domingo e feriado não têm cotação: use o
// dia útil anterior. Fonte: bcb.gov.br.
