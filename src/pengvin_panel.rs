//! PengVIn 0.3.0 (bd66bed). Only explicit overrides are passed to the CLI.
use super::*;
use crate::pengvin::Settings;
use crate::preset_exchange::PresetDocument;
use serde_json::{json, Value};
type Map = BTreeMap<String, Value>;
#[derive(Deserialize)]
struct Field {
    #[serde(default)]
    pt: String,
    #[serde(default)]
    es: String,
    key: String,
    title: String,
    section: String,
    tab: String,
    adv: bool,
    shape: Value,
    value: Value,
}
fn fields() -> &'static [Field] {
    static DB: std::sync::OnceLock<Vec<Field>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        serde_json::from_str(include_str!("../data/pengvin/settings-0.3.0.json")).unwrap()
    })
}
fn base(v: &Value) -> &'static Value {
    pengvin::bases()
        .iter()
        .find(|g| g["preset"] == *v)
        .unwrap_or(&pengvin::bases()[1])
}
fn flatten(prefix: &str, v: &Value, out: &mut Map) {
    if let Some(o) = v.as_object() {
        for (k, v) in o {
            flatten(
                &if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                },
                v,
                out,
            )
        }
    } else {
        out.insert(prefix.into(), v.clone());
    }
}
fn nested(m: &Map) -> Value {
    let mut root = json!({});
    for (k, v) in m {
        let mut ptr = &mut root;
        for seg in k.split('.') {
            ptr = &mut ptr[seg];
        }
        *ptr = v.clone();
    }
    root
}
fn values(s: &Settings) -> Map {
    let mut m = s.overrides.clone();
    if !s.initialized && s.payload.is_object() {
        flatten("", &s.payload, &mut m);
    }
    normalize_map(&mut m);
    m
}
#[cfg(test)]
fn from_home(s: &mut Settings, v: Value) {
    let mut m = values(s);
    if v["graphics"] != s.payload["graphics"] {
        m.retain(|k, _| !k.starts_with("graphics."));
        flatten("graphics", &v["graphics"], &mut m);
    }
    m.remove("display.upscaler_quality");
    if !v["display"].is_null() {
        flatten("display", &v["display"], &mut m);
    }
    s.overrides = m;
    s.initialized = true;
    s.payload = v;
}
fn portable(f: &Field) -> bool {
    f.tab != "Developer"
        && f.shape[0] != "path"
        && !matches!(f.key.as_str(), "display.monitor" | "input.key_binds")
}
// Native integer fields are not identified by slider step size (FOV uses step 2).
// The catalog's integer defaults/choices identify other numeric integer controls.
fn integer_field(f: &Field) -> bool {
    matches!(f.key.as_str(),
        "display.gamma" | "display.fov_third_person_foot" |
        "display.fov_third_person_vehicle" | "display.fov_first_person_foot" |
        "display.fov_first_person_vehicle")
        || f.value.is_i64() || f.value.is_u64()
}

fn normalize_integer(f: &Field, v: &Value) -> Value {
    if integer_field(f) && v.is_f64() {
        if let Some(n) = v.as_f64() {
            if n.fract() == 0. && n >= i64::MIN as f64 && n < i64::MAX as f64 {
                return json!(n as i64);
            }
        }
    }
    v.clone()
}

fn normalize_map(m: &mut Map) {
    for f in fields() {
        if let Some(v) = m.get_mut(&f.key) {
            *v = normalize_integer(f, v);
        }
    }
}

