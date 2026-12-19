//! One presentation for all catalog adapters. Resolve the package once and send
//! that same selection to the installer when the user confirms.
use super::*;

struct Selection {
    release: GithubRelease,
    asset: Option<GithubAsset>,
    native: Option<ProjectKind>,
    compatible: bool,
}
impl Selection {
    fn update_only(&self) -> bool {
        self.native.is_some()
            && self
                .asset
                .as_ref()
                .is_some_and(|a| a.name.to_ascii_lowercase().contains("update"))
    }
    fn package_kind(&self, app: &RunnerAutoApp) -> String {
        let Some(asset) = &self.asset else {
            return "--".into();
        };
        let package = if self.update_only() {
            app.tr("ATUALIZAÇÃO", "UPDATE", "ACTUALIZACIÓN")
        } else if self.native.is_some() {
            app.tr("COMPLETO", "FULL", "COMPLETO")
        } else if asset.name.to_ascii_lowercase().ends_with(".exe") {
            app.tr("EXECUTÁVEL", "EXECUTABLE", "EJECUTABLE")
        } else {
            "ZIP"
        };
        let channel = if self.release.prerelease {
            app.tr("Pré-lançamento", "Pre-release", "Prelanzamiento")
        } else {
            app.tr("Lançamento", "Release", "Lanzamiento")
        };
        format!("{package} / {channel}")
    }
}
fn date(r: &GithubRelease) -> &str {
    r.published_at
        .as_deref()
        .and_then(|v| v.get(..10))
        .unwrap_or("--")
}
fn published(r: &GithubRelease) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(r.published_at.as_deref()?).ok()
}
fn numbers(s: &str) -> Option<Vec<u64>> {
    s.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|v| v.parse().ok())
        .collect()
}
fn compare(
    selected: &GithubRelease,
    installed: Option<&str>,
    prior: Option<&GithubRelease>,
) -> Operation {
    let Some(old) = installed else {
        return Operation::Install;
    };
    if old == selected.tag_name {
        return Operation::Reinstall;
    }
    let order = published(selected)
        .zip(prior.and_then(published))
        .map(|(a, b)| a.cmp(&b))
        .filter(|c| !c.is_eq())
        .or_else(|| {
            numbers(&selected.tag_name)
                .zip(numbers(old))
                .map(|(a, b)| a.cmp(&b))
        });
    match order {
        Some(std::cmp::Ordering::Greater) => Operation::Update,
        _ => Operation::Version,
    }
}
impl RunnerAutoApp {
    pub(crate) fn package_action(
        &self,
        card: HomeProjectCard,
        release: &GithubRelease,
        installed: Option<&str>,
    ) -> Operation {
        let list = match card.larp_kind() {
            Some(ProjectKind::LarpCity) => &self.larp_city_releases[..],
            Some(ProjectKind::LarpNeo) => &self.larp_neo_releases[..],
            Some(ProjectKind::LarpZero) => &self.larp_zero_releases[..],
            Some(ProjectKind::LarpAmd) => &self.larp_amd_releases[..],
            None => self.engine_releases(card),
        };
        compare(
            release,
            installed,
            list.iter().find(|r| Some(r.tag_name.as_str()) == installed),
        )
    }
    pub(crate) fn newest_engine(
        &self,
        card: HomeProjectCard,
        gpu: GpuVendor,
    ) -> Option<&GithubRelease> {
        self.engine_releases(card)
            .iter()
            .filter(|r| engine_release_installable(card, gpu, r))
            .min_by_key(|r| (r.prerelease, std::cmp::Reverse(published(r))))
    }
    fn pending_releases(&self) -> impl Iterator<Item = (HomeProjectCard, String)> + '_ {
        let native = self.config.installations.iter().filter_map(|r| {
            let card = port_manager::native_card(r.project);
            let latest = self.latest_for_install(r)?.release;
            (self.package_action(card, &latest, Some(&r.version)) == Operation::Update)
                .then_some((card, latest.tag_name))
        });
        let external = self.config.external_engine_installations.iter().filter_map(|r| {
            if r.linked || !self.external_engine_supported(r.project)
                || external_engine_record_gpu(r) != Some(self.gpu.vendor) {
                return None;
            }
            let latest = self.newest_engine(r.project, self.gpu.vendor)?;
            (self.package_action(r.project, latest, Some(&r.version)) == Operation::Update)
                .then(|| (r.project, latest.tag_name.clone()))
        });
        native.chain(external)
    }

    pub(crate) fn pending_updates(&self) -> usize {
        self.pending_releases().count()
    }

    // Native sources arrive together. Each external catalog completes independently.
    pub(crate) fn notify_project_updates(&mut self, external: Option<HomeProjectCard>) {
        let changes: Vec<_> = self.pending_releases().filter(|(card, _)| {
            match external {
                Some(project) => *card == project,
                None => card.larp_kind().is_some_and(|k| !self.catalog_release_errors.contains_key(&k)),
            }
        }).collect();
        for (card, tag) in changes {
            self.notifications.push_project_update(self.locale, card.label(), &tag);
        }
    }

    fn package_selection(&self) -> Option<Selection> {
        let card = self.selected_home_project;
        if let Some(project) = card.larp_kind() {
            let item = self.selected_release()?;
            let compatible = item.project == project
                && (project != ProjectKind::LarpZero || larp_zero::hardware(self.gpu.vendor, &self.gpu.names, cpu_supports_avx2()))
                && asset_is_compatible(
                    project,
                    &item.release,
                    &item.asset,
                    self.config.platform,
                    self.gpu.vendor,
                );
            Some(Selection {
                release: item.release,
                asset: Some(item.asset),
                native: Some(project),
                compatible,
            })
        } else {
            let release = self.selected_engine_release(card)?;
            let asset = engine_asset(card, &release).cloned();
            let compatible = self.external_engine_supported(card)
                && engine_release_installable(card, self.gpu.vendor, &release);
            Some(Selection {
                release,
                asset,
                native: None,
                compatible,
            })
        }
    }
    pub(super) fn package_requirements(&self) -> (u64, bool) {
        if let Some(item) = self.package_selection() {
            return (
                item.asset.map_or(0, |a| a.size.saturating_mul(2)),
                item.compatible,
            );
        }
        (
            0,
            if self.selected_home_project.is_external_engine() {
                self.external_engine_supported(self.selected_home_project)
            } else {
                !self.catalog_loaded
            },
        )
    }
    fn version_about(&self, project: HomeProjectCard) -> &'static str {
        match project {
            HomeProjectCard::LarpNeo => self.tr(
                "Edição C++ experimental. Apenas versões de pré-lançamento.",
                "Experimental C++ edition. Pre-release builds only.",
                "Edición experimental en C++. Solo versiones preliminares.",
            ),
            HomeProjectCard::LarpZero => self.tr(
                "Fork de Gatewayzero para Radeon RDNA 2–4. Windows x64 e AVX2. NVIDIA também é compatível.",
                "Gatewayzero fork for Radeon RDNA 2–4. Windows x64 and AVX2. NVIDIA is also supported.",
                "Fork de Gatewayzero para Radeon RDNA 2–4. Windows x64 y AVX2. También admite NVIDIA.",
            ),
            HomeProjectCard::LarpAmd => self.tr(
                "Pacotes para placas AMD Radeon.",
                "Packages for AMD Radeon cards.",
                "Paquetes para tarjetas AMD Radeon.",
            ),
            HomeProjectCard::LarpCity => self.tr(
                "Pacotes para NVIDIA, AMD e Linux / Proton.",
                "Packages for NVIDIA, AMD and Linux / Proton.",
                "Paquetes para NVIDIA, AMD y Linux / Proton.",
            ),
            _ => {
                if project == HomeProjectCard::RadeonCity {
                    self.tr("Motor Radeon City 0.6.1 para AMD Radeon. Usa os shaders do Sherex AMD 2.4.28 e mantém saves separados.", "Radeon City 0.6.1 engine for AMD Radeon. Uses Sherex AMD 2.4.28 shaders and keeps saves separate.", "Motor Radeon City 0.6.1 para AMD Radeon. Usa los shaders de Sherex AMD 2.4.28 y guarda las partidas por separado.")
                } else if project == HomeProjectCard::Clancy {
                    self.tr("Execução direta no Windows x64 com Direct3D 12. Suporta AMD, NVIDIA e Intel Arc.", "Direct launch on Windows x64 with Direct3D 12. Supports AMD, NVIDIA and Intel Arc.", "Inicio directo en Windows x64 con Direct3D 12. Compatible con AMD, NVIDIA e Intel Arc.")
                } else if project == HomeProjectCard::VodkaRdna {
                    self.tr("Fork de VGLALALA para Radeon. Média de 41,6 FPS na RX 7900 XTX em 1080p, Series X, sem upscaling ou geração de quadros.", "Radeon fork by VGLALALA. Average of 41.6 FPS on RX 7900 XTX at 1080p, Series X, without upscaling or frame generation.", "Fork de VGLALALA para Radeon. Media de 41,6 FPS en RX 7900 XTX a 1080p, Series X, sin reescalado ni generación de fotogramas.")
                } else if project == HomeProjectCard::SherexAmd {
                    self.tr(
                    "Projeto AMD derivado de VODKA; perfis e opções suportados são aplicados pelo RunnerAuto, sem abrir o launcher gráfico.",
                    "AMD project derived from VODKA; supported profiles and settings are applied by RunnerAuto without opening the graphical launcher.",
                    "Proyecto AMD derivado de VODKA; RunnerAuto aplica los perfiles y opciones compatibles sin abrir el launcher gráfico.",
                )
                } else if project == HomeProjectCard::Jaxe {
                    self.tr(
                    "Compatibilidade Xbox Series para Windows, otimizada para GPUs AMD Radeon RX 6000 ou mais recentes. O RunnerAuto baixa a release oficial e inicia pelo CLI.",
                    "Xbox Series compatibility for Windows, tuned for AMD Radeon RX 6000 or newer. RunnerAuto downloads the official release and launches through its CLI.",
                    "Compatibilidad Xbox Series para Windows, optimizada para AMD Radeon RX 6000 o más nuevas. RunnerAuto descarga la release oficial e inicia por CLI.",
                )
                } else if project == HomeProjectCard::Vodka {
                    self.tr(
                    "Runtime CLI Windows x64. Radeon RDNA2+ pode apresentar instabilidade em algumas versões; em AMD, comece com FSR e Frame Generation desligado.",
                    "Windows x64 runtime CLI. Radeon RDNA2+ may be unstable on some versions; on AMD, start with FSR and Frame Generation off.",
                    "Runtime CLI Windows x64. Radeon RDNA2+ puede presentar inestabilidad en algunas versiones; en AMD, empieza con FSR y Frame Generation desactivado.",
                )
                } else {
                    self.tr(
                        "Motor CLI independente, sem launcher gráfico.",
                        "Standalone CLI engine, without a graphical launcher.",
                        "Motor CLI independiente, sin launcher gráfico.",
                    )
                }
            }
        }
    }
    fn version_block(&self, project: HomeProjectCard) -> Option<&'static str> {
        if project == HomeProjectCard::LarpZero && (self.config.platform != TargetOs::Windows
            || !larp_zero::hardware(self.gpu.vendor, &self.gpu.names, cpu_supports_avx2())) {
            return Some(self.tr(
                "Larp Zer0 AMD requer Windows x64 e AVX2. GPUs compatíveis incluem Radeon RDNA 2–4 e NVIDIA.",
                "Larp Zer0 AMD requires Windows x64 and AVX2. Supported GPUs include Radeon RDNA 2–4 and NVIDIA.",
                "Larp Zer0 AMD requiere Windows x64 y AVX2. Las GPU compatibles incluyen Radeon RDNA 2–4 y NVIDIA.",
            ));
        }
        if !project.is_external_engine() {
            return None;
        }
        let supported = self.external_engine_supported(project);
        match (project, self.config.platform, self.gpu.vendor) {
            _ if supported => None,
            (_, TargetOs::Linux, _) => Some(self.tr(
                "Instalação do motor CLI disponível nesta versão somente para Windows x64.",
                "CLI engine installation is available only on Windows x64 in this version.",
                "La instalación del motor CLI solo está disponible en Windows x64 en esta versión.",
            )),
            (HomeProjectCard::Clancy, _, _) => Some(self.tr("Clancy requer Windows x64 e GPU AMD, NVIDIA ou Intel Arc.", "Clancy requires Windows x64 and AMD, NVIDIA or Intel Arc graphics.", "Clancy requiere Windows x64 y GPU AMD, NVIDIA o Intel Arc.")),
            (HomeProjectCard::RadeonCity, _, _) => Some(self.tr("Radeon City requer Windows x64 e AMD Radeon compatível.", "Radeon City requires Windows x64 and compatible AMD Radeon graphics.", "Radeon City requiere Windows x64 y AMD Radeon compatible.")),
            (HomeProjectCard::VodkaRdna, _, _) => Some(self.tr("VODKA RDNA requer Windows x64, AVX2 e Radeon RDNA2+.", "VODKA RDNA requires Windows x64, AVX2 and Radeon RDNA2+.", "VODKA RDNA requiere Windows x64, AVX2 y Radeon RDNA2+.")),
            (HomeProjectCard::Vodka, _, GpuVendor::Nvidia) => Some(self.tr(
                "VODKA exige CPU x64 com AVX2. Instalação bloqueada neste processador.",
                "VODKA requires an x64 CPU with AVX2. Installation is blocked on this processor.",
                "VODKA requiere una CPU x64 con AVX2. La instalación está bloqueada en este procesador.",
            )),
            (HomeProjectCard::Vodka, _, GpuVendor::Amd) => Some(self.tr(
                "VODKA em Radeon é experimental: requer RDNA2+ (RX 6000/7000/9000), AVX2 e release estável v0.7.0+.",
                "VODKA on Radeon is experimental: requires RDNA2+ (RX 6000/7000/9000), AVX2, and stable release v0.7.0+.",
                "VODKA en Radeon es experimental: requiere RDNA2+ (RX 6000/7000/9000), AVX2 y una versión estable v0.7.0 o posterior.",
            )),
            (HomeProjectCard::Vodka, _, _) => Some(self.tr(
                "VODKA aceita NVIDIA e AMD Radeon RDNA2+ experimental, além de exigir CPU x64 com AVX2.",
                "VODKA supports NVIDIA and experimental AMD Radeon RDNA2+, and requires an x64 CPU with AVX2.",
                "VODKA admite NVIDIA y AMD Radeon RDNA2+ experimental, y requiere una CPU x64 con AVX2.",
            )),
            (HomeProjectCard::SherexAmd, _, _) => Some(self.tr(
                "Sherex AMD requer Windows x64 com GPU AMD Radeon.",
                "Sherex AMD requires Windows x64 with an AMD Radeon GPU.",
                "Sherex AMD requiere Windows x64 con una GPU AMD Radeon.",
            )),
            (HomeProjectCard::Jaxe, _, _) => Some(self.tr(
                "JAXE aceita somente GPU AMD Radeon RX 6000 ou mais recente.",
                "JAXE supports only AMD Radeon RX 6000 or newer GPUs.",
                "JAXE solo admite GPU AMD Radeon RX 6000 o posteriores.",
            )),
            (HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder, _, _) => Some(self.tr("Requer Windows x64 e GPU AMD ou NVIDIA.", "Requires Windows x64 and AMD or NVIDIA GPU.", "Requiere Windows x64 y GPU AMD o NVIDIA.")),
            _ => Some(self.tr(
                "MiniXS requer Windows x64 e GPU AMD ou NVIDIA.",
                "MiniXS requires Windows x64 and an AMD or NVIDIA GPU.",
                "MiniXS requiere Windows x64 y una GPU AMD o NVIDIA.",
            )),
        }
    }
    pub(crate) fn draw_col_version(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let card = self.selected_home_project;
        let native = card.larp_kind();
        let working = self.working || self.game_workload_active();
        let selected = self.package_selection();
        let selected_tag = selected.as_ref().map(|p| p.release.tag_name.as_str());
        let installed = if let Some(kind) = native {
            self.config
                .installations
                .iter()
                .find(|r| {
                    r.project == kind
                        && r.platform == self.config.platform
                        && r.gpu == self.gpu.vendor
                })
                .map(|r| r.version.clone())
        } else {
            self.external_engine_installation(card).map(|r| r.version)
        };
        let loaded = if native.is_some() {
            self.catalog_loaded
        } else {
            self.engine_releases_loaded.contains(&card)
        };
        let error = match native {
            Some(kind) => self.catalog_release_errors.get(&kind),
            None => self.engine_release_errors.get(&card),
        }
        .cloned();
        let options = if native.is_some() {
            self.current_releases()
        } else {
            Vec::new()
        };
        let releases: Vec<&GithubRelease> = if native.is_some() {
            options.iter().map(|o| &o.release).collect()
        } else {
            self.engine_releases(card).iter().collect()
        };
        let latest = if native.is_some() {
            releases.first().copied()
        } else {
            self.newest_engine(card, self.gpu.vendor)
        };
        let current = error.is_none()
            && latest.is_some_and(|v| Some(v.tag_name.as_str()) == selected_tag)
            && installed.as_deref() == selected_tag;
        let tags: Vec<_> = releases.iter().map(|r| r.tag_name.clone()).collect();
        let items: Vec<_> = releases
            .iter()
            .map(|r| {
                let label = format!("{} · {}", r.tag_name, date(r));
                let mut tooltip = format!(
                    "{} · {}",
                    r.name.as_deref().unwrap_or(&r.tag_name),
                    if r.prerelease {
                        self.tr("Pré-lançamento", "Pre-release", "Prelanzamiento")
                    } else {
                        self.tr("Lançamento", "Release", "Lanzamiento")
                    }
                );
                if native.is_none() && !engine_release_installable(card, self.gpu.vendor, r) {
                    tooltip.push_str(self.tr(
                        " · Somente consulta",
                        " · View only",
                        " · Solo consulta",
                    ))
                }
                ListItem {
                    label,
                    tooltip,
                    selected: Some(r.tag_name.as_str()) == selected_tag,
                }
            })
            .collect();
        let mut picked = None;
        let mut install = false;
        let mut refresh = false;
        let mut toggle_notes = false;
        let mut link = None;
        let target = self.profile_height_target();
        let slot = self.home_col_slot;
        let natural = measured_profile_card(self.card(), ui, target, |ui| {
            card_header(
                ui,
                &pal,
                Glyph::Cube,
                self.tr("Versões", "Versions", "Versiones"),
                |ui| {
                    if style::icon_button(
                        ui,
                        &pal,
                        Icon::Refresh,
                        self.tr(
                            "Verificar atualizações",
                            "Check updates",
                            "Buscar actualizaciones",
                        ),
                        !working && !self.catalog_fetching,
                    )
                    .clicked()
                    {
                        refresh = true
                    }
                    self.history_button(ui, installed.is_some());
                },
            );
            if !loaded && items.is_empty() {
                let paused = self.game_is_running() && !self.catalog_fetching;
                ui.label(style::body(
                    &pal,
                    if paused {
                        self.tr(
                            "Catálogo pausado durante o jogo",
                            "Catalog paused while playing",
                            "Catálogo en pausa durante el juego",
                        )
                    } else {
                        self.tr(
                            "Consultando versões…",
                            "Checking versions…",
                            "Buscando versiones…",
                        )
                    },
                ));
                if self.catalog_fetching {
                    style::segment_bar(
                        ui,
                        &pal,
                        None,
                        ui.available_width().min(240.),
                        7.,
                        pal.success,
                    );
                }
                return;
            }
            let (badge, color) = match native {
                Some(kind) => (
                    kind.channel().label(self.locale),
                    kind.channel().color(&pal),
                ),
                None => (card.badge(self.locale), pal.success),
            };
            version_hero(
                ui,
                &pal,
                selected_tag.unwrap_or("--"),
                self.version_about(card),
                card.repository(),
                badge,
                color,
            );
            picked = choice_list(
                ui,
                &pal,
                card.memory_filter_id(),
                self.tr("Outras versões", "Other versions", "Otras versiones"),
                &items,
                !working && !items.is_empty(),
            );
            ui.add_space(style::SP_SM);
            if let Some(error) = &error {
                status_banner(
                    ui,
                    Glyph::Bolt,
                    pal.warning,
                    &format!(
                        "{} · {}",
                        self.tr(
                            "Não foi possível atualizar o catálogo",
                            "Catalog refresh failed",
                            "No se pudo actualizar el catálogo"
                        ),
                        error
                    ),
                );
            }
            if let Some(item) = &selected {
                let asset = item.asset.as_ref();
                let size = asset
                    .filter(|a| a.size > 0)
                    .map(|a| format_bytes(a.size))
                    .unwrap_or_else(|| self.tr("N/D", "N/A", "N/D").into());
                style::stat_row(
                    ui,
                    &pal,
                    self.tr("Arquivo", "File", "Archivo"),
                    asset.map_or("--", |a| a.name.as_str()),
                    pal.text_primary,
                );
                style::stat_row(
                    ui,
                    &pal,
                    self.tr("Tamanho", "Size", "Tamaño"),
                    &size,
                    pal.text_primary,
                );
                style::stat_row(
                    ui,
                    &pal,
                    self.tr("Publicada em", "Published on", "Publicado el"),
                    date(&item.release),
                    pal.text_primary,
                );
                style::stat_row_last(
                    ui,
                    &pal,
                    self.tr("Tipo", "Type", "Tipo"),
                    &item.package_kind(self),
                    if item.release.prerelease {
                        pal.warning
                    } else {
                        pal.text_primary
                    },
                );
                ui.add_space(style::SP_SM);
                let op = self.package_action(card, &item.release, installed.as_deref());
                let blocked=self.version_block(card).or_else(||if !item.compatible{Some(self.tr("Pacote incompatível ou indisponível.","Package incompatible or unavailable.","Paquete incompatible o no disponible."))}
                    else if item.update_only()&&installed.is_none(){Some(self.tr("Este pacote UPDATE exige uma instalação anterior. Escolha uma release FULL.","This UPDATE package requires a previous installation. Choose a FULL release.","Este paquete UPDATE requiere una instalación anterior. Elige una versión FULL."))}
                    else{None});
                let top = ui.cursor().top();
                if let Some(reason) = blocked {
                    status_banner(ui, Glyph::Bolt, pal.warning, reason)
                } else if current {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
                        paint_glyph(ui.painter(), Glyph::Check, rect.shrink(1.), pal.success);
                        ui.label(style::body(
                            &pal,
                            self.tr(
                                "Projeto instalado e já na versão mais recente.",
                                "Project is installed and already up to date.",
                                "El proyecto está instalado y ya está actualizado.",
                            ),
                        ));
                    });
                } else if let Some(version) = &installed {
                    let msg = match op {
                        Operation::Update => self.tr(
                            "Uma nova versão está disponível.",
                            "A new version is available.",
                            "Hay una nueva versión disponible.",
                        ),
                        Operation::Reinstall => self.tr(
                            "A versão selecionada já está instalada.",
                            "The selected version is installed.",
                            "La versión seleccionada ya está instalada.",
                        ),
                        _ => self.tr("Versão instalada", "Installed version", "Versión instalada"),
                    };
                    ui.label(style::body(&pal, &format!("{msg} · {version}")));
                }
                ui.add_space((22. - (ui.cursor().top() - top)).max(0.));
                let state = if blocked.is_some() {
                    self.tr("Indisponível", "Unavailable", "No disponible")
                } else if current {
                    self.tr(
                        "Versão atual instalada",
                        "Current version installed",
                        "Versión actual instalada",
                    )
                } else {
                    match op {
                        Operation::Update => self.tr(
                            "Nova versão disponível",
                            "New version available",
                            "Nueva versión disponible",
                        ),
                        Operation::Reinstall => {
                            self.tr("Versão instalada", "Installed version", "Versión instalada")
                        }
                        Operation::Version => {
                            self.tr("Outra versão", "Other version", "Otra versión")
                        }
                        _ => self.tr(
                            "Pronto para instalar",
                            "Ready to install",
                            "Listo para instalar",
                        ),
                    }
                };
                let label = if self.installing {
                    self.operation.ongoing(self.locale)
                } else {
                    op.verb(self.locale)
                };
                let enabled = !working && blocked.is_none() && picked.is_none();
                let caption = state.to_uppercase();
                let needed = ui.fonts(|f| {
                    f.layout_no_wrap(
                        caption.clone(),
                        style::mono(style::FS_9),
                        pal.text_secondary,
                    )
                    .size()
                    .x + f
                        .layout_no_wrap(label.to_uppercase(), style::mono(13.), pal.text_primary)
                        .size()
                        .x
                }) + 102.;
                let stacked = ui.available_width() < needed;
                if stacked {
                    ui.label(
                        RichText::new(&caption)
                            .font(style::mono(style::FS_9))
                            .color(pal.text_secondary),
                    );
                }
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        install = style::button(
                            ui,
                            &pal,
                            label,
                            BtnKind::Success,
                            Icon::Download,
                            enabled,
                        )
                        .clicked();
                        if !stacked {
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(caption)
                                            .font(style::mono(style::FS_9))
                                            .color(pal.text_secondary),
                                    );
                                },
                            );
                        }
                    })
                });
            } else if error.is_none() {
                let msg=self.version_block(card).unwrap_or_else(||self.tr("Nenhuma versão compatível encontrada. Verifique a plataforma, a GPU e a conexão.","No compatible version found. Check the platform, GPU and connection.","No se encontró una versión compatible. Comprueba la plataforma, la GPU y la conexión."));
                ui.label(style::body(&pal, msg));
            }
            ui.add_space(style::SP_SM);
            link = self.project_links(ui, card, None, Some(&mut toggle_notes));
            if self.show_release_notes {
                ui.add_space(style::SP_SM);
                egui::ScrollArea::vertical()
                    .id_salt(("notes", card, selected_tag))
                    .max_height(220.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        bounded_label(
                            ui,
                            selected
                                .as_ref()
                                .and_then(|v| v.release.body.as_deref())
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or(self.tr(
                                    "Esta release não possui notas.",
                                    "This release has no notes.",
                                    "Esta versión no tiene notas.",
                                )),
                            style::sans(style::FS_13),
                            pal.text_primary,
                        );
                    });
            }
        });
        if slot < 3 {
            self.home_nat[slot] = natural;
        }
        if let Some(tag) = picked.and_then(|i| tags.get(i)) {
            self.show_release_notes = false;
            if native.is_some() {
                self.selected_release_tag = tag.clone()
            } else {
                self.selected_engine_tags.insert(card, tag.clone());
            }
        } else if install {
            if let Some(item) = selected {
                if let (Some(project), Some(asset)) = (native, item.asset) {
                    self.start_install(
                        ReleaseOption {
                            project,
                            release: item.release,
                            asset,
                        },
                        installed.is_some(),
                    );
                } else if native.is_none() {
                    self.start_engine_download(card, item.release);
                }
            }
        }
        if toggle_notes {
            self.show_release_notes = !self.show_release_notes;
        }
        if let Some(url) = link {
            self.open_project_link(&url);
        }
        if refresh {
            self.refresh_catalog();
        }
    }
}

