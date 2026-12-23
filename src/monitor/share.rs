// Only typed public fields leave the session store. Never serialize Session or profile.
#[derive(Serialize, Clone)]
struct PublicRun {
    project: String,
    version: String,
    date: String,
    seconds: u64,
    average: Option<f64>,
    low: Option<f64>,
    maximum: Option<f64>,
    score: Option<f64>,
    // PNG-only measured samples. Preserve the existing typed JSON/CSV contract.
    #[serde(skip)]
    frametime_average: Option<f64>,
    #[serde(skip)]
    frametime_tail: Vec<(u64, f64)>,
    settings: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hardware: Option<std::collections::BTreeMap<String, String>>,
}
fn public_text(v: &str) -> String {
    let s = v.trim();
    if s.len() > 100
        || s.starts_with(['=', '+', '-', '@'])
        || s.contains(['/', ':', '\\', '@', '%', '~'])
        || s.contains("..")
        || s.chars().any(|c| c.is_control())
        || s.split('-').count() >= 5 && s.len() == 36
        || s.len() > 20 && s.chars().all(|c| c.is_ascii_hexdigit())
    {
        return "—".into();
    }
    for key in ["USERNAME", "USER"] {
        if let Ok(u) = std::env::var(key) {
            if u.len() > 2 && s.to_lowercase().contains(&u.to_lowercase()) {
                return "—".into();
            }
        }
    }
    s.to_owned()
}
fn csv_field(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
impl PublicRun {
    fn build(app: &RunnerAutoApp, r: Run, hw: bool) -> Self {
        let project = HomeProjectCard::ALL
            .iter()
            .chain(std::iter::once(&HomeProjectCard::PengVIn))
            .find(|c| c.memory_filter_id() == r.s.project_id)
            .map(|c| c.label())
            .unwrap_or("—");
        let hardware = hw.then(|| {
            ["CPU", "GPU", "VRAM", "RAM", "Driver"]
                .into_iter()
                .zip(r.hw())
                .map(|(k, v)| (k.into(), public_text(v.as_deref().unwrap_or("—"))))
                .collect()
        });
        let settings = SETTINGS
            .iter()
            .zip(app.setting_names())
            .take(
                if cfg!(windows) || r.s.project_id == HomeProjectCard::PengVIn.memory_filter_id() {
                    9
                } else {
                    10
                },
            )
            .map(|(k, label)| (label.into(), public_text(&app.val(r, k))))
            .collect();
        Self {
            project: project.into(),
            version: public_text(&r.s.project_version),
            date: r
                .s
                .timestamp
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            seconds: r.s.duration_seconds,
            average: r.metrics()[0],
            low: r.metrics()[1],
            maximum: r.metrics()[2],
            score: r.score,
            frametime_average: r.s.metrics.frametime_average_ms.filter(|v| v.is_finite() && *v > 0.),
            frametime_tail: {
                let mut tail: Vec<_> = r.s.metrics.frametime_tail_ms.iter().rev().take(316).filter(|(_, v)| v.is_finite() && *v > 0.).copied().collect();
                tail.sort_by_key(|(slot, _)| *slot);
                tail.dedup_by_key(|(slot, _)| *slot);
                tail
            },
            settings,
            hardware,
        }
    }
    fn lines(&self, app: &RunnerAutoApp) -> Vec<String> {
        let mut out = vec![
            format!(
                "{} {} · {} · {} s",
                self.project, self.version, self.date, self.seconds
            ),
            format!(
                "{} FPS · {} 1% low · {} {} · {} {}",
                number_fmt(self.average, 1),
                number_fmt(self.low, 1),
                app.tr("Máximo", "Maximum", "Máximo"),
                number_fmt(self.maximum, 1),
                number_fmt(self.score, 2),
                app.tr("pontos", "points", "puntos")
            ),
        ];
        for data in std::iter::once(&self.settings).chain(self.hardware.iter()) {
            for (k, v) in data {
                out.push(format!("{k} · {v}"));
            }
        }
        out
    }
}
fn bench_csv(rows: &[PublicRun]) -> String {
    let mut out = "\u{feff}project,version,date,seconds,average,low,maximum,score".to_owned();
    let mut keys = std::collections::BTreeSet::new();
    for r in rows {
        keys.extend(
            r.settings
                .keys()
                .chain(r.hardware.iter().flat_map(|m| m.keys())),
        );
    }
    for k in &keys {
        out.push(',');
        out.push_str(&csv_field(k));
    }
    out.push_str("\r\n");
    for r in rows {
        let mut cols = vec![
            r.project.clone(),
            r.version.clone(),
            r.date.clone(),
            r.seconds.to_string(),
        ];
        cols.extend(
            [r.average, r.low, r.maximum, r.score]
                .map(|x| x.map(|v| v.to_string()).unwrap_or_default()),
        );
        for k in &keys {
            cols.push(
                r.settings
                    .get(*k)
                    .or_else(|| r.hardware.as_ref()?.get(*k))
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        out.push_str(
            &cols
                .iter()
                .map(|s| csv_field(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    out
}
const CARD_W: u32 = 1600;
const CARD_H: u32 = 900;
const MAX_PNG_SESSIONS: usize = 16;

fn card_png(app: &RunnerAutoApp, rows: &[PublicRun], dark: bool) -> Result<Vec<u8>> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    anyhow::ensure!(!rows.is_empty() && rows.len() <= MAX_PNG_SESSIONS, "PNG");
    // Bundled fonts: no network, browser or platform-specific rasterizer.
    let body = FontRef::try_from_slice(include_bytes!("../../assets/fonts/SpaceGrotesk-Medium.ttf"))?;
    let mono = FontRef::try_from_slice(include_bytes!("../../assets/fonts/SpaceMono-Regular.ttf"))?;
    let doto = FontRef::try_from_slice(include_bytes!("../../assets/fonts/Doto-Round.ttf"))?;
    let pal = Palette::for_mode(if dark { ThemeMode::Dark } else { ThemeMode::Light });
    let rgb = |c: Color32| image::Rgb([c.r(), c.g(), c.b()]);
    let mut output = image::RgbImage::from_pixel(CARD_W, CARD_H * rows.len() as u32, rgb(pal.bg));
    let fill = |img: &mut image::RgbImage, x: u32, y: u32, w: u32, h: u32, c: Color32| {
        for j in y..y.saturating_add(h).min(img.height()) {
            for i in x..x.saturating_add(w).min(img.width()) { img.put_pixel(i, j, rgb(c)); }
        }
    };
    let box_fill = |img: &mut image::RgbImage, x: u32, y: u32, w: u32, h: u32| {
        fill(img, x, y, w, h, pal.border_visible);
        fill(img, x + 1, y + 1, w - 2, h - 2, pal.surface);
    };
    let draw = |img: &mut image::RgbImage, font: &FontRef<'_>, text: &str, x: u32, y: u32, max_w: u32, size: f32, color: Color32| {
        let scale = font.as_scaled(PxScale::from(size));
        let width: f32 = text.chars().map(|v| scale.h_advance(scale.glyph_id(v))).sum();
        let scale = font.as_scaled(PxScale::from(size * (max_w as f32 / width.max(1.)).min(1.)));
        let mut left = x as f32;
        for v in text.chars() {
            let mut g = scale.scaled_glyph(v);
            g.position = ab_glyph::point(left, y as f32 + scale.ascent());
            left += scale.h_advance(g.id);
            if let Some(t) = font.outline_glyph(g) {
                let b = t.px_bounds();
                t.draw(|i, j, a| {
                    let px = b.min.x as i32 + i as i32;
                    let py = b.min.y as i32 + j as i32;
                    if px < 0 || py < 0 { return; }
                    if let Some(pixel) = img.get_pixel_mut_checked(px as u32, py as u32) {
                        for (val, ink) in pixel.0.iter_mut().zip(rgb(color).0) {
                            *val = (*val as f32 * (1. - a) + ink as f32 * a) as u8;
                        }
                    }
                });
            }
        }
    };
    let line = |img: &mut image::RgbImage, a: (u32, u32), b: (u32, u32), color: Color32| {
        let (dx, dy) = (b.0 as f32 - a.0 as f32, b.1 as f32 - a.1 as f32);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.) as u32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (a.0 as f32 + dx * t).round() as u32;
            let y = (a.1 as f32 + dy * t).round() as u32;
            fill(img, x, y, 2, 2, color);
        }
    };
    for (idx, r) in rows.iter().enumerate() {
        let mut img = image::RgbImage::from_pixel(CARD_W, CARD_H, rgb(pal.bg));
        let y = 0_u32;
        // Instrument-panel hierarchy: hero number, supporting data, technical metadata.
        draw(&mut img, &body, "RunnerAuto / BENCHMARKS", 40, y + 26, 620, 30., pal.text_display);
        draw(&mut img, &mono, &format!("v{}", env!("CARGO_PKG_VERSION")), 1400, y + 33, 158, 15., pal.text_secondary);
        fill(&mut img, 40, y + 75, 1520, 1, pal.border_visible);
        draw(&mut img, &body, &format!("{} · {}", r.project, r.version), 40, y + 91, 920, 35., pal.text_display);
        draw(&mut img, &mono, &format!("{} · {} s", r.date, r.seconds), 1000, y + 104, 560, 16., pal.text_secondary);

        let metric_labels = [app.tr("FPS MÉDIO", "AVERAGE FPS", "FPS PROMEDIO"), "1% LOW", app.tr("MÁXIMO", "MAXIMUM", "MÁXIMO"), app.tr("PONTUAÇÃO", "SCORE", "PUNTUACIÓN")];
        let values = [number_fmt(r.average, 1), number_fmt(r.low, 1), number_fmt(r.maximum, 1), number_fmt(r.score, 2)];
        // Hero is intentionally larger than the other three metric cells.
        let starts = [40_u32, 540, 886, 1232];
        let widths = [484_u32, 330, 330, 328];
        for i in 0..4 {
            let x = starts[i];
            let w = widths[i];
            box_fill(&mut img, x, y + 151, w, 142);
            draw(&mut img, &mono, metric_labels[i], x + 20, y + 168, w - 40, 18., pal.text_secondary);
            let number_ink = if i == 0 && r.average.is_some() { pal.success } else { pal.text_display };
            draw(&mut img, if i == 0 { &doto } else { &mono }, &values[i], x + 20, y + 199, w - 40, if i == 0 { 72. } else { 52. }, number_ink);
        }

        // Draw a real measured curve. Never reconstruct a timeline from average FPS.
        box_fill(&mut img, 40, y + 310, 1520, 216);
        draw(&mut img, &mono, app.tr("FRAMETIME (MS) · PICO POR 100 MS", "FRAMETIME (MS) · PEAK PER 100 MS", "FRAMETIME (MS) · PICO POR 100 MS"), 60, y + 325, 790, 17., pal.text_secondary);
        let average = format!("{}: {} ms", app.tr("Média da sessão", "Session average", "Media de sesión"), number_fmt(r.frametime_average, 2));
        draw(&mut img, &mono, &average, 1040, y + 325, 500, 17., pal.text_secondary);
        let samples = &r.frametime_tail;
        if samples.len() >= 2 {
            let first = samples.first().unwrap().0;
            let last = samples.last().unwrap().0;
            let span = last.saturating_sub(first).max(1);
            let peak = samples.iter().map(|(_, ms)| *ms).fold(0.001_f64, f64::max);
            let (left, top, width, height) = (135_u32, y + 361, 1372_u32, 122_u32);
            for i in 0..=4 {
                let xx = left + width * i / 4;
                for yy in (top..top + height).step_by(8) { fill(&mut img, xx, yy, 1, 2, pal.border_visible); }
            }
            for i in 0..=2 {
                let yy = top + height * i / 2;
                for xx in (left..left + width).step_by(8) { fill(&mut img, xx, yy, 2, 1, pal.border_visible); }
                draw(&mut img, &mono, &format!("{:.1}", peak * (1. - i as f64 / 2.)), 60, yy.saturating_sub(9), 69, 13., pal.text_secondary);
            }
            let point = |(slot, ms): (u64, f64)| {
                (left + ((slot.saturating_sub(first) as f64 / span as f64).clamp(0., 1.) * width as f64) as u32,
                 top + height - ((ms / peak).clamp(0., 1.) * height as f64) as u32)
            };
            for pair in samples.windows(2) {
                // No connection across gaps where no frames were measured.
                if pair[1].0.saturating_sub(pair[0].0) <= 1 {
                    line(&mut img, point(pair[0]), point(pair[1]), pal.success);
                }
                let (x, yy) = point(pair[0]);
                fill(&mut img, x, yy, 2, 2, pal.success);
            }
            let (x, yy) = point(*samples.last().unwrap());
            fill(&mut img, x, yy, 2, 2, pal.success);
            draw(&mut img, &mono, &format!("-{:.1} s", span as f64 / 10.), left, y + 493, 200, 14., pal.text_secondary);
            draw(&mut img, &mono, "0 s", left + width - 36, y + 493, 50, 14., pal.text_secondary);
        } else {
            draw(&mut img, &body, app.tr("Curva não registrada nesta sessão.", "Curve not recorded for this session.", "Curva no registrada en esta sesión."), 80, y + 407, 1440, 24., pal.text_secondary);
        }

        let group_top = y + 544;
        let group_h = 314;
        // The version/time block, profile and optional hardware are independent.
        let (profile_x, profile_w, hw_x, hw_w) = if r.hardware.is_some() { (362, 704, 1082, 478) } else { (362, 1198, 0, 0) };
        box_fill(&mut img, 40, group_top, 306, group_h);
        draw(&mut img, &mono, app.tr("SESSÃO", "SESSION", "SESIÓN"), 58, group_top + 14, 270, 18., pal.text_secondary);
        fill(&mut img, 58, group_top + 43, 270, 1, pal.border_visible);
        for (i, (k, v)) in [
            (app.tr("Versão", "Version", "Versión"), r.version.clone()),
            (app.tr("Duração", "Duration", "Duración"), format!("{} s", r.seconds)),
            (app.tr("Data UTC", "UTC date", "Fecha UTC"), r.date.clone()),
        ].into_iter().enumerate() {
            let yy = group_top + 58 + i as u32 * 76;
            draw(&mut img, &mono, k, 58, yy, 270, 16., pal.text_secondary);
            draw(&mut img, &body, &v, 58, yy + 25, 270, 23., pal.text_primary);
        }
        box_fill(&mut img, profile_x, group_top, profile_w, group_h);
        draw(&mut img, &mono, app.tr("PERFIL", "PROFILE", "PERFIL"), profile_x + 18, group_top + 14, profile_w - 36, 18., pal.text_secondary);
        fill(&mut img, profile_x + 18, group_top + 43, profile_w - 36, 1, pal.border_visible);
        let names = app.setting_names();
        // Two columns of label/value pairs, with deterministic logical order.
        let inner = (profile_w - 54) / 2;
        for (i, (label, val)) in names.iter().filter_map(|label| r.settings.get(*label).map(|val| (*label, val))).enumerate() {
            let x = profile_x + 18 + (i / 5) as u32 * (inner + 18);
            let yy = group_top + 56 + (i % 5) as u32 * 49;
            draw(&mut img, &mono, label, x, yy, inner, 15., pal.text_secondary);
            draw(&mut img, &body, val, x, yy + 18, inner, 20., pal.text_primary);
        }
        if let Some(hw) = &r.hardware {
            box_fill(&mut img, hw_x, group_top, hw_w, group_h);
            draw(&mut img, &mono, "HARDWARE", hw_x + 18, group_top + 14, hw_w - 36, 18., pal.text_secondary);
            fill(&mut img, hw_x + 18, group_top + 43, hw_w - 36, 1, pal.border_visible);
            for (i, label) in ["GPU", "CPU", "VRAM", "RAM", "Driver"].iter().enumerate() {
                let yy = group_top + 56 + i as u32 * 49;
                draw(&mut img, &mono, label, hw_x + 18, yy, hw_w - 36, 15., pal.text_secondary);
                draw(&mut img, &body, hw.get(*label).map(String::as_str).unwrap_or("—"), hw_x + 18, yy + 18, hw_w - 36, 20., pal.text_primary);
            }
        }
        draw(&mut img, &mono, app.tr("DADOS REGISTRADOS NA SESSÃO", "RECORDED SESSION DATA", "DATOS REGISTRADOS EN LA SESIÓN"), 1120, y + 873, 440, 12., pal.text_secondary);
        image::imageops::replace(&mut output, &img, 0, i64::from(CARD_H) * idx as i64);
    }
    let mut out = std::io::Cursor::new(Vec::new());
    output.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}
fn wayland() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}
#[cfg(target_os = "linux")]
fn portals() -> (bool, bool) {
    pollster::block_on(async {
        use ashpd::zbus::{Connection, Proxy};
        let Ok(conn) = Connection::session().await else {
            return (false, false);
        };
        async fn supported(conn: &Connection, name: &str) -> bool {
            let Ok(p) = Proxy::new(
                conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                name,
            )
            .await
            else {
                return false;
            };
            p.get_property::<u32>("version").await.is_ok()
        }
        (
            supported(&conn, "org.freedesktop.portal.FileChooser").await,
            supported(&conn, "org.freedesktop.portal.Screenshot").await,
        )
    })
}
#[derive(Default)]
struct Sharing {
    scope: usize,
    hardware: bool,
    dark: Option<bool>,
    preview_page: usize,
    key: String,
    feedback: String,
    probe: Option<thread::JoinHandle<(bool, bool)>>,
    support: Option<(bool, bool)>,
    shot: Option<thread::JoinHandle<Result<image::RgbaImage>>>,
    request: Option<(Rect, Instant)>,
    image: Option<(egui::TextureHandle, image::RgbaImage)>,
    crop: Option<Rect>,
}
fn save_bench(ext: &str, data: impl FnOnce() -> Result<Vec<u8>>) -> Result<bool> {
    let Some(mut path) = rfd::FileDialog::new()
        .add_filter(ext, &[ext])
        .set_file_name(format!("RunnerAuto-benchmarks.{ext}"))
        .save_file()
    else {
        return Ok(false);
    };
    if path.extension().is_none() {
        path.set_extension(ext);
        anyhow::ensure!(!path.exists(), "RA-FILE-EXISTS");
    }
    let bytes = data()?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("RA-PATH")?)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(true)
}
fn link_text(service: &str, text: &str) -> Result<String> {
    let mut url = url::Url::parse(if service == "WhatsApp" {
        "https://wa.me/"
    } else {
        "https://t.me/share/url"
    })?;
    if service == "Telegram" {
        url.query_pairs_mut()
            .append_pair("url", env!("CARGO_PKG_REPOSITORY"));
    }
    url.query_pairs_mut().append_pair("text", text);
    Ok(url.to_string())
}
impl RunnerAutoApp {
    fn share_dialog(&self, ctx: &egui::Context, d: &mut Dashboard, rows: &[Run], filtered: &[Run]) {
        let Some(sh) = &mut d.share else { return };
        if rows.is_empty() {
            d.share = None;
            return;
        }
        if sh.support.is_none() && sh.probe.is_none() {
            #[cfg(target_os = "linux")]
            {
                sh.probe = Some(thread::spawn(portals));
            }
            #[cfg(not(target_os = "linux"))]
            {
                sh.support = Some((true, true));
            }
        }
        if sh.probe.as_ref().is_some_and(|j| j.is_finished()) {
            sh.support = sh
                .probe
                .take()
                .and_then(|j| j.join().ok())
                .or(Some((false, false)));
        }
        if sh.probe.is_some() || sh.shot.is_some() || sh.request.is_some() {
            ctx.request_repaint_after(Duration::from_millis(90));
        }

        let mut picture = None;
        if let Some((rect, at)) = sh.request {
            if let Some(img) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let scale = ctx.pixels_per_point();
                let rect = rect.intersect(Rect::from_min_size(
                    pos2(0., 0.),
                    vec2(img.width() as f32, img.height() as f32) / scale,
                ));
                if !rect.is_positive() {
                    sh.request = None;
                    return;
                }
                let part = img.region(&rect, Some(scale));
                picture = image::RgbaImage::from_raw(
                    part.width() as u32,
                    part.height() as u32,
                    part.as_raw().to_vec(),
                );
                sh.request = None;
            } else if at.elapsed() > Duration::from_secs(4) {
                sh.request = None;
                sh.feedback = self
                    .tr(
                        "Captura indisponível",
                        "Capture unavailable",
                        "Captura no disponible",
                    )
                    .into();
            }
        }
        if sh.shot.as_ref().is_some_and(|j| j.is_finished()) {
            picture = sh
                .shot
                .take()
                .and_then(|j| j.join().ok())
                .and_then(Result::ok);
            if picture.is_none() {
                sh.feedback = self
                    .tr(
                        "Captura cancelada ou indisponível",
                        "Capture canceled or unavailable",
                        "Captura cancelada o no disponible",
                    )
                    .into();
            }
        }
        if let Some(img) = picture {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            );
            sh.image = Some((ctx.load_texture("area", color, Default::default()), img));
            sh.crop = None;
        }
        let width = (ctx.screen_rect().width() - 80.).clamp(240., 710.);
        let closed = style::modal(
            ctx,
            &self.pal,
            "share-runs",
            self.tr("Compartilhar", "Share", "Compartir"),
            width,
            |ui| {
                let height = (ctx.screen_rect().height() - 125.).clamp(90., 640.);
                ui.vertical(|ui| {
                    ui.set_max_height(height);
                    ScrollArea::vertical().max_height(height).show(ui, |ui| {
                        self.share_controls(ui, sh, &d.selected, rows, filtered)
                    });
                });
            },
        );
        if closed {
            d.share = None;
        }
    }
    fn share_controls(
        &self,
        ui: &mut Ui,
        sh: &mut Sharing,
        selected: &str,
        rows: &[Run],
        filtered: &[Run],
    ) {
        let (files, portal) = sh.support.unwrap_or_default();
        let ctx = ui.ctx().clone();
        let success = self.tr("Arquivo salvo", "File saved", "Archivo guardado");
        let error = self.tr("Falha ao exportar", "Export failed", "Error al exportar");
        let feedback = |r: Result<bool>| match r {
            Ok(true) => success.into(),
            Ok(false) => String::new(),
            Err(e) => format!("{error} · {e}"),
        };
        if !sh.feedback.is_empty() {
            ui.label(&sh.feedback);
        }
        if let Some((tex, img)) = &sh.image {
            ui.label(self.tr("Arraste para recortar. Confira se a área não contém dados pessoais antes de salvar.","Drag to crop. Check the area for personal data before saving.","Arrastra para recortar. Revisa los datos personales antes de guardar."));
            let size = tex.size_vec2();
            let scale = (ui.available_width() / size.x)
                .min(ctx.screen_rect().height() * 0.48 / size.y)
                .min(1.);
            let response = ui.add(egui::Image::new((tex.id(), size * scale)).sense(Sense::drag()));
            if response.dragged() {
                if let Some((a, b)) =
                    ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
                {
                    sh.crop = Some(
                        Rect::from_two_pos(a, b)
                            .intersect(response.rect)
                            .translate(-response.rect.min.to_vec2())
                            / scale,
                    );
                }
            }
            if let Some(r) = sh.crop {
                ui.painter().rect_stroke(
                    (r * scale).translate(response.rect.min.to_vec2()),
                    0.,
                    Stroke::new(2_f32, kit::GREEN()),
                );
            }
            let mut back = false;
            ui.horizontal_wrapped(|ui| {
                back = kit::button(ui, self.tr("Voltar", "Back", "Volver"), true);
                if kit::button(
                    ui,
                    self.tr("Salvar área", "Save area", "Guardar área"),
                    sh.crop.is_some_and(|r| r.width() >= 2. && r.height() >= 2.),
                ) {
                    let r = sh.crop.unwrap();
                    let start = r.min;
                    sh.feedback = feedback(save_bench("png", || {
                        let piece = image::imageops::crop_imm(
                            img,
                            start.x as u32,
                            start.y as u32,
                            r.width() as u32,
                            r.height() as u32,
                        )
                        .to_image();
                        let mut dst = std::io::Cursor::new(Vec::new());
                        piece.write_to(&mut dst, image::ImageFormat::Png)?;
                        Ok(dst.into_inner())
                    }));
                }
            });
            if back {
                sh.image = None;
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, t) in [
                self.tr("Sessão", "Session", "Sesión"),
                self.tr("Projeto", "Project", "Proyecto"),
                self.tr("Tudo", "Everything", "Todo"),
            ]
            .iter()
            .enumerate()
            {
                if design::tab(ui, t, sh.scope == i) {
                    sh.scope = i;
                    sh.preview_page = 0;
                    sh.feedback.clear();
                }
            }
            ui.checkbox(
                &mut sh.hardware,
                self.tr("Incluir hardware", "Include hardware", "Incluir hardware"),
            );
        });
        let target =
            chosen(filtered, if sh.key.is_empty() { selected } else { &sh.key }).unwrap_or(rows[0]);
        if sh.scope < 2 && !filtered.is_empty() {
            let mut index = filtered
                .iter()
                .position(|r| r.id() == target.id())
                .unwrap_or(0);
            let names = filtered.iter().map(|r| r.title()).collect::<Vec<_>>();
            if design::select(
                ui,
                "share-session",
                self.tr("Sessão", "Session", "Sesión"),
                &names,
                &mut index,
                ui.available_width(),
            ) {
                sh.key = filtered[index].id();
                sh.preview_page = 0;
                sh.feedback.clear();
                return;
            }
        }
        let public = rows
            .iter()
            .filter(|r| match sh.scope {
                0 => r.id() == target.id(),
                1 => r.s.project_id == target.s.project_id,
                _ => true,
            })
            .map(|r| PublicRun::build(self, *r, sh.hardware))
            .collect::<Vec<_>>();
        let lines = public.iter().map(|r| r.lines(self)).collect::<Vec<_>>();
        let text = format!(
            "RunnerAuto · BENCHMARKS\n{}",
            lines
                .iter()
                .map(|l| l.join("\n"))
                .collect::<Vec<_>>()
                .join("\n\n")
        );
        let mut dark = sh.dark.unwrap_or(self.pal.dark);
        ui.horizontal_wrapped(|ui| {
            txt(ui, self.tr("Tema do PNG", "PNG theme", "Tema del PNG"), 13., kit::SUB());
            for (mode, label) in [(true, self.tr("Escuro", "Dark", "Oscuro")), (false, self.tr("Claro", "Light", "Claro"))] {
                if design::tab(ui, label, mode == dark) { dark = mode; sh.dark = Some(mode); }
            }
        });
        sh.preview_page = sh.preview_page.min(public.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            txt(ui, format!("{} · {}/{}", self.tr("Prévia", "Preview", "Vista previa"), sh.preview_page + 1, public.len()), 14., kit::FG());
            if kit::button(ui, self.tr("Anterior", "Previous", "Anterior"), sh.preview_page > 0) { sh.preview_page -= 1; }
            if kit::button(ui, self.tr("Avançar", "Next", "Siguiente"), sh.preview_page + 1 < public.len()) { sh.preview_page += 1; }
        });
        let preview = Frame::none()
            .fill(kit::PANEL())
            .inner_margin(10.)
            .rounding(12.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::vertical()
                    .id_salt("preview")
                    .max_height((ctx.screen_rect().height() * 0.36).max(94.))
                    .show(ui, |ui| {
                        // Exact page of the rasterized PNG, never a truncated text mockup.
                        let id = egui::Id::new("share-card");
                        let tex = public.get(sh.preview_page).and_then(|r| {
                            let key = format!("{dark}|{}|{:?}|{:?}", r.lines(self).join("\n"), r.frametime_average, r.frametime_tail);
                            if let Some(cached) = ui.data(|d| d.get_temp::<(String, egui::TextureHandle)>(id)).filter(|c| c.0 == key) {
                                return Some(cached.1);
                            }
                            let png = card_png(self, std::slice::from_ref(r), dark).ok()?;
                            let img = image::load_from_memory(&png).ok()?.into_rgba8();
                            let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                            let tex = ui.ctx().load_texture("share-card", color, Default::default());
                            ui.data_mut(|d| d.insert_temp(id, (key, tex.clone())));
                            Some(tex)
                        });
                        match tex {
                            Some(t) => { let size = t.size_vec2(); let k = (ui.available_width() / size.x).min(1.); ui.add(egui::Image::new((t.id(), size * k))); }
                            None => { txt(ui, &text, 14., kit::FG()); }
                        }
                    });
            })
            .response
            .rect;
        let unsupported = self.tr(
            "Recurso indisponível neste ambiente.",
            "Feature unavailable in this environment.",
            "Función no disponible en este entorno.",
        );
        if !files {
            ui.label(self.tr(
                "Para salvar, é necessário um seletor de arquivos disponível.",
                "Saving requires an available file chooser.",
                "Para guardar se necesita un selector de archivos disponible.",
            ));
        }
        if wayland() && !portal {
            ui.label(self.tr(
                "O portal de captura do Wayland está indisponível.",
                "The Wayland screenshot portal is unavailable.",
                "El portal de captura de Wayland no está disponible.",
            ));
        }
        ui.horizontal_wrapped(|ui| {
            let clip = cfg!(windows) || wayland() || std::env::var_os("DISPLAY").is_some();
            if kit::button(
                ui,
                self.tr(
                    "Copiar para Discord",
                    "Copy for Discord",
                    "Copiar para Discord",
                ),
                clip,
            ) {
                ctx.copy_text(text.clone());
                sh.feedback = self
                    .tr("Texto copiado", "Text copied", "Texto copiado")
                    .into();
            }
            if !clip {
                ui.label(unsupported);
            }
            for service in ["WhatsApp", "Telegram"] {
                if let Ok(link) = link_text(service, &text) {
                    let ok = link.len() <= 7900;
                    if kit::pill(
                        ui,
                        service,
                        Icon::None,
                        if ok {
                            ""
                        } else {
                            self.tr(
                                "Texto longo demais para um link. Reduza o escopo.",
                                "Too long for a link. Reduce the scope.",
                                "Texto demasiado largo. Reduce el alcance.",
                            )
                        },
                        kit::FG(),
                        ok,
                        false,
                    )
                    .clicked()
                        && ok
                    {
                        sh.feedback = open_url(&link)
                            .err()
                            .map(|e| format!("{error} · {e}"))
                            .unwrap_or_default();
                    }
                }
            }
            for ext in ["png", "csv", "json"] {
                let size_ok =
                    ext != "png" || (!public.is_empty() && public.len() <= MAX_PNG_SESSIONS);
                if kit::pill(
                    ui,
                    &ext.to_uppercase(),
                    Icon::None,
                    if size_ok {
                        ""
                    } else {
                        self.tr(
                            "PNG: até 16 sessões por imagem. Use CSV ou JSON para mais.",
                            "PNG: up to 16 sessions per image. Use CSV or JSON for more.",
                            "PNG: hasta 16 sesiones por imagen. Usa CSV o JSON para más.",
                        )
                    },
                    kit::FG(),
                    files && size_ok,
                    false,
                )
                .clicked()
                    && files
                    && size_ok
                {
                    sh.feedback = feedback(save_bench(ext, || match ext {
                        "png" => card_png(self, &public, dark),
                        "csv" => Ok(bench_csv(&public).into_bytes()),
                        _ => Ok(serde_json::to_vec_pretty(&public)?),
                    }));
                }
            }
            if kit::button(
                ui,
                self.tr("Capturar área", "Capture area", "Capturar área"),
                files && (!wayland() || portal) && sh.shot.is_none() && sh.request.is_none(),
            ) {
                if wayland() {
                    #[cfg(target_os = "linux")]
                    {
                        sh.shot = Some(thread::spawn(|| {
                            let response = pollster::block_on(
                                ashpd::desktop::screenshot::Screenshot::request()
                                    .interactive(true)
                                    .modal(true)
                                    .send(),
                            )?
                            .response()?;
                            let path = response
                                .uri()
                                .to_file_path()
                                .map_err(|_| anyhow::anyhow!("RA-URI"))?;
                            Ok(image::open(path)?.into_rgba8())
                        }));
                    }
                } else {
                    sh.request = Some((preview.intersect(ui.clip_rect()), Instant::now()));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
            }
        });
    }
}