fn check(f: &Field, v: &Value) -> bool {
    let normalized = normalize_integer(f, v);
    let v = &normalized;
    let k = f.key.as_str();
    if integer_field(f) && v.is_number() && !(v.is_i64() || v.is_u64()) {
        return false;
    }
    if v.is_null()
        || v.as_str()
            .is_some_and(|s| s.is_empty() || s.len() > 4096 || s.contains('\0'))
    {
        return false;
    }
    match f.shape[0].as_str() {
        Some("select") => {
            f.shape[1].as_array().unwrap().iter().any(|x| x[0] == *v)
                || match k {
                    "display.output" => {
                        v.as_str()
                            .and_then(|s| s.split_once('x'))
                            .is_some_and(|(a, b)| {
                                [a, b].iter().all(|s| s.parse::<u16>().is_ok_and(|n| n > 0))
                            })
                    }
                    "display.frame_interval" => v
                        .as_f64()
                        .is_some_and(|n| n == 0. || (1.0..=1000.).contains(&n)),
                    "input.key_binds" => v.as_str().is_some_and(|p| Path::new(p).is_absolute()),
                    _ => false,
                }
        }
        Some("range") => v.as_f64().is_some_and(|n| {
            n >= f.shape[1].as_f64().unwrap()
                && n <= f.shape[2].as_f64().unwrap()
                && (!integer_field(f) || n.fract() == 0.)
        }),
        Some("bool") => v.is_boolean(),
        Some("path") => v.as_str().is_some_and(|s| {
            let p = Path::new(s);
            p.is_absolute()
                && p.parent().is_some()
                && !p.components().any(|x| x == std::path::Component::ParentDir)
        }),
        _ => match k {
            "input.mouse_sensitivity" | "input.mouse_aim_sensitivity" => {
                v.as_f64().is_some_and(|n| n >= 0.05)
            }
            "display.hdr_peak" => v.as_f64().is_some_and(|n| (100.0..=10000.).contains(&n)),
            "display.hdr_ui_white" => v.as_f64().is_some_and(|n| (80.0..=1000.).contains(&n)),
            "run.keep_free" | "run.compile_keep_free" | "run.swap_max" | "run.shader_cache" => {
                v.as_str().is_some_and(|s| {
                    let at = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
                    let (n, u) = s.split_at(at);
                    n.parse::<u64>().is_ok()
                        && matches!(
                            u.trim().to_ascii_uppercase().as_str(),
                            "M" | "MB" | "MIB" | "G" | "GB" | "GIB"
                        )
                })
            }
            _ => v.is_number() || v.is_string() || (f.tab == "Developer" && v.is_array()),
        },
    }
}
fn validate(m: &Map, import: bool) -> Result<()> {
    for (k, v) in m {
        let f = fields()
            .iter()
            .find(|f| f.key == *k)
            .with_context(|| format!("RA-PENG-KEY · {k}"))?;
        anyhow::ensure!(
            (!import || portable(f)) && check(f, v),
            "RA-PENG-VALUE · {k}"
        );
    }
    Ok(())
}
pub(crate) fn apply(cmd: &mut Command, s: &Settings, game: bool, capture: bool) -> Result<()> {
    let m = values(s);
    validate(&m, false)?;

    // The CLI accepts setup options before the mesa subcommand.
    for (k, v) in m {
        if k == "game"
            || (!game && !k.starts_with("paths."))
            || (capture && matches!(k.as_str(), "display.hud" | "display.hud_config"))
        {
            continue;
        }
        let literal = toml::Value::try_from(v)?;
        cmd.arg("--set").arg(format!("{k}={literal}"));
    }
    Ok(())
}
fn cfg_dir() -> Result<PathBuf> {
    Ok(directories::BaseDirs::new()
        .context("RA-PENG-HOME")?
        .config_dir()
        .join("PengVIn"))
}
fn read_native(dir: &Path) -> Result<Map> {
    let file = dir.join("config.toml");
    let mut m = Map::new();
    if file.is_file() {
        let doc = fs::read_to_string(file)?.parse::<toml::Table>()?;
        let mut data = serde_json::to_value(doc)?;
        let profiles = data.as_object_mut().unwrap().remove("profile");
        flatten("", &data, &mut m);
        if let Some(name) = pengvin_runtime::selected_profile(dir) {
            if let Some(v) = profiles.as_ref().and_then(|p| p.get(&name)) {
                flatten("", v, &mut m);
            }
        }
    }
    m.retain(|k, _| fields().iter().any(|f| f.key == *k));
    Ok(m)
}
fn portable_data(m: &Map) -> Map {
    fields()
        .iter()
        .filter(|f| portable(f))
        .filter_map(|f| Some((f.key.clone(), m.get(&f.key)?.clone())))
        .collect()
}
fn encode(m: &Map, toml_file: bool) -> Result<Vec<u8>> {
    let mut out = portable_data(m);
    normalize_map(&mut out);
    validate(&out, true)?;
    anyhow::ensure!(!out.is_empty(), "RA-PENG-EMPTY");
    let mut obj = nested(&out);
    if toml_file {
        obj["settings"] = json!("pengvin");
        Ok(toml::to_string_pretty(&obj)?.into_bytes())
    } else {
        PresetDocument::new("pengvin", "PengVIn", "0.3.0", obj).encode()
    }
}
fn decode(bytes: &[u8], toml_file: bool) -> Result<Map> {
    anyhow::ensure!(bytes.len() <= 1048576, "RA-PENG-SIZE");
    let obj = if toml_file {
        let mut t = std::str::from_utf8(bytes)?.parse::<toml::Table>()?;
        anyhow::ensure!(
            t.remove("settings")
                .and_then(|v| v.as_str().map(str::to_owned))
                .as_deref()
                == Some("pengvin"),
            "RA-PENG-TOML"
        );
        serde_json::to_value(t)?
    } else {
        let d = PresetDocument::decode(bytes)?;
        d.validate_target("pengvin", "PengVIn", "0.3.0")?;
        d.payload
    };
    let mut m = Map::new();
    flatten("", &obj, &mut m);
    if m.get("input.key_binds") == Some(&json!("built-in")) {
        m.remove("input.key_binds");
    }
    anyhow::ensure!(!m.is_empty(), "RA-PENG-EMPTY");
    normalize_map(&mut m);
    validate(&m, true)?;
    Ok(m)
}
fn write_new(p: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(p.parent().context("RA-PENG-PATH")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(p)?;
    Ok(())
}
const TABS: [&str; 10] = [
    "Import and export",
    "General",
    "Display",
    "Graphics",
    "Input",
    "Overlays",
    "System",
    "Discord",
    "Paths",
    "Developer",
];
fn label<'a>(l: UiLocale, s: &'a str) -> &'a str {
    let (pt, es) = match s {
        "Import and export" => ("Importar e exportar", "Importar y exportar"),
        "General" => ("Geral", "General"),
        "Display" => ("Tela", "Pantalla"),
        "Graphics" => ("Gráficos", "Gráficos"),
        "Input" => ("Controles", "Controles"),
        "Overlays" => ("Sobreposições", "Superposiciones"),
        "System" => ("Sistema", "Sistema"),
        "Paths" => ("Pastas", "Carpetas"),
        "Developer" => ("Desenvolvedor", "Desarrollador"),
        "Window" => ("Janela", "Ventana"),
        "Picture" => ("Imagem", "Imagen"),
        "Camera and HUD" => ("Câmera e HUD", "Cámara y HUD"),
        "Upscaling" => ("Reconstrução de imagem", "Reescalado"),
        "Frame generation" => ("Geração de quadros", "Generación de fotogramas"),
        "Ray tracing" => ("Traçado de raios", "Trazado de rayos"),
        "Detail" => ("Detalhes", "Detalle"),
        "Effects" => ("Efeitos", "Efectos"),
        "Advanced" => ("Avançado", "Avanzado"),
        "Controller" => ("Controle", "Mando"),
        "Controller buttons" => ("Botões do controle", "Botones del mando"),
        "Mouse" => ("Mouse", "Ratón"),
        "Controls" => ("Controles", "Controles"),
        "Performance overlay" => ("Painel de desempenho", "Panel de rendimiento"),
        "Achievements" => ("Conquistas", "Logros"),
        "Memory" => ("Memória", "Memoria"),
        "Captures" => ("Capturas", "Capturas"),
        "Title" => ("Jogo", "Juego"),
        "Lighting" => ("Iluminação", "Iluminación"),
        "Shadows" => ("Sombras", "Sombras"),
        "Ray tracing quality" => (
            "Qualidade do traçado de raios",
            "Calidad del trazado de rayos",
        ),
        "Textures" => ("Texturas", "Texturas"),
        "World" => ("Mundo", "Mundo"),
        "Characters and effects" => ("Personagens e efeitos", "Personajes y efectos"),
        "Water" => ("Água", "Agua"),
        "Image and performance" => ("Imagem e desempenho", "Imagen y rendimiento"),
        "Profiling" => ("Análise de desempenho", "Análisis de rendimiento"),
        "Low" => ("Baixa", "Baja"),
        "Medium" => ("Média", "Media"),
        "High" => ("Alta", "Alta"),
        "Off" => ("Desligado", "Desactivado"),
        "On" => ("Ligado", "Activado"),
        "Auto" | "Automatic" => ("Automático", "Automático"),
        "Custom" => ("Personalizado", "Personalizado"),
        "Title default" => ("Padrão do jogo", "Predeterminado del juego"),
        "Uncapped" => ("Sem limite", "Sin límite"),
        "Match monitor" => ("Igual ao monitor", "Igual al monitor"),
        "Built-in TAAU" => ("TAAU integrado", "TAAU integrado"),
        "Off (Native)" => ("Desligado (nativo)", "Desactivado (nativo)"),
        "All cores" => ("Todos os núcleos", "Todos los núcleos"),
        "Split" => ("Dividida", "Dividida"),
        "Quality (67%)" => ("Qualidade (67%)", "Calidad (67%)"),
        "Balanced (59%)" => ("Equilibrado (59%)", "Equilibrado (59%)"),
        "Performance (50%)" => ("Desempenho (50%)", "Rendimiento (50%)"),
        "Ultra Performance (33%)" => ("Ultra desempenho (33%)", "Ultra rendimiento (33%)"),
        "Ultra Quality (77%)" => ("Ultra qualidade (77%)", "Ultra calidad (77%)"),
        "All" => ("Todos", "Todos"),
        "All shaders" => ("Todos os shaders", "Todos los sombreadores"),
        "Blue" => ("Azul", "Azul"),
        "Bottom left" => ("Inferior esquerdo", "Inferior izquierda"),
        "Bottom right" => ("Inferior direito", "Inferior derecha"),
        "Built-in" => ("Integrado", "Integrado"),
        "Cyan" => ("Ciano", "Cian"),
        "Cycle" => ("Alternar", "Alternar"),
        "D-pad down" => ("Direcional para baixo", "Cruceta abajo"),
        "D-pad up" => ("Direcional para cima", "Cruceta arriba"),
        "D-pad left" => ("Direcional esquerdo", "Cruceta izquierda"),
        "D-pad right" => ("Direcional direito", "Cruceta derecha"),
        "Default" => ("Padrão", "Predeterminado"),
        "Descriptors" => ("Descritores", "Descriptores"),
        "Discord default" => ("Padrão do Discord", "Predeterminado de Discord"),
        "Draws" => ("Desenhos", "Dibujos"),
        "Each range" => ("Cada intervalo", "Cada intervalo"),
        "Fewer" => ("Menos", "Menos"),
        "Fewest" => ("Mínimo", "Mínimo"),
        "Fill" => ("Preencher", "Rellenar"),
        "Frame timing" => ("Tempo de quadro", "Tiempo de fotograma"),
        "Full" => ("Completo", "Completo"),
        "GPU Wait" => ("Espera da GPU", "Espera de GPU"),
        "GPU-Timed" => ("Sincronizado pela GPU", "Sincronizado por GPU"),
        "Green" => ("Verde", "Verde"),
        "Native AA (100%)" => ("AA nativo (100%)", "AA nativo (100%)"),
        "Needed" => ("Necessário", "Necesario"),
        "None" => ("Nenhum", "Ninguno"),
        "Orange" => ("Laranja", "Naranja"),
        "Passes" => ("Passagens", "Pasadas"),
        "Pink" => ("Rosa", "Rosa"),
        "Play all videos" => ("Reproduzir todos", "Reproducir todos"),
        "Present-Timed" => (
            "Sincronizado pela apresentação",
            "Sincronizado por presentación",
        ),
        "Previously used shaders" => (
            "Shaders usados anteriormente",
            "Sombreadores usados anteriormente",
        ),
        "Purple" => ("Roxo", "Morado"),
        "Random" => ("Aleatório", "Aleatorio"),
        "Red" => ("Vermelho", "Rojo"),
        "Skip all videos" => ("Pular todos os vídeos", "Omitir todos los vídeos"),
        "Skip intro" => ("Pular introdução", "Omitir introducción"),
        "Skip non-looping videos" => ("Pular vídeos sem repetição", "Omitir vídeos sin repetición"),
        "Skipped" => ("Ignorados", "Omitidos"),
        "Start with essential shaders" => (
            "Iniciar com shaders essenciais",
            "Iniciar con sombreadores esenciales",
        ),
        "Steady" => ("Estável", "Estable"),
        "Top left" => ("Superior esquerdo", "Superior izquierda"),
        "Top right" => ("Superior direito", "Superior derecha"),
        "Where needed" => ("Quando necessário", "Cuando sea necesario"),
        "White" => ("Branco", "Blanco"),
        "Yellow" => ("Amarelo", "Amarillo"),
        "stereo" => ("Estéreo", "Estéreo"),
        _ => return s,
    };
    match l {
        UiLocale::PtBr => pt,
        UiLocale::En => s,
        UiLocale::Es => es,
    }
}
impl Field {
    fn name(&self, l: UiLocale) -> &str {
        if self.pt.is_empty() && l != UiLocale::En {
            return &self.key;
        }
        match l {
            UiLocale::PtBr => &self.pt,
            UiLocale::En => &self.title,
            UiLocale::Es => &self.es,
        }
    }
}
#[derive(Default, Clone)]
pub(crate) struct Panel {
    omitted: HashSet<String>,
    incoming: Option<Map>,
    monitors: Vec<String>,
    tab: usize,
    query: String,
    dev: bool,
    m: Map,
    under: Map,
    error: String,
    remap: Option<String>,
    dirty: bool,
    dragging: bool,
    save_failed: bool,
}
impl Panel {
    fn load(app: &RunnerAutoApp) -> Self {
        let s = &app.config.pengvin;
        let mut p = Self {
            tab: 1,
            m: values(s),
            ..Default::default()
        };
        for e in fs::read_dir("/sys/class/drm")
            .into_iter()
            .flatten()
            .flatten()
        {
            if fs::read_to_string(e.path().join("status")).is_ok_and(|v| v.trim() == "connected") {
                if let Some((_, n)) = e.file_name().to_string_lossy().split_once('-') {
                    p.monitors.push(n.to_string());
                }
            }
        }
        let loaded = cfg_dir().and_then(|dir| {
            p.under = read_native(&dir)?;
            Ok(())
        });
        if let Err(e) = loaded {
            p.error = e.to_string();
        }
        if let Some(dir) = app.pengvin_game() {
            p.under.insert("game".into(), json!(dir));
        }
        if let Some(d) = directories::BaseDirs::new() {
            for (k, path) in [
                ("saves", d.data_dir().join("PengVIn/saves")),
                ("deps", d.data_dir().join("PengVIn/deps")),
                ("cache", d.cache_dir().join("PengVIn")),
                (
                    "logs",
                    d.state_dir().unwrap_or(d.data_dir()).join("PengVIn/runs"),
                ),
            ] {
                p.under.entry(format!("paths.{k}")).or_insert(json!(path));
            }
        }
        p
    }
    fn v(&self, k: &str) -> Value {
        if let Some(v) = self.m.get(k) {
            return v.clone();
        }
        if let Some(key) = k.strip_prefix("graphics.").filter(|s| *s != "preset") {
            if !self.m.contains_key("graphics.preset") {
                if let Some(v) = self.under.get(k) {
                    return v.clone();
                }
            }
            return base(&self.v("graphics.preset"))[key].clone();
        }
        if let Some(v) = self.under.get(k) {
            return v.clone();
        }
        if k == "graphics.preset" && self.v("title.console") == "series-s" {
            return json!("series_s");
        }
        fields()
            .iter()
            .find(|f| f.key == k)
            .map(|f| f.value.clone())
            .unwrap_or_default()
    }
    fn change(&mut self, k: &str, v: Value) {
        let v = fields().iter().find(|f| f.key == k)
            .map(|f| normalize_integer(f, &v)).unwrap_or(v);
        if k == "graphics.preset" {
            self.m.retain(|key, _| !key.starts_with("graphics."));
            flatten("graphics", base(&v), &mut self.m);
        }
        if k == "display.upscaler" {
            if v == "title" && self.v("display.upscaler_quality") == "ultra_performance" {
                self.m
                    .insert("display.upscaler_quality".into(), json!("quality"));
            }
            if v == "title" || v == "off" {
                self.m
                    .insert("display.frame_generation".into(), json!("off"));
            }
        }
        if k == "display.frame_generation"
            && v == "fsr"
            && self.v("display.frame_generation_frames") == 6
        {
            self.m
                .insert("display.frame_generation_frames".into(), json!(5));
        }
        self.m.insert(k.into(), v);
        self.dirty = true;
    }
    fn allowed_choice(&self, key: &str, value: &Value) -> bool {
        match key {
            "display.upscaler_quality" if value == "ultra_performance" => {
                self.v("display.upscaler") != "title"
            }
            "display.frame_generation_frames" if value == 6 => {
                self.v("display.frame_generation") != "fsr"
            }
            _ => true,
        }
    }

