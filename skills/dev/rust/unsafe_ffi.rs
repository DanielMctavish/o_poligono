//! unsafe e FFI.
#![allow(dead_code)]

// # unsafe: as 5 operações permitidas (unsafe superpowers); não desliga o borrow checker
// Só dentro de unsafe { } (ou unsafe fn / unsafe impl) você pode:
// 1. desreferenciar ponteiro bruto (*const T, *mut T);
// 2. chamar função ou método unsafe (inclusive funções extern "C");
// 3. ler ou escrever uma static mut;
// 4. implementar um unsafe trait (ex.: unsafe impl Send for X {});
// 5. acessar campos de uma union.
// Criar ponteiro bruto é seguro; só desreferenciar é unsafe. unsafe NÃO
// desliga o borrow checker nem as checagens de tipo: referências comuns
// continuam checadas. Ele só deixa você prometer invariantes que o
// compilador não consegue provar; violar isso é comportamento indefinido.
static mut CONTADOR: u32 = 0;

fn cinco() -> i32 {
    let x = 5;
    let p = &x as *const i32; // criar: seguro
    unsafe {
        CONTADOR += 1; // static mut
        *p // desreferenciar ponteiro bruto
    }
}

// # FFI: chamar função C com extern "C", #[repr(C)], CString e CStr
// Declare a função C num bloco extern "C" (edição 2024: `unsafe extern "C"`).
// Strings: o tipo C é *const c_char (std::ffi::c_char), NÃO *const u8.
// Rust -> C: CString::new(s)? (falha se tiver \0 no meio) e .as_ptr();
//   mantenha a CString viva enquanto o C usa o ponteiro.
// C -> Rust: unsafe { CStr::from_ptr(p) } e .to_str() ou .to_string_lossy().
// Structs passadas ao C: #[repr(C)] para ter o layout de C.
// Para o C chamar Rust: #[no_mangle] pub extern "C" fn ...
use std::ffi::{c_char, CStr, CString};

#[repr(C)]
pub struct Ponto {
    x: f64,
    y: f64,
}

extern "C" {
    fn strlen(s: *const c_char) -> usize; // da libc
}

fn tamanho(texto: &str) -> usize {
    let c = CString::new(texto).expect("texto com \\0");
    unsafe { strlen(c.as_ptr()) } // `c` vive até o fim da função
}

fn de_c(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

#[no_mangle]
pub extern "C" fn distancia(p: Ponto) -> f64 {
    (p.x * p.x + p.y * p.y).sqrt()
}
