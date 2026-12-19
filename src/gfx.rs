//! Protocolo gráfico do Kitty (Ghostty, Kitty, WezTerm): mostra uma imagem
//! de verdade, em pixels reais, dentro da área do terminal.

use std::fmt::Write as _;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use crossterm::terminal;

use crate::config::HD_MAX_PIXELS;

/// Apaga todas as imagens da tela.
pub const CLEAR_IMAGES: &str = "\x1b_Ga=d,d=A,q=2\x1b\\";
const CHUNK: usize = 4096; // o protocolo manda dados em blocos de até 4096 bytes

/// O terminal entende o protocolo? `O_POLIGONO_GFX=kitty|off` força a escolha.
pub fn supported() -> bool {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    match var("O_POLIGONO_GFX").as_str() {
        "kitty" => return true,
        "off" => return false,
        _ => {}
    }
    var("TERM_PROGRAM").eq_ignore_ascii_case("ghostty")
        || var("TERM_PROGRAM").eq_ignore_ascii_case("wezterm")
        || var("TERM") == "xterm-ghostty"
        || var("TERM") == "xterm-kitty"
        || !var("KITTY_WINDOW_ID").is_empty()
}

/// Tamanho de uma célula em pixels reais (pelo TIOCGWINSZ do terminal).
pub fn cell_px() -> (f64, f64) {
    match terminal::window_size() {
        Ok(w) if w.width > 0 && w.height > 0 && w.columns > 0 && w.rows > 0 => {
            (w.width as f64 / w.columns as f64, w.height as f64 / w.rows as f64)
        }
        _ => (8.0, 16.0),
    }
}

/// Imagem da etapa 8: pixels, PNG e a sequência pronta para o terminal.
pub struct HdFrame {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
    png: Vec<u8>,
    b64: String,
    pub seq: String,
    id: u32,
}

impl HdFrame {
    /// Área de `cols × rows` células; limitada a HD_MAX_PIXELS (o terminal amplia).
    pub fn new(cols: usize, rows: usize, (cw, ch): (f64, f64)) -> Self {
        let (mut w, mut h) = (cols as f64 * cw, rows as f64 * ch);
        let px = w * h;
        if px > HD_MAX_PIXELS as f64 {
            let f = (HD_MAX_PIXELS as f64 / px).sqrt();
            w *= f;
            h *= f;
        }
        HdFrame {
            w: (w as usize).max(1),
            h: (h as usize).max(1),
            rgb: Vec::new(),
            png: Vec::new(),
            b64: String::new(),
            seq: String::new(),
            id: 1,
        }
    }

    /// Aloca o buffer só quando a etapa 8 é usada.
    pub fn ensure(&mut self) {
        self.rgb.resize(self.w * self.h * 3, 0);
    }

    /// Codifica o quadro e monta a sequência que o coloca em `cols × rows`
    /// células. Alterna entre dois ids e apaga o anterior: sem piscar.
    pub fn encode(&mut self, cols: usize, rows: usize) {
        self.png.clear();
        let mut enc = png::Encoder::new(&mut self.png, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        enc.set_filter(png::Filter::Up);
        let ok = enc
            .write_header()
            .and_then(|mut wr| wr.write_image_data(&self.rgb).and_then(|_| wr.finish()));
        self.seq.clear();
        if ok.is_err() {
            return;
        }

        self.b64.clear();
        BASE64_STANDARD.encode_string(&self.png, &mut self.b64);
        let (old, id) = (self.id, 3 - self.id);
        self.id = id;
        let n = self.b64.len().div_ceil(CHUNK);
        for (i, chunk) in self.b64.as_bytes().chunks(CHUNK).enumerate() {
            let more = u8::from(i + 1 < n);
            let data = std::str::from_utf8(chunk).unwrap_or_default();
            if i == 0 {
                let _ = write!(
                    self.seq,
                    "\x1b_Ga=T,f=100,t=d,i={id},p=1,c={cols},r={rows},C=1,z=-1073741825,q=2,m={more};{data}\x1b\\"
                );
            } else {
                let _ = write!(self.seq, "\x1b_Gm={more},q=2;{data}\x1b\\");
            }
        }
        let _ = write!(self.seq, "\x1b_Ga=d,d=I,i={old},q=2\x1b\\");
    }
}
