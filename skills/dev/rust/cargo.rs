//! Cargo: features, dependências opcionais, workspaces.
#![allow(dead_code)]

// # Cargo features com dependência opcional (optional = true, dep:) e workspaces
// A dependência precisa de `optional = true`; a feature a liga com "dep:".
// No código, #[cfg(feature = "nome")] compila o item só com a feature.
// Ativar: cargo build --features json (ou --all-features); quem depende da
// crate: minha_crate = { version = "0.1", features = ["json"] }.
// default = [...] são as ligadas por padrão (--no-default-features tira).
// Cargo.toml:
//   [dependencies]
//   serde_json = { version = "1", optional = true }
//   [features]
//   default = []
//   json = ["dep:serde_json"]
// Workspace: um Cargo.toml na raiz SEM [package] (ou com), com
//   [workspace]
//   members = ["app", "nucleo"]
//   resolver = "2"
//   [workspace.dependencies]
//   serde = "1"
// Cada membro tem seu Cargo.toml e pode usar serde = { workspace = true }
// e depender de outro membro: nucleo = { path = "../nucleo" }. O workspace
// compartilha um só Cargo.lock e a pasta target/. cargo build -p app compila
// só um membro.
#[cfg(feature = "json")]
pub fn para_json(x: i32) -> String {
    format!("{{\"x\":{x}}}") // só existe com --features json
}

#[cfg(not(feature = "json"))]
pub fn para_json(x: i32) -> String {
    format!("x={x}")
}