#[cfg(test)]
mod unified_tests {
    use super::*;
    fn release(file: &str) -> GithubRelease {
        GithubRelease {
            tag_name: "v1.0.0".into(),
            name: None,
            body: None,
            published_at: Some("2026-12-18T03:00:00Z".into()),
            html_url: None,
            prerelease: false,
            assets: vec![GithubAsset {
                name: file.into(),
                browser_download_url: format!("https://example.invalid/{file}"),
                size: 1048576,
                digest: None,
            }],
        }
    }
    #[test]
    fn selects_operation_by_release_and_installed_version() {
        let r = release("sample.zip");
        for (old, action) in [
            (None, Operation::Install),
            (Some("v1.0.0"), Operation::Reinstall),
            (Some("v0.9.9"), Operation::Update),
            (Some("v2.0.0"), Operation::Version),
            (Some("dev"), Operation::Version),
        ] {
            assert_eq!(compare(&r, old, None), action);
        }
        assert_eq!(Operation::Update.ongoing(UiLocale::PtBr), "Atualizando");
        assert_eq!(Operation::Reinstall.ongoing(UiLocale::PtBr), "Reinstalando");
        assert_eq!(
            Operation::removal(false).ongoing(UiLocale::PtBr),
            "Desinstalando"
        );
    }
    #[test]
    fn project_notices_follow_each_catalog_and_skip_failed_sources() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
            install_root: temp.path().into(), ..Default::default()
        }, false);
        app.locale = UiLocale::PtBr;
        app.config.platform = TargetOs::Windows;
        app.gpu.vendor = GpuVendor::Amd;
        app.notifications.clear();
        app.config.installations.push(Installation {
            id: "city".into(), project: ProjectKind::LarpCity, version: "v0.9.9".into(),
            platform: TargetOs::Windows, gpu: GpuVendor::Amd, path: temp.path().into(),
            install_root: temp.path().into(), installed_at: String::new(), game_dir: None,
            applied_profile: None, applied_profile_revision: 0,
        });
        app.larp_city_releases = vec![release("larp-windows-amd-FULL.zip")];
        app.catalog_release_errors.insert(ProjectKind::LarpCity, "offline".into());
        app.notify_project_updates(None);
        assert!(app.notifications.is_empty());
        app.catalog_release_errors.clear();
        app.notify_project_updates(None);
        assert_eq!(app.notifications.entries()[0].message, "LarpCity · Nova versão disponível: v1.0.0");
        app.config.external_engine_installations.push(ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs, gpu: Some(GpuVendor::Amd), version: "v0.9.9".into(),
            executable: temp.path().join("MiniXS.exe"), path: temp.path().into(),
            installed_at: String::new(), game_dir: None, game_executable: None, linked: false,
        });
        app.minixs_releases = vec![release("MiniXS.exe")];
        app.notify_project_updates(Some(HomeProjectCard::Clancy));
        assert_eq!(app.notifications.len(), 1);
        app.notify_project_updates(Some(HomeProjectCard::MiniXs));
        assert_eq!(app.notifications.entries()[0].message, "MiniXS · Nova versão disponível: v1.0.0");
        app.config.external_engine_installations[0].version = "v1.0.0".into();
        app.notifications.clear();
        app.notify_project_updates(Some(HomeProjectCard::MiniXs));
        assert!(app.notifications.is_empty());
    }

    #[test]
    fn package_fields_render_for_every_project() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: temp.path().into(),
                ..Default::default()
            },
            false,
        );
        app.gpu.vendor = GpuVendor::Amd;
        app.config.platform = TargetOs::Windows;
        app.catalog_loaded = true;
        let native = release("larp-windows-amd-FULL.zip");
        app.larp_city_releases = vec![native.clone()];
        app.larp_zero_releases = vec![release("larp-Zer0-AMD-1.0.0.zip")];
        app.larp_amd_releases = vec![native.clone()];
        app.larp_neo_releases = vec![GithubRelease {
            prerelease: true,
            ..native
        }];
        app.minixs_releases = vec![release("MiniXS.exe")];
        app.vodka_releases = vec![release("vodka-win64.zip")];
        app.vodka_rdna_releases = vec![release("vodka-rdna-win64.zip")];
        app.sherex_releases = vec![release("Sherex-AMD-2.5.28-win64.zip")];
        app.jaxe_releases = vec![release("jaxe-v2026.12.18.6.zip")];
        app.radeon_city_releases = vec![release("RadeonCity_0.6.0_RX7600.zip")];
        app.clancy_releases = vec![release("Clancy-1.10.0.zip")];
        app.kovak_releases = vec![release("kovak-win64.zip")];
        app.shadder_releases = vec![release("shadder-v10.0-windows.zip")];
        for card in HomeProjectCard::ALL {
            app.selected_home_project = card;
            if let Some(k) = card.larp_kind() {
                app.selected_project = k;
            } else {
                app.engine_releases_loaded.insert(card);
            }
            for (locale, labels) in [
                (
                    UiLocale::PtBr,
                    ["Arquivo", "Tamanho", "Publicada em", "Tipo"],
                ),
                (UiLocale::En, ["File", "Size", "Published on", "Type"]),
                (UiLocale::Es, ["Archivo", "Tamaño", "Publicado el", "Tipo"]),
            ] {
                app.locale = locale;
                let output = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(374.);
                        app.draw_col_version(ui);
                    });
                });
                let mut texts = Vec::new();
                for s in output.shapes {
                    if let egui::Shape::Text(t) = s.shape {
                        texts.push(t.galley.text().to_uppercase())
                    }
                }
                for label in labels.into_iter().chain(["2026-12-18", "1.0 MB"]) {
                    assert!(texts.contains(&label.to_uppercase()), "{card:?} {texts:?}");
                }
                assert!(app.package_selection().unwrap().asset.is_some(), "{card:?}");
            }
        }
    }
}
