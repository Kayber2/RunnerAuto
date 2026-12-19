use super::*;
use crate::home_panels::{metric_tile, Glyph};
fn number(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into())
}
impl RunnerAutoApp {
    fn compare_sessions(&self, ui: &mut egui::Ui, rows: &[Session]) {
        let Some(last) = rows.iter().rev().find(|r| r.capture_status == "completed") else {
            return;
        };
        if last.gpu.is_none()
            || [
                "graphics_preset",
                "resolution",
                "frame_generation",
                "upscaling",
            ]
            .iter()
            .any(|k| last.profile[*k].is_null())
        {
            return;
        }
        let mut seen = HashSet::new();
        let comparable: Vec<_> = rows
            .iter()
            .rev()
            .filter(|s| {
                s.capture_status == "completed"
                    && s.gpu == last.gpu
                    && s.profile == last.profile
                    && s.metrics.fps_average.is_some()
                    && seen.insert(&s.project_version)
            })
            .take(6)
            .collect();
        if comparable.len() < 2 {
            return;
        }
        ui.small(self.tr(
            "FPS médio por versão · última sessão com a mesma configuração",
            "Average FPS per version · latest session with matching settings",
            "FPS promedio por versión · última sesión con la misma configuración",
        ));
        let max = comparable
            .iter()
            .filter_map(|s| s.metrics.fps_average)
            .fold(1.0_f64, f64::max);
        for s in comparable.iter().rev() {
            let n = s.metrics.fps_average.unwrap_or_default();
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() * 0.35, 18.],
                    egui::Label::new(&s.project_version).truncate(),
                )
                .on_hover_text(&s.project_version);
                ui.add(
                    egui::ProgressBar::new((n / max) as f32)
                        .fill(self.pal.success)
                        .text(format!("{n:.1} FPS")),
                );
            });
        }
    }
    fn session_status(&self, s: &Session) -> &str {
        match s.capture_status.as_str() {
            "completed" => self.tr("Registrada", "Saved", "Guardada"),
            "recovered" => self.tr("Recuperada", "Recovered", "Recuperada"),
            "pending" => self.tr("Em andamento", "In progress", "En curso"),
            _ => self.tr("Interrompida", "Interrupted", "Interrumpida"),
        }
    }

    fn session_profile(&self, s: &Session) -> String {
        s.profile["graphics_preset"]
            .as_str()
            .map(|k| i18n::ui_text(self.locale, k))
            .unwrap_or_else(|| "—".into())
    }

    fn session_label(&self, s: &Session) -> String {
        format!(
            "{} · {} · {}\n{} · {} min {:02} s · {}",
            s.project_name,
            s.project_version,
            self.session_profile(s),
            s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M"),
            s.duration_seconds / 60,
            s.duration_seconds % 60,
            self.session_status(s)
        )
    }

    fn history_card(&self, ui: &mut egui::Ui, s: &Session) -> egui::Rect {
        let pal = self.pal;
        style::list_card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.;
            ui.label(RichText::new(format!("{} · {}", s.project_name, s.project_version))
                .font(style::sans_medium(style::FS_13_5)).color(pal.text_primary));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(s.timestamp.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string())
                    .font(style::sans(style::FS_12)).color(pal.text_secondary));
                ui.label(RichText::new(format!("{} min {:02} s", s.duration_seconds / 60, s.duration_seconds % 60))
                    .font(style::sans(style::FS_12)).color(pal.text_secondary));
                ui.colored_label(if s.capture_status == "completed" { pal.success } else { pal.warning }, self.session_status(s));
            });
            ui.label(RichText::new(self.session_profile(s)).font(style::sans_medium(style::FS_12)).color(pal.text_primary));
            ui.label(RichText::new(s.gpu.as_deref().unwrap_or("—")).font(style::sans(style::FS_12)).color(pal.text_secondary));
            let get = |k: &str| s.profile[k].as_str().unwrap_or("—");
            ui.label(RichText::new(format!("{} · {} · {} {}", get("resolution"), get("upscaling"), get("frame_generator"), get("frame_generation")))
                .font(style::sans(style::FS_12)).color(pal.text_secondary));
            ui.separator();
            let m = &s.metrics;
            let blue = if pal.dark { Color32::from_rgb(55, 160, 255) } else { Color32::from_rgb(20, 100, 200) };
            let purple = if pal.dark { Color32::from_rgb(165, 115, 255) } else { Color32::from_rgb(112, 62, 205) };
            let cells = [
                (self.tr("FPS médio", "Average FPS", "FPS promedio"), m.fps_average, "FPS", pal.success, 1),
                (self.tr("FPS máximo", "Max FPS", "FPS máximo"), m.fps_max, "FPS", pal.success, 1),
                ("1% Low", m.fps_1_percent_low, "FPS", blue, 1),
                (self.tr("Frametime", "Frame time", "Tiempo por cuadro"), m.frametime_average_ms, "ms", purple, 2),
                (self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"), m.vram_peak_mb.map(|v| v / 1024.), "GiB", purple, 1),
                (self.tr("RAM máxima", "Peak RAM", "RAM máxima"), m.ram_peak_mb.map(|v| v / 1024.), "GiB", blue, 1),
            ];
            let columns = if ui.available_width() >= 285. { 3 } else { 2 };
            for row in cells.chunks(columns) {
                ui.columns(columns, |cols| {
                    for (col, &(label, value, unit, color, decimals)) in cols.iter_mut().zip(row.iter()) {
                        col.label(RichText::new(label).font(style::sans(style::FS_10_5)).color(pal.text_secondary));
                        let value_text = value.map(|v| format!("{v:.decimals$} {unit}")).unwrap_or_else(|| "—".into());
                        col.label(RichText::new(value_text).font(style::sans_medium(style::FS_13_5))
                            .color(if value.is_some() { color } else { pal.text_secondary }));
                    }
                });
                ui.add_space(3.);
            }
        }).response.rect
    }

    pub(crate) fn draw_fps(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let card = self.selected_home_project;
        let root = folder(&self.config);
        self.fps.poll(storage::path(
            &root,
            vendor(self.gpu.vendor),
            card.memory_filter_id(),
        ));
        let mut p = self.config.monitor;
        ui.horizontal(|ui| {
            ui.label(style::caps(
                &pal,
                self.tr("MONITORAMENTO", "PERFORMANCE MONITOR", "MONITORIZACIÓN"),
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if style::icon_button(
                    ui,
                    &pal,
                    Icon::Gear,
                    self.tr(
                        "Opções do monitor",
                        "Monitor settings",
                        "Opciones del monitor",
                    ),
                    true,
                )
                .clicked()
                {
                    self.fps.settings = !self.fps.settings;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(cfg!(windows), |ui| {
                style::toggle_success(ui, &pal, &mut p.enabled);
            });
            ui.label(self.tr(
                "Monitorar desempenho",
                "Monitor performance",
                "Monitorizar rendimiento",
            ));
        });
        if !cfg!(windows) {
            ui.small(self.tr(
                "Captura disponível no Windows x64.",
                "Capture requires Windows x64.",
                "Captura disponible en Windows x64.",
            ));
        }
        if self.fps.settings {
            style::row_card_frame(&pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.checkbox(&mut p.live, self.tr("Exibir FPS ao vivo", "Show live FPS", "Mostrar FPS en vivo"));
                ui.checkbox(&mut p.memory, self.tr("Capturar RAM e VRAM", "Capture RAM and VRAM", "Capturar RAM y VRAM"));
                ui.checkbox(&mut p.recover, self.tr("Recuperar sessões interrompidas", "Recover interrupted sessions", "Recuperar sesiones interrumpidas"));
                ui.small(self.tr("Limite por projeto e fabricante", "Limit per project and vendor", "Límite por proyecto y fabricante"));
                ui.horizontal_wrapped(|ui| {
                    for n in [30, 100, 500, 0] {
                        ui.selectable_value(&mut p.limit, n, if n == 0 {
                            self.tr("Sem limite", "Unlimited", "Sin límite").to_string()
                        } else { n.to_string() });
                    }
                });
                ui.small(self.tr(
                    "Opções aplicadas na próxima partida. O limite remove as sessões mais antigas ao salvar.",
                    "Options apply next game. Saving removes older sessions above the limit.",
                    "Opciones para la próxima partida. Al guardar se eliminan las sesiones más antiguas que superen el límite.",
                ));
                ui.small(display_path(&root));
                if style::button_dense(
                    ui, &pal, self.tr("Pasta de monitoramento", "Monitoring folder", "Carpeta de monitorización"),
                    BtnKind::Secondary, Icon::Folder, true,
                ).clicked() {
                    if let Err(e) = create_and_open_folder(&root) {
                        self.fps.notice = Some(Event::Error(e.to_string()));
                    }
                }
                #[cfg(windows)]
                if style::button_dense(
                    ui, &pal, self.tr("Instalar / reparar e testar ETW", "Install / repair and test ETW", "Instalar / reparar y probar ETW"),
                    BtnKind::Secondary, Icon::Gear,
                    !self.game_workload_active() && !self.fps.jobs.iter().any(|j| !j.is_finished()),
                ).clicked() {
                    let dir = root.clone();
                    self.fps.notice = None;
                    self.fps.run(move || {
                        let _lock = storage::lock(&dir)?;
                        windows::repair(&dir)?;
                        Ok(Event::Repair)
                    });
                }
            });
        }
        if p != self.config.monitor {
            let old = std::mem::replace(&mut self.config.monitor, p);
            if let Err(e) = save_config_checked(&self.config) {
                self.config.monitor = old;
                self.fps.notice = Some(Event::Error(e.to_string()));
            } else if !p.enabled {
                self.fps.finish(true);
            }
        }
        match &self.fps.notice {
            Some(Event::Error(e)) => {
                ui.colored_label(
                    pal.warning,
                    self.tr(
                        "Falha no monitor. Confira os arquivos e as permissões ETW.",
                        "Monitor failed. Check files and ETW permissions.",
                        "Error del monitor. Comprueba los archivos y permisos ETW.",
                    ),
                );
                ui.small(e);
            }
            Some(Event::Repair) => {
                ui.colored_label(
                    pal.success,
                    self.tr(
                        "PresentMon verificado e teste ETW concluído.",
                        "PresentMon verified and ETW test passed.",
                        "PresentMon verificado y prueba ETW completada.",
                    ),
                );
            }
            Some(Event::Empty) => {
                ui.small(self.tr(
                    "Sem quadros suficientes na última tentativa.",
                    "Insufficient frames in the last attempt.",
                    "No hubo suficientes fotogramas en el último intento.",
                ));
            }
            _ => {}
        }
        if self.fps.active.as_deref() == Some(card.memory_filter_id()) {
            ui.colored_label(
                pal.success,
                self.tr("Monitor ativo", "Monitor active", "Monitor activo"),
            );
        }
        let live = self
            .fps
            .live
            .as_ref()
            .filter(|(s, _)| s.project_id == card.memory_filter_id());
        if p.enabled || !self.fps.history.is_empty() || live.is_some() {
            if let Some((_, f)) = live {
                ui.colored_label(
                    pal.success,
                    format!(
                        "{} · {} FPS",
                        self.tr("AO VIVO", "LIVE", "EN VIVO"),
                        number(*f)
                    ),
                );
            } else {
                ui.label(style::caps(
                    &pal,
                    self.tr("ÚLTIMA SESSÃO", "LAST SESSION", "ÚLTIMA SESIÓN"),
                ));
            }
            if let Some(s) = live.map(|l| &l.0).or_else(|| self.fps.history.last()) {
                let m = &s.metrics;
                let size = egui::vec2(((ui.available_width() - 8.) / 2.).max(96.), 64.);
                let green = pal.success;
                let blue = if pal.dark {
                    Color32::from_rgb(55, 160, 255)
                } else {
                    Color32::from_rgb(20, 100, 200)
                };
                let purple = if pal.dark {
                    Color32::from_rgb(165, 115, 255)
                } else {
                    Color32::from_rgb(112, 62, 205)
                };
                let cells = [
                    (
                        Glyph::Bars,
                        self.tr("FPS médio", "Average FPS", "FPS promedio"),
                        m.fps_average,
                        "FPS",
                        green,
                    ),
                    (
                        Glyph::Bolt,
                        self.tr("FPS máximo", "Max FPS", "FPS máximo"),
                        m.fps_max,
                        "FPS",
                        green,
                    ),
                    (
                        Glyph::Monitor,
                        self.tr("1% Low", "1% Low", "1% Low"),
                        m.fps_1_percent_low,
                        "FPS",
                        blue,
                    ),
                    (
                        Glyph::Diamond,
                        self.tr("Frametime", "Frame time", "Tiempo por cuadro"),
                        m.frametime_average_ms,
                        "ms",
                        purple,
                    ),
                    (
                        Glyph::Chip,
                        self.tr("VRAM máxima", "Peak VRAM", "VRAM máxima"),
                        m.vram_peak_mb.map(|x| x / 1024.),
                        "GiB",
                        purple,
                    ),
                    (
                        Glyph::Cube,
                        self.tr("RAM máxima", "Peak RAM", "RAM máxima"),
                        m.ram_peak_mb.map(|x| x / 1024.),
                        "GiB",
                        blue,
                    ),
                ];
                for row in cells.chunks(2) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        for &(g, label, v, unit, color) in row {
                            let value = v.map(|x| {
                                if unit == "ms" {
                                    format!("{x:.2}")
                                } else {
                                    format!("{x:.1}")
                                }
                            });
                            metric_tile(
                                ui,
                                &pal,
                                size,
                                g,
                                label,
                                value.as_deref(),
                                unit,
                                color,
                                &s.capture_source,
                            );
                        }
                    });
                }
                ui.small(self.session_label(s));
                ui.small(format!(
                    "{} · {}",
                    s.gpu.as_deref().unwrap_or("—"),
                    s.capture_source
                ));
            } else if self.fps.loading {
                ui.spinner();
            } else {
                ui.small(self.tr(
                    "Nenhuma medição salva para este projeto.",
                    "No measurements saved for this project.",
                    "No hay mediciones guardadas para este proyecto.",
                ));
            }
        }
        egui::CollapsingHeader::new(self.tr(
            "Histórico de desempenho",
            "Performance history",
            "Historial de rendimiento",
        ))
        .id_salt(("fps", card.memory_filter_id()))
        .show(ui, |ui| {
            let rows = &self.fps.history;
            if rows.is_empty() {
                ui.small(self.tr(
                    "Sem sessões registradas.",
                    "No saved sessions.",
                    "Sin sesiones registradas.",
                ));
                return;
            }
            ui.small(self.tr(
                "Compare a mesma GPU, resolução, perfil e geração de quadros.",
                "Compare the same GPU, resolution, profile and frame generation.",
                "Compara la misma GPU, resolución, perfil y generación de fotogramas.",
            ));
            self.compare_sessions(ui, rows);
            // Cards can wrap to their natural height. Bound the work per frame
            // rather than assigning a fixed row height that clips narrow layouts.
            const PAGE_SIZE: usize = 5;
            let page_id = ui.make_persistent_id(("fps-history-page", card.memory_filter_id(), &root, vendor(self.gpu.vendor)));
            let pages = rows.len().div_ceil(PAGE_SIZE);
            let mut page = ui.data(|d| d.get_temp::<usize>(page_id).unwrap_or(0)).min(pages - 1);
            if pages > 1 {
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(page > 0, egui::Button::new(self.tr("Anterior", "Previous", "Anterior"))).clicked() {
                        page -= 1;
                    }
                    if ui.add_enabled(page + 1 < pages, egui::Button::new(self.tr("Avançar", "Next", "Siguiente"))).clicked() {
                        page += 1;
                    }
                    ui.small(format!("{}/{}", page + 1, pages));
                });
            }
            ui.data_mut(|d| d.insert_temp(page_id, page));
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(460.)
                .id_salt(("fps-history", page_id, page))
                .show(ui, |ui| {
                    for s in rows.iter().rev().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
                        self.history_card(ui, s);
                        ui.add_space(6.);
                    }
                });
        });
        ui.separator();
    }
}

