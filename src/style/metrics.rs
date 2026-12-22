//! # Medidas do RunnerAuto Style
//!
//! Espaçamento, alturas, raios, traços e dimensões da janela. Nada de números soltos nas telas:
//! se uma medida se repete, ela mora aqui.
//!
//! ## Regra de ouro
//! Controles interativos e marcadores são **pílulas** (raio = metade da altura). Cartões e
//! painéis têm cantos de [`RADIUS_CARD`].

// ───────────────────────────── espaçamento (base 8 px) ─────────────────────────────
pub const SP_XS: f32 = 4.0;
pub const SP_SM: f32 = 8.0;
pub const SP_MD: f32 = 16.0;
pub const SP_LG: f32 = 24.0;
pub const SP_XL: f32 = 32.0;
pub const SP_2XL: f32 = 48.0;

/// Meio passo da escala, para respiros entre linhas muito próximas.
pub const SP_HALF: f32 = 2.0;
/// Espaço entre ícone e texto dentro de botões, abas e linhas.
pub const SP_ICON_GAP: f32 = 6.0;

// ───────────────────────────── alturas e formas ─────────────────────────────
pub const STYLE_NAME: &str = "RunnerAuto Style 2.0";
/// Botão padrão e controle segmentado.
pub const CONTROL_HEIGHT: f32 = 32.0;
/// Botão em listas e cartões densos.
pub const CONTROL_HEIGHT_DENSE: f32 = 28.0;
/// Marcadores (chips e badges): AMD RADEON, ATIVO, JOGO NÃO CONFIGURADO, Principal…
pub const MARKER_HEIGHT: f32 = 22.0;
/// Aba de navegação (cabeçalho e Preferências).
pub const TAB_HEIGHT: f32 = 36.0;
/// Folga horizontal de cada lado do conteúdo (ícone + texto) de uma aba: igual nos dois lados.
pub const TAB_PAD_X: f32 = 12.0;
/// Ícone de aba e espaço entre ícone e texto.
pub const TAB_ICON_SIZE: f32 = 20.0;
/// Ícone Ko-fi no cabeçalho: um passo acima dos demais utilitários.
pub const KOFI_HEADER_ICON_SIZE: f32 = 22.0;
pub const TAB_ICON_GAP: f32 = 10.0;
/// Interruptor (switch): trilho de 44×24 e área clicável de 28 px de altura.
/// Altura útil do slider (o puxador circular mede ~altura / 1,25) e espessura do trilho.
pub const SLIDER_HEIGHT: f32 = 16.0;
pub const SLIDER_RAIL_HEIGHT: f32 = 4.0;
pub const SWITCH_WIDTH: f32 = 44.0;
pub const SWITCH_HEIGHT: f32 = 24.0;
pub const SWITCH_HIT_HEIGHT: f32 = 28.0;
/// Logo "RA" do cabeçalho (sem fundo, recortada nas letras): altura e proporção largura/altura da arte.
pub const HEADER_LOGO_HEIGHT: f32 = 28.0;
pub const HEADER_LOGO_ASPECT: f32 = 355.0 / 145.0;
/// Largura da logo do cabeçalho.
pub const HEADER_LOGO_WIDTH: f32 = HEADER_LOGO_HEIGHT * HEADER_LOGO_ASPECT;
/// Botão só de ícone: área de toque quadrada.
pub const ICON_BUTTON_SIZE: f32 = 44.0;
/// Linha de dado (`stat_row`).
pub const STAT_ROW_HEIGHT: f32 = 24.0;
/// Variantes densa e compacta da linha de dado (painéis de métricas e de armazenamento).
pub const STAT_ROW_HEIGHT_DENSE: f32 = 26.0;
pub const STAT_ROW_HEIGHT_TIGHT: f32 = 22.0;
/// Campo de texto.
pub const FIELD_HEIGHT: f32 = 32.0;
/// Barra única do filtro da Home (gatilho / GPU / total).
pub const HOME_FILTER_BAR_HEIGHT: f32 = 64.0;
pub const HOME_FILTER_BAR_PAD_Y: f32 = 12.0;
pub const HOME_FILTER_TRACK_HEIGHT: f32 = 36.0;
pub const HOME_FILTER_SEGMENT_HEIGHT: f32 = 28.0;
/// Compatibilidade para usos legados do seletor segmentado.
pub const FILTER_HEIGHT: f32 = 36.0;
pub const FILTER_SEGMENT_HEIGHT: f32 = 28.0;
/// Cabeçalho recolhível das caixas de lista (OUTRAS VERSÕES, PRESET GRÁFICO) e seus itens.
pub const LIST_HEAD_HEIGHT: f32 = 30.0;
pub const LIST_ITEM_HEIGHT: f32 = 34.0;
/// Indicador de referência da Home (FPS, renderização…).
pub const METRIC_TILE_HEIGHT: f32 = 64.0;

