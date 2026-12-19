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
    backup_dir: PathBuf,
    path: PathBuf,
    adapter: Adapter,
    caps: GpuCaps,
    blocked: Option<&'static str>,
    shared: bool,
}
impl Target {
    pub(super) fn native(record: &Installation, caps: GpuCaps) -> Self {
        Self { backup_dir: backup::dir_for(record), path: ops::profile_dir_readonly(record).join("settings.ini"), adapter: Adapter::Native, caps, blocked: None, shared: false }
    }
    pub(super) fn external(root: &Path, record: &ExternalEngineInstallation, caps: GpuCaps) -> Result<Self> {
        let project = record.project;
        // Do not seed legacy directories merely by rendering the header. The existing
        // editor/launch adapter owns migration, and may fall back to the legacy path.
        let (path, legacy_pending) = if matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak) {
            (external_quick::settings_path(root, record, caps.vendor)?, false)
        } else {
            let target = storage_layout::engine_dir(root, "data", record, caps.vendor);
            let legacy = storage_layout::engine_root(root, record).join("Data").join(project.engine_slug().unwrap_or("external-port"));
            let pending = !target.exists() && legacy.is_dir();
            (if pending { legacy } else { target }.join(SAVE_PROFILE).join("settings.ini"), pending)
        };
        let blocked = if !project_registry::supports_gpu(project, caps.vendor) || port_manager::port(project).is_none() { Some("profile.unsupported") }
            else if record.linked { Some("profile.linked") }
            else if legacy_pending { Some("profile.initialize") }
            // Only legacy MiniXS and VODKA need an initialized INI. RDNA can
            // start empty and commit the first explicit choice without launching.
            else if matches!(project, HomeProjectCard::MiniXs | HomeProjectCard::Vodka) && !path.is_file() { Some("profile.initialize") }
            else if !external_quick::fields(project).iter().any(|field| external_quick::preset_value(project, field.key, 1).is_some()) { Some("profile.unsupported") }
            else { None };
        Ok(Self { backup_dir: storage_layout::engine_dir(root, storage_layout::PRESET_BACKUPS, record, GpuVendor::Unknown), path, adapter: Adapter::External(project), caps, blocked, shared: matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Change { key: &'static str, section: &'static str, value: Option<&'static str>, env: Option<&'static str> }

// Do not use arbitrary numeric/toggle choices as a quality ladder. Only known
// tiered quality parameters are eligible. Experimental RT and unknown readers
// are intentionally excluded. The native catalog remains the capability source.
const NATIVE_QUALITY: &[&str] = &["directional_shadow_quality", "global_illumination_quality", "lighting_quality", "local_shadow_quality", "mirror_quality", "particle_quality", "reflection_quality", "subsurface_scatter_quality", "tessellation", "volumetrics_quality", "water_quality", "decal_quality"];

fn native_value(key: &str, index: usize) -> Option<&'static str> {
    if index == 1 {
        match key {
            "texture_detail" => return Some("1 level down"),
            "directional_shadow_quality" | "local_shadow_quality" | "reflection_quality"
            | "water_quality" | "global_illumination_quality" => return Some("medium"),
            _ => {}
        }
    }
    if key == "texture_detail" { return Some(["default", "2 levels down", "1 level down", "full"][index.min(3)]); }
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
        "xess" => target.caps.vendor == GpuVendor::Intel || target.adapter == Adapter::External(HomeProjectCard::RadeonCity),
        "dittosr" => target.adapter == Adapter::External(HomeProjectCard::Clancy),
        _ => false,
    };
    let scale = if index == 1 && matches!(target.adapter, Adapter::Native) { "balanced" } else { ["default", "performance", "balanced", "quality"][index] };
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
            if project==HomeProjectCard::RadeonCity {
                for e in new_ports::entries(project).into_iter().filter(|s| s.section=="runnerauto" && (profile==Profile::Default || s.key=="rc_draw_scale")) {
                    changes.push(Change{key:e.key,section:e.section,value:None,env:e.environment});
                }
            }
            let fields = external_quick::fields(project);
            let can_scale = provider_ok && fields.iter().any(|f| f.key == "upscaler" && f.values.contains(&provider.as_str()));
            for field in fields {
                let selected = if field.key == "upscaler_mode" && can_scale { Some(scale) } else { external_quick::preset_value(project, field.key, index) };
                if let Some(v) = selected.filter(|v| *v == "default" || field.values.contains(v)) {
                    changes.push(Change { key: field.key, section: "picture", value: value(v), env: field.env });
                }
            }
        }
    }
    // Reset the six graphical controls as well, even if the provider is now off.
    if profile == Profile::Default {
        for key in ["upscaler", "upscaler_mode", "frame_generator", "frame_generation", "frame_rate", "borderless", "display_mode", "frame_gen"] {
            if changes.iter().any(|c| c.key == key) { continue; }
            let env = match target.adapter {
                Adapter::Native => match key {
                    "display_mode" | "frame_gen" => continue,
                    "frame_rate" => Some("LARP_FRAME_RATE"),
                    "frame_generator" => Some("LARP_FRAME_GENERATOR"),
                    "frame_generation" => Some("LARP_FRAME_GENERATION"),
                    "upscaler_mode" => Some("LARP_UPSCALER_SCALE"),
                    _ => None,
                },
                Adapter::External(project) => {
                    if project == HomeProjectCard::MiniXs && key == "display_mode" { continue; }
                    match external_quick::fields(project).iter().find(|f| f.key == key) {
                        Some(field) => field.env,
                        None if project == HomeProjectCard::Jaxe && matches!(key, "frame_gen" | "borderless") => None,
                        _ => continue,
                    }
                }
            };
            changes.push(Change { key, section: "picture", value: None, env });
        }
    }
    changes
}

