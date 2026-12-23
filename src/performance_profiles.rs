//! File-backed performance profiles shared by the header and the Home profile column.
//! Runtime adapters remain the owners of SDKs, launch flags and their settings paths.
mod native_presets;
use super::*;
use crate::{gpu_caps::GpuCaps, ini::IniFile};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Profile { Default, RunnerFps, Normal, Quality, RunnerQuality, Original, Custom, PengS, PengX, PengFive, PengPro, NativeScale }
impl Profile {
    // The first four persisted IDs must remain compatible with older 1.3.1 installs.
    const SELECTABLE: [Self; 11] = [Self::Default, Self::RunnerFps, Self::Normal, Self::Quality, Self::RunnerQuality, Self::Original, Self::PengS, Self::PengX, Self::PengFive, Self::PengPro, Self::NativeScale];
    const PENG: [Self;4] = [Self::PengS, Self::PengX, Self::PengFive, Self::PengPro];
    fn peng(self) -> Option<usize> { Self::PENG.iter().position(|&p| p == self) }
    const MENU: [Self; 6] = [Self::RunnerFps, Self::RunnerQuality, Self::Default, Self::Original, Self::Normal, Self::Quality];
    fn runner(self) -> bool { matches!(self, Self::RunnerFps | Self::RunnerQuality) }
    fn series_s(self) -> bool { self.runner() || self == Self::Original }
    fn index(self) -> Option<usize> { Self::SELECTABLE.iter().position(|&p|p==self) }
    fn label_key(self) -> &'static str { match self { Self::Default => "profile.default", Self::RunnerFps => "profile.runner_fps", Self::Normal => "profile.normal", Self::Quality => "profile.quality", Self::RunnerQuality => "profile.runner_quality", Self::Original => "profile.original", Self::PengS => "profile.peng_s", Self::PengX => "profile.peng_x", Self::PengFive => "profile.peng_five", Self::PengPro => "profile.peng_pro", Self::NativeScale => "profile.native", Self::Custom => "profile.custom" } }
    fn description_key(self) -> &'static str { match self { Self::Default => "profile.default_desc", Self::RunnerFps => "profile.runner_fps_desc", Self::Normal => "profile.normal_desc", Self::Quality => "profile.quality_desc", Self::RunnerQuality => "profile.runner_quality_desc", Self::Original => "profile.original_desc", Self::PengS | Self::PengX | Self::PengFive | Self::PengPro => "profile.peng_desc", Self::NativeScale => "profile.native_desc", Self::Custom => "profile.custom_desc" } }
    fn hint(self,locale:UiLocale, snapshot:&Snapshot)->String {
        if let Some(i)=self.peng(){
            let count=snapshot.coverage[i];
            return format!("{}\n{}",i18n::ui_message(locale,"profile.coverage",&[("count",&count.to_string()),("skip",&(68-count).to_string())]),i18n::ui_text(locale,"profile.peng_desc"));
        }
        i18n::ui_text(locale,self.description_key())
    }
    pub(super) fn label(self, locale: UiLocale) -> String { i18n::ui_text(locale, self.label_key()) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Adapter { Native, External(HomeProjectCard) }
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Target {
    backup_dir: PathBuf,
    pub(super) path: PathBuf,
    adapter: Adapter,
    pub(super) project: HomeProjectCard,
    caps: GpuCaps,
    blocked: Option<&'static str>,
    shared: bool,
}
impl Target {
    fn is_series_s(&self,config:&UserConfig)->bool{
        self.console(config)==EngineConsoleMode::SeriesS
    }
    pub(super) fn console(&self,config:&UserConfig)->EngineConsoleMode{
        match self.adapter{
            Adapter::Native=>if config.launcher_mode==XboxMode::SeriesS { EngineConsoleMode::SeriesS } else { EngineConsoleMode::SeriesX },
            Adapter::External(p)=>config.engine_console(p),
        }
    }
    fn set_console(&self,config:&mut UserConfig,console:EngineConsoleMode){
        match self.adapter{
            Adapter::Native=>config.launcher_mode=if console==EngineConsoleMode::SeriesS { XboxMode::SeriesS } else { XboxMode::SeriesX },
            Adapter::External(p)=>config.set_engine_console(p,console),
        }
    }
    fn select_series_s(&self,config:&mut UserConfig){
        self.set_console(config,EngineConsoleMode::SeriesS);
    }
    pub(super) fn native(record: &Installation, caps: GpuCaps) -> Self {
        Self { backup_dir: backup::dir_for(record), path: ops::profile_dir_readonly(record).join("settings.ini"), adapter: Adapter::Native, project:port_manager::native_card(record.project), caps, blocked: None, shared: false }
    }
    pub(super) fn external(root: &Path, record: &ExternalEngineInstallation, caps: GpuCaps) -> Result<Self> {
        Self::external_mode(root,record,caps,false)
    }
    pub(super) fn external_mode(root:&Path,record:&ExternalEngineInstallation,caps:GpuCaps,clean:bool)->Result<Self>{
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
            // Only legacy MiniXS needs an initialized INI. Both VODKA variants can
            // start empty and commit the first explicit choice without launching.
            else if !clean && matches!(project, HomeProjectCard::MiniXs) && !path.is_file() { Some("profile.initialize") }
            else if !external_quick::fields(project).iter().any(|field| external_quick::preset_value(project, field.key, 1).is_some()) { Some("profile.unsupported") }
            else { None };
        Ok(Self { backup_dir: storage_layout::engine_dir(root, storage_layout::PRESET_BACKUPS, record, GpuVendor::Unknown), path, adapter: Adapter::External(project), project, caps, blocked, shared: matches!(project, HomeProjectCard::SherexAmd | HomeProjectCard::ProjectKovak) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Change { key: &'static str, section: &'static str, value: Option<&'static str>, env: Option<&'static str> }

// Do not use arbitrary numeric/toggle choices as a quality ladder. Only known
// tiered quality parameters are eligible. Experimental RT and unknown readers
// are intentionally excluded. The native catalog remains the capability source.
const NATIVE_QUALITY: &[&str] = &["directional_shadow_quality", "global_illumination_quality", "lighting_quality", "local_shadow_quality", "mirror_quality", "particle_quality", "reflection_quality", "subsurface_scatter_quality", "tessellation", "volumetrics_quality", "water_quality", "decal_quality"];

pub(super) fn native_value(key: &str, index: usize) -> Option<&'static str> {
    if key == "texture_detail" { return Some(["default", "2 levels down", "1 level down", "full"][index.min(3)]); }
    NATIVE_QUALITY.contains(&key).then(|| ["default", "low", "medium", "high"][index])
}

fn effective(ini: &IniFile, adapter: Adapter, change: &Change) -> Option<String> {
    let value = match adapter { Adapter::Native => ini.get_in_section(change.key, change.section), Adapter::External(_) => ini.get(change.key) };
    value.filter(|v| !v.eq_ignore_ascii_case("default"))
}

// Only expose the overrides actually understood by the selected port.
fn supports(target: &Target, key: &str, value: &str, generator: &str) -> bool {
    if key=="frame_generator" && value=="xess" { return xess::supported(target.project); }
    match target.adapter {
        Adapter::Native => {
            let Some(port) = port_manager::port(target.project) else { return false };
            let port_manager::Adapter::Native(project) = port.adapter else { return false };
            settings_page::setting_supported_for_project(project, key)
                && game_settings::lookup(key).is_some_and(|f| f.for_project(project).contains(&value))
        },
        Adapter::External(p) => external_quick::fields(p).iter().any(|f|f.key==key && f.values.contains(&value))
            && external_quick::allows(p,key,value,generator,target.caps),
    }
}
fn providers(target:&Target)->Option<(&'static str,&'static str)> {
    let up = match target.caps.vendor {
        GpuVendor::Amd => "fsr",
        GpuVendor::Intel if target.project==HomeProjectCard::LarpMoreBetter => "xess",
        GpuVendor::Nvidia if target.caps.dlss_upscaling() => "dlss",
        _ => return None,
    };
    // XeSS here is the frame generator, independent of FSR/DLSS upscaling.
    let generator = ["xess", "fsr"].into_iter().find(|g|
        supports(target,"frame_generator",g,g) && supports(target,"frame_generation","2x",g))?;
    (supports(target,"upscaler",up,generator)
        && supports(target,"upscaler_mode","performance",generator)
        && supports(target,"upscaler_mode","quality",generator)
        && supports(target,"frame_rate","60",generator)).then_some((up,generator))
}

fn extra_fields(adapter:Adapter)->Vec<Change>{
    const KEYS:&[(&str,&str)] = &[
        ("reflex","off"),("taa","0"),("motion_blur","off"),("motion_blur_limit","8"),
        ("scaling_mode",""),("motion_blur_scale",""),("gamma",""),("sync_interval",""),
        ("upscaler_sharpening",""),("upscaler_sharpener",""),("ray_reconstruction",""),
        ("hdr",""),("depth_of_field",""),("first_person",""),("frame_warp",""),
        ("reflex_warp",""),("dlss_rr",""),("vignette",""),("aim_vignette",""),("dark_edges",""),("heat_haze",""),("panel_scale","")
    ];
    let mut result=Vec::new();
    let mut add=|key:&'static str, section:&'static str, options:&[&str], env| {
        if section!="picture" {return;}
        if let Some(&(_,v))=KEYS.iter().find(|(k,_)|*k==key){
            if (v.is_empty() || options.contains(&v)) && (key!="reflex" || options.contains(&"on")) {
                result.push(Change{key,section,value:(!v.is_empty()).then_some(v),env});
            }
        }
    };
    use HomeProjectCard::*;
    match adapter {
        Adapter::Native => for f in game_settings::GAME_SETTINGS {add(f.key,f.section,f.choices,None);},
        Adapter::External(Vodka|VodkaRdna) => for (k,s,v) in vodka_catalog::options(adapter==Adapter::External(VodkaRdna),false){add(k,s,v,None);},
        Adapter::External(p) => {
            let entries=match p {
                Jaxe=>jaxe_catalog::entries(), MiniXs=>minixs_catalog::entries(),
                ProjectKovak=>kovak_catalog::entries(), Shadder=>shadder_catalog::entries(),
                SherexAmd=>sherex_catalog::entries(), LarpMoreBetter|VictoryBogdy|StivenLvdk|Clancy|RadeonCity=>new_ports::entries(p),
                _=>Vec::new(),
            };
            for e in entries {add(e.persistence_key,e.section,&e.options,e.environment);}
        }
    }
    result
}
fn extras(adapter:Adapter)->&'static [Change]{
    static CACHE:std::sync::OnceLock<Vec<(Adapter,Vec<Change>)>>=std::sync::OnceLock::new();
    CACHE.get_or_init(||std::iter::once(Adapter::Native).chain(project_registry::EXTERNAL_PROJECTS.iter()
        .map(|p|Adapter::External(p.project))).map(|a|(a,extra_fields(a))).collect())
        .iter().find(|(a,_)|*a==adapter).map_or(&[],|(_,fields)|fields.as_slice())
}

/// Catalog fields that the manual editors expose. This is deliberately wider than the
/// reduced set used to build named performance profiles: Custom must round-trip every
/// recognized setting, including experimental/advanced entries that presets never touch.
#[derive(Clone)]
struct CustomField {
    key: &'static str,
    section: &'static str,
    choices: Vec<&'static str>,
}
impl CustomField {
    fn id(&self) -> String { format!("{}::{}", self.section.to_ascii_lowercase(), self.key.to_ascii_lowercase()) }
}

const MENU_DISPLAY_MODE_KEY: &str = "@menu::display_mode";

fn push_custom_field(fields:&mut Vec<CustomField>,key:&'static str,section:&'static str,choices:Vec<&'static str>){
    let id=format!("{}::{}",section.to_ascii_lowercase(),key.to_ascii_lowercase());
    if !fields.iter().any(|f|f.id()==id){fields.push(CustomField{key,section,choices});}
}

fn custom_fields(target:&Target)->Vec<CustomField>{
    let mut fields:Vec<CustomField>=Vec::new();
    use HomeProjectCard::*;
    match target.adapter {
        Adapter::Native=>{
            if let Some(port)=port_manager::port(target.project){
                if let port_manager::Adapter::Native(project)=port.adapter{
                    for field in game_settings::GAME_SETTINGS.iter().filter(|f|settings_page::setting_supported_for_project(project,f.key)){
                        push_custom_field(&mut fields,field.key,field.section,field.for_project(project).to_vec());
                    }
                }
            }
        }
        Adapter::External(project)=>{
            match project {
                Vodka|VodkaRdna=>for (key,section,choices) in vodka_catalog::options(project==VodkaRdna,true){
                    push_custom_field(&mut fields,key,section,choices.to_vec());
                },
                Jaxe=>for e in jaxe_catalog::entries(){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                MiniXs=>for e in minixs_catalog::entries(){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                ProjectKovak=>for e in kovak_catalog::entries(){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                Shadder=>for e in shadder_catalog::entries(){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                SherexAmd=>for e in sherex_catalog::entries(){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                LarpMoreBetter|VictoryBogdy|StivenLvdk|Clancy|RadeonCity=>for e in new_ports::entries(project){push_custom_field(&mut fields,e.persistence_key,e.section,e.options);},
                _=>{}
            }
            // Include launch/quick-profile fields which are intentionally outside some
            // native settings catalogs, plus the smaller legacy profile extras list.
            for field in external_quick::fields(project){
                if !fields.iter().any(|known|known.key.eq_ignore_ascii_case(field.key)
                    && known.section.eq_ignore_ascii_case("picture")){
                    push_custom_field(&mut fields,field.key,"picture",field.values.to_vec());
                }
            }
        }
    }
    // A catalog revision may expose a profile-managed key before its editor catalog is
    // updated. Keep every key that a named profile can write as a safe fallback.
    for change in plan(&IniFile::parse(""),target,Profile::Default){
        if !fields.iter().any(|f|f.key.eq_ignore_ascii_case(change.key)&&f.section.eq_ignore_ascii_case(change.section)){
            push_custom_field(&mut fields,change.key,change.section,Vec::new());
        }
    }
    for change in extras(target.adapter){
        if !fields.iter().any(|f|f.key.eq_ignore_ascii_case(change.key)&&f.section.eq_ignore_ascii_case(change.section)){
            push_custom_field(&mut fields,change.key,change.section,Vec::new());
        }
    }
    fields
}

fn upgrade_values(map:&mut Values,current:&Values,fields:&[CustomField],mini_target:bool){
    for field in fields{
        let id=field.id();
        if map.contains_key(&id){continue;}
        if mini_target && field.key=="display_mode" { continue; }
        // Legacy external snapshots used a section-agnostic key. When an adapter
        // exposes the same key in multiple sections, that value came from the
        // quick-profile [picture] field; prefer it during the one-time migration.
        let preferred=fields.iter().find(|candidate|candidate.key.eq_ignore_ascii_case(field.key)
            && candidate.section.eq_ignore_ascii_case("picture")).unwrap_or(field);
        if preferred.id()==id {
            if let Some(value)=map.remove(field.key){map.insert(id,value);}
        }
    }
    if mini_target {
        if let Some(value)=map.remove("display_mode"){map.insert(MENU_DISPLAY_MODE_KEY.into(),value);}
    }
    // Newly catalogued keys were not part of older sidecars. Seed them from the
    // current file so an upgrade never mistakes untouched advanced options for edits.
    for (key,value) in current { map.entry(key.clone()).or_insert_with(||value.clone()); }
}

fn runner_plan(ini:&IniFile,target:&Target,profile:Profile)->Vec<Change>{
    let Some((provider,generator))=providers(target) else{return Vec::new()};
    let fast=profile==Profile::RunnerFps;
    let mut changes=base_plan(ini,target,Profile::Default);
    // Keep launch-only SDK and resolution choices outside Runner profiles.
    changes.retain(|c|c.section!="runnerauto" || matches!(c.key,"rc_draw_scale"|"CLANCY_XESS_FG"));
    for c in &mut changes{
        // jaxe.ps1 leaves TAA at its default with FG to preserve temporal jitter.
        if target.project==HomeProjectCard::Jaxe && c.key=="taa" {c.value=None;continue;}
        if let Some((key,_,value,_))=xess::switch(target.project).filter(|_| generator=="xess") {
            if c.key==key { c.value=Some(value); continue; }
            if matches!(c.key,"frame_generator"|"frame_generation") {
                c.value=(target.project==HomeProjectCard::Jaxe && c.key=="frame_generation").then_some("off");
                continue;
            }
        }
        let v=match c.key{
            "upscaler"=>provider,
            "upscaler_mode"=>if fast {"performance"}else{"quality"},
            "frame_rate"=>"60",
            "display_mode"=>"windowed",
            "borderless" if target.adapter!=Adapter::External(HomeProjectCard::Jaxe)=>"off",
            "frame_generator"=>generator,
            "frame_generation"=>"2x",
            "reflex"=>{c.value=Some(if target.caps.vendor==GpuVendor::Nvidia{"on"}else{"off"});continue;}
            "crowd_density"|"traffic_density"=>if fast {"50%"}else{"75%"},
            _=>{
                c.value=extras(target.adapter).iter().find(|e|e.key==c.key).and_then(|e|e.value);
                continue;
            }
        };
        if supports(target,c.key,v,generator){c.value=Some(v);}
    }
    changes
}

// Map by exact field and catalog value. Do not infer settings from localized labels.
fn source_key(key:&str)->&str {
    match key {
        "texture_detail"=>"texture_quality", "draw_scale"=>"lod_scale",
        "directional_shadow_quality"=>"sun_shadow_quality", _=>key
    }
}
fn adapted_fields(ini:&IniFile,t:&Target,i:usize,out:&mut Vec<Change>) {
    let source=&pengvin::bases()[i];
    let fields=custom_fields(t);
    for f in &fields {
        if !matches!(f.section,"picture"|"untested") || f.key=="preset"
            || out.iter().any(|c|source_key(c.key)==source_key(f.key)) {continue;}
        let Some(raw)=source.get(source_key(f.key)) else{continue};
        // Only visual settings in the catalog. Avoid changing queues, budgets,
        // unknown readers and simulation flags through the experimental presets.
        if matches!(f.key,"transfer_queues_enabled"|"damage_models_enabled"|"vrs_enabled"|
            "texture_quality"|"lod_scale"|"max_tex_upgrades_per_frame"|"hair_gpu_memory_budget"|
            "manual_mip_bias"|"decoration_resolution_shift"|"vehicle_hd_count"){continue;}
        if ini.get(f.key).is_some() && ini.get_in_section(f.key,f.section).is_none(){continue;}
        if fields.iter().any(|other|other.key==f.key && other.section!=f.section){continue;}
        let override_value=match f.key {
            "motion_blur"=>Some("off"),
            "local_shadow_quality"|"directional_shadow_quality" if i==3=>Some("high"),
            "reflection_quality" if i>0=>Some(if i==3 {"high"} else {"medium"}),
            _=>pengvin::mapped(i,f.key),
        };
        let option=f.choices.iter().copied().find(|&v| {
            if let Some(value)=override_value {return value==v}
            match raw {
                serde_json::Value::String(x)=>x==v,
                serde_json::Value::Bool(x)=>if *x {matches!(v,"true"|"on")}else{matches!(v,"false"|"off")},
                serde_json::Value::Number(x)=>v.parse::<f64>().ok().is_some_and(|n| Some(n)==x.as_f64()),
                _=>false
            }
        });
        if let Some(value)=option {
            if let Adapter::External(project)=t.adapter {
                if external_quick::fields(project).iter().any(|field|field.key==f.key)
                    && !supports(t,f.key,value,""){continue;}
            }
            out.push(Change{key:f.key,section:f.section,value:Some(value),env:None});
        }
    }
}

fn mapped_count(i:usize, changes:&[Change])->usize {
    pengvin::bases()[i].as_object().unwrap().keys().filter(|k|
        k.as_str()!="preset" && changes.iter().any(|c| c.value.is_some() && source_key(c.key)==k.as_str())).count()
}

fn plan(ini: &IniFile, target: &Target, profile: Profile) -> Vec<Change> {
    let mut changes = base_plan(ini, target, profile);
    if changes.is_empty() || profile.runner() || profile == Profile::Custom {
        return changes;
    }
    let Some(generator) = ["xess", "fsr"].into_iter().find(|g|
        supports(target,"frame_generator",g,g) && supports(target,"frame_generation","2x",g))
        else { return changes };
    // Reuse the adapter's own section and launch override keys, including JAXE and Clancy.
    let switch = xess::switch(target.project).filter(|_| generator=="xess");
    let is_fg = |key: &str| matches!(key,"frame_generation"|"frame_generator") ||
        switch.is_some_and(|(k,_,_,_)| k==key);
    let reset = base_plan(ini,target,Profile::Default);
    changes.retain(|c| !is_fg(c.key));
    for mut field in reset.into_iter().filter(|c| is_fg(c.key)) {
        field.value = match switch {
            Some((key,_,value,_)) if key==field.key => Some(value),
            Some(_) if target.project==HomeProjectCard::Jaxe && field.key=="frame_generation" => Some("off"),
            Some(_) => None,
            None if field.key=="frame_generator" => Some(generator),
            None => Some("2x"),
        };
        changes.push(field);
    }
    if target.project==HomeProjectCard::Jaxe {
        changes.retain(|c| c.key!="taa");
        changes.push(Change{key:"taa",section:"picture",env:None,value:None});
    }
    changes
}

fn base_plan(ini: &IniFile, target: &Target, profile: Profile) -> Vec<Change> {
    if profile==Profile::NativeScale || profile.peng().is_some() {
        let native=profile==Profile::NativeScale;
        let i=profile.peng().unwrap_or(0);
        let provider=match target.caps.vendor {
            GpuVendor::Amd=>Some("fsr"),
            GpuVendor::Nvidia if target.caps.dlss_upscaling()=>Some("dlss"),
            _=>None,
        };
        let mode=if native {"native"} else if i==0 {"balanced"} else {"quality"};
        let upscale=provider.filter(|up| supports(target,"upscaler",up,"") && supports(target,"upscaler_mode",mode,""));
        // Intersect with the adapter's managed keys, never import the native TOML.
        let mut changes = base_plan(ini, target, Profile::Default);
        changes.retain_mut(|c| {
            if c.key=="draw_scale" && target.project==HomeProjectCard::RadeonCity && ini.get("rc_draw_scale").is_some() {return false;}
            let value=match c.key {
                "upscaler"=>upscale,
                "upscaler_mode"=>upscale.map(|_|mode),
                _ if native=>None,
                "frame_rate"=>Some("30"),
                "motion_blur"=>Some("off"),
                "reflection_quality" if i>0=>Some(if i==3 {"high"} else {"medium"}),
                "directional_shadow_quality"|"local_shadow_quality" if i==3=>Some("high"),
                "rt_directional_shadows"|"rt_local_shadows"=>Some(if i==3 {"high"} else {"low"}),
                "texture_streaming_quality"|"tree_quality"|"terrain_quality"=>Some(if i==0 {"medium"} else {"high"}),
                _=>pengvin::mapped(i,c.key)
            };
            let Some(value)=value else{return false};
            if !supports(target, c.key, value, "") { return false; }
            c.value = Some(value);
            true
        });
        if !native {adapted_fields(ini,target,i,&mut changes);}
        let paired=changes.iter().filter(|c|matches!(c.key,"upscaler"|"upscaler_mode")).count()==2;
        if !paired { changes.retain(|c|!matches!(c.key,"upscaler"|"upscaler_mode")); }
        return changes;
    }
    if profile.runner(){return runner_plan(ini,target,profile);}
    if profile==Profile::Original {return base_plan(ini,target,Profile::Default);}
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
    let scale = ["default", "performance", "balanced", "quality"][index];
    let value = |v: &'static str| (v != "default").then_some(v);
    match target.adapter {
        Adapter::Native => {
            let Some(port) = port_manager::port(target.project) else { return changes };
            let port_manager::Adapter::Native(project) = port.adapter else { return changes };
            for field in game_settings::GAME_SETTINGS {
                if !settings_page::setting_supported_for_project(project, field.key) { continue; }
                let selected = if field.key == "upscaler_mode" && provider_ok && matches!(provider.as_str(), "fsr" | "dlss") { Some(scale) } else { native_value(field.key, index) };
                if let Some(v) = selected.filter(|v| *v == "default" || field.choices.contains(v)) {
                    changes.push(Change { key: field.key, section: field.section, value: value(v), env: match field.key { "texture_detail" => Some("LARP_TEXTURE_DETAIL"), "upscaler_mode" => Some("LARP_UPSCALER_SCALE"), _ => None } });
                }
            }
        }
        Adapter::External(project) => {
            if project==HomeProjectCard::RadeonCity {
                for e in new_ports::entries(project).into_iter().filter(|s| s.section=="runnerauto" && s.key!="rc_resolution" && (profile==Profile::Default || s.key=="rc_draw_scale")) {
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
        if let Some((key,section,_,env))=xess::switch(target.project) {
            changes.push(Change{key,section,value:None,env:Some(env)});
        }
        for e in extras(target.adapter) {
            if !changes.iter().any(|c|c.key==e.key){changes.push(Change{value:None,..e.clone()});}
        }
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
    Profile::SELECTABLE.into_iter().take(6).find(|profile| {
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

pub(super) fn read_source(path: &Path, locale: UiLocale) -> Result<Option<String>> {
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

/// Files RunnerAuto and the engines use for presets. An explicit list: nothing under
/// saves/ or storage/ can ever be selected.
const PRESET_FILES: [&str; 6] = [
    "settings.ini", "settings.runnerauto.bak", "options.ini", "menu_style.ini",
    "runnerauto-graphics-profile.json", "runnerauto-resolution",
];

impl Target {
    /// Returns the presets to the state of a fresh install: current files are moved into
    /// a timestamped backup, then the install-time seed runs again. `Ok(true)` when seeded.
    pub(super) fn restore_install_defaults(&self, extra: &[PathBuf], locale: UiLocale) -> Result<bool> {
        if let Some(key) = self.blocked.filter(|k| *k == "profile.linked") {
            bail!("{}", i18n::ui_text(locale, key));
        }
        let dir = self.path.parent().context("RA-RESET-PATH")?;
        let files: Vec<PathBuf> = PRESET_FILES.iter().map(|n| dir.join(n))
            .chain(extra.iter().cloned())
            .filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
            .collect();
        fs::create_dir_all(&self.backup_dir)?;
        let backup = tempfile::Builder::new()
            .prefix(&format!("reset-{}-", chrono::Local::now().format("%Y%m%d-%H%M%S")))
            .tempdir_in(&self.backup_dir)?
            .keep();
        let mut saved = Vec::new();
        for (i, file) in files.iter().enumerate() {
            let copy = backup.join(format!("{i}-{}", file.file_name().unwrap_or_default().to_string_lossy()));
            fs::copy(file, &copy)?;
            saved.push((file, copy));
        }
        let result = (|| -> Result<bool> {
            for (file, _) in &saved { fs::remove_file(file)?; }
            let mut clean = self.clone();
            // A missing MiniXS INI is expected now.
            if clean.blocked == Some("profile.initialize") { clean.blocked = None; }
            seed_clean_with_console(&clean, locale, EngineConsoleMode::SeriesS)
        })();
        if result.is_err() {
            for (file, copy) in &saved { let _ = fs::copy(copy, file); }
        }
        result
    }
    pub(super) fn mark_series_s(&self, config: &mut UserConfig) {
        self.select_series_s(config);
    }
}

#[test]
fn preset_reset_keeps_saves_and_matches_a_fresh_install() -> Result<()> {
    let root = tempfile::tempdir()?;
    let profile = root.path().join("data/7952987A");
    fs::create_dir_all(profile.join("saves"))?;
    fs::create_dir_all(profile.join("storage"))?;
    fs::write(profile.join("saves/slot1"), "save")?;
    fs::write(profile.join("storage/blob"), "blob")?;
    let target = Target {
        backup_dir: root.path().join("Backup"), path: profile.join("settings.ini"),
        adapter: Adapter::Native, project: HomeProjectCard::LarpCity,
        caps: GpuCaps::detect(GpuVendor::Amd, &[]), blocked: None, shared: false,
    };
    assert!(seed_clean_with_console(&target, UiLocale::PtBr, EngineConsoleMode::SeriesS)?);
    let fresh = fs::read_to_string(&target.path)?;
    fs::write(&target.path, "frame_rate = 120\nmy_key = 1\n")?;
    assert!(target.restore_install_defaults(&[], UiLocale::PtBr)?);
    assert_eq!(fs::read_to_string(&target.path)?, fresh);
    assert_eq!(fs::read_to_string(profile.join("saves/slot1"))?, "save");
    assert_eq!(fs::read_to_string(profile.join("storage/blob"))?, "blob");
    let kept = fs::read_dir(root.path().join("Backup"))?.flatten()
        .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
        .any(|f| fs::read_to_string(f.path()).is_ok_and(|t| t.contains("my_key = 1")));
    assert!(kept);
    Ok(())
}

#[cfg(test)]
fn seed_clean(t:&Target,locale:UiLocale)->Result<bool>{
    seed_clean_with_console(t,locale,EngineConsoleMode::default())
}
fn seed_clean_with_console(t:&Target,locale:UiLocale,console:EngineConsoleMode)->Result<bool>{
    if t.blocked.is_some() || providers(t).is_none() || memory_path(t).try_exists()? {return Ok(false);}
    if mini(t) && t.path.with_file_name("menu_style.ini").try_exists()?{return Ok(false);}
    if read_source(&t.path,locale)?.is_some_and(|s|!IniFile::parse(&s).entries().is_empty()){return Ok(false);}
    apply_inner(t,Profile::RunnerFps,locale,true,console)?;
    Ok(true)
}
#[cfg(test)]
fn apply(target: &Target, profile: Profile, locale: UiLocale) -> Result<usize> {
    apply_with_console(target,profile,locale,EngineConsoleMode::default())
}
fn apply_with_console(target:&Target,profile:Profile,locale:UiLocale,console:EngineConsoleMode)->Result<usize>{
    apply_inner(target,profile,locale,false,console)
}
fn apply_inner(target:&Target,profile:Profile,locale:UiLocale,clean:bool,console:EngineConsoleMode)->Result<usize>{

    if let Some(key) = target.blocked { bail!("{}", i18n::ui_text(locale, key)); }
    let source = read_source(&target.path, locale)?;
    // Recheck after selection, as a previously existing settings file may have vanished.
    if clean && ((mini(target) && target.path.with_file_name("menu_style.ini").try_exists()?) || memory_path(target).try_exists()? || source.as_ref().is_some_and(|s| !IniFile::parse(s).entries().is_empty())) {bail!("{}",i18n::ui_text(locale,"profile.concurrent_edit"));}
    if !clean && source.is_none() && matches!(target.adapter, Adapter::External(HomeProjectCard::MiniXs)) { bail!("{}", i18n::ui_text(locale, "profile.initialize")); }
    let mut ini = IniFile::parse(source.as_deref().unwrap_or_default());
    if conflicts(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.environment")); }
    if section_conflict(&ini, target) { bail!("{}", i18n::ui_text(locale, "profile.section_conflict")); }
    let meta = memory_path(target);
    let old_meta = read_source(&meta, locale)?;
    let (mut memory, menu_source) = load_memory(target, locale)?;
    let mut menu = IniFile::parse(menu_source.as_deref().unwrap_or_default());
    let before = values(target, &ini, &menu);
    let current = detected(target, &ini, &before, &memory);
    if current == profile && (profile == Profile::Custom || plan(&ini,target,profile).iter()
        .all(|c| effective(&ini,target.adapter,c).as_deref()==c.value)) { return Ok(0); }
    if current == Profile::Custom && !(memory.active == Profile::RunnerFps.index() && before == memory.applied && memory.custom.is_some()) {
        memory.custom = Some(before.clone());
        if resolution_sidecar(target) {
            memory.custom_resolution = Some(read_source(&resolution_path(target),locale)?.unwrap_or_default());
        }
        memory.custom_console = Some(console);
    }
    let mut count = 0;
    // Only undo writes still owned by the previous experimental profile.
    if !memory.peng_previous.is_empty() {
        for f in custom_fields(target) {
            let id=f.id();
            if let Some(previous)=memory.peng_previous.get(&id) {
                if before.get(&id)==memory.applied.get(&id) && !previous.contains(['\n','\r','\0']) {
                    ini.remove_in_section(f.key,f.section);
                    if !previous.is_empty(){ini.set(f.key,previous,f.section);}
                }
            }
        }
        memory.peng_previous.clear();
    }
    if current.runner() && matches!(profile,Profile::Normal|Profile::Quality) {
        // Balanced and Quality should not inherit the Runner frame cap, FG or blur settings.
        let mut reset=base_plan(&ini,target,Profile::Default);
        reset.retain(|c|(c.section!="runnerauto" || c.key=="CLANCY_XESS_FG") && c.key!="upscaler");
        count+=apply_plan(&mut ini,target,&reset);
    }
    if profile == Profile::Custom {
        let saved = memory.custom.as_ref().context(i18n::ui_text(locale, "profile.no_custom"))?;
        // Restore the complete recognized catalog, not just keys used by named profiles.
        // Missing values mean the game's default and therefore remove any override added later.
        for field in custom_fields(target) {
            let id=field.id();
            let legacy = if mini(target) && field.key=="display_mode" { None } else { saved.get(field.key) };
            let v = saved.get(&id).or(legacy).map(String::as_str);
            if v.is_some_and(|x| x.contains(['\r', '\n', '\0'])) { bail!("{}", i18n::ui_text(locale, "profile.read_error")); }
            let now=match target.adapter { Adapter::Native=>ini.get_in_section(field.key,field.section), Adapter::External(_)=>ini.get_in_section(field.key,field.section).or_else(||ini.get(field.key)) };
            let desired=v.filter(|x|!x.eq_ignore_ascii_case("default")).map(str::to_owned);
            if now==desired {continue;}
            // Preserve same-named keys in other sections. Some adapters expose
            // section-specific advanced settings even though quick presets use a
            // legacy global-key writer for their smaller managed subset.
            ini.remove_in_section(field.key, field.section);
            if let Some(x) = desired.as_deref() { ini.set(field.key, x, field.section); }
            count += 1;
        }
    } else {
        let changes = plan(&ini, target, profile);
        if changes.is_empty() { bail!("{}", i18n::ui_text(locale, "profile.unsupported")); }
        if profile.peng().is_some() {
            for c in &changes {
                let id=format!("{}::{}",c.section.to_ascii_lowercase(),c.key.to_ascii_lowercase());
                memory.peng_previous.insert(id,ini.get_in_section(c.key,c.section).unwrap_or_default());
            }
        }
        count += apply_plan(&mut ini, target, &changes);
    }
    if profile!=Profile::NativeScale && profile.peng().is_none() && mini(target) && (current.runner() || profile.series_s() || matches!(profile, Profile::Default | Profile::Custom)) {
        let mode = if profile.runner(){Some("windowed")}else if profile == Profile::Custom {
            memory.custom.as_ref().and_then(|m|m.get(MENU_DISPLAY_MODE_KEY).or_else(||m.get("display_mode"))).map(String::as_str)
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
    if profile==Profile::Custom && resolution_sidecar(target) {
        if let Some(saved)=memory.custom_resolution.as_deref() {
            let path=resolution_path(target);
            let before_resolution=read_source(&path,locale)?;
            if before_resolution.as_deref().unwrap_or_default()!=saved {
                writes.push((path,before_resolution,saved.to_string()));
                count += 1;
            }
        }
    }
    commit(&writes, &target.backup_dir, locale)?;
    Ok(count)
}

type Values = std::collections::BTreeMap<String, String>;
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Memory {
    #[serde(default)] schema_version: u8,
    #[serde(default)] peng_previous: Values,
    active: Option<usize>,
    applied: Values,
    custom: Option<Values>,
    #[serde(default)] custom_resolution: Option<String>,
    #[serde(default)] custom_console: Option<EngineConsoleMode>,
}
fn mini(target: &Target) -> bool { target.adapter == Adapter::External(HomeProjectCard::MiniXs) }
fn memory_path(target: &Target) -> PathBuf {
    target.path.with_file_name("runnerauto-graphics-profile.json")
}
fn resolution_path(target:&Target)->PathBuf{target.path.with_file_name("runnerauto-resolution")}
fn resolution_sidecar(target:&Target)->bool{matches!(target.project,HomeProjectCard::Vodka|HomeProjectCard::VodkaRdna)}
fn load_memory(target: &Target, locale: UiLocale) -> Result<(Memory, Option<String>)> {
    let mut memory = match read_source(&memory_path(target), locale)? {
        Some(text) => serde_json::from_str::<Memory>(&text)?,
        None => Memory::default(),
    };
    let menu = if mini(target) { read_source(&target.path.with_file_name("menu_style.ini"), locale)? } else { None };
    if memory.schema_version < 2 {
        let source=read_source(&target.path,locale)?;
        let ini=IniFile::parse(source.as_deref().unwrap_or_default());
        let current=values(target,&ini,&IniFile::parse(menu.as_deref().unwrap_or_default()));
        let fields=custom_fields(target);
        upgrade_values(&mut memory.applied,&current,&fields,mini(target));
        if let Some(custom)=memory.custom.as_mut(){upgrade_values(custom,&current,&fields,mini(target));}
        if memory.custom.is_some() && memory.custom_resolution.is_none() && resolution_sidecar(target){
            memory.custom_resolution=Some(read_source(&resolution_path(target),locale)?.unwrap_or_default());
        }
        memory.schema_version=2;
    }
    Ok((memory, menu))
}
fn values(target: &Target, ini: &IniFile, menu: &IniFile) -> Values {
    let mut result = Values::new();
    for field in custom_fields(target) {
        let value=match target.adapter {
            Adapter::Native=>ini.get_in_section(field.key,field.section),
            Adapter::External(_)=>ini.get_in_section(field.key,field.section).or_else(||ini.get(field.key)),
        };
        if let Some(value)=value.filter(|v|!v.eq_ignore_ascii_case("default")){
            result.insert(field.id(),value);
        }
    }
    if mini(target) {
        if let Some(v) = menu.get("display_mode").filter(|v|!v.eq_ignore_ascii_case("default")) {
            result.insert(MENU_DISPLAY_MODE_KEY.into(), v);
        }
    }
    result
}
fn detected(target: &Target, ini: &IniFile, now: &Values, memory: &Memory) -> Profile {
    if memory.active.is_none() && memory.custom.is_some() { return Profile::Custom; }
    if now.is_empty() {
        return if memory.active==Profile::Original.index() && memory.applied.is_empty(){Profile::Original}else{Profile::Default};
    }
    if memory.active.is_some() || memory.custom.is_some() {
        if now != &memory.applied { return Profile::Custom; }
        let active = memory.active.and_then(|i| Profile::SELECTABLE.get(i).copied()).unwrap_or(Profile::Custom);
        // A legacy Sport ID alone does not prove the new Runner FPS+ settings are active.
        if active.runner() && (identify(ini, target) != active || (mini(target) && now.get(MENU_DISPLAY_MODE_KEY).map(String::as_str)!=Some("windowed"))) { return Profile::Custom; }
        return active;
    }
    // Older installations may have explicit FG/window overrides worth preserving.
    if ["display_mode", "borderless", "frame_generator", "frame_generation", "frame_rate", "frame_gen"]
        .iter().any(|key| now.keys().any(|stored|stored.ends_with(&format!("::{key}")))) { return Profile::Custom; }
    identify(ini, target)
}

impl Target {
    // A manual change may be outside the fields managed by named profiles.
    // Record the selection explicitly even if the managed set is empty.
    #[cfg(test)]
    pub(super) fn save_manual(
        &self, source: Option<String>, ini: &IniFile,
        resolution: Option<(Option<String>, String)>, reset: bool, locale: UiLocale,
    ) -> Result<()> {
        self.save_manual_with_console(source,ini,resolution,reset,EngineConsoleMode::default(),locale)
    }

    pub(super) fn save_manual_with_console(
        &self,
        source: Option<String>,
        ini: &IniFile,
        resolution: Option<(Option<String>, String)>,
        reset: bool,
        console: EngineConsoleMode,
        locale: UiLocale,
    ) -> Result<()> {
        if self.blocked == Some("profile.linked") {
            bail!("{}", i18n::ui_text(locale, "profile.linked"));
        }
        if read_source(&self.path, locale)? != source {
            bail!("{}", i18n::ui_text(locale, "profile.concurrent_edit"));
        }
        let meta = memory_path(self);
        let old = read_source(&meta, locale)?;
        let (mut memory,menu) = load_memory(self,locale)?;
        memory.schema_version=2;
        let menu_ini=IniFile::parse(menu.as_deref().unwrap_or_default());
        memory.applied = values(self, ini, &menu_ini);
        memory.active = if reset { Profile::Default.index() } else { None };
        if !reset {
            memory.custom = Some(memory.applied.clone());
            memory.custom_console=Some(console);
            if resolution_sidecar(self){
                let captured=match resolution.as_ref(){
                    Some((_,after))=>after.clone(),
                    None=>read_source(&resolution_path(self),locale)?.unwrap_or_default(),
                };
                memory.custom_resolution=Some(captured);
            }
        }

        let mut writes = Vec::new();
        let text = ini.to_text();
        let ini_changed = text != IniFile::parse(source.as_deref().unwrap_or_default()).to_text();
        if ini_changed {
            // One rotating backup avoids one permanent file per slider movement.
            if let Some(previous) = &source {
                let backup = self.path.with_extension("ini.bak");
                let prior = read_source(&backup, locale)?;
                writes.push((backup, prior, previous.clone()));
            }
        }
        if let Some((before, after)) = resolution {
            writes.push((resolution_path(self), before, after));
        }
        if ini_changed && matches!(self.project, HomeProjectCard::MiniXs | HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) {
            let marker = self.path.with_file_name("runnerauto-native-settings");
            let before = read_source(&marker, locale)?;
            if before.as_deref() != Some("native") {
                writes.push((marker, before, "native".into()));
            }
        }
        let json = serde_json::to_string_pretty(&memory)?;
        if old.as_deref() != Some(&json) {
            writes.push((meta, old, json));
        }
        if ini_changed {
            writes.push((self.path.clone(), source, text));
        }
        commit_files(&writes, None, locale)
    }

    pub(super) fn save_console(&self, old: &UserConfig, next: &UserConfig, locale: UiLocale) -> Result<()> {
        let source = read_source(&self.path, locale)?;
        let ini = IniFile::parse(source.as_deref().unwrap_or_default());
        save_config_checked(next)?;
        if let Err(err) = self.save_manual_with_console(source, &ini, None, false, self.console(next), locale) {
            save_config_checked(old).with_context(|| format!("{err:#}"))?;
            return Err(err);
        }
        Ok(())
    }
}

impl RunnerAutoApp {
    pub(super) fn manual_saved(&mut self, ctx: &egui::Context) {
        invalidate(ctx);
        inspector::reveal_selection(ctx);
        self.quick = None;
        self.quick_fps_pending = false;
        self.status = i18n::ui_text(self.locale, "Changes saved automatically.");
    }
}

pub(super) fn commit(writes: &[(PathBuf, Option<String>, String)], backup_dir: &Path, locale: UiLocale) -> Result<()> {
    commit_files(writes, Some(backup_dir), locale)
}

fn commit_files(writes: &[(PathBuf, Option<String>, String)], backup_dir: Option<&Path>, locale: UiLocale) -> Result<()> {
    let mut staged = Vec::new();
    for (path, old, text) in writes {
        let parent = path.parent().context(i18n::ui_text(locale, "profile.parent_missing"))?;
        fs::create_dir_all(parent)?;
        if let (Some(original), Some(backup_dir)) = (old, backup_dir) {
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
struct Snapshot { last_source:Option<String>, coverage:[usize;4], has_custom: bool, target: Target, at: Instant, profile: Profile, reason: Option<&'static str> }
pub(super) fn invalidate(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Snapshot>(egui::Id::new("runnerauto_shared_performance_snapshot")));
    ctx.request_repaint();
}

fn snapshot(ctx: &egui::Context, target: &Target, locale: UiLocale) -> Snapshot {
    let id = egui::Id::new("runnerauto_shared_performance_snapshot");
    let previous=ctx.data(|d|d.get_temp::<Snapshot>(id)).filter(|s|s.target==*target);
    if let Some(s)=previous.as_ref().filter(|s|s.at.elapsed()<Duration::from_millis(750)){return s.clone();}
    let mut last_source=None;
    let mut has_custom = false;
    let mut coverage=[0;4];
    let (profile, reason) = match read_source(&target.path, locale).and_then(|source| {
        let (memory, menu) = load_memory(target, locale)?;
        has_custom = memory.custom.is_some();
        Ok((source, memory, IniFile::parse(menu.as_deref().unwrap_or_default())))
    }) {
        Ok((source, memory, menu)) => { let ini = IniFile::parse(source.as_deref().unwrap_or_default()); coverage=previous.as_ref().filter(|s|s.reason.is_none() && s.last_source==source)
                .map(|s|s.coverage).unwrap_or_else(||std::array::from_fn(|i|mapped_count(i,&plan(&ini,target,Profile::PENG[i]))));
            last_source=source; (detected(target, &ini, &values(target, &ini, &menu), &memory), target.blocked.or_else(|| conflicts(&ini, target).then_some("profile.environment")).or_else(|| section_conflict(&ini, target).then_some("profile.section_conflict"))) }
        Err(_) => (Profile::Custom, Some("profile.read_error")),
    };
    let result = Snapshot { last_source, coverage, has_custom, target: target.clone(), at: Instant::now(), profile, reason };
    ctx.data_mut(|d| d.insert_temp(id, result.clone()));
    result
}

impl RunnerAutoApp {
    // Use the same plans, GPU constraints, custom snapshot and persistence as Home.
    pub(super) fn settings_strip(&mut self,ui:&mut egui::Ui,t:&Target,extra:&[(String,bool)],slot:Option<egui::Rect>)->(bool,Option<usize>){
        let state=snapshot(ui.ctx(),t,self.locale);
        let current=if state.profile.series_s()&&!t.is_series_s(&self.config){Profile::Custom}else{state.profile};
        // Preserve a stable preset strip across projects. Unsupported entries stay visible
        // in a neutral disabled state instead of disappearing or looking selectable.
        let choices:Vec<_>=Profile::MENU.into_iter().chain([Profile::NativeScale]).chain(Profile::PENG).chain([Profile::Custom]).collect();
        let enabled=!self.working&&!self.game_workload_active();
        let empty = IniFile::parse("");
        let mut items=choices.iter().map(|&p|{
            let supported = if let Some(i)=p.peng(){state.coverage[i]>0} else if p == Profile::Custom {
                state.has_custom || current == Profile::Custom
            } else {
                (!p.runner() || providers(t).is_some()) && !plan(&empty,t,p).is_empty()
            };
            let hint=if supported && state.reason.is_none(){p.hint(self.locale,&state)}
                else{i18n::ui_text(self.locale,state.reason.unwrap_or("profile.unsupported"))};
            (p.label(self.locale),hint,enabled&&state.reason.is_none()&&supported)
        }).collect::<Vec<_>>();
        items.extend(extra.iter().map(|(label,supported)|(
            label.clone(), label.clone(), enabled && state.reason.is_none() && *supported
        )));
        let key=t.path.to_string_lossy();
        let active=choices.iter().position(|&v|v==current);
        let picked=match slot {
            Some(rect)=>inspector::picker(ui,&self.pal,self.locale,&key,&items,active,rect),
            None=>inspector::strip(ui,&self.pal,&key,&items,active)
        };
        let Some(index)=picked else{return (false,None);};
        let Some(&p)=choices.get(index) else{return (false,Some(index-choices.len()));};
        match self.activate_profile(t,p){
            Ok(count)=>{
                self.quick=None;
                self.quick_fps_pending=false;
                if p.runner(){self.notifications.profile_warning(self.locale,p,t.project,if matches!(providers(t),Some((_,"xess"))){"XeSS"}else{"FSR"});}
                self.status=i18n::ui_message(self.locale,"profile.applied",&[("profile",&p.label(self.locale)),("count",&count.to_string())]);
                invalidate(ui.ctx());
                (true,None)
            }
            Err(e)=>{self.error_dialog=Some(format!("RA-SETTINGS-001\n{e:#}"));(false,None)}
        }
    }

    fn activate_profile(&mut self,t:&Target,p:Profile)->Result<usize>{
        let current_console=t.console(&self.config);
        let restore_console=if p==Profile::Custom {load_memory(t,self.locale)?.0.custom_console} else {None};
        let desired_console=if p.series_s(){Some(EngineConsoleMode::SeriesS)}else if p==Profile::Custom{restore_console}else{None};
        let changed_console=desired_console.is_some_and(|mode|mode!=current_console);
        if !changed_console {
            return apply_with_console(t,p,self.locale,current_console);
        }
        let mut next=self.config.clone();
        t.set_console(&mut next,desired_console.unwrap());
        save_config_checked(&next)?;
        match apply_with_console(t,p,self.locale,current_console){
            Ok(count)=>{self.config=next; Ok(count+1)}
            Err(e)=>{save_config_checked(&self.config)?; Err(e)}
        }
    }

    pub(super) fn seed_runner(&mut self,ctx:&egui::Context, target:Result<Target>){
        if self.operation!=Operation::Install {return;}
        match target.and_then(|t|seed_clean_with_console(&t,self.locale,t.console(&self.config)).map(|ok|(t,ok))){
            Ok((t,true))=>{t.select_series_s(&mut self.config);self.quick=None;invalidate(ctx);}
            Ok((_,false))=>{}
            Err(e)=>{eprintln!("Runner FPS+ · {e:#}");self.notifications.push(NotificationKind::Warning,i18n::ui_message(self.locale, "Could not apply the {mode} profile.", &[("mode", "Runner FPS+")]));}
        }
    }

    /// Both UI entry points call this same capability-aware selector. Labels are
    /// inferred from the persisted native settings, never from a global preference.
    pub(super) fn draw_smart_profile(&mut self, ui: &mut egui::Ui, salt: impl std::hash::Hash, target: Option<Target>, width: f32) {
        self.profile_control(ui, salt, target, width, false);
    }

    pub(super) fn profile_control(&mut self, ui: &mut egui::Ui, salt: impl std::hash::Hash, target: Option<Target>, width: f32, header: bool) {
        let pal = self.pal;
        let locale = self.locale;
        let snapshot = target.as_ref().map(|t| snapshot(ui.ctx(), t, locale));
        let mut selected = snapshot.as_ref().map(|s| s.profile).unwrap_or(Profile::Default);
        if let Some(t)=target.as_ref(){
            if selected.series_s() && !t.is_series_s(&self.config){selected=Profile::Custom;}
        }else if self.config.installations.is_empty() && self.config.external_engine_installations.is_empty()
            && (self.gpu.vendor==GpuVendor::Amd || self.gpu.caps().dlss_upscaling()) {
            selected=Profile::RunnerFps;
        }
        let before = selected;
        let reason = snapshot.as_ref().and_then(|s| s.reason).or_else(|| target.is_none().then_some("profile.no_installation"));
        let busy = self.working || self.game_workload_active() || self.screen == Screen::GameSettings;
        let enabled = reason.is_none() && !busy;
        let mut options: Vec<_> = Profile::MENU.into_iter().chain([Profile::NativeScale]).chain(Profile::PENG).map(|p| {
            let option=style::SelectOption::new(p,p.label(locale));
            if p.peng().is_some_and(|i|snapshot.as_ref().is_some_and(|s|s.coverage[i]==0)) || p==Profile::NativeScale && target.as_ref().is_some_and(|t| plan(&IniFile::parse(""),t,p).is_empty()) {
                option.unavailable(i18n::ui_text(locale,"profile.unsupported"))
            }else if p.runner() && target.as_ref().is_some_and(|t|providers(t).is_none()){
                option.unavailable(i18n::ui_text(locale,"profile.runner_unavailable"))
            }else{option.description(snapshot.as_ref().map(|s|p.hint(locale,s)).unwrap_or_else(||i18n::ui_text(locale,p.description_key())))}
        }).collect();
        let custom = style::SelectOption::new(Profile::Custom, Profile::Custom.label(locale));
        options.push(if selected == Profile::Custom || snapshot.as_ref().is_some_and(|s| s.has_custom) {
            custom.description(i18n::ui_text(locale, "profile.custom_desc"))
        } else { custom.unavailable(i18n::ui_text(locale, "profile.no_custom")) });
        let label = selected.label(locale);
        let hint = reason.or_else(|| busy.then_some("profile.busy")).or_else(|| target.as_ref().is_some_and(|t| t.shared).then_some("profile.shared_path"));
        let picked=ui.add_enabled_ui(enabled, |ui| {
            let (response, _, picked) = if header {
                let project = target.as_ref().map_or(self.selected_home_project, |t| t.project);
                let order = [Profile::Default, Profile::Original, Profile::RunnerFps, Profile::Normal, Profile::RunnerQuality, Profile::Quality, Profile::NativeScale, Profile::PengS, Profile::PengX, Profile::PengFive, Profile::PengPro, Profile::Custom];
                options.sort_by_key(|o| order.iter().position(|&p| p == o.value));
                style::preset::menu(ui, &pal, salt, locale, project.label(), &mut selected, &options, width)
            } else {
                style::select_menu_pick(ui, &pal, salt, &mut selected, &label, &options, width)
            };
            if let Some(key) = hint { response.on_disabled_hover_text(i18n::ui_text(locale, key)).on_hover_text(i18n::ui_text(locale, key)); }
            picked
        }).inner;
        if enabled && picked && (selected != before || selected != Profile::Custom) {
            if let Some(target) = target.as_ref() {
                match self.activate_profile(target, selected) {
                    Ok(count) => {
                        if selected.runner() {
                            let generator = if matches!(providers(target),Some((_,"xess"))) {"XeSS"} else {"FSR"};
                            self.notifications.profile_warning(locale, selected, target.project, generator);
                        }
                        if selected==before && count==0 {return;}
                        self.quick = None;
                        self.quick_fps_pending = false;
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
    fn target(path: PathBuf, adapter: Adapter) -> Target { Target { backup_dir: path.parent().unwrap().join("Backup/Preset"), path, adapter, project:match adapter {Adapter::Native=>HomeProjectCard::LarpCity,Adapter::External(p)=>p}, caps: GpuCaps::detect(GpuVendor::Amd, &[]), blocked: None, shared: false } }
    fn assert_fg(card:HomeProjectCard,ini:&IniFile) {
        if xess::switch(card).is_some() {
            assert!(xess::selected(card,ini),"{card:?}");
            assert!(ini.get("frame_generator").is_none());
            assert_eq!(ini.get("frame_generation").as_deref(),(card==HomeProjectCard::Jaxe).then_some("off"));
        } else {
            assert_eq!(ini.get("frame_generator").as_deref(),Some(if xess::supported(card) {"xess"} else {"fsr"}),"{card:?}");
            assert_eq!(ini.get("frame_generation").as_deref(),Some("2x"),"{card:?}");
        }
    }
    #[test]
    fn manual_changes_override_named_profiles_even_for_unmanaged_fields() -> Result<()> {
        let locale = UiLocale::PtBr;
        for card in HomeProjectCard::ALL {
            let dir = tempfile::tempdir()?;
            let adapter = match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_) => Adapter::Native,
                port_manager::Adapter::External(_) => Adapter::External(card),
            };
            let mut t = target(dir.path().join("settings.ini"), adapter);
            t.project = card;
            fs::write(&t.path, "[picture]\nupscaler = fsr\n")?;
            apply(&t, Profile::Quality, locale)?;
            let old = read_source(&t.path, locale)?;
            let mut ini = IniFile::parse(old.as_deref().unwrap());
            ini.set("user_option", "keep", "local");
            t.save_manual(old.clone(), &ini, None, false, locale)?;
            assert_eq!(snapshot(&egui::Context::default(), &t, locale).profile, Profile::Custom, "{card:?}");
            assert_eq!(read_source(&t.path.with_extension("ini.bak"), locale)?, old);
            apply(&t, Profile::Normal, locale)?;
            apply(&t, Profile::Custom, locale)?;
            assert_eq!(external_quick::read(&t.path)?.get("user_option").as_deref(), Some("keep"));
            assert_eq!(snapshot(&egui::Context::default(), &t, locale).profile, Profile::Custom);
        }
        Ok(())
    }

    #[test]
    fn experimental_switch_restores_advanced_values() -> Result<()> {
        let temp=tempfile::tempdir()?;
        let t=target(temp.path().join("settings.ini"),Adapter::Native);
        fs::write(&t.path,"[picture]\nresolution = 3840x2160\n[untested]\ntree_quality = low\nunknown = keep\n")?;
        for profile in [Profile::PengPro,Profile::PengS,Profile::Default] {
            apply(&t,profile,UiLocale::PtBr)?;
            let ini=IniFile::parse(&fs::read_to_string(&t.path)?);
            assert_eq!(ini.get("resolution").as_deref(),Some("3840x2160"));
            assert_eq!(ini.get("unknown").as_deref(),Some("keep"));
        }
        let final_ini=IniFile::parse(&fs::read_to_string(&t.path)?);
        assert_eq!(final_ini.get("tree_quality").as_deref(),Some("low"));
        assert!(final_ini.get("water_reflection_res_x").is_none());
        Ok(())
    }
    #[test]
    fn experimental_catalog_matrix() {
        for card in HomeProjectCard::ALL {
            let adapter=match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_)=>Adapter::Native,
                port_manager::Adapter::External(_)=>Adapter::External(card)
            };
            let mut t=target(PathBuf::from("test/settings.ini"),adapter);
            t.project=card;
            for i in 0..4 {
                let mut ini=IniFile::parse("[picture]\nresolution = 3840x2160\nunknown = keep\n");
                let changes=plan(&ini,&t,Profile::PENG[i]);
                let count=mapped_count(i,&changes);
                assert!(count<=68);
                eprintln!("{card:?} {i} {count}/68");
                apply_plan(&mut ini,&t,&changes);
                assert_eq!(ini.get("resolution").as_deref(),Some("3840x2160"));
                assert_eq!(ini.get("unknown").as_deref(),Some("keep"));
                assert_eq!(apply_plan(&mut ini,&t,&changes),0);
            }
        }
    }
    #[test]
    fn complete_custom_snapshot_round_trips_all_thirteen_projects() -> Result<()> {
        let locale = UiLocale::PtBr;
        for card in HomeProjectCard::ALL {
            let adapter = match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_) => Adapter::Native,
                port_manager::Adapter::External(_) => Adapter::External(card),
            };
            let dir = tempfile::tempdir()?;
            let mut t = target(dir.path().join("settings.ini"), adapter);
            t.project = card;

            // The console choice belongs to the installation/project configuration and
            // must survive serialization independently of the in-memory editor session.
            let mut config = UserConfig::default();
            t.set_console(&mut config, EngineConsoleMode::SeriesX);
            let reopened_config: UserConfig = serde_json::from_str(&serde_json::to_string(&config)?)?;
            assert_eq!(t.console(&reopened_config), EngineConsoleMode::SeriesX, "{card:?}");

            let fields = custom_fields(&t);
            assert!(!fields.is_empty(), "{card:?}: catálogo personalizado vazio");
            let mut ini = IniFile::parse("");
            let mut written_keys: Vec<String> = Vec::new();
            for field in &fields {
                if field.key == "display_mode" && mini(&t) { continue; }
                if matches!(adapter, Adapter::External(_))
                    && written_keys.iter().any(|key| key.eq_ignore_ascii_case(field.key))
                {
                    continue;
                }
                let Some(value) = field.choices.iter().find(|value| **value != "default") else { continue };
                ini.set(field.key, value, field.section);
                written_keys.push(field.key.to_string());
            }

            // MiniXS keeps its display mode in a companion file, not settings.ini.
            if mini(&t) {
                fs::write(t.path.with_file_name("menu_style.ini"), "display_mode = borderless-windowed\n")?;
            }

            // VODKA keeps output resolution in a sibling sidecar; the other projects
            // expose it through their regular INI catalog (including Radeon City's
            // rc_resolution under [runnerauto]).
            let resolution = if resolution_sidecar(&t) {
                Some(vodka_catalog::RESOLUTIONS[6].to_string())
            } else {
                None
            };
            let resolution_edit = resolution.clone().map(|after| (None, after));
            t.save_manual_with_console(None, &ini, resolution_edit, false, EngineConsoleMode::SeriesX, locale)?;

            let menu_before = read_source(&t.path.with_file_name("menu_style.ini"), locale)?;
            let original_values = values(
                &t,
                &ini,
                &IniFile::parse(menu_before.as_deref().unwrap_or_default()),
            );
            assert!(!original_values.is_empty(), "{card:?}: snapshot sem valores");

            // Switching away must not destroy the manually captured values.
            apply_with_console(&t, Profile::Default, locale, EngineConsoleMode::SeriesX)?;
            if resolution.is_some() {
                // Simulate a later resolution change outside the profile selector; the
                // Custom profile must still restore its saved sidecar value.
                fs::write(resolution_path(&t), vodka_catalog::RESOLUTIONS[0])?;
            }

            // Re-open the same target to simulate closing and starting RunnerAuto again.
            let reopened = t.clone();
            let persisted = load_memory(&reopened, locale)?.0;
            assert_eq!(persisted.custom_console, Some(EngineConsoleMode::SeriesX), "{card:?}");
            if let Some(expected) = resolution.as_deref() {
                assert_eq!(persisted.custom_resolution.as_deref(), Some(expected), "{card:?}");
            }

            apply_with_console(&reopened, Profile::Custom, locale, EngineConsoleMode::SeriesX)?;
            let restored_source = read_source(&reopened.path, locale)?.unwrap_or_default();
            let restored_ini = IniFile::parse(&restored_source);
            let restored_menu = IniFile::parse(
                read_source(&reopened.path.with_file_name("menu_style.ini"), locale)?.as_deref().unwrap_or_default(),
            );
            assert_eq!(values(&reopened, &restored_ini, &restored_menu), original_values, "{card:?}");
            if let Some(expected) = resolution.as_deref() {
                assert_eq!(read_source(&resolution_path(&reopened), locale)?.as_deref(), Some(expected), "{card:?}");
            }
            if mini(&reopened) {
                assert_eq!(restored_menu.get("display_mode").as_deref(), Some("borderless-windowed"));
            }
        }
        Ok(())
    }

    #[test]
    fn manual_resolution_and_stale_write_protection() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let locale = UiLocale::PtBr;
        let t = target(dir.path().join("settings.ini"), Adapter::External(HomeProjectCard::Vodka));
        let ini = IniFile::parse("");
        let resolution = vodka_catalog::RESOLUTIONS[0].to_string();
        t.save_manual(None, &ini, Some((None, resolution.clone())), false, locale)?;
        assert_eq!(snapshot(&egui::Context::default(), &t, locale).profile, Profile::Custom);
        assert_eq!(fs::read_to_string(dir.path().join("runnerauto-resolution"))?, resolution);
        let meta = fs::read(memory_path(&t))?;
        fs::write(&t.path, "[picture]\nupscaler = off\n")?;
        assert!(t.save_manual(None, &ini, None, false, locale).is_err());
        assert_eq!(fs::read(memory_path(&t))?,meta);
        assert_eq!(external_quick::read(&t.path)?.get("upscaler").as_deref(),Some("off"));
        Ok(())
    }

    #[test]
    fn quality_click_persists_for_every_project() -> Result<()> {
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig::default(), false);
        for card in HomeProjectCard::ALL {
            let tmp = tempfile::tempdir()?;
            let adapter = match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_) => Adapter::Native,
                port_manager::Adapter::External(_) => Adapter::External(card),
            };
            let mut t = target(tmp.path().join("settings.ini"), adapter);
            t.project = card;
            fs::write(&t.path, "[picture]\nupscaler = fsr\nunknown = keep\n")?;
            let label = Profile::Quality.label(app.locale);
            let mut frame = |events| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 180.))),
                    events, ..Default::default()
                };
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        app.settings_strip(ui, &t, &[], None);
                    });
                })
            };
            let mut output = frame(vec![]);
            // Custom can be on the second page. Exercise the real previous button.
            for _ in 0..Profile::SELECTABLE.len() {
                if output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label)){break;}
                let pos=output.shapes.iter().find_map(|s|match &s.shape {
                    egui::Shape::Text(t) if t.galley.text()=="‹"=>Some(t.pos+t.galley.size()*0.5),
                    _=>None
                }).expect("previous preset page");
                for pressed in [true,false] {
                    frame(vec![egui::Event::PointerMoved(pos),egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);
                }
                output=frame(vec![]);
            }
            let pos = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos + text.galley.size()*0.5),
                _ => None,
            }).unwrap_or_else(|| panic!("{card:?}: {label}"));
            for pressed in [true,false] {
                frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }]);
            }
            assert!(app.error_dialog.is_none(), "{card:?}: {:?}", app.error_dialog);
            let reopened = snapshot(&egui::Context::default(), &t, app.locale);
            assert_eq!(reopened.profile, Profile::Quality, "{card:?}");
            assert_eq!(external_quick::read(&t.path)?.get("unknown").as_deref(), Some("keep"));
        }
        Ok(())
    }

    #[test]
    fn experimental_profiles_stay_inside_each_adapter() {
        for card in HomeProjectCard::ALL {
            let adapter=match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_) => Adapter::Native,
                port_manager::Adapter::External(_) => Adapter::External(card)
            };
            let mut t=target(PathBuf::from("unused.ini"),adapter);
            t.project=card;
            for profile in Profile::SELECTABLE {
                let mut ini=IniFile::parse("[picture]\nresolution = 3840x2160\nframe_rate = 120\nupscaler = fsr\nframe_generation = off\nunknown = keep\n");
                let changes=plan(&ini,&t,profile);
                if card==HomeProjectCard::VictoryBogdy && profile==Profile::NativeScale {
                    assert!(changes.is_empty());
                    continue;
                }
                assert!(!changes.is_empty(),"{card:?} {profile:?}");
                apply_plan(&mut ini,&t,&changes);
                assert_fg(card,&ini);
                if profile.peng().is_none() {continue;}
                let catalog=custom_fields(&t);
                for c in &changes {
                    if matches!(c.key,"frame_generation"|"frame_generator"|"frame_gen"|"CLANCY_XESS_FG"|"taa") {continue;}
                    if let Some(value)=c.value {
                        assert!(supports(&t,c.key,value,"") || catalog.iter().any(|f|
                            f.key==c.key && f.section==c.section && f.choices.contains(&value)),"{card:?} {}",c.key);
                    } else {
                        assert!(xess::switch(card).is_some_and(|(key,_,_,_)| key==c.key));
                    }
                }
                apply_plan(&mut ini,&t,&changes);
                assert_eq!(apply_plan(&mut ini,&t,&changes),0);
                let cap=if supports(&t,"frame_rate","30",""){"30"}else{"120"};
                for (k,v) in [("resolution","3840x2160"),("frame_rate",cap),("upscaler","fsr"),("unknown","keep")] {
                    assert_eq!(ini.get(k).as_deref(),Some(v),"{card:?} {profile:?} {k}");
                }
            }
        }
    }
    #[test]
    fn all_registered_ports_have_distinct_supported_profile_plans() {
        for card in HomeProjectCard::ALL {
            let adapter = match port_manager::port(card).unwrap().adapter { port_manager::Adapter::Native(_) => Adapter::Native, port_manager::Adapter::External(_) => Adapter::External(card) };
            let target = target(PathBuf::from("unused.ini"), adapter);
            let mut ini = IniFile::parse("[picture]\nresolution = 3840x2160\nupscaler = fsr\nframe_generation = off\nframe_rate = 120\nunknown = keep\nrt_dynamic_shadows = on\n");
            for profile in [Profile::Normal, Profile::Quality, Profile::RunnerFps, Profile::RunnerQuality, Profile::Default] {
                let changes = plan(&ini, &target, profile);
                assert!(!changes.is_empty(), "{:?}", card);
                apply_plan(&mut ini, &target, &changes);
                assert_eq!(identify(&ini, &target), profile, "{:?}", card);
                if profile != Profile::Default {
                    assert_eq!(ini.get("frame_rate").as_deref(), Some(if profile.runner(){"60"}else{"120"}));
                    assert_eq!(ini.get("upscaler").as_deref(), Some("fsr"));
                } else {
                    assert_fg(target.project,&ini); for key in ["upscaler", "frame_rate"] { assert!(ini.get(key).is_none()); }
                }
                for (key, expected) in [("resolution", "3840x2160"), ("unknown", "keep"), ("rt_dynamic_shadows", "on")] { assert_eq!(ini.get(key).as_deref(), Some(expected)); }
            }
            assert!(ini.get("texture_detail").is_none());
        }
    }
    #[test]
    fn native_runner_uses_performance_without_experimental_overrides() {
        let native = target(PathBuf::from("test.ini"), Adapter::Native);
        let mut ini = IniFile::parse("[picture]\nupscaler = fsr\nframe_rate = 60\nresolution = 3840x2160\n[untested]\ndraw_scale = 90%\ntex_lod_scale_global = 1.0\n");
        let changes = plan(&ini, &native, Profile::RunnerFps);
        apply_plan(&mut ini, &native, &changes);
        for key in NATIVE_QUALITY {assert!(ini.get(key).is_none(),"{key}");}
        assert!(ini.get("texture_detail").is_none());
        for (key, expected) in [("frame_generator","fsr"), ("upscaler_mode","performance"),
            ("frame_rate","60"), ("resolution","3840x2160"), ("draw_scale","90%"), ("tex_lod_scale_global","1.0")] {
            assert_eq!(ini.get(key).as_deref(), Some(expected), "{key}");
        }
    }
    #[test]
    fn sherex_runner_migrates_sport_without_replacing_custom() {
        let dir = tempfile::tempdir().unwrap();
        let t = target(dir.path().join("settings.ini"), Adapter::External(HomeProjectCard::SherexAmd));
        let old = IniFile::parse("[picture]\nupscaler = fsr\nupscaler_mode = performance\ntexture_detail = 2 levels down\ndraw_scale = 70%\ncrowd_density = 50%\ntraffic_density = 40%\n");
        fs::write(&t.path, old.to_text()).unwrap();
        let custom = Values::from([("frame_rate".to_string(), "120".to_string())]);
        let memory = Memory { schema_version: 2, active: Profile::RunnerFps.index(), applied: values(&t, &old, &IniFile::parse("")), custom: Some(custom.clone()), ..Memory::default() };
        fs::write(memory_path(&t), serde_json::to_vec(&memory).unwrap()).unwrap();
        apply(&t, Profile::RunnerFps, UiLocale::En).unwrap();
        let ini = external_quick::read(&t.path).unwrap();
        assert!(ini.get("draw_scale").is_none());
        for (key, value) in [("frame_generator","xess"),("crowd_density","50%"),("traffic_density","50%"),("upscaler_mode","performance")] {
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
        apply(&target, Profile::RunnerFps, UiLocale::En).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(identify(&IniFile::parse(&after), &target), Profile::RunnerFps);
        assert!(fs::read_dir(dir.path().join("Backup/Preset")).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().ends_with(".bak") && fs::read_to_string(e.path()).ok().as_deref() == Some(original)));
        assert_eq!(apply(&target, Profile::RunnerFps, UiLocale::En).unwrap(), 0);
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
            assert_fg(project,&reset); for key in ["frame_rate", "upscaler"] {
                assert!(reset.get(key).is_none());
            }
            if mini(&t) { assert!(external_quick::read(&menu).unwrap().get("display_mode").is_none()); }
            for preset in [Profile::RunnerFps, Profile::Normal, Profile::Quality, Profile::Custom] {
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
    fn vodka_first_choice_from_empty_profile_and_reopen() -> Result<()> {
        let dir=tempfile::tempdir()?;
        let root=dir.path();
        let mut record=rdna_record(root);
        record.project=HomeProjectCard::Vodka;
        record.version="v0.8.1".into();
        let caps=GpuCaps::detect(GpuVendor::Amd,&["RX 9060 XT".into()]);
        for p in [Profile::RunnerFps,Profile::RunnerQuality] {
            let t=Target::external(root,&record,caps)?;
            assert!(snapshot(&egui::Context::default(),&t,UiLocale::PtBr).reason.is_none());
            apply(&t,p,UiLocale::PtBr)?;
            assert_eq!(t.path,external_quick::settings_path(root,&record,caps.vendor)?);
            assert_eq!(snapshot(&egui::Context::default(),&t,UiLocale::En).profile,p);
        }
        record.linked=true;
        assert!(Target::external(root,&record,caps)?.blocked.is_some());
        Ok(())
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
        assert!(apply(&t, Profile::RunnerFps, UiLocale::PtBr)? > 0);
        assert!(t.path.is_file());
        let reopened = Target::external(root, &saved, caps)?;
        assert_eq!(reopened.path, external_quick::settings_path(root, &record, GpuVendor::Amd)?);
        assert_eq!(snapshot(&egui::Context::default(), &reopened, UiLocale::PtBr).profile, Profile::RunnerFps);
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
        for project in [HomeProjectCard::MiniXs] {
            let target = target(dir.path().join("settings.ini"), Adapter::External(project));
            assert!(apply(&target, Profile::RunnerFps, UiLocale::En).is_err());
            assert!(!target.path.exists());
        }
    }

    #[test]
    fn clean_install_runner_matrix_and_native_performance_roundtrip()->Result<()> {
        for card in HomeProjectCard::ALL{
            let adapter=match port_manager::port(card).unwrap().adapter {
                port_manager::Adapter::Native(_)=>Adapter::Native,
                port_manager::Adapter::External(_)=>Adapter::External(card),
            };
            for vendor in [GpuVendor::Amd,GpuVendor::Nvidia]{
                if let Adapter::External(p)=adapter {if !project_registry::supports_gpu(p,vendor){continue;}}
                let dir=tempfile::tempdir()?;
                let mut t=target(dir.path().join("settings.ini"),adapter);
                t.project=card;
                t.caps=GpuCaps::detect(vendor,&["NVIDIA GeForce RTX 3060".to_string()]);
                assert!(seed_clean(&t,UiLocale::PtBr)?,"{card:?} {vendor:?}");
                for (preset,scale,density) in [(Profile::RunnerFps,"performance","50%"),(Profile::RunnerQuality,"quality","75%")] {
                    if preset==Profile::RunnerQuality{apply(&t,preset,UiLocale::PtBr)?;}
                    let ini=external_quick::read(&t.path)?;
                    let nvidia=vendor==GpuVendor::Nvidia;
                    let generator=if matches!(card,HomeProjectCard::LarpCity|HomeProjectCard::LarpNeo|HomeProjectCard::MiniXs|HomeProjectCard::StivenLvdk){"fsr"}else{"xess"};
                    if xess::switch(card).is_some(){assert!(xess::selected(card,&ini));}
                    for (key,want) in [("frame_rate","60"),("frame_generation","2x"),("frame_generator",generator),("upscaler_mode",scale),("upscaler",if nvidia{"dlss"}else{"fsr"}),("taa","0"),("motion_blur","off"),("motion_blur_limit","8"),("reflex",if nvidia{"on"}else{"off"})] {
                        if card==HomeProjectCard::Jaxe && key=="taa" {assert!(ini.get(key).is_none());continue;}
                        if card==HomeProjectCard::Jaxe && key=="frame_generation"{assert_eq!(ini.get(key).as_deref(),Some("off"));continue;}
                        if xess::switch(card).is_some() && matches!(key,"frame_generator"|"frame_generation"){assert!(ini.get(key).is_none());continue;}
                        if key=="reflex" && card==HomeProjectCard::VictoryBogdy {assert!(ini.get(key).is_none());continue;}
                        if key=="reflex" && card==HomeProjectCard::VodkaRdna && adapter!=Adapter::Native {continue;}
                        assert_eq!(ini.get(key).as_deref(),Some(want),"{card:?} {vendor:?} {key}");
                    }
                    if mini(&t){assert_eq!(external_quick::read(&t.path.with_file_name("menu_style.ini"))?.get("display_mode").as_deref(),Some("windowed"));}
                    else if card==HomeProjectCard::StivenLvdk {assert!(ini.get("display_mode").is_none());}
                    else if matches!(adapter,Adapter::Native|Adapter::External(HomeProjectCard::Clancy)){assert_eq!(ini.get("borderless").as_deref(),Some("off"));}
                    else{assert_eq!(ini.get("display_mode").as_deref(),Some("windowed"),"{card:?}");}
                    for k in ["crowd_density","traffic_density"]{
                        if supports(&t,k,density,generator){assert_eq!(ini.get(k).as_deref(),Some(density),"{card:?} {k}");}
                        else{assert!(ini.get(k).is_none());}
                    }
                    assert_eq!(snapshot(&egui::Context::default(),&t,UiLocale::En).profile,preset,"{card:?}");
                    assert!(!seed_clean(&t,UiLocale::PtBr)?);
                }
                apply(&t,Profile::Original,UiLocale::En)?;
                assert_eq!(snapshot(&egui::Context::default(),&t,UiLocale::En).profile,Profile::Original,"{card:?}");
                let ini=external_quick::read(&t.path)?;
                assert_fg(card,&ini); for key in ["upscaler","frame_rate","reflex","crowd_density","taa"]{assert!(ini.get(key).is_none());}
                apply(&t,Profile::Default,UiLocale::En)?;
                assert_eq!(snapshot(&egui::Context::default(),&t,UiLocale::En).profile,Profile::Default);
            }
        }
        Ok(())
    }
    #[test]
    fn clean_seed_never_replaces_existing_ini_or_forces_fsr_on_gtx()->Result<()>{
        let d=tempfile::tempdir()?;
        let mut t=target(d.path().join("settings.ini"),Adapter::Native);
        t.caps=GpuCaps::detect(GpuVendor::Nvidia,&["GTX 1660".into()]);
        assert!(!seed_clean(&t,UiLocale::En)?);
        assert!(!t.path.exists());
        t.caps=GpuCaps::detect(GpuVendor::Amd,&[]);
        let original="[picture]\nframe_rate = 90\nreflex = boost\nmotion_blur = on\n";
        fs::write(&t.path,original)?;
        assert!(!seed_clean(&t,UiLocale::En)?);
        assert_eq!(fs::read_to_string(&t.path)?,original);
        apply(&t,Profile::RunnerQuality,UiLocale::En)?;
        apply(&t,Profile::Custom,UiLocale::En)?;
        let ini=external_quick::read(&t.path)?;
        assert_eq!(ini.get("reflex").as_deref(),Some("boost"));
        assert_eq!(ini.get("motion_blur").as_deref(),Some("on"));
        Ok(())
    }

    #[test]
    fn seed_only_on_first_install_and_original_selects_engine_per_project()->Result<()>{
        let dir=tempfile::tempdir()?;
        let ctx=egui::Context::default();
        let mut app=RunnerAutoApp::new_with_config(&ctx,UserConfig::default(),false);
        let t=target(dir.path().join("settings.ini"),Adapter::External(HomeProjectCard::Shadder));
        app.config.set_engine_console(HomeProjectCard::Shadder,EngineConsoleMode::SeriesX);
        app.config.set_engine_console(HomeProjectCard::MiniXs,EngineConsoleMode::SeriesX);
        for operation in [Operation::Update,Operation::Reinstall,Operation::Restore,Operation::Version]{
            app.operation=operation;
            app.seed_runner(&ctx,Ok(t.clone()));
            assert!(!t.path.exists());
            assert!(!t.is_series_s(&app.config));
        }
        app.operation=Operation::Install;
        app.seed_runner(&ctx,Ok(t.clone()));
        assert!(t.is_series_s(&app.config));
        assert_eq!(snapshot(&ctx,&t,UiLocale::PtBr).profile,Profile::RunnerFps);
        assert_eq!(app.config.engine_console(HomeProjectCard::MiniXs),EngineConsoleMode::SeriesX);
        app.activate_profile(&t,Profile::Original)?;
        assert_eq!(snapshot(&egui::Context::default(),&t,UiLocale::PtBr).profile,Profile::Original);
        assert_eq!(Profile::Normal.label(UiLocale::PtBr),"Equilibrado");
        assert_eq!(Profile::RunnerFps.label(UiLocale::PtBr),"Runner FPS+");
        assert_eq!(Profile::RunnerQuality.label(UiLocale::PtBr),"Runner Qualidade");
        Ok(())
    }

    #[test]
    fn runner_menu_keeps_persisted_ids() {
        assert_eq!(Profile::MENU.map(|p| p.index().unwrap()), [1,4,0,5,2,3]);
    }
}

// Read the same adapter and selected preset as the profile selector. Never apply a profile here.
#[cfg(any(windows,target_os="linux"))]
pub(super) fn monitoring_profile(target:&Target,locale:UiLocale,series_s:bool)->Option<serde_json::Value>{
    let source=read_source(&target.path,locale).ok()??;
    let ini=IniFile::parse(&source);
    let mut window=ini.get("display_mode").or_else(||ini.get("window_mode"));
    let profile=load_memory(target,locale).ok().map(|(memory,menu)|{
        let menu=IniFile::parse(menu.as_deref().unwrap_or_default());
        if mini(target){window=menu.get("display_mode").or(window.take());}
        let p=detected(target,&ini,&values(target,&ini,&menu),&memory);
        if p.series_s()&&!series_s{Profile::Custom}else{p}
    });
    let output = resolution_sidecar(target).then(||fs::read_to_string(resolution_path(target)).ok()).flatten()
        .map(|s| s.trim().to_owned()).filter(|s| crate::vodka_catalog::RESOLUTIONS.contains(&s.as_str()))
        .or_else(||ini.get("rc_resolution")).or_else(||ini.get("resolution"))
        .or_else(||Some(format!("{}x{}",ini.get("width")?,ini.get("height")?)));
    Some(serde_json::json!({
        "graphics_preset":profile.map(|p|p.label_key()),
        "upscaling":ini.get("upscaler"), "upscaling_mode":ini.get("upscaler_mode"),
        "frame_generator":if xess::selected(target.project,&ini) {Some(String::from("xess"))}else{ini.get("frame_generator")},
        "frame_generation":if xess::selected(target.project,&ini){Some(String::from("2x"))}else{ini.get("frame_generation")},
        "fps_limit":ini.get("frame_rate").or_else(||ini.get("fps_limit")),
        "resolution":output,
        "base_resolution":ini.get("render_resolution").or_else(||ini.get("base_resolution")),
        "fsr":ini.get("fsr_version").or_else(||ini.get("rc_fsr_version")),
        "dlss":ini.get("dlss_version"), "xess":ini.get("xess_version"),
        "display_mode":window
    }))
}
