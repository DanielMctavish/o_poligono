//! Quando o trecho_antigo de uma edição não existe no arquivo: mostra o trecho
//! mais parecido, numerado, para o modelo copiar o texto exato em vez de chutar de novo.

use std::collections::BTreeSet;

fn words(s: &str) -> BTreeSet<String> {
    s.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '#' | '.')))
        .filter(|w| w.chars().count() > 1)
        .map(str::to_lowercase)
        .collect()
}

pub fn closest(text: &str, old: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let want: Vec<BTreeSet<String>> = old.lines().map(words).filter(|w| !w.is_empty()).collect();
    let Some(first) = want.first() else { return String::new() };
    let score = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
        let both = a.intersection(b).count() as f64;
        if both == 0.0 { 0.0 } else { both / a.union(b).count() as f64 }
    };
    let best = lines.iter().enumerate().map(|(i, l)| (i, score(first, &words(l)))).fold((0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
    if best.1 < 0.25 {
        return " Esse trecho não parece existir no arquivo: leia o arquivo de novo (ler_arquivo ou procurar) antes de editar.".into();
    }
    let take = old.lines().count().clamp(3, 12) + 1;
    let mut out = format!(" O mais parecido está na linha {}; copie EXATAMENTE daqui (sem os números):\n", best.0 + 1);
    for (i, l) in lines.iter().enumerate().skip(best.0).take(take) {
        out.push_str(&format!("{:>5}| {}\n", i + 1, l.chars().take(160).collect::<String>()));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn mostra_o_parecido() {
        let css = "body {\n  font-family: Arial;\n}\n.cabecalho {\n  background: #003366;\n  padding: 20px;\n}\n";
        let r = super::closest(css, ".cabecalho {\n  background-color: #003366;\n}");
        assert!(r.contains("linha 4") && r.contains("background: #003366"), "{r}");
        assert!(super::closest(css, "nav ul li a:hover").contains("não parece existir"));
    }
}
