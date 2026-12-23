//! # Cores do RunnerAuto Style
//!
//! Toda cor do app nasce aqui. Existem quatro famílias:
//!
//! 1. [`Palette`] — tokens **semânticos** que mudam com o tema (escuro/claro). É a única
//!    família que as telas recebem por parâmetro (`pal`).
//! 2. [`brand`] — cores de marca que **não mudam com o tema** (AMD, NVIDIA).
//! 3. [`card_art`] — tinta e acentos da arte dos cartões de projeto da Home (sempre sobre
//!    fundo escuro, por isso independentes do tema).
//! 4. Funções utilitárias (`mix`, `tint`, `faded`) para derivar estados (hover, desabilitado,
//!    translúcido) a partir de um token, em vez de inventar uma cor nova.
//!
//! Regra: fora de `src/style/` não se escreve `Color32::from_rgb(..)`. Se faltar um tom,
//! ele entra aqui, com nome e papel documentados (há um teste que garante isso).

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

/// Cor base da composição de fundo personalizada. O painel opaco da Home usa
/// Palette::bg, que também serve de referência à máscara do carrossel sem papel de parede.
pub fn home_canvas_background(dark: bool) -> Color32 {
    if dark { Color32::BLACK } else { Color32::from_rgb(238, 238, 238) }
}

/// Cores dos controles da barra compacta de filtros da Home.
pub const HOME_FILTER_CONTROL_BG: Color32 = Color32::from_rgb(17, 19, 18);   // #111312
pub const HOME_FILTER_TRACK_BG: Color32 = Color32::from_rgb(17, 19, 18);     // #111312
pub const HOME_FILTER_BORDER: Color32 = Color32::from_rgb(42, 45, 44);       // #2A2D2C
pub const HOME_FILTER_BORDER_HOVER: Color32 = Color32::from_rgb(70, 77, 73);
pub const HOME_FILTER_TEXT: Color32 = Color32::from_rgb(245, 248, 246);
pub const HOME_FILTER_MUTED: Color32 = Color32::from_rgb(138, 143, 140);     // #8A8F8C
pub const HOME_FILTER_ACTIVE: Color32 = Color32::from_rgb(31, 245, 166);    // #1FF5A6
pub const HOME_FILTER_ACTIVE_TEXT: Color32 = Color32::from_rgb(7, 20, 14);
pub const HOME_FILTER_KEYCAP_BG: Color32 = Color32::from_rgb(29, 33, 31);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// Paleta semântica. Os nomes descrevem o **papel**, nunca a aparência.
///
/// | Papel | Uso |
/// | --- | --- |
/// | `bg` | fundo da janela |
/// | `surface` | cartões, painéis, janelas |
/// | `surface_raised` | hover, item selecionado, campo em foco |
/// | `border` / `border_visible` | contorno discreto / contorno que precisa ser visto |
/// | `text_display` | números e títulos de destaque |
/// | `text_primary` | texto principal |
/// | `text_secondary` | texto de apoio e rótulos |
/// | `text_disabled` | texto desabilitado e metadados |
/// | `accent` | vermelho de sinal: STOP, erro, destrutivo (nunca decorativo) |
/// | `success` | **único** acento de estado ativo/confirmado |
/// | `warning` | aviso, em andamento, sem rede |
/// | `experimental` | selo de canal experimental |
/// | `link` | hiperlinks |
/// | `metric_*` | indicadores de referência da Home |

/// Text/accent colors used only by the Home carousel's project information panel.
#[derive(Clone, Copy)]
pub struct HomeHeroColors {
    pub text: Color32,
    pub muted: Color32,
    pub box_label: Color32,
    pub green: Color32,
    pub amber: Color32,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub border: Color32,
    pub border_visible: Color32,
    pub text_disabled: Color32,
    pub text_secondary: Color32,
    pub text_primary: Color32,
    pub text_display: Color32,
    pub segment_empty: Color32,
    /// Vermelho de sinal: só para interrupções (STOP, erro, destrutivo). Nunca decorativo.
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    /// Selo do canal experimental (LarpCity Neo).
    pub experimental: Color32,
    /// Hiperlinks.
    pub link: Color32,
    /// Tons dos indicadores de referência da Home (FPS, renderização, memória): mais escuros no
    /// tema claro para manter o contraste.
    pub metric_green: Color32,
    pub metric_blue: Color32,
    pub metric_purple: Color32,
}


impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                dark: true,
                bg: Color32::from_rgb(0, 0, 0),
                surface: Color32::from_rgb(17, 17, 17),
                surface_raised: Color32::from_rgb(26, 26, 26),
                border: Color32::from_rgb(34, 34, 34),
                border_visible: Color32::from_rgb(51, 51, 51),
                text_disabled: Color32::from_rgb(102, 102, 102),
                text_secondary: Color32::from_rgb(153, 153, 153),
                text_primary: Color32::from_rgb(232, 232, 232),
                text_display: Color32::from_rgb(255, 255, 255),
                segment_empty: Color32::from_rgb(34, 34, 34),
                accent: Color32::from_rgb(215, 25, 33),
                success: Color32::from_rgb(19, 249, 192),
                warning: Color32::from_rgb(212, 168, 67),
                experimental: Color32::from_rgb(255, 106, 0),
                link: Color32::from_rgb(91, 155, 246),
                metric_green: Color32::from_rgb(61, 220, 110),
                metric_blue: Color32::from_rgb(55, 160, 255),
                metric_purple: Color32::from_rgb(165, 115, 255),
            },
            ThemeMode::Light => Self {
                dark: false,
                bg: Color32::from_rgb(238, 238, 238),
                surface: Color32::from_rgb(255, 255, 255),
                surface_raised: Color32::from_rgb(240, 240, 240),
                border: Color32::from_rgb(212, 212, 212),
                border_visible: Color32::from_rgb(158, 158, 158),
                text_disabled: Color32::from_rgb(108, 108, 108),
                text_secondary: Color32::from_rgb(68, 68, 68),
                text_primary: Color32::from_rgb(26, 26, 26),
                text_display: Color32::from_rgb(0, 0, 0),
                segment_empty: Color32::from_rgb(208, 208, 208),
                accent: Color32::from_rgb(215, 25, 33),
                success: Color32::from_rgb(0, 118, 89),
                warning: Color32::from_rgb(138, 97, 0),
                experimental: Color32::from_rgb(168, 68, 0),
                link: Color32::from_rgb(0, 122, 255),
                metric_green: Color32::from_rgb(18, 135, 62),
                metric_blue: Color32::from_rgb(20, 100, 200),
                metric_purple: Color32::from_rgb(112, 62, 205),
            },
        }
    }

    /// Cor do texto sobre um preenchimento `success` (botão verde, marcador de seleção):
    /// sempre o fundo do tema, que é o par de maior contraste com o acento.
    pub fn on_success(&self) -> Color32 {
        self.bg
    }

    /// A página About usa as mesmas superfícies da página Support/Preferências.
    /// O fundo externo é a superfície elevada; cartões internos usam a superfície comum.
    pub fn about_background(&self) -> Color32 {
        self.surface_raised
    }

    pub fn about_surface(&self) -> Color32 {
        self.surface
    }

    /// Fundo dos links de repositório na página Sobre, sem alterar o tema global.
    pub fn about_repository_surface(&self) -> Color32 {
        if self.dark { Color32::from_rgb(34, 34, 34) } else { self.bg }
    }

    pub fn about_repository_hover_surface(&self) -> Color32 {
        if self.dark { Color32::from_rgb(43, 43, 43) } else { self.surface_raised }
    }

    /// Cor do "visto" desenhado sobre o marcador de seleção `success` dos cartões.
    pub fn check_ink(&self) -> Color32 {
        if self.dark { Color32::BLACK } else { Color32::WHITE }
    }

    /// Véu atrás de diálogos modais.
    pub fn scrim(&self) -> Color32 {
        Color32::from_black_alpha(if self.dark { 204 } else { 150 })
    }

    /// Véu atrás do overlay de instalação (mais denso que o dos diálogos).
    pub fn scrim_strong(&self) -> Color32 {
        Color32::from_black_alpha(if self.dark { 224 } else { 176 })
    }

    /// Preenchimento de texto selecionado.
    pub fn selection_fill(&self) -> Color32 {
        if self.dark { Color32::from_white_alpha(40) } else { Color32::from_black_alpha(30) }
    }
}

/// Resolve exact dark-theme colors and semantic equivalents for the light theme.
pub fn home_hero_colors(pal: &Palette) -> HomeHeroColors {
    if pal.dark {
        HomeHeroColors {
            text: Color32::from_rgb(242, 244, 243),
            muted: Color32::from_rgb(180, 185, 182),
            box_label: Color32::from_rgb(213, 218, 215),
            green: Color32::from_rgb(31, 245, 166),
            amber: Color32::from_rgb(255, 200, 87),
        }
    } else {
        HomeHeroColors {
            text: pal.text_primary,
            muted: pal.text_secondary,
            box_label: pal.text_secondary,
            green: pal.success,
            amber: pal.warning,
        }
    }
}

/// Texto/ícone branco sobre `accent` (botão de interrupção) — o vermelho é igual nos dois temas.
pub const ON_ACCENT: Color32 = Color32::WHITE;

/// Cores de marca de terceiros. Não mudam com o tema.
pub mod brand {
    use eframe::egui::Color32;
    /// Vermelho AMD (filtro de hardware).
    pub const AMD: Color32 = Color32::from_rgb(232, 30, 42);
    /// Verde NVIDIA (filtro de hardware).
    pub const NVIDIA: Color32 = Color32::from_rgb(118, 185, 0);
}

/// Cores da arte dos cartões de projeto (carrossel da Home). Os cartões são sempre desenhados
/// sobre imagens escuras, por isso estas cores **não** seguem o tema.
pub mod card_art {
    use eframe::egui::Color32;

