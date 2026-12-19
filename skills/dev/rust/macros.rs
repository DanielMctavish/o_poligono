//! Macros declarativas e procedurais.
#![allow(dead_code, unused_macros)]

// # Macros procedurais (proc macro: derive, attribute, function-like) vs macro_rules!
// macro_rules! (declarativa): casa PADRÕES de tokens ($x:expr, $(..),*) e
// troca por um molde. Fica na própria crate, sem dependências.
// Procedural: uma FUNÇÃO Rust que recebe um TokenStream e devolve outro
// TokenStream, rodada pelo compilador. Três tipos:
//   #[proc_macro_derive(Nome)]  usada como #[derive(Nome)] (só ADICIONA itens,
//                               ex.: um impl; não altera a struct)
//   #[proc_macro_attribute]     usada como #[minha_attr] (pode reescrever o item)
//   #[proc_macro]               usada como minha!(...) (como função)
// OBRIGATÓRIO: crate separada com `[lib] proc-macro = true` no Cargo.toml;
// a crate que usa a macro depende dela. Normalmente usa as crates syn
// (parse do TokenStream) e quote (gera código). Exemplo de derive, na crate
// meu_derive (com syn e quote nas dependências):
//
// use proc_macro::TokenStream;
// use quote::quote;
// use syn::{parse_macro_input, DeriveInput};
// #[proc_macro_derive(Ola)]
// pub fn derive_ola(input: TokenStream) -> TokenStream {
//     let ast = parse_macro_input!(input as DeriveInput);
//     let nome = &ast.ident;
//     quote! {
//         impl #nome { pub fn ola() -> &'static str { stringify!(#nome) } }
//     }.into()
// }
//
// Uso na outra crate: use meu_derive::Ola; #[derive(Ola)] struct Gato;
// e então Gato::ola() devolve "Gato".
macro_rules! quadrado {
    ($x:expr) => {
        $x * $x
    };
}