#[cfg(test)]
#[test]
fn controls_render_in_three_locales() {
    let d = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: d.path().to_owned(),
            ..Default::default()
        },
        false,
    );
    app.fps.settings = true;
    assert!(app.config.monitor.enabled && app.config.monitor.live);
    for (locale, needle) in [
        (UiLocale::PtBr, "Exibir FPS ao vivo"),
        (UiLocale::En, "Show live FPS"),
        (UiLocale::Es, "Mostrar FPS en vivo"),
    ] {
        app.locale = locale;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(360., 950.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_col_info(ui));
            },
        );
        assert!(
            out.shapes.iter().any(
                |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text.contains(needle))
            ),
            "{needle}"
        );
        for obsolete in ["Referências do projeto", "Project references", "Referencias del proyecto", "benchmarks.json"] {
            assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.contains(obsolete))));
        }
        let folder_label = match locale {
            UiLocale::PtBr => "PASTA DE MONITORAMENTO",
            UiLocale::En => "MONITORING FOLDER",
            _ => "CARPETA DE MONITORIZACIÓN",
        };
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.to_uppercase() == folder_label)));
        app.fps.settings = false;
        let closed = ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360., 950.))),
            ..Default::default()
        }, |ctx| { egui::CentralPanel::default().show(ctx, |ui| app.draw_col_info(ui)); });
        assert!(!closed.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.to_uppercase() == folder_label)));
        app.fps.settings = true;
    }
}


