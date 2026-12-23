use super::*;

/// One display list for Installed and Storage. Keep the original adapter and
/// selection key for every action, including projects with two GPU variants.
pub(super) struct Row {
    pub project: HomeProjectCard,
    pub record: Installation,
    pub engine: Option<ExternalEngineInstallation>,
    pub key: String,
    pub active: bool,
}
impl RunnerAutoApp {
    pub(super) fn library_rows(&self) -> Vec<Row> {
        let mut engines = self.config.external_engine_installations.clone();
        dedupe_library_engine_records(&mut engines, self.config.active_engine_path.as_deref());
        let mut rows: Vec<_> = self
            .config
            .installations
            .iter()
            .enumerate()
            .map(|(index, r)| Row {
                project: port_manager::native_card(r.project),
                record: r.clone(),
                engine: None,
                key: local_larp_selection_key(&r.id),
                active: self.is_local_card_active(index),
            })
            .chain(engines.into_iter().map(|r| Row {
                project: r.project,
                record: external_engine_as_installation(&r, &self.config.install_root),
                key: external_engine_selection_key(&r),
                active: self.config.active_engine_path.as_ref() == Some(&r.path),
                engine: Some(r),
            }))
            .collect();
        rows.sort_by(|a, b| {
            b.record
                .installed_at
                .cmp(&a.record.installed_at)
                .then_with(|| a.project.label().cmp(b.project.label()))
                .then_with(|| a.key.cmp(&b.key))
        });
        rows
    }
}
use egui::{pos2, vec2, Align2, Id, Rect, Sense, Ui};
use style::installed as kit;
impl Row {
    fn peng(&self) -> bool {
        self.project == HomeProjectCard::PengVIn
    }
    fn target(&self) -> LibraryTarget {
        match &self.engine {
            Some(e) => LibraryTarget::ExternalEngine(e.path.clone()),
            None => LibraryTarget::LarpInstallation(self.record.id.clone()),
        }
    }
    fn author(&self, app: &RunnerAutoApp) -> String {
        let a = if self.peng() {
            app.tr("Equipe PengVIn", "PengVIn team", "Equipo PengVIn")
        } else {
            project_registry::author(self.project)
        };
        format!("{} {a}", app.tr("por", "by", "por"))
    }
}
enum Update {
    Native(ReleaseOption),
    Engine(GithubRelease),
}
impl RunnerAutoApp {
    fn row_update(&self, row: &Row) -> Option<Update> {
        if row.peng() {
            return None;
        }
        let r = &row.record;
        let update = if let Some(e) = &row.engine {
            if e.linked || r.gpu != self.gpu.vendor || !self.external_engine_supported(row.project)
            {
                return None;
            }
            Update::Engine(self.newest_engine(row.project, r.gpu)?.clone())
        } else {
            Update::Native(self.latest_for_install(r)?)
        };
        let rel = match &update {
            Update::Native(o) => &o.release,
            Update::Engine(e) => e,
        };
        (self.package_action(row.project, rel, Some(&r.version)) == Operation::Update)
            .then_some(update)
    }
    fn draw_library_path(&mut self, ui: &mut Ui, idle: bool) {
        let find = if self.locating() {
            self.tr("Buscando…", "Searching…", "Buscando…")
        } else {
            self.tr("Localizar", "Locate", "Localizar")
        };
        let change = self.tr("Alterar pasta", "Change folder", "Cambiar carpeta");
        let backup = if self.library_presets_open {
            self.tr("Cancelar", "Cancel", "Cancelar")
        } else {
            self.tr("Backup", "Backup", "Copia")
        };
        let w = ui.available_width()
            - kit::width(ui, find, Icon::Search)
            - kit::width(ui, change, Icon::None)
            - kit::width(ui, backup, Icon::None)
            - 24.;
        let full = self
            .config
            .game_root_dir
            .as_deref()
            .map(display_path)
            .unwrap_or_else(|| {
                self.tr("Não configurada", "Not configured", "Sin configurar")
                    .into()
            });
        let available = w.max(60.);
        let (rect, res) = ui.allocate_exact_size(vec2(available, 32.), Sense::hover());
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let mut name = full.clone();
        if p.layout_no_wrap(name.clone(), style::mono(13.), kit::FG())
            .size()
            .x
            > available
        {
            let n = (available / 8.) as usize;
            name = format!(
                "…{}",
                full.chars()
                    .skip(full.chars().count().saturating_sub(n.saturating_sub(2)))
                    .collect::<String>()
            );
        }
        p.text(
            rect.right_center() - vec2(0., 7.),
            Align2::RIGHT_CENTER,
            name,
            style::mono(11.),
            kit::FG(),
        );
        let configured = self.config.game_root_dir.is_some();
        p.text(
            rect.right_center() + vec2(0., 8.),
            Align2::RIGHT_CENTER,
            if available < 180. {
                self.tr("Pasta do jogo", "Game folder", "Carpeta del juego")
            } else {
                self.tr(
                    "Pasta do jogo · todos os projetos",
                    "Game folder · all projects",
                    "Carpeta del juego · todos los proyectos",
                )
            },
            style::sans(10.5),
            if configured { kit::GREEN() } else { kit::SUB() },
        );
        res.on_hover_text(full);
        if kit::pill(
            ui,
            find,
            Icon::Search,
            "",
            kit::FG(),
            idle && !self.locating(),
            false,
        )
        .clicked()
        {
            self.locate_game(ui.ctx());
        }
        if kit::button(ui, change, idle && !self.locating()) {
            let title = self.tr(
                "Selecione a pasta que contém game_scarlett_master.exe",
                "Select the folder containing game_scarlett_master.exe",
                "Seleccione la carpeta que contiene game_scarlett_master.exe",
            );
            if let Some(folder) =
                pick_game_folder_dialog(title, self.config.game_root_dir.as_deref())
            {
                self.set_global_game_root(folder);
            }
        }
        if kit::button(ui, backup, idle) {
            self.library_presets_open = !self.library_presets_open;
        }
    }
    pub(super) fn draw_installed_header(&mut self, ui: &mut Ui, count: usize, idle: bool) {
        let w = ui.available_width();
        let wrap = w < 1100.;
        let (r, _) = ui.allocate_exact_size(vec2(w, if wrap { 96. } else { 54. }), Sense::hover());
        kit::shell(
            ui,
            r,
            false,
            self.config.reduce_motion,
            Id::new("installed-top"),
        );
        let inner = Rect::from_min_max(r.min + vec2(20., 11.), r.max - vec2(11., 11.));
        let mut bar = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("inner")
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        bar.spacing_mut().item_spacing = vec2(8., 10.);
        bar.horizontal(|ui| {
            ui.set_height(32.);
            ui.spacing_mut().item_spacing.x = 0.;
            ui.label(
                RichText::new(self.tr("INSTALADOS", "INSTALLED PROJECTS", "INSTALADOS"))
                    .font(style::sans_medium(23.))
                    .extra_letter_spacing(1.)
                    .color(kit::GREEN()),
            );
            ui.add_space(14.);
            ui.label(
                RichText::new(count.to_string())
                    .font(style::doto(28.))
                    .color(kit::FG()),
            );
            ui.add_space(24.);
            let width = if wrap {
                ui.available_width()
            } else {
                (w * 0.21).clamp(180., 380.)
            };
            let hint = self.tr("Buscar projeto", "Search projects", "Buscar proyecto");
            let field = Frame::none()
                .fill(kit::BG())
                .rounding(16.)
                .stroke(Stroke::new(
                    1_f32,
                    if ui.memory(|m| m.has_focus(Id::new("library_port_filter"))) {
                        kit::GREEN()
                    } else {
                        kit::EDGE()
                    },
                ))
                .inner_margin(Margin::symmetric(16., 0.))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.library_query)
                            .id(Id::new("library_port_filter"))
                            .frame(false)
                            .text_color(kit::FG())
                            .hint_text(hint)
                            .font(style::sans(style::FS_12_5))
                            .desired_width(width - 32.)
                            .min_size(vec2(width - 32., style::CONTROL_HEIGHT))
                            .vertical_align(Align::Center),
                    )
                })
                .inner;
            if std::mem::take(&mut self.pending_focus_library_search) {
                field.request_focus();
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field.id) {
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(self.library_query.chars().count()),
                        )));
                    state.store(ui.ctx(), field.id);
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !ui.memory(|m| m.any_popup_open())
            {
                self.library_query.clear();
                field.surrender_focus();
            }
            if !wrap {
                ui.add_space(10.);
                ui.spacing_mut().item_spacing.x = 8.;
                self.draw_library_path(ui, idle);
            }
        });
        if wrap {
            bar.horizontal(|ui| {
                ui.set_height(32.);
                self.draw_library_path(ui, idle);
            });
        }
    }
    pub(super) fn installed_workspace(&mut self, ui: &mut Ui, rows: Vec<Row>) {
        let available = ui.available_size();
        let min_height = if self.library_presets_open {
            550.
        } else {
            440.
        };
        if available.x < 600. || available.y < min_height {
            egui::ScrollArea::both()
                .id_salt("compact-installed")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (rect, _) = ui
                        .allocate_exact_size(available.max(vec2(600., min_height)), Sense::hover());
                    let mut inner = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.workspace_body(&mut inner, rows);
                });
        } else {
            self.workspace_body(ui, rows);
        }
    }
    fn workspace_body(&mut self, ui: &mut Ui, mut rows: Vec<Row>) {
        let canvas = ui.available_rect_before_wrap();
        ui.painter().rect_filled(canvas, 0., kit::BG());
        let pad = (canvas.width() * 0.025).clamp(14., 40.);
        let w = canvas.width().min(1920.) - 2. * pad;
        let full =
            Rect::from_center_size(canvas.center(), vec2(w, (canvas.height() - 24.).max(1.)));
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("full")
                .max_rect(full)
                .layout(Layout::top_down(Align::Min)),
        );
        let ui = &mut page;
        ui.spacing_mut().item_spacing = vec2(8., 0.);
        ui.visuals_mut().override_text_color = Some(kit::FG());
        let idle = !self.working
            && !self.game_workload_active()
            && self.save_jobs.iter().all(|j| j.is_finished());
        self.selected_port_keys
            .retain(|k| rows.iter().any(|r| &r.key == k));
        if self.selected_home_project == HomeProjectCard::PengVIn && rows.iter().any(Row::peng) {
            for row in &mut rows {
                row.active = row.peng();
            }
        }
        let count = rows.len();
        self.draw_installed_header(ui, count, idle);
        ui.add_space(16.);
        let q = library_search_key(&self.library_query);
        rows.retain(|r| library_matches(r.project.label(), &q));
        if self.library_presets_open {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} / {count}", self.selected_port_keys.len()))
                        .font(style::mono(style::FS_11))
                        .color(kit::GREEN()),
                );
                if kit::button(
                    ui,
                    if q.is_empty() {
                        self.tr("Selecionar todos", "Select all", "Seleccionar todos")
                    } else {
                        self.tr(
                            "Selecionar visíveis",
                            "Select visible",
                            "Seleccionar visibles",
                        )
                    },
                    idle,
                ) {
                    self.selected_port_keys
                        .extend(rows.iter().map(|r| r.key.clone()));
                }
                if kit::button(ui, self.tr("Limpar", "Clear", "Limpiar"), idle) {
                    self.selected_port_keys.clear();
                }
                if kit::button(
                    ui,
                    self.tr("Exportar JSON", "Export JSON", "Exportar JSON"),
                    idle && !self.selected_port_keys.is_empty(),
                ) {
                    self.export_selected_ports_json();
                }
                if kit::button(
                    ui,
                    self.tr("Importar JSON", "Import JSON", "Importar JSON"),
                    idle,
                ) {
                    self.choose_port_bundle_import_file();
                }
            });
            ui.label(
                RichText::new(self.tr(
                    "Somente configurações. Saves e executáveis ficam de fora.",
                    "Settings only. Saves and executables are excluded.",
                    "Solo ajustes. Se excluyen partidas y ejecutables.",
                ))
                .color(kit::SUB()),
            );
            ui.add_space(8.);
        }
        let area = ui.available_rect_before_wrap();
        let h = (area.height() - 32.).max(1.);
        let narrow = w < 940.;
        let lw = if narrow {
            w
        } else {
            (w * 0.324).clamp(310., 400.)
        };
        let lh = if narrow {
            (h * 0.36).min(420.).min(145. * rows.len() as f32 + 64.)
        } else {
            h
        };
        let list = Rect::from_min_size(area.min, vec2(lw, lh));
        let right = Rect::from_min_max(
            if narrow {
                list.left_bottom() + vec2(0., 12.)
            } else {
                list.right_top() + vec2(24., 0.)
            },
            area.right_top() + vec2(0., h),
        );
        let prev = self.library_selected.clone();
        if !rows.iter().any(|r| r.key == prev) {
            self.library_selected = rows
                .iter()
                .find(|r| r.active)
                .or(rows.first())
                .map(|r| r.key.clone())
                .unwrap_or_default();
        }
        let mut left = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("list")
                .max_rect(list)
                .layout(Layout::top_down(Align::Min)),
        );
        left.set_clip_rect(ui.clip_rect().intersect(list));
        left.spacing_mut().item_spacing.y = 12.;
        kit::list(&mut left, self.config.reduce_motion, |ui| {
            for row in &rows {
                ui.push_id(&row.key, |ui| self.list_item(ui, row, narrow, idle));
            }
            let label = self.tr(
                "+ Instalar outro projeto no Catálogo",
                "+ Install another project from Catalog",
                "+ Instalar otro proyecto del Catálogo",
            );
            let (r, b) = ui.allocate_exact_size(
                vec2(ui.available_width(), 52.),
                if idle { Sense::click() } else { Sense::hover() },
            );
            let lit = b.has_focus() || (idle && b.hovered());
            ui.painter().extend(egui::Shape::dashed_line(
                &rounded_outline(r.shrink(1.), 16.),
                Stroke::new(1_f32, Color32::from_gray(if lit { 130 } else { 62 })),
                4.,
                4.,
            ));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                style::sans(14.),
                if lit { kit::FG() } else { kit::SUB() },
            );
            b.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, idle, label));
            if idle && b.clicked() {
                self.screen = Screen::Home;
            }
        });
        if let Some(row) = rows.iter().find(|r| r.key == self.library_selected) {
            if prev != row.key {
                let id = Id::new(("installed-details", row.key.clone()));
                ui.data_mut(|d| d.insert_temp(id.with("session"), false));
                ui.ctx().animate_bool_with_time(id, false, 0.);
            }
            kit::surface(ui, right, false);
            let mut detail = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("right.shrink(1.)")
                    .max_rect(right.shrink(1.))
                    .layout(Layout::top_down(Align::Min)),
            );
            detail.set_clip_rect(right.shrink(1.).intersect(ui.clip_rect()));
            let scroll = egui::ScrollArea::vertical()
                .id_salt(("installed-detail", &row.key))
                .auto_shrink([false, false]);
            let scroll = if prev != row.key {
                scroll.vertical_scroll_offset(0.)
            } else {
                scroll
            };
            scroll.show(&mut detail, |ui| {
                ui.push_id(&row.key, |ui| self.installed_card(ui, row, idle));
            });
        } else {
            ui.painter().text(
                right.center(),
                Align2::CENTER_CENTER,
                if count == 0 {
                    self.tr(
                        "Nenhuma instalação",
                        "No installations",
                        "Ninguna instalación",
                    )
                } else {
                    self.tr(
                        "Nenhum projeto encontrado.",
                        "No matching projects.",
                        "No se encontraron proyectos.",
                    )
                },
                style::sans(16.),
                kit::SUB(),
            );
        }
        ui.painter().text(
            area.left_bottom(),
            Align2::LEFT_BOTTOM,
            self.tr(
                "O RunnerAuto não hospeda nem distribui os arquivos originais do jogo.",
                "RunnerAuto does not host or distribute original game files.",
                "RunnerAuto no aloja ni distribuye los archivos originales del juego.",
            ),
            style::sans(12.),
            kit::SUB(),
        );
    }
    fn list_item(&mut self, ui: &mut Ui, row: &Row, narrow: bool, idle: bool) {
        let selected = self.library_selected == row.key;
        let tw = if narrow || ui.available_width() < 362. {
            96.
        } else {
            144.
        };
        let (r, b) = ui.allocate_exact_size(
            vec2(ui.available_width(), if tw == 144. { 136. } else { 118. }),
            Sense::click(),
        );
        if b.gained_focus() {
            b.scroll_to_me(None);
        }
        if !ui.is_rect_visible(r) {
            return;
        }
        kit::surface(ui, r.shrink(1.), selected);
        let art = Rect::from_center_size(
            pos2(r.left() + 12. + tw / 2., r.center().y),
            vec2(tw, tw * 0.75),
        );
        self.draw_project_card_art(ui, art, row.project);
        kit::light(ui, r.shrink(1.), self.config.reduce_motion, b.id);
        let x = art.right() + 14.;
        let p = ui.painter().with_clip_rect(
            Rect::from_min_max(pos2(x, r.top()), r.max - vec2(if self.library_presets_open { 48. } else { 9. }, 0.)).intersect(ui.clip_rect()),
        );
        let update = self.row_update(row).is_some();
        let mut y =
            r.center().y - 25. - (usize::from(update) + usize::from(row.active)) as f32 * 10.;
        for (s, font, c, step) in [
            (
                row.project.label().to_owned(),
                style::sans_medium(18.),
                kit::FG(),
                23.,
            ),
            (row.author(self), style::sans(13.), kit::SUB(), 25.),
            (row.record.version.clone(), style::mono(13.), kit::SUB(), 21.),
        ] {
            p.text(pos2(x, y), Align2::LEFT_CENTER, s, font, c);
            y += step;
        }
        if row.active {
            p.circle_filled(pos2(x + 5., y), 4.5, kit::GREEN());
            p.text(
                pos2(x + 15., y),
                Align2::LEFT_CENTER,
                self.tr("Ativo", "Active", "Activo"),
                style::sans(13.),
                kit::GREEN(),
            );
            y += 20.;
        }
        if update {
            p.text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                self.tr(
                    "Atualização disponível",
                    "Update available",
                    "Actualización disponible",
                ),
                style::sans(13.),
                kit::WARN(),
            );
        }
        if b.has_focus() {
            p.rect_stroke(r.shrink(3.), 18., Stroke::new(2_f32, kit::FG()));
        }
        let label = format!("{} · {}", row.project.label(), row.record.version);
        b.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, &label)
        });
        if self.library_presets_open {
            let mut checked = self.selected_port_keys.contains(&row.key);
            let cr = Rect::from_center_size(pos2(r.right() - 28., r.center().y), vec2(24., 24.));
            let mut check = ui.interact(cr, b.id.with("check"), Sense::click());
            if idle && check.clicked() {
                checked = !checked;
                check.mark_changed();
            }
            let shown = checked != (idle && b.clicked());
            let boxr = cr.shrink(2.);
            ui.painter().rect(
                boxr,
                6.,
                if shown { kit::GREEN() } else { Color32::TRANSPARENT },
                Stroke::new(
                    if check.has_focus() { 2_f32 } else { 1.5_f32 },
                    if shown || check.hovered() { kit::GREEN() } else { kit::SUB() },
                ),
            );
            if shown {
                let c = boxr.center();
                ui.painter().add(egui::Shape::line(
                    vec![c + vec2(-5., 0.), c + vec2(-1.5, 3.5), c + vec2(5., -3.5)],
                    Stroke::new(2_f32, kit::BG()),
                ));
            }
            check.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Checkbox, idle, checked, &label)
            });
            if idle && (check.changed() || b.clicked()) {
                if !check.changed() {
                    checked = !checked;
                }
                if checked {
                    self.selected_port_keys.insert(row.key.clone());
                } else {
                    self.selected_port_keys.remove(&row.key);
                }
            }
        } else if b.clicked() {
            self.library_selected = row.key.clone();
        }
        b.on_hover_text(label);
    }
    pub(super) fn installed_card(&mut self, ui: &mut Ui, row: &Row, idle: bool) {
        let r = &row.record;
        let project = row.project;
        let e = row.engine.as_ref();
        let adapter = project_registry::get(project);
        ui.spacing_mut().item_spacing.y = 0.;
        let w = ui.available_width();
        let pad = if w < 680. { 14. } else { 28. };
        let (hero, _) =
            ui.allocate_exact_size(vec2(w, (w * 0.34).clamp(220., (ui.ctx().screen_rect().height() * 0.32).clamp(220., 300.))), Sense::hover());
        self.hero_art(ui, hero, project);
        kit::fade(ui, hero);
        // Keep the shader fixed to the viewport as the cover scrolls under it.
        kit::light(
            ui,
            ui.clip_rect(),
            self.config.reduce_motion,
            ui.id().with("installed-panel"),
        );
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(hero));
        let origin = hero.left_bottom() + vec2(pad, -28.);
        let verified = !row.peng() && has_verified_integrity(&r.path);
        let mut status = Vec::new();
        if verified {
            status.push(self.tr(
                "Pacote verificado (SHA-256)",
                "Package verified (SHA-256)",
                "Paquete verificado (SHA-256)",
            ));
        }
        if row.active {
            status.push(self.tr("Projeto ativo", "Active project", "Proyecto activo"));
        }
        if e.is_some_and(|e| !e.executable.is_file()) {
            status.push(self.tr("Arquivos ausentes", "Files missing", "Archivos ausentes"));
        }
        let max_width = (w * 0.61 - pad).max(80.);
        let fit = |text: &str, font: egui::FontId, limit: f32| {
            let mut f = font;
            let measured = p.layout_no_wrap(text.into(), f.clone(), kit::FG()).size().x.max(1.);
            f.size *= (limit / measured).min(1.);
            f
        };
        p.text(
            origin - vec2(0., 70.),
            Align2::LEFT_CENTER,
            project.label(),
            fit(project.label(), style::sans_medium(34.), max_width),
            kit::FG(),
        );
        let author_rect = p.text(
            origin - vec2(0., 27.),
            Align2::LEFT_CENTER,
            row.author(self),
            fit(&row.author(self), style::sans(16.), max_width),
            kit::SUB(),
        );
        ui.interact(author_rect, ui.id().with("hero-author"), Sense::hover()).on_hover_text(row.author(self));
        let status_rect = p.text(
            origin,
            Align2::LEFT_CENTER,
            status.join(" · "),
            fit(&status.join(" · "), style::sans(13.), max_width),
            kit::GREEN(),
        );
        ui.interact(status_rect, ui.id().with("hero-status"), Sense::hover()).on_hover_text(status.join(" · "));
        let vr = p.text(
            hero.left_top() + vec2(pad, 26.),
            Align2::LEFT_CENTER,
            &r.version,
            fit(&r.version, style::mono(17.), max_width),
            kit::SUB(),
        );
        ui.interact(vr, ui.id().with("version"), Sense::hover())
            .on_hover_text(&r.version);
        Frame::none()
            .inner_margin(Margin::symmetric(pad, 18.))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                let update = self.row_update(row);
                let can_play = if row.peng() {
                    self.config.pengvin.linked()
                } else {
                    e.is_none_or(|v| {
                        v.executable.is_file()
                            && project.has_play_integration()
                            && (r.gpu == GpuVendor::Unknown
                                || project_registry::supports_gpu(project, r.gpu))
                            && (!matches!(
                                project,
                                HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk
                                    | HomeProjectCard::Clancy
                                    | HomeProjectCard::RadeonCity
                            ) || (r.gpu == self.gpu.vendor
                                && self.external_engine_supported(project)
                                && external_engine_installation_files_exist(v)))
                    })
                };
                let play = self.tr("Jogar", "Play", "Jugar");
                let up = self.tr("Atualizar", "Update", "Actualizar");
                let cache = self.tr("Limpar cache", "Clear cache", "Limpiar caché");
                let linked = e.is_some_and(|x| x.linked);
                let remove = if self.removing_id.as_ref() == Some(&r.id) {
                    Operation::removal(linked).ongoing(self.locale)
                } else if linked {
                    self.tr("Desvincular", "Unlink", "Desvincular")
                } else {
                    self.tr("Desinstalar", "Uninstall", "Desinstalar")
                };
                let supports_cache = adapter.is_none_or(|a| a.supports_cache_management);
                let right_width = kit::width(ui, remove, Icon::None)
                    + 54.
                    + if supports_cache {
                        kit::width(ui, cache, Icon::None) + 10.
                    } else {
                        0.
                    };
                ui.horizontal_wrapped(|ui| {
                    let enabled = idle && can_play && self.library_action_state(r, row.active).1;
                    #[cfg(target_os = "linux")]
                    let stop =
                        row.peng() && self.pengvin_child.as_ref().is_some_and(|j| j.action.game());
                    #[cfg(not(target_os = "linux"))]
                    let stop = false;
                    if stop {
                        #[cfg(target_os = "linux")]
                        self.pengvin_play_button(ui, false);
                    } else if kit::pill(
                        ui,
                        play,
                        Icon::Play,
                        if !can_play {
                            self.tr(
                                "Não compatível ou arquivos ausentes",
                                "Incompatible or missing files",
                                "Incompatible o faltan archivos",
                            )
                        } else {
                            ""
                        },
                        kit::GREEN(),
                        enabled,
                        false,
                    )
                    .session_hint(self)
                    .clicked()
                        && enabled
                    {
                        if row.peng() {
                            #[cfg(target_os = "linux")]
                            self.launch_pengvin();
                        } else {
                            self.activate_installed(r, e, true);
                        }
                    }
                    if kit::pill(
                        ui,
                        up,
                        Icon::Refresh,
                        "",
                        kit::FG(),
                        idle && update.is_some(),
                        idle && update.is_some() && !self.config.reduce_motion,
                    )
                    .session_hint(self)
                    .clicked()
                        && idle
                    {
                        match update {
                            Some(Update::Native(o)) => self.start_install(o, true),
                            Some(Update::Engine(v)) => self.start_engine_download(project, v),
                            None => {}
                        }
                    }
                    if kit::pill(
                        ui,
                        "",
                        Icon::Gear,
                        self.tr(
                            "Configurações do jogo",
                            "Game settings",
                            "Configuración del juego",
                        ),
                        kit::FG(),
                        idle,
                        false,
                    )
                    .session_hint(self)
                    .clicked()
                        && idle
                    {
                        if row.peng() {
                            #[cfg(target_os = "linux")]
                            self.open_pengvin_editor();
                        } else {
                            match e {
                                None => self.open_game_settings(&r.id),
                                Some(_) if project == HomeProjectCard::SherexAmd => {
                                    self.select_home_project(project);
                                    self.screen = Screen::Home;
                                }
                                Some(e) => self.open_external_game_settings(e, Screen::Installed),
                            }
                        }
                    }
                    let gap = ui.available_size_before_wrap().x - right_width;
                    if gap > 1. {
                        ui.add_space((gap - 8.).max(0.));
                    }
                    if supports_cache && kit::button(ui, cache, idle) {
                        if row.peng() {
                            #[cfg(target_os = "linux")]
                            self.open_pengvin_cache_dialog();
                        } else {
                            self.open_cache_dialog(r);
                        }
                    }
                    if kit::pill(ui, remove, Icon::None, "", kit::RED(), idle, false)
                        .session_hint(self)
                        .clicked()
                        && idle
                    {
                        if row.peng() {
                            #[cfg(target_os = "linux")]
                            if let Some(exe) = &self.config.pengvin.executable {
                                self.pengvin_removal =
                                    Some(exe.canonicalize().unwrap_or_else(|_| exe.clone()));
                            }
                        } else {
                            self.removal = removal::Options::inspect(r, linked);
                            self.uninstall_dialog = Some(row.target());
                        }
                    }
                    let more = kit::pill(
                        ui,
                        "",
                        Icon::External,
                        self.tr("Mais ações", "More actions", "Más acciones"),
                        kit::FG(),
                        true,
                        false,
                    );
                    kit::popup(ui, &more, |ui| self.installed_more(ui, row, idle));
                });
                ui.add_space(7.);
                ui.separator();
                ui.add_space(4.);
                let export = self.tr("Exportar", "Export", "Exportar");
                let import = self.tr("Importar", "Import", "Importar");
                let actions =
                    kit::width(ui, export, Icon::None) + kit::width(ui, import, Icon::None) + 10.;
                ui.horizontal_wrapped(|ui| {
                    let available = ui.available_width();
                    ui.vertical(|ui| {
                        ui.set_width(if available > actions + 294. {
                            available - actions - 12.
                        } else {
                            available
                        });
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.label(
                            RichText::new(self.tr(
                                "Saves e configurações",
                                "Saves and settings",
                                "Partidas y ajustes",
                            ))
                            .font(style::sans_medium(17.))
                            .color(kit::FG()),
                        );
                        ui.label(
                            RichText::new(self.tr(
                                "Guarde uma cópia ou traga de outro PC.",
                                "Keep a copy or transfer from another PC.",
                                "Guarda una copia o impórtala de otro PC.",
                            ))
                            .font(style::sans(14.))
                            .color(kit::SUB()),
                        );
                    });
                    for (label, out) in [(export, true), (import, false)] {
                        let button = kit::pill(ui, label, Icon::None, "", kit::FG(), idle, false);
                        if idle {
                            kit::popup(ui, &button, |ui| {
                                if adapter.is_none_or(|a| a.supports_save_management) {
                                    let save = if row.peng() {
                                        self.save_record_peng()
                                    } else {
                                        Some(r.clone())
                                    };
                                    let can = save.as_ref().is_some_and(|s| {
                                        !out || if row.peng() {
                                            ops::has_saves(s)
                                        } else {
                                            self.has_saves.get(&s.id).copied().unwrap_or(false)
                                        }
                                    });
                                    if ui
                                        .add_enabled(
                                            can,
                                            egui::Button::new(self.tr("Salvar", "Save", "Guardar")),
                                        )
                                        .clicked()
                                    {
                                        if let Some(s) = save {
                                            self.choose_save_transfer(&s, out);
                                        }
                                    }
                                }
                                if adapter.is_none_or(|a| a.supports_preset_exchange)
                                    && ui
                                        .button(self.tr(
                                            "Preset JSON",
                                            "JSON preset",
                                            "Preajuste JSON",
                                        ))
                                        .clicked()
                                {
                                    if row.peng() {
                                        #[cfg(target_os = "linux")]
                                        if let Err(err) =
                                            pengvin_panel::library_transfer(self, ui.ctx(), out)
                                        {
                                            self.error_dialog = Some(format!("{err:#}"));
                                        }
                                    } else if out {
                                        self.export_preset_with_dialog(row.target());
                                    } else {
                                        self.choose_preset_import_file(row.target());
                                    }
                                }
                            });
                        }
                    }
                });
                ui.add_space(4.);
                ui.separator();
                let exe = if row.peng() {
                    self.config.pengvin.executable.clone()
                } else {
                    e.map(|x| x.executable.clone()).or_else(|| {
                        ops::find_launcher(r, self.config.last_mode.unwrap_or_default())
                    })
                };
                let folder =
                    library_actions::game_folder(r, e, self.config.game_root_dir.as_deref());
                let links = self.installed_links(row);
                let mut open_link = None;
                self.installation_details(ui, row.key.clone(), |ui| {
                    if !row.peng() && e.is_none() {
                        channel_badge(ui, &self.pal, self.locale, r.project.channel());
                    }
                    if verified {
                        home_panels::integrity_hint(
                            ui,
                            &self.pal,
                            "SHA-256",
                            self.tr(
                                "Pacote verificado (SHA-256)",
                                "Package verified (SHA-256)",
                                "Paquete verificado (SHA-256)",
                            ),
                        );
                    }
                    for (label, value) in [
                        (
                            "ID",
                            adapter
                                .map_or_else(|| r.id.clone(), |a| format!("{} · {}", a.id, r.id)),
                        ),
                        (
                            self.tr("Plataforma", "Platform", "Plataforma"),
                            format!(
                                "{} / {}",
                                if row.peng() {
                                    "Linux"
                                } else {
                                    r.platform.label()
                                },
                                r.gpu.label()
                            ),
                        ),
                        (
                            self.tr("Instalado em", "Installed on", "Instalado el"),
                            r.installed_at.clone(),
                        ),
                        (self.tr("Pasta", "Folder", "Carpeta"), display_path(&r.path)),
                        (
                            self.tr("Executável", "Executable", "Ejecutable"),
                            exe.as_deref().map(display_path).unwrap_or_default(),
                        ),
                        (
                            self.tr("Jogo", "Game", "Juego"),
                            folder.as_deref().map(display_path).unwrap_or_default(),
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [112., 20.],
                                egui::Label::new(RichText::new(label).color(kit::SUB())),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if value.is_empty() { "—" } else { &value })
                                        .font(style::mono(12.))
                                        .color(kit::FG()),
                                )
                                .truncate(),
                            )
                            .on_hover_text(value);
                        });
                    }
                    for (label, url) in &links {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [112., 20.],
                                egui::Label::new(RichText::new(*label).color(kit::SUB())),
                            );
                            let text = RichText::new(url).font(style::mono(12.)).color(kit::GREEN());
                            if ui
                                .add(egui::Label::new(text).truncate().sense(Sense::click()))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(url)
                                .clicked()
                            {
                                open_link = Some(url.clone());
                            }
                        });
                    }
                });
                if let Some(url) = open_link {
                    self.open_project_link(&url);
                }
            });
    }
    /// Project and source links listed under the installation details.
    fn installed_links(&self, row: &Row) -> Vec<(&'static str, String)> {
        if row.peng() {
            return vec![("Radicle", "https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b".to_owned())];
        }
        let Some(port) = port_manager::port(row.project) else {
            return Vec::new();
        };
        let repository = if port.repository_url.starts_with("https://github.com/") {
            "GitHub"
        } else {
            "GTAHub"
        };
        let notes = port_manager::notes_url(row.project, &row.record.version);
        [
            (self.tr("Notas", "Notes", "Notas"), notes),
            (self.tr("Versões", "Releases", "Versiones"), Some(port.releases_url.to_owned())),
            (repository, Some(port.repository_url.to_owned())),
            (
                self.tr("Fonte alternativa", "Alternative source", "Fuente alternativa"),
                port.alternative.map(str::to_owned),
            ),
        ]
        .into_iter()
        .filter_map(|(label, url)| url.filter(|u| !u.is_empty()).map(|u| (label, u)))
        .collect()
    }
    fn save_record_peng(&self) -> Option<Installation> {
        #[cfg(target_os = "linux")]
        {
            self.pengvin_save_record().ok().map(|v| v.0)
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
    fn installed_more(&mut self, ui: &mut Ui, row: &Row, idle: bool) {
        let r = &row.record;
        let e = row.engine.as_ref();
        let project = row.project;
        if ui
            .button(self.tr(
                "Abrir pasta do projeto",
                "Open project folder",
                "Abrir carpeta del proyecto",
            ))
            .clicked()
        {
            if let Err(err) = open_folder(&r.path) {
                self.error_dialog = Some(err.to_string());
            }
        }
        if row.peng() {
            #[cfg(target_os = "linux")]
            {
                if ui
                    .add_enabled(idle, egui::Button::new(Operation::Repair.verb(self.locale)))
                    .clicked()
                {
                    self.pengvin_command(pengvin_runtime::Action::Setup);
                }
            }
            return;
        }
        if port_manager::port(project).is_some() {
            if project_registry::get(project).is_none_or(|a| a.supports_preset_exchange)
                && ui
                    .button(self.tr(
                        "Abrir pasta de presets",
                        "Open preset folder",
                        "Abrir carpeta de preajustes",
                    ))
                    .clicked()
            {
                match self.preset_target_identity(&row.target()) {
                    Ok((id, _, _)) => self.open_port_preset_folder(&r.install_root, &id),
                    Err(err) => self.error_dialog = Some(err.to_string()),
                }
            }
        }
        self.dependency_repair_button(ui, r, e, idle);
    }
}

/// Closed rounded-rectangle path, so dashes flow evenly around the corners.
fn rounded_outline(r: Rect, radius: f32) -> Vec<egui::Pos2> {
    let mut points = Vec::new();
    for (i, center) in [
        pos2(r.right() - radius, r.top() + radius),
        pos2(r.right() - radius, r.bottom() - radius),
        pos2(r.left() + radius, r.bottom() - radius),
        pos2(r.left() + radius, r.top() + radius),
    ]
    .into_iter()
    .enumerate()
    {
        for step in 0..=8 {
            let a = (i as f32 - 1. + step as f32 / 8.) * std::f32::consts::FRAC_PI_2;
            points.push(center + radius * vec2(a.cos(), a.sin()));
        }
    }
    points.push(points[0]);
    points
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    fn frame(
        app: &mut RunnerAutoApp,
        ctx: &egui::Context,
        w: f32,
        events: Vec<egui::Event>,
    ) -> Vec<(String, Rect)> {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w, 800.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(Frame::none())
                    .show(ctx, |ui| app.installed_workspace(ui, app.library_rows()));
            },
        );
        out.shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_owned(), t.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect()
    }
    fn click(app: &mut RunnerAutoApp, ctx: &egui::Context, pos: egui::Pos2) {
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                1280.,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }
    #[test]
    fn installed_layout_and_confirmations() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: tmp.path().into(),
                reduce_motion: true,
                ..Default::default()
            },
            false,
        );
        app.locale = UiLocale::PtBr;
        assert!(frame(&mut app, &ctx, 1280., vec![])
            .iter()
            .any(|(s, _)| s == "Nenhuma instalação"));
        for i in 0..7 {
            app.config.installations.push(Installation {
                id: i.to_string(),
                project: ProjectKind::LarpCity,
                version: format!("v1.3.{i}"),
                platform: TargetOs::Windows,
                gpu: GpuVendor::Amd,
                path: tmp.path().into(),
                install_root: tmp.path().into(),
                installed_at: String::new(),
                game_dir: None,
                applied_profile: None,
                applied_profile_revision: 0,
            });
        }
        app.library_query = "xyz-no-match".into();
        assert!(frame(&mut app, &ctx, 1280., vec![])
            .iter()
            .any(|(s, _)| s == "Nenhum projeto encontrado."));
        app.library_query.clear();
        for w in [800., 1920., 1280.] {
            let labels = frame(&mut app, &ctx, w, vec![]);
            let at = |s: &str| {
                labels
                    .iter()
                    .find(|(t, _)| t == s)
                    .unwrap_or_else(|| panic!("{s} at {w}: {labels:?}"))
                    .1
                    .center()
            };
            assert_eq!(
                labels
                    .iter()
                    .filter(|(s, _)| s.contains("não hospeda"))
                    .count(),
                1
            );
            assert!(
                at("Localizar").x < at("Alterar pasta").x && at("Alterar pasta").x < at("Backup").x
            );
            assert!((at("Jogar").y - at("Desinstalar").y).abs() < 2.);
            if w > 800. {
                assert!((at("Exportar").y - at("Importar").y).abs() < 2.);
            }
            if w == 1280. {
                click(&mut app, &ctx, at("Exportar"));
                let _ = frame(&mut app, &ctx, w, vec![]);
                let menu = frame(&mut app, &ctx, w, vec![]);
                assert!(
                    // app.locale is explicitly PtBr above; assert the localized label.
                    menu.iter().any(|(s, _)| s == "Salvar")
                        && menu.iter().any(|(s, _)| s == "Preset JSON"),
                    "{menu:?}"
                );
                ctx.memory_mut(|m| m.close_popup());
                app.working = true;
                let _ = frame(&mut app, &ctx, w, vec![]);
                click(&mut app, &ctx, at("Desinstalar"));
                assert!(app.uninstall_dialog.is_none());
                app.working = false;
                let _ = frame(&mut app, &ctx, w, vec![]);
                click(&mut app, &ctx, at("Desinstalar"));
                assert!(app.uninstall_dialog.is_some());
            }
        }
    }
}
