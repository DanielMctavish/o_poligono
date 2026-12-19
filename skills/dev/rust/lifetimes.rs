//! Lifetimes (tempos de vida).
#![allow(dead_code, unused_variables)]

// # Regras de elisão de lifetimes (lifetime elision) e T: 'static vs &'static T
// Elisão = o compilador põe os lifetimes sozinho em assinaturas de função:
// 1. cada referência de ENTRADA ganha um lifetime próprio;
// 2. se há exatamente UMA referência de entrada, a saída usa o lifetime dela;
// 3. se uma das entradas é &self ou &mut self, a saída usa o de self.
// Fora desses casos (duas entradas sem self, ou NENHUMA entrada referência)
// não há elisão: erro E0106 e você escreve <'a>. Sem entradas, a saída NÃO
// vira 'static sozinha; o compilador sugere &'static ou retornar um dono.
// &'static T: referência para um dado que vive o programa todo (literal
//   "texto", static, Box::leak).
// T: 'static: o TIPO T não contém referências não-'static. Valores donos
//   como String, Vec<i32>, i32 satisfazem T: 'static, mesmo sendo criados
//   e destruídos a qualquer hora. É o que thread::spawn exige da closure.
fn primeira(s: &str) -> &str {
    // regra 2: vira fn primeira<'a>(s: &'a str) -> &'a str
    s.split(' ').next().unwrap_or("")
}

struct Texto {
    s: String,
}

impl Texto {
    fn pedaco(&self, outro: &str) -> &str {
        // regra 3: a saída pega o lifetime de &self
        &self.s[..outro.len().min(self.s.len())]
    }
}

fn nome() -> &'static str {
    "literal" // sem entrada: precisa escrever 'static
}

fn guarda<T: 'static + Send>(t: T) {
    std::thread::spawn(move || drop(t)); // String serve: é dona, T: 'static
}

fn uso() {
    guarda(String::from("criada agora")); // ok: T: 'static
    let local = String::from("x");
    // guarda(&local); // erro: &local não é 'static
}