fn conflicts(ini: &IniFile, target: &Target) -> bool {
    let provider_env = match target.adapter {
        Adapter::Native => Some("LARP_UPSCALER"),
        Adapter::External(project) => external_quick::fields(project).iter().find(|f| f.key == "upscaler").and_then(|f| f.env),
    };
    provider_env.is_some_and(|name| std::env::var_os(name).is_some()) || plan(ini, target, Profile::Default).iter().any(|c| {
        if target.adapter == Adapter::External(HomeProjectCard::SherexAmd)
            && matches!(c.key, "frame_generator" | "frame_generation" | "upscaler_mode") { return false; }
        c.env.is_some_and(|name| std::env::var_os(name).is_some())
    })
}

fn section_conflict(ini: &IniFile, target: &Target) -> bool {
    if target.adapter != Adapter::Native { return false; }
    let managed = plan(ini, target, Profile::Default);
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

    if let Some(key) = target.blocked { bail!("{}", i18n::ui_text(locale, key)); }
    let source = read_source(&target.path, locale)?;
    // Recheck after selection, as a previously existing settings file may have vanished.
    if source.is_none() && matches!(target.adapter, Adapter::External(HomeProjectCard::MiniXs | HomeProjectCard::Vodka)) { bail!("{}", i18n::ui_text(locale, "profile.initialize")); }
    let mut ini = IniFile::parse(source.as_deref().unwrap_or_default());
    if conflicts(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.environment")); }
    if section_conflict(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.section_conflict")); }
    let meta = memory_path(target);
    let old_meta = read_source(&meta, locale)?;
    let (mut memory, menu_source) = load_memory(target, locale)?;
    let mut menu = IniFile::parse(menu_source.as_deref().unwrap_or_default());
    let before = values(target, &ini, &menu);
    let current = detected(target, &ini, &before, &memory);
    if current == profile { return Ok(0); }
    if current == Profile::Custom && !(memory.active == Profile::Sport.index() && before == memory.applied) {
        memory.custom = Some(before.clone());
    }
    let mut count = 0;
    if profile == Profile::Custom {
        let saved = memory.custom.as_ref().context(i18n::ui_text(locale, "profile.no_custom"))?;
        // Never accept arbitrary keys from a sidecar, or allow an INI line injection.
        for c in plan(&ini, target, Profile::Default) {
            let v = saved.get(c.key).map(String::as_str);
            if v == effective(&ini, target.adapter, &c).as_deref() { continue; }
            if v.is_some_and(|x| x.contains(['\r', '\n', '\0'])) { bail!("{}", i18n::ui_text(locale, "profile.read_error")); }
            match target.adapter {
                Adapter::Native => {
                    ini.remove_in_section(c.key, c.section);
                    if let Some(x) = v { ini.set(c.key, x, c.section); }
                }
                Adapter::External(_) => external_quick::set(&mut ini, c.key, v.unwrap_or("default"), c.section),
            }
            count += 1;
        }
    } else {
        let changes = plan(&ini, target, profile);
        if changes.is_empty() { bail!("{}", i18n::ui_text(locale, "profile.unsupported")); }
        count = apply_plan(&mut ini, target, &changes);
    }
    if mini(target) && matches!(profile, Profile::Default | Profile::Custom) {
        let mode = if profile == Profile::Custom {
            memory.custom.as_ref().and_then(|m| m.get("display_mode")).map(String::as_str)
        } else { None };
        if mode.is_some_and(|v| !matches!(v, "windowed" | "borderless-windowed" | "borderless")) {
            bail!("{}", i18n::ui_text(locale, "profile.read_error"));
        }
        if menu.get("display_mode").as_deref() != mode {
            external_quick::set(&mut menu, "display_mode", mode.unwrap_or("default"), "");
            count += 1;
        }
    }
    let after = values(target, &ini, &menu);
    memory.active = profile.index();
    memory.applied = after;
    let new_meta = serde_json::to_string_pretty(&memory)?;
    let new_ini = ini.to_text();
    let new_menu = menu.to_text();
    let menu_path = target.path.with_file_name("menu_style.ini");
    let mut writes = vec![(meta, old_meta, new_meta)];
    if source.as_deref().unwrap_or_default() != new_ini.as_str() && (source.is_some() || !new_ini.trim().is_empty()) {
        writes.push((target.path.clone(), source, new_ini));
    }
    if mini(target) && menu_source.as_deref().unwrap_or_default() != new_menu.as_str() && (menu_source.is_some() || !new_menu.trim().is_empty()) {
        writes.push((menu_path, menu_source, new_menu));
    }
    commit(&writes, &target.backup_dir, locale)?;
    Ok(count)
}

type Values = std::collections::BTreeMap<String, String>;
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Memory {
    active: Option<usize>,
    applied: Values,
    custom: Option<Values>,
}
fn mini(target: &Target) -> bool { target.adapter == Adapter::External(HomeProjectCard::MiniXs) }
fn memory_path(target: &Target) -> PathBuf {
    target.path.with_file_name("runnerauto-graphics-profile.json")
}
fn load_memory(target: &Target, locale: UiLocale) -> Result<(Memory, Option<String>)> {
    let memory = match read_source(&memory_path(target), locale)? {
        Some(text) => serde_json::from_str::<Memory>(&text)?,
        None => Memory::default(),
    };
    let menu = if mini(target) { read_source(&target.path.with_file_name("menu_style.ini"), locale)? } else { None };
    Ok((memory, menu))
}
fn values(target: &Target, ini: &IniFile, menu: &IniFile) -> Values {
    let mut result = Values::new();
    for c in plan(ini, target, Profile::Default) {
        if let Some(v) = effective(ini, target.adapter, &c) { result.insert(c.key.to_owned(), v); }
    }
    if mini(target) {
        if let Some(v) = menu.get("display_mode") { result.insert("display_mode".into(), v); }
    }
    result
}
fn detected(target: &Target, ini: &IniFile, now: &Values, memory: &Memory) -> Profile {
    if now.is_empty() { return Profile::Default; }
    if memory.active.is_some() || memory.custom.is_some() {
        if now != &memory.applied { return Profile::Custom; }
        let active = memory.active.and_then(|i| Profile::SELECTABLE.get(i).copied()).unwrap_or(Profile::Custom);
        // Expose the previous Sport tuning as Custom so the revised Sport can be selected.
        if active == Profile::Sport && identify(ini, target) != active { return Profile::Custom; }
        return active;
    }
    // Older installations may have explicit FG/window overrides worth preserving.
    if ["display_mode", "borderless", "frame_generator", "frame_generation", "frame_rate", "frame_gen"]
        .iter().any(|key| now.contains_key(*key)) { return Profile::Custom; }
    identify(ini, target)
}

fn commit(writes: &[(PathBuf, Option<String>, String)], backup_dir: &Path, locale: UiLocale) -> Result<()> {
    let mut staged = Vec::new();
    for (path, old, text) in writes {
        let parent = path.parent().context(i18n::ui_text(locale, "profile.parent_missing"))?;
        fs::create_dir_all(parent)?;
        if let Some(original) = old {
            if path.extension().and_then(|v| v.to_str()) == Some("ini") {
                let prefix = format!("{}.profile-", path.file_name().unwrap_or_default().to_string_lossy());
                fs::create_dir_all(backup_dir)?;
                let mut backup = tempfile::Builder::new().prefix(&prefix).suffix(".bak").tempfile_in(backup_dir)?;
                backup.write_all(original.as_bytes())?;
                backup.as_file().sync_all()?;
                backup.keep().map_err(|e| e.error)?;
            }
        }
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        staged.push(file);
    }
    for (i, file) in staged.into_iter().enumerate() {
        let (path, old, _) = &writes[i];
        let result = (|| -> Result<()> {
            if read_source(path, locale)?.as_ref() != old.as_ref() {
                bail!("{}", i18n::ui_text(locale, "profile.concurrent_edit"));
            }
            if old.is_some() { file.persist(path).map_err(|e| e.error)?; }
            else { file.persist_noclobber(path).map_err(|e| e.error)?; }
            Ok(())
        })();
        if let Err(err) = result {
            for (p, prev, applied) in writes[..i].iter().rev() {
                if read_source(p, locale)?.as_ref() != Some(applied) { continue; }
                if let Some(text) = prev {
                    let mut rollback = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
                    rollback.write_all(text.as_bytes())?;
                    rollback.persist(p).map_err(|e| e.error)?;
                } else { fs::remove_file(p)?; }
            }
            return Err(err);
        }
    }
    Ok(())
}

#[derive(Clone)]
struct Snapshot { has_custom: bool, target: Target, at: Instant, profile: Profile, reason: Option<&'static str> }
pub(super) fn invalidate(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Snapshot>(egui::Id::new("runnerauto_shared_performance_snapshot")));
    ctx.request_repaint();
}

fn snapshot(ctx: &egui::Context, target: &Target, locale: UiLocale) -> Snapshot {
    let id = egui::Id::new("runnerauto_shared_performance_snapshot");
    if let Some(cached) = ctx.data(|d| d.get_temp::<Snapshot>(id)) {
        if cached.target == *target && cached.at.elapsed() < Duration::from_millis(750) { return cached; }
    }
    let mut has_custom = false;
    let (profile, reason) = match read_source(&target.path, locale).and_then(|source| {
        let (memory, menu) = load_memory(target, locale)?;
        has_custom = memory.custom.is_some();
        Ok((source, memory, IniFile::parse(menu.as_deref().unwrap_or_default())))
    }) {
        Ok((source, memory, menu)) => { let ini = IniFile::parse(source.as_deref().unwrap_or_default()); (detected(target, &ini, &values(target, &ini, &menu), &memory), target.blocked.or_else(|| conflicts(&ini, target).then_some("profile.environment")).or_else(|| section_conflict(&ini, target).then_some("profile.section_conflict"))) }
        Err(_) => (Profile::Custom, Some("profile.read_error")),
    };
    let result = Snapshot { has_custom, target: target.clone(), at: Instant::now(), profile, reason };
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
        let custom = style::SelectOption::new(Profile::Custom, Profile::Custom.label(locale));
        options.push(if selected == Profile::Custom || snapshot.as_ref().is_some_and(|s| s.has_custom) {
            custom.description(i18n::ui_text(locale, "profile.custom_desc"))
        } else { custom.unavailable(i18n::ui_text(locale, "profile.no_custom")) });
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
    fn target(path: PathBuf, adapter: Adapter) -> Target { Target { backup_dir: path.parent().unwrap().join("Backup/Preset"), path, adapter, caps: GpuCaps::detect(GpuVendor::Amd, &[]), blocked: None, shared: false } }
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
                if profile != Profile::Default {
                    assert_eq!(ini.get("frame_rate").as_deref(), Some("120"));
                    assert_eq!(ini.get("upscaler").as_deref(), Some("fsr"));
                } else {
                    for key in ["upscaler", "frame_generator", "frame_generation", "frame_rate"] { assert!(ini.get(key).is_none()); }
                }
                for (key, expected) in [("resolution", "3840x2160"), ("unknown", "keep"), ("rt_dynamic_shadows", "on")] { assert_eq!(ini.get(key).as_deref(), Some(expected)); }
            }
            assert!(ini.get("texture_detail").is_none());
        }
    }
    #[test]
    fn native_sport_preserves_distance_and_balances_reflections() {
        let native = target(PathBuf::from("test.ini"), Adapter::Native);
        let mut ini = IniFile::parse("[picture]\nupscaler = fsr\nframe_rate = 60\nresolution = 3840x2160\n[untested]\ndraw_scale = 90%\ntex_lod_scale_global = 1.0\n");
        let changes = plan(&ini, &native, Profile::Sport);
        apply_plan(&mut ini, &native, &changes);
        for key in NATIVE_QUALITY {
            let expected = match *key {
                "water_quality" | "reflection_quality" | "directional_shadow_quality"
                | "local_shadow_quality" | "global_illumination_quality" => "medium",
                _ => "low",
            };
            assert_eq!(ini.get(key).as_deref(), Some(expected), "{key}");
        }
        for (key, expected) in [("texture_detail","1 level down"), ("upscaler_mode","balanced"),
            ("frame_rate","60"), ("resolution","3840x2160"), ("draw_scale","90%"), ("tex_lod_scale_global","1.0")] {
            assert_eq!(ini.get(key).as_deref(), Some(expected), "{key}");
        }
    }
    #[test]
    fn sherex_sport_uses_cpu_settings_without_replacing_custom() {
        let dir = tempfile::tempdir().unwrap();
        let t = target(dir.path().join("settings.ini"), Adapter::External(HomeProjectCard::SherexAmd));
        let old = IniFile::parse("[picture]\nupscaler = fsr\nupscaler_mode = performance\ntexture_detail = 2 levels down\ndraw_scale = 70%\ncrowd_density = 50%\ntraffic_density = 40%\n");
        fs::write(&t.path, old.to_text()).unwrap();
        let custom = Values::from([("frame_rate".to_string(), "120".to_string())]);
        let memory = Memory { active: Profile::Sport.index(), applied: values(&t, &old, &IniFile::parse("")), custom: Some(custom.clone()) };
        fs::write(memory_path(&t), serde_json::to_vec(&memory).unwrap()).unwrap();
        apply(&t, Profile::Sport, UiLocale::En).unwrap();
        let ini = external_quick::read(&t.path).unwrap();
        for (key, value) in [("draw_scale","50%"),("crowd_density","25%"),("traffic_density","25%"),("upscaler_mode","performance")] {
            assert_eq!(ini.get(key).as_deref(), Some(value));
        }
        assert_eq!(load_memory(&t, UiLocale::En).unwrap().0.custom, Some(custom));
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
        assert!(fs::read_dir(dir.path().join("Backup/Preset")).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().ends_with(".bak") && fs::read_to_string(e.path()).ok().as_deref() == Some(original)));
        assert_eq!(apply(&target, Profile::Sport, UiLocale::En).unwrap(), 0);
        apply(&target, Profile::Default, UiLocale::En).unwrap();
        let ini = IniFile::parse(&fs::read_to_string(&path).unwrap());
        assert_eq!(identify(&ini, &target), Profile::Default);
        assert!(ini.get("frame_rate").is_none());
        apply(&target, Profile::Custom, UiLocale::En).unwrap();
        let restored = IniFile::parse(&fs::read_to_string(&path).unwrap());
        assert_eq!(restored.get("frame_rate").as_deref(), Some("120"));
        assert_eq!(restored.get("frame_generation").as_deref(), Some("off"));
    }
    #[test]
    fn external_custom_survives_reset_and_several_profile_changes() {
        for project in [HomeProjectCard::RadeonCity, HomeProjectCard::Clancy, HomeProjectCard::MiniXs, HomeProjectCard::SherexAmd, HomeProjectCard::VodkaRdna, HomeProjectCard::Vodka,
                        HomeProjectCard::Jaxe, HomeProjectCard::ProjectKovak, HomeProjectCard::Shadder] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.ini");
            let menu = dir.path().join("menu_style.ini");
            fs::write(&path, "[picture]\nupscaler = fsr\nframe_generator = fsr\nframe_generation = 2x\nframe_rate = 120\nother = keep\n").unwrap();
            fs::write(&menu, "display_mode = windowed\nother = keep\n").unwrap();
            let t = target(path.clone(), Adapter::External(project));
            apply(&t, Profile::Default, UiLocale::En).unwrap();
            let reset = external_quick::read(&path).unwrap();
            for key in ["frame_rate", "frame_generator", "frame_generation", "upscaler"] {
                assert!(reset.get(key).is_none());
            }
            if mini(&t) { assert!(external_quick::read(&menu).unwrap().get("display_mode").is_none()); }
            for preset in [Profile::Sport, Profile::Normal, Profile::Quality, Profile::Custom] {
                apply(&t, preset, UiLocale::En).unwrap();
            }
            let restored = external_quick::read(&path).unwrap();
            assert_eq!(restored.get("frame_generator").as_deref(), Some("fsr"));
            assert_eq!(restored.get("frame_generation").as_deref(), Some("2x"));
            assert_eq!(restored.get("frame_rate").as_deref(), Some("120"));
            assert_eq!(restored.get("other").as_deref(), Some("keep"));
            assert_eq!(external_quick::read(&menu).unwrap().get("display_mode").as_deref(), Some("windowed"));
        }
    }

    fn rdna_record(root: &Path) -> ExternalEngineInstallation {
        let path = root.join("Ports/AMD/VODKA-RDNA/v1.4.1");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("vodka.exe"), b"MZ").unwrap();
        ExternalEngineInstallation {
            project: HomeProjectCard::VodkaRdna, gpu: Some(GpuVendor::Amd),
            version: "v1.4.1".into(), executable: path.join("vodka.exe"), path,
            installed_at: String::new(), game_dir: None, game_executable: None, linked: false,
        }
    }

    #[test]
    fn rdna_first_profile_before_first_launch_and_after_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut record = rdna_record(root);
        let game = root.join("Game Folder/game");
        fs::create_dir_all(&game)?;
        let exe = game.join("game_scarlett_master.exe");
        fs::write(&exe, b"MZ")?;
        let mut config = UserConfig::default();
        config.game_root_dir = Some(game.clone());
        let restored: UserConfig = serde_json::from_slice(&serde_json::to_vec(&config)?)?;
        sync_managed_game_path(&mut record, restored.game_root_dir.as_deref())?;
        let saved: ExternalEngineInstallation = serde_json::from_slice(&fs::read(record.path.join("runnerauto-engine.json"))?)?;
        assert_eq!(saved.game_dir, Some(game));
        assert_eq!(saved.game_executable, Some(exe));
        let caps = GpuCaps::detect(GpuVendor::Amd, &["RX 9060 XT".into()]);
        let t = Target::external(root, &record, caps)?;
        let ctx = egui::Context::default();
        let initial = snapshot(&ctx, &t, UiLocale::PtBr);
        assert_eq!(initial.reason, None);
        assert_eq!(initial.profile, Profile::Default);
        assert!(!t.path.exists());
        assert!(apply(&t, Profile::Sport, UiLocale::PtBr)? > 0);
        assert!(t.path.is_file());
        let reopened = Target::external(root, &saved, caps)?;
        assert_eq!(reopened.path, external_quick::settings_path(root, &record, GpuVendor::Amd)?);
        assert_eq!(snapshot(&egui::Context::default(), &reopened, UiLocale::PtBr).profile, Profile::Sport);
        assert!(!root.join("Data/AMD/VODKA").exists());
        Ok(())
    }

    #[test]
    fn rdna_repairs_stale_paths_without_changing_user_settings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut record = rdna_record(root);
        let custom = root.join("custom");
        let global = root.join("global/game");
        for folder in [&custom, &global] {
            fs::create_dir_all(folder)?;
            fs::write(folder.join("game_scarlett_master.exe"), b"MZ")?;
        }
        let path = external_quick::settings_path(root, &record, GpuVendor::Amd)?;
        fs::create_dir_all(path.parent().unwrap())?;
        let original = "[picture]\nframe_rate = 45\nupscaler = fsr\nunknown = keep\n";
        fs::write(&path, original)?;
        record.game_dir = Some(custom.clone());
        sync_managed_game_path(&mut record, Some(&global))?;
        assert_eq!(record.game_dir.as_ref(), Some(&custom));
        assert_eq!(record.game_executable, Some(custom.join("game_scarlett_master.exe")));
        fs::remove_file(custom.join("game_scarlett_master.exe"))?;
        sync_managed_game_path(&mut record, global.parent())?;
        assert_eq!(record.game_dir, Some(global.clone()));
        assert_eq!(record.game_executable, Some(global.join("game_scarlett_master.exe")));
        assert_eq!(fs::read_to_string(path)?, original);
        Ok(())
    }

    #[test]
    fn rdna_missing_folder_never_fabricates_a_path_or_writes_to_linked_ports() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut record = rdna_record(root);
        sync_managed_game_path(&mut record, Some(root))?;
        assert!(record.game_dir.is_none() && record.game_executable.is_none());
        let caps = GpuCaps::detect(GpuVendor::Amd, &[]);
        assert_eq!(Target::external(root, &record, caps)?.blocked, None);
        record.linked = true;
        fs::write(root.join("game_scarlett_master.exe"), b"MZ")?;
        sync_managed_game_path(&mut record, Some(root))?;
        assert!(!record.path.join("runnerauto-engine.json").exists());
        assert_eq!(Target::external(root, &record, caps)?.blocked, Some("profile.linked"));
        Ok(())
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
