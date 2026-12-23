use crate::{style, RunnerAutoApp, Screen};
use egui::{Align, Align2, Color32, Frame, Layout, RichText, Stroke, Ui, Vec2};

impl RunnerAutoApp {
    pub(super) fn draw_quick_guide(&mut self, ctx: &egui::Context, escape: bool) {
        let first = !self.config.welcome_seen;
        let focus = !self.guide_visible;
        self.guide_visible = true;
        let screen = ctx.screen_rect();
        let pal = self.pal;
        let width = (screen.width() - 32.).clamp(240., if first { 880. } else { 660. });
        let pad = if width < 620. { 16. } else { 34. };
        let inner = width - 2. * pad;
        let accent = if pal.dark {
            Color32::from_rgb(26, 232, 188)
        } else {
            pal.success
        };
        let mut skip = escape;
        let mut start = false;
        egui::Area::new("guide_scrim".into())
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(
                    r,
                    0.,
                    Color32::from_black_alpha(if pal.dark { 186 } else { 120 }),
                );
            });
        egui::Area::new("first_access_guide".into()).order(egui::Order::Foreground)
            .default_size(Vec2::new(width,screen.height()-32.)).anchor(Align2::CENTER_CENTER,Vec2::ZERO).movable(false)
            .show(ctx, |ui| {
                Frame::none().fill(if pal.dark {Color32::from_rgb(14,18,22)} else {pal.surface})
                    .stroke(Stroke::new(1.0_f32,pal.border_visible)).rounding(28.).shadow(egui::epaint::Shadow { offset: Vec2::new(0.,12.), blur:38., spread:2., color:Color32::from_black_alpha(105) }).inner_margin(pad)
                    .show(ui,|ui| {
                        ui.set_width(inner); ui.set_max_height((screen.height()-2.*pad-32.).max(100.));
                        egui::ScrollArea::vertical().id_salt("guide_content").max_height((screen.height()-2.*pad-32.).max(100.))
                            .show(ui,|ui| {
                                ui.spacing_mut().item_spacing.y=0.;
                                if first {Frame::none().rounding(16.).stroke(Stroke::new(1.0_f32,accent.gamma_multiply(0.7)))
                                    .inner_margin(egui::Margin::symmetric(14.,6.)).show(ui,|ui|{
                                        ui.label(RichText::new(self.tr("PRIMEIRO ACESSO · GUIA RÁPIDO","FIRST VISIT · QUICK GUIDE","PRIMER ACCESO · GUÍA RÁPIDA")).font(style::mono(11.)).extra_letter_spacing(1.).color(accent));
                                    });
                                ui.add_space(10.);
                                ui.label(RichText::new(self.tr("Bem-vindo ao RunnerAuto","Welcome to RunnerAuto","Te damos la bienvenida a RunnerAuto")).font(style::sans_medium(if inner>640. {34.} else {24.})).color(pal.text_display));
                                ui.add_space(8.);
                                ui.label(RichText::new(self.tr("Instale, configure e jogue em poucos cliques. Estes atalhos deixam tudo mais rápido.","Install, configure and play in a few clicks. These shortcuts make it even faster.","Instala, configura y juega en pocos clics. Estos atajos agilizan cada paso.")).font(style::sans(14.)).color(pal.text_secondary));
                                ui.add_space(24.);
                                }
                                if first && inner>=710. {
                                    ui.spacing_mut().item_spacing.x=18.;
                                    ui.columns(2,|cols|{
                                        self.guide_card(&mut cols[0],false,accent);
                                        self.guide_card(&mut cols[1],true,accent);
                                    });
                                } else {
                                    self.guide_card(ui,false,accent);
                                    if first {ui.add_space(12.); self.guide_card(ui,true,accent);}
                                }
                                ui.add_space(22.);
                                let stacked = inner<560.;
                                if stacked {self.guide_switch(ui,first);ui.add_space(12.);}
                                ui.allocate_ui_with_layout(Vec2::new(ui.available_width(),48.),Layout::right_to_left(Align::Center),|ui|{
                                    ui.spacing_mut().item_spacing.x=10.;
                                    let play=ui.add_sized([125.,44.],egui::Button::new(RichText::new(self.tr("COMEÇAR  →","START  →","EMPEZAR  →")).font(style::mono(12.)).color(if pal.dark {Color32::BLACK} else {Color32::WHITE})).fill(accent).rounding(24.));
                                    if focus {play.request_focus();}
                                    start=play.clicked();
                                    skip |= ui.add_sized([86.,44.],egui::Button::new(RichText::new(self.tr("PULAR","SKIP","OMITIR")).font(style::mono(12.)).color(pal.text_primary)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32,pal.border_visible)).rounding(24.)).clicked();
                                    if !stacked {ui.with_layout(Layout::left_to_right(Align::Center),|ui| self.guide_switch(ui,first));}
                                });
                            });
                    });
            });
        if start || skip {
            self.dismiss_guide();
            if start {
                self.screen = Screen::Home;
            }
            ctx.request_repaint();
        }
    }

    pub(super) fn open_guide(&mut self) {
        self.quick_guide_open = true;
        self.guide_manual = true;
        self.guide_visible = false;
    }

    pub(super) fn dismiss_guide(&mut self) {
        self.quick_guide_open = false;
        self.guide_visible = false;
        if !self.guide_manual && !self.config.welcome_seen {
            self.config.welcome_seen = true;
            self.store_guide();
        }
        self.guide_manual = false;
    }

    fn store_guide(&mut self) {
        if let Err(e) = crate::save_config_checked(&self.config) {
            self.error_dialog = Some(format!(
                "{}\n{e:#}",
                self.tr_source("Could not save settings.")
            ));
        }
    }

    fn guide_switch(&mut self, ui: &mut Ui, first: bool) {
        let mut hide = !self.config.show_shortcuts_screen;
        ui.horizontal(|ui| {
            let switch = style::toggle(ui, &self.pal, &mut hide);
            if switch.has_focus() {
                ui.painter()
                    .rect_stroke(switch.rect, 16., Stroke::new(1.0_f32, self.pal.success));
            }
            if switch.changed() {
                self.config.show_shortcuts_screen = !hide;
                self.store_guide();
            }
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.tr(
                        "Não mostrar mais esta tela",
                        "Don’t show this screen again",
                        "No volver a mostrar esta pantalla",
                    ))
                    .font(style::sans_medium(13.))
                    .color(self.pal.text_primary),
                );
                ui.label(
                    RichText::new(if first {
                        self.tr(
                            "Reative em Preferências › Comportamento ou no botão ?",
                            "Re-enable in Preferences › Behavior or use ?",
                            "Reactívala en Preferencias › Comportamiento o con ?",
                        )
                    } else {
                        self.tr(
                            "Reative em Preferências › Comportamento",
                            "Re-enable in Preferences › Behavior",
                            "Reactívala en Preferencias › Comportamiento",
                        )
                    })
                    .font(style::sans(11.))
                    .color(self.pal.text_secondary),
                );
            });
        });
    }

    pub(super) fn draw_startup_switch(&mut self, ui: &mut Ui) {
        style::row_card_frame(&self.pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 74.).max(95.));
                    ui.label(style::caps(
                        &self.pal,
                        self.tr(
                            "Mostrar tela de atalhos ao abrir",
                            "Show shortcuts screen on startup",
                            "Mostrar pantalla de atajos al abrir",
                        ),
                    ));
                    ui.label(style::body(
                        &self.pal,
                        self.tr(
                            "Exibe o guia de atalhos nas próximas aberturas do app.",
                            "Shows the shortcuts guide on subsequent launches.",
                            "Muestra la guía de atajos al volver a abrir la aplicación.",
                        ),
                    ));
                });
                if style::toggle(ui, &self.pal, &mut self.config.show_shortcuts_screen).changed() {
                    self.store_guide();
                }
            });
        });
    }

    pub(super) fn draw_shortcut_preferences(&mut self, ui: &mut Ui) {
        self.guide_card(ui, false, self.pal.success);
        ui.add_space(style::SP_MD);
        for (keys,label) in [
            ("Ctrl + D",self.tr("Mostrar ou ocultar o diagnóstico de layout","Toggle layout diagnostics","Mostrar u ocultar el diagnóstico de diseño")),
            ("Tab / Shift + Tab",self.tr("Avançar ou voltar entre controles","Move to the next or previous control","Avanzar o retroceder entre controles")),
            ("Enter / Space",self.tr("Acionar o botão, seletor ou interruptor em foco","Activate the focused button, selector or switch","Activar el botón, selector o interruptor enfocado")),
            ("?",self.tr("Botão do cabeçalho para rever o guia. O botão de informações abre Ajuda & Diagnóstico.","Header button for the guide. The information button opens Help & Diagnostics.","Botón de la cabecera para ver la guía. El botón de información abre Ayuda y diagnóstico.")),
        ]{
            ui.horizontal_wrapped(|ui|{ui.label(RichText::new(keys).font(style::mono(13.)).color(self.pal.success));ui.label(label);});
            ui.add_space(style::SP_SM);
        }
    }

    fn guide_card(&self, ui: &mut Ui, steps: bool, accent: Color32) {
        let pal = self.pal;
        let lines = if steps {
            [
                (
                    self.tr(
                        "Confira a pasta do jogo",
                        "Check the game folder",
                        "Comprueba la carpeta del juego",
                    ),
                    self.tr(
                        "Aponte a pasta que contém game_scarlett_master.exe.",
                        "Select the folder containing game_scarlett_master.exe.",
                        "Elige la carpeta que contiene game_scarlett_master.exe.",
                    ),
                ),
                (
                    self.tr(
                        "Instale um projeto",
                        "Install a project",
                        "Instala un proyecto",
                    ),
                    self.tr(
                        "Na tela inicial, escolha um card e clique no ícone de download.",
                        "On Home, choose a card and click the download icon.",
                        "En Inicio, elige una tarjeta y pulsa el icono de descarga.",
                    ),
                ),
                (
                    self.tr("Ajuste o perfil", "Adjust the profile", "Ajusta el perfil"),
                    self.tr(
                        "Em PERFIL, clique na engrenagem para editar os presets gráficos.",
                        "Under PROFILE, click the gear to edit graphics presets.",
                        "En PERFIL, pulsa el engranaje para editar los ajustes gráficos.",
                    ),
                ),
                (
                    self.tr("Jogar", "Play", "Jugar"),
                    self.tr(
                        "Clique em JOGAR no cabeçalho para iniciar o motor.",
                        "Click PLAY in the header to start the engine.",
                        "Pulsa JUGAR en la cabecera para iniciar el motor.",
                    ),
                ),
            ]
        } else {
            [
                (
                    "F",
                    self.tr(
                        "Abrir ou fechar os filtros de projetos",
                        "Toggle project filters",
                        "Abrir o cerrar los filtros de proyectos",
                    ),
                ),
                (
                    "← →",
                    self.tr(
                        "Navegar entre os cards da galeria com um card em foco",
                        "Move between gallery cards when a card has focus",
                        "Navegar por la galería con una tarjeta enfocada",
                    ),
                ),
                (
                    "Ctrl F",
                    self.tr(
                        "Buscar projetos na biblioteca, em Instalados",
                        "Search the library under Installed",
                        "Buscar proyectos en la biblioteca de Instalados",
                    ),
                ),
                (
                    "Esc",
                    self.tr(
                        "Fechar a busca, menus e janelas de diálogo",
                        "Close search, menus and dialogs",
                        "Cerrar la búsqueda, los menús y los diálogos",
                    ),
                ),
            ]
        };
        let w = ui.available_width();
        style::card_frame(&pal)
            .rounding(egui::Rounding::same(18.))
            .fill(if pal.dark {
                Color32::from_rgb(20, 26, 29)
            } else {
                pal.surface_raised
            })
            .stroke(Stroke::new(1.0_f32, pal.border))
            .inner_margin(egui::Margin::same(20.))
            .show(ui, |ui| {
                ui.set_width(w - 42.);
                ui.label(
                    RichText::new(if steps {
                        self.tr("PRIMEIROS PASSOS", "FIRST STEPS", "PRIMEROS PASOS")
                    } else {
                        self.tr(
                            "ATALHOS DO TECLADO",
                            "KEYBOARD SHORTCUTS",
                            "ATAJOS DE TECLADO",
                        )
                    })
                    .font(style::mono(11.))
                    .extra_letter_spacing(1.)
                    .color(pal.text_secondary),
                );
                ui.add_space(10.);
                for (n, (key, desc)) in lines.into_iter().enumerate() {
                    if n > 0 && !steps {
                        let r = ui.available_rect_before_wrap();
                        ui.painter()
                            .hline(r.x_range(), r.top(), Stroke::new(1.0_f32, pal.border));
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(w - 42., 65.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 10.;
                            ui.set_min_height(65.);
                            if steps {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::splat(29.), egui::Sense::hover());
                                ui.painter().circle_stroke(
                                    r.center(),
                                    14.,
                                    Stroke::new(1.0_f32, accent),
                                );
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    (n + 1).to_string(),
                                    style::mono(13.),
                                    accent,
                                );
                            } else {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(96., 32.),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 5.;
                                        ui.set_min_width(96.);
                                        for k in key.split_whitespace() {
                                            let (r, _) = ui.allocate_exact_size(
                                                Vec2::new(
                                                    if k.len() > 1 && k.is_ascii() {
                                                        46.
                                                    } else {
                                                        32.
                                                    },
                                                    31.,
                                                ),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect(
                                                r,
                                                8.,
                                                if pal.dark {
                                                    Color32::from_rgb(30, 40, 42)
                                                } else {
                                                    pal.surface
                                                },
                                                Stroke::new(1.0_f32, pal.border_visible),
                                            );
                                            ui.painter().text(
                                                r.center(),
                                                Align2::CENTER_CENTER,
                                                k,
                                                style::mono(13.),
                                                pal.text_primary,
                                            );
                                        }
                                    },
                                );
                            }
                            if !steps {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(desc)
                                            .font(style::sans(13.))
                                            .color(pal.text_primary),
                                    )
                                    .wrap(),
                                );
                                return;
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(key)
                                        .font(style::sans_medium(14.))
                                        .color(pal.text_display),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(desc)
                                            .font(style::sans(13.))
                                            .color(pal.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                        },
                    );
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiLocale, UserConfig};
    #[test]
    fn guide_migrates_and_round_trips() {
        let mut legacy = serde_json::to_value(UserConfig::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("welcome_seen");
        legacy
            .as_object_mut()
            .unwrap()
            .remove("show_shortcuts_screen");
        let mut config: UserConfig = serde_json::from_value(legacy).unwrap();
        assert!(!config.welcome_seen);
        assert!(config.show_shortcuts_screen);
        config.show_shortcuts_screen = false;
        config.welcome_seen = true;
        let loaded: UserConfig =
            serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();
        assert!(loaded.welcome_seen && !loaded.show_shortcuts_screen);
    }
    #[test]
    fn guide_layout_and_dismissal() {
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig::default(), false);
        for first in [true, false] {
            app.config.welcome_seen = !first;
            app.config.show_shortcuts_screen = false;
            for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
                app.locale = locale;
                for (w, h) in [(1100., 720.), (1056., 691.), (540., 460.), (320., 300.)] {
                    app.open_guide();
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                    for i in 0..4 {
                        let out = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ctx| app.draw_quick_guide(ctx, i == 3),
                        );
                        if i == 2 {
                            let rect = ctx
                                .memory(|m| m.area_rect(egui::Id::new("first_access_guide")))
                                .unwrap();
                            assert!(screen.expand(1.).contains_rect(rect), "{rect:?} {screen:?}");
                            if w > 900. {
                                assert!(
                                    (rect.width() - if first { 880. } else { 660. }).abs() < 2.
                                );
                            }
                            if w > 800. {
                                let mut found = false;
                                for shape in out.shapes {
                                    if let egui::Shape::Text(t) = shape.shape {
                                        if t.galley
                                            .text()
                                            .contains(app.tr("COMEÇAR", "START", "EMPEZAR"))
                                        {
                                            found = true;
                                            assert!(shape
                                                .clip_rect
                                                .contains_rect(t.visual_bounding_rect()));
                                        }
                                    }
                                }
                                assert!(found);
                            }
                        }
                    }
                    assert!(!app.quick_guide_open);
                    assert_eq!(app.config.welcome_seen, !first);
                    assert!(!app.config.show_shortcuts_screen);
                }
            }
        }
    }
}