    pub(crate) fn home_rows(app: &mut RunnerAutoApp, ui: &mut egui::Ui) {
        use crate::home_panels::{choice_list, ListItem};
        let id = egui::Id::new("pengvin-home-native");
        // Cache only the native defaults. Explicit overrides always come from the live configuration.
        let cached = ui.data_mut(|d| d.get_temp::<(Instant, Map)>(id));
        let under = match cached {
            Some((when, map)) if when.elapsed() < Duration::from_secs(3) => map,
            _ => {
                let map = cfg_dir()
                    .and_then(|dir| read_native(&dir))
                    .unwrap_or_default();
                ui.data_mut(|d| d.insert_temp(id, (Instant::now(), map.clone())));
                map
            }
        };
        let mut panel = Self {
            m: values(&app.config.pengvin),
            under,
            ..Default::default()
        };
        let pal = app.pal.performance();
        for (key, title) in [
            (
                "title.console",
                app.tr("Preset do motor", "Engine preset", "Preset del motor"),
            ),
            (
                "display.output",
                app.tr("Resolução", "Resolution", "Resolución"),
            ),
            (
                "display.fullscreen",
                app.tr("Modo janela", "Window mode", "Modo de ventana"),
            ),
            (
                "display.upscaler",
                app.tr("Upscaling", "Upscaling", "Reescalado"),
            ),
            (
                "display.upscaler_quality",
                app.tr("Modo de upscaling", "Upscaling mode", "Modo de reescalado"),
            ),
            (
                "display.frame_generation",
                app.tr(
                    "Gerador de quadros",
                    "Frame generator",
                    "Generador de cuadros",
                ),
            ),
            (
                "display.frame_generation_frames",
                app.tr(
                    "Geração de quadros",
                    "Frame Generation",
                    "Generación de fotogramas",
                ),
            ),
            (
                "display.frame_interval",
                app.tr("Limite de FPS", "FPS limit", "Límite de FPS"),
            ),
        ] {
            let current = panel.v(key);
            let mut options: Vec<(Value, String)> = if key == "display.fullscreen" {
                vec![
                    (json!(false), app.tr("Janela", "Windowed", "Ventana").into()),
                    (
                        json!(true),
                        app.tr("Tela cheia", "Fullscreen", "Pantalla completa")
                            .into(),
                    ),
                ]
            } else {
                let field = fields().iter().find(|f| f.key == key).unwrap();
                field.shape[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|o| panel.allowed_choice(key, &o[0]))
                    .map(|o| {
                        (
                            o[0].clone(),
                            label(app.locale, o[1].as_str().unwrap()).to_owned(),
                        )
                    })
                    .collect()
            };
            if !options.iter().any(|(v, _)| *v == current) {
                let name = match current.as_f64() {
                    Some(ms) if key == "display.frame_interval" && ms > 0. => {
                        format!("{:.1} FPS", 1000. / ms)
                    }
                    _ => shown(&current),
                };
                options.push((current.clone(), name));
            }
            let items: Vec<_> = options
                .iter()
                .map(|(v, name)| ListItem {
                    label: name.clone(),
                    tooltip: name.clone(),
                    selected: *v == current,
                })
                .collect();
            let enabled = panel.enabled(key)
                && (key != "display.frame_generation_frames"
                    || panel.enabled("display.frame_generation"));
            if let Some(i) = choice_list(ui, &pal, key, title, &items, enabled) {
                panel.change(key, options[i].0.clone());
            }
        }
        if panel.dirty {
            if let Err(err) = panel.save(app) {
                app.error_dialog = Some(err.to_string());
            } else {
                ui.data_mut(|d| d.remove::<Panel>(egui::Id::new("pengvin-settings-draft")));
                app.status = app
                    .tr(
                        "Aplicar na próxima partida",
                        "Apply on next launch",
                        "Aplicar en el próximo inicio",
                    )
                    .into();
            }
        }
    }

