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
fn card_png(lines: &[Vec<String>]) -> Result<Vec<u8>> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let font =
        FontRef::try_from_slice(include_bytes!("../../assets/fonts/SpaceGrotesk-Medium.ttf"))?;
    let h = 84 + lines.iter().map(|l| l.len() * 32 + 66).sum::<usize>();
    anyhow::ensure!(h <= 30000, "PNG");
    let rgb = |c: Color32| image::Rgb([c.r(), c.g(), c.b()]);
    let mut img = image::RgbImage::from_pixel(1120, h as u32, rgb(kit::BG));
    let draw = |img: &mut image::RgbImage, s: &str, y: usize, size: f32, c: Color32| {
        let scale = font.as_scaled(PxScale::from(size));
        let width = s
            .chars()
            .map(|v| scale.h_advance(scale.glyph_id(v)))
            .sum::<f32>();
        let scale = font.as_scaled(PxScale::from(size * (990. / width).min(1.)));
        let mut x = 54.;
        for v in s.chars() {
            let mut g = scale.scaled_glyph(v);
            g.position = ab_glyph::point(x, y as f32 + scale.ascent());
            x += scale.h_advance(g.id);
            if let Some(t) = font.outline_glyph(g) {
                let b = t.px_bounds();
                t.draw(|i, j, a| {
                    let px = (b.min.x as i32 + i as i32) as u32;
                    let py = (b.min.y as i32 + j as i32) as u32;
                    if let Some(pixel) = img.get_pixel_mut_checked(px, py) {
                        for (val, ink) in pixel.0.iter_mut().zip(rgb(c).0) {
                            *val = (*val as f32 * (1. - a) + ink as f32 * a) as u8;
                        }
                    }
                });
            }
        }
    };
    draw(
        &mut img,
        "RunnerAuto    /    BENCHMARKS",
        18,
        32.,
        kit::GREEN,
    );
    let mut y = 70;
    for group in lines {
        let end = y + group.len() * 32 + 48;
        for j in y..end {
            for x in 24..1096 {
                img.put_pixel(
                    x,
                    j as u32,
                    rgb(if x < 29 { kit::GREEN } else { kit::PANEL }),
                );
            }
        }
        for (i, s) in group.iter().enumerate() {
            draw(
                &mut img,
                s,
                y + 19 + i * 32,
                if i < 2 { 28. } else { 23. },
                if i == 1 {
                    kit::GREEN
                } else if i == 0 {
                    kit::FG
                } else {
                    kit::SUB
                },
            );
        }
        y = end + 18;
    }
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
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
                    Stroke::new(2_f32, kit::GREEN),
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
                self.tr("Tudo", "All", "Todo"),
            ]
            .iter()
            .enumerate()
            {
                if design::tab(ui, t, sh.scope == i) {
                    sh.scope = i;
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
        ui.label(format!(
            "{} · {}",
            self.tr("Prévia", "Preview", "Vista previa"),
            public.len()
        ));
        let preview = Frame::none()
            .fill(kit::PANEL)
            .inner_margin(10.)
            .rounding(12.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::vertical()
                    .id_salt("preview")
                    .max_height((ctx.screen_rect().height() * 0.36).max(94.))
                    .show(ui, |ui| {
                        txt(ui, &text, 14., kit::FG);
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
                        kit::FG,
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
                    ext != "png" || lines.iter().map(|l| l.len() * 32 + 66).sum::<usize>() <= 29916;
                if kit::pill(
                    ui,
                    &ext.to_uppercase(),
                    Icon::None,
                    if size_ok {
                        ""
                    } else {
                        self.tr(
                            "Reduza o escopo para gerar a imagem.",
                            "Reduce the scope for the image.",
                            "Reduce el alcance para la imagen.",
                        )
                    },
                    kit::FG,
                    files && size_ok,
                    false,
                )
                .clicked()
                    && files
                    && size_ok
                {
                    sh.feedback = feedback(save_bench(ext, || match ext {
                        "png" => card_png(&lines),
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
