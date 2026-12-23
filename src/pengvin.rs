//! PengVIn 0.3.0. Data provenance and native import limitations in docs/PENGVIN.md.
use super::*;
use serde_json::Value;


#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(crate) executable: Option<PathBuf>,
    pub(crate) skip_detection: bool,
    pub(crate) library_root: Option<PathBuf>,
    pub(crate) game_dir: Option<PathBuf>,
    pub(crate) overrides: BTreeMap<String,Value>,
    /// Last preset picked in the header/Home selector, and the manual state it replaced.
    pub(crate) preset: Option<String>,
    pub(crate) custom: Option<BTreeMap<String,Value>>,
    pub(crate) initialized: bool,
    pub(crate) payload: Value,
}

impl Settings {
    pub(super) fn linked(&self) -> bool {
        self.executable.as_ref().is_some_and(|p| p.is_file())
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn check_binary(path: &Path) -> Result<PathBuf> {
    editor::linux::executable(path)
}

pub(super) fn bases() -> &'static [Value; 4] {
    static DATA: std::sync::OnceLock<[Value; 4]> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        [
            include_str!("../data/pengvin/PengVIn-series_s.json"),
            include_str!("../data/pengvin/PengVIn-series_x.json"),
            include_str!("../data/pengvin/PengVIn-ps5.json"),
            include_str!("../data/pengvin/PengVIn-ps5_pro.json"),
        ]
        .map(|s| {
            serde_json::from_str::<Value>(s).expect("PengVIn JSON")["payload"]["graphics"].clone()
        })
    })
}