    fn enabled(&self, k: &str) -> bool {
        let u = self.v("display.upscaler");
        let fg = self.v("display.frame_generation");
        let rt = self.v("display.load_ray_tracing") == true;
        match k {
            "display.frame_generation" => u != "off" && u != "title",
            "display.frame_generation_frames" | "display.frame_generation_guard" => fg != "off",
            "display.fsr_paced" => fg == "fsr" && self.v("display.frame_generation_frames") == 2,
            "display.mfg_lean" | "display.mfg_decisive" => {
                fg == "fsr"
                    && self
                        .v("display.frame_generation_frames")
                        .as_u64()
                        .unwrap_or(2)
                        > 2
            }
            "display.upscaler_quality" => {
                u != "off"
                    && !(u == "title"
                        && (!self.v("display.render_scale").is_null()
                            || self.v("title.menu") == false))
            }
            "display.render_scale" => u == "title",
            "display.anti_aliasing" => u == "off",
            "display.fsr4_model" => u == "fsr4",
            "display.fsr_sharpness" => u == "fsr3" || u == "fsr4",
            "display.dlss_preset" | "display.ray_reconstruction" => u == "dlss",
            "display.ray_regeneration" => {
                rt && self.v("display.ray_tracing") != "off"
                    && (u != "dlss" || self.v("display.ray_reconstruction") == "off")
            }
            "display.ray_tracing" => rt,
            "display.ray_traced_shadows"
            | "display.ray_traced_lighting"
            | "display.ray_traced_reflections" => rt && self.v("display.ray_tracing") == "custom",
            "display.hdr_peak" | "display.hdr_ui_white" => self.v("display.hdr") == true,
            "discord.custom_icon" | "discord.custom_small_icon" => {
                self.v("discord.icon") == "custom"
            }
            _ => true,
        }
    }
    fn prepared(&mut self, app: &RunnerAutoApp) -> Result<Settings> {
        normalize_map(&mut self.m);
        validate(&self.m, false)?;
        anyhow::ensure!(
            !(self.v("display.upscaler") == "title"
                && self.v("display.upscaler_quality") == "ultra_performance"
                && (self.m.contains_key("display.upscaler")
                    || self.m.contains_key("display.upscaler_quality"))),
            "RA-PENG · TAAU / Ultra Performance"
        );
        let mut next = app.config.pengvin.clone();
        if let Some(path) = self.m.get("game").and_then(Value::as_str) {
            anyhow::ensure!(
                Path::new(path).join("game_scarlett_master.exe").is_file(),
                "RA-GAME-003 · game_scarlett_master.exe"
            );
            next.game_dir = Some(path.into());
        }
        next.overrides = self.m.clone();
        next.overrides.remove("game");
        next.initialized = true;
        let mut g = base(&self.v("graphics.preset")).clone();
        for (k, v) in &next.overrides {
            if let Some(key) = k.strip_prefix("graphics.") {
                g[key] = v.clone();
            }
        }
        next.payload = json!({"graphics":g});
        if let Some(v) = next.overrides.get("display.upscaler_quality") {
            next.payload["display"] = json!({"upscaler_quality":v});
        }
        Ok(next)
    }
    fn save(&mut self, app: &mut RunnerAutoApp) -> Result<()> {
        let next=self.prepared(app)?;
        let prev = std::mem::replace(&mut app.config.pengvin, next);
        if let Err(e) = save_config_checked(&app.config) {
            app.config.pengvin = prev;
            return Err(e.into());
        }
        if let Some(v) = self.m.remove("game") {
            self.under.insert("game".into(), v);
        }
        self.save_failed = false;
        self.dirty = false;
        self.error.clear();
        Ok(())
    }
    fn exportable(&self) -> Map {
        let mut all = self.under.clone();
        all.extend(self.m.clone());
        all.entry("graphics.preset".into())
            .or_insert_with(|| self.v("graphics.preset"));
        portable_data(&all)
    }
    fn selected(&self, m: &Map) -> Map {
        m.iter()
            .filter(|(k, _)| !self.omitted.contains(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
    fn choice(
        ui: &mut egui::Ui,
        app: &RunnerAutoApp,
        checked: &mut bool,
        mixed: bool,
        text: &str,
    ) -> bool {
        let pal = &app.pal;
        ui.scope(|ui| {
            let spacing = ui.spacing_mut();
            spacing.icon_width = 20.;
            spacing.icon_width_inner = 12.;
            spacing.icon_spacing = 10.;
            spacing.interact_size.y = 30.;
            let active = *checked || mixed;
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.rounding = egui::Rounding::same(5.);
                state.expansion = 0.;
                state.bg_fill = if active {
                    pal.success
                } else {
                    pal.surface_raised
                };
                state.bg_stroke = egui::Stroke::new(
                    1.0_f32,
                    if active {
                        pal.success
                    } else {
                        pal.border_visible
                    },
                );
                state.fg_stroke = egui::Stroke::new(2.0_f32, pal.check_ink());
            }
            widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, pal.success);
            let label = RichText::new(text)
                .font(style::sans(13.))
                .color(pal.text_primary);
            ui.add(egui::Checkbox::new(checked, label).indeterminate(mixed))
                .changed()
        })
        .inner
    }

    fn picker(&mut self, app: &RunnerAutoApp, ui: &mut egui::Ui) {
        let all = self.incoming.clone().unwrap_or_else(|| self.exportable());
        let count = self.selected(&all).len();
        let pal = &app.pal;
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{count} / {}", all.len()))
                    .font(style::mono(14.))
                    .color(pal.success),
            );
            if style::button_dense(
                ui,
                pal,
                app.tr("Selecionar todos", "Select all", "Seleccionar todos"),
                BtnKind::Secondary,
                Icon::Check,
                count < all.len(),
            )
            .clicked()
            {
                self.omitted.clear();
            }
            if style::button_dense(
                ui,
                pal,
                app.tr("Limpar seleção", "Clear selection", "Limpiar selección"),
                BtnKind::Secondary,
                Icon::Close,
                count > 0,
            )
            .clicked()
            {
                self.omitted = all.keys().cloned().collect();
            }
        });
        ui.add_space(8.);
        for tab in &TABS[1..9] {
            let group = fields()
                .iter()
                .filter(|f| &f.tab == tab && all.contains_key(&f.key))
                .collect::<Vec<_>>();
            if group.is_empty() {
                continue;
            }
            let n = group
                .iter()
                .filter(|f| !self.omitted.contains(&f.key))
                .count();
            let mut checked = n == group.len();
            ui.push_id(tab, |ui| {
                style::row_card_frame(pal)
                    .inner_margin(egui::Margin::symmetric(12., 7.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let id = ui.make_persistent_id("open");
                        let mut expanded = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        ui.horizontal(|ui| {
                            if Self::choice(ui, app, &mut checked, n > 0 && n < group.len(), "") {
                                for f in &group {
                                    if checked {
                                        self.omitted.remove(&f.key);
                                    } else {
                                        self.omitted.insert(f.key.clone());
                                    }
                                }
                            }
                            let w = ui.available_width();
                            let (r, button) =
                                ui.allocate_exact_size(egui::vec2(w, 34.), egui::Sense::click());
                            if button
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                expanded = !expanded;
                                ui.data_mut(|d| d.insert_temp(id, expanded));
                            }
                            let name = label(app.locale, tab);
                            ui.painter().text(
                                r.left_center(),
                                egui::Align2::LEFT_CENTER,
                                name,
                                style::sans_medium(14.),
                                pal.text_primary,
                            );
                            ui.painter().text(
                                r.right_center() - egui::vec2(34., 0.),
                                egui::Align2::RIGHT_CENTER,
                                format!("{n}/{}", group.len()),
                                style::mono(12.),
                                pal.text_secondary,
                            );
                            style::icons::paint_icon(
                                ui.painter(),
                                if expanded {
                                    Icon::ScrollUp
                                } else {
                                    Icon::ScrollDown
                                },
                                egui::Rect::from_center_size(
                                    r.right_center() - egui::vec2(11., 0.),
                                    egui::Vec2::splat(18.),
                                ),
                                pal.success,
                            );
                        });
                        if expanded {
                            ui.separator();
                            for f in &group {
                                let mut yes = !self.omitted.contains(&f.key);
                                let value = shown(&all[&f.key]);
                                let text = format!(
                                    "{}  ·  {}",
                                    f.name(app.locale),
                                    label(app.locale, &value)
                                );
                                if Self::choice(ui, app, &mut yes, false, &text) {
                                    if yes {
                                        self.omitted.remove(&f.key);
                                    } else {
                                        self.omitted.insert(f.key.clone());
                                    }
                                }
                            }
                        }
                    });
            });
        }
        if self.incoming.is_some() {
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui| {
                let entries = self.selected(&all);
                if style::button_dense(
                    ui,
                    pal,
                    app.tr("Carregar seleção", "Load selection", "Cargar selección"),
                    BtnKind::Success,
                    Icon::Check,
                    !entries.is_empty(),
                )
                .clicked()
                {
                    if entries.contains_key("graphics.preset") {
                        self.m
                            .retain(|k, _| !k.starts_with("graphics.") || self.omitted.contains(k));
                    }
                    self.m.extend(entries);
                    self.incoming = None;
                    self.omitted.clear();
                    self.dirty = true;
                }
                if style::button_dense(
                    ui,
                    pal,
                    app.tr("Cancelar", "Cancel", "Cancelar"),
                    BtnKind::Secondary,
                    Icon::Close,
                    true,
                )
                .clicked()
                {
                    self.incoming = None;
                    self.omitted.clear();
                }
            });
        } else {
            ui.add_space(12.);
            let enabled = !self.selected(&all).is_empty();
            for native in [true, false] {
                style::row_card_frame(pal)
                    .inner_margin(egui::Margin::symmetric(14., 12.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let title = if native {
                            "PengVIn · TOML"
                        } else {
                            "RunnerAuto · JSON"
                        };
                        let heading = |ui: &mut egui::Ui| {
                            ui.label(
                                RichText::new(title)
                                    .font(style::sans_medium(15.))
                                    .color(pal.success),
                            );
                        };
                        let mut action = |ui: &mut egui::Ui, import: bool| {
                            let (name, icon, kind) = if import {
                                (
                                    app.tr("Importar", "Import", "Importar"),
                                    Icon::Download,
                                    BtnKind::Secondary,
                                )
                            } else {
                                (
                                    app.tr("Exportar", "Export", "Exportar"),
                                    Icon::Save,
                                    BtnKind::Success,
                                )
                            };
                            if style::button_dense(ui, pal, name, kind, icon, import || enabled)
                                .clicked()
                            {
                                if let Err(e) = self.transfer(import, native) {
                                    self.error = e.to_string();
                                }
                            }
                        };
                        if ui.available_width() >= 480. {
                            ui.horizontal(|ui| {
                                heading(ui);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        action(ui, false);
                                        action(ui, true);
                                    },
                                );
                            });
                        } else {
                            heading(ui);
                            ui.add_space(6.);
                            ui.horizontal_wrapped(|ui| {
                                action(ui, true);
                                action(ui, false);
                            });
                        }
                    });
            }
        }
    }
    fn transfer(&mut self, import: bool, native: bool) -> Result<()> {
        let ext = if native { "toml" } else { "json" };
        let dialog = rfd::FileDialog::new().add_filter(ext, &[ext]);
        if import {
            if let Some(p) = dialog.pick_file() {
                anyhow::ensure!(p.metadata()?.len() <= 1048576, "RA-PENG-SIZE");
                self.incoming = Some(decode(&fs::read(p)?, native)?);
                self.omitted.clear();
                self.error.clear();
            }
        } else {
            let all = self.selected(&self.exportable());
            let data = encode(&all, native)?;
            if let Some(p) = dialog.set_file_name(format!("PengVIn.{ext}")).save_file() {
                anyhow::ensure!(
                    p.extension().and_then(|x| x.to_str()) == Some(ext)
                        && !p
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .eq_ignore_ascii_case("config.toml"),
                    "RA-PENG-PATH"
                );
                write_new(&p, &data)?;
            }
        }
        Ok(())
    }
}
fn shown(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        v.as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| v.to_string())
    }
}
impl Panel {
    fn control(&mut self, app: &RunnerAutoApp, ui: &mut egui::Ui, f: &Field) {
        let k = f.key.as_str();
        let mut v = self.v(k);
        let l = app.locale;
        let mut changed = false;
        let width = ui.available_width().min(220.);
        let mut kind = f.shape[0].as_str().unwrap();
        if matches!(
            k,
            "run.keep_free" | "run.compile_keep_free" | "run.swap_max"
        ) {
            kind = "memory";
        }
        if matches!(k, "input.mouse_sensitivity" | "input.mouse_aim_sensitivity") {
            kind = "mouse_slider";
        }
        if k == "input.key_binds" {
            kind = "path";
        }
        match kind {
            "memory" => {
                let mut selected = shown(&v);
                let items: Vec<_> = (1..=50)
                    .map(|n| style::SelectOption::new(format!("{n}G"), format!("{n} GB")))
                    .collect();
                let display = items
                    .iter()
                    .find(|item| item.value == selected)
                    .map(|item| item.title.clone())
                    .unwrap_or_else(|| selected.clone());
                if style::select_menu(ui, &app.pal, k, &mut selected, &display, &items, width).1 {
                    v = json!(selected);
                    changed = true;
                }
            }
            "mouse_slider" => {
                let mut n = v.as_f64().unwrap_or(1.);
                let max = n.max(10.);
                let response =
                    style::compact_slider(ui, &app.pal, Some((width - 78.).max(50.)), |ui| {
                        ui.add(
                            egui::Slider::new(&mut n, 0.05..=max)
                                .step_by(0.05)
                                .fixed_decimals(2)
                                .trailing_fill(true),
                        )
                    });
                self.dragging |= response.dragged();
                if response.changed() {
                    v = json!((n * 100.).round() / 100.);
                    changed = true;
                }
            }
            "bool" => {
                let mut on = v == true;
                if style::toggle_success(ui, &app.pal, &mut on).changed() {
                    v = json!(on);
                    changed = true;
                }
            }
            "select" => {
                let opts = f.shape[1].as_array().unwrap();
                let selected = opts
                    .iter()
                    .find(|o| o[0] == v)
                    .and_then(|o| o[1].as_str())
                    .map(|s| label(l, s).to_owned())
                    .unwrap_or_else(|| {
                        if v.is_null() {
                            label(
                                l,
                                if k == "display.output" {
                                    "Match monitor"
                                } else {
                                    "Title default"
                                },
                            )
                            .to_owned()
                        } else {
                            shown(&v)
                        }
                    });
                egui::ComboBox::from_id_salt(k)
                    .width(width)
                    .wrap()
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for o in opts {
                            if !self.allowed_choice(k, &o[0]) {
                                continue;
                            }
                            if ui
                                .selectable_label(o[0] == v, label(l, o[1].as_str().unwrap()))
                                .clicked()
                            {
                                v = o[0].clone();
                                changed = true;
                            }
                        }
                        if k == "display.output" || k == "display.frame_interval" {
                            ui.separator();
                            let id = ui.id().with("custom");
                            let mut text =
                                ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
                            ui.add(egui::TextEdit::singleline(&mut text).hint_text(
                                if k == "display.output" {
                                    "2560x1440"
                                } else {
                                    "FPS"
                                },
                            ));
                            ui.data_mut(|d| d.insert_temp(id, text.clone()));
                            if ui.button(label(l, "Custom")).clicked() {
                                let val = if k == "display.output" {
                                    json!(text)
                                } else {
                                    json!(text.parse::<f64>().ok().map(|n| if n == 0. {
                                        0.
                                    } else {
                                        1000. / n
                                    }))
                                };
                                if check(f, &val) {
                                    v = val;
                                    changed = true;
                                } else {
                                    self.error = format!("RA-PENG-VALUE · {k}");
                                }
                            }
                        }
                    });
            }

