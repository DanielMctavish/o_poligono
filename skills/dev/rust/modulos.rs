//! Módulos, visibilidade e organização de arquivos.
#![allow(dead_code)]

// # Módulos: mod, pub, use, super, crate e estrutura de arquivos (mod.rs)
// `mod rede;` em main.rs (ou lib.rs) DECLARA o módulo; sem essa linha o
// arquivo nem é compilado. O compilador procura o conteúdo em src/rede.rs
// (estilo atual, recomendado) OU src/rede/mod.rs (estilo antigo). Escolha UM:
// ter os dois arquivos é erro E0761.
// Submódulo: dentro de src/rede.rs, `pub mod http;` -> src/rede/http.rs.
// Árvore de arquivos (estilo atual), três arquivos:
//   src/main.rs        mod rede;  use rede::http::baixar;
//   src/rede.rs        pub mod http;  fn log() {}
//   src/rede/http.rs   pub fn baixar() { super::log(); }
// (estilo antigo: src/rede/mod.rs no lugar de src/rede.rs)
// Tudo é privado por padrão; pub expõe; pub(crate) expõe só dentro da crate.
// Caminhos: crate::a::b (a partir da raiz), super::x (módulo pai),
// self::x (módulo atual). use só cria um atalho para um caminho.
// Num binário, main.rs referencia seus módulos por crate:: ; numa lib, o
// usuário externo usa nome_da_crate::modulo.
mod rede {
    fn log() {} // privado: visível em rede e nos filhos

    pub mod http {
        pub fn baixar() -> &'static str {
            super::log(); // módulo pai
            crate::rede::util::formata() // caminho absoluto
        }
    }

    pub(crate) mod util {
        pub fn formata() -> &'static str {
            "ok"
        }
    }
}

use rede::http::baixar;

fn uso() -> &'static str {
    baixar()
}