#[cfg(test)]
#[test]
fn history_cards_keep_all_metrics_inside_their_dynamic_height() {
    let d = tempfile::tempdir().unwrap();
    let session = Session {
        session_id: "history-card".into(),
        timestamp: chrono::Utc::now(),
        runnerauto_version: env!("CARGO_PKG_VERSION").into(),
        project_id: "vodka".into(),
        project_name: "VODKA RDNA".into(),
        project_version: "v2026.12.19.12345".into(),
        gpu_vendor: "AMD".into(),
        gpu: Some("AMD Radeon RX 9060 XT".into()),
        driver_version: None,
        profile: serde_json::json!({
            "graphics_preset": "Runner FPS+", "resolution": "3840x2160",
            "upscaling": "fsr", "frame_generator": "xess", "frame_generation": "2x"
        }),
        process_id: 1, capture_source: "PresentMon / ETW".into(),
        capture_status: "completed".into(), duration_seconds: 149,
        metrics: metrics::Metrics {
            fps_average: Some(66.1), fps_max: Some(96.), fps_1_percent_low: Some(18.8),
            frametime_average_ms: Some(17.42), vram_peak_mb: Some(10.8 * 1024.),
            ram_peak_mb: Some(12.4 * 1024.), ..Default::default()
        },
    };
    for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
        for width in [260., 360., 560.] {
            let ctx = egui::Context::default();
            let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
                install_root: d.path().to_owned(), ..Default::default()
            }, false);
            app.locale = locale;
            let mut rect = egui::Rect::NOTHING;
            let out = ctx.run(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 950.))),
                ..Default::default()
            }, |ctx| egui::CentralPanel::default().show(ctx, |ui| {
                rect = app.history_card(ui, &session);
            }).inner);
            for needle in ["66.1 FPS", "96.0 FPS", "18.8 FPS", "17.42 ms", "10.8 GiB", "12.4 GiB"] {
                let shape = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == needle => Some(t),
                    _ => None,
                }).unwrap_or_else(|| panic!("missing {needle} at {width} {locale:?}"));
                let bounds = egui::Rect::from_min_size(shape.pos, shape.galley.size());
                assert!(rect.expand(1.).contains_rect(bounds), "{needle} {width} {locale:?} {bounds:?} outside {rect:?}");
            }
            assert!(rect.width() <= width);
        }
    }
}

#[cfg(test)]
#[test]
fn performance_switch_uses_theme_green_when_enabled() {
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let pal = Palette::for_mode(theme);
        for enabled in [false, true] {
            let ctx = egui::Context::default();
            let mut on = enabled;
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    style::toggle_success(ui, &pal, &mut on);
                });
            });
            assert_eq!(on, enabled);
            let green = out.shapes.iter().any(|s|
                matches!(&s.shape, egui::Shape::Rect(r) if r.fill == pal.success));
            assert_eq!(green, enabled, "switch color must follow its value");
        }
    }
}