            "range" => {
                let (a, b, step) = (
                    f.shape[1].as_f64().unwrap(),
                    f.shape[2].as_f64().unwrap(),
                    f.shape[3].as_f64().unwrap(),
                );
                let mut n = v.as_f64().unwrap_or((a + b) / 2.);
                let slider_width = (width - 82.).max(55.);
                let response = style::compact_slider(ui, &app.pal, Some(slider_width), |ui| {
                    ui.add(
                        egui::Slider::new(&mut n, a..=b)
                            .step_by(step)
                            .trailing_fill(true),
                    )
                });
                self.dragging |= response.dragged();
                if response.changed() {
                    v = if integer_field(f) {
                        json!(n.round() as i64)
                    } else {
                        json!((n * 10000.).round() / 10000.)
                    };
                    changed = true;
                }
            }
            "path" => {
                let button_text: String = if v.is_null() {
                    app.tr("Escolher", "Choose", "Elegir").into()
                } else {
                    Path::new(v.as_str().unwrap_or_default())
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                };
                let room = (width - if k == "input.key_binds" { 98. } else { 0. }).max(56.);
                if ui
                    .add_sized(
                        [room, 38.],
                        egui::Button::new(egui::RichText::new(button_text).font(style::mono(11.)))
                            .truncate(),
                    )
                    .on_hover_text(shown(&v))
                    .clicked()
                {
                    let d = rfd::FileDialog::new();
                    let path = if k == "game" || k.starts_with("paths.") {
                        d.pick_folder()
                    } else {
                        d.pick_file()
                    };
                    if let Some(path) = path {
                        v = json!(path);
                        changed = true;
                    }
                }
                if k == "input.key_binds"
                    && ui
                        .small_button(app.tr("Remapear", "Remap", "Reasignar"))
                        .clicked()
                {
                    if v == "built-in" {
                        self.remap = Some(include_str!("../data/pengvin/key-binds.rdr2.txt").into())
                    } else {
                        match fs::read_to_string(shown(&v)) {
                            Ok(t) => self.remap = Some(t),
                            Err(e) => self.error = e.to_string(),
                        }
                    }
                }
            }
            _ => {
                let mut text = shown(&v);
                if k == "display.monitor" {
                    ui.menu_button("▾", |ui| {
                        if ui.button(label(l, "Automatic")).clicked() {
                            self.m.remove(k);
                            self.dirty = true;
                            ui.close_menu();
                        }
                        for n in &self.monitors {
                            if ui.button(n).clicked() {
                                v = json!(n);
                                changed = true;
                                ui.close_menu();
                            }
                        }
                    });
                }
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut text)
                            .desired_width(width - if k == "display.monitor" { 45. } else { 10. })
                            .hint_text(label(l, "Automatic")),
                    )
                    .changed()
                {
                    v = if f.value.is_number()
                        || f.value.is_array()
                        || matches!(k, "display.hdr_peak" | "display.hdr_ui_white")
                        || k.starts_with("dev.")
                    {
                        serde_json::from_str(&text).unwrap_or(json!(text))
                    } else {
                        json!(text)
                    };
                    changed = true;
                }
            }
        }
        if changed {
            self.change(k, v)
        }
    }
    fn row(&mut self, app: &RunnerAutoApp, ui: &mut egui::Ui, f: &Field) {
        let k = &f.key;
        let l = app.locale;
        let own = self.m.contains_key(k);
        let invalid = own && !check(f, &self.m[k]);
        let inherited = f.shape[0] == "range" && self.v(k).is_null();
        let help = match k.as_str() {
            "game" => app.tr(
                "Local onde os arquivos do jogo estão instalados.",
                "Location of the installed game files.",
                "Ubicación de los archivos del juego.",
            ),
            "audio.mute" => app.tr(
                "Inicia o jogo sem som.",
                "Start the game muted.",
                "Inicia el juego sin sonido.",
            ),
            "audio.speakers" => app.tr(
                "Configuração da saída de áudio.",
                "Audio output configuration.",
                "Configuración de la salida de audio.",
            ),
            "title.skip_bink" => app.tr(
                "Define quais vídeos são pulados ao iniciar.",
                "Choose which videos to skip on startup.",
                "Elige qué vídeos omitir al iniciar.",
            ),
            "title.first_person" => app.tr(
                "Habilita a câmera em primeira pessoa.",
                "Enable the first-person camera.",
                "Activa la cámara en primera persona.",
            ),
            "run.precompile" => app.tr(
                "Escolhe quais shaders preparar antes de jogar.",
                "Choose which shaders to prepare before playing.",
                "Elige qué shaders preparar antes de jugar.",
            ),
            "graphics.preset" => app.tr(
                "Define a base gráfica do PengVIn.",
                "Choose the base PengVIn graphics profile.",
                "Elige el perfil gráfico base de PengVIn.",
            ),
            _ => "",
        };
        ui.push_id(k, |ui| {
            inspector::card(&app.pal, own).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if k=="game" {
                    ui.label(RichText::new(f.name(l)).font(style::sans_medium(15.)).color(app.pal.success));
                    ui.label(RichText::new(help).font(style::sans(12.)).color(app.pal.text_secondary));
                    ui.add_space(6.);
                    let path=self.v("game");
                    let text=if path.is_null(){app.tr("Escolher","Choose","Elegir").to_owned()}else{shown(&path)};
                    let available=ui.available_width();
                    let button=egui::Button::new(RichText::new(text.clone()).font(style::mono(12.)))
                        .min_size(egui::vec2(available,44.)).wrap();
                    if ui.add(button).on_hover_text(text).clicked() {
                        if let Some(dir)=pick_game_folder_dialog(&app.tr_source("Select the game folder"),path.as_str().map(Path::new)){
                            if dir.join("game_scarlett_master.exe").is_file(){
                                self.change(k,json!(dir));
                            }else{
                                self.error=format!("RA-GAME-003 · {}",app.tr_source("Select the game root folder containing game_scarlett_master.exe."));
                            }
                        }
                    }
                    return;
                }
                inspector::row(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(f.name(l))
                                .font(style::sans_medium(15.))
                                .color(app.pal.success),
                        );
                        if f.name(l) != k {
                            ui.label(
                                RichText::new(k)
                                    .font(style::mono(11.))
                                    .color(app.pal.text_disabled),
                            );
                        }
                        if inherited {
                            ui.small(label(l, "Title default"));
                        }
                        if !help.is_empty() {
                            ui.label(
                                RichText::new(help)
                                    .font(style::sans(12.))
                                    .color(app.pal.text_secondary),
                            );
                        }
                        if invalid {
                            ui.colored_label(
                                app.pal.warning,
                                app.tr("Valor inválido", "Invalid value", "Valor no válido"),
                            );
                        }
                    },
                    |ui| {
                        if own
                            && style::icon_button_sized(ui,&app.pal,Icon::Undo,app.tr(
                                    "Herdar do PengVIn",
                                    "Inherit from PengVIn",
                                    "Heredar de PengVIn",
                                ),true,25.)
                                .clicked()
                        {
                            if k == "graphics.preset" {
                                self.m.retain(|key, _| !key.starts_with("graphics."));
                            } else {
                                self.m.remove(k);
                            }
                            self.dirty = true;
                        }
                        ui.add_enabled_ui(self.enabled(k), |ui| self.control(app, ui, f));
                    },
                );
            });
        });
        ui.add_space(6.);
    }
    fn body(&mut self, app: &RunnerAutoApp, ui: &mut egui::Ui) -> Result<()> {
        let l = app.locale;
        if self.tab == 0 && self.query.is_empty() {
            ui.label(
                RichText::new(label(l, "Import and export"))
                    .font(style::sans_medium(21.))
                    .color(app.pal.text_display),
            );
            ui.add_space(4.);
            ui.label(RichText::new(app.tr("Escolha as opções para transferir. Pastas, monitor e diagnósticos ficam neste computador.","Choose settings to transfer. Folders, monitor and diagnostics stay on this computer.","Elige los ajustes que quieres transferir. Las carpetas, el monitor y los diagnósticos se quedan en este equipo.")).font(style::sans(13.)).color(app.pal.text_secondary));
            self.picker(app, ui);
            return Ok(());
        }
        let query = self.query.trim().to_lowercase();
        let mut last = String::new();
        for f in fields() {
            if f.tab == "Developer" && !self.dev {
                continue;
            }
            if query.is_empty() {
                if f.tab != TABS[self.tab] || f.adv && self.v("display.advanced_graphics") != true {
                    continue;
                }
            } else {
                let terms = format!(
                    "{} {} {} {} {}",
                    f.name(l),
                    f.title,
                    f.key,
                    label(l, &f.section),
                    label(l, &f.tab)
                )
                .to_lowercase();
                if !query.split_whitespace().all(|w| terms.contains(w)) {
                    continue;
                }
            }
            if last != f.section {
                ui.add_space(12.);
                ui.label(
                    RichText::new(label(l, &f.section))
                        .size(17.)
                        .strong()
                        .color(app.pal.text_display),
                );
                ui.add_space(6.);
                last = f.section.clone();
            }
            self.row(app, ui, f);
        }
        if last.is_empty() {
            ui.label(app.tr("Nenhum resultado", "No results", "Sin resultados"));
        }
        Ok(())
    }
}
impl RunnerAutoApp {
    pub(crate) fn pengvin_settings(&mut self, ui: &mut egui::Ui) {
        let id = egui::Id::new("pengvin-settings-draft");
        let mut p = ui
            .data_mut(|d| d.remove_temp::<Panel>(id))
            .unwrap_or_else(|| Panel::load(self));
        let idle = !self.working && !self.game_workload_active();
        let mut close = false;
        let before = p.save_failed.then(|| p.m.clone());
        p.dragging = false;
        ui.horizontal_wrapped(|ui| {
            if style::icon_button(
                ui,
                &self.pal,
                Icon::Back,
                self.tr("Voltar", "Back", "Volver"),
                true,
            )
            .clicked()
            {
                close = true;
            }
            ui.label(
                RichText::new("PengVIn")
                    .font(style::sans_medium(24.))
                    .color(self.pal.text_display),
            );
            ui.label(style::caps_accent(
                &self.pal,
                self.tr("Editor de presets", "Preset editor", "Editor de preajustes"),
            ));
        });
        if !p.error.is_empty() {
            ui.colored_label(self.pal.warning, &p.error);
        }
        ui.separator();
        ui.add_space(10.);
        let narrow = ui.available_width() < 750.;
        ui.add_enabled_ui(idle, |ui| {
            let mut content = inspector::columns(ui, &self.pal, "pengvin", |ui| {
                inspector::search(ui, &self.pal, "peng-search", &mut p.query, self.locale);
                ui.add_space(10.);
                let title = label(self.locale, TABS[p.tab]);
                let mut nav = |ui: &mut egui::Ui| {
                    for (i, name) in TABS.iter().enumerate() {
                        if i == 1 || i == 9 {
                            ui.separator();
                        }
                        if i == 9 {
                            ui.horizontal(|ui| {
                                if style::toggle_success(ui, &self.pal, &mut p.dev).changed() {
                                    p.tab = if p.dev { 9 } else { 1 };
                                    p.query.clear();
                                }
                                ui.label(
                                    RichText::new(label(self.locale, name)).font(style::sans(12.)),
                                );
                            });
                            if !p.dev {
                                continue;
                            }
                        }
                        let name = if i == 9 {
                            self.tr("Diagnóstico", "Diagnostics", "Diagnóstico")
                        } else {
                            label(self.locale, name)
                        };
                        if inspector::category(
                            ui,
                            &self.pal,
                            name,
                            None,
                            i == p.tab && p.query.is_empty(),
                        )
                        .clicked()
                        {
                            p.tab = i;
                            p.query.clear();
                            if narrow {
                                ui.close_menu();
                            }
                        }
                    }
                };
                if narrow {
                    egui::ComboBox::from_id_salt("peng-category")
                        .width(ui.available_width())
                        .selected_text(title)
                        .show_ui(ui, |ui| nav(ui));
                } else {
                    nav(ui);
                }
            });
            content.spacing_mut().item_spacing.y = 5.;
            if let Err(e) = p.body(self, &mut content) {
                p.error = e.to_string();
            }
            ui.advance_cursor_after_rect(content.min_rect());
        });
        if let Some(text) = &mut p.remap {
            let mut done = false;
            let mut out = None;
            egui::Window::new(self.tr("Remapear teclas", "Remap keys", "Reasignar teclas"))
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(310.)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(text)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(580.),
                            );
                        });
                    ui.horizontal(|ui| {
                        if ui
                            .button(self.tr("Salvar cópia", "Save copy", "Guardar copia"))
                            .clicked()
                        {
                            if let Some(file) = rfd::FileDialog::new()
                                .set_file_name("PengVIn-keys.txt")
                                .save_file()
                            {
                                match write_new(&file, text.as_bytes()) {
                                    Ok(()) => {
                                        out = Some(file);
                                        done = true
                                    }
                                    Err(e) => p.error = e.to_string(),
                                }
                            }
                        }
                        if ui
                            .button(self.tr("Cancelar", "Cancel", "Cancelar"))
                            .clicked()
                        {
                            done = true;
                        }
                    });
                });
            if done {
                p.remap = None;
            }
            if let Some(file) = out {
                p.change("input.key_binds", json!(file));
            }
        }
        if before.is_some_and(|old| old != p.m) {
            p.save_failed = false;
        }
        if p.dirty && idle && (close || (!p.dragging && !p.save_failed)) {
            if let Err(e) = p.save(self) {
                p.error = e.to_string();
                p.save_failed = true;
                close = false;
                ui.ctx().request_repaint();
            }
        }
        if close {
            self.screen = self.external_settings_return_screen;
        } else {
            ui.data_mut(|d| d.insert_temp(id, p));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_and_cli() -> Result<()> {
        assert_eq!(fields().len(), 239);
        let mut seen = HashSet::new();
        for f in fields() {
            assert!(seen.insert(&f.key));
            assert!(TABS.contains(&f.tab.as_str()));
            if f.tab != "Developer" {
                assert!(!f.pt.is_empty() && !f.es.is_empty());
            }
            if let Some(options) = f.shape[1].as_array() {
                for opt in options {
                    assert!(check(f, &opt[0]), "{} {}", f.key, opt[0]);
                }
            }
        }
        for g in pengvin::bases() {
            let mut s = Settings::default();
            from_home(&mut s, json!({"graphics":g}));
            let m = values(&s);
            assert_eq!(m.len(), 69);
            let mut cmd = Command::new("pengvin");
            apply(&mut cmd, &s, true, false)?;
            assert_eq!(cmd.get_args().len(), 138);
            for t in [false, true] {
                assert_eq!(decode(&encode(&m, t)?, t)?, m);
            }
        }
        Ok(())
    }
    #[test]
    fn transfer_keeps_local_paths() -> Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(
            dir.path().join("config.toml"),
            "[display]\nfullscreen=false\n[profile.test.display]\nfullscreen=true\n",
        )?;
        fs::write(
            dir.path().join("gui.json"),
            r#"{"profile":"test","unknown":17}"#,
        )?;
        let mut m = read_native(dir.path())?;
        assert_eq!(m["display.fullscreen"], true);
        m.insert("paths.saves".into(), json!("/mnt/private"));
        m.insert("input.buttons.a".into(), json!("b"));
        for t in [false, true] {
            let new = decode(&encode(&m, t)?, t)?;
            assert!(!new.contains_key("paths.saves"));
            assert_eq!(new["input.buttons.a"], "b");
        }
        assert!(decode(b"settings='pengvin'\n[paths]\nsaves='/tmp/bad'", true).is_err());
        assert!(decode(b"settings='pengvin'\n[display]\nminimap_zoom=20", true).is_err());
        Ok(())
    }
    #[test]
    fn autosave_reopen() -> Result<()> {
        // Isolate the cached config path and all writes in a fresh process.
        let Some(home) = std::env::var_os("RA_TEST_EDITOR_HOME") else {
            let tmp = tempfile::tempdir()?;
            let status = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "pengvin_panel::tests::autosave_reopen",
                    "--nocapture",
                ])
                .env("RA_TEST_EDITOR_HOME", tmp.path())
                .env("HOME", tmp.path())
                .env("XDG_CONFIG_HOME", tmp.path().join(".config"))
                .env("XDG_DATA_HOME", tmp.path().join(".local/share"))
                .status()?;
            assert!(status.success());
            return Ok(());
        };
        let root = PathBuf::from(home);
        let file = config_file().unwrap();
        assert!(file.starts_with(&root));
        let game = root.join("Jogos instalados/PengVIn/game");
        fs::create_dir_all(&game)?;
        fs::write(game.join("game_scarlett_master.exe"), [])?;
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: root,
                ..Default::default()
            },
            false,
        );
        let id = egui::Id::new("pengvin-settings-draft");
        for (tab, key, value) in [
            (1, "game", json!(game)),
            (6, "run.keep_free", json!("50G")),
            (4, "input.mouse_sensitivity", json!(1.75)),
        ] {
            let mut panel = ctx
                .data_mut(|d| d.remove_temp::<Panel>(id))
                .unwrap_or_else(|| Panel::load(&app));
            panel.tab = tab;
            panel.change(key, value);
            ctx.data_mut(|d| d.insert_temp(id, panel));
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.pengvin_settings(ui));
            });
            assert!(file.is_file());
        }
        let saved: UserConfig = serde_json::from_slice(&fs::read(file)?)?;
        let reopened = RunnerAutoApp::new_with_config(&egui::Context::default(), saved, false);
        let p = Panel::load(&reopened);
        assert_eq!(p.v("game"), json!(game));
        assert_eq!(p.v("run.keep_free"), json!("50G"));
        assert_eq!(p.v("input.mouse_sensitivity"), json!(1.75));
        Ok(())
    }
    #[test]
    fn all_screens() {
        let root = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_config(
            &ctx,
            UserConfig {
                install_root: root.path().into(),
                ..Default::default()
            },
            false,
        );
        for l in [UiLocale::PtBr, UiLocale::En, UiLocale::Es] {
            app.locale = l;
            for i in 0..TABS.len() {
                let mut p = Panel {
                    tab: i,
                    dev: true,
                    ..Default::default()
                };
                p.m.insert("display.advanced_graphics".into(), json!(true));
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("pengvin-settings-draft"), p));
                for width in [
                    320., 360., 390., 480., 600., 768., 820., 1024., 1152., 1280., 1440., 1920.,
                ] {
                    let _ = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 640.),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let max = ui.available_width();
                                app.pengvin_settings(ui);
                                assert!(
                                    ui.min_rect().width() <= max + 2.,
                                    "tab {i} at {width} used {} of {max}",
                                    ui.min_rect().width()
                                );
                            });
                        },
                    );
                }
            }
        }
    }
}
#[cfg(test)]
#[test]
fn stored_overrides_match_cli_and_survive_restart() -> Result<()> {
    let mut p = Panel::default();
    p.change("graphics.preset", json!("series_x"));
    p.change("display.upscaler", json!("fsr4"));
    p.change("display.frame_generation", json!("fsr"));
    p.change("display.frame_generation_frames", json!(3));
    p.change("display.fullscreen", json!(true));
    p.change("display.frame_interval", json!(10.0));
    p.change("display.hdr", json!(true));
    p.change("display.hdr_peak", json!(1000));
    p.change("display.hud", json!(false));
    p.change("input.mouse_sensitivity", json!(0.75));
    p.change("input.buttons.a", json!("b"));
    p.change("title.console", json!("series-x"));
    p.change("paths.deps", json!("/tmp/peng test/deps"));
    assert!(p.enabled("display.fsr4_model"));
    assert!(!p.enabled("display.dlss_preset"));
    let state = Settings {
        initialized: true,
        overrides: p.m.clone(),
        ..Default::default()
    };
    let loaded: Settings = serde_json::from_slice(&serde_json::to_vec(&state)?)?;
    let mut cmd = Command::new("pengvin");
    apply(&mut cmd, &loaded, true, false)?;
    let pairs = cmd.get_args().skip(1).step_by(2).collect::<Vec<_>>();
    assert!(pairs.contains(&std::ffi::OsStr::new("display.fullscreen=true")));
    assert_eq!(pairs.len(), p.m.len());
    if let Some(tool) = std::env::var_os("RUNNERAUTO_PENGVIN_SCHEMA_TEST") {
        let output = Command::new(tool).arg("dump-ra").args(pairs).output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let rows: Vec<Value> = serde_json::from_slice(&output.stdout)?;
        for (k, v) in &p.m {
            let item = rows.iter().find(|x| x["key"] == *k).unwrap();
            assert!(
                item["value"] == *v
                    || item["value"]
                        .as_f64()
                        .zip(v.as_f64())
                        .is_some_and(|(x, y)| (x - y).abs() < 0.0001),
                "{} {:?} {:?}",
                k,
                v,
                item["value"]
            );
        }
    }
    Ok(())
}

