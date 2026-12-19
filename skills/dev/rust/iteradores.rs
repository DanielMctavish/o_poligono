//! Iteradores e closures de filter/map.
#![allow(dead_code)]

// # Iteradores: quantos & usar em filter e map (|&x|, |&&x|) sobre iter()
// slice.iter() produz &T. filter recebe uma REFERÊNCIA ao item, então em
// filter o argumento é &&T; map recebe o item em si, &T. Por isso:
//   .filter(|&&x| x % 2 == 0)  ou  .filter(|x| *x % 2 == 0)
//   .map(|&x| x * x)           ou  .map(|x| x * x)
// Usar |&&x| no map dá erro E0308 (expected i32, found &_). Alternativa
// limpa: .copied() logo depois de iter() e aí filter usa |&x| e map usa |x|.
// sum() e product() precisam saber o tipo: pelo retorno da função ou
// .sum::<i32>().
fn soma_quadrados_pares(numeros: &[i32]) -> i32 {
    numeros
        .iter()
        .filter(|&&x| x % 2 == 0) // item &i32, filter recebe &&i32
        .map(|&x| x * x) // map recebe &i32
        .sum()
}

fn soma_quadrados_pares_copied(numeros: &[i32]) -> i32 {
    numeros.iter().copied().filter(|&x| x % 2 == 0).map(|x| x * x).sum()
}

// # Implementar o trait Iterator para uma struct própria (Contador): só next é obrigatório
// impl Iterator for X { type Item = ..; fn next(&mut self) -> Option<Item> }
// Só next() é obrigatório: devolve Some(item) enquanto houver e None no fim.
// Todo o resto vem DE GRAÇA (métodos padrão do trait): map, filter, sum,
// count, take, skip, zip, enumerate, collect, fold, rev (só se também
// implementar DoubleEndedIterator) etc. size_hint() é opcional (o padrão
// devolve (0, None)); se implementar, os números são usize.
// Com Iterator implementado a struct já funciona em `for x in contador`.
struct Contador {
    atual: u32,
    fim: u32,
}

impl Contador {
    fn new() -> Self {
        Contador { atual: 0, fim: 5 }
    }
}

impl Iterator for Contador {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.atual < self.fim {
            self.atual += 1;
            Some(self.atual) // 1, 2, 3, 4, 5
        } else {
            None
        }
    }
}

fn usa_contador() -> u32 {
    for n in Contador::new() {
        println!("{n}");
    }
    Contador::new().filter(|n| n % 2 == 1).sum() // 1 + 3 + 5 = 9
}