pub(super) fn mapped(i: usize, key: &str) -> Option<&'static str> {
    let g = bases().get(i)?;
    match key {
        "texture_detail" => match g["texture_quality"].as_str()? {
            "medium" => Some("1 level down"),
            "high" => Some("full"),
            _ => None,
        },
        "draw_scale" if g["lod_scale"].as_f64() == Some(1.0) => Some("100%"),
        "directional_shadow_quality" => g["sun_shadow_quality"].as_str(),
        "global_illumination_quality"
        | "lighting_quality"
        | "local_shadow_quality"
        | "mirror_quality"
        | "particle_quality"
        | "reflection_quality"
        | "subsurface_scatter_quality"
        | "tessellation"
        | "decal_quality" => g[key].as_str(),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", test))]
mod editor {
    use super::*;
    #[cfg(test)] use crate::preset_exchange::PresetDocument;
    #[cfg(test)] use serde_json::json;

    #[cfg(test)]
    const SCALE: [&str; 6] = [
        "native",
        "ultra_quality",
        "quality",
        "balanced",
        "performance",
        "ultra_performance",
    ];

    #[cfg(test)]
    fn valid(data: &Value) -> bool {
        let Some(obj) = data.as_object() else {
            return false;
        };
        if obj.is_empty() || obj.keys().any(|k| k != "graphics" && k != "display") {
            return false;
        }
        if let Some(g) = obj.get("graphics") {
            let Some(fields) = g.as_object() else {
                return false;
            };
            if fields.len() != 69
                || !fields
                    .iter()
                    .all(|(k, v)| bases().iter().any(|b| b.get(k) == Some(v)))
            {
                return false;
            }
        }
        if let Some(d) = obj.get("display") {
            if !SCALE.iter().any(|s| *d == json!({"upscaler_quality":s})) {
                return false;
            }
        }
        true
    }

    #[cfg(test)] fn native(data: &Value) -> Result<String> {
        anyhow::ensure!(valid(data), "RA-PENG-001");
        let mut out = String::from("settings = \"pengvin\"\n");
        for section in ["graphics", "display"] {
            if let Some(fields) = data[section].as_object() {
                out.push_str(&format!("\n[{section}]\n"));
                // Only fixed ASCII identifiers and scalar values from the bundled tables.
                for (key, v) in fields {
                    out.push_str(&format!("{key} = {v}\n"));
                }
            }
        }
        Ok(out)
    }

    #[cfg(test)] fn decode(bytes: &[u8]) -> Result<Value> {
        let doc = PresetDocument::decode(bytes)?;
        doc.validate_target("pengvin", "PengVIn", "0.3.0")?;
        anyhow::ensure!(valid(&doc.payload), "RA-PENG-001");
        Ok(doc.payload)
    }

    #[cfg(target_os = "linux")]
    pub(crate) mod linux {
        use super::*;

        use std::os::unix::fs::PermissionsExt;
        const URL: &str =
            "https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b";

        pub(crate) fn executable(path: &Path) -> Result<PathBuf> {
            let path = path.canonicalize()?;
            let m = path.metadata()?;
            anyhow::ensure!(
                m.is_file() && m.permissions().mode() & 0o111 != 0,
                "RA-PENG-002"
            );
            let mut head = [0; 20];
            std::fs::File::open(&path)?.read_exact(&mut head)?;
            anyhow::ensure!(
                &head[..6] == b"\x7fELF\x02\x01"
                    && matches!(head[16], 2 | 3)
                    && head[17..20] == [0, 62, 0],
                "RA-PENG-002"
            );
            Ok(path)
        }

        use crate::home_panels::{card_header, version_hero, Glyph};
        impl RunnerAutoApp {
            pub(crate) fn poll_pengvin(&mut self, ctx: &egui::Context) {
                use crate::pengvin_runtime::{tail,Action};
                let Some(mut job)=self.pengvin_child.take() else{return};
                // Keep the job locked until cleanup of the container has completed.
                if job.stop.as_ref().is_some_and(|worker| !worker.is_finished()) {
                    self.pengvin_child = Some(job);
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                match job.child.try_wait(){
                    Ok(None)=>{
                        if matches!(job.action,Action::Setup|Action::Mesa){
                            let elapsed=job.started.elapsed().as_secs();
                            let line=tail(&job.log);
                            let info=line.lines().last().unwrap_or("").chars().take(90).collect::<String>();
                            self.status=format!("PengVIn · {} · {:02}:{:02} · {info}", self.tr("Preparando dependências","Preparing dependencies","Preparando dependencias"),elapsed/60,elapsed%60);
                        }
                        self.pengvin_child=Some(job);
                        ctx.request_repaint_after(Duration::from_secs(1));
                    }
                    Ok(Some(status))=>{
                        use std::os::unix::process::ExitStatusExt;
                        if job.action.game() {
                            let stopped = crate::pengvin_runtime::is_intentional_stop(
                                status.code(), status.signal(), job.stop.is_some());
                            self.fps.finish(!stopped && !status.success());
                            if stopped {
                                self.status.clear();
                                return;
                            }
                        }
                        let output=tail(&job.log);
                        if let Some(next)=job.action.next(status.code(),&output){
                            self.pengvin_command(next);
                        }else if !status.success(){
                            let (code,reason)=match (job.action,status.code()){
                                (Action::Mesa|Action::Setup,_)=>("RA-PENG-SETUP",self.tr("Falha ao preparar as dependências do PengVIn.","PengVIn dependency setup failed.","Error al preparar las dependencias de PengVIn.")),
                                (_,Some(11))=>("RA-PENG-VULKAN",self.tr("O PengVIn não encontrou o driver Vulkan configurado.","PengVIn could not find its configured Vulkan driver.","PengVIn no encontró el controlador Vulkan configurado.")),
                                _=>("RA-PENG-RUN",self.tr("O PengVIn não iniciou.","PengVIn could not start.","PengVIn no pudo iniciarse."))
                            };
                            self.status=reason.into();
                            self.error_dialog=Some(format!("{code}\n{reason}\n{status}\n{output}\n{}",job.log.display()));
                        }else{self.status.clear();}
                    }
                    Err(e)=>{self.fps.finish(true);self.error_dialog=Some(format!("RA-PENG-RUN\nPengVIn\n{e}"));}
                }
            }

            pub(crate) fn pengvin_active(&self) -> bool {
                self.selected_home_project == HomeProjectCard::PengVIn
                    && (self.screen != Screen::GameSettings
                        || (self.settings_editor.is_none()
                            && self.external_settings_record.is_none()))
            }
            fn pengvin_root(&self) -> &Path {
                self.config.pengvin.library_root.as_deref().unwrap_or(&self.config.install_root)
            }
            pub(crate) fn pengvin_game(&self) -> Option<&Path> {
                [self.config.pengvin.game_dir.as_deref(), self.config.game_root_dir.as_deref()]
                    .into_iter().flatten().find(|dir|dir.join("game_scarlett_master.exe").is_file())
            }
            pub(crate) fn choose_pengvin_game(&mut self) -> bool {
                let Some(path)=pick_game_folder_dialog(&self.tr_source("Select the game folder"), self.pengvin_game()) else {return false};
                if !path.join("game_scarlett_master.exe").is_file(){
                    self.error_dialog=Some(format!("RA-GAME-003\n{}",self.tr_source("Select the game root folder containing game_scarlett_master.exe.")));
                    return false;
                }
                let old=self.config.pengvin.game_dir.replace(path);
                if let Err(e)=save_config_checked(&self.config){
                    self.config.pengvin.game_dir=old;
                    self.error_dialog=Some(e.to_string());
                    return false;
                }
                true
            }
            pub(crate) fn launch_pengvin(&mut self) {
                if self.working || self.game_workload_active(){return}
                if self.pengvin_game().is_none() && !self.choose_pengvin_game(){return}
                self.pengvin_command(crate::pengvin_runtime::Action::Run);
            }
            pub(crate) fn pengvin_command(&mut self, action:crate::pengvin_runtime::Action){
                use crate::pengvin_runtime::{self,Action};
                if self.working || self.game_workload_active(){return}
                self.select_home_project(HomeProjectCard::PengVIn);
                let Some(path) = &self.config.pengvin.executable else {
                    return;
                };
                let capture = monitor::linux::Capture::prepare(action.game() && self.config.monitor.enabled);
                match executable(path).and_then(|p| {
                    let settings=&self.config.pengvin;
                    let show=settings.overrides.get("display.hud").unwrap_or(&settings.payload["display"]["hud"]).as_bool().unwrap_or(false);
                    let mut command=pengvin_runtime::command_inner(self.pengvin_root(),&p,action,capture.as_ref().map(|c|(c,show)))?;
                    let log_dir=self.pengvin_root().join("Logs/PengVIn");
                    fs::create_dir_all(&log_dir)?;
                    let log_path=log_dir.join(format!("{}.log",action.verb()));
                    let log=fs::File::create(&log_path)?;
                    command.stdout(log.try_clone()?).stderr(log);
                    crate::pengvin_panel::apply(&mut command,&self.config.pengvin,action.game(),capture.is_some())?;
                    if action==Action::Mesa {command.arg("mesa");}
                    if action.game() {
                        if let Some(dir)=self.pengvin_game(){
                            command.arg("--game").arg(dir);
                        }
                        if let Some(c)=&capture{
                            let file=c.0.path().join("MangoHud.conf");
                            command.args(["--set","display.hud=true","--set"]).arg(format!("display.hud_config={}",toml::Value::String(file.to_string_lossy().into_owned())));
                        }
                    }
                    if command.get_program()!="distrobox" && path.ends_with("Ports/Linux/PengVIn/current/pengvin") {
                        if let Some(base) = path.ancestors().nth(3) {
                            command.env("XDG_DATA_HOME", base);
                        }
                    }
                    let child=command.current_dir(p.parent().unwrap()).spawn()?;
                    Ok(pengvin_runtime::Job{child,stop:None,action,log:log_path,started:Instant::now()})
                }) {
                    Ok(child) => {
                        if action.game(){self.start_linux_fps(capture,child.child.id(),None,None);}
                        if action==Action::Mesa{
                            self.notifications.push(NotificationKind::Info,self.tr("Compilando o RADV do PengVIn. O jogo abrirá automaticamente após a preparação.","Building PengVIn RADV. The game will open automatically after setup.","Compilando RADV de PengVIn. El juego se abrirá después de la preparación."));
                        }
                        self.status.clear();
                        self.pengvin_child = Some(child);
                    }
                    Err(e) => {
                        self.error_dialog = Some(format!(
                            "RA-PENG-START\n{}\n{e}",
                            self.tr("Verifique o executável do PengVIn e a disponibilidade do Distrobox.","Check the PengVIn executable and Distrobox availability.","Comprueba el ejecutable de PengVIn y la disponibilidad de Distrobox.")
                        ))
                    }
                }
            }
            pub(crate) fn pengvin_play_button(&mut self, ui: &mut egui::Ui, header: bool) {
                // Mesmo comportamento dos demais projetos: com o jogo em execução o botão vira PARAR.
                if self.pengvin_child.as_ref().is_some_and(|j| j.action.game()) {
                    let stopping = self.pengvin_child.as_ref().is_some_and(|j| j.stop.is_some());
                    if self.stop_control(ui, stopping, Some(HomeProjectCard::PengVIn), Some("PengVIn")) {
                        self.stop_pengvin();
                        ui.ctx().request_repaint();
                    }
                    return;
                }
                let label = if self.pengvin_child.as_ref().is_some_and(|j|matches!(j.action,crate::pengvin_runtime::Action::Mesa|crate::pengvin_runtime::Action::Setup)){
                    self.tr("PREPARANDO","PREPARING","PREPARANDO").to_owned()
                }else{i18n::ui_message(self.locale,"peng.play",&[])};
                let play = if header { style::header_play } else { style::button };
                if play(
                    ui,
                    &self.pal,
                    &label,
                    BtnKind::Success,
                    Icon::Play,
                    !self.working && !self.game_workload_active() && self.config.pengvin.linked(),
                )
                .clicked()
                {
                    self.launch_pengvin();
                    ui.ctx().request_repaint();
                }
            }
            /// Encerra o jogo iniciado pelo RunnerAuto: o processo raiz, seus descendentes e qualquer
            /// processo vivo dentro da pasta do jogo/PengVIn (o jogo roda dentro do Distrobox).
            pub(crate) fn stop_pengvin(&mut self) {
                if !self.pengvin_child.as_ref().is_some_and(|j| j.action.game() && j.stop.is_none()) { return; }
                let mut dirs: Vec<PathBuf> = Vec::new();
                if let Some(game) = self.pengvin_game() { dirs.push(game.to_path_buf()); }
                let executable = self.config.pengvin.executable.clone();
                self.status = self.tr("Encerrando o jogo e todos os processos detectados...", "Stopping the game and all detected processes...", "Cerrando el juego y todos los procesos detectados...").to_string();
                let job = self.pengvin_child.as_mut().unwrap();
                let root = job.child.id();
                // Publish the stop marker before the worker can signal the root.
                let (start, ready) = std::sync::mpsc::channel();
                job.stop = Some(thread::spawn(move || {
                    if ready.recv().is_ok() { crate::pengvin_runtime::stop_tree(root, &dirs, executable.as_deref()); }
                }));
                let _ = start.send(());
            }
            /// Graphics presets are selected exclusively in the header.
            pub(crate) fn pengvin_preset_selector(&mut self, ui: &mut egui::Ui, salt: &str, width: f32) {
                use crate::pengvin_panel::{apply_preset, selected_preset, PRESETS};
                let nvidia = self.gpu.vendor == GpuVendor::Nvidia;
                let l = self.locale;
                let label = |id: &str| match id {
                    "series_s" => "PengVIn · Series S".to_owned(),
                    "series_x" => "PengVIn · Series X".to_owned(),
                    "ps5" => "PengVIn · PS5".to_owned(),
                    "ps5_pro" => "PengVIn · PS5 Pro".to_owned(),
                    "custom" => i18n::ui_text(l, "profile.custom"),
                    other => i18n::ui_text(l, &format!("profile.{other}")),
                };
                let native = self.tr("Preset nativo do PengVIn.", "Native PengVIn preset.", "Preajuste nativo de PengVIn.").to_owned();
                let app_hint = self.tr("Preset do RunnerAuto adaptado ao PengVIn.", "RunnerAuto preset adapted to PengVIn.", "Preajuste de RunnerAuto adaptado a PengVIn.").to_owned();
                let mut options: Vec<_> = PRESETS.iter().enumerate()
                    .map(|(i, id)| style::SelectOption::new(*id, label(id)).description(if i < 4 { native.clone() } else { app_hint.clone() }))
                    .collect();
                let custom = style::SelectOption::new("custom", label("custom"));
                let current = selected_preset(&self.config.pengvin, nvidia);
                options.push(if current.is_none() || self.config.pengvin.custom.is_some() {
                    custom.description(i18n::ui_text(l, "profile.custom_desc"))
                } else {
                    custom.unavailable(i18n::ui_text(l, "profile.no_custom"))
                });
                let mut selected = current.unwrap_or("custom");
                let order = ["default", "original", "runner_fps", "normal", "runner_quality", "quality", "native", "series_s", "series_x", "ps5", "ps5_pro", "custom"];
                options.sort_by_key(|o| order.iter().position(|&id| id == o.value));
                let enabled = !self.working && !self.game_workload_active() && self.screen != Screen::GameSettings;
                let pal = self.pal;
                let picked = ui.add_enabled_ui(enabled, |ui| {
                    let (response, _, picked) = style::preset::menu(ui, &pal, salt, l, "PengVIn", &mut selected, &options, width);
                    if !enabled { response.on_disabled_hover_text(i18n::ui_text(l, "profile.busy")); }
                    enabled && picked
                }).inner;
                if !picked || selected == current.unwrap_or("custom") { return; }
                let old = self.config.pengvin.clone();
                apply_preset(&mut self.config.pengvin, (selected != "custom").then_some(selected), nvidia);
                if let Err(e) = save_config_checked(&self.config) {
                    self.config.pengvin = old;
                    self.error_dialog = Some(e.to_string());
                    return;
                }
                ui.data_mut(|d| d.remove::<crate::pengvin_panel::Panel>(egui::Id::new("pengvin-settings-draft")));
                self.status = self.tr("Aplicar na próxima partida", "Apply on next launch", "Aplicar en el próximo inicio").into();
                ui.ctx().request_repaint();
            }
            pub(crate) fn open_pengvin_editor(&mut self) {
                self.external_settings_return_screen = self.screen;
                self.settings_editor = None;
                self.external_settings_record = None;
                self.select_home_project(HomeProjectCard::PengVIn);
                self.screen = Screen::GameSettings;
            }
            pub(crate) fn pengvin_profile(&mut self, ui: &mut egui::Ui) {
                let idle = !self.game_workload_active() && !self.working;
                let edit = self.profile_card(ui, idle, |app, ui| {
                    ui.add_enabled_ui(idle, |ui| crate::pengvin_panel::Panel::home_rows(app, ui));
                });
                if edit { self.open_pengvin_editor(); }
            }
            pub(crate) fn pengvin_library(&self)->Option<crate::library_view::Row>{
                let exe=self.config.pengvin.executable.as_ref()?;
                let real=exe.canonicalize().unwrap_or_else(|_|exe.clone());
                let path=real.parent()?.to_path_buf();
                let version=path.file_name().and_then(|n|n.to_str()).and_then(|s|s.split('-').next())
                    .filter(|s|(7..=40).contains(&s.len())&&s.bytes().all(|b|b.is_ascii_hexdigit()))
                    .map(|s|&s[..s.len().min(10)]).unwrap_or("main").to_owned();
                let record=Installation{id:"pengvin".into(),version,path,install_root:self.pengvin_root().to_owned(),
                  project:ProjectKind::LarpCity,platform:TargetOs::Linux,gpu:GpuVendor::Amd,
                  game_dir:self.pengvin_game().map(Path::to_owned),installed_at:String::new(),applied_profile:None,applied_profile_revision:0};
                Some(crate::library_view::Row{record,key:"native-pengvin".into(),project:HomeProjectCard::PengVIn,
                    engine:None,active:self.selected_home_project==HomeProjectCard::PengVIn})
            }
            pub(crate) fn pengvin_version(&mut self, ui: &mut egui::Ui) {
                let pal = self.pal.performance();
                self.linux_panel(ui,|app,ui|{
                    card_header(ui,&pal,Glyph::Cube,app.tr("Versões","Versions","Versiones"),app.tr("Gerenciamento de builds e atualizações","Builds and updates","Builds y actualizaciones"),|ui|{
                        if style::icon_button(ui,&pal,Icon::Refresh,app.tr("Atualizar catálogo","Refresh catalog","Actualizar catálogo"),!app.catalog_fetching).clicked(){app.refresh_catalog();}
                    });
                    version_hero(ui,&pal,"v0.3.0",app.tr("Presets 0.3.0. O instalador compila a revisão estável assinada pelo projeto.","0.3.0 presets. The installer builds the signed stable revision.","Preajustes 0.3.0. El instalador compila la revisión estable firmada."),"PengVIn / Radicle","LINUX x86_64",pal.success);
                    for (key,val) in [(app.tr("Canal","Channel","Canal"),app.tr("Estável","Stable","Estable")),("GPU","AMD RDNA 2–4"),("CPU","x86_64 · AVX2"),(app.tr("Compilação","Build","Compilación"),"Rust · Distrobox"),(app.tr("Origem","Source","Origen"),"Radicle")]{
                        style::stat_row(ui,&pal,key,val,pal.text_primary);
                    }
                    let linked=app.config.pengvin.linked();
                    let ok=cpu_supports_avx2()&&!matches!(app.gpu.vendor,GpuVendor::Nvidia|GpuVendor::Intel);
                    ui.add_space(10.);
                    ui.label(RichText::new(if linked{app.tr("INSTALADO","INSTALLED","INSTALADO")}else if !ok{"AMD RDNA 2–4 · AVX2"}else{app.tr("PRONTO PARA INSTALAR","READY TO INSTALL","LISTO PARA INSTALAR")}).font(style::mono(style::FS_9)).color(if linked{pal.success}else{pal.text_secondary}));
                    ui.add_space(13.);
                    let op=if linked{Operation::Reinstall}else{Operation::Install};
                    if style::version_action(ui,&pal,op.verb(app.locale),ok&&!app.working&&!app.game_workload_active(),op==crate::operation::Operation::Update).clicked(){app.pengvin_destination(op);}
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui|{
                        if style::button_dense(ui,&pal,&i18n::ui_message(app.locale,"peng.source",&[]),BtnKind::Ghost,Icon::Link,true).clicked(){if let Err(e)=open_url(URL){app.error_dialog=Some(e.to_string());}}
                    });
                });
            }
        }
    }

    #[test]
    fn original_presets_and_scales_are_accepted() {
        for name in ["series_s", "series_x", "ps5", "ps5_pro"]
            .into_iter()
            .map(String::from)
            .chain(SCALE.map(|s| format!("escala_{s}")))
        {
            let file = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("data/pengvin/PengVIn-{name}.json"));
            let payload = decode(&std::fs::read(file).unwrap()).unwrap();
            assert!(native(&payload)
                .unwrap()
                .starts_with("settings = \"pengvin\""));
            let other = PresetDocument::new("pengvin", "PengVIn", "0.3.1", payload)
                .encode()
                .unwrap();
            assert!(decode(&other).is_err());
        }
    }

    #[test]
    fn roundtrip_and_boundaries() {
        for g in bases() {
            for s in SCALE {
                let mut p = json!({"graphics":g,"display":{"upscaler_quality":s}});
                let bytes = PresetDocument::new("pengvin", "PengVIn", "0.3.0", p.clone())
                    .encode()
                    .unwrap();
                assert_eq!(decode(&bytes).unwrap(), p);
                assert!(native(&p).unwrap().contains("[display]"));
                p["graphics"]["lod_scale"] = json!(999);
                assert!(!valid(&p));
            }
        }
        assert!(!valid(&json!({"title":{"console":"series_s"}})));
    }
}