    /// Nome do projeto sobre a arte (branco levemente frio).
    pub const TITLE_INK: Color32 = Color32::from_rgb(244, 244, 248);
    /// "XS" do MiniXS.
    pub const MINIXS_ACCENT: Color32 = Color32::from_rgb(20, 125, 255);
    /// "Neo" do LarpCity Neo: miolo claro e brilho violeta.
    pub const NEO_INK: Color32 = Color32::from_rgb(238, 228, 255);
    pub const NEO_GLOW_RGB: (u8, u8, u8) = (150, 80, 255);

    /// Contorno do cartão por estado.
    pub const BORDER_IDLE: Color32 = Color32::from_rgb(55, 55, 62);
    pub const BORDER_HOVER: Color32 = Color32::from_rgb(145, 150, 158);
    pub const BORDER_SELECTED: Color32 = Color32::from_rgb(236, 238, 244);
    /// Cantoneiras do cartão selecionado.
    pub const SELECT_CORNER_INK: Color32 = Color32::from_rgb(246, 248, 250);

    /// Selo "instalado": traço claro sobre disco quase preto e translúcido.
    pub const INSTALLED_INK: Color32 = Color32::from_rgb(214, 215, 224);
    pub const INSTALLED_FILL_RGBA: (u8, u8, u8, u8) = (8, 12, 14, 210);

    /// Rótulo de hardware abaixo do selo.
    pub const HARDWARE_LABEL: Color32 = Color32::from_rgb(225, 226, 232);

    /// Selos de canal por projeto: (preenchimento, tinta do texto).
    pub const BADGE_DARK_INK: Color32 = Color32::from_rgb(18, 14, 8);
    pub const BADGE_LARPCITY: (Color32, Color32) = (Color32::from_rgb(85, 48, 196), Color32::WHITE);
    pub const BADGE_AMBER: (Color32, Color32) = (Color32::from_rgb(232, 147, 10), BADGE_DARK_INK);
    pub const BADGE_GREEN: (Color32, Color32) = (Color32::from_rgb(37, 196, 90), BADGE_DARK_INK);
    pub const BADGE_MINIXS: (Color32, Color32) = (Color32::from_rgb(10, 124, 204), Color32::WHITE);
}

/// Mistura linear de duas cores (`t` = 0 devolve `a`, 1 devolve `b`). Usada para hover/pressionado.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// A mesma cor com outro alfa (0–255), sem pré-multiplicar. Para fundos e contornos translúcidos.
pub fn tint(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Cor atenuada quando o controle está desabilitado.
pub fn faded(color: Color32, enabled: bool) -> Color32 {
    if enabled { color } else { color.gamma_multiply(0.55) }
}

#[cfg(test)]
mod about_surface_tests {
    use super::{home_canvas_background, Palette, ThemeMode};

    #[test]
    fn about_page_reuses_the_standard_preferences_surfaces() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let palette = Palette::for_mode(mode);
            assert_eq!(palette.about_background(), palette.surface_raised);
            assert_eq!(palette.about_surface(), palette.surface);
            let expected = if mode == ThemeMode::Dark {
                eframe::egui::Color32::from_rgb(34, 34, 34)
            } else { palette.bg };
            assert_eq!(palette.about_repository_surface(), expected);
            if mode == ThemeMode::Dark {
                assert_eq!(palette.about_repository_hover_surface(), eframe::egui::Color32::from_rgb(43, 43, 43));
            } else {
                assert_eq!(palette.about_repository_hover_surface(), palette.surface_raised);
            }
        }
    }

    #[test]
    fn custom_background_base_color_for_both_themes() {
        assert_eq!(home_canvas_background(true), eframe::egui::Color32::BLACK);
        assert_eq!(home_canvas_background(false), eframe::egui::Color32::from_rgb(238, 238, 238));
    }

    #[test]
    fn home_filter_colors_match_the_compact_home_reference() {
        use super::{
            HOME_FILTER_ACTIVE, HOME_FILTER_BORDER,
            HOME_FILTER_MUTED, HOME_FILTER_TRACK_BG,
        };
        assert_eq!(HOME_FILTER_TRACK_BG, eframe::egui::Color32::from_rgb(17, 19, 18));
        assert_eq!(HOME_FILTER_BORDER, eframe::egui::Color32::from_rgb(42, 45, 44));
        assert_eq!(HOME_FILTER_MUTED, eframe::egui::Color32::from_rgb(138, 143, 140));
        assert_eq!(HOME_FILTER_ACTIVE, eframe::egui::Color32::from_rgb(31, 245, 166));
    }
}

pub(crate) const PANEL_MINT: Color32 = Color32::from_rgb(19, 249, 191);
pub(crate) const PANEL_INK: Color32 = Color32::from_rgb(4, 18, 12);
pub(crate) const METRIC_BLUE: Color32 = Color32::from_rgb(55, 160, 255);
pub(crate) const METRIC_PURPLE: Color32 = Color32::from_rgb(165, 115, 255);

impl Palette {
    pub(crate) fn performance(mut self) -> Self {
        if self.dark {
            self.success = PANEL_MINT;
        }
        self
    }
}

/// StivenLVDK hardware badge, matching the upstream overlay accent.
pub const STIVEN_PINK: Color32 = Color32::from_rgb(255, 46, 136);
