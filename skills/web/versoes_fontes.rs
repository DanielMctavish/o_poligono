// Lições de busca: versões que a busca não traz direto (abrir a fonte oficial).

// # Versão mais recente do Visual Studio Code (VS Code), Java LTS, JDK
// A busca confunde o VS Code com o Visual Studio, que é outro produto.
// Não use buscar: para o VS Code, chame abrir com https://code.visualstudio.com/updates : o título da
// página diz "Visual Studio Code 1.NNN", e essa é a versão mais nova.
// Para o Java, não use buscar: chame abrir com
// https://endoflife.date/api/eclipse-temurin.json . O primeiro item é a versão
// mais nova, e a "versão LTS atual" é o item mais novo com "lts":true. Não
// responda o Java de memória: sai uma LTS nova a cada dois anos.

// # Última versão no GitHub: release, lançamento, tag de um projeto (ripgrep, llama.cpp, deno)
// Não use buscar. Para a última versão de um projeto do GitHub, chame abrir com
// https://img.shields.io/github/v/release/DONO/REPO.json
// (ex.: BurntSushi/ripgrep, ggml-org/llama.cpp, denoland/deno). O campo
// "message" é a versão (ex.: v2.9.9). Abra esta URL SEMPRE primeiro, mesmo
// quando perguntam o que mudou. Depois, para o que mudou, abra a página da
// release: https://github.com/DONO/REPO/releases/tag/VERSAO (ex.: .../tag/v2.9.9).
// Nunca responda uma versão que não veio no "message".
// Para as estrelas de um repositório, abra
// https://img.shields.io/github/stars/DONO/REPO.json ("message", ex.: 122k).
// Responda o valor exatamente como veio, sem arredondar e sem inventar.
// Se não souber o DONO, busque "REPO github" antes.

// # MSRV, rust-version mínima e features de um crate
// Não use buscar. Para a rust-version mínima (MSRV) de um crate, chame abrir com
// https://crates.io/api/v1/crates/NOME?include=default_version
// O campo "rust_version" da versão em "versions" é a MSRV, e "num" é a versão.
// Não deduza a MSRV pela versão atual do Rust: são números diferentes.

// # CVE mais recente, aviso de segurança, vulnerabilidade de um software (OpenSSL)
// Não use buscar. Para a vulnerabilidade mais recente, abra a página oficial de avisos do
// projeto, que lista os avisos do mais novo para o mais antigo. Para o
// OpenSSL, abra https://openssl-library.org/news/vulnerabilities/ : os primeiros
// CVE da página são os mais novos, com a data e a gravidade. A página é
// longa, e os trechos que chegam podem ser de anos antigos. Confira o ano no
// nome (CVE-AAAA-NNNN) e na data: se não for do ano de hoje nem do anterior,
// diga que não conseguiu confirmar o mais recente. Não apresente um CVE
// antigo como o mais novo. Um CVE citado num pull request também não é,
// por isso, o mais recente.
