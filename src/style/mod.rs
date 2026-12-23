//! # RunnerAuto Style 2.0
//!
//! **Fonte única de toda a aparência do app.** Linguagem inspirada na Nothing: monocromática,
//! tipográfica, industrial. Nenhuma tela escreve cor, tamanho de fonte, raio ou margem soltos:
//! tudo vem daqui (um teste em `style::audit` falha se alguém reintroduzir valores soltos).
//!
//! | Módulo | O que concentra |
//! | --- | --- |
//! | [`color`] | paleta semântica escuro/claro, cores de marca, arte dos cartões, `mix`/`tint`/`faded` |
//! | [`typography`] | famílias, escala de tamanhos (`FS_*`), espaçamento de letras (`LS_*`), instalação das fontes |
//! | [`metrics`] | espaçamento (`SP_*`), alturas, raios, traços, tamanho da janela |
//! | [`layout`] | margens da página, molduras, alinhamento, pontos de quebra, geometria do carrossel |
//! | [`theme`] | `apply_theme`: traduz tudo acima para o `egui::Style` global |
//! | [`icons`] | conjunto fechado de ícones geométricos |
//! | [`widgets`] | botões, abas, switch, segmentado, select, marcadores, linhas de dado, modal… |
//!
//! Tudo é reexportado de forma plana: use `style::SP_MD`, `style::mono(..)`, `style::button(..)`.
//! Guia completo, com tabelas de valores: `docs/development/RUNNERAUTO-STYLE.md`.

pub mod svg_icon;
pub mod mock_icons;
mod color;
pub mod glow;
pub mod flags;
pub mod icons;
pub mod layout;
pub mod metrics;
pub mod theme;
pub mod typography;
pub mod widgets;

pub use color::*;
pub use icons::Icon;
pub use layout::*;
pub use metrics::*;
pub use theme::*;
pub use typography::*;
pub use widgets::*;
pub(crate) mod preset;

pub(crate) mod installed;

pub(crate) mod bench;
