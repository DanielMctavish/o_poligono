//! Constantes de ajuste do Polígono.

use crate::math::V3;

pub const TITLE: &str = " O Polígono ";
pub const FPS: u64 = 40;

// ─── Movimento ─────────────────────────────────────────────────────────
pub const ROTATE_SPEED: f64 = 0.5;
pub const SMOOTH: f64 = 0.18;
pub const DRAG_K: f64 = 0.015; // rad por célula arrastada
pub const ZOOM_MIN: f64 = 0.4;
pub const ZOOM_MAX: f64 = 2.5;

// ─── Câmera e palco ────────────────────────────────────────────────────
pub const CAM_D: f64 = 5.0; // distância da câmera (perspectiva)
pub const BG: [f64; 3] = [14.0, 17.0, 24.0]; // fundo do "palco"
pub const BG_SEQ: &str = "\x1b[48;2;14;17;24m";

// ─── Luz ───────────────────────────────────────────────────────────────
pub const LIGHT_POS: V3 = [3.0, 3.0, 4.0];
/// LIGHT_POS normalizado, (3, 3, 4) / √34. Pré-calculado: evita raiz por pixel.
pub const LIGHT_DIR: V3 = [0.514_495_755_427_526_5, 0.514_495_755_427_526_5, 0.685_994_340_570_035_4];
/// Direção da fill light, (-1, -0.6, 0.8) / √2.
pub const FILL_DIR: V3 = [-0.707_106_781_186_547_5, -0.424_264_068_711_928_5, 0.565_685_424_949_238];
pub const AMBIENT: f64 = 0.08;
pub const DIFFUSE_STRENGTH: f64 = 1.2;
pub const FILL_STRENGTH: f64 = 0.18;
pub const SPECULAR_STRENGTH: f64 = 0.8;
pub const SPECULAR_POWER: i32 = 24;
pub const ATTEN_K: f64 = 0.03;

// ─── Qualidade ─────────────────────────────────────────────────────────
pub const DOT_SPACING: f64 = 3.0; // espaçamento dos pontos nas faces (subpixels braille)
pub const SS: usize = 4; // supersampling da etapa 7 (SS×SS amostras por pixel)
pub const EDGE_WIDTH: f64 = 1.0; // largura da aresta (etapa 7), em pixels
pub const EDGE_STRENGTH: f64 = 0.6;
pub const COLOR_LEVELS: f64 = 64.0;

// ─── Etapa 8: alta definição (pixels reais via protocolo gráfico Kitty) ─
pub const HD_SS: usize = 3; // supersampling nas bordas
pub const HD_MAX_PIXELS: usize = 1_400_000; // teto da imagem (o terminal amplia o resto)
pub const HD_EDGE_PX: f64 = 1.6; // largura da aresta a cada 1000 px de altura

// ─── Chanfro (etapas 7 e 8) ───────────────────────────────────────────
/// Tamanhos do chanfro (fração do meio-lado do cubo); a tecla `b` alterna.
pub const BEVELS: [f64; 5] = [0.0, 0.06, 0.12, 0.2, 0.3];
pub const DEFAULT_BEVEL: usize = 2;

// ─── Terminal ──────────────────────────────────────────────────────────
pub const MIN_COLS: usize = 40;
pub const MIN_ROWS: usize = 12;

pub const DEFAULT_STAGE: usize = 8; // alta definição (sem imagens no terminal, aparece a 7)
pub const START_PAUSED: bool = true; // parado enquanto se monta; formado, gira sozinho (espaço pausa)
/// Segundos sem interação com a resposta na tela até o Polígono voltar a ser cubo (e girar).
pub const IDLE_SECS: u64 = 7;
/// Com um texto longo aberto, espera mais antes de voltar ao cubo (tempo de ler).
pub const READ_IDLE_SECS: u64 = 60;
/// Com um gráfico na tela, espera isto antes de voltar ao cubo.
pub const CHART_IDLE_SECS: u64 = 30;
pub const STAGES: [&str; 8] = [
    "Vértices",
    "Mais pontos (arestas)",
    "Pontos com luz",
    "Animação",
    "Luz e sombra suaves",
    "Mais pontos, mais forma",
    "Bordas suaves",
    "Alta definição (pixels reais)",
];
