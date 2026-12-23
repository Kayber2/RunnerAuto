use egui::{pos2, vec2, Id, ScrollArea, Sense, Ui};
use style::{bench as design, installed as kit};
const STUTTER_RATIO: f64 = 0.35;
const FLUID_FPS: f64 = 55.;
const PLAYABLE_FPS: f64 = 30.;
const SETTINGS: [&str; 10] = [
    "resolution",
    "engine_preset",
    "graphics_preset",
    "display_mode",
    "upscaling",
    "upscaling_mode",
    "frame_generator",
    "frame_generation",
    "fps_limit",
    "proton",
];
#[derive(Default)]
struct Dashboard {
    tab: usize,
    order: usize,
    filter: String,
    selected: String,
    a: String,
    b: String,
    confirm: bool,
    message: String,
    share: Option<Sharing>,
}
#[derive(Clone, Copy)]
struct Run<'a> {
    s: &'a Session,
    score: Option<f64>,
}
impl Run<'_> {
    fn ratio(self) -> Option<f64> {
        Some(
            self.s.metrics.fps_1_percent_low.filter(|v| *v > 0.)?
                / self.s.metrics.fps_average.filter(|v| *v > 0.)?,
        )
    }
    fn date(self) -> String {
        self.s
            .timestamp
            .with_timezone(&chrono::Local)
            .format("%d/%m/%Y %H:%M:%S")
            .to_string()
    }
    fn title(self) -> String {
        format!(
            "{} {} · {}",
            self.s.project_name,
            self.s.project_version,
            self.date()
        )
    }
    fn id(self) -> String {
        format!(
            "{}:{}:{}",
            self.s.gpu_vendor, self.s.project_id, self.s.session_id
        )
    }
    fn metrics(self) -> [Option<f64>; 4] {
        [
            self.s.metrics.fps_average,
            self.s.metrics.fps_1_percent_low,
            self.s.metrics.fps_max,
            self.score,
        ]
    }
    fn hw(self) -> [Option<String>; 5] {
        [
            self.s.profile["cpu"].as_str().map(String::from),
            self.s.gpu.clone(),
            self.s
                .metrics
                .vram_total_mb
                .map(|v| format!("{:.1} GiB", v / 1024.)),
            self.s
                .metrics
                .ram_total_mb
                .map(|v| format!("{:.1} GiB", v / 1024.)),
            self.s.driver_version.clone(),
        ]
    }
    fn raw(self, k: &str) -> Option<String> {
        match &self.s.profile[k] {
            serde_json::Value::String(s) if !s.trim().is_empty() && s != "—" => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            serde_json::Value::Bool(v) => Some(v.to_string()),
            _ => None,
        }
    }
}
fn runs(board: &ranking::Board) -> Vec<Run<'_>> {
    let mut v: Vec<_> = board
        .rows
        .iter()
        .map(|r| Run {
            s: &r.session,
            score: Some(r.score),
        })
        .chain(board.excluded.iter().map(|s| Run { s, score: None }))
        .collect();
    v.sort_by_key(|x| x.s.timestamp);
    v
}
fn ranked<'a>(rows: &[Run<'a>], mode: usize) -> Vec<Run<'a>> {
    let mut v: Vec<_> = rows.iter().copied().filter(|r| r.score.is_some()).collect();
    v.sort_by(|a, b| match mode {
        1 => b.s.timestamp.cmp(&a.s.timestamp),
        2 => b
            .ratio()
            .partial_cmp(&a.ratio())
            .unwrap_or(std::cmp::Ordering::Equal),
        3 => a
            .score
            .partial_cmp(&b.score)
            .unwrap_or(std::cmp::Ordering::Equal),
        _ => b
            .score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal),
    });
    v
}
fn number_fmt(x: Option<f64>, d: usize) -> String {
    x.map(|v| format!("{v:.d$}")).unwrap_or_else(|| "—".into())
}
fn delta(a: Option<f64>, b: Option<f64>) -> String {
    a.zip(b)
        .map(|(a, b)| format!("{:+.2}", b - a))
        .unwrap_or_else(|| "—".into())
}
fn txt(ui: &mut Ui, s: impl Into<String>, px: f32, color: Color32) {
    ui.label(RichText::new(s).font(style::sans(px)).color(color));
}
fn chosen<'a>(rows: &[Run<'a>], key: &str) -> Option<Run<'a>> {
    rows.iter()
        .find(|r| r.id() == key)
        .or(rows.first())
        .copied()
}
fn difference(a: &[Option<String>], b: &[Option<String>]) -> (bool, bool) {
    (
        a.iter()
            .zip(b)
            .any(|(x, y)| x.is_some() && y.is_some() && x != y),
        a.iter().chain(b).any(Option::is_none),
    )
}
impl RunnerAutoApp {
    fn missing_bench(&self) -> &'static str {
        self.tr("Não registrado", "Not recorded", "No registrado")
    }
    fn setting_names(&self) -> [&'static str; 10] {
        [
            self.tr("Resolução", "Resolution", "Resolución"),
            self.tr("Preset do motor", "Engine preset", "Preset del motor"),
            self.tr("Preset gráfico", "Graphics preset", "Preset gráfico"),
            self.tr("Modo janela", "Window mode", "Modo de ventana"),
            self.tr("Upscaling", "Upscaling", "Reescalado"),
            self.tr("Modo de upscaling", "Upscaling mode", "Modo de reescalado"),
            self.tr(
                "Gerador de quadros",
                "Frame generator",
                "Generador de cuadros",
            ),
            self.tr(
                "Geração de quadros",
                "Frame generation",
                "Generación de fotogramas",
            ),
            self.tr("Limite de FPS", "FPS limit", "Límite de FPS"),
            "Proton",
        ]
    }
    fn val(&self, r: Run, k: &str) -> String {
        let Some(v) = r.raw(k) else {
            return self.missing_bench().into();
        };
        match (k, v.as_str()) {
            ("graphics_preset", s) if s.starts_with("profile.") => i18n::ui_text(self.locale, s),
            ("display_mode", "true" | "fullscreen" | "Fullscreen") => self
                .tr("Tela cheia", "Fullscreen", "Pantalla completa")
                .into(),
            ("display_mode", "false" | "windowed" | "Windowed") => {
                self.tr("Janela", "Windowed", "Ventana").into()
            }
            ("engine_preset", "SeriesS" | "series-s") => "Series S".into(),
            ("engine_preset", "SeriesX" | "series-x") => "Series X".into(),
            ("frame_generation", s) if s.parse::<u32>().is_ok() => format!("{s}x"),
            ("fps_limit", s) if s.parse::<f64>().is_ok() => format!("{s} FPS"),
            ("upscaling_mode", "performance") => {
                self.tr("Desempenho", "Performance", "Rendimiento").into()
            }
            ("upscaling_mode", "quality") => self.tr("Qualidade", "Quality", "Calidad").into(),
            ("upscaling_mode", "balanced") => {
                self.tr("Equilibrado", "Balanced", "Equilibrado").into()
            }
            ("display_mode", "borderless-windowed" | "BorderlessWindowed" | "borderless") => self
                .tr(
                    "Janela sem bordas",
                    "Borderless window",
                    "Ventana sin bordes",
                )
                .into(),
            (_, "off") => self.tr("Desligado", "Off", "Desactivado").into(),
            (_, "xess") => "XeSS".into(),
            (_, "fsr" | "dlss" | "taa") => v.to_uppercase(),
            _ => v,
        }
    }
    fn diagnosis(&self, r: Run) -> &'static str {
        if r.ratio().is_some_and(|v| v < STUTTER_RATIO) {
            return self.tr("Travadas fortes", "Severe stuttering", "Tirones fuertes");
        }
        match r.s.metrics.fps_average {
            Some(v) if v >= FLUID_FPS => self.tr("Fluido", "Smooth", "Fluido"),
            Some(v) if v >= PLAYABLE_FPS => self.tr("Jogável", "Playable", "Jugable"),
            Some(_) => self.tr("Abaixo de 30 FPS", "Below 30 FPS", "Por debajo de 30 FPS"),
            None => "—",
        }
    }
    pub(crate) fn draw_benchmarks(&mut self, ui: &mut Ui) {
        self.fps.drain();
        let mut d = std::mem::take(&mut self.fps.benchmarks.dashboard);
        {
            let mut state = std::mem::take(&mut self.fps.benchmarks);
            let root = folder(&self.config);
            let gpu = vendor(self.gpu.vendor);
            state.load(root.clone(), "ALL", "");
            let mut reload = false;
            let busy = self.working
                || self.game_workload_active()
                || self.fps.stop.is_some()
                || self.fps.loading
                || self.fps.jobs.iter().any(|j| !j.is_finished())
                || state.pending.is_some();
            let board = state.view.as_ref().map(|v| v.board.as_ref());
            let rows = board.and_then(Result::ok).map(runs).unwrap_or_default();
            let canvas = ui.available_rect_before_wrap();
            ui.painter().rect_filled(canvas, 0., kit::BG());
            let pad = (canvas.width() * 0.025).clamp(14., 40.);
            let bounds = Rect::from_center_size(
                canvas.center(),
                vec2(
                    canvas.width().min(1920.) - 2. * pad,
                    (canvas.height() - 20.).max(1.),
                ),
            );
            let mut page = design::child(ui, bounds, "bench-page");
            if d.share.is_some() || d.confirm {
                page.disable();
            }
            let ui = &mut page;
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            ui.visuals_mut().override_text_color = Some(kit::FG());
            let mut projects = std::collections::BTreeMap::new();
            for r in &rows {
                projects.insert(r.s.project_id.clone(), r.s.project_name.clone());
            }
            let mut names = vec![self
                .tr("Todos os projetos", "All projects", "Todos los proyectos")
                .to_string()];
            names.extend(projects.values().cloned());
            let mut filter = projects
                .keys()
                .position(|k| k == &d.filter)
                .map_or(0, |n| n + 1);
            let mut share = false;
            let mut content = |ui: &mut Ui| {
                let bg = ui.painter().add(egui::Shape::Noop);
                let top = Frame::none()
                    .inner_margin(Margin::symmetric(12., 11.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.set_row_height(style::CONTROL_HEIGHT);
                            ui.label(
                                RichText::new("BENCHMARKS")
                                    .font(style::sans_medium(23.))
                                    .extra_letter_spacing(1.)
                                    .color(kit::GREEN()),
                            );
                            ui.label(
                                RichText::new(rows.len().to_string())
                                    .font(style::doto(28.))
                                    .color(kit::FG()),
                            );
                            for (i, label) in [
                                self.tr("Ranking", "Ranking", "Clasificación"),
                                self.tr("Histórico", "History", "Historial"),
                                self.tr("Comparar", "Compare", "Comparar"),
                            ]
                            .iter()
                            .enumerate()
                            {
                                if design::tab(ui, label, d.tab == i) {
                                    d.tab = i;
                                }
                            }
                            let send = self.tr("Compartilhar", "Share", "Compartir");
                            let clear = self.tr("Limpar", "Clear", "Limpiar");
                            let group = kit::width(ui, send, Icon::None)
                                + kit::width(ui, clear, Icon::None)
                                + 206.
                                + 86.;
                            let gap = ui.available_size_before_wrap().x - group;
                            if gap > 0. {
                                ui.add_space(gap);
                            }
                            let gpu_text = format!("GPU {gpu}");
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(gpu_text)
                                            .font(style::sans_medium(13.))
                                            .color(kit::GREEN()),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_text(self.tr("Atualizar", "Refresh", "Actualizar"))
                                .clicked()
                            {
                                reload = true;
                            }
                            design::select(
                                ui,
                                "project",
                                self.tr("Projeto", "Project", "Proyecto"),
                                &names,
                                &mut filter,
                                206.,
                            );
                            share = design::share_button(ui, send, !rows.is_empty());
                            if kit::pill(ui, clear, Icon::None, "", kit::RED(), !busy, false)
                                .clicked()
                                && !busy
                            {
                                d.confirm = true;
                            }
                        });
                    })
                    .response
                    .rect;
                ui.painter()
                    .set(bg, egui::Shape::rect_filled(top, 20., kit::PANEL()));
                ui.painter()
                    .rect_stroke(top, 20., Stroke::new(1_f32, kit::EDGE()));
                if let Some(light) = style::glow::local_card(
                    ui,
                    top,
                    Id::new("bench-top"),
                    self.config.reduce_motion,
                ) {
                    ui.painter().set(
                        bg,
                        egui::Shape::Vec(vec![
                            egui::Shape::rect_filled(top, 20., kit::PANEL()),
                            light,
                        ]),
                    );
                }
                d.filter = filter
                    .checked_sub(1)
                    .and_then(|i| projects.keys().nth(i))
                    .cloned()
                    .unwrap_or_default();
                let filtered: Vec<_> = rows
                    .iter()
                    .copied()
                    .filter(|r| d.filter.is_empty() || d.filter == r.s.project_id)
                    .collect();
                if !d.message.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        txt(ui, &d.message, 14., kit::WARN());
                        if ui.button("×").clicked() {
                            d.message.clear();
                        }
                    });
                }
                match board {
                    None => {
                        ui.spinner();
                        ui.ctx().request_repaint_after(Duration::from_millis(80));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(
                            kit::RED(),
                            self.tr(
                                "Falha ao ler o histórico de desempenho.",
                                "Could not read performance history.",
                                "No se pudo leer el historial de rendimiento.",
                            ),
                        )
                        .on_hover_text(format!("{e:#}"));
                        if kit::button(ui, self.tr("Atualizar", "Refresh", "Actualizar"), true) {
                            reload = true;
                        }
                    }
                    _ if filtered.is_empty() => {
                        txt(
                            ui,
                            self.tr(
                                "Nenhuma sessão registrada.",
                                "No recorded sessions.",
                                "No hay sesiones registradas.",
                            ),
                            17.,
                            kit::SUB(),
                        );
                    }
                    _ => match d.tab {
                        0 => self.ranking_page(ui, &mut d, &filtered),
                        1 => self.history_page(ui, &mut d, &filtered),
                        _ => self.compare_page(ui, &mut d, &filtered),
                    },
                }
                if share {
                    d.share = Some(Sharing::default());
                }
                self.share_dialog(ui.ctx(), &mut d, &rows, &filtered);
            };
            if bounds.height() < 560. || bounds.width() < 560. {
                ScrollArea::vertical()
                    .id_salt("bench-compact")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (r, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), bounds.height().max(860.)),
                            Sense::hover(),
                        );
                        let mut inner = design::child(ui, r, "bench-inner");
                        content(&mut inner);
                    });
            } else {
                content(ui);
            }
            if d.confirm {
                let mut erase = false;
                let mut cancel = false;
                let closed = style::modal(
                    ui.ctx(),
                    &self.pal,
                    "delete-benchmarks",
                    self.tr("Limpar benchmarks", "Clear benchmarks", "Borrar benchmarks"),
                    (ui.ctx().screen_rect().width() - 72.).clamp(220., 510.),
                    |ui| {
                        ui.label(self.tr("Apagar definitivamente o histórico e as sessões pendentes de todos os projetos e GPUs?","Permanently delete history and pending sessions for every project and GPU?","¿Borrar definitivamente el historial y las sesiones pendientes de todos los proyectos y GPU?"));
                        ui.horizontal_wrapped(|ui| {
                            cancel =
                                kit::button(ui, self.tr("Cancelar", "Cancel", "Cancelar"), true);
                            erase = kit::button(
                                ui,
                                self.tr(
                                    "Apagar definitivamente",
                                    "Delete permanently",
                                    "Eliminar definitivamente",
                                ),
                                !busy,
                            );
                        });
                    },
                );
                if erase && !busy {
                    match storage::reset_benchmarks(&root) {
                        Ok(_) => {
                            self.disk_dirty = true;
                            self.disk = None;
                            self.fps.history.clear();
                            self.fps.revision += 1;
                            self.fps.history_error = None;
                            self.fps.file = None;
                            self.fps.notice = None;
                            d = Dashboard::default();
                        }
                        Err(e) => {
                            d.message = format!(
                                "{} · {e}",
                                self.tr(
                                    "Limpeza incompleta",
                                    "Cleanup incomplete",
                                    "Limpieza incompleta"
                                )
                            )
                        }
                    }
                    reload = true;
                }
                if closed || cancel || erase {
                    d.confirm = false;
                }
            }
            if reload {
                state.invalidate();
                ui.ctx().request_repaint();
            }
            self.fps.benchmarks = state;
        }
        self.fps.benchmarks.dashboard = d;
    }
    fn ranking_page(&self, ui: &mut Ui, d: &mut Dashboard, rows: &[Run]) {
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(style::CONTROL_HEIGHT);
            for (i, t) in [
                self.tr("Melhor", "Best", "Mejor"),
                self.tr("Recentes", "Recent", "Recientes"),
                self.tr("Mais estável", "Most stable", "Más estable"),
                self.tr("Pior", "Worst", "Peor"),
            ]
            .iter()
            .enumerate()
            {
                if design::tab(ui, t, d.order == i) && d.order != i {
                    d.order = i;
                    d.selected.clear();
                }
            }
            let f = self.tr(
                "Pontos = 60% FPS médio + 40% 1% low",
                "Score = 60% average FPS + 40% 1% low",
                "Puntos = 60% FPS medios + 40% 1% low",
            );
            let need = ui
                .painter()
                .layout_no_wrap(f.into(), style::sans(13.), kit::SUB())
                .size()
                .x;
            let avail = ui.available_size_before_wrap().x;
            let width = if avail >= need {
                avail
            } else {
                ui.max_rect().width()
            };
            let (formula, _) = ui.allocate_exact_size(vec2(width, 22.), Sense::hover());
            fit(
                ui.painter(),
                formula.right_center(),
                Align2::RIGHT_CENTER,
                width,
                f,
                style::sans(13.),
                kit::SUB(),
            );
        });
        let order = ranked(rows, d.order);
        if order.is_empty() {
            txt(
                ui,
                self.tr(
                    "O ranking exige 30 s de captura e FPS médio válido. Consulte o histórico.",
                    "Ranking requires 30 s and valid average FPS. See History.",
                    "Se requieren 30 s y FPS medios válidos. Consulta el historial.",
                ),
                15.,
                kit::SUB(),
            );
            return;
        }
        let area = ui.available_rect_before_wrap();
        let narrow = area.width() < 920.;
        let lw = if narrow {
            area.width()
        } else {
            (area.width() * 0.317).clamp(310., 400.)
        };
        let lh = if narrow {
            (area.height() * 0.39)
                .min(320.)
                .min(100. * order.len() as f32 + 44.)
        } else {
            area.height()
        };
        let left = Rect::from_min_size(area.min, vec2(lw, lh.max(64.)));
        let mut list = design::child(ui, left, "bench-list");
        list.spacing_mut().item_spacing.y = 5.;
        design::segment_bar(&mut list, d.order);
        let (l, r) = match d.order {
            1 => (
                self.tr("Mais recente", "Newest", "Más reciente"),
                self.tr("Mais antiga", "Oldest", "Más antigua"),
            ),
            2 => (
                self.tr("Mais estável", "Most stable", "Más estable"),
                self.tr("Menos estável", "Least stable", "Menos estable"),
            ),
            3 => (
                self.tr("Pior", "Worst", "Peor"),
                self.tr("Maior pontuação", "Highest score", "Mayor puntuación"),
            ),
            _ => (
                self.tr("Melhor", "Best", "Mejor"),
                self.tr("Menor pontuação", "Lowest score", "Menor puntuación"),
            ),
        };
        let (legend, _) = list.allocate_exact_size(vec2(lw, 18.), Sense::hover());
        list.painter().text(
            legend.left_center(),
            Align2::LEFT_CENTER,
            l,
            style::sans(12.),
            kit::SUB(),
        );
        list.painter().text(
            legend.right_center(),
            Align2::RIGHT_CENTER,
            r,
            style::sans(12.),
            kit::SUB(),
        );
        if !order.iter().any(|r| r.id() == d.selected) {
            d.selected = order[0].id();
        }
        list.spacing_mut().item_spacing.y = 10.;
        list.push_id((&d.filter, d.order), |ui| {
            kit::motion_list(ui, self.config.reduce_motion, true, |ui| {
                for (i, &run) in order.iter().enumerate() {
                    let (rect, b) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 90.), Sense::click());
                    if b.gained_focus() {
                        b.scroll_to_me(None);
                    }
                    let active = run.id() == d.selected;
                    let title = run.title();
                    b.widget_info(|| {
                        egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, &title)
                    });
                    if b.clicked() {
                        d.selected = run.id();
                    }
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let rect = rect.shrink(1.);
                    kit::shell(ui, rect, active, self.config.reduce_motion, b.id);
                    if b.has_focus() {
                        ui.painter()
                            .rect_stroke(rect.shrink(3.), 17., Stroke::new(2_f32, kit::FG()));
                    }
                    let p = ui.painter();
                    let color = design::rank(d.order, i, order.len());
                    fit(
                        p,
                        rect.left_center() + vec2(12., 0.),
                        Align2::LEFT_CENTER,
                        43.,
                        &format!("#{}", i + 1),
                        style::doto(24.),
                        color,
                    );
                    fit(
                        p,
                        rect.right_center() - vec2(13., 0.),
                        Align2::RIGHT_CENTER,
                        70.,
                        &number_fmt(run.score, 2),
                        style::doto(22.),
                        color,
                    );
                    let x = rect.left() + 61.;
                    let w = rect.width() - 150.;
                    let name = format!("{} {}", run.s.project_name, run.s.project_version);
                    let info = format!(
                        "{} · {}",
                        run.s
                            .timestamp
                            .with_timezone(&chrono::Local)
                            .format("%d/%m"),
                        self.val(run, "resolution")
                    );
                    let mut preset = SETTINGS[1..=4]
                        .iter()
                        .filter(|k| **k != "display_mode" && run.raw(k).is_some())
                        .map(|k| self.val(run, k))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if preset.is_empty() {
                        preset = self.missing_bench().into();
                    }
                    for (text, y, font, c) in [
                        (&name, 23., style::sans_medium(16.), kit::FG()),
                        (&info, 45., style::sans(13.), kit::SUB()),
                        (&preset, 66., style::sans(13.), kit::SUB()),
                    ] {
                        fit(
                            p,
                            pos2(x, rect.top() + y),
                            Align2::LEFT_CENTER,
                            w,
                            text,
                            font,
                            c,
                        );
                    }
                    b.on_hover_text(format!("{title}\n{info}\n{preset}"));
                }
            })
        });
        let right = Rect::from_min_max(
            if narrow {
                left.left_bottom() + vec2(0., 14.)
            } else {
                left.right_top() + vec2(18., 0.)
            },
            area.max,
        );
        let run = chosen(&order, &d.selected).unwrap();
        let color = design::rank(
            d.order,
            order.iter().position(|s| s.id() == d.selected).unwrap_or(0),
            order.len(),
        );
        kit::shell(
            ui,
            right,
            false,
            self.config.reduce_motion,
            Id::new("bench-detail"),
        );
        let mut detail = design::child(ui, right.shrink(19.), "detail");
        ScrollArea::vertical()
            .id_salt(("bench-data", &d.selected))
            .auto_shrink([false, false])
            .show(&mut detail, |ui| self.run_detail(ui, d, rows, run, color));
    }
    fn run_detail(&self, ui: &mut Ui, _d: &mut Dashboard, rows: &[Run], r: Run, color: Color32) {
        let w = ui.available_width();
        let s = r.s;
        let (head, _) = ui.allocate_exact_size(vec2(w, 69.), Sense::hover());
        let p = ui.painter();
        fit(
            p,
            head.left_top(),
            Align2::LEFT_TOP,
            w * 0.65,
            &format!("{} {}", s.project_name, s.project_version),
            style::sans_medium(30.),
            kit::FG(),
        );
        fit(
            p,
            head.right_top(),
            Align2::RIGHT_TOP,
            w * 0.33,
            &number_fmt(r.score, 2),
            style::doto(49.),
            color,
        );
        fit(
            p,
            head.left_bottom() - vec2(0., 7.),
            Align2::LEFT_BOTTOM,
            w * 0.8,
            &format!(
                "{} · {} min {:02} s · {}",
                r.date(),
                s.duration_seconds / 60,
                s.duration_seconds % 60,
                self.session_status(s)
            ),
            style::sans(13.),
            kit::SUB(),
        );
        design::block(ui, |ui| {
            let diag = self.diagnosis(r);
            ui.label(RichText::new(diag).font(style::sans_medium(20.)).color(
                if r.ratio().is_some_and(|v| v < STUTTER_RATIO) {
                    kit::RED()
                } else {
                    color
                },
            ));
            if let Some(prev) = rows
                .iter()
                .rev()
                .find(|prev| prev.s.project_id == s.project_id && prev.s.timestamp < s.timestamp)
            {
                txt(
                    ui,
                    format!(
                        "{} · {} FPS · {} 1% low · {} {}",
                        self.tr("Sessão anterior", "Previous session", "Sesión anterior"),
                        delta(prev.metrics()[0], r.metrics()[0]),
                        delta(prev.metrics()[1], r.metrics()[1]),
                        delta(prev.score, r.score),
                        self.tr("pontos", "points", "puntos")
                    ),
                    14.,
                    kit::SUB(),
                );
            } else {
                txt(
                    ui,
                    self.tr(
                        "Primeira sessão deste projeto.",
                        "First session for this project.",
                        "Primera sesión de este proyecto.",
                    ),
                    14.,
                    kit::SUB(),
                );
            }
            if r.ratio().is_none() {
                txt(
                    ui,
                    self.tr(
                        "Travadas: — · Pontos usam apenas a média.",
                        "Stuttering: — · Score uses the average only.",
                        "Tirones: — · Solo se usa la media para puntuar.",
                    ),
                    13.,
                    kit::SUB(),
                );
            }
        });
        let cards = [
            (
                self.tr("FPS médio", "Average FPS", "FPS promedio"),
                number_fmt(s.metrics.fps_average, 1),
                format!(
                    "{} {}",
                    self.tr("Máximo", "Maximum", "Máximo"),
                    number_fmt(s.metrics.fps_max, 1)
                ),
            ),
            (
                "1% low",
                number_fmt(s.metrics.fps_1_percent_low, 1),
                self.tr("Piores momentos", "Slowest moments", "Peores momentos")
                    .to_owned(),
            ),
            (
                self.tr("Estabilidade", "Stability", "Estabilidad"),
                r.ratio()
                    .map(|v| format!("{:.0}%", 100. * v))
                    .unwrap_or_else(|| "—".into()),
                self.tr("1% low ÷ média", "1% low ÷ average", "1% low ÷ media")
                    .into(),
            ),
        ];
        for group in cards.chunks(if w >= 435. { 3 } else { 1 }) {
            ui.columns(group.len(), |cols| {
                for (ui, (title, v, sub)) in cols.iter_mut().zip(group) {
                    design::block(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 3.;
                        txt(ui, *title, 14., kit::FG());
                        ui.label(RichText::new(v).font(style::doto(28.)).color(color));
                        txt(ui, sub, 12., kit::SUB());
                    });
                }
            });
        }
        ui.label(
            RichText::new(self.tr(
                "Configurações usadas",
                "Settings used",
                "Ajustes utilizados",
            ))
            .font(style::sans_medium(17.))
            .color(kit::FG()),
        );
        ui.spacing_mut().item_spacing.x = 22.;
        let fields = self.setting_names();
        let count = if cfg!(windows) || s.project_id == HomeProjectCard::PengVIn.memory_filter_id()
        {
            9
        } else {
            10
        };
        let n = if w > 720. {
            3
        } else if w > 505. {
            2
        } else {
            1
        };
        for i in (0..count).step_by(n) {
            ui.columns(n, |cols| {
                for (j, ui) in cols.iter_mut().enumerate() {
                    let idx = i + j;
                    if idx >= count {
                        break;
                    }
                    let value = self.val(r, SETTINGS[idx]);
                    let (line, b) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
                    let p = ui.painter();
                    fit(
                        p,
                        line.left_center(),
                        Align2::LEFT_CENTER,
                        line.width() * 0.52,
                        fields[idx],
                        style::sans(13.),
                        kit::SUB(),
                    );
                    fit(
                        p,
                        line.right_center(),
                        Align2::RIGHT_CENTER,
                        line.width() * 0.46,
                        &value,
                        style::sans_medium(13.),
                        kit::FG(),
                    );
                    p.line_segment(
                        [line.left_bottom(), line.right_bottom()],
                        Stroke::new(1_f32, kit::EDGE()),
                    );
                    if value.chars().count() > 22 {
                        b.on_hover_text(format!("{} · {value}", fields[idx]));
                    }
                }
            });
        }
        let hw = r.hw();
        let line = [
            "CPU",
            "GPU",
            "VRAM",
            "RAM",
            self.tr("Driver", "Driver", "Controlador"),
        ]
        .iter()
        .zip(hw)
        .map(|(k, v)| format!("{k} {}", v.as_deref().unwrap_or("—")))
        .collect::<Vec<_>>()
        .join(" · ");
        ui.add(
            egui::Label::new(RichText::new(&line).font(style::sans(13.)).color(kit::SUB()))
                .truncate(),
        )
        .on_hover_text(line);
    }
    fn history_page(&self, ui: &mut Ui, d: &mut Dashboard, rows: &[Run]) {
        // Chart and list share selection and ordering, but not horizontal scroll.
        // All rows remain available below the bounded recent-session chart.
        if !rows.iter().any(|r| r.id() == d.selected) {
            d.selected = rows.last().map(|r| r.id()).unwrap_or_default();
        }
        ScrollArea::vertical().id_salt("timeline").auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width();
            let visible = ((width / 91.).floor() as usize).clamp(1, 12).min(rows.len());
            let recent = &rows[rows.len() - visible..];
            ui.horizontal_wrapped(|ui| {
                txt(ui, self.tr("Sessões recentes", "Recent sessions", "Sesiones recientes"), 18., kit::FG());
                txt(ui, format!("{visible}/{} · {}", rows.len(), self.tr("FPS médio", "Average FPS", "FPS promedio")), 12., kit::SUB());
            });
            if !recent.is_empty() {
                let peak = recent.iter().filter_map(|r| r.metrics()[0].filter(|v| v.is_finite() && *v > 0.)).fold(1_f64, f64::max);
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    let step = (ui.available_width() / visible as f32).floor();
                    ui.horizontal(|ui| {
                        for (i, &r) in recent.iter().enumerate() {
                            let (rect, response) = ui.allocate_exact_size(vec2(step, 155.), Sense::click());
                            let selected = d.selected == r.id();
                            if response.clicked() { d.selected = r.id(); }
                            let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
                            if selected || response.hovered() {
                                p.rect(rect.shrink(2.), 10., kit::SELECT(), Stroke::new(1_f32, if selected { kit::GREEN() } else { kit::EDGE() }));
                            }
                            let color = if selected { kit::GREEN() } else { kit::SUB() };
                            let base = rect.center_bottom() - vec2(0., 43.);
                            p.line_segment([rect.left_bottom() - vec2(-5., 43.), rect.right_bottom() - vec2(5., 43.)], Stroke::new(1_f32, kit::EDGE()));
                            if let Some(fps) = r.metrics()[0].filter(|v| v.is_finite() && *v > 0.) {
                                let h = (fps / peak).clamp(0., 1.) as f32 * 80.;
                                let half = (step * 0.25).min(23.);
                                // Segmented bars emphasize measured performance without inventing values.
                                let mut drawn = 0.;
                                while drawn < h {
                                    let segment = (h - drawn).min(5.);
                                    p.rect_filled(Rect::from_min_max(base - vec2(half, drawn + segment), base + vec2(half, -drawn)), 1., color);
                                    drawn += 8.;
                                }
                                p.text(base - vec2(0., h + 4.), Align2::CENTER_BOTTOM, number_fmt(Some(fps), 1), style::mono(14.), color);
                            } else {
                                p.text(base - vec2(0., 8.), Align2::CENTER_BOTTOM, "—", style::mono(14.), kit::SUB());
                            }
                            fit(&p, base + vec2(0., 14.), Align2::CENTER_CENTER, step - 8., &r.s.project_name, style::sans_medium(13.), kit::FG());
                            let date = r.s.timestamp.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string();
                            fit(&p, base + vec2(0., 31.), Align2::CENTER_CENTER, step - 6., &date, style::mono(10.), kit::SUB());
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, r.title()));
                            response.on_hover_text(format!("#{} · {} · {} FPS", rows.len() - visible + i + 1, r.title(), number_fmt(r.metrics()[0], 1)));
                        }
                    });
                });
            }
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui| {
                txt(ui, self.tr("Histórico de sessões", "Session history", "Historial de sesiones"), 18., kit::FG());
                txt(ui, self.tr("Mais recentes primeiro", "Newest first", "Más recientes primero"), 12., kit::SUB());
            });
            let labels = self.setting_names();
            let cols = [self.tr("Sessão", "Session", "Sesión"), self.tr("Data / GPU", "Date / GPU", "Fecha / GPU"), "FPS", "1% low", self.tr("Pontos", "Score", "Puntos"), labels[0], labels[2], labels[4]];
            // On wide windows the label and data columns share the same geometry.
            // Narrow windows use stacked records, not an overflowing table.
            let wide = width >= 940.;
            let widths = [0.19, 0.16, 0.075, 0.075, 0.08, 0.105, 0.12, 0.095, 0.10];
            if wide {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 26.), Sense::hover());
                let mut x = rect.left();
                for (label, fraction) in cols.iter().zip(widths) {
                    fit(ui.painter(), pos2(x + 8., rect.center().y), Align2::LEFT_CENTER, width * fraction - 14., label, style::mono(12.), kit::SUB());
                    x += width * fraction;
                }
            }
            for &r in rows.iter().rev() {
                ui.push_id(r.id(), |ui| {
                    let selected = d.selected == r.id();
                    let compare = self.tr("Comparar", "Compare", "Comparar");
                    let choose_comparison = |d: &mut Dashboard| {
                        d.a = r.id();
                        d.selected = r.id();
                        // Prefer another session of the same project before falling back to another.
                        if let Some(other) = rows.iter().rev().find(|s| s.id() != d.a && s.s.project_id == r.s.project_id)
                            .or_else(|| rows.iter().rev().find(|s| s.id() != d.a)) {
                            d.b = other.id();
                            d.tab = 2;
                        }
                    };
                    if wide {
                        let (rect, hit) = ui.allocate_exact_size(vec2(width, 60.), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(rect, 9., if selected { kit::SELECT() } else { kit::PANEL() });
                        p.rect_stroke(rect, 9., Stroke::new(1_f32, if selected { kit::GREEN() } else { kit::EDGE() }));
                        let body_width = width * 0.90;
                        let body = Rect::from_min_size(rect.min, vec2(body_width, rect.height()));
                        let res = ui.interact(body, hit.id.with("select"), Sense::click());
                        if res.clicked() { d.selected = r.id(); }
                        let mut x = rect.left() + 8.;
                        let cell = |x: f32, i: usize, dy: f32, value: &str, font, color| {
                            fit(p, pos2(x, rect.center().y + dy), Align2::LEFT_CENTER, width * widths[i] - 15., value, font, color);
                        };
                        cell(x, 0, -9., &r.s.project_name, style::sans_medium(15.), kit::FG());
                        cell(x, 0, 9., &r.s.project_version, style::mono(11.), kit::SUB());
                        x += width * widths[0];
                        cell(x, 1, -9., &r.date(), style::mono(11.), kit::FG());
                        cell(x, 1, 9., &r.s.gpu_vendor, style::mono(11.), kit::SUB());
                        x += width * widths[1];
                        for (i, value) in [number_fmt(r.metrics()[0], 1), number_fmt(r.metrics()[1], 1), number_fmt(r.score, 2), self.val(r, "resolution"), self.val(r, "graphics_preset"), self.val(r, "upscaling")].iter().enumerate() {
                            cell(x, i + 2, 0., value, if i < 3 { style::mono(15.) } else { style::sans(13.) }, if i == 0 { kit::GREEN() } else { kit::FG() });
                            x += width * widths[i + 2];
                        }
                        res.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, r.title()));
                        res.on_hover_text(format!("{} · {} · {} · {}", r.title(), self.val(r, "resolution"), self.val(r, "graphics_preset"), self.val(r, "upscaling")));
                        let area = Rect::from_min_size(pos2(rect.left() + body_width, rect.top()), vec2(width - body_width - 3., rect.height()));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
                        if style::button_full(&mut child, &self.pal, compare, BtnKind::Secondary, Icon::None, rows.len() > 1).clicked() {
                            choose_comparison(d);
                        }
                    } else {
                        Frame::none().fill(if selected { kit::SELECT() } else { kit::PANEL() }).stroke(Stroke::new(1_f32, if selected { kit::GREEN() } else { kit::EDGE() })).rounding(10.).inner_margin(12.).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if ui.selectable_label(selected, RichText::new(format!("{} · {}", r.s.project_name, r.s.project_version)).font(style::sans_medium(15.))).clicked() { d.selected = r.id(); }
                            txt(ui, format!("{} · {}", r.date(), r.s.gpu_vendor), 12., kit::SUB());
                            ui.horizontal_wrapped(|ui| {
                                for (name, value) in [("FPS", number_fmt(r.metrics()[0], 1)), ("1% low", number_fmt(r.metrics()[1], 1)), (cols[4], number_fmt(r.score, 2))] {
                                    ui.vertical(|ui| {
                                        txt(ui, name, 12., kit::SUB());
                                        txt(ui, value, 18., kit::FG());
                                    });
                                }
                            });
                            for (label, key) in [(cols[5], "resolution"), (cols[6], "graphics_preset"), (cols[7], "upscaling")] {
                                txt(ui, format!("{label}: {}", self.val(r, key)), 13., kit::SUB());
                            }
                            if kit::button(ui, compare, rows.len() > 1) { choose_comparison(d); }
                        });
                    }
                });
            }
            ui.add_space(8.);
            txt(ui, self.tr("Sem pontos para sessões com menos de 30 s ou sem média válida.", "Sessions under 30 s or without a valid average have no score.", "Sin puntos para sesiones de menos de 30 s o sin media válida."), 12., kit::SUB());
        });
    }
    fn compare_page(&self, ui: &mut Ui, d: &mut Dashboard, rows: &[Run]) {
        if rows.len() < 2 {
            txt(
                ui,
                self.tr(
                    "São necessárias duas sessões.",
                    "Two sessions are required.",
                    "Se necesitan dos sesiones.",
                ),
                16.,
                kit::SUB(),
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("compare-scroll")
            .show(ui, |ui| {
                let mut a = rows
                    .iter()
                    .position(|r| r.id() == d.a)
                    .unwrap_or(rows.len() - 2);
                let mut b = rows
                    .iter()
                    .position(|r| r.id() == d.b)
                    .unwrap_or(rows.len() - 1);
                let names = rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| format!("#{} · {}", i + 1, r.title()))
                    .collect::<Vec<_>>();
                let full = ui.available_width();
                let columns = if full >= 760. { 2 } else { 1 };
                let selector = |ui: &mut Ui, id: &str, index: &mut usize, title: &str| {
                    Frame::none().fill(kit::PANEL()).stroke(Stroke::new(1_f32, kit::EDGE())).rounding(12.).inner_margin(12.).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        txt(ui, title, 16., kit::FG());
                        design::select(ui, id, title, &names, index, ui.available_width());
                        let r = rows[*index];
                        txt(ui, format!("{} · {} · {}", r.s.project_name, r.s.project_version, r.s.gpu_vendor), 14., kit::GREEN());
                        txt(ui, r.date(), 12., kit::SUB());
                    });
                };
                let title_a = self.tr("A · Sessão de referência", "A · Baseline session", "A · Sesión de referencia");
                let title_b = self.tr("B · Sessão comparada", "B · Comparison session", "B · Sesión comparada");
                if columns == 2 {
                    ui.columns(2, |cols| {
                        selector(&mut cols[0], "compare-a", &mut a, title_a);
                        selector(&mut cols[1], "compare-b", &mut b, title_b);
                    });
                } else {
                    selector(ui, "compare-a", &mut a, title_a);
                    selector(ui, "compare-b", &mut b, title_b);
                }
                // Outra versão do projeto de A; sem outra versão, outra sessão do mesmo projeto.
                let project = &rows[a].s.project_id;
                let same = |other_version: bool| rows.iter().enumerate().rev().find(|(i, r)| {
                    *i != a && &r.s.project_id == project
                        && (!other_version || r.s.project_version != rows[a].s.project_version)
                }).map(|(i, _)| i);
                let other = same(true).or_else(|| same(false));
                let best = ranked(rows, 0);
                let mut seen = std::collections::HashSet::new();
                let winners = best.iter().filter(|r| seen.insert(&r.s.project_id)).collect::<Vec<_>>();
                ui.horizontal_wrapped(|ui| {
                    if kit::button(ui, self.tr("Mesmo projeto", "Same project", "Mismo proyecto"), other.is_some()) {
                        b = other.unwrap();
                    }
                    if kit::button(ui, self.tr("Os 2 melhores projetos", "Top 2 projects", "Los 2 mejores proyectos"), winners.len() > 1) {
                        a = rows.iter().position(|r| r.id() == winners[0].id()).unwrap_or(a);
                        b = rows.iter().position(|r| r.id() == winners[1].id()).unwrap_or(b);
                    }
                    if kit::button(ui, self.tr("Trocar A e B", "Swap A and B", "Intercambiar A y B"), a != b) {
                        std::mem::swap(&mut a, &mut b);
                    }
                });
                let (a, b) = (rows[a], rows[b]);
                d.a = a.id();
                d.b = b.id();
                d.selected = d.a.clone();
                if d.a == d.b {
                    txt(
                        ui,
                        self.tr(
                            "Escolha sessões diferentes.",
                            "Choose different sessions.",
                            "Elige sesiones distintas.",
                        ),
                        15.,
                        kit::WARN(),
                    );
                    return;
                }
                let count = if cfg!(windows) { 9 } else { 10 };
                let fields = self.setting_names();
                let include_proton = cfg!(target_os = "linux")
                    && [a, b]
                        .iter()
                        .any(|r| r.s.project_id != HomeProjectCard::PengVIn.memory_filter_id());
                let count = if include_proton { count } else { 9 };
                let raw = |r: Run| {
                    SETTINGS[..count]
                        .iter()
                        .map(|k| r.raw(k))
                        .collect::<Vec<_>>()
                };
                let (ha, hb) = (a.hw(), b.hw());
                let settings = difference(&raw(a), &raw(b));
                let hardware = difference(&ha, &hb);
                // Count only metrics that exist in both sessions. Missing is not a tie.
                let (mut wins_a, mut wins_b, mut ties, mut measured) = (0, 0, 0, 0);
                for (x, y) in a.metrics().into_iter().zip(b.metrics()) {
                    if let (Some(x), Some(y)) = (x, y) {
                        measured += 1;
                        if y - x > 0.005 { wins_b += 1 } else if x - y > 0.005 { wins_a += 1 } else { ties += 1; }
                    }
                }
                ui.add_space(12.);
                let verdict = if measured == 0 {
                    self.tr("Sem métricas em comum", "No common metrics", "Sin métricas en común").to_string()
                } else if wins_a == wins_b {
                    self.tr("Sem vantagem geral", "No overall advantage", "Sin ventaja general").to_string()
                } else {
                    let (name, n) = if wins_b > wins_a { ("B", wins_b) } else { ("A", wins_a) };
                    format!("{name} {} {n}/{measured} {}", self.tr("vence em", "wins", "gana en"), self.tr("métricas comparáveis", "comparable metrics", "métricas comparables"))
                };
                txt(ui, verdict, 22., if measured > 0 && wins_a != wins_b { kit::GREEN() } else { kit::FG() });
                txt(ui, format!("A: {wins_a} · B: {wins_b} · {}: {ties} · {}: {measured}/4", self.tr("Empates", "Ties", "Empates"), self.tr("Comparáveis", "Comparable", "Comparables")), 13., kit::SUB());
                if settings.0 || hardware.0 {
                    txt(ui, self.tr("Configurações ou hardware diferentes: a diferença não vem só da versão.", "Settings or hardware differ: the gap is not from the version alone.", "Ajustes o hardware distintos: la diferencia no viene solo de la versión."), 13., kit::WARN());
                }
                if settings.1 || hardware.1 || measured < 4 {
                    txt(ui, self.tr("Alguns dados não foram registrados.", "Some data was not recorded.", "Algunos datos no se registraron."), 13., kit::SUB());
                }
                ui.add_space(12.);
                txt(ui, self.tr("Desempenho · B em relação a A", "Performance · B relative to A", "Rendimiento · B respecto a A"), 18., kit::FG());
                let titles = [self.tr("FPS médio", "Average FPS", "FPS promedio"), "1% low", self.tr("Máximo", "Maximum", "Máximo"), self.tr("Pontos", "Score", "Puntos")];
                let ncols = if full >= 960. { 4 } else if full >= 480. { 2 } else { 1 };
                for start in (0..4).step_by(ncols) {
                    ui.columns(ncols, |cols| {
                        for (j, col) in cols.iter_mut().enumerate() {
                            let idx = start + j;
                            let (x, y) = (a.metrics()[idx], b.metrics()[idx]);
                            let diff = x.zip(y).map(|(x, y)| y - x);
                            let color = match diff { Some(v) if v > 0.005 => kit::GREEN(), Some(v) if v < -0.005 => kit::RED(), _ => kit::SUB() };
                            let percent = x.zip(diff).filter(|(x, _)| *x > 0.).map(|(x, v)| format!(" ({:+.1}%)", v / x * 100.)).unwrap_or_default();
                            Frame::none().fill(kit::PANEL()).stroke(Stroke::new(1_f32, kit::EDGE())).rounding(12.).inner_margin(12.).show(col, |ui| {
                                ui.set_width(ui.available_width());
                                txt(ui, titles[idx], 13., kit::SUB());
                                txt(ui, format!("{}{}", delta(x, y), percent), 19., color);
                                let peak = x.unwrap_or(0.).max(y.unwrap_or(0.)).max(0.0001);
                                for (name, value, ink) in [("A", x, kit::SUB()), ("B", y, kit::GREEN())] {
                                    ui.horizontal(|ui| {
                                        txt(ui, name, 12., kit::SUB());
                                        txt(ui, number_fmt(value, 2), 17., kit::FG());
                                    });
                                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.), Sense::hover());
                                    ui.painter().rect_filled(r, 3., kit::EDGE());
                                    if let Some(v) = value.filter(|v| v.is_finite() && *v >= 0.) {
                                        let end = r.left() + r.width() * (v / peak).clamp(0., 1.) as f32;
                                        ui.painter().rect_filled(Rect::from_min_max(r.min, pos2(end, r.bottom())), 3., ink);
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(4.);
                }
                ui.add_space(14.);
                // Separate technical parameters from hardware; color only differences.
                for (start, end, heading) in [
                    (0, count, self.tr("Configurações do jogo", "Game settings", "Configuración del juego")),
                    (count, count + 5, "Hardware"),
                ] {
                    txt(ui, heading, 18., kit::FG());
                    let desktop = full >= 700.;
                    if desktop {
                        ui.columns(4, |cols| {
                            for (col, label) in cols.iter_mut().zip([self.tr("Parâmetro", "Parameter", "Parámetro"), "A", "B", self.tr("Status", "Status", "Estado")]) {
                                txt(col, label, 12., kit::SUB());
                            }
                        });
                    }
                    for i in start..end {
                        let (key, x, y) = if i < count {
                            (fields[i], self.val(a, SETTINGS[i]), self.val(b, SETTINGS[i]))
                        } else {
                            let j = i - count;
                            (["CPU", "GPU", "VRAM", "RAM", self.tr("Driver", "Driver", "Controlador")][j],
                                ha[j].clone().unwrap_or_else(|| self.missing_bench().into()),
                                hb[j].clone().unwrap_or_else(|| self.missing_bench().into()))
                        };
                        let absent = x == self.missing_bench() || y == self.missing_bench();
                        let differs = !absent && x != y;
                        let mark = if absent { self.tr("Sem dados", "No data", "Sin datos") } else if differs { self.tr("Diferente", "Different", "Distinto") } else { self.tr("Igual", "Same", "Igual") };
                        let ink = if differs { kit::WARN() } else { kit::SUB() };
                        Frame::none().fill(kit::PANEL()).rounding(8.).inner_margin(10.).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if desktop {
                                ui.columns(4, |cols| {
                                    txt(&mut cols[0], key, 14., kit::SUB());
                                    txt(&mut cols[1], &x, 14., kit::FG());
                                    txt(&mut cols[2], &y, 14., kit::FG());
                                    txt(&mut cols[3], mark, 13., ink);
                                });
                            } else {
                                ui.horizontal_wrapped(|ui| { txt(ui, key, 14., kit::FG()); txt(ui, mark, 12., ink); });
                                ui.columns(2, |cols| {
                                    txt(&mut cols[0], format!("A · {x}"), 14., kit::FG());
                                    txt(&mut cols[1], format!("B · {y}"), 14., kit::FG());
                                });
                            }
                        });
                    }
                    ui.add_space(16.);
                }

            });
    }
}

#[cfg(test)]
mod dashboard_tests {
    use super::*;
    #[test]
    fn precision_and_modes() {
        let dir = tempfile::tempdir().unwrap();
        for (i, (a, l, t)) in [
            (61.8123, Some(44.054), 30),
            (47., Some(45.), 32),
            (70., None, 50),
            (120., Some(80.), 29),
        ]
        .into_iter()
        .enumerate()
        {
            let mut s = layout_session();
            s.session_id = i.to_string();
            s.duration_seconds = t;
            s.metrics.fps_average = Some(a);
            s.metrics.fps_1_percent_low = l;
            s.timestamp = chrono::DateTime::from_timestamp(i as i64, 0).unwrap();
            storage::commit(dir.path(), &s, 100).unwrap();
        }
        let board = ranking::Board::load(dir.path(), "AMD").unwrap();
        let all = runs(&board);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].score, Some(0.6 * 61.8123 + 0.4 * 44.054));
        assert_eq!(all[3].score, None);
        for (mode, expected) in ["2", "2", "1", "1"].iter().enumerate() {
            assert_eq!(&ranked(&all, mode)[0].s.session_id, expected);
        }
        assert!(all[2].ratio().is_none());
        assert_eq!(delta(Some(61.8123), Some(47.)), "-14.81");
        assert_eq!(
            difference(&[Some("A".into()), None], &[Some("B".into()), None]),
            (true, true)
        );
    }
    #[test]
    fn all_vendors_and_project_scope() {
        let dir = tempfile::tempdir().unwrap();
        let mut sample = layout_session();
        for vendor in ["AMD", "NVIDIA", "INTEL"] {
            sample.gpu_vendor = vendor.into();
            storage::commit(dir.path(), &sample, 100).unwrap();
        }
        let board = ranking::Board::load(dir.path(), "ALL").unwrap();
        let data = runs(&board);
        assert_eq!(data.len(), 3);
        assert_ne!(data[0].id(), data[1].id());
        assert_eq!(
            ranking::Board::load(dir.path(), "AMD").unwrap().rows.len(),
            1
        );
    }
    #[test]
    fn redesigned_pages_handle_multiple_widths_themes_and_locales() {
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig::default(), false);
        let mut a = layout_session();
        let mut b = a.clone();
        a.session_id = "a".into();
        b.session_id = "b".into();
        b.metrics.fps_average = Some(50.);
        b.metrics.fps_1_percent_low = None;
        let rows = [Run { s: &a, score: Some(50.) }, Run { s: &b, score: None }];
        for theme in [ThemeMode::Dark, ThemeMode::Light] {
            app.pal = Palette::for_mode(theme);
            style::apply_theme(&ctx, &app.pal);
            for locale in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
                app.locale = locale;
                for width in [380., 768., 1024., 1440.] {
                    let mut d = Dashboard::default();
                    for tab in [1, 2] {
                        let _ = ctx.run(egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 800.))),
                            ..Default::default()
                        }, |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                if tab == 1 { app.history_page(ui, &mut d, &rows) } else { app.compare_page(ui, &mut d, &rows) }
                            });
                        });
                    }
                    assert_eq!(d.selected, rows[0].id());
                }
            }
        }
    }
    #[test]
    fn thresholds_and_exports() {
        let mut app =
            RunnerAutoApp::new_with_config(&egui::Context::default(), UserConfig::default(), false);
        app.locale = UiLocale::PtBr;
        let mut session = layout_session();
        session.profile["resolution"] = serde_json::json!(format!("/home/{}/a", "secret"));
        session.profile["modules"] = serde_json::json!([format!("C:\\Users\\{}\\file.dll", "secret")]);
        session.project_version = "=danger".into();
        session.gpu = Some("Radeon RX 9000".into());
        for (a, l, label) in [
            (55., Some(19.), "Travadas fortes"),
            (60., Some(21.), "Fluido"),
            (30., None, "Jogável"),
            (29., None, "Abaixo de 30 FPS"),
        ] {
            session.metrics.fps_average = Some(a);
            session.metrics.fps_1_percent_low = l;
            assert_eq!(
                app.diagnosis(Run {
                    s: &session,
                    score: None
                }),
                label
            );
        }
        let r = Run {
            s: &session,
            score: None,
        };
        let rows = vec![PublicRun::build(&app, r, false)];
        let json = serde_json::to_string(&rows).unwrap();
        let csv = bench_csv(&rows);
        for data in [&json, &csv] {
            for banned in [
                "secret",
                "history-card",
                "=danger",
                "Radeon",
                "process_id",
                "session_id",
                "project_id",
                "modules",
            ] {
                assert!(!data.contains(banned));
            }
        }
        assert!(serde_json::to_string(&PublicRun::build(&app, r, true))
            .unwrap()
            .contains("Radeon"));
        for dark in [true, false] {
            let png = card_png(&app, &rows, dark).unwrap();
            let decoded = image::load_from_memory(&png).unwrap().into_rgb8();
            assert_eq!((decoded.width(), decoded.height()), (CARD_W, CARD_H));
            let palette = Palette::for_mode(if dark { ThemeMode::Dark } else { ThemeMode::Light });
            assert_eq!(decoded.get_pixel(0, 0).0, [palette.bg.r(), palette.bg.g(), palette.bg.b()]);
            let mut with_curve = PublicRun::build(&app, r, true);
            with_curve.frametime_tail = vec![(10, 16.), (11, 20.), (12, 15.)];
            let full = card_png(&app, &[rows[0].clone(), with_curve.clone()], dark).unwrap();
            let full = image::load_from_memory(&full).unwrap().into_rgb8();
            assert_eq!((full.width(), full.height()), (CARD_W, 2 * CARD_H));
            let exact = card_png(&app, &[with_curve], dark).unwrap();
            let exact = image::load_from_memory(&exact).unwrap().into_rgb8();
            assert_eq!(image::imageops::crop_imm(&full, 0, CARD_H, CARD_W, CARD_H).to_image(), exact);
        }
        assert_eq!(csv_field("a,\"b"), "\"a,\"\"b\"");
        for service in ["WhatsApp", "Telegram"] {
            let url = url::Url::parse(&link_text(service, "ação & + #").unwrap()).unwrap();
            assert!(url
                .query_pairs()
                .any(|(k, v)| k == "text" && v == "ação & + #"));
        }
    }
}