/// Native PengVIn presets plus the RunnerAuto ones, expressed as PengVIn overrides.
pub(crate) const PRESETS: [&str; 11] = [
    "series_s",
    "series_x",
    "ps5",
    "ps5_pro",
    "runner_fps",
    "runner_quality",
    "default",
    "original",
    "normal",
    "quality",
    "native",
];

fn managed(key: &str) -> bool {
    key.starts_with("graphics.")
        || matches!(
            key,
            "display.frame_interval"
                | "display.upscaler"
                | "display.upscaler_quality"
                | "display.frame_generation"
                | "display.frame_generation_frames"
        )
}

fn preset_values(id: &str, current: &Map, nvidia: bool) -> Map {
    let mut m = current.clone();
    m.retain(|k, _| !managed(k));
    // (native graphics table, upscaling mode, 60 FPS cap, RunnerAuto upscaler + FG 2x)
    let (table, mode, sixty, app) = match id {
        "series_s" => (Some(0), None, false, false),
        "series_x" => (Some(1), None, false, false),
        "ps5" => (Some(2), None, false, false),
        "ps5_pro" => (Some(3), None, false, false),
        "runner_fps" => (Some(0), Some("performance"), true, true),
        "runner_quality" => (Some(1), Some("quality"), true, true),
        "original" => (Some(0), None, false, true),
        "normal" => (Some(1), Some("balanced"), false, true),
        "quality" => (Some(2), Some("quality"), false, true),
        "native" => (None, Some("native"), false, true),
        _ => (None, None, false, true),
    };
    if let Some(i) = table {
        flatten("graphics", &pengvin::bases()[i], &mut m);
    }
    if sixty {
        m.insert("display.frame_interval".into(), json!(16.666667));
    }
    if app {
        if let Some(mode) = mode {
            m.insert(
                "display.upscaler".into(),
                json!(if nvidia { "dlss" } else { "fsr3" }),
            );
            m.insert("display.upscaler_quality".into(), json!(mode));
        }
        m.insert("display.frame_generation".into(), json!("fsr"));
        m.insert("display.frame_generation_frames".into(), json!(2));
    }
    m
}

