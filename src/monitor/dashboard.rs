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
            self.tr("Preset gráfico", "Graphics preset", "Preajuste gráfico"),
            self.tr("Modo janela", "Window mode", "Modo de ventana"),
            self.tr("Upscaling", "Upscaling", "Reescalado"),
            self.tr("Modo de upscaling", "Upscaling mode", "Modo de reescalado"),
            self.tr(
                "Gerador de quadros",
                "Frame generator",
                "Generador de fotogramas",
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
            (_, "off") => self.tr("Desativado", "Off", "Desactivado").into(),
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
            ui.painter().rect_filled(canvas, 0., kit::BG);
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
            ui.visuals_mut().override_text_color = Some(kit::FG);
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
                                    .color(kit::GREEN),
                            );
                            ui.label(
                                RichText::new(rows.len().to_string())
                                    .font(style::doto(28.))
                                    .color(kit::FG),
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
                                            .color(kit::GREEN),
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
                            if kit::pill(ui, clear, Icon::None, "", kit::RED, !busy, false)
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
                    .set(bg, egui::Shape::rect_filled(top, 20., kit::PANEL));
                ui.painter()
                    .rect_stroke(top, 20., Stroke::new(1_f32, kit::EDGE));
                if let Some(light) = style::glow::local_card(
                    ui,
                    top,
                    Id::new("bench-top"),
                    self.config.reduce_motion,
                ) {
                    ui.painter().set(
                        bg,
                        egui::Shape::Vec(vec![
                            egui::Shape::rect_filled(top, 20., kit::PANEL),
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
                        txt(ui, &d.message, 14., kit::WARN);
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
                            kit::RED,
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
                            kit::SUB,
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
                self.tr("Melhores", "Best", "Mejores"),
                self.tr("Recentes", "Recent", "Recientes"),
                self.tr("Mais estáveis", "Most stable", "Más estables"),
                self.tr("Piores", "Worst", "Peores"),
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
                .layout_no_wrap(f.into(), style::sans(13.), kit::SUB)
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
                kit::SUB,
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
                kit::SUB,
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
            kit::SUB,
        );
        list.painter().text(
            legend.right_center(),
            Align2::RIGHT_CENTER,
            r,
            style::sans(12.),
            kit::SUB,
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
                            .rect_stroke(rect.shrink(3.), 17., Stroke::new(2_f32, kit::FG));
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
                        (&name, 23., style::sans_medium(16.), kit::FG),
                        (&info, 45., style::sans(13.), kit::SUB),
                        (&preset, 66., style::sans(13.), kit::SUB),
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
            kit::FG,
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
            kit::SUB,
        );
        design::block(ui, |ui| {
            let diag = self.diagnosis(r);
            ui.label(RichText::new(diag).font(style::sans_medium(20.)).color(
                if r.ratio().is_some_and(|v| v < STUTTER_RATIO) {
                    kit::RED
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
                    kit::SUB,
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
                    kit::SUB,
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
                    kit::SUB,
                );
            }
        });
        let cards = [
            (
                self.tr("FPS médio", "Average FPS", "FPS medios"),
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
                        txt(ui, *title, 14., kit::FG);
                        ui.label(RichText::new(v).font(style::doto(28.)).color(color));
                        txt(ui, sub, 12., kit::SUB);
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
            .color(kit::FG),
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
                        kit::SUB,
                    );
                    fit(
                        p,
                        line.right_center(),
                        Align2::RIGHT_CENTER,
                        line.width() * 0.46,
                        &value,
                        style::sans_medium(13.),
                        kit::FG,
                    );
                    p.line_segment(
                        [line.left_bottom(), line.right_bottom()],
                        Stroke::new(1_f32, kit::EDGE),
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
            egui::Label::new(RichText::new(&line).font(style::sans(13.)).color(kit::SUB))
                .truncate(),
        )
        .on_hover_text(line);
    }
    fn history_page(&self, ui: &mut Ui, d: &mut Dashboard, rows: &[Run]) {
        ScrollArea::both()
            .id_salt("timeline")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let peak = rows
                    .iter()
                    .filter_map(|r| r.s.metrics.fps_average)
                    .fold(1_f64, f64::max);
                let projects: std::collections::BTreeSet<_> =
                    rows.iter().map(|r| &r.s.project_id).collect();
                let step = (ui.available_width() / rows.len().max(1) as f32).clamp(120., 210.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    for &r in rows {
                        let (b, res) = ui.allocate_exact_size(vec2(step, 210.), Sense::click());
                        if res.clicked() {
                            d.selected = r.id();
                        }
                        res.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, r.title())
                        });
                        if res.has_focus() || d.selected == r.id() {
                            ui.painter().rect_stroke(
                                b.shrink(1.),
                                12.,
                                Stroke::new(1_f32, kit::GREEN),
                            );
                        }
                        let color = design::series(
                            projects
                                .iter()
                                .position(|id| **id == r.s.project_id)
                                .unwrap_or_default(),
                        );
                        let base = b.center_bottom() - vec2(0., 36.);
                        let h =
                            (r.metrics()[0].unwrap_or_default() / peak).clamp(0., 1.) as f32 * 139.;
                        ui.painter().rect_filled(
                            Rect::from_min_max(base - vec2(28., h), base + vec2(28., 0.)),
                            6.,
                            color,
                        );
                        ui.painter().text(
                            base - vec2(0., h + 6.),
                            Align2::CENTER_BOTTOM,
                            number_fmt(r.metrics()[0], 1),
                            style::doto(20.),
                            color,
                        );
                        fit(
                            ui.painter(),
                            base + vec2(0., 14.),
                            Align2::CENTER_CENTER,
                            step - 8.,
                            &r.s.project_name,
                            style::sans(14.),
                            kit::FG,
                        );
                        res.on_hover_text(r.title());
                    }
                });
                ui.separator();
                egui::Grid::new("history-table")
                    .spacing(vec2(18., 6.))
                    .striped(true)
                    .show(ui, |ui| {
                        let labels = self.setting_names();
                        for t in [
                            self.tr("Sessão", "Session", "Sesión"),
                            self.tr("Data", "Date", "Fecha"),
                            "FPS",
                            "1% low",
                            self.tr("Pontos", "Score", "Puntos"),
                            labels[0],
                            labels[2],
                            labels[4],
                            "",
                        ] {
                            txt(ui, t, 14., kit::GREEN);
                        }
                        ui.end_row();
                        for &r in rows.iter().rev() {
                            let title = format!("{} {}", r.s.project_name, r.s.project_version);
                            if ui.selectable_label(d.selected == r.id(), title).clicked() {
                                d.selected = r.id();
                            }
                            txt(ui, r.date(), 13., kit::SUB);
                            for v in [
                                number_fmt(r.metrics()[0], 1),
                                number_fmt(r.metrics()[1], 1),
                                number_fmt(r.score, 2),
                            ] {
                                ui.label(RichText::new(v).font(style::doto(18.)).color(kit::FG));
                            }
                            for k in ["resolution", "graphics_preset", "upscaling"] {
                                txt(ui, self.val(r, k), 14., kit::FG);
                            }
                            if kit::button(
                                ui,
                                self.tr("Comparar", "Compare", "Comparar"),
                                rows.len() > 1,
                            ) {
                                d.a = r.id();
                                d.selected = r.id();
                                d.b = rows.iter().rev().find(|s| s.id() != d.a).unwrap().id();
                                d.tab = 2;
                            }
                            ui.end_row();
                        }
                    });
                txt(
                    ui,
                    self.tr(
                        "Sem pontos para sessões com menos de 30 s ou sem média válida.",
                        "Sessions under 30 s or without a valid average have no score.",
                        "Sin puntos para sesiones de menos de 30 s o sin media válida.",
                    ),
                    14.,
                    kit::SUB,
                );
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
                kit::SUB,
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
                let w = if ui.available_width() < 680. {
                    ui.available_width() - 25.
                } else {
                    (ui.available_width() - 68.) * 0.5
                };
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(style::CONTROL_HEIGHT);
                    for (id, i) in [("A", &mut a), ("B", &mut b)] {
                        txt(ui, id, 16., kit::GREEN);
                        design::select(ui, id, id, &names, i, w);
                    }
                });
                let versions = rows.iter().enumerate().rev().find(|(_, r)| {
                    r.s.project_id == rows[a].s.project_id
                        && r.s.project_version != rows[a].s.project_version
                });
                let best = ranked(rows, 0);
                let mut seen = std::collections::HashSet::new();
                let winners = best
                    .iter()
                    .filter(|r| seen.insert(&r.s.project_id))
                    .collect::<Vec<_>>();
                ui.horizontal_wrapped(|ui| {
                    if kit::button(
                        ui,
                        self.tr(
                            "Versões do mesmo projeto",
                            "Versions of the same project",
                            "Versiones del mismo proyecto",
                        ),
                        versions.is_some(),
                    ) {
                        b = versions.unwrap().0;
                    }
                    if kit::button(
                        ui,
                        self.tr(
                            "Melhor de cada projeto",
                            "Best per project",
                            "Mejor de cada proyecto",
                        ),
                        winners.len() > 1,
                    ) {
                        let first = winners
                            .iter()
                            .find(|r| r.s.project_id == rows[a].s.project_id)
                            .unwrap_or(&winners[0]);
                        let other = winners
                            .iter()
                            .find(|r| {
                                r.s.project_id == rows[b].s.project_id
                                    && r.s.project_id != first.s.project_id
                            })
                            .or_else(|| {
                                winners
                                    .iter()
                                    .find(|r| r.s.project_id != first.s.project_id)
                            })
                            .unwrap();
                        a = rows.iter().position(|r| r.id() == first.id()).unwrap();
                        b = rows.iter().position(|r| r.id() == other.id()).unwrap();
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
                        kit::WARN,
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
                for (label, (changed, missing)) in [
                    (
                        self.tr("Configurações", "Settings", "Ajustes"),
                        difference(&raw(a), &raw(b)),
                    ),
                    ("Hardware", difference(&ha[..4], &hb[..4])),
                    (
                        self.tr("Driver", "Driver", "Controlador"),
                        difference(&ha[4..], &hb[4..]),
                    ),
                ] {
                    if changed || missing {
                        txt(
                            ui,
                            format!(
                                "{label} · {} {}",
                                if changed {
                                    self.tr(
                                        "Valores diferentes",
                                        "Different values",
                                        "Valores distintos",
                                    )
                                } else {
                                    ""
                                },
                                if missing {
                                    self.tr(
                                        "Dados incompletos",
                                        "Incomplete data",
                                        "Datos incompletos",
                                    )
                                } else {
                                    ""
                                }
                            ),
                            14.,
                            kit::WARN,
                        );
                    }
                }
                ScrollArea::horizontal()
                    .id_salt("compare-table-scroll")
                    .show(ui, |ui| {
                        egui::Grid::new("compare-table")
                            .striped(true)
                            .spacing(vec2(30., 12.))
                            .show(ui, |ui| {
                                for t in ["", "A", "B", "Δ B − A"] {
                                    txt(ui, t, 16., kit::GREEN);
                                }
                                ui.end_row();
                                for (idx, title) in [
                                    self.tr("FPS médio", "Average FPS", "FPS medios"),
                                    "1% low",
                                    self.tr("Máximo", "Maximum", "Máximo"),
                                    self.tr("Pontos", "Score", "Puntos"),
                                ]
                                .iter()
                                .enumerate()
                                {
                                    let (x, y) = (a.metrics()[idx], b.metrics()[idx]);
                                    txt(ui, *title, 15., kit::FG);
                                    for n in [number_fmt(x, 2), number_fmt(y, 2), delta(x, y)] {
                                        ui.label(
                                            RichText::new(n)
                                                .font(style::doto(22.))
                                                .color(kit::GREEN),
                                        );
                                    }
                                    ui.end_row();
                                }
                                for i in 0..count + 5 {
                                    let (k, x, y) = if i < count {
                                        (
                                            fields[i],
                                            self.val(a, SETTINGS[i]),
                                            self.val(b, SETTINGS[i]),
                                        )
                                    } else {
                                        let j = i - count;
                                        (
                                            [
                                                "CPU",
                                                "GPU",
                                                "VRAM",
                                                "RAM",
                                                self.tr("Driver", "Driver", "Controlador"),
                                            ][j],
                                            ha[j]
                                                .clone()
                                                .unwrap_or_else(|| self.missing_bench().into()),
                                            hb[j]
                                                .clone()
                                                .unwrap_or_else(|| self.missing_bench().into()),
                                        )
                                    };
                                    let eq = x == y;
                                    let absent =
                                        x == self.missing_bench() || y == self.missing_bench();
                                    txt(ui, k, 14., kit::SUB);
                                    txt(ui, x, 14., kit::FG);
                                    txt(ui, y, 14., kit::FG);
                                    txt(
                                        ui,
                                        if absent {
                                            "—"
                                        } else if eq {
                                            "="
                                        } else {
                                            "≠"
                                        },
                                        16.,
                                        if eq { kit::SUB } else { kit::WARN },
                                    );
                                    ui.end_row();
                                }
                            });
                    });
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
        assert!(image::load_from_memory(&card_png(&[rows[0].lines(&app)]).unwrap()).is_ok());
        assert_eq!(csv_field("a,\"b"), "\"a,\"\"b\"");
        for service in ["WhatsApp", "Telegram"] {
            let url = url::Url::parse(&link_text(service, "ação & + #").unwrap()).unwrap();
            assert!(url
                .query_pairs()
                .any(|(k, v)| k == "text" && v == "ação & + #"));
        }
    }
}
