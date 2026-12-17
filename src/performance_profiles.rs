//! File-backed performance profiles shared by the header and the Home profile column.
//! Runtime adapters remain the owners of SDKs, launch flags and their settings paths.
use super::*;
use crate::{gpu_caps::GpuCaps, ini::IniFile};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Profile { Default, Sport, Normal, Quality, Custom }
impl Profile {
    const SELECTABLE: [Self; 4] = [Self::Default, Self::Sport, Self::Normal, Self::Quality];
    fn index(self) -> Option<usize> { match self { Self::Default => Some(0), Self::Sport => Some(1), Self::Normal => Some(2), Self::Quality => Some(3), Self::Custom => None } }
    fn label_key(self) -> &'static str { match self { Self::Default => "profile.default", Self::Sport => "profile.sport", Self::Normal => "profile.normal", Self::Quality => "profile.quality", Self::Custom => "profile.custom" } }
    fn description_key(self) -> &'static str { match self { Self::Default => "profile.default_desc", Self::Sport => "profile.sport_desc", Self::Normal => "profile.normal_desc", Self::Quality => "profile.quality_desc", Self::Custom => "profile.custom_desc" } }
    pub(super) fn label(self, locale: UiLocale) -> String { i18n::ui_text(locale, self.label_key()) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Adapter { Native, External(HomeProjectCard) }
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Target {
    path: PathBuf,
    adapter: Adapter,
    caps: GpuCaps,
    blocked: Option<&'static str>,
    shared: bool,
}
impl Target {
    pub(super) fn native(record: &Installation, caps: GpuCaps) -> Self {
        Self { path: ops::profile_dir_readonly(record).join("settings.ini"), adapter: Adapter::Native, caps, blocked: None, shared: false }
    }
    pub(super) fn external(root: &Path, record: &ExternalEngineInstallation, caps: GpuCaps) -> Result<Self> {
        let project = record.project;
        // Do not seed legacy directories merely by rendering the header. The existing
        // editor/launch adapter owns migration, and may fall back to the legacy path.
        let (path, legacy_pending) = if matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak) {
            (external_quick::settings_path(root, record, caps.vendor)?, false)
        } else {
            let target = storage_layout::engine_dir(root, "data", record, caps.vendor);
            let legacy = storage_layout::engine_root(root, record).join("data").join(project.engine_slug().unwrap_or("external-port"));
            let pending = !target.exists() && legacy.is_dir();
            (if pending { legacy } else { target }.join(SAVE_PROFILE).join("settings.ini"), pending)
        };
        let blocked = if !project_registry::supports_gpu(project, caps.vendor) || port_manager::port(project).is_none() { Some("profile.unsupported") }
            else if record.linked { Some("profile.linked") }
            else if legacy_pending { Some("profile.initialize") }
            // Creating a new INI changes the legacy CLI startup contract for these
            // two adapters. Let the native launcher/editor initialize it first.
            else if matches!(project, HomeProjectCard::MiniXs | HomeProjectCard::Vodka) && !path.is_file() { Some("profile.initialize") }
            else if !external_quick::fields(project).iter().any(|field| external_quick::preset_value(field.key, 1).is_some()) { Some("profile.unsupported") }
            else { None };
        Ok(Self { path, adapter: Adapter::External(project), caps, blocked, shared: matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Change { key: &'static str, section: &'static str, value: Option<&'static str>, env: Option<&'static str> }

// Do not use arbitrary numeric/toggle choices as a quality ladder. Only known
// tiered quality parameters are eligible. Experimental RT and unknown readers
// are intentionally excluded. The native catalog remains the capability source.
const NATIVE_QUALITY: &[&str] = &["directional_shadow_quality", "global_illumination_quality", "lighting_quality", "local_shadow_quality", "mirror_quality", "particle_quality", "reflection_quality", "subsurface_scatter_quality", "tessellation", "volumetrics_quality", "water_quality", "decal_quality"];

fn native_value(key: &str, index: usize) -> Option<&'static str> {
    if key == "texture_detail" { return external_quick::preset_value(key, index); }
    NATIVE_QUALITY.contains(&key).then(|| ["default", "low", "medium", "high"][index])
}

fn effective(ini: &IniFile, adapter: Adapter, change: &Change) -> Option<String> {
    let value = match adapter { Adapter::Native => ini.get_in_section(change.key, change.section), Adapter::External(_) => ini.get(change.key) };
    value.filter(|v| !v.eq_ignore_ascii_case("default"))
}

fn plan(ini: &IniFile, target: &Target, profile: Profile) -> Vec<Change> {
    let Some(index) = profile.index() else { return Vec::new(); };
    let mut changes = Vec::new();
    let provider = ini.get("upscaler").unwrap_or_default().to_ascii_lowercase();
    let provider_ok = match provider.as_str() {
        "fsr" => matches!(target.caps.vendor, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel),
        "dlss" => target.caps.dlss_upscaling(),
        "xess" => target.caps.vendor == GpuVendor::Intel,
        _ => false,
    };
    let scale = ["default", "performance", "balanced", "quality"][index];
    let value = |v: &'static str| (v != "default").then_some(v);
    match target.adapter {
        Adapter::Native => {
            for field in game_settings::GAME_SETTINGS {
                let selected = if field.key == "upscaler_mode" && provider_ok && matches!(provider.as_str(), "fsr" | "dlss") { Some(scale) } else { native_value(field.key, index) };
                if let Some(v) = selected.filter(|v| *v == "default" || field.choices.contains(v)) {
                    changes.push(Change { key: field.key, section: field.section, value: value(v), env: match field.key { "texture_detail" => Some("LARP_TEXTURE_DETAIL"), "upscaler_mode" => Some("LARP_UPSCALER_SCALE"), _ => None } });
                }
            }
        }
        Adapter::External(project) => {
            let fields = external_quick::fields(project);
            let can_scale = provider_ok && fields.iter().any(|f| f.key == "upscaler" && f.values.contains(&provider.as_str()));
            for field in fields {
                let selected = if field.key == "upscaler_mode" && can_scale { Some(scale) } else { external_quick::preset_value(field.key, index) };
                if let Some(v) = selected.filter(|v| *v == "default" || field.values.contains(v)) {
                    changes.push(Change { key: field.key, section: "picture", value: value(v), env: field.env });
                }
            }
        }
    }
    changes
}

fn conflicts(ini: &IniFile, target: &Target) -> bool {
    let provider_env = match target.adapter {
        Adapter::Native => Some("LARP_UPSCALER"),
        Adapter::External(project) => external_quick::fields(project).iter().find(|f| f.key == "upscaler").and_then(|f| f.env),
    };
    provider_env.is_some_and(|name| std::env::var_os(name).is_some()) || plan(ini, target, Profile::Normal).iter().any(|c| c.env.is_some_and(|name| std::env::var_os(name).is_some()))
}

fn section_conflict(ini: &IniFile, target: &Target) -> bool {
    if target.adapter != Adapter::Native { return false; }
    let managed = plan(ini, target, Profile::Normal);
    ini.entries().iter().any(|entry| managed.iter().any(|c| entry.key.eq_ignore_ascii_case(c.key) && !entry.section.eq_ignore_ascii_case(c.section)))
}

fn identify(ini: &IniFile, target: &Target) -> Profile {
    Profile::SELECTABLE.into_iter().find(|profile| {
        let changes = plan(ini, target, *profile);
        !changes.is_empty() && changes.iter().all(|c| effective(ini, target.adapter, c).as_deref() == c.value)
    }).unwrap_or(Profile::Custom)
}

fn apply_plan(ini: &mut IniFile, target: &Target, changes: &[Change]) -> usize {
    let mut count = 0;
    for c in changes {
        if effective(ini, target.adapter, c).as_deref() == c.value { continue; }
        count += 1;
        match target.adapter {
            Adapter::Native => {
                if let Some(v) = c.value { ini.set(c.key, v, c.section); } else { ini.remove_in_section(c.key, c.section); }
            }
            Adapter::External(_) => external_quick::set(ini, c.key, c.value.unwrap_or("default"), c.section),
        }
    }
    count
}

fn read_source(path: &Path, locale: UiLocale) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => bail!("{}", i18n::ui_message(locale, "profile.invalid_file", &[("path", &path.display().to_string())])),
        Ok(_) => Ok(Some(fs::read_to_string(path)?)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if path.with_extension("runnerauto.bak").exists() { bail!("{}", i18n::ui_message(locale, "profile.interrupted", &[("path", &path.display().to_string())])); }
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

fn apply(target: &Target, profile: Profile, locale: UiLocale) -> Result<usize> {
    if profile == Profile::Custom { return Ok(0); }
    if let Some(key) = target.blocked { bail!("{}", i18n::ui_text(locale, key)); }
    let source = read_source(&target.path, locale)?;
    // Recheck after selection, as a previously existing settings file may have vanished.
    if source.is_none() && matches!(target.adapter, Adapter::External(HomeProjectCard::MiniXs | HomeProjectCard::Vodka)) { bail!("{}", i18n::ui_text(locale, "profile.initialize")); }
    let mut ini = IniFile::parse(source.as_deref().unwrap_or_default());
    if conflicts(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.environment")); }
    if section_conflict(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.section_conflict")); }
    let changes = plan(&ini, target, profile);
    if changes.is_empty() { bail!("{}", i18n::ui_text(locale, "profile.unsupported")); }
    let count = apply_plan(&mut ini, target, &changes);
    if count == 0 { return Ok(0); }
    let parent = target.path.parent().with_context(|| i18n::ui_text(locale, "profile.parent_missing"))?;
    fs::create_dir_all(parent)?;
    // Preserve the exact preceding contents in a unique backup, including comments.
    // No changes to original-install snapshots, other INIs or runtime files.
    if let Some(original) = source.as_ref() {
        let mut backup = tempfile::Builder::new().prefix("settings.ini.profile-").suffix(".bak").tempfile_in(parent)?;
        backup.write_all(original.as_bytes())?;
        backup.as_file().sync_all()?;
        backup.keep().map_err(|e| e.error)?;
    }
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(ini.to_text().as_bytes())?;
    staged.as_file().sync_all()?;
    // Avoid overwriting an edit made outside RunnerAuto since the profile was read.
    if read_source(&target.path, locale)? != source { bail!("{}", i18n::ui_text(locale, "profile.concurrent_edit")); }
    if source.is_some() { staged.persist(&target.path).map_err(|e| e.error)?; }
    else { staged.persist_noclobber(&target.path).map_err(|e| e.error)?; }
    Ok(count)
}

#[derive(Clone)]
struct Snapshot { target: Target, at: Instant, profile: Profile, reason: Option<&'static str> }
pub(super) fn invalidate(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Snapshot>(egui::Id::new("runnerauto_shared_performance_snapshot")));
    ctx.request_repaint();
}

fn snapshot(ctx: &egui::Context, target: &Target, locale: UiLocale) -> Snapshot {
    let id = egui::Id::new("runnerauto_shared_performance_snapshot");
    if let Some(cached) = ctx.data(|d| d.get_temp::<Snapshot>(id)) {
        if cached.target == *target && cached.at.elapsed() < Duration::from_millis(750) { return cached; }
    }
    let (profile, reason) = match read_source(&target.path, locale) {
        Ok(source) => { let ini = IniFile::parse(source.as_deref().unwrap_or_default()); (identify(&ini, target), target.blocked.or_else(|| conflicts(&ini, target).then_some("profile.environment")).or_else(|| section_conflict(&ini, target).then_some("profile.section_conflict"))) }
        Err(_) => (Profile::Custom, Some("profile.read_error")),
    };
    let result = Snapshot { target: target.clone(), at: Instant::now(), profile, reason };
    ctx.data_mut(|d| d.insert_temp(id, result.clone()));
    result
}

impl RunnerAutoApp {
    /// Both UI entry points call this same capability-aware selector. Labels are
    /// inferred from the persisted native settings, never from a global preference.
    pub(super) fn draw_smart_profile(&mut self, ui: &mut egui::Ui, salt: impl std::hash::Hash, target: Option<Target>, width: f32) {
        let pal = self.pal;
        let locale = self.locale;
        let snapshot = target.as_ref().map(|t| snapshot(ui.ctx(), t, locale));
        let mut selected = snapshot.as_ref().map(|s| s.profile).unwrap_or(Profile::Default);
        let before = selected;
        let reason = snapshot.as_ref().and_then(|s| s.reason).or_else(|| target.is_none().then_some("profile.no_installation"));
        let busy = self.working || self.game_workload_active() || self.screen == Screen::GameSettings;
        let enabled = reason.is_none() && !busy;
        let mut options: Vec<_> = Profile::SELECTABLE.into_iter().map(|p| style::SelectOption::new(p, p.label(locale)).description(i18n::ui_text(locale, p.description_key()))).collect();
        // Custom is a detected state, not a command to rewrite a user's configuration.
        options.push(style::SelectOption::new(Profile::Custom, Profile::Custom.label(locale)).unavailable(i18n::ui_text(locale, "profile.custom_desc")));
        let label = selected.label(locale);
        let hint = reason.or_else(|| busy.then_some("profile.busy")).or_else(|| target.as_ref().is_some_and(|t| t.shared).then_some("profile.shared_path"));
        ui.add_enabled_ui(enabled, |ui| {
            let (response, _) = style::select_menu(ui, &pal, salt, &mut selected, &label, &options, width);
            if let Some(key) = hint { response.on_disabled_hover_text(i18n::ui_text(locale, key)).on_hover_text(i18n::ui_text(locale, key)); }
        });
        if enabled && selected != before {
            if let Some(target) = target.as_ref() {
                match apply(target, selected, locale) {
                    Ok(count) => {
                        self.quick = None;
                        self.status = i18n::ui_message(locale, "profile.applied", &[("profile", &selected.label(locale)), ("count", &count.to_string())]);
                    }
                    Err(error) => {
                        self.status = i18n::ui_text(locale, "profile.failed");
                        self.error_dialog = Some(format!("RA-SETTINGS-001\n{}\n{error:#}", self.status));
                    }
                }
                invalidate(ui.ctx());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn target(path: PathBuf, adapter: Adapter) -> Target { Target { path, adapter, caps: GpuCaps::detect(GpuVendor::Amd, &[]), blocked: None, shared: false } }
    #[test]
    fn all_registered_ports_have_distinct_supported_profile_plans() {
        for card in HomeProjectCard::ALL {
            let adapter = match port_manager::port(card).unwrap().adapter { port_manager::Adapter::Native(_) => Adapter::Native, port_manager::Adapter::External(_) => Adapter::External(card) };
            let target = target(PathBuf::from("unused.ini"), adapter);
            let mut ini = IniFile::parse("[picture]\nresolution = 3840x2160\nupscaler = fsr\nframe_generation = off\nframe_rate = 120\nunknown = keep\nrt_dynamic_shadows = on\n");
            for profile in [Profile::Sport, Profile::Normal, Profile::Quality, Profile::Default] {
                let changes = plan(&ini, &target, profile);
                assert!(!changes.is_empty(), "{:?}", card);
                apply_plan(&mut ini, &target, &changes);
                assert_eq!(identify(&ini, &target), profile, "{:?}", card);
                for (key, expected) in [("resolution", "3840x2160"), ("upscaler", "fsr"), ("frame_generation", "off"), ("frame_rate", "120"), ("unknown", "keep"), ("rt_dynamic_shadows", "on")] { assert_eq!(ini.get(key).as_deref(), Some(expected)); }
            }
            assert!(ini.get("texture_detail").is_none());
        }
    }
    #[test]
    fn manual_edits_detect_custom_without_overwriting_other_settings() {
        let target = target(PathBuf::from("unused.ini"), Adapter::Native);
        let mut ini = IniFile::parse("[picture]\nupscaler = fsr\ntexture_detail = full\nupscaler_mode = performance\n");
        assert_eq!(identify(&ini, &target), Profile::Custom);
        let changes = plan(&ini, &target, Profile::Normal);
        apply_plan(&mut ini, &target, &changes);
        assert_eq!(identify(&ini, &target), Profile::Normal);
    }
    #[test]
    fn file_round_trip_and_backup_preserve_previous_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.ini");
        let original = "[picture]\nresolution = 3840x2160\nframe_generation = off\nframe_rate = 120\n; keep\n";
        fs::write(&path, original).unwrap();
        let target = target(path.clone(), Adapter::Native);
        apply(&target, Profile::Sport, UiLocale::En).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(identify(&IniFile::parse(&after), &target), Profile::Sport);
        assert!(fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().ends_with(".bak") && fs::read_to_string(e.path()).ok().as_deref() == Some(original)));
        assert_eq!(apply(&target, Profile::Sport, UiLocale::En).unwrap(), 0);
        apply(&target, Profile::Default, UiLocale::En).unwrap();
        let ini = IniFile::parse(&fs::read_to_string(&path).unwrap());
        assert_eq!(identify(&ini, &target), Profile::Default);
        assert_eq!(ini.get("frame_rate").as_deref(), Some("120"));
    }
    #[test]
    fn uninitialized_legacy_cli_is_not_reconfigured() {
        let dir = tempfile::tempdir().unwrap();
        for project in [HomeProjectCard::Vodka, HomeProjectCard::MiniXs] {
            let target = target(dir.path().join("settings.ini"), Adapter::External(project));
            assert!(apply(&target, Profile::Sport, UiLocale::En).is_err());
            assert!(!target.path.exists());
        }
    }
}