/// The stored choice counts only while its values are still in place.
pub(crate) fn selected_preset(s: &Settings, nvidia: bool) -> Option<&'static str> {
    let now = values(s);
    let same = |id: &&str| preset_values(id, &now, nvidia) == now;
    PRESETS
        .into_iter()
        .find(|id| s.preset.as_deref() == Some(*id) && same(id))
        .or_else(|| PRESETS[..4].iter().copied().find(|id| same(id)))
}

/// `None` restores the last manual adjustment.
pub(crate) fn apply_preset(s: &mut Settings, id: Option<&str>, nvidia: bool) {
    let now = values(s);
    let next = match id {
        Some(id) => {
            if selected_preset(s, nvidia).is_none() && !now.is_empty() {
                s.custom = Some(now.clone());
            }
            preset_values(id, &now, nvidia)
        }
        None => match s.custom.clone() {
            Some(custom) => custom,
            None => return,
        },
    };
    // The Home card mirrors graphics and scaling through `payload`.
    let mut shown: Map = next
        .iter()
        .filter(|(k, _)| k.starts_with("graphics.") || k.as_str() == "display.upscaler_quality")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    shown.retain(|k, _| managed(k));
    s.payload = nested(&shown);
    s.overrides = next;
    s.preset = id.map(str::to_owned);
    s.initialized = true;
}