// ───────────────────────────── página Support ─────────────────────────────
/// Recuo do cartão interno em relação ao painel que o contém sobre o wallpaper.
pub const SUPPORT_OUTER_MARGIN: f32 = SP_MD;
/// Largura da prévia da imagem de fundo (Preferências › Aparência).
pub const BACKGROUND_PREVIEW_WIDTH: f32 = 360.0;
/// Respiro interno do cartão Support, alinhado ao início do texto e do aviso legal.
pub const SUPPORT_CARD_PAD_X: f32 = 32.0;
pub const SUPPORT_CARD_PAD_Y: f32 = 32.0;
/// Geometria da composição de duas colunas no layout desktop.
pub const SUPPORT_CONTENT_MIN_HEIGHT: f32 = 382.0;
pub const SUPPORT_TOP_GAP: f32 = 24.0;
pub const SUPPORT_ROW_HEIGHT: f32 = 148.0;
pub const SUPPORT_FOOTER_GAP: f32 = 143.0;
pub const SUPPORT_LEFT_COLUMN_FRACTION: f32 = 0.57;
pub const SUPPORT_RIGHT_COLUMN_WIDTH: f32 = 212.0;
pub const SUPPORT_RIGHT_PAD: f32 = 5.0;
pub const SUPPORT_CUP_BOX: [f32; 2] = [96.0, 80.0];
pub const SUPPORT_CUP_FONT: f32 = 72.0;
pub const SUPPORT_CUP_BUTTON_GAP: f32 = 36.0;
pub const SUPPORT_TITLE_FONT: f32 = 25.0;
pub const SUPPORT_BODY_FONT: f32 = 13.0;
pub const SUPPORT_LEGAL_FONT: f32 = 10.5;

/// Selects: medidas únicas do seletor flutuante global (campo fechado compacto).
pub const SELECT_WIDTH: f32 = 156.0;
/// Select do cabeçalho, onde o espaço é menor.
pub const SELECT_WIDTH_HEADER: f32 = 204.0;
pub const SELECT_HEIGHT: f32 = 24.0;
pub const SELECT_FONT: f32 = super::typography::FS_11;

// ───────────────────────────── raios ─────────────────────────────
/// Cartões, painéis e diálogos.
pub const RADIUS_CARD: f32 = 16.0;
/// Widgets nativos do egui (botão simples, DragValue, itens de lista): pílula para ~24 px.
pub const WIDGET_RADIUS: f32 = 12.0;
/// Superfícies secundárias: caixas de lista, notificações, tiles de métrica.
pub const RADIUS_SURFACE: f32 = 12.0;
/// Painel de diagnóstico e faixas de estado.
pub const RADIUS_BANNER: f32 = 10.0;
/// Janela do overlay de instalação e tiles de gráfico.
pub const RADIUS_OVERLAY: f32 = 14.0;
/// Itens de lista e menus.
pub const RADIUS_ROW: f32 = 8.0;
/// Raio de pílula para uma altura qualquer.
pub fn pill(height: f32) -> f32 {
    height / 2.0
}

// ───────────────────────────── traços ─────────────────────────────
/// Contorno e divisores padrão (1 px lógico).
pub const STROKE_HAIRLINE: f32 = 1.0;
/// Traço de ícones e foco forte.
pub const STROKE_STRONG: f32 = 1.5;
/// Folga entre um controle e o anel de foco.
pub const FOCUS_RING_GAP: f32 = 2.0;

// ───────────────────────────── janela ─────────────────────────────
/// Tamanho inicial e mínimo da janela principal.
pub const WINDOW_SIZE: [f32; 2] = [1240.0, 840.0];
pub const WINDOW_MIN_SIZE: [f32; 2] = [320.0, 300.0];
