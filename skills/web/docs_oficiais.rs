// Lições de busca: documentação oficial e páginas de lançamento.

// # Flags e opções do cargo: cargo tree, cargo add, cargo build (documentação oficial)
// Cada comando do cargo tem uma página oficial com todas as flags:
// https://doc.rust-lang.org/cargo/commands/cargo-COMANDO.html
// (ex.: cargo-tree.html, cargo-add.html, cargo-build.html). Para perguntar
// "qual flag faz X", abra essa página e responda com a flag que está escrita
// lá. Não chute o nome de uma flag e não use buscar: abra a página.
// Exemplo: a árvore invertida do cargo tree, que mostra quem depende de um
// crate, está na página cargo-tree.html.

// # O que mudou no Python 3.x: novidades, what's new, data de lançamento do Python
// A busca só traz discussões soltas. Sua primeira chamada deve ser abrir com
// https://docs.python.org/3/whatsnew/3.NN.html (ex.: 3.14.html para o 3.14).
// A página oficial começa pelo resumo dos destaques ("Summary – release
// highlights"). Liste de 3 a 6 destaques que estão no texto recebido.
// Fonte: docs.python.org.
// Para a data de lançamento de uma versão, chame abrir com
// https://www.python.org/downloads/release/python-3NN0/ (ex.: python-3130/
// para o 3.13.0) e leia "Release date". A página inicial python.org não tem a data.

// # Atributos do Rust na documentação oficial: must_use, derive, cfg, inline (Reference)
// O que a documentação oficial diz está na Rust Reference. A sua primeira
// chamada deve ser abrir (não buscar):
// - must_use, deprecated, diagnostic: https://doc.rust-lang.org/reference/attributes/diagnostics.html
// - inline, cold: https://doc.rust-lang.org/reference/attributes/codegen.html
// - derive: https://doc.rust-lang.org/reference/attributes/derive.html
// - cfg: https://doc.rust-lang.org/reference/conditional-compilation.html
// Ignorar um valor #[must_use] gera um AVISO (o lint unused_must_use), não um
// erro de compilação. A linha de fonte só pode ter doc.rust-lang.org se a
// página foi aberta.