#[test]
fn every_preset_is_valid_and_custom_survives() -> Result<()> {
    for nvidia in [false, true] {
        let mut s = Settings::default();
        s.overrides.insert("display.hud".into(), json!(true));
        s.initialized = true;
        let manual = s.overrides.clone();
        for id in PRESETS {
            apply_preset(&mut s, Some(id), nvidia);
            validate(&s.overrides, false)?;
            assert_eq!(selected_preset(&s, nvidia), Some(id));
            assert_eq!(s.overrides["display.hud"], json!(true));
        }
        apply_preset(&mut s, None, nvidia);
        assert_eq!(s.overrides, manual);
    }
    Ok(())
}

#[test]
fn legacy_fov_overrides_are_native_integers() -> Result<()> {
    let mut s = Settings { initialized: true, ..Default::default() };
    for key in ["display.fov_first_person_foot", "display.fov_first_person_vehicle",
        "display.fov_third_person_foot", "display.fov_third_person_vehicle"] {
        s.overrides.insert(key.into(), json!(96.0));
    }
    s.overrides.insert("display.hud_scale".into(), json!(1.15));
    let s: Settings = serde_json::from_slice(&serde_json::to_vec(&s)?)?;
    let mut cmd = Command::new("pengvin");
    apply(&mut cmd, &s, true, false)?;
    for arg in cmd.get_args().filter_map(|a| a.to_str()).filter(|a| a.starts_with("display.fov_")) {
        assert!(arg.ends_with("=96"), "{arg}");
    }
    assert_eq!(cmd.get_args().filter_map(|a| a.to_str()).filter(|a| a.ends_with("=96")).count(), 4);
    assert!(cmd.get_args().any(|a| a.to_str() == Some("display.hud_scale=1.15")));
    let encoded = encode(&s.overrides, true)?;
    let m = decode(&encoded, true)?;
    assert_eq!(m["display.fov_first_person_foot"], json!(96));
    let mut bad = s;
    bad.overrides.insert("display.fov_first_person_foot".into(), json!(96.5));
    assert!(apply(&mut Command::new("pengvin"), &bad, true, false).is_err());
    Ok(())
}
pub(super) fn library_transfer(app:&mut RunnerAutoApp,ctx:&egui::Context,export:bool)->Result<()>{
 let mut p=Panel::load(app);
 p.transfer(!export,false)?;
 if p.incoming.is_some(){p.tab=0;app.open_pengvin_editor();ctx.data_mut(|d|d.insert_temp(egui::Id::new("pengvin-settings-draft"),p));}
 Ok(())
}

pub(super) fn bundle(app:&RunnerAutoApp)->Result<PortBundleEntry>{
    anyhow::ensure!(app.config.pengvin.linked(),"RA-PENG-LINK");
    let preset=PresetDocument::decode(&encode(&Panel::load(app).exportable(),false)?)?;
    Ok(PortBundleEntry{id:"pengvin".into(),name:"PengVIn".into(),release_version:"0.3.0".into(),gpu:GpuVendor::Amd,configuration_source:ConfigurationSource::RunnerAuto,preset:Some(preset)})
}
pub(super) fn prepared(app:&RunnerAutoApp,entry:&PortBundleEntry)->Result<Settings>{
    anyhow::ensure!(app.config.pengvin.linked() && entry.gpu==GpuVendor::Amd,"RA-PENG-LINK");
    let m=decode(&entry.preset.as_ref().context("RA-PENG-EMPTY")?.encode()?,false)?;
    let mut panel=Panel::load(app);
    for field in fields().iter().filter(|f|portable(f)){panel.m.remove(&field.key);}
    panel.m.extend(m);
    let mut settings=panel.prepared(app)?;
    settings.preset=None;
    settings.custom=Some(settings.overrides.clone());
    Ok(settings)
}
#[test]
fn installed_backup_round_trip(){
    let mut app=RunnerAutoApp::new_with_config(&egui::Context::default(),UserConfig::default(),false);
    app.config.pengvin.executable=Some("/bin/true".into());
    app.config.pengvin.overrides.insert("display.fov_first_person_foot".into(),json!(96));
    app.config.pengvin.initialized=true;
    app.selected_port_keys.insert("native-pengvin".into());
    let bytes=app.build_selected_port_bundle().unwrap().encode().unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("/bin/true"));
    app.config.pengvin.overrides.clear();
    let b=PortBundle::decode(&bytes).unwrap();
    assert_eq!(prepared(&app,&b.ports[0]).unwrap().overrides["display.fov_first_person_foot"],json!(96));
}

#[cfg(target_os="linux")]
pub(crate) fn benchmark_values(s:&Settings)->BTreeMap<String,Value>{
    let mut map=cfg_dir().and_then(|d|read_native(&d)).unwrap_or_default();
    map.extend(values(s));
    map
}
