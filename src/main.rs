#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{bail, Context, Result};
use chrono::Local;
use directories::ProjectDirs;
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, Pos2, RichText, Rounding, Stroke};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{atomic::Ordering, mpsc::{self, Receiver, Sender}};
use std::thread;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use walkdir::WalkDir;
use zip::ZipArchive;

mod connectivity;
mod game_settings;
mod gpu_caps;
mod home_panels;
mod home_carousel;
mod inspector;
pub(crate) mod ini;
#[allow(dead_code)]
mod benchmarks;
#[allow(dead_code)]
mod style;
mod backup;
mod session_backup;
mod sdk_cache;
mod removal;
mod recovery;
mod engine_replace;

mod library_actions;
mod library_view;
mod game_locator;
mod install_details;
mod operation;
use operation::Operation;
mod save_monitor;
mod monitor;
mod pengvin;
#[cfg(target_os="linux")] mod pengvin_panel;
#[cfg(target_os="linux")] mod wine_console;
#[cfg(target_os="linux")]
mod linux_hardware;
#[cfg(target_os="linux")]
mod pengvin_install;
#[cfg(target_os="linux")] mod pengvin_runtime;
#[cfg(target_os="linux")] mod proton;
const PROTON_PORTS: [HomeProjectCard;7]=[HomeProjectCard::Clancy,HomeProjectCard::Vodka,HomeProjectCard::MiniXs,HomeProjectCard::SherexAmd,HomeProjectCard::ProjectKovak,HomeProjectCard::LarpMoreBetter,HomeProjectCard::VictoryBogdy];
mod rollback;
mod storage_layout;
mod storage_page;
mod project_usage;
mod app_update;
mod setup_wizard;
mod preset_reset;
mod quick_guide;
mod update_storage;
mod notifications;
mod larp_zero;
pub(crate) mod ops;
mod quick_settings;
mod settings_page;
mod i18n;
mod sherex_profile;
mod preset_exchange;
mod project_filter;
mod project_registry;
mod port_manager;
mod performance_profiles;
mod smart_game_mode;
mod edge_docking;
mod port_bundle;
mod integrations;
mod vodka_catalog;
mod rdna_preset;
#[cfg(any(windows,test))]
mod rdna;
use runnerauto::jaxe_catalog;
use runnerauto::minixs_catalog;
use runnerauto::native_catalog;
mod external_quick;
mod dependency_repair;
mod xess;
use runnerauto::kovak_catalog;
mod new_ports;
mod direct_ports;
use runnerauto::shadder_catalog;
use runnerauto::sherex_catalog;
use connectivity::{ConnectionMonitor, NetState};
use style::{BtnKind, Icon, Palette, ThemeMode};
use notifications::{NotificationKind, NotificationLedger};
use ops::XboxMode;
use settings_page::SettingsEditor;
pub(crate) use i18n::UiLocale;
use preset_exchange::PresetDocument;
use port_bundle::{ConfigurationSource, PortBundle, PortBundleEntry};

const GITHUB_API: &str = "https://api.github.com/repos";
const RUNNERAUTO_REPOSITORY_URL: &str = "https://github.com/Kayber2/RunnerAuto";
const RUNNERAUTO_LICENSE_URL: &str = "https://github.com/Kayber2/RunnerAuto/blob/main/LICENSE.md";
const USER_AGENT: &str = concat!("RunnerAuto/", env!("CARGO_PKG_VERSION"), " (+https://github.com/Kayber2/RunnerAuto)");
/// Página pública de apoio do projeto. O botão e o atalho no cabeçalho abrem esta URL.
const KOFI_URL: Option<&str> = Some("https://ko-fi.com/runnerauto");

/// Aceita somente um identificador simples ou URL HTTPS do domínio oficial Ko-fi.
fn configured_kofi_url() -> Option<String> {
    let configured = KOFI_URL?.trim();
    let account = if let Some(path) = configured.strip_prefix("https://ko-fi.com/") {
        path.trim_end_matches('/')
    } else {
        configured
    };
    if account.is_empty() || !account.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')) {
        return None;
    }
    Some(format!("https://ko-fi.com/{}", account))
}
const SAVE_PROFILE: &str = "7952987A";
/// Incrementado quando a lógica dos perfis muda; força atualização única de instalações antigas.
const MAX_ARCHIVE_BYTES: u64 = 30 * 1024 * 1024 * 1024;
/// Reescaneia o uso de disco (percorre as pastas dos projetos) no máximo a cada 10 minutos.
/// Instalar, atualizar, desinstalar ou limpar cache marcam o scan como pendente na hora.
const DISK_RESCAN_AFTER: Duration = Duration::from_secs(600);
/// Varredura completa só é necessária ocasionalmente; PID conhecido usa verificação leve.
const PROCESS_SCAN_IDLE_AFTER: Duration = Duration::from_secs(30);
const PROCESS_SCAN_LAUNCH_AFTER: Duration = Duration::from_secs(1);
const PROCESS_SCAN_LAUNCHER_AFTER: Duration = Duration::from_secs(10);
const PROCESS_LIVENESS_AFTER: Duration = Duration::from_secs(5);
const PIPELINE_LOG_SCAN_AFTER: Duration = Duration::from_secs(60);
const SAVES_RESCAN_AFTER: Duration = Duration::from_secs(60);

/// Pastas onde o executável do jogo pode estar: a pasta do jogo e a pasta do projeto
/// (o `larp.exe` fica em `<projeto>\bin`, fora da pasta `game`).
fn game_scan_dirs_for(item: &Installation) -> Vec<PathBuf> {
    let mut dirs = Vec::with_capacity(2);
    if let Some(dir) = item.game_dir.clone() { dirs.push(dir); }
    if item.path.is_dir() { dirs.push(item.path.clone()); }
    dirs
}

/// Presentation only. Keep the original path for filesystem calls.
fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        if rest.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case(r"UNC\")) {
            return format!(r"\\{}", &rest[4..]);
        }
        if rest.as_bytes().get(1..3) == Some(b":\\") && rest.as_bytes()[0].is_ascii_alphabetic() {
            return rest.to_owned();
        }
    }
    text.into_owned()
}

#[test]
fn readable_windows_paths_keep_drive_and_network_roots() {
    for (path,expected) in [
        (r"\\?\C:\Games\RunnerAuto\data\AMD\JAXE\v2026.12.18.1\7952987A",r"C:\Games\RunnerAuto\data\AMD\JAXE\v2026.12.18.1\7952987A"),
        (r"\\?\UNC\server\share\JAXE", r"\\server\share\JAXE"),
        (r"D:\Games",r"D:\Games"), ("/home/user", "/home/user"),
        (r"\\?\Volume{abc}\", r"\\?\Volume{abc}\")
    ] { assert_eq!(display_path(Path::new(path)),expected); }
}

/// Abre o seletor de pasta começando exatamente no diretório previamente configurado.
/// Se a pasta salva tiver sido removida, mantém o comportamento padrão do Explorer.
fn pick_game_folder_dialog(title: &str, preferred_directory: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(directory) = preferred_directory.filter(|path| path.is_dir()) {
        dialog = dialog.set_directory(directory);
    }
    dialog.pick_folder()
}

fn safe_ini_identifier(value: &str, allow_empty: bool) -> bool {
    (allow_empty || !value.trim().is_empty())
        && value.len() <= 128
        && !value.chars().any(|ch| ch.is_control() || matches!(ch, '[' | ']' | '=' | ';' | '#'))
}

fn external_engine_scan_dirs_for(record: &ExternalEngineInstallation) -> Vec<PathBuf> {
    let mut dirs = vec![record.path.clone()];
    if let Some(dir) = record.game_dir.as_ref() { dirs.push(dir.clone()); }
    if let Some(parent) = record.executable.parent() { dirs.push(parent.to_path_buf()); }
    if let Some(executable) = record.game_executable.as_ref() {
        if let Some(parent) = executable.parent() { dirs.push(parent.to_path_buf()); }
    }
    dirs.retain(|path| path.is_dir());
    dirs.sort();
    dirs.dedup();
    dirs
}

/// Calcula a frequência de segurança da interface quando ela está oculta na bandeja.
fn hidden_repaint_delay(work_pending: bool, launch_watch_active: bool) -> Duration {
    if launch_watch_active {
        Duration::from_secs(2)
    } else if work_pending {
        Duration::from_secs(5)
    } else {
        Duration::from_secs(60)
    }
}

/// The native window can be minimized while egui still reports an old or absent
/// viewport flag. Use Win32 as the authoritative source when available. On
/// other platforms, retain egui's normal behavior. Never classify a clipped
/// docking window as minimized merely because it is not visible.
fn launcher_window_minimized(ctx: &egui::Context) -> bool {
    let reported = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
    #[cfg(target_os = "windows")]
    if let Some(iconic) = edge_docking::native_minimized() {
        return iconic;
    }
    reported
}

/// Sincroniza a barra de título nativa do Windows com a cor do fade do tema atual.
/// Tema escuro: #000000 com texto claro. Tema claro: branco com texto escuro.
/// A aplicação é refeita quando o usuário troca de tema e repetida periodicamente caso
/// o HWND ainda não esteja disponível ou o Windows recuse a primeira tentativa.
#[cfg(target_os = "windows")]
fn apply_native_titlebar_overlay_color(dark: bool) {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // 0 = ainda não aplicado, 1 = escuro, 2 = claro.
    static APPLIED_THEME: AtomicUsize = AtomicUsize::new(0);
    static REQUESTED_THEME: AtomicUsize = AtomicUsize::new(0);
    static RETRY_COUNTER: AtomicUsize = AtomicUsize::new(0);

    let requested_theme = if dark { 1 } else { 2 };
    if APPLIED_THEME.load(Ordering::Acquire) == requested_theme {
        return;
    }
    // Uma troca de tema sempre tenta imediatamente. Se falhar, tenta novamente a cada 120 frames.
    if REQUESTED_THEME.swap(requested_theme, Ordering::AcqRel) != requested_theme {
        RETRY_COUNTER.store(0, Ordering::Release);
    }
    if RETRY_COUNTER.fetch_add(1, Ordering::Relaxed) % 120 != 0 {
        return;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut c_void;
        fn SetWindowPos(
            hwnd: *mut c_void,
            insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            value_size: u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    }

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttributeData {
        attribute: u32,
        data: *mut c_void,
        data_size: usize,
    }

    type SetWindowCompositionAttributeFn = unsafe extern "system" fn(
        hwnd: *mut c_void,
        data: *mut WindowCompositionAttributeData,
    ) -> i32;

    let window_title: Vec<u16> = "RunnerAuto"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), window_title.as_ptr());
        if hwnd.is_null() {
            return;
        }

        let caption_rgb = fade_rgb(dark);
        let [red, green, blue] = caption_rgb;
        // COLORREF usa 0x00BBGGRR (não a notação visual #RRGGBB).
        let caption_color = red as u32 | ((green as u32) << 8) | ((blue as u32) << 16);
        let caption_text_color = if dark { 0x00E8_E8_E8_u32 } else { 0x001A_1A_1A_u32 };
        let value_size = std::mem::size_of::<u32>() as u32;

        // DWMWA_USE_IMMERSIVE_DARK_MODE (20; 19 em builds antigas).
        let dark_mode = if dark { 1_i32 } else { 0_i32 };
        let dark_mode_applied = DwmSetWindowAttribute(
            hwnd,
            20,
            &dark_mode as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        ) >= 0;
        if !dark_mode_applied {
            let _ = DwmSetWindowAttribute(
                hwnd,
                19,
                &dark_mode as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }

        // Windows 11: legenda e texto recebem as cores exatas do fade atual.
        let dwm_caption_applied = DwmSetWindowAttribute(
            hwnd,
            35, // DWMWA_CAPTION_COLOR
            &caption_color as *const u32 as *const c_void,
            value_size,
        ) >= 0;
        // DWMWA_BORDER_COLOR: sem contorno claro em volta da janela.
        let _ = DwmSetWindowAttribute(hwnd, 34, &caption_color as *const u32 as *const c_void, value_size);
        if dwm_caption_applied {
            let _ = DwmSetWindowAttribute(
                hwnd,
                36, // DWMWA_TEXT_COLOR
                &caption_text_color as *const u32 as *const c_void,
                value_size,
            );
        }

        // Fallback para versões do Windows sem DWMWA_CAPTION_COLOR.
        let accent_applied = if dwm_caption_applied {
            false
        } else {
            let user32_name: Vec<u16> = "user32.dll"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let user32 = GetModuleHandleW(user32_name.as_ptr());
            if user32.is_null() {
                false
            } else {
                let procedure = GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr());
                if procedure.is_null() {
                    false
                } else {
                    let set_composition_attribute: SetWindowCompositionAttributeFn =
                        std::mem::transmute(procedure);
                    let mut policy = AccentPolicy {
                        accent_state: 1, // ACCENT_ENABLE_GRADIENT: preenchimento sólido.
                        accent_flags: 2,
                        // Accent Policy usa AABBGGRR: opacidade total + cor do fade.
                        gradient_color: red as u32
                            | ((green as u32) << 8)
                            | ((blue as u32) << 16)
                            | (0xFF_u32 << 24),
                        animation_id: 0,
                    };
                    let mut data = WindowCompositionAttributeData {
                        attribute: 19, // WCA_ACCENT_POLICY.
                        data: &mut policy as *mut AccentPolicy as *mut c_void,
                        data_size: std::mem::size_of::<AccentPolicy>(),
                    };
                    set_composition_attribute(hwnd, &mut data) != 0
                }
            }
        };

        if dwm_caption_applied || accent_applied {
            const SWP_NOSIZE: u32 = 0x0001;
            const SWP_NOMOVE: u32 = 0x0002;
            const SWP_NOZORDER: u32 = 0x0004;
            const SWP_NOACTIVATE: u32 = 0x0010;
            const SWP_FRAMECHANGED: u32 = 0x0020;
            let _ = SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            APPLIED_THEME.store(requested_theme, Ordering::Release);
        }
    }
}

/// Reduz o consumo do RunnerAuto enquanto o jogo está ativo ou a janela está na bandeja.
/// Atua somente no próprio processo: não altera prioridade, afinidade ou qualidade do jogo.
/// EcoQoS pede ao Windows que favoreça eficiência energética quando o app está em segundo plano.
fn set_runnerauto_background_mode(enabled: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::ffi::c_void;
        type Handle = *mut c_void;
        #[repr(C)]
        struct ProcessPowerThrottlingState {
            version: u32,
            control_mask: u32,
            state_mask: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> Handle;
            fn SetPriorityClass(process: Handle, priority_class: u32) -> i32;
            fn SetProcessInformation(
                process: Handle,
                process_information_class: i32,
                process_information: *const c_void,
                process_information_size: u32,
            ) -> i32;
        }
        const PROCESS_MODE_BACKGROUND_BEGIN: u32 = 0x0010_0000;
        const PROCESS_MODE_BACKGROUND_END: u32 = 0x0020_0000;
        const PROCESS_POWER_THROTTLING_CLASS: i32 = 4;
        const PROCESS_POWER_THROTTLING_VERSION: u32 = 1;
        const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;

        let process = GetCurrentProcess();
        let mode = if enabled { PROCESS_MODE_BACKGROUND_BEGIN } else { PROCESS_MODE_BACKGROUND_END };
        let _ = SetPriorityClass(process, mode);
        let state = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            state_mask: if enabled { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        // EcoQoS pode não existir em versões antigas do Windows; nesse caso o modo de prioridade
        // em segundo plano acima continua sendo aplicado quando disponível.
        let _ = SetProcessInformation(
            process,
            PROCESS_POWER_THROTTLING_CLASS,
            &state as *const _ as *const c_void,
            std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
        );
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = enabled; }
}

/// Classifica HRESULTs DirectX devolvidos pelo launcher/jogo. O código de saída, sozinho,
/// não informa se a falha começou em shaders, pipelines, driver ou hardware.
fn launch_exit_diagnosis(exit_code: Option<i32>) -> (&'static str, &'static str, &'static str) {
    match exit_code.map(|code| code as u32) {
        Some(0x887A0005) => (
            "RA-GPU-001",
            "DXGI_ERROR_DEVICE_REMOVED",
            "O Direct3D perdeu o dispositivo gráfico (DXGI_ERROR_DEVICE_REMOVED). Isso pode ocorrer após uma redefinição do driver, uma falha do dispositivo ou outro evento que interrompa a GPU. O código não prova, por si só, que a compilação de shaders/pipelines foi a causa.",
        ),
        Some(0x887A0006) => (
            "RA-GPU-001",
            "DXGI_ERROR_DEVICE_HUNG",
            "O dispositivo falhou após comandos gráficos malformados enviados pelo aplicativo (DXGI_ERROR_DEVICE_HUNG). É necessário cruzar os logs do jogo com os eventos do Windows para identificar a origem.",
        ),
        Some(0x887A0007) => (
            "RA-GPU-001",
            "DXGI_ERROR_DEVICE_RESET",
            "O dispositivo Direct3D foi redefinido durante a execução (DXGI_ERROR_DEVICE_RESET). O código não identifica sozinho se a origem foi o jogo, o driver ou a estabilidade do sistema.",
        ),
        Some(0x887A0020) => (
            "RA-GPU-001",
            "DXGI_ERROR_DRIVER_INTERNAL_ERROR",
            "O driver gráfico informou um erro interno (DXGI_ERROR_DRIVER_INTERNAL_ERROR) e o dispositivo foi perdido.",
        ),
        _ => (
            "RA-GAME-007",
            "Falha de execução do launcher",
            "O processo de inicialização terminou com um código de erro que ainda não possui uma classificação específica no RunnerAuto. Consulte os detalhes técnicos e os logs anexados.",
        ),
    }
}

fn formatted_exit_code(exit_code: Option<i32>) -> String {
    exit_code
        .map(|code| format!("{} (0x{:08X})", code, code as u32))
        .unwrap_or_else(|| "indisponível".to_string())
}

/// Procura sinais explícitos no log antes de atribuir a causa de um encerramento.
/// Não interpreta ausência de marcador de pipeline como prova de travamento.
fn game_exit_log_signal(log_text: &str) -> Option<&'static str> {
    if log_text.to_ascii_lowercase().contains("0x887e0003") {
        return Some("Direct3D 12 Agility SDK ausente ou incompatível (0x887E0003). Verifique o log de preparação de runtimes.");
    }
    let lower = log_text.to_ascii_lowercase();
    let markers: [(&str, &str); 24] = [
        ("shader compilation failed", "O log registra falha na compilação de shaders."),
        ("failed to compile shader", "O log registra falha ao compilar um shader."),
        ("falha na compilação de shader", "O log registra falha na compilação de shaders."),
        ("falha ao compilar shader", "O log registra falha ao compilar um shader."),
        ("pipeline compilation failed", "O log registra falha na compilação de pipelines gráficos."),
        ("failed to compile pipeline", "O log registra falha ao compilar um pipeline gráfico."),
        ("failed to create pipeline", "O log registra falha ao criar um pipeline gráfico."),
        ("falha na compilação de pipeline", "O log registra falha na compilação de pipelines gráficos."),
        ("pipeline compilation timeout", "O log registra tempo limite excedido na compilação de pipelines."),
        ("shader compilation timeout", "O log registra tempo limite excedido na compilação de shaders."),
        ("timed out compiling pipeline", "O log registra tempo limite excedido ao compilar pipelines."),
        ("timed out compiling shader", "O log registra tempo limite excedido ao compilar shaders."),
        ("tempo limite na compilação de pipeline", "O log registra tempo limite excedido na compilação de pipelines."),
        ("tempo limite na compilação de shader", "O log registra tempo limite excedido na compilação de shaders."),
        ("vk_error_device_lost", "A API gráfica informou perda do dispositivo (VK_ERROR_DEVICE_LOST)."),
        ("dxgi_error_device_removed", "O Direct3D informou perda do dispositivo gráfico (DXGI_ERROR_DEVICE_REMOVED)."),
        ("dxgi_error_device_hung", "O Direct3D informou que a GPU deixou de responder (DXGI_ERROR_DEVICE_HUNG)."),
        ("dxgi_error_device_reset", "O Direct3D informou que o dispositivo gráfico foi redefinido."),
        ("dispositivo gráfico removido", "O log informa que o dispositivo gráfico foi removido."),
        ("access violation", "O log indica uma violação de acesso à memória."),
        ("unhandled exception", "O log registra uma exceção não tratada."),
        ("out of video memory", "O log indica falta de memória de vídeo (VRAM)."),
        ("memória de vídeo insuficiente", "O log indica falta de memória de vídeo (VRAM)."),
        ("out of memory", "O log indica falta de memória disponível."),
    ];
    markers.iter().find_map(|(needle, explanation)| lower.contains(needle).then_some(*explanation))
        .or_else(|| lower.contains("fatal error").then_some("O log registra um erro fatal."))
}

/// Constrói um motivo somente quando há evidência positiva: código de saída não zero ou
/// marcador explícito de falha no log. Um encerramento normal (código 0) não abre alerta.
fn game_exit_failure_reason(exit_code: Option<i32>, log_text: &str) -> Option<String> {
    if let Some(signal) = game_exit_log_signal(log_text) {
        return Some(signal.to_string());
    }
    let code = exit_code?;
    if code == 0 { return None; }
    let unsigned = code as u32;
    let reason = match unsigned {
        0xC0000005 => "O processo sofreu uma violação de acesso à memória (0xC0000005).",
        0xC000001D => "O processador encontrou uma instrução inválida (0xC000001D).",
        0xC0000409 => "O Windows encerrou o processo por uma falha de segurança de memória (0xC0000409).",
        0xC0000374 => "O Windows detectou corrupção no heap do processo (0xC0000374).",
        0x887A0005 => "O Direct3D perdeu o dispositivo gráfico (DXGI_ERROR_DEVICE_REMOVED).",
        0x887A0006 => "O dispositivo gráfico deixou de responder (DXGI_ERROR_DEVICE_HUNG).",
        0x887A0007 => "O dispositivo gráfico foi redefinido (DXGI_ERROR_DEVICE_RESET).",
        _ => "O Windows informou um código de saída diferente de zero. O código, sozinho, não identifica a causa raiz.",
    };
    Some(format!("{} Código de saída: {} (0x{:08X}).", reason, code, unsigned))
}

const ICON_SIZE: u32 = 128;
static ICON_DARK_RGBA: &[u8] = include_bytes!("../assets/icons/runnerauto-dark-128.rgba");
static ICON_LIGHT_RGBA: &[u8] = include_bytes!("../assets/icons/runnerauto-light-128.rgba");
#[cfg(any(windows, test))]
static ICON_DARK_ICO: &[u8] = include_bytes!("../assets/icons/runnerauto-dark.ico");
#[cfg(any(windows, test))]
static ICON_LIGHT_ICO: &[u8] = include_bytes!("../assets/icons/runnerauto-light.ico");
static APP_ICON_THEME_DARK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// Extrai a imagem de maior resolução de um arquivo .ico (incluindo payload PNG).
/// O Windows recebe o RT_ICON diretamente via CreateIconFromResourceEx.
#[cfg(any(windows, test))]
fn largest_icon_resource(ico: &[u8]) -> Option<&[u8]> {
    if ico.len() < 6 || ico[0] != 0 || ico[1] != 0 || ico[2] != 1 || ico[3] != 0 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let directory_end = 6usize.checked_add(count.checked_mul(16)?)?;
    if count == 0 || directory_end > ico.len() { return None; }

    let mut best: Option<(u64, usize, usize)> = None;
    for index in 0..count {
        let entry = 6 + index * 16;
        let width = if ico[entry] == 0 { 256u64 } else { ico[entry] as u64 };
        let height = if ico[entry + 1] == 0 { 256u64 } else { ico[entry + 1] as u64 };
        let size = u32::from_le_bytes(ico[entry + 8..entry + 12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(ico[entry + 12..entry + 16].try_into().ok()?) as usize;
        let end = offset.checked_add(size)?;
        if size == 0 || offset < directory_end || end > ico.len() { continue; }
        let area = width * height;
        if best.map(|(best_area, _, _)| area > best_area).unwrap_or(true) {
            best = Some((area, offset, size));
        }
    }
    let (_, offset, size) = best?;
    Some(&ico[offset..offset + size])
}

/// Ícone da janela/barra de tarefas: versão escura ou clara conforme o tema do app.
/// Fundos dos cards, na mesma ordem de `HomeProjectCard::ALL`.
/// Para regenerar: `python tools/gerar_fundos_cards.py`.

/// Logo do cabeçalho (RGBA com fundo transparente), uma versão por tema.
static LOGO_DARK_PNG: &[u8] = include_bytes!("../assets/icons/runnerauto-logo-dark.png");
static LOGO_LIGHT_PNG: &[u8] = include_bytes!("../assets/icons/runnerauto-logo-light.png");
static ABOUT_ICON_DARK_PNG: &[u8] = include_bytes!("../assets/icons/runnerauto-dark-512.png");
static ABOUT_ICON_LIGHT_PNG: &[u8] = include_bytes!("../assets/icons/runnerauto-light-512.png");

fn decode_rgba_png(bytes: &[u8]) -> egui::ColorImage {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("PNG da logo embutido inválido");
    let mut buffer = vec![0; reader.output_buffer_size().expect("PNG da logo grande demais")];
    let info = reader.next_frame(&mut buffer).expect("PNG da logo embutido corrompido");
    assert_eq!(info.color_type, png::ColorType::Rgba, "a logo deve ser PNG RGBA");
    egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &buffer[..info.buffer_size()])
}

fn app_icon(dark: bool) -> egui::IconData {
    egui::IconData {
        rgba: if dark { ICON_DARK_RGBA } else { ICON_LIGHT_RGBA }.to_vec(),
        width: ICON_SIZE,
        height: ICON_SIZE,
    }
}

/// Atualiza os dois HICONs da janela nativa do Windows (título e barra de tarefas).
/// ViewportCommand::Icon continua sendo enviado ao eframe; WM_SETICON cobre o cache do HWND.
#[cfg(target_os = "windows")]
fn apply_native_window_icon(dark: bool) {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static APPLIED_THEME: AtomicUsize = AtomicUsize::new(0);
    static CURRENT_ICON_HANDLE: AtomicUsize = AtomicUsize::new(0);
    let requested = if dark { 1 } else { 2 };
    if APPLIED_THEME.load(Ordering::Acquire) == requested { return; }

    type Hwnd = *mut c_void;
    type Hicon = *mut c_void;
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Hwnd;
        fn SendMessageW(hwnd: Hwnd, message: u32, w_param: usize, l_param: isize) -> isize;
        fn CreateIconFromResourceEx(
            resource: *const u8,
            size: u32,
            is_icon: i32,
            version: u32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> Hicon;
        fn DestroyIcon(icon: Hicon) -> i32;
    }

    let title: Vec<u16> = "RunnerAuto".encode_utf16().chain(std::iter::once(0)).collect();
    let ico = if dark { ICON_DARK_ICO } else { ICON_LIGHT_ICO };
    let Some(icon_resource) = largest_icon_resource(ico) else { return; };
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() { return; }
        const LR_DEFAULTSIZE: u32 = 0x0000_0040;
        let icon = CreateIconFromResourceEx(
            icon_resource.as_ptr(),
            icon_resource.len() as u32,
            1,
            0x0003_0000,
            0,
            0,
            LR_DEFAULTSIZE,
        );
        if icon.is_null() { return; }

        const WM_SETICON: u32 = 0x0080;
        const ICON_SMALL: usize = 0;
        const ICON_BIG: usize = 1;
        let _ = SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon as isize);
        let _ = SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon as isize);
        // O novo HICON já foi instalado nos dois tamanhos; libera apenas o criado por esta função.
        let previous_icon = CURRENT_ICON_HANDLE.swap(icon as usize, Ordering::AcqRel) as Hicon;
        if !previous_icon.is_null() && previous_icon != icon {
            let _ = DestroyIcon(previous_icon);
        }
        APPLIED_THEME.store(requested, Ordering::Release);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_native_window_icon(_dark: bool) {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum ProjectKind {
    LarpAmd,
    LarpZero,
    LarpCity,
    LarpNeo,
}

impl ProjectKind {
    fn releases_url(self) -> &'static str { port_manager::port(port_manager::native_card(self)).expect("registered native port").releases_url }

    fn label(self) -> &'static str {
        match self {
            Self::LarpAmd => "Larp AMD",
            Self::LarpZero => "Larp Zer0 AMD",
            Self::LarpCity => "LarpCity",
            Self::LarpNeo => "LarpCity Neo",
        }
    }

    fn repo(self) -> &'static str { port_manager::port(port_manager::native_card(self)).expect("registered native port").repository }

    /// Canal de distribuição: LarpCity (larpcity/larp) é o principal; o Neo (larpcity/larpcity-neo)
    /// é a edição experimental em C++ e só publica pré-releases.
    fn channel(self) -> ProjectChannel {
        match self {
            Self::LarpZero | Self::LarpAmd | Self::LarpCity => ProjectChannel::Principal,
            Self::LarpNeo => ProjectChannel::Experimental,
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::LarpAmd => "LarpAMD",
            Self::LarpZero => "LarpZer0AMD",
            Self::LarpNeo => "LarpCityNeo",
            Self::LarpCity => "LarpCity",
        }
    }
}

/// Cartões do catálogo. LARP usa o instalador integrado; MiniXS/VODKA são pacotes externos;
/// Sherex AMD pode iniciar pelo script oficial sem abrir a interface gráfica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
enum HomeProjectCard {
    PengVIn,
    LarpCity,
    LarpNeo,
    LarpAmd,
    LarpZero,
    MiniXs,
    Vodka,
    VodkaRdna,
    SherexAmd,
    Jaxe,
    RadeonCity,
    Clancy,
    StivenLvdk,
    ProjectKovak,
    Shadder,
    LarpMoreBetter,
    VictoryBogdy,
    #[serde(skip_serializing)]
    LegacyUnsupported,
}

impl<'de> Deserialize<'de> for HomeProjectCard {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "LarpCity" => Self::LarpCity,
            "LarpNeo" => Self::LarpNeo,
            "LarpAmd" => Self::LarpAmd,
            "LarpZero" => Self::LarpZero,
            "MiniXs" => Self::MiniXs,
            "Vodka" => Self::Vodka,
            "VodkaRdna" => Self::VodkaRdna,
            "SherexAmd" => Self::SherexAmd,
            "Jaxe" => Self::Jaxe,
            "RadeonCity" => Self::RadeonCity,
            "StivenLvdk" => Self::StivenLvdk,
            "Clancy" => Self::Clancy,
            "ProjectKovak" => Self::ProjectKovak,
            "Shadder" => Self::Shadder,
            "LarpMoreBetter" => Self::LarpMoreBetter,
            "VictoryBogdy" => Self::VictoryBogdy,
            _ => Self::LegacyUnsupported,
        })
    }
}

impl HomeProjectCard {
    fn releases_url(self) -> &'static str { port_manager::port(self).map(|entry| entry.releases_url).unwrap_or("") }

    /// Origens alternativas verificadas do runtime, não launchers gráficos.
    fn alternative_releases_url(self) -> Option<&'static str> { port_manager::port(self).and_then(|entry| entry.alternative) }

    const ALL: [Self; 16] = [Self::LarpCity, Self::LarpNeo, Self::LarpAmd, Self::LarpZero, Self::MiniXs, Self::Vodka, Self::VodkaRdna, Self::SherexAmd, Self::Jaxe, Self::ProjectKovak, Self::Shadder, Self::RadeonCity, Self::Clancy, Self::StivenLvdk, Self::LarpMoreBetter, Self::VictoryBogdy];

    fn filtered(filter: u8) -> home_carousel::Cards {
        Self::ALL.into_iter().filter(|card| project_gpu_filter_matches(*card, filter)).collect()
    }

    fn memory_filter_id(self) -> &'static str {
        match self {
            Self::LarpCity => "larpcity",
            Self::LarpNeo => "larpcity_neo",
            Self::LarpAmd => "larp_amd",
            Self::LarpZero => "larp_zer0_amd",
            Self::MiniXs => "minixs",
            Self::Vodka => "vodka",
            Self::VodkaRdna => "vodka_rdna",
            Self::SherexAmd => "sherex_amd",
            Self::Jaxe => "jaxe",
            Self::RadeonCity => "radeon_city",
            Self::StivenLvdk => "stivenlvdk",
            Self::Clancy => "clancy",
            Self::ProjectKovak => "project_kovak",
            Self::Shadder => "shadder",
            Self::LarpMoreBetter => "larp_more_better",
            Self::VictoryBogdy => "victory_bogdy",
            Self::PengVIn => "pengvin",
            Self::LegacyUnsupported => "legacy_unsupported",
        }
    }

    fn engine_slug(self) -> Option<&'static str> {
        project_registry::get(self).map(|entry| entry.install_folder)
    }

    fn label(self) -> &'static str {
        match self {
            Self::LarpCity => "LarpCity",
            Self::LarpNeo => "LarpCity Neo",
            Self::LarpAmd => "Larp AMD",
            Self::LarpZero => "Larp Zer0 AMD",
            Self::MiniXs => "MiniXS",
            Self::Vodka => "VODKA",
            Self::VodkaRdna => "VODKA RDNA",
            Self::SherexAmd => "Sherex AMD",
            Self::Jaxe => "JAXE",
            Self::RadeonCity => "Radeon City",
            Self::StivenLvdk => "StivenLVDK",
            Self::Clancy => "Clancy",
            Self::ProjectKovak => "Project-Kovak",
            Self::Shadder => "SHADDER",
            Self::LarpMoreBetter => "Larp More Better",
            Self::VictoryBogdy => "Victory Bogdy",
            Self::PengVIn => "PengVIn",
            Self::LegacyUnsupported => "Unsupported",
        }
    }

    fn badge(self, locale: UiLocale) -> &'static str {
        let (amd, nvidia) = match self {
            Self::PengVIn => return "Linux x86_64",
            Self::LegacyUnsupported => return "",
            Self::LarpAmd => (true,false),
            Self::LarpCity | Self::LarpNeo | Self::LarpZero => (true,true),
            Self::VictoryBogdy => return i18n::tr(locale,"SOMENTE AMD","AMD ONLY","SOLO AMD"),
            Self::LarpMoreBetter => return "AMD · NVIDIA · INTEL",
            _ => (project_registry::supports_gpu(self,GpuVendor::Amd),project_registry::supports_gpu(self,GpuVendor::Nvidia)),
        };
        match (amd,nvidia) {
            (true,true) => "AMD - NVIDIA",
            (true,false) => i18n::tr(locale,"SOMENTE AMD","AMD ONLY","SOLO AMD"),
            (false,true) => i18n::tr(locale,"SOMENTE NVIDIA","NVIDIA ONLY","SOLO NVIDIA"),
            _ => "",
        }
    }

    fn hardware(self, locale: UiLocale) -> &'static str {
        if cfg!(target_os="linux") && matches!(self,Self::MiniXs|Self::SherexAmd){return "Linux · Proton";}
        match self {
            Self::LarpCity => i18n::tr(locale,"Principal","Main","Principal"),
            Self::LarpNeo => i18n::tr(locale,"Experimental","Experimental","Experimental"),
            Self::LarpZero => "AVX2 · Radeon RDNA 2+",
            Self::LarpAmd | Self::SherexAmd => "AMD Radeon",
            Self::StivenLvdk => "RTX · AMD experimental",
            Self::Clancy => "Intel Arc · DirectX 12",
            Self::Vodka => "AMD experimental · Intel Arc",
            Self::RadeonCity => "Radeon RDNA 2+ · FSR / XeSS",
            Self::VodkaRdna => "RDNA 2+ · AVX2",
            Self::Jaxe => "Radeon RX 6000+",
            Self::ProjectKovak => "AMD experimental",
            Self::LarpMoreBetter => if cfg!(target_os="linux") { "Linux · GE-Proton experimental" } else { "Windows x64 · GDK" },
            Self::VictoryBogdy => if cfg!(target_os="linux") { "Linux · GE-Proton experimental · AMD · AVX2" } else { "Windows x64 · AMD · AVX2 / BMI2 / FMA" },
            Self::MiniXs | Self::Shadder => "Windows x64",
            Self::PengVIn => "0.3.0 · TOML",
            Self::LegacyUnsupported => "",
        }
    }

    fn larp_kind(self) -> Option<ProjectKind> {
        match self {
            Self::LarpCity => Some(ProjectKind::LarpCity),
            Self::LarpNeo => Some(ProjectKind::LarpNeo),
            Self::LarpAmd => Some(ProjectKind::LarpAmd),
            Self::LarpZero => Some(ProjectKind::LarpZero),
            Self::MiniXs | Self::Vodka | Self::VodkaRdna | Self::SherexAmd | Self::Jaxe | Self::ProjectKovak | Self::StivenLvdk | Self::Clancy | Self::RadeonCity | Self::Shadder | Self::LarpMoreBetter | Self::VictoryBogdy | Self::PengVIn | Self::LegacyUnsupported => None,
        }
    }

    fn is_external_engine(self) -> bool {
        matches!(self, Self::MiniXs | Self::Vodka | Self::VodkaRdna | Self::SherexAmd | Self::Jaxe | Self::ProjectKovak | Self::StivenLvdk | Self::Clancy | Self::RadeonCity | Self::Shadder | Self::LarpMoreBetter | Self::VictoryBogdy)
    }

    fn uses_native_launcher(self) -> bool {
        // Mantido apenas para desserializar/interpretar registros legados; nunca é invocado.
        false
    }

    fn has_play_integration(self) -> bool {
        !matches!(self, Self::LegacyUnsupported)
    }

    fn repository(self) -> &'static str { port_manager::port(self).map(|entry| entry.repository).unwrap_or("") }

    fn repository_url(self) -> &'static str { port_manager::port(self).map(|entry| entry.repository_url).unwrap_or("") }

    fn release_page_url(self) -> &'static str { self.releases_url() }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum EngineConsoleMode {
    SeriesS,
    SeriesX,
}

impl Default for EngineConsoleMode {
    fn default() -> Self { Self::SeriesS }
}

impl EngineConsoleMode {
    #[allow(dead_code)]
    fn label(self) -> &'static str {
        match self { Self::SeriesS => "Series S", Self::SeriesX => "Series X" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum EngineWindowMode {
    Windowed,
    BorderlessWindowed,
    Borderless,
    Fullscreen,
}

impl Default for EngineWindowMode {
    fn default() -> Self { Self::BorderlessWindowed }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum EngineUpscalerMode {
    Auto,
    Native,
    Quality,
    Balanced,
    Performance,
}

impl Default for EngineUpscalerMode {
    fn default() -> Self { Self::Auto }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum EngineFrameGeneration {
    Off,
    TwoX,
}

impl Default for EngineFrameGeneration {
    fn default() -> Self { Self::Off }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnginePreset {
    #[serde(default)]
    console: EngineConsoleMode,
    #[serde(default)]
    upscaler: EngineUpscalerMode,
    #[serde(default)]
    frame_generation: EngineFrameGeneration,
    #[serde(default)]
    window_mode: EngineWindowMode,
    #[serde(default = "default_engine_fps")]
    fps_limit: u32,
}

fn default_engine_fps() -> u32 { 60 }

impl Default for EnginePreset {
    fn default() -> Self {
        Self { console: EngineConsoleMode::SeriesS, upscaler: EngineUpscalerMode::Auto, frame_generation: EngineFrameGeneration::Off, window_mode: EngineWindowMode::default(), fps_limit: 60 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum JaxeProfile {
    SeriesS,
    SeriesX,
}

impl Default for JaxeProfile {
    fn default() -> Self { Self::SeriesS }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JaxePreset {
    /// The CLI accepts only the Series console selector here. Other runtime settings
    /// remain in JAXE's own configuration UI and files.
    #[serde(default)]
    console: JaxeProfile,
}

impl Default for JaxePreset {
    fn default() -> Self { Self { console: JaxeProfile::SeriesS } }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExternalEngineInstallation {
    project: HomeProjectCard,
    /// GPU-alvo do projeto. Option mantém compatibilidade com manifestos antigos.
    #[serde(default)]
    gpu: Option<GpuVendor>,
    version: String,
    path: PathBuf,
    executable: PathBuf,
    installed_at: String,
    /// Diretório do jogo usado pelo monitor de processos após a inicialização do motor CLI.
    #[serde(default)]
    game_dir: Option<PathBuf>,
    /// Executável direto do jogo para engines que recebem um EXE, sem manifesto game_scarlett_master.exe.
    #[serde(default)]
    game_executable: Option<PathBuf>,
    /// Instalação externa apenas vinculada; o RunnerAuto nunca remove nem modifica seus arquivos.
    #[serde(default)]
    linked: bool,
}

/// Keep the RDNA manifest consistent with a manual folder selection. An explicit
/// project folder wins over the global default, including on secondary drives.
fn sync_managed_game_path(record: &mut ExternalEngineInstallation, global: Option<&Path>) -> Result<()> {
    if !matches!(record.project, HomeProjectCard::VodkaRdna | HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity | HomeProjectCard::Clancy) || record.linked { return Ok(()); }
    let Some(folder) = record.game_dir.as_deref().and_then(setup_wizard::validate)
        .or_else(|| global.and_then(setup_wizard::validate))
        .or_else(|| record.game_executable.as_deref().and_then(setup_wizard::validate))
        else { return Ok(()); };
    let exe = folder.join("game_scarlett_master.exe");
    if record.game_dir.as_ref() == Some(&folder) && record.game_executable.as_ref() == Some(&exe) {
        return Ok(());
    }
    record.game_dir = Some(folder);
    record.game_executable = Some(exe);
    let manifest = record.path.join("runnerauto-engine.json");
    integrations::atomic_write(&manifest, &serde_json::to_vec_pretty(record)?)
}

/// Resolve the same game directory for UI and launch, including older installations.
fn resolve_engine_game_dir(record: &ExternalEngineInstallation, global: Option<&Path>) -> Option<PathBuf> {
    if matches!(record.project, HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity) {
        return record.game_dir.as_deref().and_then(setup_wizard::validate)
            .or_else(||record.game_executable.as_deref().filter(|p|new_ports::game_file(p)).and_then(setup_wizard::validate))
            .or_else(||global.and_then(setup_wizard::validate));
    }
    record.game_dir.as_deref().into_iter().chain(global)
        .find(|dir| dir.join("game_scarlett_master.exe").is_file())
        .map(Path::to_path_buf)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResetKind {
    App,
    Projects,
}

/// Pedido de saída vindo da bandeja: precisa ser visível ao tratador de fechamento mesmo com a janela oculta.
static EXIT_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Thread da bandeja, para o encerramento esperar a remoção do ícone (evita ícones-fantasma duplicados).
static TRAY_THREAD: std::sync::Mutex<Option<thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectMemoryStatus {
    Unverified,
    ReportedUnverified,
    DocumentedProfile,
    PotentialPressure,
}

fn project_gpu_filter_matches(project: HomeProjectCard, filter: u8) -> bool {
    // A compatibilidade declarada por projeto vem da matriz de dados. VODKA declara
    // NVIDIA documentada e Radeon RDNA2+ experimental; não aplicar bloqueios duplicados aqui.
    if project.is_external_engine() {
        match filter {
            1 => project_registry::supports_gpu(project, GpuVendor::Amd),
            2 => project_registry::supports_gpu(project, GpuVendor::Nvidia),
            _ => true,
        }
    } else {
        project_filter::gpu_matches(project.memory_filter_id(), filter)
    }
}

fn project_has_documented_memory_profile(project: HomeProjectCard) -> bool {
    project_filter::has_documented_memory_profile(project.memory_filter_id())
}

fn project_memory_status(project: HomeProjectCard, ram_capacity: Option<u8>, vram_capacity: Option<u8>) -> ProjectMemoryStatus {
    match project_filter::memory_status(project.memory_filter_id(), ram_capacity, vram_capacity) {
        project_filter::ProjectMemoryStatus::Unverified => ProjectMemoryStatus::Unverified,
        project_filter::ProjectMemoryStatus::ReportedUnverified => ProjectMemoryStatus::ReportedUnverified,
        project_filter::ProjectMemoryStatus::DocumentedProfile => ProjectMemoryStatus::DocumentedProfile,
        project_filter::ProjectMemoryStatus::PotentialPressure => ProjectMemoryStatus::PotentialPressure,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectChannel {
    Principal,
    Experimental,
}

impl ProjectChannel {
    fn label(self, locale: UiLocale) -> &'static str {
        match self {
            Self::Principal => i18n::tr(locale, "Principal", "Main", "Principal"),
            Self::Experimental => i18n::tr(locale, "Experimental", "Experimental", "Experimental"),
        }
    }

    fn color(self, pal: &style::Palette) -> egui::Color32 {
        match self {
            Self::Principal => pal.success,
            Self::Experimental if pal.dark => egui::Color32::from_rgb(255, 106, 0),
            Self::Experimental => egui::Color32::from_rgb(168, 68, 0),
        }
    }
}

/// Badge de canal com tooltip descritivo (Nothing: pílula monocromática com um único acento).
fn channel_badge(ui: &mut egui::Ui, pal: &style::Palette, locale: UiLocale, channel: ProjectChannel) {
    let tip = match channel {
        ProjectChannel::Principal => i18n::tr(locale,
            "Versão principal e estável do projeto. Recomendada para a maioria dos usuários.",
            "Main, stable release of the project. Recommended for most users.",
            "Versión principal y estable del proyecto. Recomendada para la mayoría de los usuarios."),
        ProjectChannel::Experimental => i18n::tr(locale,
            "Edição experimental em C++, só pré-releases e voltada a testadores. Instala em pasta própria (LarpNeo) e não altera o LarpCity principal. Pode ter bugs e menos recursos.",
            "Experimental C++ edition, pre-releases only and aimed at testers. Installs in its own folder (LarpNeo) and never touches the main LarpCity. May have bugs and fewer features.",
            "Edición experimental en C++, solo pre-releases y dirigida a testers. Se instala en su propia carpeta (LarpNeo) y no altera el LarpCity principal. Puede tener errores y menos funciones."),
    };
    style::badge(ui, channel.label(locale), channel.color(pal)).on_hover_text(tip);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum TargetOs {
    Windows,
    Linux,
}

impl TargetOs {
    fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux / Proton",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

impl GpuVendor {
    fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD Radeon",
            Self::Intel => "Intel",
            Self::Unknown => "Não identificada",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GpuInfo {
    vendor: GpuVendor,
    names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Installation {
    /// Identificação única da instalação, usada por todo o app (e gravada em runnerauto.json).
    #[serde(default)]
    id: String,
    project: ProjectKind,
    version: String,
    platform: TargetOs,
    gpu: GpuVendor,
    path: PathBuf,
    #[serde(default = "default_install_root")]
    install_root: PathBuf,
    installed_at: String,
    game_dir: Option<PathBuf>,
    /// Último perfil aplicado ao settings.ini. Permite aplicar uma vez ao migrar/atualizar,
    /// sem sobrescrever personalizações manuais a cada inicialização.
    #[serde(default)]
    applied_profile: Option<PerformanceMode>,
    /// Revisão do algoritmo que gravou o perfil.
    #[serde(default)]
    applied_profile_revision: u32,
}

/// Altura interna comum dos dois cartões da seção Idioma do aplicativo.
/// Evita que o cartão de seleção e o cartão de idioma ativo terminem em níveis diferentes.
const LANGUAGE_CARD_CONTENT_MIN_HEIGHT: f32 = 196.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum AppLanguage {
    Auto,
    #[serde(alias = "PortuguesePortugal", alias = "PortugueseAsia", alias = "pt-BR")]
    PortugueseBrazil,
    #[serde(alias = "EnglishUk", alias = "ChineseMandarin", alias = "Japanese", alias = "Italian", alias = "German", alias = "French", alias = "KoreanSouth", alias = "Russian", alias = "Arabic", alias = "Thai", alias = "Indonesian", alias = "Hindi", alias = "Dutch", alias = "en-US")]
    English,
    #[serde(alias = "SpanishArgentina", alias = "SpanishMexico", alias = "es-ES")]
    Spanish,
}

impl Default for AppLanguage {
    fn default() -> Self { Self::Auto }
}

impl AppLanguage {
    const OPTIONS: [Self; 4] = [Self::Auto, Self::English, Self::PortugueseBrazil, Self::Spanish];
    fn effective(self) -> Self { if self == Self::Auto { Self::detected() } else { self } }
    fn resolve(self) -> UiLocale {
        match self.effective() {
            Self::PortugueseBrazil => UiLocale::PtBr, Self::Spanish => UiLocale::Es,
            Self::English | Self::Auto => UiLocale::En,
        }
    }
    fn detected() -> Self { Self::from_locale_name(&system_locale_name()) }
    fn from_locale_name(name: &str) -> Self {
        let locale = name.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
        match locale.split('-').next().unwrap_or("") {
            "pt" => Self::PortugueseBrazil, "es" => Self::Spanish, _ => Self::English,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automático (sistema)", Self::PortugueseBrazil => "Português (Brasil)",
            Self::English => "English (United States)", Self::Spanish => "Español (España)",
        }
    }
    fn flag_code(self) -> &'static str {
        match self.effective() {
            Self::PortugueseBrazil => "br", Self::Spanish => "es", Self::English | Self::Auto => "us",
        }
    }
}

/// Detecta o idioma pelo sistema operacional sem abrir shell ou janela de console.
fn system_locale_name() -> String {
    #[cfg(target_os = "windows")]
    {
        // Display language, not the regional date/number format. No subprocess or registry writes.
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, buffer: *mut u16, length: *mut u32) -> i32;
            fn GetUserDefaultUILanguage() -> u16;
            fn LCIDToLocaleName(locale: u32, name: *mut u16, length: i32, flags: u32) -> i32;
        }
        const MUI_LANGUAGE_NAME: u32 = 0x8;
        let mut count = 0u32;
        let mut length = 0u32;
        let queried = unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, std::ptr::null_mut(), &mut length) };
        if queried != 0 && (2..=32768).contains(&length) {
            let mut buffer = vec![0u16; length as usize];
            if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buffer.as_mut_ptr(), &mut length) } != 0 {
                if let Some(first) = buffer.split(|unit| *unit == 0).next().filter(|name| !name.is_empty()) {
                    return String::from_utf16_lossy(first);
                }
            }
        }
        let mut buffer = [0u16; 85];
        let ui_language = unsafe { GetUserDefaultUILanguage() };
        let length = unsafe { LCIDToLocaleName(u32::from(ui_language), buffer.as_mut_ptr(), buffer.len() as i32, 0) };
        if length > 1 {
            return String::from_utf16_lossy(&buffer[..(length as usize - 1).min(buffer.len())]);
        }
        String::new()
    }
    #[cfg(not(target_os = "windows"))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.trim().is_empty())
            .unwrap_or_default()
    }
}

fn default_true() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserConfig {
    #[serde(default)]
    pengvin: pengvin::Settings,
    #[serde(default)]
    monitor: monitor::Preferences,
    #[serde(default)]
    recovery_roots: Vec<PathBuf>,
    install_root: PathBuf,
    /// Pasta raiz do jogo compartilhada por todos os projetos instalados.
    #[serde(default)]
    game_root_dir: Option<PathBuf>,
    #[serde(default)]
    setup_completed: bool,
    #[serde(default)]
    #[serde(alias = "quick_guide_seen")]
    welcome_seen: bool,
    #[serde(default = "default_true")]
    show_shortcuts_screen: bool,
    platform: TargetOs,
    installations: Vec<Installation>,
    /// Campo antigo (caminho); só lido para migrar para `active_id`.
    #[serde(default, skip_serializing)]
    active_installation: Option<PathBuf>,
    #[serde(default)]
    active_id: Option<String>,
    #[serde(default)]
    last_mode: Option<XboxMode>,
    /// Launcher escolhido na coluna PERFIL, independente do preset gráfico.
    #[serde(default)]
    launcher_mode: XboxMode,
    #[serde(default)]
    theme: ThemeMode,
    /// Imagem personalizada usada como fundo do aplicativo; None mantém o Aurora procedural.
    #[serde(default)]
    background_image: Option<PathBuf>,
    /// Sobreposição de cor aplicada sobre toda a imagem de fundo.
    #[serde(default = "default_true")]
    background_overlay_enabled: bool,
    /// Cor hexadecimal RGB da sobreposição (formato #RRGGBB).
    #[serde(default = "default_background_overlay_color")]
    background_overlay_color: String,
    /// Opacidade da sobreposição em porcentagem (0–100).
    #[serde(default = "default_background_overlay_opacity")]
    background_overlay_opacity: u8,
    // Legacy field: retained for backwards-compatible settings.json deserialization.
    #[serde(default)]
    performance_mode: PerformanceMode,
    #[serde(default)]
    language: AppLanguage,
    /// Som ativado por padrão ao concluir instalações, atualizações e pipelines.
    #[serde(default = "default_true")]
    sound_notifications: bool,
    #[serde(default = "console_default")]
    show_port_cmd_windows: bool,
    #[serde(default)]
    #[cfg_attr(target_os="linux",serde(rename="linux_console_default_r15"))]
    // Earlier Windows releases persisted true even without user interaction.
    #[cfg_attr(windows, serde(rename="windows_console_default_fix4"))]
    console_default_applied: bool,
    /// Set by the app reset: the setup wizard cannot be skipped until a game folder is chosen.
    #[serde(default)]
    require_game_folder: bool,
    /// Valida automaticamente os pacotes quando o upstream fornece um checksum SHA-256.
    #[serde(default = "default_true", skip_deserializing)]
    auto_sha256_validation: bool,
    /// Minimiza o RunnerAuto para a barra de tarefas após iniciar um jogo.
    #[serde(default = "default_true")]
    minimize_on_game_start: bool,
    /// Ao fechar a janela, mantém o aplicativo ativo na bandeja do Windows.
    #[serde(default)]
    minimize_to_tray: bool,
    #[serde(default)]
    edge_docking: edge_docking::Settings,
    /// Launcher-only resource savings during a game session; enabled by default.
    #[serde(default = "default_true")]
    smart_game_mode: bool,
    #[serde(default = "default_true")]
    auto_backup_enabled: bool,
    #[serde(default = "save_monitor::default_minutes", deserialize_with = "save_monitor::read_minutes")]
    auto_backup_minutes: u64,
    /// Desliga as animações do overlay (spinner e pontos) para movimento reduzido.
    #[serde(default)]
    reduce_motion: bool,
    /// Exibe o filtro inteligente de GPU, VRAM e RAM na galeria de projetos.
    #[serde(default = "default_true")]
    smart_project_filter_enabled: bool,
    #[serde(default="default_true")]
    infinite_carousel: bool,
    #[serde(default)]
    carousel_auto: bool,
    #[serde(default="home_carousel::interval")]
    carousel_seconds: f32,
    /// Ativa o Multi Card Glow Hover individual em todos os cartões da interface.
    #[serde(default = "default_true")]
    multi_card_glow_hover_enabled: bool,
    /// Presets CLI independentes: não reaproveitam settings.ini dos projetos LARP.
    #[serde(default)]
    minixs_preset: EnginePreset,
    #[serde(default)]
    vodka_preset: EnginePreset,
    #[serde(default)]
    vodka_rdna_preset: EnginePreset,
    /// Motores externos instalados pelo RunnerAuto sem os respectivos launchers gráficos.
    #[serde(default)]
    external_engine_installations: Vec<ExternalEngineInstallation>,
    /// Motor externo ativo, separado da instalação LARP ativa.
    #[serde(default)]
    active_engine_path: Option<PathBuf>,
    /// Preset gráfico escolhido na coluna PERFIL / HUD (0 Default, 1 Low, 2 Med, 3 High).
    #[serde(default)]
    graphics_preset_index: u8,
    /// Preset gráfico independente do Sherex (0 Default, 1 Low, 2 Med, 3 High, 4 Ultra).
    #[serde(default)]
    sherex_graphics_preset_index: u8,
    /// Opções documentadas do CLI JAXE.
    #[serde(default)]
    jaxe_preset: JaxePreset,
    #[serde(default)]
    sherex_console: EngineConsoleMode,
    #[serde(default)]
    radeon_city_console: EngineConsoleMode,
    #[serde(default)]
    clancy_console: EngineConsoleMode,
    #[serde(default)]
    stiven_console: EngineConsoleMode,
    #[serde(default)]
    victory_console: EngineConsoleMode,
    #[serde(default)]
    lmb_console: EngineConsoleMode,
    #[serde(default)]
    kovak_console: EngineConsoleMode,
    #[serde(default)]
    shadder_console: EngineConsoleMode,
}

impl UserConfig {
    fn engine_console(&self, project: HomeProjectCard) -> EngineConsoleMode {
        match project {
            HomeProjectCard::MiniXs => self.minixs_preset.console,
            HomeProjectCard::Vodka => self.vodka_preset.console,
            HomeProjectCard::VodkaRdna => self.vodka_rdna_preset.console,
            HomeProjectCard::Jaxe => if self.jaxe_preset.console == JaxeProfile::SeriesS { EngineConsoleMode::SeriesS } else { EngineConsoleMode::SeriesX },
            HomeProjectCard::SherexAmd => self.sherex_console,
            HomeProjectCard::RadeonCity => self.radeon_city_console,
            HomeProjectCard::Clancy => self.clancy_console,
            HomeProjectCard::StivenLvdk => self.stiven_console,
            HomeProjectCard::VictoryBogdy => self.victory_console,
            HomeProjectCard::LarpMoreBetter => self.lmb_console,
            HomeProjectCard::ProjectKovak => self.kovak_console,
            HomeProjectCard::Shadder => self.shadder_console,
            _ => EngineConsoleMode::default(),
        }
    }
    fn set_engine_console(&mut self, project: HomeProjectCard, console: EngineConsoleMode) {
        match project {
            HomeProjectCard::MiniXs => self.minixs_preset.console = console,
            HomeProjectCard::Vodka => self.vodka_preset.console = console,
            HomeProjectCard::VodkaRdna => self.vodka_rdna_preset.console = console,
            HomeProjectCard::Jaxe => self.jaxe_preset.console = if console == EngineConsoleMode::SeriesS { JaxeProfile::SeriesS } else { JaxeProfile::SeriesX },
            HomeProjectCard::SherexAmd => self.sherex_console = console,
            HomeProjectCard::RadeonCity => self.radeon_city_console = console,
            HomeProjectCard::Clancy => self.clancy_console = console,
            HomeProjectCard::StivenLvdk => self.stiven_console = console,
            HomeProjectCard::VictoryBogdy => self.victory_console = console,
            HomeProjectCard::LarpMoreBetter => self.lmb_console = console,
            HomeProjectCard::ProjectKovak => self.kovak_console = console,
            HomeProjectCard::Shadder => self.shadder_console = console,
            _ => {}
        }
    }
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            pengvin: Default::default(),
            monitor: Default::default(),
            recovery_roots: Vec::new(),
            install_root: default_install_root(),
            game_root_dir: None,
            setup_completed: false,
            welcome_seen: false,
            show_shortcuts_screen: true,
            platform: if cfg!(target_os = "linux") { TargetOs::Linux } else { TargetOs::Windows },
            installations: Vec::new(),
            active_installation: None,
            active_id: None,
            last_mode: None,
            launcher_mode: XboxMode::default(),
            theme: ThemeMode::default(),
            background_image: None,
            background_overlay_enabled: true,
            background_overlay_color: default_background_overlay_color(),
            background_overlay_opacity: default_background_overlay_opacity(),
            performance_mode: PerformanceMode::default(),
            language: AppLanguage::default(),
            sound_notifications: true,
            show_port_cmd_windows: console_default(),
            console_default_applied: true,
            require_game_folder: false,
            auto_sha256_validation: true,
            minimize_on_game_start: true,
            minimize_to_tray: false,
            edge_docking: edge_docking::Settings::default(),
            smart_game_mode: true,
            auto_backup_enabled: true,
            auto_backup_minutes: save_monitor::default_minutes(),
            reduce_motion: false,
            smart_project_filter_enabled: true,
            infinite_carousel:true, carousel_auto:false, carousel_seconds:home_carousel::interval(),
            multi_card_glow_hover_enabled: true,
            minixs_preset: EnginePreset::default(),
            vodka_preset: EnginePreset::default(),
            vodka_rdna_preset: EnginePreset::default(),
            external_engine_installations: Vec::new(),
            active_engine_path: None,
            graphics_preset_index: 0,
            sherex_graphics_preset_index: 0,
            jaxe_preset: JaxePreset::default(),
            sherex_console: EngineConsoleMode::default(),
            radeon_city_console: EngineConsoleMode::default(),
            clancy_console: EngineConsoleMode::default(),
            stiven_console: EngineConsoleMode::default(),
            victory_console: EngineConsoleMode::default(),
            lmb_console: EngineConsoleMode::default(),
            kovak_console: EngineConsoleMode::default(),
            shadder_console: EngineConsoleMode::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,

    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// Digest publicado pela API de releases (GitHub: `digest`, Forgejo: variantes sha256/checksum).
    #[serde(default, alias = "sha256", alias = "checksum")]
    digest: Option<String>,
}

/// Recibo gravado somente depois que o arquivo da release passou pela comparação SHA-256.
/// Ele comprova o pacote de origem verificado na instalação, não uma auditoria contínua dos arquivos locais.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct IntegrityReceipt {
    schema_version: u32,
    source_url: String,
    release_tag: String,
    asset_name: String,
    sha256: String,
    verified_at: String,
}

const INTEGRITY_RECEIPT_FILE: &str = "runnerauto-integrity.json";

fn normalize_sha256(value: &str) -> Option<String> {
    let value = value.trim().trim_matches(|ch| ch == '"' || ch == '\'');
    let value = value.strip_prefix("sha256:").or_else(|| value.strip_prefix("SHA256:" )).unwrap_or(value).trim();
    (value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

/// Lê formatos comuns de checksum: `<hex> arquivo`, `SHA256 (arquivo) = <hex>` ou `<hex>`.
#[cfg(test)]
fn checksum_from_text(text: &str) -> Option<String> {
    text.split(|ch: char| !ch.is_ascii_hexdigit())
        .find_map(normalize_sha256)
}

/// Em manifestos com vários pacotes, só aceita a linha que identifica o asset que está sendo baixado.
fn checksum_for_asset(text: &str, asset_name: &str) -> Option<String> {
    let text=text.trim_start_matches('\u{feff}').trim();
    if let Some(hash)=normalize_sha256(text){return Some(hash)}
    let mut found=None;
    for line in text.lines().map(str::trim) {
        let (name,value)=if let Some((name,hash))=line.strip_prefix("SHA256 (").and_then(|v|v.split_once(") = ")){
            (name,hash)
        }else if let Some((hash,name))=line.split_once(char::is_whitespace){
            (name.trim_start().trim_start_matches('*').trim_matches('"'),hash)
        }else{continue};
        if name!=asset_name {continue}
        let hash=normalize_sha256(value)?;
        if found.as_ref().is_some_and(|h|h!=&hash){return None}
        found=Some(hash);
    }
    found
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Não foi possível abrir {} para SHA-256.", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 { break; }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn integrity_message(locale: UiLocale, raw: String) -> String {
    let mut lines = raw.lines();
    if lines.next() != Some("RA-INTEGRITY-FAILED") { return raw; }
    lines.next();
    let mut message = format!("RA-INTEGRITY-FAILED\n{}",i18n::ui_text(locale,"Installation stopped. The package SHA-256 does not match the expected value."));
    for line in lines {
        let key = match line.split_once(": ") {
            Some(("Pacote", value)) => ("Package: {value}", value),
            Some(("SHA-256 esperado" | "SHA-256 oficial", value)) => ("Expected SHA-256: {value}", value),
            Some(("SHA-256 calculado", value)) => ("Calculated SHA-256: {value}", value),
            _ => { message.push('\n'); message.push_str(line); continue; }
        };
        message.push('\n');
        message.push_str(&i18n::ui_message(locale,key.0,&[("value",key.1)]));
    }
    message
}


/// Exige uma fonte oficial de hash: digest estruturado da API ou sidecar da mesma release.
/// A leitura e o cálculo ocorrem na thread de instalação, nunca na thread da UI egui.
fn verify_release_asset_sha256(
    asset: &GithubAsset,
    release_assets: &[GithubAsset],
    downloaded_file: &Path,
    download_dir: &Path,
    _legacy_enabled: bool,
    tx: &Sender<WorkerEvent>,
) -> Result<Option<String>> {
    let mut expected=declared_sha256(asset)?;
    if expected.is_none() {
        let name=asset.name.to_ascii_lowercase();
        let mut seen=HashSet::new();
        for sidecar in release_assets {
            let n=sidecar.name.to_ascii_lowercase();
            let specific=[format!("{name}.sha256"),format!("{name}.sha256sum"),format!("{name}.sha256.txt"),format!("{}.sha256",name.trim_end_matches(".zip"))].contains(&n);
            let shared=matches!(n.as_str(),"sha256sums"|"sha256sums.txt"|"sha256sum.txt"|"sha256sums.sha256"|"checksums.txt"|"checksums.sha256");
            if !(specific||shared)||!seen.insert(n){continue}
            let tmp=tempfile::tempdir_in(download_dir)?;
            let sidecar_path=tmp.path().join("checksums");
            let _=tx.send(WorkerEvent::ChecksumNotice("Fetching official checksum {file}…",sidecar.name.clone(),String::new(),false));
            download_limited(sidecar,&sidecar_path,tx,2*1024*1024)?;
            let text=fs::read_to_string(sidecar_path)?;
            let hash=checksum_for_asset(&text,&asset.name);
            if !specific && !text.contains(&asset.name){continue}
            let hash=hash.context("RA-SHA256-MANIFEST")?;
            anyhow::ensure!(expected.as_ref().is_none_or(|v|v==&hash),"RA-SHA256-CONFLICT");
            expected=Some(hash);
        }
    }

    let Some(expected) = expected else {
        let _ = tx.send(WorkerEvent::ChecksumNotice("No official SHA-256 is available for {file}. Installation will continue without hash verification or a SHA-256 badge.", asset.name.clone(), String::new(), true));
        return Ok(None);
    };

    let _ = tx.send(WorkerEvent::ChecksumNotice("Checking SHA-256 for {file}…", asset.name.to_owned(), String::new(), false));
    install_step(tx, InstallStage::Integrity, false);
    let actual = sha256_file(downloaded_file)?;
    if actual != expected {
        bail!("RA-INTEGRITY-FAILED\nFalha na verificação de integridade. O arquivo foi corrompido ou modificado. Instalação abortada.\nPacote: {}\nSHA-256 oficial: {}\nSHA-256 calculado: {}", asset.name, expected, actual);
    }
    let _ = tx.send(WorkerEvent::ChecksumNotice("SHA-256 verified for {file}.", asset.name.to_owned(), String::new(), false));
    Ok(Some(actual))
}

/// Valida um arquivo importado manualmente usando um sidecar local ou manifesto SHA-256 adjacente.
/// Se nenhum checksum válido for disponibilizado, avisa o usuário e permite continuar sem selo.
fn verify_local_asset_sha256(
    source: &Path,
    _legacy_enabled: bool,
    tx: &Sender<WorkerEvent>,
) -> Result<Option<String>> {
    let asset_name=source.file_name().and_then(|name|name.to_str()).context("RA-SHA256-NAME")?;
    let parent = source.parent().unwrap_or_else(|| Path::new("."));
    let mut candidates = vec![
        parent.join(format!("{}.sha256", asset_name)),
        source.with_extension("sha256"),
        parent.join("SHA256SUMS"),
        parent.join("SHA256SUMS.txt"),
        parent.join("SHA256SUMS.sha256"),
        parent.join("sha256sum.txt"),
        parent.join("checksums.txt"),
        parent.join("checksums.sha256"),
    ];
    candidates.dedup();

    let mut expected=None;
    for (idx,path) in candidates.iter().enumerate(){
        if !path.try_exists()? {continue}
        let meta=fs::symlink_metadata(path)?;
        anyhow::ensure!(meta.is_file() && meta.len()<=2*1024*1024,"RA-SHA256-SIDECAR");
        let text=fs::read_to_string(path)?;
        if idx>=2 && !text.contains(asset_name){continue}
        let hash=checksum_for_asset(&text,asset_name).context("RA-SHA256-MANIFEST")?;
        anyhow::ensure!(expected.as_ref().is_none_or(|x|x==&hash),"RA-SHA256-CONFLICT");
        expected=Some(hash);
    }
    let Some(expected)=expected else{
        let _=tx.send(WorkerEvent::ChecksumNotice("No SHA-256 file found next to {file}. Installation will continue without hash verification or a SHA-256 badge.",asset_name.into(),String::new(),true));
        return Ok(None)
    };
    let _ = tx.send(WorkerEvent::ChecksumNotice("Checking SHA-256 for {file}…", asset_name.to_owned(), String::new(), false));
    install_step(tx, InstallStage::Integrity, false);
    let actual = sha256_file(source)?;
    if actual != expected {
        bail!("RA-INTEGRITY-FAILED\nO SHA-256 do arquivo local não corresponde ao checksum fornecido. A instalação foi abortada.\nPacote: {}\nSHA-256 esperado: {}\nSHA-256 calculado: {}", asset_name, expected, actual);
    }
    let _ = tx.send(WorkerEvent::ChecksumNotice("SHA-256 verified for {file}.", asset_name.to_owned(), String::new(), false));
    Ok(Some(actual))
}

fn clear_integrity_receipt(install_dir: &Path) {
    let _ = fs::remove_file(install_dir.join(INTEGRITY_RECEIPT_FILE));
}

fn write_integrity_receipt(
    install_dir: &Path,
    source_url: &str,
    release_tag: &str,
    asset_name: &str,
    sha256: &str,
) -> Result<()> {
    let sha256 = normalize_sha256(sha256).context("Digest SHA-256 inválido ao gravar o recibo de integridade.")?;
    let receipt = IntegrityReceipt {
        schema_version: 1,
        source_url: source_url.to_string(),
        release_tag: release_tag.to_string(),
        asset_name: asset_name.to_string(),
        sha256,
        verified_at: Local::now().to_rfc3339(),
    };
    fs::write(install_dir.join(INTEGRITY_RECEIPT_FILE), serde_json::to_vec_pretty(&receipt)?)
        .with_context(|| format!("Não foi possível salvar o recibo SHA-256 em {}.", install_dir.display()))?;
    Ok(())
}

fn has_verified_integrity(install_dir: &Path) -> bool {
    let Ok(bytes) = fs::read(install_dir.join(INTEGRITY_RECEIPT_FILE)) else { return false; };
    let Ok(receipt) = serde_json::from_slice::<IntegrityReceipt>(&bytes) else { return false; };
    receipt.schema_version == 1 && normalize_sha256(&receipt.sha256).is_some()
}

#[derive(Debug, Clone)]
struct ReleaseOption {
    project: ProjectKind,
    release: GithubRelease,
    asset: GithubAsset,
}

impl ReleaseOption {
    fn version(&self) -> &str {
        &self.release.tag_name
    }


}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Benchmarks,
    Installed,
    GameSettings,
    Settings,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreferencesTab {
    Language,
    Appearance,
    Notifications,
    Behavior,
    Shortcuts,
    Install,
    Hardware,
    About,
    Support,
}

impl PreferencesTab {
    const ALL: [Self; 9] = [
        Self::Language, Self::Appearance, Self::Notifications, Self::Behavior, Self::Shortcuts,
        Self::Install, Self::Hardware, Self::About, Self::Support,
    ];

    fn label(self, locale: UiLocale) -> &'static str {
        match self {
            Self::Language => i18n::tr(locale, "IDIOMA", "LANGUAGE", "IDIOMA"),
            Self::Appearance => i18n::tr(locale, "APARÊNCIA", "APPEARANCE", "APARIENCIA"),
            Self::Notifications => i18n::tr(locale, "NOTIFICAÇÕES", "NOTIFICATIONS", "NOTIFICACIONES"),
            Self::Shortcuts => i18n::tr(locale, "ATALHOS", "SHORTCUTS", "ATAJOS"),
            Self::Behavior => i18n::tr(locale, "COMPORTAMENTO", "BEHAVIOR", "COMPORTAMIENTO"),
            Self::Install => i18n::tr(locale, "ARMAZENAMENTO", "STORAGE", "ALMACENAMIENTO"),
            Self::Hardware => i18n::tr(locale, "HARDWARE", "HARDWARE", "HARDWARE"),
            Self::About => i18n::tr(locale, "SOBRE", "ABOUT", "ACERCA DE"),
            Self::Support => i18n::tr(locale, "APOIAR", "SUPPORT", "APOYAR"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Language => Icon::Language,
            Self::Appearance => Icon::Appearance,
            Self::Notifications => Icon::Bell,
            Self::Behavior => Icon::Sliders,
            Self::Shortcuts => Icon::KeyboardEnter,
            Self::Install => Icon::Database,
            Self::Hardware => Icon::Hardware,
            Self::About => Icon::About,
            Self::Support => Icon::Coffee,
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[cfg(windows)]
enum TrayAction {
    Restore,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum PerformanceMode {
    Normal,
    Sport,
    Quality,
}

impl Default for PerformanceMode {
    fn default() -> Self { Self::Normal }
}

impl PerformanceMode {
    fn label(self) -> &'static str {
        match self { Self::Normal => "Normal", Self::Sport => "Sport", Self::Quality => "Quality" }
    }


}

/// Stable installation stages; workers never send pre-translated display labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InstallStage {
    Destination, Download, Integrity, Extraction, EngineFiles,
    CheckVersion, PrepareRestore, KeepData, SwitchVersion, SaveSelection,
    Runtime(String), PrepareVersion, ActivateVersion, Finalize,
}

impl InstallStage {
    fn raw_label(&self, locale: UiLocale) -> String {
        let key = match self {
            Self::CheckVersion=> "Checking local version",
            Self::PrepareRestore=> "Preparing local files",
            Self::KeepData=> "Preserving current data",
            Self::SwitchVersion=> "Activating selected version",
            Self::SaveSelection=> "Saving version selection",
            Self::Destination => "Checking installation destination",
            Self::Download => "Package download",
            Self::Integrity => "SHA-256 integrity",
            Self::Extraction => "Package extraction",
            Self::EngineFiles => "Engine files",
            Self::Runtime(_) => "Runtime: {component}",
            Self::PrepareVersion => "Preparing version",
            Self::ActivateVersion => "Activating version",
            Self::Finalize => "Finalizing installation",
        };
        i18n::installation_text(locale, key).to_owned()
    }

    fn format_label(&self, locale: UiLocale, with_status: bool) -> String {
        let label = self.raw_label(locale);
        let raw = if with_status {
            i18n::installation_text(locale, "Current step: {step}").replace("{step}", &label)
        } else { label };
        // Shape the UI sentence first, then insert the unchanged technical component name.
        let display = install_display(locale, raw);
        match self {
            Self::Runtime(component) => display.replace("{component}", component),
            _ => display,
        }
    }
}

fn install_display(_locale: UiLocale, text: String) -> String { text }

fn install_stage_status(locale: UiLocale, stage: &InstallStage) -> String {
    stage.format_label(locale, true)
}

#[cfg(test)]
mod install_processing_i18n_tests {
    use super::*;

    #[test]
    fn all_locales_format_stage_and_runtime_without_unexpanded_placeholders() {
        let locales = [UiLocale::PtBr, UiLocale::En, UiLocale::Es];
        let component = "Direct3D 12 Agility SDK (621)";
        let stages = [InstallStage::Destination, InstallStage::Download, InstallStage::Integrity,
            InstallStage::Extraction, InstallStage::EngineFiles, InstallStage::PrepareVersion,
            InstallStage::ActivateVersion, InstallStage::Finalize,
            InstallStage::Runtime(component.to_owned())];
        for locale in locales {
            for stage in &stages {
                let label = stage.format_label(locale, false);
                let status = install_stage_status(locale, stage);
                for rendered in [&label, &status] {
                    assert!(!rendered.trim().is_empty());
                    assert!(!rendered.contains("{step}") && !rendered.contains("{component}"));
                    if matches!(stage, InstallStage::Runtime(_)) { assert!(rendered.contains(component)); }
                }
            }
        }
    }
}

enum WorkerEvent {
    #[cfg(target_os="linux")] PengVInCrate(String),
    #[cfg(target_os="linux")] PengVInFinished(std::result::Result<(PathBuf,PathBuf),String>),
    Recovery(Box<recovery::Prompt>),
    BackupsCleaned(usize, usize),
    SaveInventoryChanged,
    SaveBackupWarning(String),
    NativeBackupReady(Installation, XboxMode),
    CatalogLoaded(std::result::Result<Vec<GithubRelease>, String>, std::result::Result<Vec<GithubRelease>, String>, std::result::Result<Vec<GithubRelease>, String>, std::result::Result<Vec<GithubRelease>, String>),
    Status(String),
    ChecksumNotice(&'static str, String, String, bool),
    Progress(u64, u64),
    InstallStep(InstallStage, bool),
    RepairFinished(std::result::Result<(),String>),
    InstallFinished(std::result::Result<Installation, String>),
    RollbackFinished(std::result::Result<rollback::Restored, String>),
    EngineRestoreReady(ExternalEngineInstallation,std::result::Result<ExternalEngineInstallation,String>),
    ExternalEngineInstallFinished(std::result::Result<ExternalEngineInstallation, String>),
    ExternalEngineLaunchFinished(HomeProjectCard, std::result::Result<(Child, PathBuf, String), String>),
    EngineReleasesLoaded(HomeProjectCard, std::result::Result<Vec<GithubRelease>, String>),
    UninstallFinished(std::result::Result<(LibraryTarget, String), String>),
    SaveValidated(std::result::Result<PendingSave,String>),
    ImportFinished(std::result::Result<String, String>),
    ExportFinished(std::result::Result<String, String>),
    CacheScanned(String, Vec<ops::CacheScan>),
    CacheCleared(std::result::Result<(u64, usize), String>),
    ConfigureFinished(std::result::Result<PathBuf, String>),
    DiskScanned(HomeProjectCard, project_usage::Usage),
    /// Resultado da sondagem de conectividade (true = online).
    ConnectionProbed(bool),
    /// O processo monitorado terminou. O PID evita eventos de sessões antigas alterarem a atual.
    GameProcessExited(u32, Option<i32>),
    /// Encerramento da árvore de processos concluído fora da thread da interface.
    StopGameFinished(Vec<u32>, std::result::Result<(), String>),
    KoFiOpenFinished(std::result::Result<(), String>),
}

struct PlayDialog {
    id: String,
    launchers: Vec<(XboxMode, Option<PathBuf>)>,
}

struct CacheDialog {
    id: String,
    title: String,
    scan: Option<Vec<ops::CacheScan>>,
    selected: Vec<bool>,
}

#[derive(Clone)]
enum InstallRequest {
    #[cfg(target_os="linux")] PengVIn,
    Release(ReleaseOption),
    EngineDownload(HomeProjectCard, GithubRelease),
}

#[derive(Clone)]
struct InstallLocationDialog {
    operation: Operation,
    request: InstallRequest,
    title: String,
    version: String,
    package_size: u64,
    update_existing: bool,
    drives: Vec<ops::DriveCandidate>,
    selected_root: PathBuf,
    required_bytes: u64,
    custom_error: String,
}

#[derive(Debug, Clone)]
enum LibraryTarget {
    LarpInstallation(String),
    ExternalEngine(PathBuf),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LarpPresetSetting {
    section: String,
    key: String,
    value: String,
    /// Categoria apresentada na página de configurações do jogo.
    #[serde(default)]
    group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LarpPresetPayload {
    kind: String,
    settings: Vec<LarpPresetSetting>,
    /// Contagem de opções exportadas por categoria; ausente nos presets antigos.
    #[serde(default)]
    group_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EngineConfigPresetPayload<T> {
    kind: String,
    settings: T,
    #[serde(default,skip_serializing_if="Option::is_none")]
    advanced: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SherexPresetPayload {
    kind: String,
    graphics_preset_index: u8,
    settings: sherex_profile::SherexSettings,
    #[serde(default,skip_serializing_if="Option::is_none")]
    advanced: Option<serde_json::Value>,
}

// Config defaults support local migration, but must not turn missing imported fields into resets.
fn validate_portable_fields(document:&PresetDocument)->Result<()> {
    let keys:&[&str]=match document.payload["kind"].as_str() {
        Some("engine-config"|"vodka-rdna") if document.schema_version==1 => &["console","upscaler","frame_generation","fps_limit"],
        Some("engine-config"|"vodka-rdna") => &["console","upscaler","frame_generation","window_mode","fps_limit"],
        Some("jaxe-settings") => &["console"],
        Some("sherex-settings") => &["borderless","upscaler","upscaler_mode","frame_generator","frame_generation","frame_rate"],
        _=>return Ok(()),
    };
    let settings=&document.payload["settings"];
    anyhow::ensure!(keys.iter().all(|key|settings.get(*key).is_some_and(|v|!v.is_null())),"RA-PRESET-DATA-002");
    Ok(())
}

#[test]
fn portable_import_cannot_reset_settings_from_empty_objects(){
    for kind in ["engine-config","vodka-rdna","jaxe-settings","sherex-settings"] {
        let doc=PresetDocument::new("project","Test","v1",serde_json::json!({"kind":kind,"settings":{}}));
        assert!(validate_portable_fields(&doc).is_err());
    }
    let doc=PresetDocument::new("project","Test","v1",serde_json::json!({"kind":"engine-config","settings":EnginePreset::default()}));
    validate_portable_fields(&doc).unwrap();
}

#[derive(Clone)]
struct PendingPresetImport {
    target: LibraryTarget,
    source: PathBuf,
    document: PresetDocument,
}

#[derive(Clone)]
struct PendingPortBundleImport {
    source: PathBuf,
    bundle: PortBundle,
    /// Instalações encontradas com identidade, GPU e release exatas. Um item sem `preset`
    /// pertence ao runtime do próprio projeto e não recebe escrita de preset pelo RunnerAuto.
    matched: Vec<(PortBundleEntry, LibraryTarget)>,
    unmatched: Vec<PortBundleEntry>,
    pengvin: Option<PortBundleEntry>,
}

#[derive(Clone)]
enum RetryAction {
    CheckCatalog,
    Play(String, XboxMode),
    PlayEngine(HomeProjectCard),
    Install(ReleaseOption, bool),
    ClearCache(Vec<PathBuf>),
    #[cfg(target_os="linux")]
    InstallPengvin(PathBuf),
}

const SUPPORTED_BACKGROUND_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico", "tga", "qoi", "pnm", "ppm", "pgm", "pbm"];
const DEFAULT_BACKGROUND_OVERLAY_COLOR: &str = "#13F9C0";
const DEFAULT_BACKGROUND_OVERLAY_OPACITY: u8 = 8;

/// Presets de overlay organizados por atmosfera visual: Sunset & Daytime e Night & Neon.
/// O terceiro campo identifica o grupo para renderização no seletor.
const BACKGROUND_OVERLAY_PRESETS: &[(&str, &str, &str)] = &[
    ("Amarelo Quente (Sol)", "#FFD36E", "sunset"),
    ("Laranja Pôr do Sol", "#FF7A59", "sunset"),
    ("Rosa Choque (Hot Pink)", "#FF4FA0", "sunset"),
    ("Magenta", "#D6336C", "sunset"),
    ("Coral", "#FF6F61", "sunset"),
    ("Lilás (Dusk Lilac)", "#C3A6FF", "sunset"),
    ("Amarelo Pastel", "#FFE98A", "sunset"),
    ("Branco Stucco", "#FFFAF2", "sunset"),
    ("Verde Palmeira", "#1F8A5B", "sunset"),
    ("Rosa Neon", "#FF2D95", "night"),
    ("Ciano (Neon Accent)", "#00E5FF", "night"),
    ("Azul-petróleo (Ocean Teal)", "#00B5AD", "night"),
    ("Azul Piscina (Pool Aqua)", "#5CE1E6", "night"),
    ("Violeta", "#7B2CBF", "night"),
    ("Roxo Profundo", "#2B1055", "night"),
    ("Azul da Noite (Night Navy)", "#141B4D", "night"),
];

fn default_background_overlay_color() -> String { DEFAULT_BACKGROUND_OVERLAY_COLOR.to_string() }
fn default_background_overlay_opacity() -> u8 { DEFAULT_BACKGROUND_OVERLAY_OPACITY }

fn supported_background_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| SUPPORTED_BACKGROUND_EXTENSIONS.iter().any(|supported| extension.eq_ignore_ascii_case(supported)))
        .unwrap_or(false)
}

/// Converte #RRGGBB (ou RRGGBB) em RGB sem aceitar valores parciais ou ambíguos.
fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let value = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) { return None; }
    Some([
        u8::from_str_radix(&value[0..2], 16).ok()?,
        u8::from_str_radix(&value[2..4], 16).ok()?,
        u8::from_str_radix(&value[4..6], 16).ok()?,
    ])
}

fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn background_overlay_color(config: &UserConfig) -> Option<egui::Color32> {
    if !config.background_overlay_enabled { return None; }
    let [r, g, b] = parse_hex_rgb(&config.background_overlay_color)
        .or_else(|| parse_hex_rgb(DEFAULT_BACKGROUND_OVERLAY_COLOR))?;
    let alpha = ((config.background_overlay_opacity.min(100) as u16 * 255 + 50) / 100) as u8;
    if alpha == 0 { None } else { Some(egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)) }
}

/// Decodifica PNG, JPEG, WebP, BMP, GIF (primeiro quadro), TIFF, ICO, TGA, QOI e PNM, com limites.
/// A textura é reduzida proporcionalmente para no máximo 3840x2160.
fn decode_background_image(path: &Path, base_rgb: [u8; 3]) -> Result<egui::ColorImage> {
    const MAX_FILE_BYTES: u64 = 24 * 1024 * 1024;
    const MAX_SOURCE_DIMENSION: u32 = 8192;
    const MAX_SOURCE_PIXELS: u64 = 24_000_000;
    const MAX_OUTPUT_WIDTH: u32 = 3840;
    const MAX_OUTPUT_HEIGHT: u32 = 2160;

    let metadata = fs::metadata(path)
        .with_context(|| format!("Não foi possível acessar a imagem {}.", path.display()))?;
    if !metadata.is_file() { bail!("O caminho selecionado não é um arquivo."); }
    if metadata.len() > MAX_FILE_BYTES { bail!("A imagem excede o limite de 24 MB. Escolha um arquivo menor."); }
    if !supported_background_extension(path) {
        bail!("Formato não suportado. Use PNG, JPG/JPEG, WebP, BMP, GIF, TIFF, ICO, TGA, QOI ou PNM.");
    }

    // Lê apenas o cabeçalho primeiro: rejeita dimensões excessivas antes de alocar a imagem decodificada.
    let (width, height) = image::ImageReader::open(path)
        .with_context(|| format!("Não foi possível abrir {}.", path.display()))?
        .with_guessed_format()
        .context("Não foi possível identificar o formato da imagem.")?
        .into_dimensions()
        .with_context(|| format!("Não foi possível ler as dimensões da imagem {}.", path.display()))?;
    let source_pixels = width as u64 * height as u64;
    if width == 0 || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || source_pixels > MAX_SOURCE_PIXELS
    {
        bail!("Dimensões de imagem não suportadas. O limite de origem é 8192 × 8192 pixels e 24 megapixels.");
    }

    let decoded = image::ImageReader::open(path)
        .with_context(|| format!("Não foi possível reabrir {}.", path.display()))?
        .with_guessed_format()
        .context("Não foi possível identificar novamente o formato da imagem.")?
        .decode()
        .with_context(|| format!("Não foi possível decodificar a imagem {}. Verifique se o arquivo não está corrompido.", path.display()))?;
    if decoded.width() != width || decoded.height() != height {
        bail!("O cabeçalho e a imagem decodificada informaram dimensões diferentes.");
    }

    let scale = (MAX_OUTPUT_WIDTH as f32 / width as f32)
        .min(MAX_OUTPUT_HEIGHT as f32 / height as f32)
        .min(1.0);
    let out_width = ((width as f32 * scale).round() as u32).max(1);
    let out_height = ((height as f32 * scale).round() as u32).max(1);
    let source = decoded.to_rgba8();
    let resized = if out_width != width || out_height != height {
        image::imageops::resize(&source, out_width, out_height, image::imageops::FilterType::Lanczos3)
    } else {
        source
    };
    let mut rgba = resized.into_raw();

    // Flatten alpha em pixels opacos sobre a cor base do tema. A tonalidade personalizada
    // é desenhada depois pelo Painter, permitindo mudar cor e opacidade sem recarregar a imagem.
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = pixel[3] as u16;
        for channel in 0..3 {
            pixel[channel] = ((pixel[channel] as u16 * alpha
                + base_rgb[channel] as u16 * (255 - alpha) + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }

    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [out_width as usize, out_height as usize],
        &rgba,
    ))
}

/// Cor base no tema escuro. A paleta clara usa #EEEEEE como superfície da janela.
const BACKGROUND_BASE_RGB: [u8; 3] = [0, 0, 0];
const LIGHT_FADE_RGB: [u8; 3] = [255, 255, 255];
/// Fundo sólido usado para compor pixels transparentes e a janela sem imagem.
fn background_base_rgb(dark: bool) -> [u8; 3] {
    let color = style::home_canvas_background(dark);
    [color.r(), color.g(), color.b()]
}

/// Cor do fade superior/inferior e da barra de título nativa.
fn fade_rgb(dark: bool) -> [u8; 3] {
    if dark { BACKGROUND_BASE_RGB } else { LIGHT_FADE_RGB }
}

/// Raio relativo do brilho da Aurora (1.0 = tamanho de referência). Menor = brilho mais concentrado
/// no canto superior direito.
const AURORA_RADIUS: f32 = 0.62;
/// Foco ligeiramente além do canto superior direito para a luz continuar visível
/// na curva arredondada de recorte da janela, em vez de terminar antes da borda.
const AURORA_CENTER: (f32, f32) = (1.025, -0.025);
/// Semieixos de referência da mancha (fração da largura/altura; 0,46 × 4/3 ≈ 0,60 mantém o círculo).
const AURORA_RADIUS_X: f32 = 0.46;
const AURORA_RADIUS_Y: f32 = 0.60;
/// Alfa máximo (0–1) no foco. O canto precisa receber a sobreposição, não apenas a área interna.
const AURORA_PEAK_ALPHA: f32 = 0.82;

/// Gera o brilho Aurora como camada **translúcida** (sem fundo): uma única mancha verde, bem
/// suave e de raio reduzido, presa ao canto superior direito. Pintada por cima do fundo (cor base
/// ou imagem), nunca no lugar dele. Fora do raio o alfa é exatamente zero.
fn make_aurora_overlay(width: usize, height: usize) -> egui::ColorImage {
    let mut pixels = Vec::with_capacity(width * height);
    let cyan = [0.0_f32, 235.0, 190.0];
    let deep_green = [0.0_f32, 118.0, 92.0];
    let smoothstep = |edge0: f32, edge1: f32, value: f32| {
        let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for y in 0..height {
        let ny = y as f32 / (height.saturating_sub(1).max(1)) as f32;
        for x in 0..width {
            let nx = x as f32 / (width.saturating_sub(1).max(1)) as f32;
            let dx = (nx - AURORA_CENTER.0) / (AURORA_RADIUS_X * AURORA_RADIUS);
            let dy = (ny - AURORA_CENTER.1) / (AURORA_RADIUS_Y * AURORA_RADIUS);
            let distance = (dx * dx + dy * dy).sqrt();
            // Queda suave e sem borda: 1 no canto, 0 em `distance >= 1`.
            let falloff = (1.0 - smoothstep(0.0, 1.0, distance)).powf(2.0);
            let alpha_f = falloff * AURORA_PEAK_ALPHA;
            let tone = smoothstep(0.0, 0.9, distance);
            if alpha_f <= 0.0 {
                pixels.push(egui::Color32::TRANSPARENT);
                continue;
            }
            // O verde predomina na mancha e todos os canais RGB são pré-multiplicados
            // pelo mesmo alfa enviado ao compositor (sem transparência inconsistente).
            let channel = |index: usize| {
                let color = cyan[index] + (deep_green[index] - cyan[index]) * tone;
                (color * alpha_f).round().clamp(0.0, 255.0) as u8
            };
            let alpha = (alpha_f * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels.push(egui::Color32::from_rgba_premultiplied(
                channel(0), channel(1), channel(2), alpha,
            ));
        }
    }
    egui::ColorImage { size: [width, height], pixels }
}

// ═══════════════════════ AJUSTES DO FADE DE FUNDO (0.0 a 1.0 = 0% a 100%) ════════════════════
// Tradução do CSS `linear-gradient(to bottom, cor 0%, cor 40%, transparent 100%)`.
// A cor é definida dinamicamente pelo tema: #000000 no escuro e branco no claro.
/// Opacidade do fade no patamar (1.0 = cobre totalmente a imagem). Menor = mais transparente.
const FADE_TOP_OPACITY: f32 = 1.0;
const FADE_BOTTOM_OPACITY: f32 = 1.0;
/// Altura de cada fade, como fração da altura da janela (0.32 = 32%).
const FADE_TOP_HEIGHT: f32 = 0.32;
const FADE_BOTTOM_HEIGHT: f32 = 0.20;
/// Até onde vai o patamar sólido, como fração da altura do fade (0.40 = os 40% do CSS).
const FADE_PLATEAU: f32 = 0.40;
// Linhas verticais finas do `::before` do CSS (background-size 50px, máscara até 70%). Desligadas
// por padrão: mude `FADE_GRID_ENABLED` para `true` para ligá-las.
const FADE_GRID_ENABLED: bool = false;
/// Distância entre as linhas, em pontos.
const FADE_GRID_SPACING: f32 = 50.0;
/// Opacidade das linhas na borda (a máscara as apaga até `FADE_GRID_REACH`).
const FADE_GRID_OPACITY: f32 = 0.10;
const FADE_GRID_RGB: [u8; 3] = [204, 204, 204];
/// Fração da altura do fade em que as linhas já sumiram (0.70 = 70% do CSS).
const FADE_GRID_REACH: f32 = 0.70;

/// Fade estilo CSS: opaco na borda até `FADE_PLATEAU` da altura e, dali, queda linear até
/// transparente. `from_top` escolhe se a borda sólida é o topo ou a base; `rgb` vem do tema ativo.
fn paint_eased_fade(painter: &egui::Painter, rect: egui::Rect, peak_opacity: f32, from_top: bool, rgb: [u8; 3]) {
    if !rect.is_positive() { return; }
    let [r, g, b] = rgb;
    let plateau = FADE_PLATEAU.clamp(0.0, 0.99);
    let color_at = |opacity: f32| egui::Color32::from_rgba_unmultiplied(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    let y_at = |t: f32| if from_top { rect.top() + rect.height() * t } else { rect.bottom() - rect.height() * t };
    let peak = peak_opacity.clamp(0.0, 1.0);
    // Três paradas, como no CSS; a interpolação linear fica por conta da GPU.
    let stops = [(0.0_f32, peak), (plateau, peak), (1.0, 0.0)];
    let mut mesh = egui::Mesh::default();
    for (index, (t, opacity)) in stops.iter().enumerate() {
        let y = y_at(*t);
        let color = color_at(*opacity);
        mesh.colored_vertex(egui::pos2(rect.left(), y), color);
        mesh.colored_vertex(egui::pos2(rect.right(), y), color);
        if index > 0 {
            let i = (index * 2) as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i + 1, i);
        }
    }
    painter.add(egui::Shape::mesh(mesh));

    if FADE_GRID_ENABLED && peak > 0.0 {
        let [gr, gg, gb] = FADE_GRID_RGB;
        let strong = egui::Color32::from_rgba_unmultiplied(gr, gg, gb, (FADE_GRID_OPACITY.clamp(0.0, 1.0) * 255.0).round() as u8);
        let gone = egui::Color32::from_rgba_unmultiplied(gr, gg, gb, 0);
        let (y0, y1) = (y_at(0.0), y_at(FADE_GRID_REACH.clamp(0.05, 1.0)));
        let mut x = rect.left().round() + 0.5;
        let mut grid = egui::Mesh::default();
        while x < rect.right() {
            let base = grid.vertices.len() as u32;
            grid.colored_vertex(egui::pos2(x - 0.5, y0), strong);
            grid.colored_vertex(egui::pos2(x + 0.5, y0), strong);
            grid.colored_vertex(egui::pos2(x - 0.5, y1), gone);
            grid.colored_vertex(egui::pos2(x + 0.5, y1), gone);
            grid.add_triangle(base, base + 1, base + 2);
            grid.add_triangle(base + 1, base + 3, base + 2);
            x += FADE_GRID_SPACING.max(4.0);
        }
        painter.add(egui::Shape::mesh(grid));
    }
}

/// Fundo do aplicativo:
/// - Imagem personalizada: preenchimento "cover" sem distorção, overlay configurável e fades
///   superior/inferior. A Aurora procedural e a vinheta são desativadas nessa condição.
/// - Sem imagem personalizada: cor base e Aurora procedural padrão.
///
/// O desfoque dos cartões reutiliza a textura base e recebe a mesma camada de overlay na pintura.
#[derive(Default)]
struct AuroraBackground {
    aurora_texture: Option<egui::TextureHandle>,
    custom_image: Option<(PathBuf, egui::TextureHandle)>,
}

impl AuroraBackground {
    const WIDTH: usize = 800;
    const HEIGHT: usize = 600;

    fn set_custom_image(&mut self, ctx: &egui::Context, path: &Path, base_rgb: [u8; 3]) -> Result<()> {
        let image = decode_background_image(path, base_rgb)?;
        let texture = ctx.load_texture(
            "runnerauto-custom-background",
            image,
            egui::TextureOptions::LINEAR,
        );
        self.custom_image = Some((path.to_path_buf(), texture));
        Ok(())
    }

    fn clear_custom_image(&mut self) {
        self.custom_image = None;
    }



    fn has_custom_image(&self) -> bool {
        self.custom_image.is_some()
    }

    /// Imagens personalizadas substituem a Aurora; sem imagem, a Fundo padrão fica ativa.
    fn aurora_strength(&self) -> f32 {
        if self.has_custom_image() { 0.0 } else { 1.0 }
    }

    /// Parte da imagem (UV) que aparece na janela: preenche a tela cortando o excesso no centro.
    fn cover_uv(image_size: egui::Vec2, screen: egui::Rect) -> egui::Rect {
        let viewport_aspect = (screen.width() / screen.height().max(1.0)).max(0.01);
        let image_aspect = (image_size.x / image_size.y.max(1.0)).max(0.01);
        if image_aspect > viewport_aspect {
            let visible_width = viewport_aspect / image_aspect;
            let x_margin = (1.0 - visible_width) * 0.5;
            egui::Rect::from_min_max(egui::pos2(x_margin, 0.0), egui::pos2(1.0 - x_margin, 1.0))
        } else {
            let visible_height = image_aspect / viewport_aspect;
            let y_margin = (1.0 - visible_height) * 0.5;
            egui::Rect::from_min_max(egui::pos2(0.0, y_margin), egui::pos2(1.0, 1.0 - y_margin))
        }
    }


    /// Replays the existing wallpaper under the edge gradient, rather than painting a
    /// solid rectangle over a custom image. The layer weights preserve the underlying
    /// image, its dim/overlay and the vertical fades at full mask opacity.
    fn paint_gallery_edge_mask(
        &self,
        painter: &egui::Painter,
        viewport: egui::Rect,
        screen: egui::Rect,
        dark: bool,
        overlay: Option<egui::Color32>,
    ) {
        let Some((_, texture)) = self.custom_image.as_ref() else { return; };
        if !viewport.is_positive() || !screen.is_positive() { return; }
        let uv = Self::cover_uv(texture.size_vec2(), screen);
        let [r, g, b] = fade_rgb(dark);
        let tint = overlay.unwrap_or(egui::Color32::TRANSPARENT);
        let dim = egui::Color32::from_black_alpha(style::BACKDROP_DIM);
        let fade = |y: f32, from_top: bool| {
            let (height, peak, distance) = if from_top {
                (FADE_TOP_HEIGHT, FADE_TOP_OPACITY, y - screen.top())
            } else {
                (FADE_BOTTOM_HEIGHT, FADE_BOTTOM_OPACITY, screen.bottom() - y)
            };
            let t = distance / (screen.height() * height).max(1.0);
            let amount = if t <= FADE_PLATEAU { 1.0 } else { ((1.0 - t) / (1.0 - FADE_PLATEAU)).clamp(0.0, 1.0) };
            egui::Color32::from_rgba_unmultiplied(r, g, b, (255.0 * peak * amount).round() as u8)
        };
        // A single continuous mesh avoids seams between separate strips.
        if let Some(base) = style::horizontal_edge_fade_mesh(viewport, egui::Color32::WHITE, style::GALLERY_WALLPAPER_FADE_STRENGTH * 0.68) {
            for layer in 0..5 {
                let mut mesh = base.clone();
                if layer == 0 { mesh.texture_id = texture.id(); }
                for vertex in &mut mesh.vertices {
                    let mask = vertex.color.a() as f32 / 255.0;
                    let colors = [egui::Color32::WHITE, dim, tint, fade(vertex.pos.y, true), fade(vertex.pos.y, false)];
                    let mut remaining = 1.0;
                    let mut weights = [0.0_f32; 5];
                    for j in (0..5).rev() {
                        let alpha = colors[j].a() as f32 / 255.0;
                        weights[j] = alpha * remaining;
                        remaining *= 1.0 - alpha;
                    }
                    let later: f32 = weights[layer + 1..].iter().sum();
                    let denominator = 1.0 - mask * later;
                    let alpha = if denominator > 0.0001 { mask * weights[layer] / denominator } else { 0.0 };
                    let original_alpha = colors[layer].a() as f32 / 255.0;
                    vertex.color = if original_alpha > 0.0 {
                        colors[layer].gamma_multiply((alpha / original_alpha).clamp(0.0, 1.0))
                    } else { egui::Color32::TRANSPARENT };
                    if layer == 0 {
                        let x = (vertex.pos.x - screen.left()) / screen.width();
                        let y = (vertex.pos.y - screen.top()) / screen.height();
                        vertex.uv = egui::pos2(uv.left() + x * uv.width(), uv.top() + y * uv.height());
                    }
                }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }

    fn ensure_aurora_texture(&mut self, ctx: &egui::Context) {
        if self.aurora_texture.is_none() {
            self.aurora_texture = Some(ctx.load_texture(
                "runnerauto-aurora-overlay",
                make_aurora_overlay(Self::WIDTH, Self::HEIGHT),
                egui::TextureOptions::LINEAR,
            ));
        }
    }

    /// Compõe o fundo diretamente no Painter da camada Background.
    ///
    /// A pintura não cria widgets, respostas ou regiões de interação: mouse, hover e cliques
    /// continuam sendo tratados exclusivamente pelos painéis e controles desenhados depois.
    /// Ordem visual dentro desta camada: imagem/cor base -> overlay configurável -> fades do
    /// topo/rodapé. A Aurora só é desenhada no fundo padrão, sem imagem própria.
    /// Os painéis egui são compostos em camadas superiores.
    fn draw(&mut self, ctx: &egui::Context, dark: bool, overlay: Option<egui::Color32>) {
        let has_custom_image = self.custom_image.is_some();
        if !has_custom_image {
            self.ensure_aurora_texture(ctx);
        }
        let screen_rect = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let base_rgb = background_base_rgb(dark);
        let fade_color = fade_rgb(dark);

        if let Some((_, texture)) = self.custom_image.as_ref() {
            let uv = Self::cover_uv(texture.size_vec2(), screen_rect);
            // 1. Imagem personalizada opaca, na base da composição.
            painter.image(texture.id(), screen_rect, uv, egui::Color32::WHITE);
            painter.rect_filled(
                screen_rect,
                egui::Rounding::ZERO,
                egui::Color32::from_black_alpha(style::BACKDROP_DIM),
            );
            if let Some(overlay_color) = overlay {
                painter.rect_filled(screen_rect, egui::Rounding::ZERO, overlay_color);
            }

        } else {
            let [r, g, b] = base_rgb;
            painter.rect_filled(
                screen_rect,
                egui::Rounding::ZERO,
                egui::Color32::from_rgb(r, g, b),
            );
        }

        // O efeito Aurora não é aplicado sobre imagens personalizadas. O overlay configurável
        // é pintado apenas na composição do fundo.
        if !has_custom_image {
            if let Some(texture) = self.aurora_texture.as_ref() {
                let alpha = (self.aurora_strength().clamp(0.0, 1.0) * 255.0).round() as u8;
                painter.image(
                    texture.id(),
                    screen_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::from_white_alpha(alpha),
                );
            }
        }

        // Fades fixos do topo e do rodapé. São as últimas pinturas do fundo, nunca uma
        // camada de primeiro plano: textos, menus e botões são desenhados acima em Order::Middle.
        if has_custom_image {
            let top_height = screen_rect.height() * FADE_TOP_HEIGHT;
            paint_eased_fade(
                &painter,
                egui::Rect::from_min_size(
                    screen_rect.min,
                    egui::vec2(screen_rect.width(), top_height),
                ),
                FADE_TOP_OPACITY,
                true,
                fade_color,
            );

            let bottom_height = screen_rect.height() * FADE_BOTTOM_HEIGHT;
            paint_eased_fade(
                &painter,
                egui::Rect::from_min_max(
                    egui::pos2(screen_rect.left(), screen_rect.bottom() - bottom_height),
                    screen_rect.max,
                ),
                FADE_BOTTOM_OPACITY,
                false,
                fade_color,
            );
        }
    }
}

struct RunnerAutoApp {
    recovery: Option<Box<recovery::Prompt>>,
    storage_page: storage_page::State,
    app_update: app_update::State,
    setup_wizard: Option<setup_wizard::Wizard>,
    quick_guide_open: bool,
    guide_manual: bool,
    guide_visible: bool,
    aurora_background: AuroraBackground,
    card_textures: HashMap<HomeProjectCard, egui::TextureHandle>,
    card_texture_order: VecDeque<HomeProjectCard>,
    config: UserConfig,
    pal: Palette,
    progress: Option<f32>,
    installing: bool,
    operation: Operation,
    removing_id: Option<String>,
    #[cfg(target_os="linux")] pengvin_activity: Option<(std::time::Instant, String)>,
    install_steps: Vec<(InstallStage, bool)>,
    gpu: GpuInfo,
    larp_amd_releases: Vec<GithubRelease>,
    larp_zero_releases: Vec<GithubRelease>,
    larp_city_releases: Vec<GithubRelease>,
    larp_neo_releases: Vec<GithubRelease>,
    minixs_releases: Vec<GithubRelease>,
    vodka_releases: Vec<GithubRelease>,
    vodka_rdna_releases: Vec<GithubRelease>,
    sherex_releases: Vec<GithubRelease>,
    jaxe_releases: Vec<GithubRelease>,
    radeon_city_releases: Vec<GithubRelease>,
    clancy_releases: Vec<GithubRelease>,
    stiven_releases: Vec<GithubRelease>,
    kovak_releases: Vec<GithubRelease>,
    shadder_releases: Vec<GithubRelease>,
    larp_more_better_releases: Vec<GithubRelease>,
    victory_bogdy_releases: Vec<GithubRelease>,
    engine_release_errors: HashMap<HomeProjectCard, String>,
    catalog_release_errors: HashMap<ProjectKind, String>,
    engine_releases_loaded: HashSet<HomeProjectCard>,
    selected_engine_tags: HashMap<HomeProjectCard, String>,
    selected_project: ProjectKind,
    selected_home_project: HomeProjectCard,
    selected_release_tag: String,
    screen: Screen,
    preferences_tab: PreferencesTab,
    kofi_opening: bool,
    status: String,
    working: bool,
    catalog_loaded: bool,
    /// Consulta do catálogo em andamento; separada de `working` para não bloquear ações locais.
    catalog_fetching: bool,
    catalog_larp_pending: bool,
    catalog_engine_pending: HashSet<HomeProjectCard>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    uninstall_dialog: Option<LibraryTarget>,
    pengvin_removal: Option<PathBuf>,
    removal: removal::Options,
    import_dialog: Option<PendingSave>,
    preset_import_dialog: Option<PendingPresetImport>,
    port_bundle_import_dialog: Option<PendingPortBundleImport>,
    /// Chaves estáveis dos cartões selecionados na Biblioteca Local (não são persistidas).
    selected_port_keys: HashSet<String>,
    locator: game_locator::Locator,
    library_selected: String,
    library_query: String,
    library_search_open: bool,
    pending_focus_library_search: bool,
    library_presets_open: bool,
    library_scan: Option<Instant>,
    play_dialog: Option<PlayDialog>,
    cache_dialog: Option<CacheDialog>,
    install_location_dialog: Option<InstallLocationDialog>,
    rollback_dialog: Option<rollback::Dialog>,
    rollback_in_progress: bool,
    restore_started: Option<Instant>,
    pending_activation: Option<(ExternalEngineInstallation,ExternalEngineInstallation)>,
    restored_at: Option<Instant>,
    operation_target: String,
    reset_settings_dialog: bool,
    settings_editor: Option<SettingsEditor>,
    /// Registro da instalação externa atualmente aberta na página Configurações do Jogo.
    pub(crate) external_settings_record: Option<ExternalEngineInstallation>,
    /// Tela de origem para que Voltar preserve o contexto de navegação.
    external_settings_return_screen: Screen,
    /// Aba SHADDER (0..=4) ou subseção do adaptador externo.
    external_settings_tab: usize,
    vodka_settings_filter: String,
    has_saves: HashMap<String, bool>,
    saves_checked: Instant,
    disk: Option<project_usage::Usage>,
    disk_project: Option<HomeProjectCard>,
    disk_checked: Instant,
    disk_dirty: bool,
    disk_scanning: bool,
    process_scan_checked: Instant,
    locale: UiLocale,
    /// Texto temporário do seletor hexadecimal (permite digitação parcial sem perder o foco).
    background_overlay_hex_edit: String,
    /// Último código de erro já notificado (`RA-*`), para não repetir o mesmo aviso.
    last_error_snapshot: Option<String>,
    notifications: NotificationLedger,
    show_notifications: bool,
    /// Conectividade local/remote; controla quais consultas são permitidas.
    connection: ConnectionMonitor,
    /// Aviso de "sem conexão" já emitido, para não repetir a cada tentativa.
    offline_notified: bool,
    external_game_pid: Option<u32>,
    /// Chave da instalação responsável pela sessão atual (LARP ID ou chave do motor externo).
    /// Evita que os estados EXECUTANDO/EM USO sejam atribuídos ao cartão errado.
    active_game_session_key: Option<String>,
    /// Uma chamada externa de lançamento está em preparação em uma thread de trabalho.
    game_launch_pending: bool,
    save_session: Option<Installation>,
    #[cfg(target_os="linux")]
    pengvin_child: Option<pengvin_runtime::Job>,
    #[cfg(target_os="linux")] proton_capture: Option<monitor::linux::Capture>,
    fps: monitor::Monitor,
    save_monitor: Option<save_monitor::Monitor>,
    save_jobs: Vec<thread::JoinHandle<()>>,
    /// Impede comandos duplicados e impede que o monitor reative a sessão durante PARAR.
    stopping_game: bool,
    /// Marca encerramento iniciado pelo usuário até a sessão ser totalmente reconciliada.
    /// Evita que um launcher que saia alguns frames depois gere um falso erro de inicialização.
    game_stop_requested: bool,
    /// PID cuja saída está sendo aguardada pelo sistema operacional.
    watched_game_pid: Option<u32>,
    /// O processo do RunnerAuto fica em prioridade de segundo plano enquanto o jogo roda.
    background_mode_active: bool,
    game_resources: smart_game_mode::ResourcePolicy,
    hidden_frame_pacer: smart_game_mode::HiddenFramePacer,
    last_game_action_at: Option<Instant>,
    game_launch_watch_until: Option<Instant>,
    game_started: Option<Instant>,
    game_log: Option<PathBuf>,
    pipeline_installation_id: Option<String>,
    pipeline_log_offsets: Vec<(PathBuf, u64)>,
    pipeline_completion_notified: bool,
    pipeline_check_at: Instant,
    error_dialog: Option<String>,
    retry_action: Option<RetryAction>,
    highlight_game_folder: bool,
    show_release_notes: bool,
    game_process: Option<Child>,
    /// PID do launcher oficial Kovak/SHADDER, usado somente como raiz confiável da árvore de processos.
    native_launcher_root_pid: Option<u32>,
    game_process_name: Option<String>,
    minimize_after_game_launch: bool,
#[cfg(windows)]
    tray_actions_tx: Sender<TrayAction>,
#[cfg(windows)]
    tray_actions_rx: Receiver<TrayAction>,
    tray_stop_tx: Option<Sender<()>>,
    confirm_reset: Option<ResetKind>,
    exit_from_tray: bool,
    hidden_to_tray: bool,
    edge_dock: edge_docking::Controller,
    /// Auditoria de responsividade: mostra a largura real da área central e o breakpoints escolhido.
    layout_debug: bool,
    layout_metrics: LayoutMetrics,
    home_layout: HomeLayout,
    /// Coluna da Home em desenho (0 = Versões, 1 = Perfil, 2 = Hardware).
    home_col_slot: usize,
    /// Altura natural do conteúdo de cada coluna neste quadro.
    home_nat: [f32; 3],
    /// Altura mínima aplicada às colunas para que as três fiquem do mesmo tamanho.
    home_eq_height: f32,
    /// Posição horizontal efetivamente exibida pela galeria de projetos.
    project_gallery_scroll_offset: f32,
    carousel: home_carousel::State,
    /// Destino da rolagem; separado do offset atual para permitir transições suaves.
    project_gallery_target_offset: f32,
    storage_open: bool,
    project_filter: u8, // 0 todos, 1 AMD, 2 NVIDIA
    project_filter_vram_gb: Option<u8>,
    project_filter_ram_gb: Option<u8>,
    project_filter_documented_only: bool,
    project_filter_panel_open: bool,
    /// Posição inicial usada para calcular o deslocamento do gesto atual.
    project_gallery_drag_start_offset: f32,
    /// Posição X do ponteiro quando o botão esquerdo foi pressionado na galeria.
    project_gallery_pointer_start_x: Option<f32>,
    /// Impede que um gesto de arraste seja interpretado como clique de seleção.
    project_gallery_drag_moved: bool,
    /// Limite de rolagem calculado conforme a largura da janela.
    project_gallery_max_scroll: f32,
    /// Listas recolhíveis da Home.
    /// Opções rápidas lidas do settings.ini: (id da instalação, valores, instante da leitura).
    quick: Option<(String, quick_settings::QuickSettings, Instant)>,
    quick_fps_pending: bool,
}

/// Medidas usadas pelo layout da tela inicial, registradas a cada repaint para a auditoria.
#[derive(Clone, Copy, Default)]
struct LayoutMetrics {
    content_width: f32,
    columns: u8,
    column_width: f32,
    gap: f32,
}

/// Decisão de layout da tela inicial, lida pelos componentes das colunas.
#[derive(Clone, Copy, Default)]
struct HomeLayout {
    col_pad: f32,
    columns: u8,
}

trait SessionHint {
    fn session_hint(self, app: &RunnerAutoApp) -> Self;
}
impl SessionHint for egui::Response {
    fn session_hint(self, app: &RunnerAutoApp) -> Self {
        if app.game_workload_active() {
            self.on_hover_text(app.game_lock_hint()).on_disabled_hover_text(app.game_lock_hint())
        } else { self }
    }
}

#[derive(Clone)]
struct PendingSave {
    id:String,
    source:PathBuf,
    destination:PathBuf,
    storage:Option<bool>,
}

impl RunnerAutoApp {
    pub(crate) fn tr(&self, pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
        i18n::tr(self.locale, pt, en, es)
    }

    /// Resolves a canonical source string from the complete embedded locale catalog.
    /// It is used for UI metadata and pages that do not have PT/EN/ES triples.
    pub(crate) fn tr_source(&self, source: &str) -> String {
        if source.contains('.') || source.contains('{') || source.contains(':') || source.contains('?') {
            i18n::ui_text(self.locale, source)
        } else {
            i18n::translate_source(self.locale, source).unwrap_or_else(|| source.to_owned())
        }
    }

    /// A central registra apenas eventos relevantes. O `status` da barra inferior muda com ações
    /// comuns de uso (selecionar projeto, navegar, mudar uma opção) e não entra aqui.
    fn capture_error_notification(&mut self) {
        if self.error_dialog == self.last_error_snapshot {
            return;
        }
        self.last_error_snapshot = self.error_dialog.clone();
        if let Some(message) = self.error_dialog.clone() {
            self.notify_error(&message);
        }
    }

    /// Resumo localizado. O diálogo preserva os detalhes técnicos.
    fn notify_error(&mut self, message: &str) {
        self.notifications.push(NotificationKind::Error, notifications::error_summary(self.locale, message));
    }

    /// Falha de rede é um aviso discreto, não uma tela de bloqueio: nada das funções locais para.
    fn note_offline(&mut self) {
        self.connection.note_remote_failure(Instant::now());
        if !self.offline_notified {
            self.offline_notified = true;
            self.notifications.push(NotificationKind::Warning, self.tr(
                "Sem conexão: consultas remotas pausadas. A biblioteca instalada continua disponível.",
                "No connection: remote checks paused. The installed library stays available.",
                "Sin conexión: consultas remotas pausadas. La biblioteca instalada sigue disponible.",
            ));
        }
        self.status = self.tr(
            "Offline: usando dados locais instalados.",
            "Offline: using installed local data.",
            "Sin conexión: usando datos locales instalados.",
        )
        .to_string();
    }

    /// Sondagem de conectividade em background; nunca bloqueia a interface.
    fn tick_connection(&mut self) {
        if self.game_workload_active() { return; }
        if !self.connection.needs_probe() {
            return;
        }
        self.connection.begin_probe();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkerEvent::ConnectionProbed(connectivity::probe(USER_AGENT)));
        });
    }

    /// A conexão voltou: atualiza o estado visual, sem iniciar consultas de versão.
    fn note_connection_recovered(&mut self) {
        if !self.connection.just_recovered() {
            return;
        }
        self.offline_notified = false;
        self.status = self.tr(
            "Conexão restabelecida. Nenhuma versão foi consultada; use \"Verificar updates\" para atualizar o catálogo.",
            "Connection restored. No versions were checked; use \"Check updates\" to refresh the catalog.",
            "Conexión restablecida. No se consultaron versiones; use \"Buscar actualizaciones\" para actualizar el catálogo.",
        )
        .to_string();
    }

    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_ctx(&cc.egui_ctx)
    }

    fn new_with_ctx(egui_ctx: &egui::Context) -> Self {
        Self::new_with_config(egui_ctx, load_config(), true)
    }

    fn new_with_config(egui_ctx: &egui::Context, mut config: UserConfig, bootstrap: bool) -> Self {
        egui_ctx.set_zoom_factor(1.0);
        if parse_hex_rgb(&config.background_overlay_color).is_none() {
            config.background_overlay_color = default_background_overlay_color();
        }
        config.background_overlay_opacity = config.background_overlay_opacity.min(100);
        APP_ICON_THEME_DARK.store((config.theme == ThemeMode::Dark) as usize, std::sync::atomic::Ordering::Release);
        ops::ensure_ids(&mut config);
        let detected_gpu = if bootstrap { detect_gpu() } else { GpuInfo { vendor: GpuVendor::Amd, names: vec!["AMD Radeon RX 6800".to_string()] } };
        let wizard_pending = bootstrap && !config.setup_completed
            && config.game_root_dir.as_deref().and_then(setup_wizard::validate).is_none();
        // Antes de concluir o assistente, o primeiro uso deve ser somente leitura.
        // Não criar C:\Games\RunnerAuto nem %APPDATA%\RunnerAuto ao abrir o executável.
        let root_layout_error = if wizard_pending {
            None
        } else {
        let case_error = storage_layout::migrate_roots(&mut config).err();
        #[cfg(target_os="linux")]
        if !config.pengvin.skip_detection && !config.pengvin.executable.as_deref().is_some_and(|p|pengvin::check_binary(p).is_ok()) {
            config.pengvin.executable=pengvin_install::detect(&config.install_root);
        }
        #[cfg(target_os="linux")]
        if let Some(p)=config.pengvin.executable.as_ref(){ let _=pengvin_install::expose(&config.install_root,p); }
        sdk_cache::recover_orphan(&config.install_root);
        prune_legacy_empty_project_folders(&config.install_root);
        // Only migrate existing secondary libraries. Never create a missing drive.
        let mut backup_roots = HashSet::new();
        for root in config.installations.iter().map(|r| r.install_root.as_path())
            .chain(config.external_engine_installations.iter().filter(|r| !r.linked)
                .map(|r| storage_layout::engine_root(&config.install_root, r))) {
            if root == config.install_root.as_path() || !backup_roots.insert(root) || !is_plain_layout_directory(root) { continue; }
            if ["Backup-Save", "Backup-Preset", "Backups"].iter().any(|name| is_plain_layout_directory(&root.join(name))) {
                if let Err(error) = storage_layout::prepare_backups(root) {
                    eprintln!("RunnerAuto [{}]: {error:#}", root.display());
                }
            }
        }
        let root_layout_error = case_error.or_else(|| ensure_runnerauto_layout(&config.install_root).err()).map(|error| {
            format!("RA-FOLDER-001\n{}\n{error:#}", i18n::ui_text(config.language.resolve(),"Could not create the RunnerAuto folders."))
        }).or_else(|| migrate_legacy_port_layout(&config.install_root, &mut config.installations, &mut config.external_engine_installations, detected_gpu.vendor).err().map(|error| {
            format!("RA-FOLDER-002\n{}\n{error:#}", i18n::ui_text(config.language.resolve(),"Could not move older installations to the projects folder. No files were deliberately deleted."))
        }));
        // Registros do settings.json não são prova de instalação: confirma pasta, GPU, port e
        // executável. Em uma migração malsucedida, ao menos elimina referências a arquivos ausentes.
        if root_layout_error.is_none() {
            prune_external_engine_installations(&mut config.external_engine_installations, &config.install_root);
        } else {
            config.external_engine_installations.retain(external_engine_installation_files_exist);
        }
        for discovered in ops::discover_installations(&config.install_root) {
            let already_registered = config.installations.iter().any(|i| i.id == discovered.id || i.path == discovered.path);
            if !already_registered { config.installations.push(discovered); }
        }
        // Keep a deliberately restored version when a newer sibling exists on disk.
        let registered = config.external_engine_installations.clone();
        for discovered in ops::discover_external_engine_installations(&config.install_root) {
            if registered.iter().any(|r| r.project==discovered.project && external_engine_record_gpu(r)==external_engine_record_gpu(&discovered)) {continue;}
            if !config.external_engine_installations.iter().any(|item| item.path == discovered.path) {
                config.external_engine_installations.push(discovered);
            }
        }
        // Um único cartão por motor e GPU: registros antigos de reinstalações ficam deduplicados.
        dedupe_external_engine_installations(&mut config.external_engine_installations, config.active_engine_path.as_deref());
        // Repair incomplete records created before the RDNA folder fix.
        if bootstrap && root_layout_error.is_none() {
            for record in &mut config.external_engine_installations {
                if let Err(err) = sync_managed_game_path(record, config.game_root_dir.as_deref()) {
                    eprintln!("RA-ENGINE-GAME-002: {err:#}");
                }
            }
        }
        // O sistema-alvo é sempre o do computador onde o app roda.
        config.platform = if cfg!(target_os = "linux") { TargetOs::Linux } else { TargetOs::Windows };
        if bootstrap && config.game_root_dir.as_deref().and_then(setup_wizard::validate).is_some() { config.setup_completed = true; }
        if bootstrap { save_config(&config); }
        root_layout_error
        };
        let pal = Palette::for_mode(config.theme);
        let locale = config.language.resolve();
        let background_overlay_hex_edit = config.background_overlay_color.clone();
        style::install_fonts(egui_ctx);
        style::apply_theme(egui_ctx, &pal);

        let (tx, rx) = mpsc::channel();
#[cfg(windows)]
        let (tray_actions_tx, tray_actions_rx) = mpsc::channel();
        let card_textures = HashMap::new();
        let mut aurora_background = AuroraBackground::default();
        if let Some(background_path) = config.background_image.as_deref() {
            if let Err(error) = aurora_background.set_custom_image(egui_ctx, background_path, background_base_rgb(config.theme == ThemeMode::Dark)) {
                eprintln!("RunnerAuto: não foi possível carregar a imagem de fundo: {:#}", error);
                config.background_image = None;
                if bootstrap && !wizard_pending { save_config(&config); }
            }
        }
        let setup_wizard = if bootstrap && !config.setup_completed && config.game_root_dir.as_deref().and_then(setup_wizard::validate).is_none() { Some(setup_wizard::Wizard::new()) } else { None };
        let mut app = Self {
            storage_page: storage_page::State::default(),
            app_update: app_update::State::default(),
            setup_wizard,
            quick_guide_open: bootstrap && config.show_shortcuts_screen,
            guide_manual: false,
            guide_visible: false,
            aurora_background,
            card_textures,
            card_texture_order: VecDeque::new(),
            config,
            pal,
            progress: None,
            installing: false,
            operation: Operation::Install,
            removing_id: None,
            #[cfg(target_os="linux")] pengvin_activity: None,
            install_steps: Vec::new(),
            gpu: detected_gpu,
            larp_amd_releases: Vec::new(),
            larp_zero_releases: Vec::new(),
            larp_city_releases: Vec::new(),
            larp_neo_releases: Vec::new(),
            minixs_releases: Vec::new(),
            vodka_releases: Vec::new(),
            vodka_rdna_releases: Vec::new(),
            sherex_releases: Vec::new(),
            jaxe_releases: Vec::new(),
            radeon_city_releases: Vec::new(),
            clancy_releases: Vec::new(),
            stiven_releases: Vec::new(),
            kovak_releases: Vec::new(),
            shadder_releases: Vec::new(),
            larp_more_better_releases: Vec::new(),
            victory_bogdy_releases: Vec::new(),
            engine_release_errors: HashMap::new(),
            catalog_release_errors: HashMap::new(),
            engine_releases_loaded: HashSet::new(),
            selected_engine_tags: HashMap::new(),
            selected_project: ProjectKind::LarpCity,
            selected_home_project: HomeProjectCard::LarpCity,
            selected_release_tag: String::new(),
            screen: Screen::Home,
            preferences_tab: PreferencesTab::Language,
            kofi_opening: false,
            // Estado inicial offline-safe: as funções locais já estão disponíveis.
            status: i18n::tr(locale,
                "Biblioteca local pronta. Versões verificadas ao abrir ou por solicitação manual.",
                "Local library ready. Versions are checked at startup or on manual request.",
                "Biblioteca local lista. Versiones verificadas al abrir o por solicitud manual.").to_string(),
            working: false,
            catalog_loaded: false,
            catalog_fetching: false,
            catalog_larp_pending: false,
            catalog_engine_pending: HashSet::new(),
            tx,
            rx,
            recovery: None,
            uninstall_dialog: None,
            pengvin_removal: None,
            removal: removal::Options::default(),
            import_dialog: None,
            preset_import_dialog: None,
            port_bundle_import_dialog: None,
            selected_port_keys: HashSet::new(),
            locator: Default::default(),
            library_selected: String::new(),
            library_query: String::new(),
            library_search_open: false,
            pending_focus_library_search: false,
            library_presets_open: false,
            library_scan: None,
            play_dialog: None,
            cache_dialog: None,
            install_location_dialog: None,
            rollback_dialog: None,
            rollback_in_progress: false,
            restore_started: None,
            pending_activation: None,
            restored_at: None,
            operation_target: String::new(),
            reset_settings_dialog: false,
            settings_editor: None,
            external_settings_record: None,
            external_settings_return_screen: Screen::Installed,
            external_settings_tab: 0,
            vodka_settings_filter: String::new(),
            has_saves: HashMap::new(),
            saves_checked: Instant::now(),
            disk: None,
            disk_project: None,
            disk_checked: Instant::now(),
            disk_dirty: false,
            disk_scanning: false,
            process_scan_checked: Instant::now() - Duration::from_secs(5),
            locale,
            background_overlay_hex_edit,
            last_error_snapshot: None,
            notifications: NotificationLedger::default(),
            show_notifications: false,
            connection: ConnectionMonitor::new(),
            offline_notified: false,
            external_game_pid: None,
            active_game_session_key: None,
            game_launch_pending: false,
            save_session: None,
            #[cfg(target_os="linux")]
            pengvin_child: None,
            #[cfg(target_os="linux")] proton_capture: None,
            fps: monitor::Monitor::new(egui_ctx),
            save_monitor: None,
            save_jobs: Vec::new(),
            stopping_game: false,
            game_stop_requested: false,
            watched_game_pid: None,
            background_mode_active: false,
            game_resources: smart_game_mode::ResourcePolicy::default(),
            hidden_frame_pacer: smart_game_mode::HiddenFramePacer::default(),
            last_game_action_at: None,
            game_launch_watch_until: None,
            game_started: None,
            game_log: None,
            pipeline_installation_id: None,
            pipeline_log_offsets: Vec::new(),
            pipeline_completion_notified: false,
            pipeline_check_at: Instant::now(),
            error_dialog: root_layout_error,
            retry_action: None,
            highlight_game_folder: false,
            show_release_notes: false,
            game_process: None,
            native_launcher_root_pid: None,
            game_process_name: None,
            minimize_after_game_launch: false,
#[cfg(windows)]
            tray_actions_tx,
#[cfg(windows)]
            tray_actions_rx,
            tray_stop_tx: None,
            confirm_reset: None,
            exit_from_tray: false,
            hidden_to_tray: false,
            edge_dock: edge_docking::Controller::default(),
            layout_debug: false,
            layout_metrics: LayoutMetrics::default(),
            home_layout: HomeLayout::default(),
            home_col_slot: 0,
            home_nat: [0.0; 3],
            home_eq_height: 0.0,
            project_gallery_scroll_offset: 0.0,
            carousel: Default::default(),
            project_gallery_target_offset: 0.0,
            storage_open: false,
            project_filter: 0,
            project_filter_vram_gb: None,
            project_filter_ram_gb: None,
            project_filter_documented_only: false,
            project_filter_panel_open: false,
            project_gallery_drag_start_offset: 0.0,
            project_gallery_pointer_start_x: None,
            project_gallery_drag_moved: false,
            project_gallery_max_scroll: 0.0,
            quick: None,
            quick_fps_pending: false,
        };
        if !bootstrap { return app; }
        #[cfg(target_os="linux")]
        { app.selected_home_project = HomeProjectCard::PengVIn; }
        #[cfg(target_os = "windows")]
        if app.config.minimize_to_tray {
            app.start_tray(egui_ctx.clone());
        }
        // Limpa uma única vez os registros locais da versão anterior antes de
        // habilitar a recuperação; novas sessões desta build serão preservadas.
        if app.setup_wizard.is_none() && app.error_dialog.is_none() {
            app.fps.initialize_storage(&app.config);
        }
        app.refresh_saves();
        app.refresh_catalog();
        app.start_app_update_check(egui_ctx, app_update::Check::Automatic);
        let startup_game_dirs = app.monitored_game_dirs();
        if let Some(pid) = ops::find_game_process(&startup_game_dirs) {
            app.external_game_pid = Some(pid);
            app.adopt_active_session_key();
            app.ensure_game_exit_watcher(pid, egui_ctx.clone());
            app.status = app.tr("Jogo detectado em execução. Use PARAR para encerrá-lo.", "Running game detected. Use STOP to close it.", "Juego en ejecución detectado. Use DETENER para cerrarlo.").to_string();
            if let Some(index) = app.active_installation_index() {
                let record = app.config.installations[index].clone();
                app.pipeline_installation_id = Some(record.id.clone());
                app.pipeline_log_offsets = ops::play_log_offsets(&record);
                app.pipeline_completion_notified = false;
                app.pipeline_check_at = Instant::now();
            }
            app.process_scan_checked = Instant::now();
        }
        app
    }

    /// Consulta releases na abertura do app ou por solicitação explícita do usuário.
    fn refresh_catalog(&mut self) {
        if self.game_workload_active() { return; }
        if self.catalog_fetching {
            return;
        }
        // Esta função só é chamada na abertura ou por ação explícita do usuário.
        // Mesmo que o último probe tenha marcado a rede como offline, a tentativa manual
        // deve testar a conexão atual em vez de bloquear o clique com estado antigo.
        self.catalog_fetching = true;
        self.catalog_larp_pending = true;
        if self.config.platform == TargetOs::Linux {
            self.catalog_engine_pending = PROTON_PORTS.into_iter().filter(|p|self.external_engine_supported(*p)).collect();
            for card in self.catalog_engine_pending.iter().copied() {
                let tx=self.tx.clone();
                let gpu=self.gpu.vendor;
                thread::spawn(move || {
                    let result=fetch_engine_releases(card,gpu).map_err(|e|format!("{e:#}"));
                    let _=tx.send(WorkerEvent::EngineReleasesLoaded(card,result));
                });
            }
            self.retry_action = Some(RetryAction::CheckCatalog);
            let tx = self.tx.clone();
            thread::spawn(move || {
                let city = fetch_releases(ProjectKind::LarpCity).map_err(|e| format!("{e:#}"));
                let _ = tx.send(WorkerEvent::CatalogLoaded(Ok(vec![]), city, Ok(vec![]), Ok(vec![])));
            });
            return;
        }
        self.catalog_engine_pending = HomeProjectCard::ALL.into_iter().filter(|card| card.is_external_engine()).collect();
        // Keep the last successful catalogue visible during refresh.
        self.retry_action = Some(RetryAction::CheckCatalog);
        self.status = self.tr(
            "Consultando releases oficiais dos projetos...",
            "Checking official project releases...",
            "Consultando releases oficiales de los proyectos...",
        )
        .to_string();
        // Cada origem consulta em sua própria tarefa. Uma API lenta ou indisponível
        // não segura os demais ports nem impede a lista de versões de aparecer.
        let tx_catalog = self.tx.clone();
        thread::spawn(move || {
            let (result_tx, result_rx) = mpsc::channel();
            for project in [ProjectKind::LarpZero, ProjectKind::LarpAmd, ProjectKind::LarpCity, ProjectKind::LarpNeo] {
                let tx = result_tx.clone();
                thread::spawn(move || {
                    let result = fetch_releases(project).map_err(|error| format!("{:#}", error));
                    let _ = tx.send((project, result));
                });
            }
            drop(result_tx);
            let mut amd = Err("Consulta de Larp AMD não finalizada.".to_string());
            let mut zero = Err("Consulta de Larp Zer0 AMD não finalizada.".to_string());
            let mut city = Err("Consulta de LarpCity não finalizada.".to_string());
            let mut neo = Err("Consulta de LarpCity Neo não finalizada.".to_string());
            for (project, result) in result_rx.iter() {
                match project {
                    ProjectKind::LarpAmd => amd = result,
                    ProjectKind::LarpZero => zero = result,
                    ProjectKind::LarpCity => city = result,
                    ProjectKind::LarpNeo => neo = result,
                }
            }
            let _ = tx_catalog.send(WorkerEvent::CatalogLoaded(amd, city, neo, zero));
        });
        let gpu = self.gpu.vendor;
        for card in HomeProjectCard::ALL.into_iter().filter(|card| card.is_external_engine()) {
            let tx = self.tx.clone();
            thread::spawn(move || {
                let releases = fetch_engine_releases(card, gpu).map_err(|e| format!("{:#}", e));
                let _ = tx.send(WorkerEvent::EngineReleasesLoaded(card, releases));
            });
        }

    }

    fn current_releases(&self) -> Vec<ReleaseOption> {
        let raw = match self.selected_project {
            ProjectKind::LarpAmd => &self.larp_amd_releases,
            ProjectKind::LarpZero => &self.larp_zero_releases,
            ProjectKind::LarpCity => &self.larp_city_releases,
            ProjectKind::LarpNeo => &self.larp_neo_releases,
        };
        // O catálogo sempre lista apenas builds da GPU detectada. O campo de configuração
        // antigo é mantido somente para compatibilidade com settings.json anteriores.
        let mut options=available_release_options(self.selected_project, raw, self.config.platform, self.gpu.vendor);
        if self.config.platform == TargetOs::Linux && !self.config.installations.iter().any(|r| r.project==self.selected_project && r.platform==TargetOs::Linux && r.gpu==self.gpu.vendor && r.path.is_dir()){
            options.retain(|item| !item.asset.name.to_ascii_lowercase().contains("update"));
        }
        options
    }

    fn selected_release(&self) -> Option<ReleaseOption> {
        let releases = self.current_releases();
        if releases.is_empty() {
            return None;
        }
        if !self.selected_release_tag.is_empty() {
            if let Some(found) = releases.iter().find(|r| r.release.tag_name == self.selected_release_tag) {
                return Some(found.clone());
            }
        }
        releases.first().cloned()
    }

    fn latest_for_install(&self, install: &Installation) -> Option<ReleaseOption> {
        let raw = match install.project {
            ProjectKind::LarpAmd => &self.larp_amd_releases,
            ProjectKind::LarpZero => &self.larp_zero_releases,
            ProjectKind::LarpCity => &self.larp_city_releases,
            ProjectKind::LarpNeo => &self.larp_neo_releases,
        };
        // A checagem de atualização nunca desativa a compatibilidade de GPU.
        // O parâmetro `false` permitia que um Windows NVIDIA fosse escolhido para AMD.
        available_release_options(install.project, raw, install.platform, install.gpu).into_iter().next()
    }

    fn finish_package(&mut self,name:&str,version:&str,path:&Path,project:Option<HomeProjectCard>){
        self.status=self.operation.finished(self.locale).to_owned();
        if self.config.sound_notifications { play_completion_sound(); }
        let mut note=format!("{} · {} {} · {}",self.status,name,version,display_path(path));
        if self.operation==Operation::Install {
            match project{
                Some(HomeProjectCard::Jaxe)=>note.push_str(self.tr(" · Configure o executável do jogo em Instalados."," · Set the game executable in Installed."," · Configura el ejecutable del juego en Instalados.")),
                Some(HomeProjectCard::SherexAmd)=>note.push_str(self.tr(" · Configure a pasta do jogo em Instalados."," · Set the game folder in Installed."," · Configura la carpeta del juego en Instalados.")),
                _=>{}
            }
        }
        self.notifications.push(NotificationKind::Success,note);
    }

    fn start_install(&mut self, option: ReleaseOption, update_existing: bool) {
        if self.working { return; }
        if (option.project == ProjectKind::LarpZero && !larp_zero::hardware(self.gpu.vendor, &self.gpu.names, cpu_supports_avx2()))
            || !asset_is_compatible(option.project, &option.release, &option.asset, self.config.platform, self.gpu.vendor) {
            self.error_dialog = Some(format!("RA-INSTALL-GPU-001\n{}", self.tr_source("Installation blocked. This package is incompatible with your GPU or platform.")));
            return;
        }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some(format!("RA-INSTALL-001\n{}", self.tr_source("Use STOP to close the game before installing or updating.")));
            return;
        }
        if option.asset.name.to_ascii_lowercase().contains("update") && !update_existing {
            self.error_dialog = Some(format!("RA-INSTALL-002\n{}", self.tr_source("This release only provides an UPDATE package. Install a FULL release first.")));
            return;
        }
        self.retry_action = Some(RetryAction::Install(option.clone(), update_existing));
        let previous = if update_existing {
            self.config.installations.iter().find(|i| i.project == option.project && i.platform == self.config.platform && i.gpu == self.gpu.vendor).cloned()
        } else { None };
        let preferred = previous.as_ref().map(|p| p.install_root.clone()).unwrap_or_else(|| self.config.install_root.clone());
        let required_bytes = option.asset.size.saturating_mul(2);
        let mut drives = if update_existing {
            let root = preferred.clone();
            let mut list = ops::available_drives(&root);
            list.retain(|d| d.install_root == root);
            if list.is_empty() {
                if let Some((free, total)) = ops::disk_space(&root) {
                    list.push(ops::DriveCandidate { label: "Local da instalação atual".into(), install_root: root.clone(), free, total, writable: true, media: self.tr("Tipo não identificado", "Unknown type", "Tipo no identificado").into() });
                }
            }
            list
        } else {
            ops::available_drives(&preferred)
        };
        if drives.is_empty() {
            self.error_dialog = Some(format!("RA-DISK-001\n{}", self.tr_source("No available drive found. Check the destination drive and permissions in Preferences.")));
            return;
        }
        drives.sort_by_key(|d| (d.writable && d.free >= required_bytes, d.writable, d.media == "SSD", d.free));
        drives.reverse();
        let selected_root = drives.iter().find(|d| d.writable && d.free >= required_bytes)
            .or_else(|| drives.first()).map(|d| d.install_root.clone()).unwrap_or(preferred);
        self.install_location_dialog = Some(InstallLocationDialog {
            operation: self.package_action(port_manager::native_card(option.project), &option.release, previous.as_ref().map(|r|r.version.as_str())),
            title: option.project.label().to_string(), version: option.version().to_string(), package_size: option.asset.size, request: InstallRequest::Release(option), update_existing, drives, selected_root, required_bytes, custom_error: String::new(),
        });
    }

    fn confirm_install_location(&mut self, dialog: InstallLocationDialog) {
        if self.working || self.installing || self.game_process.is_some() || self.external_game_pid.is_some() {
            return;
        }
        let root = dialog.selected_root.clone();
        if let InstallRequest::Release(option) = &dialog.request {
          if dialog.update_existing {
            let previous = self.config.installations.iter().find(|i| {
                i.project == option.project
                    && i.platform == self.config.platform
                    && i.gpu == self.gpu.vendor
            });
            if let Some(record) = previous {
                if record.install_root != root {
                    self.install_location_dialog = Some(dialog);
                    self.error_dialog = Some(
                        format!("RA-INSTALL-003\n{}", self.tr_source("Updates keep the original folder. Use guided reinstallation to move the project.")),
                    );
                    return;
                }
            }
        }

        }
        // A confirmação consome o diálogo e inicia o worker no mesmo frame do clique.
        // A validação de disco também roda no worker, para a interface responder imediatamente.
        self.install_location_dialog = None;
        self.operation_target=format!("{} · {}",dialog.title,dialog.version);
        self.operation=dialog.operation;
        match dialog.request {
            #[cfg(target_os="linux")] InstallRequest::PengVIn => self.begin_pengvin(root),
            InstallRequest::Release(option) => self.begin_install(option, dialog.update_existing, root),
            InstallRequest::EngineDownload(project, release) => self.begin_engine_download(project, release, root),
        }
    }

    fn begin_install(&mut self, option: ReleaseOption, update_existing: bool, selected_root: PathBuf) {
        let gpu = self.gpu.vendor;
        let platform = self.config.platform;
        let previous = if update_existing {
            self.config.installations.iter().find(|i| i.project == option.project && i.platform == platform && i.gpu == gpu).cloned()
        } else { None };
        // Atualizações preservam o diretório original mesmo após alteração do destino padrão.
        let root = previous.as_ref().map(|p| p.install_root.clone()).unwrap_or(selected_root);
        self.working = true;
        self.installing = true;
        self.install_steps.clear();
        self.install_steps.push((InstallStage::Destination, false));
        self.progress = None;
        self.status = self.operation.stage(self.locale,&InstallStage::Destination,true);
        let auto_sha256 = self.config.auto_sha256_validation;
        port_manager::InstallJob::Native { option, root, platform, gpu, auto_sha256, previous }.spawn(self.tx.clone());
    }

    fn choose_engine_destination(&mut self, project: HomeProjectCard, release: GithubRelease, package_size: u64) {
        let required_bytes = package_size.saturating_mul(2);
        let preferred = self.config.install_root.clone();
        let mut drives = ops::available_drives(&preferred);
        drives.sort_by_key(|d| (d.writable && d.free >= required_bytes, d.writable, d.media == "SSD", d.free));
        drives.reverse();
        let Some(selected_root) = drives.first().map(|d| d.install_root.clone()) else { self.error_dialog = Some(format!("RA-DISK-001: {}",self.tr("Nenhum destino disponível.","No destination available.","No hay destinos disponibles."))); return; };
        self.retry_action = None;
        let operation = self.package_action(project, &release, self.external_engine_installation(project).as_ref().map(|r| r.version.as_str()));
        let version = release.tag_name.clone();
        let request = InstallRequest::EngineDownload(project, release);
        self.install_location_dialog = Some(InstallLocationDialog { operation, request, title: project.label().to_string(), version, package_size, update_existing: false, drives, selected_root, required_bytes, custom_error: String::new() });
    }

    /// Catálogo do motor; a elegibilidade de instalação é avaliada separadamente.
    fn engine_releases(&self, project: HomeProjectCard) -> &[GithubRelease] {
        let list = match project {
            HomeProjectCard::MiniXs => &self.minixs_releases,
            HomeProjectCard::Vodka => &self.vodka_releases,
            HomeProjectCard::VodkaRdna => &self.vodka_rdna_releases,
            HomeProjectCard::SherexAmd => &self.sherex_releases,
            HomeProjectCard::Jaxe => &self.jaxe_releases,
            HomeProjectCard::RadeonCity => &self.radeon_city_releases,
            HomeProjectCard::Clancy => &self.clancy_releases,
            HomeProjectCard::StivenLvdk => &self.stiven_releases,
            HomeProjectCard::ProjectKovak => &self.kovak_releases,
            HomeProjectCard::Shadder => &self.shadder_releases,
            HomeProjectCard::LarpMoreBetter => &self.larp_more_better_releases,
            HomeProjectCard::VictoryBogdy => &self.victory_bogdy_releases,
            _ => return &[],
        };
        list.as_slice()
    }

    /// Release escolhida na lista; sem escolha, a estável mais recente (ou a mais nova).
    fn selected_engine_release(&self, project: HomeProjectCard) -> Option<GithubRelease> {
        let list = self.engine_releases(project);
        list.iter().find(|r| self.selected_engine_tags.get(&project) == Some(&r.tag_name))
            .or_else(||self.newest_engine(project,self.gpu.vendor))
            .or_else(|| list.first())
            .cloned()
    }

    fn start_engine_download(&mut self, project: HomeProjectCard, release: GithubRelease) {
        if self.working || !self.external_engine_supported(project) { return; }
        if !engine_release_installable(project, self.gpu.vendor, &release) { return; }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some(format!("RA-ENGINE-RUNNING-001\n{}",self.tr("Feche o jogo antes de continuar.","Close the game before continuing.","Cierra el juego antes de continuar.")));
            return;
        }
        let Some(size) = engine_asset(project, &release).map(|a| a.size) else { self.error_dialog = Some(self.tr("Versão sem pacote instalável.","No installable package for this version.","Esta versión no tiene un paquete instalable.").into()); return; };
        self.choose_engine_destination(project, release, size);
    }

    fn begin_engine_download(&mut self, project: HomeProjectCard, release: GithubRelease, root: PathBuf) {
        self.working = true;
        self.installing = true;
        self.install_steps.clear();
        self.install_steps.push((InstallStage::Destination, false));
        self.progress = None;
        self.status = self.operation.stage(self.locale,&InstallStage::Destination,true);
        let gpu = self.gpu.vendor;
        let previous = self.external_engine_installation(project);
        let auto_sha256 = self.config.auto_sha256_validation;
        port_manager::InstallJob::External { project, release, root, gpu, auto_sha256, previous }.spawn(self.tx.clone());
    }

    fn start_uninstall(&mut self, target: LibraryTarget, record: Installation) {
        if self.working || self.game_workload_active() { return; }
        let engine = match &target {
            LibraryTarget::ExternalEngine(path) => {
                let Some(r) = self.config.external_engine_installations.iter().find(|r| &r.path == path) else { return };
                Some(r.clone())
            }
            LibraryTarget::LarpInstallation(_) => None,
        };
        let root = self.config.install_root.clone();
        let options = self.removal;
        if !engine.as_ref().is_some_and(|e|e.linked) && !self.config.recovery_roots.contains(&record.install_root) {
            self.config.recovery_roots.push(record.install_root.clone());
        }
        self.working = true;
        self.operation=Operation::removal(engine.as_ref().is_some_and(|e|e.linked));
        self.operation_target=format!("{} · {}",ops::save_project(&record),record.version);
        self.install_steps.clear();
        self.progress=None;
        self.removing_id=Some(record.id.clone());
        self.status = format!("{}…",self.operation.ongoing(self.locale));
        self.uninstall_dialog = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = remove_library_port(&record, engine.as_ref(), &root, options)
                .map(|backup| (target, backup)).map_err(|e| format!("{e:#}"));
            let _ = tx.send(WorkerEvent::UninstallFinished(result));
        });
    }

    fn set_global_game_root(&mut self, game_dir: PathBuf) {
        if !game_dir.join("game_scarlett_master.exe").is_file() {
            self.error_dialog = Some(format!("RA-GAME-003\n{}", self.tr_source("Select the game root folder containing game_scarlett_master.exe.")));
            return;
        }
        self.config.game_root_dir = Some(game_dir.clone());
        #[cfg(target_os="linux")] {self.config.pengvin.game_dir=Some(game_dir.clone());}
        for record in &mut self.config.installations {
            record.game_dir = Some(game_dir.clone());
            let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
        }
        for record in &mut self.config.external_engine_installations {
            if record.project == HomeProjectCard::VodkaRdna && record.linked { continue; }
            let Some(integration) = project_registry::get(record.project) else { continue; };
            match integration.game_path_mode {
                project_registry::GamePathMode::Directory => {
                    record.game_dir = Some(game_dir.clone());
                    if record.project == HomeProjectCard::VodkaRdna {
                        record.game_executable = Some(game_dir.join("game_scarlett_master.exe"));
                    }
                    let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
                }
                project_registry::GamePathMode::Executable => {
                    record.game_dir = Some(game_dir.clone());
                    record.game_executable = Some(game_dir.join("game_scarlett_master.exe"));
                }
            }
            if let Ok(data) = serde_json::to_vec_pretty(record) { let _ = fs::write(record.path.join("runnerauto-engine.json"), data); }
        }
        save_config(&self.config);
        self.highlight_game_folder = false;
        self.status = i18n::ui_message(self.locale, "Game root folder applied to all installed projects: {path}", &[("path", &game_dir.display().to_string())]);
        self.notifications.push(NotificationKind::Success, self.status.clone());
    }

    fn start_configure(&mut self, index: usize, game_dir: PathBuf) {
        if self.working || index >= self.config.installations.len() {
            return;
        }
        let mut record = self.config.installations[index].clone();
        record.game_dir = Some(game_dir.clone());
        self.config.installations[index].game_dir = Some(game_dir.clone());
        self.config.active_engine_path = None;
        self.selected_home_project = port_manager::native_card(record.project);
        self.config.active_id = Some(record.id.clone());
        save_config(&self.config);
        self.working = true;
        self.status = self.tr_source("Applying the game path without opening the console…");
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Game folder")), ("project", &record.project.label())]));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = configure_game(&record, &game_dir).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::ConfigureFinished(result));
        });
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.config.installations.iter().position(|i| i.id == id)
    }

    fn active_installation_index(&self) -> Option<usize> {
        if let Some(active) = &self.config.active_id {
            if let Some(index) = self.config.installations.iter().position(|i| &i.id == active) {
                return Some(index);
            }
        }
        self.config.installations.iter().rposition(|i| i.game_dir.is_some())
            .or_else(|| self.config.installations.len().checked_sub(1))
    }

    /// A Biblioteca Local tem UM único projeto ativo: ou uma instalação LARP, ou um port externo.
    /// `active_installation_index()` sempre devolve algum índice (fallback), então sem este teste
    /// um cartão LARP aparecia como "Ativo/JOGAR" ao mesmo tempo que um port externo ativo.
    fn is_local_card_active(&self, index: usize) -> bool {
        self.config.active_engine_path.is_none() && self.active_installation_index() == Some(index)
    }

    /// Há uma instalação LARP marcada como projeto ativo (e nenhum port externo ativo)?
    fn local_install_is_active(&self) -> bool {
        self.config.active_engine_path.is_none() && !self.config.installations.is_empty()
    }

    /// Rótulo e estado do botão principal (USAR / JOGAR / EXECUTANDO / EM USO) de uma
    /// instalação LARP na Biblioteca Local.
    ///
    /// USAR só define o projeto ativo, então não depende da Pasta do Game: exigir `game_dir` aqui
    /// impedia trocar para um projeto ainda não configurado. A Pasta do Game continua sendo
    /// exigida (com orientação ao usuário) no JOGAR, em `request_play`.
    #[cfg(test)]
    fn local_card_action(&self, record: &Installation, index: usize) -> (&'static str, bool) {
        self.library_action_state(record, self.is_local_card_active(index))
    }

    fn library_action_state(&self, record: &Installation, is_active: bool) -> (&'static str, bool) {
        let idle = !self.working && !self.game_workload_active();
        let session_matches = self.active_game_session_key.as_deref() == Some(record.id.as_str());
        let session_running = session_matches && (
            self.game_launch_pending || self.stopping_game || self.game_stop_requested ||
            (self.game_process.is_some() && self.external_game_pid.is_none()) ||
            (self.external_game_pid.is_none() && self.game_launch_watch_until.map(|d| Instant::now() < d).unwrap_or(false))
        );
        let session_in_use = session_matches && self.external_game_pid.is_some() && !self.stopping_game;
        let label = if session_running { "EXECUTANDO" } else if session_in_use { "EM USO" } else if is_active { "JOGAR" } else { "USAR" };
        (label, idle && !session_running)
    }

    fn refresh_saves(&mut self) {
        if self.game_workload_active() { return; }
        self.has_saves = self.config.installations.iter().map(|i| (i.id.clone(), ops::has_saves(i))).collect();
        for engine in self.config.external_engine_installations.iter().filter(|item| {
            project_registry::get(item.project).is_some_and(|integration| integration.supports_save_management)
        }) {
            let install = external_engine_as_installation(engine, &self.config.install_root);
            self.has_saves.insert(external_engine_key(engine), ops::has_saves(&install));
        }
        self.saves_checked = Instant::now();
    }

    fn configure_engine_game_path(&mut self, path: &Path, selected: PathBuf) {
        let Some(record) = self.config.external_engine_installations.iter_mut().find(|item| item.path == path) else { return; };
        let Some(adapter) = project_registry::get(record.project) else {return};
        let mut updated = record.clone();
        let message = match adapter.game_path_mode {
            project_registry::GamePathMode::Executable => {
                if record.project==HomeProjectCard::Clancy && !new_ports::game_file(&selected) {
                    self.error_dialog=Some(format!("RA-ENGINE-GAME-001\n{}",i18n::ui_text(self.locale,"Select game_scarlett_master.exe.")));
                    return;
                }
                if !selected.is_file() || !selected.extension().is_some_and(|s|s.eq_ignore_ascii_case("exe")) {
                    self.error_dialog = Some(format!("RA-ENGINE-GAME-001\n{}", self.tr("Selecione um executável .exe válido do jogo.", "Select a valid game executable (.exe).", "Selecciona un ejecutable válido del juego (.exe).")));
                    return;
                }
                updated.game_dir = selected.parent().map(Path::to_path_buf);
                updated.game_executable = Some(selected.clone());
                "Game executable configured for {project}: {path}"
            }
            project_registry::GamePathMode::Directory => {
                if !selected.join("game_scarlett_master.exe").is_file() {
                    self.error_dialog = Some(format!("RA-ENGINE-GAME-001\n{}", self.tr("A pasta selecionada não contém game_scarlett_master.exe. Selecione a pasta correta do jogo.", "The selected folder does not contain game_scarlett_master.exe. Choose the correct game folder.", "La carpeta seleccionada no contiene game_scarlett_master.exe. Selecciona la carpeta correcta del juego.")));
                    return;
                }
                updated.game_dir = Some(selected.clone());
                updated.game_executable = Some(selected.join("game_scarlett_master.exe"));
                "Game folder configured for {project}: {path}"
            }
        };
        if !updated.linked {
            let result = serde_json::to_vec_pretty(&updated).map_err(anyhow::Error::from)
                .and_then(|bytes| integrations::atomic_write(&updated.path.join("runnerauto-engine.json"), &bytes));
            if let Err(error) = result { self.error_dialog = Some(format!("RA-ENGINE-GAME-002\n{error:#}")); return; }
        }
        *record = updated;
        let project = record.project;
        self.config.active_engine_path = Some(record.path.clone());
        self.config.active_id = None;
        self.selected_home_project = project;
        save_config(&self.config);
        self.refresh_saves();
        self.status = i18n::ui_message(self.locale, message, &[("project", project.label()), ("path", &display_path(&selected))]);
        self.notifications.push(NotificationKind::Success, self.status.clone());
    }

    fn start_clear_cache(&mut self, paths: Vec<PathBuf>) {
        if self.working || self.game_workload_active() || paths.is_empty() {
            return;
        }
        self.retry_action = Some(RetryAction::ClearCache(paths.clone()));
        self.working = true;
        self.status = self.tr("Limpando cache...", "Clearing cache...", "Limpiando caché...").to_string();
        self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Cache cleanup started."));
        let tx = self.tx.clone();
        thread::spawn(move || {
            // Devolve os números; a frase mostrada é montada na interface, no idioma ativo.
            let _ = tx.send(WorkerEvent::CacheCleared(Ok(ops::clear_cache(&paths))));
        });
    }

    /// Aguarda o término do processo pelo kernel. No Windows usa um handle de sincronização
    /// (sem polling); no Linux usa uma sondagem leve. A UI só é acordada quando o jogo termina.
    fn ensure_game_exit_watcher(&mut self, pid: u32, ctx: egui::Context) {
        if self.watched_game_pid == Some(pid) {
            return;
        }
        self.watched_game_pid = Some(pid);
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok(exit_code) = ops::wait_for_process_exit_code(pid) {
                let _ = tx.send(WorkerEvent::GameProcessExited(pid, exit_code));
                ctx.request_repaint();
            }
        });
    }

    fn retry_action_for_active_session(&self) -> Option<RetryAction> {
        let key = self.active_game_session_key.as_deref()?;
        if let Some(record) = self.config.installations.iter().find(|record| record.id == key) {
            return Some(RetryAction::Play(record.id.clone(), self.config.last_mode.unwrap_or_default()));
        }
        self.config.external_engine_installations.iter()
            .find(|record| external_engine_key(record) == key)
            .map(|record| RetryAction::PlayEngine(record.project))
    }

    /// Reúne apenas logs da sessão/port atual para não misturar diagnósticos de instalações diferentes.
    fn active_game_log_excerpt(&self) -> String {
        let mut excerpts = Vec::new();
        if let Some(path) = self.game_log.as_ref() {
            let tail = ops::tail_lines(path, 100);
            let current_session = tail.rsplit_once("=== RUNNERAUTO SESSION START ===")
                .map(|(_, current)| current)
                .unwrap_or(tail.as_str());
            if !current_session.trim().is_empty() {
                excerpts.push(format!("Log do launcher/CLI: {}\n{}", path.display(), current_session));
            }
        }
        if let Some(id) = self.pipeline_installation_id.as_deref() {
            if let Some(record) = self.config.installations.iter().find(|record| record.id == id) {
                let runtime = ops::runtime_play_log_excerpt(record);
                if !runtime.trim().is_empty() { excerpts.push(runtime); }
            }
        }
        excerpts.join("\n\n")
    }

    /// Abre o modal somente diante de evidência de falha; encerramentos normais continuam silenciosos.
    fn report_unexpected_game_exit(&mut self, exit_code: Option<i32>) -> bool {
        let logs = self.active_game_log_excerpt();
        let effective_exit_code = exit_code.or_else(|| self.game_log.as_ref().and_then(|path| ops::reported_launcher_exit_code(path)));
        let Some(reason) = game_exit_failure_reason(effective_exit_code, &logs) else { return false; };
        let retry = self.retry_action_for_active_session();
        let duration = self.game_started.map(|started| started.elapsed().as_secs()).unwrap_or(0);
        let project_label = self.active_game_session_key.as_deref()
            .and_then(|key| self.config.installations.iter().find(|record| record.id == key).map(|record| format!("{} {}", record.project.label(), record.version)))
            .or_else(|| self.config.external_engine_installations.iter().find(|record| external_engine_key(record) == self.active_game_session_key.as_deref().unwrap_or_default()).map(|record| format!("{} {}", record.project.label(), record.version)))
            .unwrap_or_else(|| self.tr_source("Unknown project"));
        let pipeline_incomplete = self.pipeline_installation_id.is_some() && !self.pipeline_completion_notified;
        let pipeline_context = if pipeline_incomplete {
            "\n\nO RunnerAuto não conseguiu confirmar a conclusão da compilação inicial de shaders/pipelines antes do encerramento. Isso não prova que essa etapa causou a falha, mas pode ser uma pista útil para o diagnóstico."
        } else { "" };
        let code = formatted_exit_code(effective_exit_code);
        self.finish_game_session_after_failure();
        self.retry_action = retry;
        self.status = self.tr_source("The game crashed. You can try launching it again.");
        self.notifications.push(NotificationKind::Warning, i18n::ui_text(self.locale, "The game closed unexpectedly. Details and retry are available."));
        let log_tail = if logs.trim().is_empty() { self.tr_source("No additional details were recorded for this session.") } else { logs };
        self.error_dialog = Some(format!(
            "RA-GAME-006\n{}\n{}\n{}{}\n{} · {} s\n\n{}", self.tr_source("The game closed unexpectedly. Close demanding background apps and try again. The project may reuse cached shaders and pipelines."),
            project_label, reason, pipeline_context, code, duration, log_tail
        ));
        true
    }

    /// Finaliza uma sessão cujo processo real já terminou. O wrapper do .bat/cmd pode permanecer
    /// aberto em `pause`; ele é encerrado sem erro para reabilitar o botão JOGAR.
    fn finish_game_session(&mut self) {
        self.finish_game_session_inner(true);
    }

    fn finish_game_session_after_failure(&mut self) {
        self.finish_game_session_inner(false);
    }

    fn start_save_monitor(&mut self) {
        self.save_jobs.retain(|job| !job.is_finished());
        match self.config.backup_interval() {
            None => {
                if let Some(monitor) = self.save_monitor.take() {
                    self.save_jobs.push(monitor.cancel());
                }
            }
            Some(interval) => {
                if let Some(monitor) = &self.save_monitor {
                    monitor.set_interval(interval);
                } else if let Some(record) = self.save_session.clone() {
                    self.save_monitor = Some(save_monitor::Monitor::start(record, self.tx.clone(), interval));
                }
            }
        }
    }

    fn finish_save_monitor(&mut self) {
        self.fps.finish(false);
        self.save_session = None;
        if let Some(monitor) = self.save_monitor.take() {
            self.save_jobs.push(monitor.finish());
        }
    }

    fn finish_game_session_inner(&mut self, notify_success: bool) {
        self.stopping_game = false;
        self.game_stop_requested = false;
        self.native_launcher_root_pid = None;
        self.external_game_pid = None;
        self.active_game_session_key = None;
        self.game_launch_pending = false;
        self.watched_game_pid = None;
        self.game_launch_watch_until = None;
        self.game_started = None;
        self.pipeline_installation_id = None;
        self.pipeline_log_offsets.clear();
        self.pipeline_completion_notified = false;
        if let Some(mut launcher) = self.game_process.take() {
            let already_exited = matches!(launcher.try_wait(), Ok(Some(_)));
            if !already_exited {
                let _ = launcher.kill();
                let _ = launcher.wait();
            }
        }
        self.fps.finish(!notify_success);
        self.finish_save_monitor();
        self.game_process_name = None;
        self.last_game_action_at = Some(Instant::now());
        self.disk_dirty = true;
        self.status = self.tr(
            "Jogo encerrado. O botão JOGAR está disponível novamente.",
            "Game closed. PLAY is available again.",
            "Juego cerrado. JUGAR está disponible nuevamente."
        ).to_string();
        if notify_success {
            self.notifications.push(NotificationKind::Success, self.status.clone());
        }
    }

    fn game_is_running(&self) -> bool {
        self.game_process.is_some() || self.external_game_pid.is_some() || self.stopping_game || self.game_stop_requested
    }

    /// Inclui a inicialização pendente, a janela em que o jogo aparece e a confirmação de PARAR.
    fn game_workload_active(&self) -> bool {
        #[cfg(target_os="linux")]
        if self.pengvin_child.is_some() { return true; }
        self.game_is_running()
            || self.game_launch_pending
            || self.game_launch_watch_until.map(|deadline| Instant::now() < deadline).unwrap_or(false)
    }

    fn adopt_active_session_key(&mut self) {
        if self.active_game_session_key.is_some() { return; }
        // Primeiro tenta identificar a instalação pelo caminho real do processo encontrado.
        // Isso evita atribuir um jogo de outro port ao último projeto selecionado na interface.
        if let Some(pid) = self.external_game_pid {
            if let Some(image) = ops::process_executable_path(pid) {
                if let Some(record) = self.config.installations.iter().find(|record| {
                    ops::executable_matches_any_dir(&image, &[record.path.clone()])
                }) {
                    self.active_game_session_key = Some(record.id.clone());
                    return;
                }
                if let Some(record) = self.config.external_engine_installations.iter().find(|record| {
                    ops::executable_matches_any_dir(&image, &[record.path.clone()])
                }) {
                    self.active_game_session_key = Some(external_engine_key(record));
                    return;
                }
            }
        }
        // Se o processo principal está no diretório compartilhado do jogo, usa o último port ativo
        // somente como fallback, pois o caminho do jogo, isoladamente, não diferencia os launchers.
        self.active_game_session_key = self.config.active_engine_path.as_ref()
            .and_then(|path| self.config.external_engine_installations.iter().find(|r| &r.path == path).map(external_engine_key))
            .or_else(|| self.config.active_id.clone());
    }

    /// Resolve the same project in the header, profile selector and PLAY action.
    fn selected_external_launch_project(&self) -> Option<HomeProjectCard> {
        if self.screen == Screen::GameSettings {
            return self.external_settings_record.as_ref().map(|r|r.project);
        }
        if self.screen == Screen::Home {
            return self.selected_home_project.is_external_engine().then_some(self.selected_home_project);
        }
        if let Some(project) = self.config.active_engine_path.as_ref().and_then(|path| {
            self.config.external_engine_installations.iter().find(|record| &record.path == path && record.executable.is_file()).map(|record| record.project)
        }) { return Some(project); }
        // An explicitly active native installation takes priority over the Home card.
        if self.local_install_is_active() && self.config.active_id.is_some() { return None; }
        if self.external_engine_installation(self.selected_home_project).is_some() {
            return Some(self.selected_home_project);
        }
        // Legacy preference files may not record an active engine. Retain the
        // existing unambiguous-ready fallback only when there is no native target.
        if self.local_install_is_active() { return None; }
        let mut ready = self.config.external_engine_installations.iter().filter(|record| {
            record.executable.is_file() && self.external_engine_installation(record.project).is_some_and(|selected| selected.path == record.path) && match record.project {
                HomeProjectCard::Jaxe => record.game_executable.as_ref().is_some_and(|game| game.is_file()),
                HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity | HomeProjectCard::MiniXs | HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd => record.game_dir.as_ref().is_some_and(|dir| dir.join("game_scarlett_master.exe").is_file()),
                _ => false,
            }
        });
        let first = ready.next()?.project;
        ready.next().is_none().then_some(first)
    }

    /// Botão PLAY GAME: abre a escolha do modo (Series S ou X). Se só existe um launcher para os
    /// dois modos (Linux), inicia direto.
    fn request_play(&mut self) {
        #[cfg(target_os="linux")]
        if self.pengvin_active() { self.launch_pengvin(); return; }
        self.last_game_action_at = Some(Instant::now());
        self.status = self.tr("Preparando a inicialização do jogo...", "Preparing to launch the game...", "Preparando el inicio del juego...").to_string();
        if self.working || self.game_launch_pending || self.game_workload_active() {
            self.status = self.tr("O jogo ou outra operação está em andamento. Aguarde a conclusão antes de iniciar novamente.", "The game or another operation is still running. Wait for it to finish before launching again.", "El juego u otra operación sigue en curso. Espera a que termine antes de iniciar de nuevo.").to_string();
            return;
        }
        let external_project = self.selected_external_launch_project();
        if let Some(project) = external_project {
            self.selected_home_project = project;
            self.request_external_adapter_play(project);
            return;
        }
        let game_dirs = self.monitored_game_dirs();
        if let Some(pid) = self.native_launcher_game_pid().or_else(|| ops::find_game_process(&game_dirs)) {
            self.external_game_pid = Some(pid);
            self.adopt_active_session_key();
            self.status = self.tr_source("Game detected. Use STOP to end the session.");
            return;
        }
        let launch_index = if self.screen == Screen::Home {
            self.installed_record_for_selection().and_then(|record| self.index_of(&record.id))
        } else { self.active_installation_index() };
        let Some(index) = launch_index else {
            self.status = self.tr("Nenhum projeto instalado para iniciar.", "No installed project to launch.", "No hay ningún proyecto instalado para iniciar.").to_string();
            self.error_dialog = Some(format!("RA-GAME-000\n{}", self.tr_source("No project installed. Install a package from the catalog before playing.")));
            return;
        };
        let mut record = self.config.installations[index].clone();
        if record.game_dir.is_none() { record.game_dir = self.config.game_root_dir.clone(); }
        let Some(game_dir) = record.game_dir.as_ref() else {
            self.status = self.tr("Configure a pasta do jogo antes de iniciar.", "Set the game folder before launching.", "Configure la carpeta del juego antes de iniciar.").to_string();
            self.error_dialog = Some(format!("RA-GAME-001\n{}", self.tr_source("Choose the game folder in the local library or use the highlighted game folder button.")));
            self.highlight_game_folder = true;
            self.screen = Screen::Installed;
            return;
        };
        if !game_dir.join("game_scarlett_master.exe").is_file() {
            self.status = self.tr("O executável do jogo não foi encontrado na pasta configurada.", "The game executable was not found in the selected folder.", "No se encontró el ejecutable del juego en la carpeta configurada.").to_string();
            self.error_dialog = Some(format!("RA-GAME-002\n{}", self.tr_source("The configured folder does not contain game_scarlett_master.exe. Use the highlighted button to select the correct folder.")));
            self.highlight_game_folder = true;
            self.screen = Screen::Installed;
            return;
        }
        // Profiles are applied only by an explicit UI action. Never rewrite an INI at launch.
        let selected_mode = self.config.launcher_mode;
        self.status = self.tr("Verificando o launcher e iniciando o jogo...", "Checking the launcher and starting the game...", "Verificando el launcher e iniciando el juego...").to_string();
        let launchers: Vec<(XboxMode, Option<PathBuf>)> = XboxMode::ALL.iter().map(|m| (*m, ops::find_launcher(&record, *m))).collect();
        if launchers.iter().all(|(_, path)| path.is_none()) {
            self.status = self.tr("Nenhum launcher compatível foi encontrado nesta instalação.", "No compatible launcher was found in this installation.", "No se encontró un launcher compatible en esta instalación.").to_string();
            self.error_dialog = Some(format!(
                "RA-GAME-006\n{}\n{}", self.tr_source("Startup files missing. Reinstall or repair the selected package."),
                record.path.display()
            ));
            return;
        }
        if launchers.iter().any(|(mode, path)| *mode == selected_mode && path.is_some()) {
            self.start_game_mode(&record.id, selected_mode);
        } else if let Some((mode, _)) = launchers.iter().find(|(_, path)| path.is_some()) {
            self.status = i18n::ui_message(self.locale, "This package has no launcher for {mode}. Starting with {fallback}.", &[("mode",selected_mode.label()),("fallback",mode.label())]);
            self.start_game_mode(&record.id, *mode);
        }
    }

    /// Inicializa qualquer motor externo por seu adaptador independente. Nenhum launcher gráfico
    /// de terceiros é aberto: cada adaptador fornece apenas o executável de runtime e os argumentos.
    fn request_external_adapter_play(&mut self, project: HomeProjectCard) {
        if self.working || self.game_launch_pending || self.game_workload_active() {
            self.status = i18n::ui_text(self.locale,"Wait for the current game or operation to finish.");
            return;
        }
        let Some(mut record) = self.external_engine_installation(project) else {
            self.status = i18n::ui_message(self.locale,"Install a compatible version of {project} for this GPU.",&[("project",project.label())]);
            self.error_dialog = Some(format!("RA-PORT-PLAY-001\n{}", self.status));
            self.screen = Screen::Installed;
            return;
        };
        let Some(integration) = project_registry::get(project) else {
            self.status = self.tr_source("This project has no registered integration.");
            return;
        };
        let gpu = external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown);
        if !self.external_engine_supported(project) || gpu != self.gpu.vendor {
            self.status = i18n::ui_message(self.locale,"{project} is unavailable for {gpu}.",&[("project",project.label()),("gpu",self.gpu.vendor.label())]);
            self.error_dialog = Some(format!("RA-PORT-GPU-001\n{}",self.status));
            return;
        }

        // Resolve the saved selection first; ask directly when it is missing or stale.
        let game_executable = match integration.game_path_mode {
            project_registry::GamePathMode::Directory => {
                let folder = match resolve_engine_game_dir(&record, self.config.game_root_dir.as_deref()) {
                    Some(folder) => folder,
                    None => {
                        let previous = record.game_dir.as_deref().or(self.config.game_root_dir.as_deref());
                        let Some(folder) = pick_game_folder_dialog(&i18n::ui_text(self.locale,"Select the folder containing game_scarlett_master.exe."), previous) else {
                            self.status = i18n::ui_text(self.locale,"Selection cancelled. Game not started.");
                            return;
                        };
                        if !folder.join("game_scarlett_master.exe").is_file() {
                            self.error_dialog = Some(format!("RA-PORT-GAME-001\n{}",i18n::ui_text(self.locale,"Select the folder containing game_scarlett_master.exe.")));
                            return;
                        }
                        folder
                    }
                };
                record.game_dir = Some(folder.clone());
                record.game_executable = Some(folder.join("game_scarlett_master.exe"));
                folder.join("game_scarlett_master.exe")
            }
            project_registry::GamePathMode::Executable => {
                let valid = record.game_executable.clone().filter(|p| project!=HomeProjectCard::Clancy && p.is_file());
                let fallback = resolve_engine_game_dir(&record, self.config.game_root_dir.as_deref()).map(|p| p.join("game_scarlett_master.exe"));
                let executable = match valid.or(fallback) {
                    Some(file) => file,
                    None => {
                        let Some(file) = rfd::FileDialog::new().set_title(self.tr("Selecione o executável do jogo", "Select the game executable", "Seleccione el ejecutable del juego")).add_filter(self.tr("Executável", "Executable", "Ejecutable"), &["exe"]).pick_file() else {
                            self.status = i18n::ui_text(self.locale,"Selection cancelled. Game not started.");
                            return;
                        };
                        if project==HomeProjectCard::Clancy && !new_ports::game_file(&file) {
                            self.error_dialog=Some(format!("RA-PORT-GAME-002\n{}",i18n::ui_text(self.locale,"Select game_scarlett_master.exe.")));
                            return;
                        }
                        if !file.is_file() || !file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                            self.error_dialog = Some(format!("RA-PORT-GAME-002\n{}", self.tr_source("Select a valid .exe file.")));
                            return;
                        }
                        file
                    }
                };
                record.game_dir = executable.parent().map(Path::to_path_buf);
                record.game_executable = Some(executable.clone());
                executable
            }
        };
        if let Some(stored) = self.config.external_engine_installations.iter_mut().find(|item| item.path == record.path) {
            stored.game_dir = record.game_dir.clone();
            stored.game_executable = record.game_executable.clone();
            if !stored.linked {
                if let Ok(bytes) = serde_json::to_vec_pretty(stored) {
                    if let Err(error) = integrations::atomic_write(&stored.path.join("runnerauto-engine.json"), &bytes) {
                        self.error_dialog = Some(format!("{} {error:#}",i18n::ui_text(self.locale,"Could not save the game path.")));
                        return;
                    }
                }
            }
        }
        if self.config.game_root_dir.as_deref().map_or(true, |p| !p.join("game_scarlett_master.exe").is_file()) {
            if let Some(folder) = record.game_dir.as_ref().filter(|p| p.join("game_scarlett_master.exe").is_file()) {
                self.config.game_root_dir = Some(folder.clone());
            }
        }
        save_config(&self.config);

        let preset = match project {
            HomeProjectCard::MiniXs => self.config.minixs_preset,
            HomeProjectCard::Vodka => self.config.vodka_preset,
            HomeProjectCard::VodkaRdna => self.config.vodka_rdna_preset,
            HomeProjectCard::Jaxe => EnginePreset {
                console: match self.config.jaxe_preset.console { JaxeProfile::SeriesS => EngineConsoleMode::SeriesS, JaxeProfile::SeriesX => EngineConsoleMode::SeriesX },
                ..EnginePreset::default()
            },
            _ => EnginePreset { console: self.config.engine_console(project), ..EnginePreset::default() },
        };
        let preset = effective_engine_preset(project, gpu, preset);
        let root = storage_layout::engine_root(&self.config.install_root, &record).to_path_buf();
        let show_console = self.config.show_port_cmd_windows;
        self.selected_home_project = project;
        self.active_game_session_key = Some(external_engine_key(&record));
        self.game_stop_requested = false;
        self.game_launch_pending = true;
        self.working = true;
        self.config.active_engine_path = Some(record.path.clone());
        self.config.active_id = None;
        save_config(&self.config);
        let start_message = i18n::ui_message(self.locale, "Starting {project} directly without an external launcher.", &[("project", project.label())]);
        self.status = start_message.clone();
        let tx = self.tx.clone();
        #[cfg(target_os="linux")]
        let capture_path = {
            self.proton_capture=monitor::linux::Capture::prepare(self.config.monitor.enabled);
            self.proton_capture.as_ref().map(|c|c.0.path().to_owned())
        };
        let mut install = external_engine_as_installation(&record, &root);
        install.gpu = gpu;
        self.save_session = integration.supports_save_management.then(|| install.clone());
        let backup = integration.supports_save_management && self.config.backup_interval().is_some();
        let previous = std::mem::take(&mut self.save_jobs);
        self.save_jobs.push(thread::spawn(move || {
            for job in previous { let _ = job.join(); }
            if backup { session_backup::run(&install, "before", &tx); }
            let prepare = if project == HomeProjectCard::MiniXs { ensure_minixs_runtime(&record, &tx) } else { Ok(()) };
            let result = prepare
                .and_then(|_| integrations::launch(&record, &game_executable, &root, preset, gpu, show_console, #[cfg(target_os="linux")] capture_path.as_deref()))
                .map_err(|error| format!("{:#}", error));
            let _ = tx.send(WorkerEvent::ExternalEngineLaunchFinished(project, result));
        }));
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Starting {project} directly without an external launcher.", &[("project", project.label())]));
    }

    fn start_game_mode(&mut self, id: &str, mode: XboxMode) {
        self.last_game_action_at = Some(Instant::now());
        if self.working || self.game_launch_pending || self.game_workload_active() {
            self.status = self.tr_source("The game is running or closing. Wait or use STOP.");
            return;
        }
        let game_dirs = self.monitored_game_dirs();
        if let Some(pid) = ops::find_game_process(&game_dirs) {
            self.external_game_pid = Some(pid);
            self.adopt_active_session_key();
            self.status = self.tr_source("The game is already running. Use STOP to close it.");
            return;
        }
        self.retry_action = Some(RetryAction::Play(id.to_string(), mode));
        let Some(index) = self.index_of(id) else { return };
        let record = self.config.installations[index].clone();
        let tx = self.tx.clone();
        self.working = true;
        self.game_launch_pending = true;
        self.active_game_session_key = Some(record.id.clone());
        self.status = if self.config.auto_backup_enabled {
            self.tr("Verificando o backup do save…", "Checking save backup…", "Verificando la copia de la partida…")
        } else {
            self.tr("Iniciando o jogo…", "Starting the game…", "Iniciando el juego…")
        }.into();
        let backup = self.config.backup_interval().is_some();
        let previous = std::mem::take(&mut self.save_jobs);
        self.save_jobs.push(thread::spawn(move || {
            for job in previous { let _ = job.join(); }
            if backup { session_backup::run(&record, "before", &tx); }
            let _ = tx.send(WorkerEvent::NativeBackupReady(record, mode));
        }));
    }

    fn launch_after_backup(&mut self, record: Installation, mode: XboxMode) {
        self.working = false;
        self.game_launch_pending = false;
        if self.active_game_session_key.as_deref() != Some(record.id.as_str()) || self.game_is_running() {
            return;
        }
        let log = storage_layout::release_dir(&record.install_root, "logs", record.gpu, record.project.slug(), &record.version).join(format!("{}-launch.log", ops::safe_filename(&record.id)));
        let pipeline_log_offsets = ops::play_log_offsets(&record);
        #[cfg(target_os="linux")]
        let capture=monitor::linux::Capture::prepare(self.config.monitor.enabled);
        match ops::launch_project(&record, mode, &log, self.config.show_port_cmd_windows, #[cfg(target_os="linux")] capture.as_ref()) {
            Ok((child, launcher)) => {
                self.save_session = Some(record.clone());
                self.start_save_monitor();
                self.game_stop_requested = false;
                self.active_game_session_key = Some(record.id.clone());
                #[cfg(windows)]
                self.start_fps(child.id(), Some(mode));
                #[cfg(target_os="linux")]
                self.start_linux_fps(capture,child.id(),Some((&record,mode)),None);
                self.game_process = Some(child);
                self.game_process_name = Some(launcher.clone());
                self.game_started = Some(Instant::now());
                self.game_launch_watch_until = Some(Instant::now() + Duration::from_secs(30));
                // Faça a primeira leitura de processo imediatamente e, durante o boot,
                // repita a cada segundo até localizar o executável principal.
                self.process_scan_checked = Instant::now() - Duration::from_secs(5);
                self.game_log = Some(log);
                self.pipeline_installation_id = Some(record.id.clone());
                self.pipeline_log_offsets = pipeline_log_offsets;
                self.pipeline_completion_notified = false;
                self.pipeline_check_at = Instant::now();
                self.config.last_mode = Some(mode);
                self.config.active_id = Some(record.id.clone());
                save_config(&self.config);
                self.retry_action = None;
                self.minimize_after_game_launch = self.config.minimize_on_game_start;
                self.status = i18n::ui_message(self.locale, "Launcher started in {mode} via {launcher}. Detecting the game process…", &[("mode",mode.label()),("launcher",&launcher)]);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} started via launcher {runtime}.", &[("project", record.project.label()), ("runtime", &launcher)]));
            }
            Err(error) => {
                self.active_game_session_key = None;
                self.status = self.tr_source("Could not start the game.");
                self.error_dialog = Some(format!("RA-GAME-005\n{}\n\n{:#}", self.tr_source("The game could not start. Check the project folder and launcher files."), error));
            }
        }
    }

    fn stop_game(&mut self, ctx: egui::Context) {
        if self.stopping_game { return; }
        let game_dirs = self.active_game_scan_dirs();
        let mut pids = Vec::new();
        let mut trusted_launcher_roots = Vec::new();
        // Um Child guardado pelo RunnerAuto é uma raiz confiável; um PID detectado externamente
        // só entra na sessão se ainda apontar para um executável dentro do port ativo.
        if let Some(child) = self.game_process.as_ref() {
            pids.push(child.id());
            trusted_launcher_roots.push(child.id());
        }
        if let Some(pid) = self.native_launcher_root_pid {
            pids.push(pid);
            trusted_launcher_roots.push(pid);
        }
        if let Some(pid) = self.external_game_pid {
            if ops::process_matches_any_dir(pid, &game_dirs) { pids.push(pid); }
        }
        pids.sort_unstable();
        pids.dedup();
        let session_scope = self.active_game_session_key.clone().unwrap_or_else(|| "detecção automática".to_string());
        self.stopping_game = true;
        self.game_stop_requested = true;
        self.last_game_action_at = Some(Instant::now());
        self.status = self.tr("Encerrando o jogo e todos os processos detectados...", "Stopping the game and all detected processes...", "Cerrando el juego y todos los procesos detectados...").to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let (stopped_pids, result): (Vec<u32>, std::result::Result<(), String>) = {
                let deadline = Instant::now() + Duration::from_secs(18);
                let mut tracked = pids;
                let mut attempted = HashSet::new();
                let mut errors = Vec::new();
                let mut last_new_process = Instant::now();
                loop {
                    // Alguns launchers entregam o processo real alguns instantes depois de sair.
                    // Continua procurando dentro das pastas configuradas e encerra cada nova raiz.
                    let discovered = ops::find_game_processes(&game_dirs, &trusted_launcher_roots);
                    let mut found_new_process = false;
                    for pid in discovered {
                        if !tracked.contains(&pid) {
                            tracked.push(pid);
                            found_new_process = true;
                        }
                    }
                    if found_new_process { last_new_process = Instant::now(); }
                    for pid in tracked.iter().copied() {
                        if attempted.insert(pid) {
                            if let Err(error) = ops::stop_external_game(pid) {
                                if ops::process_is_alive(pid) != Some(false) {
                                    errors.push(format!("PID {}: {}", pid, error));
                                }
                            }
                        }
                    }
                    let unresolved: Vec<u32> = tracked.iter().copied()
                        .filter(|pid| ops::process_is_alive(*pid) != Some(false)).collect();
                    let quiet = Instant::now().duration_since(last_new_process) >= Duration::from_millis(1400);
                    if unresolved.is_empty() && quiet { break; }
                    if Instant::now() >= deadline {
                        if !unresolved.is_empty() {
                            errors.push(format!("Processos ainda ativos ou sem confirmação de encerramento: {:?}", unresolved));
                        }
                        break;
                    }
                    thread::sleep(Duration::from_millis(120));
                }
                let unresolved: Vec<u32> = tracked.iter().copied()
                    .filter(|pid| ops::process_is_alive(*pid) != Some(false)).collect();
                if unresolved.is_empty() {
                    (tracked, Ok(()))
                } else {
                    if errors.is_empty() { errors.push(format!("Processos não encerrados: {:?}", unresolved)); }
                    errors.push(format!("Escopo ativo: {}", session_scope));
                    errors.push(format!("Diretórios do projeto considerados: {}", game_dirs.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(" | ")));
                    (tracked, Err(errors.join("\n")))
                }
            };
            let _ = tx.send(WorkerEvent::StopGameFinished(stopped_pids, result));
            ctx.request_repaint();
        });
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                WorkerEvent::NativeBackupReady(record, mode) => self.launch_after_backup(record, mode),
                WorkerEvent::SaveBackupWarning(detail) => {
                    let label = self.tr("Falha no backup automático do save", "Automatic save backup failed", "Falló la copia automática de la partida");
                    self.notifications.push(NotificationKind::Warning, format!("{label} · {detail}"));
                }
                WorkerEvent::CatalogLoaded(amd, city, neo, zero) => {
                    let status_before_catalog = self.status.clone();
                    self.catalog_larp_pending = false;
                    self.catalog_fetching = !self.catalog_engine_pending.is_empty();
                    self.catalog_loaded = true;
                    let mut failures = Vec::new();
                    match amd {
                        Ok(releases) => { self.larp_amd_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpAmd); }
                        Err(err) => { failures.push(format!("Larp AMD: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpAmd, err); }
                    }
                    match zero {
                        Ok(releases) => { self.larp_zero_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpZero); }
                        Err(err) => { failures.push(format!("Larp Zer0 AMD: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpZero, err); }
                    }
                    match city {
                        Ok(releases) => { self.larp_city_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpCity); }
                        Err(err) => { failures.push(format!("LarpCity: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpCity, err); }
                    }
                    match neo {
                        Ok(releases) => { self.larp_neo_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpNeo); }
                        Err(err) => { failures.push(format!("LarpCity Neo: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpNeo, err); }
                    }
                    self.notify_project_updates(None);
                    if failures.is_empty() {
                        self.retry_action = None;
                        self.connection.apply_probe(true, Instant::now());
                        self.offline_notified = false;
                        let updates=self.pending_updates();
                        self.status = if updates == 0 {
                            self.tr("Catálogo atualizado. Nenhuma atualização nova para as instalações registradas.",
                                "Catalog updated. No new update for the recorded installations.",
                                "Catálogo actualizado. No hay nueva actualización para las instalaciones registradas.").to_string()
                        } else {
                            self.tr("Há atualizações para os projetos instalados", "Updates are available for installed projects", "Hay actualizaciones para los proyectos instalados")
                                .to_string()
                        };
                        self.selected_release_tag.clear();
                    } else {
                        // Falha por repositório não significa necessariamente que o PC esteja offline.
                        // Mantém o estado conectado quando ao menos uma das fontes LARP respondeu;
                        // os cards apresentam o erro individual da fonte que falhou.
                        self.retry_action = None;
                        self.last_error_snapshot = None;
                        if failures.len() < 4 || failures.iter().any(|e| e.contains("403") || e.contains("429")) {
                            self.connection.apply_probe(true, Instant::now());
                            self.offline_notified = false;
                            self.status = self.tr(
                                "Catálogo parcialmente atualizado. Consulte o aviso no projeto que não carregou.",
                                "Catalog partially updated. Check the warning on the project that did not load.",
                                "Catálogo actualizado parcialmente. Consulte el aviso del proyecto que no se cargó."
                            ).to_string();
                        } else {
                            self.note_offline();
                        }
                        if self.game_is_running() {
                            self.status = self.tr(
                                "Jogo detectado em execução. Use PARAR para encerrá-lo.",
                                "Running game detected. Use STOP to close it.",
                                "Juego en ejecución detectado. Use DETENER para cerrarlo."
                            ).to_string();
                        } else if self.last_game_action_at
                            .map(|at| at.elapsed() < Duration::from_secs(30))
                            .unwrap_or(false)
                        {
                            // A resposta de rede não deve substituir o status mostrado após Jogar/Parar.
                            self.status = status_before_catalog;
                        }
                    }
                }
                WorkerEvent::ChecksumNotice(key, file, checksum, warn) => {
                    self.progress = None;
                    let text = i18n::ui_message(self.locale, key, &[("file",&file),("checksum",&checksum)]);
                    if warn { self.notifications.push(NotificationKind::Warning, &text); }
                    if !self.installing { self.status = text; }
                }
                WorkerEvent::Status(message) => {
                    if !message.starts_with("Baixando") { self.progress = None; }
                    if !self.installing { self.status = message; }
                }
                WorkerEvent::RepairFinished(result) => self.finish_dependency_repair(result),
                WorkerEvent::InstallStep(label, done) => {
                    if self.installing || self.rollback_in_progress {
                        if let Some(step) = self.install_steps.iter_mut().find(|step| step.0 == label) {
                            step.1 = done;
                        } else {
                            self.install_steps.push((label.clone(), done));
                        }
                        self.progress = None;
                        if !done { self.status = self.operation.stage(self.locale,&label,true); }
                    }
                }
                WorkerEvent::Progress(done, total) => {
                    self.progress = if total > 0 { Some((done as f32 / total as f32).clamp(0.0, 1.0)) } else { None };
                }
                WorkerEvent::RollbackFinished(result) => self.finish_rollback(result),
                WorkerEvent::EngineRestoreReady(old,result)=>self.finish_engine_restore(old,result),
                WorkerEvent::Recovery(prompt) => self.recovery=Some(prompt),
                #[cfg(target_os="linux")] WorkerEvent::PengVInCrate(name) => {
                    if let Some((_, last)) = &mut self.pengvin_activity { *last = name; }
                }
                #[cfg(target_os="linux")] WorkerEvent::PengVInFinished(result) => self.complete_pengvin(result),
                WorkerEvent::InstallFinished(result) => {
                    self.working = false;
                    self.installing = false;
                    self.progress = None;
                    match result {
                        Ok(record) => {
                            self.retry_action = None;
                            if self.config.installations.is_empty() {
                                self.config.launcher_mode = XboxMode::SeriesS;
                            }
                            self.config.install_root = record.install_root.clone();
                            self.finish_package(record.project.label(),&record.version,&record.path,None);
                            self.config.installations.retain(|i| !(i.project == record.project && i.platform == record.platform && i.gpu == record.gpu));
                            let mut record = record;
                            if let Some(game_dir) = self.config.game_root_dir.clone() {
                                record.game_dir = Some(game_dir.clone());
                                let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
                            }
                            ops::write_marker(&record);
                            if self.operation==Operation::Install {
                                let target=performance_profiles::Target::native(&record,self.caps_for(record.gpu));
                                self.seed_runner(ctx,Ok(target));
                            }
                            self.config.installations.push(record);
                            save_config(&self.config);
                            self.disk = None;
                            self.disk_dirty = true;
                            // Preserve the current screen when an installation finishes.
                        }
                        Err(err) => {
                            if err.starts_with("RA-RECOVERY-CANCEL") {
                                self.status=self.operation.cancelled(self.locale).into();
                            } else if err.starts_with("RA-RECOVERY") {
                                self.status=self.tr("Falha na recuperação. Verifique o espaço livre e as permissões e tente novamente.","Recovery failed. Check free space and permissions and try again.","Error de recuperación. Comprueba el espacio libre y los permisos e inténtalo de nuevo.").into();
                                self.error_dialog=Some(format!("{}\n{}",self.status,err));
                            } else if err.starts_with("RA-INTEGRITY-FAILED") || err.starts_with("RA-INTEGRITY-MISSING") {
                                self.status = format!("{} · SHA-256",self.operation.failed(self.locale));
                                self.error_dialog = Some(integrity_message(self.locale, err));
                            } else if err.starts_with("RA-DISK-002") {
                                self.status = install_display(self.locale, i18n::installation_text(self.locale, "The selected destination failed the space/permission pre-check.").to_owned());
                                self.error_dialog = Some(err);
                            } else {
                                self.status = self.operation.failed(self.locale).into();
                                self.error_dialog = Some(format!("RA-INSTALL-004\n{}\n\n{}", install_display(self.locale, i18n::installation_text(self.locale, "The package was not installed. Check free space and your connection, then try again.").to_owned()), err));
                            }
                        }
                    }
                }
                WorkerEvent::EngineReleasesLoaded(card, result) => {
                    self.catalog_engine_pending.remove(&card);
                    self.catalog_fetching = self.catalog_larp_pending || !self.catalog_engine_pending.is_empty();
                    self.engine_releases_loaded.insert(card);
                    match result {
                        Ok(releases) => {
                            self.engine_release_errors.remove(&card);
                            match card {
                                HomeProjectCard::MiniXs => self.minixs_releases = releases,
                                HomeProjectCard::Vodka => self.vodka_releases = releases,
                                HomeProjectCard::VodkaRdna => self.vodka_rdna_releases = releases,
                                HomeProjectCard::SherexAmd => self.sherex_releases = releases,
                                HomeProjectCard::Jaxe => self.jaxe_releases = releases,
                                HomeProjectCard::RadeonCity => self.radeon_city_releases = releases,
                                HomeProjectCard::Clancy => self.clancy_releases = releases,
                                HomeProjectCard::StivenLvdk => self.stiven_releases = releases,
                                HomeProjectCard::ProjectKovak => self.kovak_releases = releases,
                                HomeProjectCard::Shadder => self.shadder_releases = releases,
                                HomeProjectCard::LarpMoreBetter => self.larp_more_better_releases = releases,
                                HomeProjectCard::VictoryBogdy => self.victory_bogdy_releases = releases,
                                _ => {}
                            }
                            self.notify_project_updates(Some(card));
                        }
                        Err(error) => {
                            // Keep the previous result; the card displays this refresh error.
                            self.engine_release_errors.insert(card, error);
                        }
                    }
                }
                                WorkerEvent::ExternalEngineInstallFinished(result) => {
                    self.working = false;
                    self.installing = false;
                    self.progress = None;
                    match result {
                        Ok(record) => {
                            let record_gpu = external_engine_record_gpu(&record);
                            // Primeira instalação (incluindo após desinstalar): Series S.
                            // Atualizações/reinstalações de um port existente conservam a escolha.
                            if !self.config.external_engine_installations.iter().any(|item| item.project == record.project && external_engine_installation_files_exist(item)) {
                                self.config.set_engine_console(record.project, EngineConsoleMode::SeriesS);
                            }
                            self.config.external_engine_installations.retain(|item| {
                                !(item.project == record.project && external_engine_record_gpu(item) == record_gpu)
                            });
                            let mut record = record.clone();
                            if matches!(record.project, HomeProjectCard::VodkaRdna | HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity | HomeProjectCard::Clancy) {
                                if let Err(err) = sync_managed_game_path(&mut record, self.config.game_root_dir.as_deref()) {
                                    self.error_dialog = Some(format!("RA-ENGINE-GAME-002\n{err:#}"));
                                }
                                performance_profiles::invalidate(ctx);
                            } else if let Some(game_dir) = self.config.game_root_dir.clone().filter(|_| record.game_dir.is_none()) {
                                if matches!(record.project, HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe) {
                                    record.game_dir = Some(game_dir.clone());
                                    if record.project == HomeProjectCard::Jaxe { record.game_executable = Some(game_dir.join("game_scarlett_master.exe")); }
                                    if let Ok(data) = serde_json::to_vec_pretty(&record) { let _ = fs::write(record.path.join("runnerauto-engine.json"), data); }
                                }
                            }
                            if self.operation==Operation::Install && !record.linked {
                                let caps=self.caps_for(record_gpu.unwrap_or(self.gpu.vendor));
                                let target=performance_profiles::Target::external_mode(&self.config.install_root,&record,caps,true);
                                self.seed_runner(ctx,target);
                            }
                            self.config.external_engine_installations.push(record.clone());
                            dedupe_external_engine_installations(&mut self.config.external_engine_installations, Some(&record.path));
                            if matches!(record.project, HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity | HomeProjectCard::MiniXs | HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe) {
                                self.config.active_engine_path = Some(record.path.clone());
                                self.config.active_id = None;
                                self.selected_home_project = record.project;
                            }
                            save_config(&self.config);
                            self.refresh_saves();
                            self.disk = None;
                            self.disk_dirty = true;
                            // Preserve the current screen when an installation finishes.
                            self.finish_package(record.project.label(),&record.version,&record.path,Some(record.project));
                        }
                        Err(error) => {
                            if error.starts_with("RA-RECOVERY-CANCEL") {
                                self.status=self.operation.cancelled(self.locale).into();
                            } else if error.starts_with("RA-RECOVERY") {
                                self.status=self.tr("Falha na recuperação. Verifique o espaço livre e as permissões e tente novamente.","Recovery failed. Check free space and permissions and try again.","Error de recuperación. Comprueba el espacio libre y los permisos e inténtalo de nuevo.").into();
                                self.error_dialog=Some(format!("{}\n{}",self.status,error));
                            } else if error.starts_with("RA-INTEGRITY-FAILED") || error.starts_with("RA-INTEGRITY-MISSING") {
                                self.status = format!("{} · SHA-256",self.operation.failed(self.locale));
                                self.error_dialog = Some(integrity_message(self.locale, error));
                            } else {
                                self.status = self.operation.failed(self.locale).into();
                                self.error_dialog = Some(format!("RA-ENGINE-INSTALL-001\n{}\n\n{}", self.tr(
                                "A operação de instalação ou registro do motor não foi concluída. Consulte o detalhe técnico abaixo.",
                                "The engine installation or registration did not complete. See the technical details below.",
                                "La instalación o el registro del motor no se completó. Consulta el detalle técnico a continuación."), error));
                            }
                        }
                    }
                }
                WorkerEvent::ExternalEngineLaunchFinished(project, result) => {
                    #[cfg(target_os="linux")]
                    if let (Some(capture), Ok((child,_,_)))=(self.proton_capture.take(), &result) {
                        self.start_linux_fps(Some(capture),child.id(),None,Some(project));
                    }
                    self.working = false;
                    self.game_launch_pending = false;
                    match result {
                        Ok((child, log_path, runtime_name)) => {
                            // Todos os ports externos entram pelo runtime CLI ou pelo script sem launcher.
                            self.native_launcher_root_pid = None;
                            self.start_save_monitor();
                            #[cfg(windows)]
                            self.start_fps(child.id(), None);
                            self.game_process = Some(child);
                            self.game_process_name = Some(runtime_name.clone());
                            self.game_started = Some(Instant::now());
                            self.game_launch_watch_until = Some(Instant::now() + Duration::from_secs(45));
                            self.process_scan_checked = Instant::now() - Duration::from_secs(5);
                            self.game_log = Some(log_path);
                            self.pipeline_installation_id = None;
                            self.pipeline_log_offsets.clear();
                            self.pipeline_completion_notified = false;
                            self.pipeline_check_at = Instant::now();
                            let success = i18n::ui_message(self.locale, "{project} started directly via {runtime}.", &[("project", project.label()), ("runtime", &runtime_name)]);
                            self.status = success;
                            self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} started directly via {runtime}.", &[("project", project.label()), ("runtime", &runtime_name)]));
                            self.minimize_after_game_launch = self.config.minimize_on_game_start;
                            self.retry_action = None;
                        }
                        Err(error) => {
                            self.save_session = None;
                            self.active_game_session_key = None;
                            self.game_launch_pending = false;
                            self.game_process = None;
                            self.native_launcher_root_pid = None;
                            self.game_process_name = None;
                            self.external_game_pid = None;
                            self.watched_game_pid = None;
                            self.game_launch_watch_until = None;
                            self.game_started = None;
                            self.game_log = None;
                            self.pipeline_installation_id = None;
                            self.pipeline_log_offsets.clear();
                            self.pipeline_completion_notified = false;
                            self.stopping_game = false;
                            self.game_launch_pending = false;
                            self.retry_action = None;
                            self.status = i18n::ui_message(self.locale,"Could not start {project}.",&[("project",project.label())]);
                            let hint = i18n::ui_text(self.locale,"Check the game folder, runtime files and launch log.");
                            let (code, detail) = match project {
                                HomeProjectCard::RadeonCity => ("RA-RC-PLAY-001",hint.as_str()),
                                HomeProjectCard::StivenLvdk => ("RA-STIVEN-PLAY-001",hint.as_str()),
                                HomeProjectCard::Clancy => ("RA-CLANCY-PLAY-001",hint.as_str()),
                                HomeProjectCard::SherexAmd => ("RA-SHEREX-PLAY-002", "O script de inicialização Sherex não conseguiu iniciar o jogo. Confira a Pasta do Game e o log."),
                                HomeProjectCard::Jaxe => ("RA-JAXE-PLAY-002", "O JAXE CLI não conseguiu iniciar o executável informado. Confira se a GPU AMD é RX 6000+, se a release está atualizada e consulte o log de inicialização."),
                                HomeProjectCard::ProjectKovak => ("RA-KOVAK-PLAY-004", "Não foi possível iniciar kovak.exe diretamente. Confira a integridade do pacote e os arquivos companions do runtime."),
                                HomeProjectCard::Shadder => ("RA-SHADDER-PLAY-004", "Não foi possível iniciar SHADDER (v10/v11). Confira os arquivos do runtime da release oficial."),
                                HomeProjectCard::LarpMoreBetter => ("RA-LMB-PLAY-001", hint.as_str()),
                                HomeProjectCard::VictoryBogdy => ("RA-VICTORY-PLAY-001", hint.as_str()),
                                _ => ("RA-MINIXS-PLAY-002", "O MiniXS CLI não conseguiu iniciar o jogo. Confira a Pasta do Game, os runtimes e o log de inicialização."),
                            };
                            self.error_dialog = Some(format!("{}\n{}\n\n{}", code, detail, error));
                        }
                    }
                }
                WorkerEvent::UninstallFinished(result) => {
                    self.removing_id=None;
                    self.working = false;
                    match result {
                        Ok((target, backup)) => {
                            match target {
                                LibraryTarget::LarpInstallation(id) => {
                                    self.config.installations.retain(|i| i.id != id);
                                    if self.config.active_id.as_ref() == Some(&id) {
                                        self.config.active_id = self.config.installations.iter().rev().find(|i| i.game_dir.is_some()).map(|i| i.id.clone());
                                    }
                                    if self.settings_editor.as_ref().is_some_and(|e| e.id == id) {
                                        self.settings_editor = None;
                                        if self.screen == Screen::GameSettings { self.screen = Screen::Installed; }
                                    }
                                }
                                LibraryTarget::ExternalEngine(path) => {
                                    self.config.external_engine_installations.retain(|item| item.path != path);
                                    if self.config.active_engine_path.as_ref() == Some(&path) { self.config.active_engine_path = None; }
                                }
                            }
                            save_config(&self.config);
                            self.refresh_saves();
                            self.disk = None;
                            self.disk_dirty = true;
                            self.status = self.operation.finished(self.locale).into();
                            if !backup.is_empty(){self.status.push_str(&self.tr(" · Save preservado em {backup}", " · Save kept at {backup}", " · Partida guardada en {backup}").replace("{backup}",&backup));}
                            self.notifications.push(NotificationKind::Success, self.status.clone());
                        }
                        Err(err) => {
                            self.status = self.operation.failed(self.locale).into();
                            self.error_dialog = Some(format!("RA-REMOVE-001\n{}\n\n{}", self.tr(
                                "Não foi possível remover a instalação. Feche processos relacionados e tente novamente.",
                                "Could not remove the installation. Close related processes and try again.",
                                "No se pudo eliminar la instalación. Cierra los procesos relacionados e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::SaveValidated(result) => {
                    self.working=false;
                    self.status.clear();
                    match result {
                        Ok(pending)=> self.import_dialog=Some(pending),
                        Err(error) if error=="RA-SAVE-003" => self.error_dialog=Some(format!("{error}\n{}",self.tr(
                            "O backup pertence a outro projeto. Selecione uma exportação deste projeto.",
                            "This backup belongs to another project. Select an export from this project.",
                            "La copia pertenece a otro proyecto. Selecciona una exportación de este proyecto."))),
                        Err(error) if error=="RA-SAVE-004" => self.error_dialog=Some(format!("{error}\n{}",self.tr(
                            "Selecione uma cópia fora do perfil ativo.",
                            "Select a copy outside the active profile.",
                            "Selecciona una copia fuera del perfil activo."))),
                        Err(error) if error=="RA-SAVE-006" => self.error_dialog=Some(format!("{error}\n{}",self.tr(
                            "A verificação de integridade do save falhou. Use outra cópia.",
                            "Save integrity check failed. Use a different copy.",
                            "No se pudo verificar la integridad de la partida. Usa otra copia."))),
                        Err(error)=>self.error_dialog=Some(format!("{}\n{error}",self.tr(
                        "Save recusado. Selecione uma cópia externa do projeto com um slot SARC completo em 7952987A/saves. Nenhum arquivo foi alterado.",
                        "Save rejected. Select an external copy for this project with a complete SARC slot under 7952987A/saves. No files were changed.",
                        "Partida rechazada. Elige una copia externa del proyecto con una ranura SARC completa en 7952987A/saves. No se modificó ningún archivo."))),
                    }
                }
                WorkerEvent::ImportFinished(result) => {
                    self.working = false;
                    self.disk = None;
                    self.disk_dirty = true;
                    match result {
                        Ok(path) => {
                            self.refresh_saves();
                            self.status = format!("{} {}",self.tr("Save importado e verificado em", "Save imported and verified in", "Partida importada y verificada en"),path);
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "Save importado para {path}.", "Save imported to {path}.", "Partida importada en {path}.")
                                .replace("{path}", &path));
                        }
                        Err(err) => {
                            self.status = self.tr("Falha na importação do save.", "Save import failed.", "Error al importar la partida.").to_string();
                            self.error_dialog = Some(format!("RA-SAVE-001\n{}\n\n{}", self.tr(
                                "Não foi possível importar o save. Confira a pasta de origem e tente novamente.",
                                "Could not import the save. Check the source folder and try again.",
                                "No se pudo importar la partida. Verifica la carpeta de origen e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::ExportFinished(result) => {
                    self.working = false;
                    match result {
                        Ok(path) => {
                            self.status = self.tr("Save exportado para", "Save exported to", "Partida exportada a").to_string();
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "Save exportado para {path}.", "Save exported to {path}.", "Partida exportada a {path}.")
                                .replace("{path}", &path));
                        }
                        Err(err) => {
                            self.status = self.tr("Falha ao exportar o save.", "Save export failed.", "Error al exportar la partida.").to_string();
                            self.error_dialog = Some(format!("RA-SAVE-002\n{}\n\n{}", self.tr(
                                "Não foi possível exportar o save. Confira o destino e tente novamente.",
                                "Could not export the save. Check the destination and try again.",
                                "No se pudo exportar la partida. Verifica el destino e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::CacheScanned(id, scan) => {
                    if let Some(dialog) = self.cache_dialog.as_mut() {
                        if dialog.id == id {
                            dialog.selected = scan.iter().map(|s| s.exists && s.bytes > 0).collect();
                            dialog.scan = Some(scan);
                        }
                    }
                }
                WorkerEvent::CacheCleared(result) => {
                    self.working = false;
                    match result {
                        Ok((freed, skipped)) => {
                            self.retry_action = None;
                            self.disk = None;
                            self.disk_dirty = true;
                            self.status = self.tr("Cache limpo", "Cache cleared", "Caché limpiado").to_string();
                            let message = self.tr(
                                "Cache limpo: {freed} liberados.", "Cache cleared: {freed} freed.", "Caché limpiado: {freed} liberados.")
                                .replace("{freed}", &format_bytes(freed));
                            self.notifications.push(NotificationKind::Success, if skipped > 0 {
                                self.tr("{message} {skipped} item(ns) em uso foram ignorados.", "{message} {skipped} in-use item(s) were skipped.", "{message} {skipped} elemento(s) en uso fueron ignorados.")
                                    .replace("{message}", &message).replace("{skipped}", &skipped.to_string())
                            } else { message });
                        }
                        Err(err) => {
                            self.status = self.tr("Falha ao limpar o cache.", "Cache clearing failed.", "No se pudo borrar la caché.").to_string();
                            self.error_dialog = Some(format!("RA-CACHE-001\n{}\n\n{}", self.tr(
                                "Não foi possível concluir a limpeza do cache. Feche o jogo e tente novamente.",
                                "Could not finish clearing the cache. Close the game and try again.",
                                "No se pudo completar la limpieza del caché. Cierra el juego e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::SaveInventoryChanged => self.storage_page.invalidate(),
                WorkerEvent::BackupsCleaned(removed, kept) => {
                    self.working = false;
                    self.storage_page = storage_page::State::default();
                    self.status = format!("{} {removed} · {} {kept}",
                        self.tr("Backups removidos", "Backups removed", "Copias eliminadas"),
                        self.tr("Ignorados ou bloqueados", "Skipped or locked", "Omitidos o bloqueados"));
                    self.notifications.push(if kept == 0 { NotificationKind::Success } else { NotificationKind::Warning }, self.status.clone());
                }
                WorkerEvent::ConfigureFinished(result) => {
                    self.working = false;
                    match result {
                        Ok(path) => {
                            self.status = i18n::ui_message(self.locale, "Game folder set to {path}.", &[("path", &display_path(&path))]);
                            self.notifications.push(NotificationKind::Success, &self.status);
                        }
                        Err(err) => {
                            self.status = self.tr("Não foi possível gravar a configuração do jogo.", "Could not write the game configuration.", "No se pudo escribir la configuración del juego.").to_string();
                            self.error_dialog = Some(format!("RA-GAME-003\n{}", err));
                        }
                    }
                }
                WorkerEvent::KoFiOpenFinished(result) => {
                    self.kofi_opening = false;
                    match result {
                        Ok(()) => {
                            self.status = self.tr_source("The Ko-fi support page opened in your default browser.");
                        }
                        Err(error) => {
                            self.error_dialog = Some(format!(
                                "RA-KOFI-001\n{}\n{}\nURL: {}", self.tr_source("Could not open the default browser. Copy the link below and open it manually."),
                                error, configured_kofi_url().unwrap_or_else(|| self.tr_source("Ko-fi link not configured"))
                            ));
                        }
                    }
                }
                WorkerEvent::GameProcessExited(pid, exit_code) => {
                    // Um watcher antigo nunca pode encerrar uma sessão iniciada depois dele.
                    if !self.stopping_game && self.external_game_pid == Some(pid) {
                        let game_dirs = self.active_game_scan_dirs();
                        let replacement = ops::find_game_process(&game_dirs)
                            .filter(|candidate| ops::process_is_alive(*candidate) != Some(false));
                        if let Some(next_pid) = replacement {
                            self.external_game_pid = Some(next_pid);
                            self.watched_game_pid = None;
                            self.ensure_game_exit_watcher(next_pid, ctx.clone());
                            self.status = self.tr(
                                "O processo inicial encerrou; outro processo do jogo continua ativo. Use PARAR para encerrar.",
                                "The initial process exited; another game process is still active. Use STOP to close it.",
                                "El proceso inicial terminó; otro proceso del juego sigue activo. Use DETENER para cerrarlo."
                            ).to_string();
                        } else if !self.report_unexpected_game_exit(exit_code) {
                            self.finish_game_session();
                        }
                    }
                }
                WorkerEvent::StopGameFinished(pids, result) => {
                    self.stopping_game = false;
                    match result {
                        Ok(()) => {
                            self.finish_game_session();
                        }
                        Err(error) => {
                            // Preserve the original PID snapshot for all membership checks.
                            // The stop worker result is also used below to include the launcher
                            // and descendants that may still be alive after taskkill/native stop.
                            let mut candidates = pids.clone();
                            if let Some(child) = self.game_process.as_ref() { candidates.push(child.id()); }
                            if let Some(pid) = self.external_game_pid {
                                if pids.contains(&pid) || ops::process_matches_any_dir(pid, &self.active_game_scan_dirs()) {
                                    candidates.push(pid);
                                }
                            }
                            candidates.sort_unstable();
                            candidates.dedup();
                            let still_running: Vec<u32> = candidates.into_iter()
                                .filter(|pid| ops::process_is_alive(*pid) != Some(false)).collect();
                            if still_running.is_empty() {
                                self.finish_game_session();
                            } else {
                                self.status = self.tr_source("Could not confirm that all processes stopped.");
                                self.error_dialog = Some(format!(
                                    "RA-GAME-004\n{}\n{:?}\n\n{}\n\n{}", self.tr_source("RunnerAuto tried to stop the game and its child processes. Some are still active."),
                                    still_running, self.active_game_session_key.as_deref().unwrap_or("—"), error
                                ));
                                self.process_scan_checked = Instant::now() - Duration::from_secs(5);
                            }
                        }
                    }
                }
                WorkerEvent::ConnectionProbed(reachable) => {
                    if self.connection.apply_probe(reachable, Instant::now()) {
                        if reachable {
                            let hidden = self.hidden_to_tray || self.edge_dock.hidden()
                                || launcher_window_minimized(ctx);
                            if !hidden {
                                self.note_connection_recovered();
                            }
                        } else {
                            self.note_offline();
                        }
                    }
                }
                WorkerEvent::DiskScanned(card, usage) => self.accept_usage(card, usage),
            }
        }
    }

    fn draw_setup_wizard(&mut self, ctx: &egui::Context) {
        let Some(mut wizard) = self.setup_wizard.take() else { return; };
        if let Some(rx) = &wizard.receiver {
            match rx.try_recv() {
                Ok(found) => { wizard.found = found; wizard.receiver = None; }
                Err(mpsc::TryRecvError::Disconnected) => { wizard.receiver = None; wizard.error = self.tr_source("Search interrupted. Select the folder manually.").into(); }
                Err(mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(Duration::from_millis(150)); }
            }
        }
        let mut chosen = None;
        let mut later = false;
        let pal = self.pal;
        let background = if pal.dark { Color32::from_rgb(12, 15, 17) } else { pal.bg };
        egui::CentralPanel::default().frame(Frame { fill: background, ..Default::default() }).show(ctx, |ui| {
            let width = (ui.available_width() - 32.0).clamp(120.0, 560.0);
            let estimated_height = if wizard.started { 480.0 } else { 320.0 };
            let top = ((ui.available_height() - estimated_height) / 2.0).max(16.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(top);
                ui.vertical_centered(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.set_width(width);
                        Frame { fill: pal.surface, stroke: Stroke::new(1.0_f32, pal.border_visible), rounding: Rounding::same(18.0), inner_margin: egui::Margin::same(24.0), ..Default::default() }.show(ui, |ui| {
                            ui.set_width((width - 48.0).max(72.0));
                            ui.vertical_centered(|ui| {
                                if wizard.started {
                                    let brand_width = Self::measure_brand_text(ui, "RunnerAuto", 22.0) + style::HEADER_LOGO_WIDTH + ui.spacing().item_spacing.x;
                                    ui.allocate_ui_with_layout(egui::vec2(brand_width, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| self.draw_header_brand(ui));
                                }
                                ui.add_space(22.0);
                                ui.label(RichText::new(if wizard.started { self.tr_source("02 / 02 · LOCATION") } else { self.tr_source("01 / 02 · INITIAL SETUP") }).size(11.0).color(pal.success));
                                ui.add_space(12.0);
                                if wizard.started {
                                    ui.label(RichText::new(self.tr_source("Find the game")).size(26.0).strong().color(pal.text_display));
                                } else {
                                    let welcome_width = ui.fonts(|f| f.layout_no_wrap(self.tr_source("Welcome to").into(), egui::FontId::proportional(24.0), pal.text_display).size().x);
                                    let brand_width = Self::measure_brand_text(ui, "RunnerAuto", 22.0) + style::HEADER_LOGO_WIDTH + ui.spacing().item_spacing.x;
                                    ui.allocate_ui_with_layout(egui::vec2(welcome_width + brand_width + 2.0 * ui.spacing().item_spacing.x + 12.0, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(self.tr_source("Welcome to")).size(24.0).strong().color(pal.text_display));
                                        self.draw_header_brand(ui);
                                    });
                                }
                                ui.add_space(10.0);
                                ui.label(RichText::new(self.tr_source("Configure the game folder once for all projects.")).size(14.0).color(pal.text_secondary));
                                ui.add_space(22.0);
                                let button_width = ui.available_width().min(340.0);
                                if !wizard.started {
                                    let primary = egui::Button::new(RichText::new(self.tr_source("Next")).strong().color(Color32::BLACK)).fill(pal.success).rounding(Rounding::same(9.0));
                                    if ui.add_sized([button_width, 44.0], primary).clicked() {
                                        let mut roots = vec![self.config.install_root.clone()];
                                        if let Some(parent) = self.config.install_root.parent() { roots.push(parent.to_path_buf()); }
                                        if let Some(home) = std::env::var_os("USERPROFILE") { roots.push(PathBuf::from(home).join("Desktop")); }
                                        wizard.search(roots, ctx.clone());
                                    }
                                } else {
                                    if wizard.receiver.is_some() { ui.spinner(); ui.label(self.tr_source("Searching for game_scarlett_master.exe...")); }
                                    else if wizard.found.is_empty() { ui.label(self.tr_source("No game found in quick search.")); }
                                    else {
                                        ui.horizontal_centered(|ui| {
                                            let label = self.tr_source("✓ Game folder found automatically");
                                            let label = label.trim_start_matches('✓').trim();
                                            let text_width = ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), egui::FontId::default(), pal.success).size().x);
                                            let group_width = (19.0 + ui.spacing().item_spacing.x + text_width).min(ui.available_width());
                                            ui.add_space(((ui.available_width() - group_width) / 2.0).max(0.0));
                                            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(19.0, 19.0), egui::Sense::hover());
                                            let center = icon_rect.center();
                                            ui.painter().circle_filled(center, 8.0, pal.success);
                                            let check = egui::Stroke::new(1.8_f32, egui::Color32::BLACK);
                                            ui.painter().line_segment([center + egui::vec2(-3.7, 0.0), center + egui::vec2(-0.7, 3.0)], check);
                                            ui.painter().line_segment([center + egui::vec2(-0.7, 3.0), center + egui::vec2(4.0, -3.0)], check);
                                            ui.label(RichText::new(label).strong().color(pal.success));
                                        });
                                        ui.add_space(8.0);
                                    }
                                    egui::ScrollArea::vertical().id_salt("wizard_results").max_height(150.0).show(ui, |ui| {
                                        for path in &wizard.found {
                                            ui.label(path.display().to_string());
                                            if ui.add_sized([button_width, 44.0], egui::Button::new(RichText::new(self.tr_source("Use this folder")).strong().color(Color32::BLACK)).fill(pal.success).rounding(Rounding::same(9.0))).clicked() { chosen = Some(path.clone()); }
                                            ui.add_space(12.0);
                                        }
                                    });
                                }
                                if wizard.started {
                                ui.add_space(16.0);
                                if ui.add_sized([button_width, 44.0], egui::Button::new(self.tr_source("Select folder manually")).fill(pal.surface_raised).rounding(Rounding::same(9.0))).clicked() {
                                    if let Some(path) = pick_game_folder_dialog(&self.tr_source("Select the game folder"), self.config.game_root_dir.as_deref()) {
                                        match setup_wizard::validate(&path) { Some(path) => chosen = Some(path), None => wizard.error = self.tr_source("The folder does not contain game_scarlett_master.exe.").into() }
                                    }
                                }
                                }
                                if self.config.platform == TargetOs::Linux && !self.config.require_game_folder {
                                    ui.add_space(8.);
                                    later = ui.button(self.tr("Definir pasta depois", "Choose folder later", "Elegir carpeta después")).clicked();
                                }
                                if !wizard.error.is_empty() { ui.add_space(8.0); ui.label(RichText::new(&wizard.error).color(pal.accent)); }
                                ui.add_space(20.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label(RichText::new(self.tr_source("The folder can be changed in Preferences.")).size(12.0).color(pal.text_secondary));
                            });
                        });
                    });
                });
            });
        });
        if later {
            let mut next = self.config.clone();
            next.setup_completed = true;
            match ensure_runnerauto_layout(&next.install_root).and_then(|_| save_config_checked(&next)) {
                Ok(()) => { self.config = next; return; }
                Err(error) => wizard.error = format!("{}\n{error:#}", self.tr_source("Could not save settings.")),
            }
        }
        if let Some(path) = chosen.and_then(|p| setup_wizard::validate(&p)) {
            let mut next = self.config.clone();
            next.game_root_dir = Some(path.clone());
            next.setup_completed = true;
            next.require_game_folder = false;
            match save_config_checked(&next) {
                Ok(()) => {
                    self.config.setup_completed = true;
                    self.config.require_game_folder = false;
                    self.set_global_game_root(path);
                    if let Err(error) = ensure_runnerauto_layout(&self.config.install_root) {
                        self.error_dialog = Some(format!("RA-FOLDER-001\n{}\n{error:#}", self.tr_source("Could not prepare the RunnerAuto folders.")));
                    }
                    return;
                },
                Err(error) => { wizard.error = format!("{}\n{error:#}", self.tr_source("Could not save settings.")); }
            }
        }
        self.setup_wizard = Some(wizard);
    }

    fn draw_header_brand(&self, ui: &mut egui::Ui) {
        let pal = self.pal;
        // Símbolo RA isolado à esquerda; o wordmark usa a assinatura inclinada da identidade.
        let tex_id = egui::Id::new(("runnerauto_logo", pal.dark));
        let cached = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(tex_id));
        let tex = match cached {
            Some(tex) => tex,
            None => {
                let bytes = if pal.dark { LOGO_DARK_PNG } else { LOGO_LIGHT_PNG };
                let tex = ui.ctx().load_texture("runnerauto-logo", decode_rgba_png(bytes), egui::TextureOptions::LINEAR);
                ui.ctx().data_mut(|d| d.insert_temp(tex_id, tex.clone()));
                tex
            }
        };
        ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(style::HEADER_LOGO_WIDTH, style::HEADER_LOGO_HEIGHT))));

        let mut wordmark = egui::text::LayoutJob::default();
        wordmark.append("Runner", 0.0, egui::text::TextFormat {
            font_id: style::brand(22.0),
            color: pal.text_display,
            ..Default::default()
        });
        wordmark.append("Auto", 0.0, egui::text::TextFormat {
            font_id: style::brand(22.0),
            color: pal.success,
            ..Default::default()
        });
        ui.label(wordmark);
    }

    fn draw_header_navigation(&mut self, ui: &mut egui::Ui, compact: bool) {
        let pal = self.pal;
        for (screen, label, icon) in [
            (Screen::Home, self.tr("Início", "Home", "Inicio"), Icon::Home),
            (Screen::Installed, i18n::installation_text(self.locale, "navigation.installed"), Icon::Gamepad),
            (Screen::Benchmarks, i18n::installation_text(self.locale, "navigation.benchmarks"), Icon::Benchmarks),
            (Screen::Settings, self.tr("Preferências", "Preferences", "Preferencias"), Icon::Gear),
        ] {
            let active = self.screen == screen || (screen == Screen::Installed && self.screen == Screen::GameSettings);
            let tab = if compact {
                style::compact_nav(ui, &pal, label, icon, active)
            } else { style::header_tab(ui, &pal, label, icon, active) };
            if tab.clicked() {
                if screen == Screen::Benchmarks && !active { self.open_benchmarks(self.selected_home_project); }
                else { self.screen = screen; }
            }
        }
    }

    fn session_project(&self) -> Option<HomeProjectCard> {
        let key = self.active_game_session_key.as_deref()?;
        self.config.installations.iter().find(|r| r.id == key)
            .map(|r| port_manager::native_card(r.project))
            .or_else(|| self.config.external_engine_installations.iter()
                .find(|r| external_engine_key(r) == key).map(|r| r.project))
    }

    fn game_lock_hint(&self) -> &'static str {
        i18n::installation_text(self.locale,"Close the game to enable this action.")
    }

    fn stop_control(&self, ui: &mut egui::Ui, stopping: bool, project: Option<HomeProjectCard>, tooltip: Option<&str>) -> bool {
        let pal = self.pal;
        let label = if stopping { self.tr("Parando...", "Stopping...", "Deteniendo...") } else { self.tr("Parar", "Stop", "Detener") };
        let stop = ui.allocate_ui_with_layout(egui::vec2(118.0, 48.0), Layout::top_down(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let response = style::button(ui, &pal, label, BtnKind::Alert, Icon::Stop, !stopping);
            if let Some(project) = project {
                ui.label(RichText::new(project.label()).font(style::mono(10.5)).color(pal.success));
            }
            response
        }).inner;
        stop.on_hover_text(tooltip.unwrap_or(label)).clicked()
    }

    fn draw_header_play_controls(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os="linux")]
        if self.pengvin_child.is_some() || self.pengvin_active() {
            let rtl = ui.layout().prefer_right_to_left();
            if rtl { self.pengvin_play_button(ui, true); }
            self.pengvin_preset_selector(ui, "header_pengvin_preset", style::SELECT_WIDTH_HEADER);
            if !rtl { self.pengvin_play_button(ui, true); }
            return;
        }
        let pal = self.pal;
        let running = self.game_workload_active();
        // Não oferecer PARAR antes de o worker devolver um Child/PID rastreável. Durante esse
        // breve intervalo o clique poderia encerrar uma sessão vazia e o launcher criar o jogo
        // alguns milissegundos depois, deixando um processo órfão fora do controle do app.
        let awaiting_process_handle = self.game_launch_pending
            && self.game_process.is_none()
            && self.external_game_pid.is_none()
            && !self.stopping_game;
        if awaiting_process_handle {
            let _ = style::button(ui, &pal,
                self.tr("Iniciando...", "Starting...", "Iniciando..."),
                BtnKind::Success, Icon::Play, false);
            return;
        }
        if running {
            if self.stop_control(ui, self.stopping_game, self.session_project(), self.game_process_name.as_deref()) {
                self.stop_game(ui.ctx().clone());
            }
            return;
        }

        let selected_external_project = self.selected_external_launch_project();
        let selected_external_record = selected_external_project.and_then(|project| self.external_engine_installation(project));
        let external_engine_selected = selected_external_project.is_some();
        let selected_native_record = if external_engine_selected {
            None
        } else if self.screen == Screen::Home {
            self.installed_record_for_selection()
        } else {
            self.active_installation_index().and_then(|i| self.config.installations.get(i)).cloned()
        };
        let managed_external = matches!(selected_external_project, Some(HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity | HomeProjectCard::MiniXs | HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd));
        let direct_exe_engine_selected = selected_external_project == Some(HomeProjectCard::Jaxe);
        let launch_supported = selected_external_project
            .map(HomeProjectCard::has_play_integration)
            .unwrap_or_else(|| self.screen != Screen::Home || self.selected_home_project.has_play_integration());
        let installed = if external_engine_selected {
            selected_external_record.as_ref().is_some_and(|record| record.executable.is_file())
        } else { selected_native_record.as_ref().is_some_and(|record| record.path.is_dir()) };
        let ready = if !launch_supported {
            false
        } else if managed_external {
            selected_external_record.as_ref().map(|record| record.executable.is_file()
                && resolve_engine_game_dir(record, self.config.game_root_dir.as_deref()).is_some())
                .unwrap_or(false)
        } else if direct_exe_engine_selected {
            selected_external_record.as_ref().map(|record| {
                record.executable.is_file() && record.game_executable.as_ref()
                    .map(|game| game.is_file() && game.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("exe")).unwrap_or(false))
                    .unwrap_or(false)
            }).unwrap_or(false)
        } else if external_engine_selected {
            selected_external_record.as_ref().map(|record| record.executable.is_file()).unwrap_or(false)
        } else {
            selected_native_record.as_ref().and_then(|r| r.game_dir.as_ref().map(|p| (r, p)))
                .map(|(r, p)| r.path.is_dir() && p.join("game_scarlett_master.exe").is_file())
                .unwrap_or(false)
        };
        let play_kind = if ready { BtnKind::Success } else { BtnKind::Primary };
        let play_enabled = installed && !self.working && launch_supported && selected_external_project.map_or(true, |project| self.external_engine_supported(project));
        let play_response = style::header_play(ui, &pal, self.tr("Jogar", "Play Game", "Jugar"), play_kind, Icon::Play, play_enabled);
        if play_enabled { style::glow::button_border(ui, &play_response, play_response.rect.height() * 0.5, pal.success); }
        if play_response.on_hover_text(if !launch_supported {
                self.tr("A integração de execução do VODKA ainda não está disponível. O botão permanecerá desabilitado.", "VODKA launch integration is not available yet. The button will remain disabled.", "La integración de inicio de VODKA aún no está disponible. El botón permanecerá deshabilitado.")
            } else if managed_external && !ready {
                self.tr("Configure Pasta do Game em Instalados para iniciar este projeto.", "Set the game folder in Installed to launch this project.", "Configure la carpeta del juego en Instalados para iniciar este proyecto.")
            } else if selected_external_project == Some(HomeProjectCard::MiniXs) {
                self.tr("Inicia MiniXS diretamente e prepara o runtime D3D12 se necessário.", "Starts MiniXS directly and prepares D3D12 if needed.", "Inicia MiniXS directamente y prepara D3D12 si es necesario.")
            } else if selected_external_project == Some(HomeProjectCard::SherexAmd) {
                self.tr("Executa JOGAR-sem-launcher.cmd com a Pasta do Game configurada.", "Runs JOGAR-sem-launcher.cmd with the configured game folder.", "Ejecuta JOGAR-sem-launcher.cmd con la carpeta del juego configurada.")
            } else if direct_exe_engine_selected && selected_external_record.as_ref().and_then(|r| r.game_executable.as_ref()).is_none() {
                    self.tr("Configure o executável do jogo em Instalados para iniciar diretamente pelo JAXE CLI.", "Set the game executable in Installed to launch directly through JAXE CLI.", "Configura el ejecutable del juego en Instalados para iniciar directamente con JAXE CLI.")

            } else if direct_exe_engine_selected {
                    self.tr("Inicia o executável do jogo pelo JAXE CLI, sem abrir o launcher gráfico.", "Starts the game executable through JAXE CLI without opening the graphical launcher.", "Inicia el ejecutable del juego mediante JAXE CLI sin abrir el launcher gráfico.")

            } else if external_engine_selected && !managed_external {
                self.tr("A integração de execução deste motor ainda não está disponível.", "Launch integration for this engine is not available yet.", "La integración de ejecución de este motor aún no está disponible.")
            } else {
                self.tr("Iniciar o projeto instalado.", "Launch the installed project.", "Iniciar el proyecto instalado.")
            }).clicked() {
            self.request_play();
            ui.ctx().request_repaint();
        }

        let target = if let Some(record) = selected_external_record.as_ref() {
            // The external launch adapter resolves by project and detected GPU. Never edit
            // a different installation than the one the adapter would actually start.
            let same = self.external_engine_installation(record.project).is_some_and(|r| r.path == record.path);
            if same && self.external_engine_supported(record.project)
            {
                performance_profiles::Target::external(&self.config.install_root, record, self.caps_for(external_engine_record_gpu(record).unwrap_or(self.gpu.vendor))).ok()
            } else { None }
        } else {
            selected_native_record.as_ref().map(|record| performance_profiles::Target::native(record, self.caps_for(record.gpu)))
        };
        self.profile_control(ui, "header_performance_mode", target, style::SELECT_WIDTH_HEADER, true);
    }

    /// Utilitários do cabeçalho: Ajuda, Notificações e atalho de apoio Ko-fi.
    fn draw_header_utilities(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        if style::icon_button_sized_tinted(ui, &pal, Icon::Coffee, self.tr("Ko-fi · Apoiar o RunnerAuto", "Ko-fi · Support RunnerAuto", "Ko-fi · Apoyar a RunnerAuto"), true, style::KOFI_HEADER_ICON_SIZE, pal.success).clicked() {
            self.start_kofi_open();
        }
        let label = self.notification_button_label();
        let bell = style::icon_button_sized(ui, &pal, Icon::Bell, &label, true, style::TAB_ICON_SIZE);
        if let Some((kind, update)) = self.notifications.badge() {
            use notifications::NotificationKind as K;
            let color = match kind { K::Error => pal.accent, K::Warning => pal.warning, _ if update => pal.link, _ => pal.success };
            let at = bell.rect.center() + egui::vec2(8.0, -8.0);
            ui.painter().circle(at, 4.5, color, egui::Stroke::new(2.0_f32, pal.bg));
        }
        if bell.clicked() {
            self.show_notifications = !self.show_notifications;
            self.notifications.mark_read();
        }
        let help = self.tr("Ajuda & Diagnóstico", "Help & Diagnostics", "Ayuda y diagnóstico");
        if style::icon_button_sized(ui, &pal, Icon::About, help, true, style::TAB_ICON_SIZE).clicked() {
            self.screen = Screen::Help;
        }
        let shortcuts = self.tr("Atalhos", "Shortcuts", "Atajos");
        if style::icon_button_sized(ui, &pal, Icon::KeyboardEnter, shortcuts, true, style::TAB_ICON_SIZE).clicked() {
            self.open_guide();
        }
        if self.config.edge_docking.enabled && edge_docking::Controller::supported() {
            let label = i18n::ui_text(self.locale, if self.edge_dock.pinned { "dock.unpin" } else { "dock.pin" });
            let response = if self.edge_dock.pinned {
                style::icon_button_sized_tinted(ui, &pal, Icon::Pin, &label, true, style::TAB_ICON_SIZE, pal.success)
            } else { style::icon_button_sized(ui, &pal, Icon::Pin, &label, true, style::TAB_ICON_SIZE) };
            if response.clicked() { self.edge_dock.pinned = !self.edge_dock.pinned; ui.ctx().request_repaint(); }
        }
    }

    /// Nome do botão de notificações (tooltip): contador só quando há itens não lidos.
    fn notification_button_label(&self) -> String {
        let base = self.tr("Notificações", "Notifications", "Notificaciones");
        if self.notifications.unread() > 0 {
            format!("{base}  {}", self.notifications.unread())
        } else {
            base.to_string()
        }
    }

    /// Largura do texto em caixa alta com a mesma métrica dos controles do cabeçalho.
    fn measure_header_text(ui: &mut egui::Ui, text: &str, size: f32, spacing: f32) -> f32 {
        let job = egui::text::LayoutJob::single_section(text.to_uppercase(), egui::text::TextFormat {
            font_id: style::mono(size),
            extra_letter_spacing: spacing,
            ..Default::default()
        });
        ui.fonts(|f| f.layout_job(job)).size().x
    }

    /// Largura das abas de navegação, usando o mesmo cálculo de `style::header_tab` (texto + ícone).
    fn navigation_width(&self, ui: &mut egui::Ui) -> f32 {
        let labels = [
            self.tr("Início", "Home", "Inicio"),
            i18n::installation_text(self.locale, "navigation.installed"),
            i18n::installation_text(self.locale, "navigation.benchmarks"),
            self.tr("Preferências", "Preferences", "Preferencias"),
        ];
        let icon_w = style::TAB_ICON_SIZE + style::HEADER_GAP;
        let mut total = 0.0;
        for (index, label) in labels.iter().enumerate() {
            total += Self::measure_header_text(ui, label, style::FS_LABEL, style::LS_CAPS) + icon_w + style::HEADER_PAD * 2.0;
            if index > 0 { total += 8.0; }
        }
        total
    }

    /// Largura dos utilitários: Ajuda, Notificações e atalho de apoio Ko-fi.
    fn utilities_width(&self, _ui: &mut egui::Ui) -> f32 {
        let count = if self.config.edge_docking.enabled && edge_docking::Controller::supported() { 5.0 } else { 4.0 };
        style::ICON_BUTTON_SIZE * count + style::SP_SM * (count - 1.0)
    }

    /// Botão Jogar + seletor de modo de desempenho.
    fn play_controls_width(&self, _ui: &mut egui::Ui) -> f32 {
        style::SELECT_WIDTH_HEADER + 8. + 130.
    }

    fn measure_brand_text(ui: &mut egui::Ui, text: &str, size: f32) -> f32 {
        let job = egui::text::LayoutJob::single_section(text.to_owned(), egui::text::TextFormat {
            font_id: style::brand(size),
            ..Default::default()
        });
        ui.fonts(|f| f.layout_job(job)).size().x
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        // Três faixas de layout decididas por medição real, não por tamanho de janela: a marca fica
        // sempre na primeira linha, e navegação/utilitários nunca se intercalam ao quebrar a linha.
        let available = ui.available_width().max(1.0);
        let brand_w = Self::measure_brand_text(ui, "RunnerAuto", 22.0) + style::HEADER_LOGO_WIDTH + 22.0;
        let nav_w = self.navigation_width(ui);
        let util_w = self.utilities_width(ui);
        let play_w = self.play_controls_width(ui);

        ui.spacing_mut().item_spacing = egui::vec2(8., 4.);
        ui.spacing_mut().interact_size.y = 44.;
        let rtl = Layout::right_to_left(Align::Center);
        let compact_nav = 4. * (style::ICON_BUTTON_SIZE) + 24.;
        let tools = |app: &mut Self, ui: &mut egui::Ui, compact:bool| {
            app.draw_header_navigation(ui, compact);
            let (r, _) = ui.allocate_exact_size(egui::vec2(5., 24.), egui::Sense::hover());
            ui.painter().vline(r.center().x, r.y_range(), egui::Stroke::new(1.0_f32, app.pal.border_visible));
            app.draw_header_utilities(ui);
        };
        let logo_gap=20.;
        let fixed=brand_w+logo_gap+util_w+play_w+36.;
        if available >= fixed+compact_nav {
            ui.horizontal(|ui| {
                self.draw_header_brand(ui);
                ui.add_space(logo_gap);
                tools(self,ui,available < fixed+nav_w);
                ui.with_layout(rtl, |ui| self.draw_header_play_controls(ui));
            });
        } else if available >= brand_w+logo_gap+compact_nav+util_w+24. {
            ui.horizontal(|ui| {
                self.draw_header_brand(ui);
                ui.add_space(logo_gap);
                tools(self,ui,available < brand_w+logo_gap+nav_w+util_w+24.);
            });
            ui.horizontal(|ui|ui.with_layout(rtl,|ui|self.draw_header_play_controls(ui)));
        } else {
            if available >= compact_nav+util_w+24. {
                ui.horizontal(|ui| self.draw_header_brand(ui));
                ui.horizontal(|ui| tools(self,ui,true));
            } else {
                ui.horizontal(|ui| {
                    if available >= brand_w+logo_gap+compact_nav+8. {
                        self.draw_header_brand(ui);
                    } else {
                        ui.label(egui::RichText::new("RA").font(style::brand(20.)).color(self.pal.success));
                    }
                    ui.add_space(logo_gap);
                    self.draw_header_navigation(ui,true);
                });
                ui.horizontal(|ui|self.draw_header_utilities(ui));
            }
            ui.horizontal(|ui|ui.with_layout(rtl,|ui|self.draw_header_play_controls(ui)));
        }
    }

    /// Auxiliar de testes para contar cards visíveis (no máximo cinco).
    #[cfg(test)]
    fn project_gallery_columns_for_width(width: f32, card_width: f32, gap: f32) -> usize {
        ((width.max(0.0) + gap + 0.5) / (card_width + gap)).floor().clamp(1.0, 5.0) as usize
    }

    /// Interpolação exponencial da galeria; independente da taxa de quadros.
    fn project_gallery_interpolate(current: f32, target: f32, dt: f32, reduce_motion: bool) -> f32 {
        if reduce_motion {
            target
        } else {
            let blend = 1.0 - (-dt.clamp(0.0, 0.05) / 0.17).exp();
            current + (target - current) * blend
        }
    }

    /// Wide cover for the installed panel: the textless motif, whole and centred.
    fn hero_art(&mut self, ui: &egui::Ui, rect: egui::Rect, card: HomeProjectCard) {
        let pal = self.pal;
        let id = egui::Id::new(("installed-hero-art", card, pal.dark));
        let texture = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
            let mut art = new_ports::hero_art_image(card);
            // The source artwork has a dark matte. Keep the established dark-theme
            // blend, but never convert artwork brightness to alpha in the light theme:
            // doing so fades metallic details and turns the highlights nearly white.
            if pal.dark {
                for pixel in &mut art.pixels {
                    let [r, g, b, a] = pixel.to_srgba_unmultiplied();
                    let peak = r.max(g).max(b) as f32;
                    let opacity = ((peak - 18.) / 76.).clamp(0., 1.);
                    *pixel = egui::Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * opacity) as u8);
                }
            }
            let texture = ui.ctx().load_texture(format!("hero-{card:?}-{}", pal.dark), art, egui::TextureOptions::LINEAR);
            ui.data_mut(|d| d.insert_temp(id, texture.clone()));
            texture
        });
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0., pal.surface);
        let size = texture.size_vec2();

        // In the light theme, give each original, unmodified artwork a compact
        // dark display stage. The rest of the details panel and all its text remain
        // on the normal light surface, preserving the existing text contrast.
        let light_stage = !pal.dark;
        let scale = if light_stage {
            ((rect.height() - 22.).max(1.) / size.y).min(rect.width() * 0.56 / size.x)
        } else {
            (rect.height() / size.y).min(rect.width() * 0.56 / size.x)
        };
        let art = egui::Rect::from_center_size(
            egui::pos2(rect.right() - rect.width() * 0.27, rect.center().y),
            size * scale,
        );
        if light_stage {
            let stage = art.expand(9.).intersect(rect);
            painter.rect_filled(stage, egui::Rounding::same(13.), egui::Color32::from_rgb(13, 18, 16));
            painter.rect_stroke(
                stage,
                egui::Rounding::same(13.),
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(48, 63, 54)),
            );
        }
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let tint = if pal.dark { egui::Color32::from_gray(220) } else { egui::Color32::WHITE };
        painter.image(texture.id(), art, uv, tint);
    }

    fn draw_project_card_art(&mut self, ui: &egui::Ui, rect: egui::Rect, card: HomeProjectCard) {
        self.tinted_art(ui,rect,card,1.0);
    }

    fn card_texture(&mut self, ctx: &egui::Context, card: HomeProjectCard) -> (egui::TextureId, egui::Vec2) {
        if !self.card_textures.contains_key(&card) {
            // Cards parcialmente visíveis podem exceder cinco; cache limitado ao catálogo.
            while self.card_textures.len() >= HomeProjectCard::ALL.len() {
                if let Some(oldest) = self.card_texture_order.pop_front() {
                    self.card_textures.remove(&oldest);
                } else { break; }
            }
            let texture = ctx.load_texture(
                format!("card-bg-{:?}", card),
                new_ports::card_art(card),
                egui::TextureOptions::LINEAR,
            );
            self.card_textures.insert(card, texture);
        }
        self.card_texture_order.retain(|item| *item != card);
        self.card_texture_order.push_back(card);
        let texture = &self.card_textures[&card];
        (texture.id(), texture.size_vec2())
    }

    fn tinted_art(&mut self,ui:&egui::Ui,rect:egui::Rect,card:HomeProjectCard,light:f32){
        // Cards fora do viewport não precisam de textura: evita decodificar e descartar imagens
        // continuamente enquanto o layout horizontal mede todos os itens da galeria.
        if !rect.intersects(ui.clip_rect()) {
            return;
        }
        let (texture_id, size) = self.card_texture(ui.ctx(), card);
        let ratio = (rect.width() / rect.height()) / (size.x / size.y);
        let (u, v) = if ratio >= 1.0 { (1.0, 1.0 / ratio) } else { (ratio, 1.0) };
        let top = (1.0 - v) / 2.0;
        let uv = egui::Rect::from_min_size(egui::Pos2::new((1.0 - u) / 2.0, top), egui::Vec2::new(u, v));
        egui::Image::new((texture_id, rect.size()))
            .uv(uv).tint(egui::Color32::from_gray((255.0*light) as u8))
            .rounding(Rounding::same(style::project_card_rounding(rect.height() / style::PROJECT_CARD_ASPECT)))
            .paint_at(ui, rect);
    }

    /// Há uma instalação deste projeto presente no disco?
    fn home_card_is_installed(&self, card: HomeProjectCard) -> bool {
        if card == HomeProjectCard::PengVIn { return self.config.pengvin.linked(); }
        port_manager::has_installation(&self.config, card, self.gpu.vendor, false)
    }

    /// Selo exibido somente quando o pacote da release foi comparado com um SHA-256 oficial.
    fn home_card_sha256_verified(&self, card: HomeProjectCard) -> bool { port_manager::has_installation(&self.config, card, self.gpu.vendor, true) }


    fn select_home_project(&mut self, card: HomeProjectCard) {
        if self.selected_home_project == card {
            return;
        }
        self.show_release_notes = false;
        self.selected_home_project = card;
        if card == HomeProjectCard::PengVIn {
            self.status = "PengVIn · Linux x86_64".into();
            return;
        }
        if let Some(project) = card.larp_kind() {
            self.selected_project = project;
            self.selected_release_tag.clear();
            if let Some(record) = self.config.installations.iter().find(|i| {
                i.project == project && i.platform == self.config.platform && i.gpu == self.gpu.vendor
            }) {
                self.config.active_id = Some(record.id.clone());
            }
            self.status = self.tr(
                "{} selecionado no catálogo.",
                "{} selected in the catalog.",
                "{} seleccionado en el catálogo.",
            ).replace("{}", card.label());
            save_config(&self.config);
        } else {
            self.status = self.tr(
                "{} selecionado. O motor será integrado sem instalar o launcher de terceiros.",
                "{} selected. The engine will be integrated without installing the third-party launcher.",
                "{} seleccionado. El motor se integrará sin instalar el launcher de terceros.",
            ).replace("{}", card.label());
        }
    }

    fn draw_home_project_card(
        &mut self,
        ui: &mut egui::Ui,
        card: HomeProjectCard,
        width: f32,
        gallery_width: f32,
        step: f32,
        keyboard_navigation_handled: &mut bool,
    ) {
        use egui::Vec2;
        let pal = self.pal;
        // IDs persistentes por projeto mantêm a navegação por teclado estável mesmo quando
        // o usuário desloca a galeria ou muda a largura da janela.
        // Altura e escala vêm da mesma largura calculada em `project_gallery_metrics`,
        // então todos os detalhes do card crescem junto com a janela.
        let height = width * style::PROJECT_CARD_ASPECT;
        let scale = style::project_card_scale(width);
        let rounding = style::project_card_rounding(width);
        // O card da galeria recebe o mesmo shader Multi Card Glow Hover das demais páginas.
        // A arte é insetada em 2 px para deixar o aro iluminado visível ao redor do thumbnail.
        let mut rect = egui::Rect::NOTHING;
        style::card_frame(&pal)
            .inner_margin(Margin::ZERO)
            .rounding(Rounding::same(rounding))
            .show(ui, |card_ui| {
                let (card_rect, _) = card_ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
                rect = card_rect;
                self.draw_project_card_art(card_ui, card_rect.shrink(2.0), card);
            });
        let card_id = egui::Id::new(("home-project-card", card));
        let response = ui.interact(rect, card_id, egui::Sense::click());
        let selected = self.selected_home_project == card;
        self.card_details(ui,card,&response,selected,scale,true);
        let focused=response.has_focus();
        // As setas do teclado navegam somente quando um card da galeria tem foco.
        let (key_left, key_right) = ui.input(|input| (
            input.key_pressed(egui::Key::ArrowLeft),
            input.key_pressed(egui::Key::ArrowRight),
        ));
        if focused && !*keyboard_navigation_handled && (key_left || key_right) {
            // Só o card que tinha foco no início do frame consome a tecla. Sem esta
            // trava, o foco solicitado ao próximo card poderia fazê-lo consumir a
            // mesma tecla ainda neste frame e saltar mais de um projeto.
            *keyboard_navigation_handled = true;
            let visible = self.filtered_home_projects();
            let current_index = visible.iter().position(|candidate| *candidate == card).unwrap_or(0);
            let next_index = if key_left {
                current_index.saturating_sub(1)
            } else {
                (current_index + 1).min(visible.len() - 1)
            };
            let next_card = visible[next_index];
            if next_card != card {
                self.select_home_project(next_card);
                let next_left = next_index as f32 * step;
                let next_right = next_left + width;
                let visible_left = self.project_gallery_target_offset;
                let visible_right = visible_left + gallery_width;
                if next_left < visible_left {
                    self.project_gallery_target_offset = next_left;
                } else if next_right > visible_right {
                    self.project_gallery_target_offset = next_right - gallery_width;
                }
                self.project_gallery_target_offset = self.project_gallery_target_offset.clamp(0.0, self.project_gallery_max_scroll);
                ui.ctx().memory_mut(|memory| memory.request_focus(egui::Id::new(("home-project-card", next_card))));
                ui.ctx().request_repaint();
            }
        }

        if response.clicked() && !self.project_gallery_drag_moved {
            self.select_home_project(card);
            ui.ctx().request_repaint();
        }
    }

    fn card_details(&self,ui:&egui::Ui,card:HomeProjectCard,response:&egui::Response,selected:bool,scale:f32,details:bool){
        use egui::{Align2, Color32, Pos2, Vec2};
        let rect=response.rect;
        let (width,height)=(rect.width(),rect.height());
        let rounding=style::project_card_rounding(width);
        let pal=self.pal;
        let focused = response.has_focus();
        let ctx = ui.ctx().clone();
        let hover_t = ctx.animate_bool_with_time(response.id.with("hover"), response.hovered(), 140.0);

        if selected {
            // Indicador de seleção discreto; os antigos traços em "L" nos cantos foram
            // removidos para deixar a arte do card limpa.
            let center = rect.right_top() + Vec2::new(-15.0, 15.0) * scale;
            ui.painter().circle_filled(center, 8.5 * scale, pal.success);
            let check = Stroke::new(1.6 * scale.clamp(1.0, 1.8), if pal.dark { Color32::BLACK } else { Color32::WHITE });
            ui.painter().line_segment([center + Vec2::new(-3.5, 0.0) * scale, center + Vec2::new(-0.8, 2.8) * scale], check);
            ui.painter().line_segment([center + Vec2::new(-0.8, 2.8) * scale, center + Vec2::new(4.0, -3.0) * scale], check);
        }

        // Seleção e hover usam o verde de identidade do RunnerAuto, sem realces brancos.
        let border_rgb = if focused || selected {
            pal.success
        } else if response.hovered() {
            pal.success.gamma_multiply(0.62)
        } else {
            Color32::from_rgb(55, 55, 62)
        };
        let line_scale = scale.clamp(1.0, 1.6);
        let border_width = if focused || selected { 2.0 * line_scale } else { (1.0 + 0.25 * hover_t) * line_scale };
        ui.painter().rect_stroke(rect.shrink(border_width * 0.5 + 0.5), Rounding::same(rounding - border_width * 0.5), Stroke::new(border_width, border_rgb));
        if focused {
            ui.painter().rect_stroke(rect.expand(2.0 * line_scale), Rounding::same(rounding + 2.0 * line_scale), Stroke::new(line_scale, pal.success.gamma_multiply(0.72)));
        }

        // Selo de "instalado": traço fino monocromático, sem preenchimento colorido.
        if !details {return;}
        let installed = self.home_card_is_installed(card);
        if installed {
            let c = rect.left_bottom() + Vec2::new(14.0, -14.0) * scale;
            let v = |x: f32, y: f32| Vec2::new(x, y) * scale;
            let ink = Color32::from_rgb(214, 215, 224);
            ui.painter().circle(c, 7.5 * scale, Color32::from_rgba_unmultiplied(8, 12, 14, 210), Stroke::new(line_scale, ink));
            let line = Stroke::new(1.15 * line_scale, ink);
            ui.painter().line_segment([c + v(0.0, -4.0), c + v(0.0, 1.0)], line);
            ui.painter().add(egui::Shape::line(
                vec![c + v(-2.4, -1.0), c + v(0.0, 1.0), c + v(2.4, -1.0)], line,
            ));
            ui.painter().add(egui::Shape::line(
                vec![c + v(-3.6, 2.0), c + v(-3.6, 3.6), c + v(3.6, 3.6), c + v(3.6, 2.0)], line,
            ));
        }
        let sha_verified = installed && self.home_card_sha256_verified(card);

        if sha_verified {ui.painter().text(rect.left_top()+Vec2::splat(10.0*scale),Align2::LEFT_TOP,"SHA-256",style::mono(8.0*scale),pal.success);}
        let dark_ink = Color32::from_rgb(18, 14, 8);
        let (badge_fill, badge_ink) = match card {
            HomeProjectCard::PengVIn => (Color32::from_rgb(190,21,52), Color32::WHITE),
            HomeProjectCard::LarpCity => (Color32::from_rgb(85, 48, 196), Color32::WHITE),
            HomeProjectCard::LarpZero | HomeProjectCard::LarpNeo | HomeProjectCard::Vodka => (Color32::from_rgb(232, 147, 10), dark_ink),
            HomeProjectCard::LarpAmd | HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::LarpMoreBetter => (Color32::from_rgb(37, 196, 90), dark_ink),
            HomeProjectCard::MiniXs | HomeProjectCard::VictoryBogdy => (Color32::from_rgb(10, 124, 204), Color32::WHITE),
            HomeProjectCard::Jaxe => (Color32::from_rgb(205, 70, 45), Color32::WHITE),
            HomeProjectCard::RadeonCity => (Color32::from_rgb(170, 45, 45), Color32::WHITE),
            HomeProjectCard::StivenLvdk => (style::STIVEN_PINK, dark_ink),
            HomeProjectCard::Clancy => (Color32::from_rgb(23, 109, 142), Color32::WHITE),
            HomeProjectCard::ProjectKovak => (Color32::from_rgb(33, 150, 93), Color32::WHITE),
            HomeProjectCard::Shadder => (Color32::from_rgb(205, 70, 45), Color32::WHITE),
            HomeProjectCard::LegacyUnsupported => (Color32::TRANSPARENT, Color32::TRANSPARENT),
        };
        let badge_font = 10.5 * scale;
        let badge_label = card.badge(self.locale);
        let hardware_label = card.hardware(self.locale);
        let galley = ui.painter().layout_no_wrap(badge_label.to_string(), style::sans_medium(badge_font), badge_ink);
        let badge_height = (if height < 120.0 { 19.0 } else { 21.0 }) * scale;
        let badge_rect = egui::Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + height * 0.665),
            Vec2::new((galley.size().x + 18.0 * scale).min(width - 10.0 * scale), badge_height),
        );
        ui.painter().rect_filled(badge_rect, Rounding::same(6.0 * scale), badge_fill);
        ui.painter().galley(badge_rect.center() - galley.size() / 2.0, galley, badge_ink);
        let detail_size=9.0 * scale;
        let detail_ink=Color32::from_rgb(225,226,232);
        let measured=ui.painter().layout_no_wrap(hardware_label.to_owned(),style::mono(detail_size),detail_ink);
        let fit=((width-12.0*scale)/measured.size().x.max(1.0)).clamp(0.5,1.0);
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + height * 0.835), Align2::CENTER_CENTER,
            hardware_label, style::mono(detail_size*fit), detail_ink,
        );
        if self.config.platform != TargetOs::Linux && self.config.smart_project_filter_enabled {
            let memory_status = project_memory_status(card, self.project_filter_ram_gb, self.project_filter_vram_gb);
            let (status_text, status_color) = match memory_status {
                ProjectMemoryStatus::Unverified => (self.tr("NÃO VERIFICADO", "NOT VERIFIED", "NO VERIFICADO"), pal.warning),
                ProjectMemoryStatus::ReportedUnverified => (self.tr("DADOS NÃO VERIFICADOS", "UNVERIFIED DATA", "DATOS NO VERIFICADOS"), pal.text_secondary),
                ProjectMemoryStatus::DocumentedProfile => (self.tr("PERFIL DE HARDWARE DOCUMENTADO", "DOCUMENTED HARDWARE PROFILE", "PERFIL DE HARDWARE DOCUMENTADO"), pal.success),
                ProjectMemoryStatus::PotentialPressure => (self.tr("PRESSÃO POTENCIAL", "POTENTIAL PRESSURE", "PRESIÓN POTENCIAL"), pal.warning),
            };
            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() + height * 0.93), Align2::CENTER_CENTER,
                status_text, style::mono(7.2 * scale), status_color,
            );
        }

        if response.hovered(){
        let mut tooltip = format!("{}  ·  {}  ·  {}", card.repository(), badge_label, hardware_label);
        if card==HomeProjectCard::Vodka {tooltip.push_str("  ·  RDNA 2+ · AVX2");}
        if installed {
            tooltip.push_str("  ·  ");
            tooltip.push_str(self.tr("Instalado", "Installed", "Instalado"));
        }
        if sha_verified {
            tooltip.push_str("  ·  ");
            tooltip.push_str(self.tr(
                "SHA-256 do pacote comparado antes da extração (não é uma auditoria contínua dos arquivos locais)",
                "SHA-256 package hash compared before extraction (not a continuous audit of local files)",
                "Hash SHA-256 del paquete comparado antes de extraerlo (no es una auditoría continua de archivos locales)",
            ));
        }
        if selected {
            tooltip.push_str("  ·  ");
            tooltip.push_str(self.tr("Projeto selecionado", "Selected project", "Proyecto seleccionado"));
        }
        response.clone().on_hover_text(tooltip);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("{} — {}", card.label(), if selected {
                self.tr("projeto selecionado", "selected project", "proyecto seleccionado")
            } else {
                self.tr("selecionar projeto", "select project", "seleccionar proyecto")
            }),
        ));

    }

    /// Retângulos absolutos da faixa: setas e galeria usam o mesmo topo/altura.
    /// O centro vertical dos controles é, portanto, o centro vertical dos cartões.
    fn project_gallery_control_rects(
        section_rect: egui::Rect,
        gallery_width: f32,
        gallery_height: f32,
        arrow_width: f32,
        arrow_gap: f32,
    ) -> (egui::Rect, egui::Rect, egui::Rect) {
        let block_width = gallery_width + arrow_width * 2.0 + arrow_gap * 2.0;
        let left = section_rect.center().x - block_width * 0.5;
        let top = section_rect.top();
        let back = egui::Rect::from_min_size(
            egui::pos2(left, top),
            egui::vec2(arrow_width, gallery_height),
        );
        let gallery = egui::Rect::from_min_size(
            egui::pos2(back.right() + arrow_gap, top),
            egui::vec2(gallery_width, gallery_height),
        );
        let forward = egui::Rect::from_min_size(
            egui::pos2(gallery.right() + arrow_gap, top),
            egui::vec2(arrow_width, gallery_height),
        );
        (back, gallery, forward)
    }

    fn filtered_home_projects_with(
        &self,
        gpu_filter: u8,
        vram_gb: Option<u8>,
        ram_gb: Option<u8>,
        documented_only: bool,
    ) -> home_carousel::Cards {
        if !self.config.smart_project_filter_enabled {
            return HomeProjectCard::ALL.into_iter().collect();
        }
        HomeProjectCard::filtered(gpu_filter)
            .into_iter()
            .filter(|card| {
                project_memory_status(*card, ram_gb, vram_gb) != ProjectMemoryStatus::PotentialPressure
            })
            .filter(|card| !documented_only || project_has_documented_memory_profile(*card))
            .collect()
    }

    fn project_filter_count_for(
        &self,
        gpu_filter: u8,
        vram_gb: Option<u8>,
        ram_gb: Option<u8>,
        documented_only: bool,
    ) -> usize {
        self.filtered_home_projects_with(gpu_filter, vram_gb, ram_gb, documented_only).len()
    }

    fn filtered_home_projects_for_gpu(&self, gpu_filter: u8) -> home_carousel::Cards {
        self.filtered_home_projects_with(
            gpu_filter,
            self.project_filter_vram_gb,
            self.project_filter_ram_gb,
            self.project_filter_documented_only,
        )
    }

    fn filtered_home_projects(&self) -> home_carousel::Cards {
        if self.config.platform == TargetOs::Linux {
            let mut cards = home_carousel::Cards::new();
            cards.push(HomeProjectCard::PengVIn);
            if self.config.installations.iter().any(|r| r.platform == TargetOs::Linux && r.project == ProjectKind::LarpCity && r.path.is_dir())
                || self.larp_city_releases.iter().any(|r| r.assets.iter().any(|a| !a.name.to_ascii_lowercase().contains("update") && asset_is_compatible(ProjectKind::LarpCity,r,a,TargetOs::Linux,self.gpu.vendor))) {
                cards.push(HomeProjectCard::LarpCity);
            }
            for p in PROTON_PORTS {
                if self.external_engine_supported(p) { cards.push(p); }
            }
            return cards;
        }
        self.filtered_home_projects_for_gpu(self.project_filter)
    }

    fn ensure_selected_project_visible(&mut self) {
        let visible = self.filtered_home_projects();
        self.carousel.reset();
        if !visible.contains(&self.selected_home_project) {
            if let Some(first) = visible.first().copied() {
                self.select_home_project(first);
            }
        }
        self.project_gallery_scroll_offset = 0.0;
        self.project_gallery_target_offset = 0.0;
        self.project_gallery_max_scroll = 0.0;
    }

    fn reset_project_filters(&mut self) {
        self.project_filter = 0;
        self.project_filter_vram_gb = None;
        self.project_filter_ram_gb = None;
        self.project_filter_documented_only = false;
        self.ensure_selected_project_visible();
    }

    /// Barra compacta do filtro inteligente na Home: gatilho à esquerda, GPU centralizada
    /// e quantidade filtrada à direita. O painel detalhado continua recolhível abaixo da barra.
    fn draw_project_filter(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let width = ui.available_width().max(1.0);
        let compact_ring=self.config.infinite_carousel && ui.ctx().screen_rect().height()<980.;
        let mut next_gpu = self.project_filter;
        let mut next_vram = self.project_filter_vram_gb;
        let mut next_ram = self.project_filter_ram_gb;
        let mut next_documented = self.project_filter_documented_only;
        let mut changed = false;
        let mut toggle_panel = false;

        let all_count = self.project_filter_count_for(0, next_vram, next_ram, next_documented);
        let all_tab_title = self.tr("Todos", "All", "Todos").to_string();
        let amd_count = self.project_filter_count_for(1, next_vram, next_ram, next_documented);
        let nvidia_count = self.project_filter_count_for(2, next_vram, next_ram, next_documented);
        let visible_count = self.project_filter_count_for(next_gpu, next_vram, next_ram, next_documented);
        let count_word = if visible_count == 1 {
            self.tr("projeto", "project", "proyecto")
        } else {
            self.tr("projetos", "projects", "proyectos")
        };
        let right_label = format!("{visible_count} {count_word}");
        let tab_labels = [
            format!("{all_tab_title} {all_count}"),
            format!("AMD {amd_count}"),
            format!("NVIDIA {nvidia_count}"),
        ];
        let tab_values = [0u8, 1u8, 2u8];

        // Reduzir margens e respiros em janelas estreitas mantém os três blocos na mesma linha.
        let nano = width < 340.0;
        let micro = width < 440.0;
        let compact = width < 620.0;
        let pad_x = if nano { 4.0 } else if micro { 6.0 } else if compact { 12.0 } else { 24.0 };
        let left_pad = if nano { 4.0 } else if micro { 6.0 } else if compact { 10.0 } else { 14.0 };
        let control_gap = if nano { 3.0 } else if micro { 4.0 } else if compact { 6.0 } else { 8.0 };
        let icon_size = if nano { 11.0 } else if micro { 13.0 } else { 16.0 };
        let label_size = if micro { style::FS_9 } else if compact { style::FS_10 } else { style::FS_12 };
        let tab_size = if micro { style::FS_9 } else if compact { style::FS_10 } else { style::FS_11 };
        let tab_pad = if nano { 4.5 } else if micro { 6.0 } else if compact { 9.0 } else { 13.0 };
        let right_size = if micro { style::FS_9 } else if compact { style::FS_10 } else { style::FS_11 };
        let key_size = if micro { style::FS_9 } else { style::FS_9_5 };
        let content_height = style::HOME_FILTER_BAR_HEIGHT - style::HOME_FILTER_BAR_PAD_Y * 2.0;
        let inner_width = (width - pad_x * 2.0).max(1.0);

        Frame::none()
        .inner_margin(Margin::symmetric(pad_x, if compact_ring {2.}else{style::HOME_FILTER_BAR_PAD_Y}))
        .show(ui, |bar| {
            bar.set_min_width(inner_width);
            let (row_rect, _) = bar.allocate_exact_size(
                egui::vec2(inner_width, content_height),
                egui::Sense::hover(),
            );
            let painter = bar.painter().clone();

            let left_galley = painter.layout_no_wrap(
                self.tr("Filtros", "Filters", "Filtros").to_string(),
                style::sans_medium(label_size),
                if pal.dark { style::HOME_FILTER_TEXT } else { pal.text_primary },
            );
            let key_galley = painter.layout_no_wrap(
                "F".to_string(),
                style::mono(key_size),
                if pal.dark { style::HOME_FILTER_MUTED } else { pal.text_secondary },
            );
            let right_galley = painter.layout_no_wrap(
                right_label.clone(),
                style::sans(right_size),
                if pal.dark { style::HOME_FILTER_MUTED } else { pal.text_secondary },
            );
            let tab_galleys: Vec<_> = tab_labels.iter().map(|label| {
                painter.layout_no_wrap(
                    label.clone(),
                    style::sans_medium(tab_size),
                    if pal.dark { style::HOME_FILTER_TEXT } else { pal.text_primary },
                )
            }).collect();

            let key_w = if nano { 14.0 } else if micro { 15.0 } else { 18.0 };
            let key_h = if nano { 15.0 } else if micro { 16.0 } else { 18.0 };
            let left_width = left_pad * 2.0
                + icon_size
                + control_gap
                + left_galley.size().x
                + control_gap
                + key_w;
            let left_height = if micro { 32.0 } else { 36.0 };
            let right_width = right_galley.size().x;
            let tab_gap = if nano { 2.5 } else if micro { 3.0 } else { 4.0 };
            let segment_widths: Vec<f32> = tab_galleys.iter()
                .map(|galley| galley.size().x + tab_pad * 2.0)
                .collect();
            let center_width = 8.0
                + segment_widths.iter().sum::<f32>()
                + tab_gap * (segment_widths.len().saturating_sub(1) as f32);
            let center_height = style::HOME_FILTER_TRACK_HEIGHT;

            let left_rect = egui::Rect::from_min_size(
                row_rect.left_top() + egui::vec2(0.0, (content_height - left_height) * 0.5),
                egui::vec2(left_width, left_height),
            );
            let center_rect = egui::Rect::from_center_size(
                row_rect.center(),
                egui::vec2(center_width, center_height),
            );
            let right_rect = egui::Rect::from_min_size(
                egui::pos2(row_rect.right() - right_width, row_rect.center().y - right_galley.size().y * 0.5),
                egui::vec2(right_width, right_galley.size().y),
            );

            // Esquerda: botão pílula com sliders, rótulo e atalho F.
            let left_response = bar.interact(
                left_rect,
                egui::Id::new("home-project-filter-trigger"),
                egui::Sense::click(),
            );
            let left_round = Rounding::same(left_height * 0.5);
            painter.rect_filled(left_rect, left_round, if pal.dark { style::HOME_FILTER_CONTROL_BG } else { pal.surface });
            painter.rect_stroke(
                left_rect,
                left_round,
                Stroke::new(
                    1.0_f32,
                    if left_response.hovered() { if pal.dark { style::HOME_FILTER_BORDER_HOVER } else { pal.success } } else { if pal.dark { style::HOME_FILTER_BORDER } else { pal.border_visible } },
                ),
            );
            let mut text_x = left_rect.left() + left_pad;
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(text_x + icon_size * 0.5, left_rect.center().y),
                egui::Vec2::splat(icon_size),
            );
            style::icons::paint_icon(&painter, Icon::Sliders, icon_rect, if pal.dark { style::HOME_FILTER_TEXT } else { pal.text_primary });
            text_x += icon_size + control_gap;
            painter.galley_with_override_text_color(
                egui::pos2(text_x, left_rect.center().y - left_galley.size().y * 0.5),
                left_galley.clone(),
                if pal.dark { style::HOME_FILTER_TEXT } else { pal.text_primary },
            );
            text_x += left_galley.size().x + control_gap;
            let key_rect = egui::Rect::from_center_size(
                egui::pos2(text_x + key_w * 0.5, left_rect.center().y),
                egui::vec2(key_w, key_h),
            );
            painter.rect_filled(key_rect, Rounding::same(5.0), if pal.dark { style::HOME_FILTER_KEYCAP_BG } else { pal.surface_raised });
            painter.rect_stroke(key_rect, Rounding::same(5.0), Stroke::new(1.0_f32, if pal.dark { style::HOME_FILTER_BORDER } else { pal.border_visible }));
            painter.galley_with_override_text_color(
                egui::pos2(key_rect.center().x - key_galley.size().x * 0.5, key_rect.center().y - key_galley.size().y * 0.5),
                key_galley,
                if pal.dark { style::HOME_FILTER_MUTED } else { pal.text_secondary },
            );
            if left_response.hovered() {
                bar.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if left_response.clicked() {
                toggle_panel = true;
            }

            // Centro: trilho w-fit, cada aba mede seu próprio conteúdo e nunca expande.
            painter.rect_filled(
                center_rect,
                Rounding::same(center_height * 0.5),
                if pal.dark { style::HOME_FILTER_TRACK_BG } else { pal.surface },
            );
            painter.rect_stroke(
                center_rect,
                Rounding::same(center_height * 0.5),
                Stroke::new(1.0_f32, if pal.dark { style::HOME_FILTER_BORDER } else { pal.border_visible }),
            );
            let mut segment_x = center_rect.left() + 4.0;
            for index in 0..tab_values.len() {
                let segment_rect = egui::Rect::from_min_size(
                    egui::pos2(segment_x, center_rect.center().y - style::HOME_FILTER_SEGMENT_HEIGHT * 0.5),
                    egui::vec2(segment_widths[index], style::HOME_FILTER_SEGMENT_HEIGHT),
                );
                let response = bar.interact(
                    segment_rect,
                    egui::Id::new(("home-project-gpu-filter", index)),
                    egui::Sense::click(),
                );
                let active = next_gpu == tab_values[index];
                if active {
                    painter.rect_filled(
                        segment_rect,
                        Rounding::same(style::HOME_FILTER_SEGMENT_HEIGHT * 0.5),
                        if pal.dark { style::HOME_FILTER_ACTIVE } else { pal.success },
                    );
                }
                let text_color = if active {
                    if pal.dark { style::HOME_FILTER_ACTIVE_TEXT } else { egui::Color32::WHITE }
                } else if response.hovered() {
                    if pal.dark { style::HOME_FILTER_TEXT } else { pal.text_primary }
                } else {
                    if pal.dark { style::HOME_FILTER_MUTED } else { pal.text_secondary }
                };
                let galley = &tab_galleys[index];
                painter.galley_with_override_text_color(
                    egui::pos2(
                        segment_rect.center().x - galley.size().x * 0.5,
                        segment_rect.center().y - galley.size().y * 0.5,
                    ),
                    galley.clone(),
                    text_color,
                );
                if response.hovered() {
                    bar.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() && !active {
                    next_gpu = tab_values[index];
                    changed = true;
                }
                segment_x += segment_widths[index] + tab_gap;
            }

            // Direita: total filtrado, sempre alinhado à borda direita da barra.
            painter.galley_with_override_text_color(
                egui::pos2(right_rect.left(), right_rect.top()),
                right_galley,
                if pal.dark { style::HOME_FILTER_MUTED } else { pal.text_secondary },
            );
        });

        if toggle_panel {
            self.project_filter_panel_open = !self.project_filter_panel_open;
        }
        let filter_hotkey = ui.input(|input| {
            input.key_pressed(egui::Key::F)
                && !input.modifiers.ctrl
                && !input.modifiers.command
                && !input.modifiers.alt
        });
        if self.project_filter_panel_open && ui.is_enabled() && !self.quick_guide_open && !ui.ctx().memory(|m| m.any_popup_open())
            && !ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.project_filter_panel_open = false;
        }
        if filter_hotkey && !self.carousel.blocked && !ui.memory(|m|m.any_popup_open() || (m.focused().is_some() && !m.has_focus(egui::Id::new("home-ring-center")))) {
            self.project_filter_panel_open = !self.project_filter_panel_open;
        }

        if !compact_ring { ui.add_space(style::SP_SM); }

        if self.project_filter_panel_open {
            ui.add_space(style::SP_XS);
            Frame {
                fill: style::inset_fill(&pal),
                stroke: Stroke::new(1.0_f32, pal.border),
                rounding: Rounding::same(style::RADIUS_CARD),
                inner_margin: Margin::same(style::SP_MD),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                ui.horizontal(|ui| {
                    ui.label(style::caps(&pal, self.tr("Perfis de PC", "PC PROFILES", "PERFILES DE PC")));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = self.tr("FECHAR FILTROS", "CLOSE FILTERS", "CERRAR FILTROS");
                        if style::icon_button(ui, &pal, Icon::Close, close, true).clicked() {
                            self.project_filter_panel_open = false;
                        }
                    });
                });
                ui.add_space(style::SP_XS);
                let profiles = project_filter::HARDWARE_PRESETS.map(|preset| match preset.label {
                    "Entrada" => (
                        self.tr("PC ENTRADA", "ENTRY-LEVEL PC", "PC ENTRADA"),
                        self.tr("ideal para jogos leves e e-sports em 1080p.", "ideal for light games and esports at 1080p.", "ideal para juegos ligeros y esports en 1080p."),
                    ),
                    "Intermediário" => (
                        self.tr("PC INTERMEDIÁRIO", "MID-RANGE PC", "PC INTERMEDIO"),
                        self.tr("roda a maioria dos jogos atuais em 1080p com boa fluidez.", "runs most current games smoothly at 1080p.", "ejecuta la mayoría de los juegos actuales en 1080p con buena fluidez."),
                    ),
                    "Avançado" => (
                        self.tr("PC AVANÇADO", "ADVANCED PC", "PC AVANZADO"),
                        self.tr("focado em 1440p e jogos pesados com configurações altas.", "focused on 1440p and demanding games at high settings.", "enfocado en 1440p y juegos exigentes con ajustes altos."),
                    ),
                    _ => (
                        self.tr("PC TOPO", "HIGH-END PC", "PC GAMA ALTA"),
                        self.tr("máximo desempenho para 4K, ray tracing e altas taxas de quadros.", "maximum performance for 4K, ray tracing and high frame rates.", "máximo rendimiento para 4K, trazado de rayos y altas tasas de fotogramas."),
                    ),
                });
                let width = ui.available_width();
                let columns = if width >= 900.0 { 4 } else if width >= 560.0 { 2 } else { 1 };
                let card_width = ((width - style::SP_MD * (columns - 1) as f32) / columns as f32).floor().max(1.0);
                let card_layout = style::ProfileCardLayout::new(ui, card_width, compact_ring, &profiles);
                let performance = self.tr("Desempenho", "Performance", "Rendimiento");
                let projects = self.tr("projetos", "projects", "proyectos");
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(style::SP_MD, style::SP_MD);
                    for (row, presets) in project_filter::HARDWARE_PRESETS.chunks(columns).enumerate() {
                        ui.horizontal_top(|ui| {
                            for (column, preset) in presets.iter().enumerate() {
                                let index = row * columns + column;
                                let selected = next_vram == Some(preset.vram_gb) && next_ram == Some(preset.ram_gb);
                                let count = self.project_filter_count_for(
                                    next_gpu,
                                    Some(preset.vram_gb),
                                    Some(preset.ram_gb),
                                    next_documented,
                                );
                                let (title, description) = profiles[index];
                                let count_label = format!("{count} {projects}");
                                if style::profile_card(ui, &pal, &card_layout, style::ProfileCard {
                                    title,
                                    description,
                                    count: &count_label,
                                    vram_gb: preset.vram_gb,
                                    ram_gb: preset.ram_gb,
                                    performance,
                                    level: index + 1,
                                    selected,
                                    enabled: count > 0 || selected,
                                }).clicked() {
                                    if selected {
                                        next_vram = None;
                                        next_ram = None;
                                    } else {
                                        next_vram = Some(preset.vram_gb);
                                        next_ram = Some(preset.ram_gb);
                                    }
                                    changed = true;
                                }
                            }
                        });
                    }
                });

                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("Sua VRAM", "YOUR VRAM", "TU VRAM")));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_XS;
                    let count = self.project_filter_count_for(next_gpu, None, next_ram, next_documented);
                    let selected = next_vram.is_none();
                    if style::button_dense(
                        ui,
                        &pal,
                        &format!("{}  ({count})", self.tr("QUALQUER", "ANY", "CUALQUIERA")),
                        if selected { BtnKind::Success } else { BtnKind::Secondary },
                        Icon::None,
                        true,
                    ).clicked() && !selected {
                        next_vram = None;
                        changed = true;
                    }
                    for value in project_filter::VRAM_OPTIONS_GB {
                        let count = self.project_filter_count_for(next_gpu, Some(value), next_ram, next_documented);
                        let selected = next_vram == Some(value);
                        if style::button_dense(
                            ui,
                            &pal,
                            &format!("{value} GB  ({count})"),
                            if selected { BtnKind::Success } else { BtnKind::Secondary },
                            Icon::None,
                            count > 0 || selected,
                        ).clicked() && !selected {
                            next_vram = Some(value);
                            changed = true;
                        }
                    }
                });

                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("Sua RAM", "YOUR RAM", "TU RAM")));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_XS;
                    let count = self.project_filter_count_for(next_gpu, next_vram, None, next_documented);
                    let selected = next_ram.is_none();
                    if style::button_dense(
                        ui,
                        &pal,
                        &format!("{}  ({count})", self.tr("QUALQUER", "ANY", "CUALQUIERA")),
                        if selected { BtnKind::Success } else { BtnKind::Secondary },
                        Icon::None,
                        true,
                    ).clicked() && !selected {
                        next_ram = None;
                        changed = true;
                    }
                    for value in project_filter::RAM_OPTIONS_GB {
                        let count = self.project_filter_count_for(next_gpu, next_vram, Some(value), next_documented);
                        let selected = next_ram == Some(value);
                        if style::button_dense(
                            ui,
                            &pal,
                            &format!("{value} GB  ({count})"),
                            if selected { BtnKind::Success } else { BtnKind::Secondary },
                            Icon::None,
                            count > 0 || selected,
                        ).clicked() && !selected {
                            next_ram = Some(value);
                            changed = true;
                        }
                    }
                });

                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("Evidência dos dados", "DATA EVIDENCE", "EVIDENCIA DE DATOS")));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_XS;
                    let all_count = self.project_filter_count_for(next_gpu, next_vram, next_ram, false);
                    let selected_all = !next_documented;
                    if style::button_dense(
                        ui,
                        &pal,
                        &format!("{}  ({all_count})", self.tr("TODOS", "ALL", "TODOS")),
                        if selected_all { BtnKind::Success } else { BtnKind::Secondary },
                        Icon::None,
                        true,
                    ).clicked() && !selected_all {
                        next_documented = false;
                        changed = true;
                    }
                    let verified_count = self.project_filter_count_for(next_gpu, next_vram, next_ram, true);
                    let selected_verified = next_documented;
                    if style::button_dense(
                        ui,
                        &pal,
                        &format!("{}  ({verified_count})", self.tr("PERFIL DE HARDWARE DOCUMENTADO", "DOCUMENTED HARDWARE PROFILE", "PERFIL DE HARDWARE DOCUMENTADO")),
                        if selected_verified { BtnKind::Success } else { BtnKind::Secondary },
                        Icon::None,
                        verified_count > 0 || selected_verified,
                    ).clicked() && !selected_verified {
                        next_documented = true;
                        changed = true;
                    }
                });
                ui.add_space(style::SP_SM);
                ui.horizontal(|ui| {
                    if style::button_dense(ui, &pal, self.tr("REDEFINIR TUDO", "RESET ALL", "RESTABLECER TODO"), BtnKind::Ghost, Icon::Refresh, true).clicked() {
                        next_gpu = 0;
                        next_vram = None;
                        next_ram = None;
                        next_documented = false;
                        changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if style::button_dense(ui, &pal, self.tr("FECHAR FILTROS", "CLOSE FILTERS", "CERRAR FILTROS"), BtnKind::Success, Icon::Check, true).clicked() {
                            self.project_filter_panel_open = false;
                        }
                    });
                });
                ui.add_space(style::SP_XS);
                ui.add(egui::Label::new(RichText::new(self.tr(
                    "Perfil documentado significa apenas que o projeto publicou uma faixa de hardware; não é validação independente nem garantia de compatibilidade. Dados ausentes permanecem visíveis; pressão potencial não confirma incompatibilidade.",
                    "Documented profile only means the project published a hardware range; it is not independent validation or a compatibility guarantee. Missing data stays visible; potential pressure does not confirm incompatibility.",
                    "Perfil documentado solo significa que el proyecto publicó una gama de hardware; no es una validación independiente ni garantiza compatibilidad. Los datos ausentes siguen visibles; la presión potencial no confirma incompatibilidad.",
                )).font(style::sans(style::FS_10_5)).color(pal.text_secondary)).wrap());
            });
        }

        if next_gpu != self.project_filter || changed {
            self.project_filter = next_gpu;
            self.project_filter_vram_gb = next_vram;
            self.project_filter_ram_gb = next_ram;
            self.project_filter_documented_only = next_documented;
            self.ensure_selected_project_visible();
        }
    }

    fn draw_home_project_gallery(&mut self, ui: &mut egui::Ui) {
        let visible = self.filtered_home_projects();
        let total = ui.available_width().max(1.0);
        let screen = ui.ctx().screen_rect();
        // Altura real da janela: o limite de altura do card (23%) já está dentro das
        // métricas. Largura, altura e espaço entre cards vêm TODOS da mesma função, então
        // o card mantém sempre a mesma proporção, em qualquer tamanho de janela.
        let style::ProjectGalleryMetrics {
            card_width,
            card_height,
            gallery_width,
            gap,
            arrow_gap,
            arrow_width,
            block_width: _,
        } = style::project_gallery_metrics(total, screen.height());

        if self.config.infinite_carousel && !visible.is_empty() { self.draw_ring(ui,&visible); return; }
        // Estado vazio: a galeria nunca fica reduzida a um espaço em branco quando
        // a combinação de filtros não retorna cartões. O painel usa a mesma altura
        // responsiva calculada para os cards do carrossel.
        if visible.is_empty() {
            self.project_gallery_scroll_offset = 0.0;
            self.project_gallery_target_offset = 0.0;
            self.project_gallery_max_scroll = 0.0;
            Frame {
                fill: style::inset_fill(&self.pal),
                stroke: Stroke::new(1.0_f32, self.pal.border),
                rounding: Rounding::same(style::RADIUS_CARD),
                inner_margin: Margin::same(style::SP_MD),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_min_width((total - style::SP_MD * 2.0).max(1.0));
                ui.set_min_height((card_height - style::SP_MD * 2.0).max(72.0));
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(self.tr(
                        "Nenhum projeto corresponde a esta combinação de filtros.",
                        "No projects match this filter combination.",
                        "Ningún proyecto coincide con esta combinación de filtros.",
                    )).font(style::sans_medium(style::FS_13)).color(self.pal.text_primary));
                    ui.add_space(style::SP_SM);
                    if style::button_dense(
                        ui, &self.pal, self.tr("LIMPAR FILTROS", "CLEAR FILTERS", "LIMPIAR FILTROS"),
                        BtnKind::Secondary, Icon::Refresh, true,
                    ).clicked() {
                        self.reset_project_filters();
                    }
                });
            });
            ui.add_space(style::central_vertical_margin(screen.width()));
            return;
        }

        // Reserva o espaço no layout pai sem criar um widget invisível sobre os
        // controles. O carrossel começa logo abaixo da margem do painel central e
        // termina com a MESMA margem antes das colunas: o respiro acima e abaixo é
        // idêntico, então a faixa fica centrada na vertical.
        let gallery_height = card_height;
        let cards_to_panels_gap = style::central_vertical_margin(screen.width());
        let gallery_viewport_height = gallery_height;
        let reserved_height = gallery_viewport_height + cards_to_panels_gap;
        let previous_item_spacing_y = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let (_, section_rect) = ui.allocate_space(egui::vec2(total, reserved_height));
        ui.spacing_mut().item_spacing.y = previous_item_spacing_y;
        let (back_rect, gallery_rect, forward_rect) = Self::project_gallery_control_rects(
            section_rect,
            gallery_width,
            gallery_height,
            arrow_width,
            arrow_gap,
        );
        let gallery_viewport_rect = egui::Rect::from_min_size(
            gallery_rect.min,
            egui::vec2(gallery_rect.width(), gallery_viewport_height),
        );

        let content_width = visible.len() as f32 * card_width
            + visible.len().saturating_sub(1) as f32 * gap;
        // Keep the first and last cards nearer the respective viewport edges,
        // while leaving a visible portion inside the permanent fade mask.
        // The old full-fade-width inset pushed both endpoints too far inward.
        let edge_inset = if content_width > gallery_width {
            style::horizontal_edge_fade_width(gallery_width) * 0.28
        } else { 0.0 };
        self.project_gallery_max_scroll = (content_width + 2.0 * edge_inset - gallery_width).max(0.0);
        self.project_gallery_scroll_offset = self.project_gallery_scroll_offset
            .clamp(0.0, self.project_gallery_max_scroll);
        self.project_gallery_target_offset = self.project_gallery_target_offset
            .clamp(0.0, self.project_gallery_max_scroll);

        let step = card_width + gap;
        let can_back = self.project_gallery_target_offset > 0.5;
        let can_forward = self.project_gallery_target_offset + 0.5 < self.project_gallery_max_scroll;
        let back_tip = self.tr("Voltar projetos", "Previous projects", "Proyectos anteriores");
        let forward_tip = self.tr("Avançar projetos", "Next projects", "Proyectos siguientes");

        // O retângulo de interação e a posição de pintura das setas são absolutos.
        // Não há alinhamento indireto por Layout::Center: ambos usam o mesmo centro
        // vertical do viewport dos cartões, mesmo quando a janela muda de tamanho.
        let back = style::icon_button_at_rect(
            ui,
            &self.pal,
            Icon::Back,
            &back_tip,
            can_back,
            back_rect,
            egui::Id::new("home-project-gallery-back"),
        );
        let back_focused = back.has_focus();
        if back.clicked() {
            self.project_gallery_target_offset = (self.project_gallery_target_offset - step)
                .clamp(0.0, self.project_gallery_max_scroll);
            ui.ctx().request_repaint();
        }

        // Captura arraste somente sobre a área dos cartões, nunca sobre as setas.
        let (primary_pressed, primary_down, primary_released, pointer_pos) = ui.input(|input| (
            input.pointer.button_pressed(egui::PointerButton::Primary),
            input.pointer.button_down(egui::PointerButton::Primary),
            input.pointer.button_released(egui::PointerButton::Primary),
            input.pointer.interact_pos(),
        ));
        if primary_pressed {
            self.project_gallery_drag_moved = false;
            let over_navigation = pointer_pos.map(|pointer| back_rect.contains(pointer) || forward_rect.contains(pointer)).unwrap_or(false);
            if let Some(pointer) = pointer_pos.filter(|pointer| gallery_viewport_rect.contains(*pointer) && !over_navigation) {
                self.project_gallery_pointer_start_x = Some(pointer.x);
                self.project_gallery_drag_start_offset = self.project_gallery_scroll_offset;
            } else {
                self.project_gallery_pointer_start_x = None;
            }
        }

        let mut dragging_gallery = false;
        if (primary_down || primary_released) && self.project_gallery_pointer_start_x.is_some() {
            if let Some(pointer) = pointer_pos {
                let delta = pointer.x - self.project_gallery_pointer_start_x.unwrap_or(pointer.x);
                if delta.abs() >= 4.0 {
                    self.project_gallery_drag_moved = true;
                }
                if self.project_gallery_drag_moved {
                    let offset = (self.project_gallery_drag_start_offset - delta)
                        .clamp(0.0, self.project_gallery_max_scroll);
                    self.project_gallery_scroll_offset = offset;
                    self.project_gallery_target_offset = offset;
                    dragging_gallery = primary_down;
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            }
        }
        if primary_released {
            self.project_gallery_pointer_start_x = None;
        }

        // Transição suave, independente da taxa de quadros.
        let difference = self.project_gallery_target_offset - self.project_gallery_scroll_offset;
        let quiet = self.config.reduce_motion || smart_game_mode::quiet_visuals(
            self.config.smart_game_mode, self.game_is_running(), ui.input(|i| i.viewport().focused.unwrap_or(true)));
        if dragging_gallery {
            self.project_gallery_scroll_offset = self.project_gallery_target_offset;
        } else {
            let dt = ui.input(|input| input.unstable_dt);
            self.project_gallery_scroll_offset = Self::project_gallery_interpolate(
                self.project_gallery_scroll_offset,
                self.project_gallery_target_offset,
                dt,
                quiet,
            );
            if !quiet && difference.abs() > 0.45 {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            } else {
                self.project_gallery_scroll_offset = self.project_gallery_target_offset;
            }
        }

        // A área da galeria é um filho limitado ao retângulo calculado acima.
        // IMPORTANTE: Align::Min ancora os cartões no topo do viewport. Align::Center
        // centralizava o conteúdo do ScrollArea em uma área interna mais alta, deixando
        // a arte deslocada para baixo enquanto as setas continuavam no centro do rect.
        let mut gallery_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(gallery_viewport_rect)
                .layout(Layout::left_to_right(Align::Min)),
        );
        gallery_ui.set_clip_rect(gallery_viewport_rect.intersect(ui.clip_rect()));
        let output = egui::ScrollArea::horizontal()
            .id_salt("home-project-gallery-scroll-v9")
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .horizontal_scroll_offset(self.project_gallery_scroll_offset)
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(&mut gallery_ui, |cards_ui| {
                cards_ui.horizontal(|cards_ui| {
                    cards_ui.spacing_mut().item_spacing.x = gap;
                    let mut keyboard_navigation_handled = false;
                    let leading = edge_inset.max(((gallery_width - content_width) * 0.5).max(0.0));
                    if leading > 0.0 { cards_ui.add_space(leading); }
                    for card in visible.iter().copied() {
                        self.draw_home_project_card(
                            cards_ui,
                            card,
                            card_width,
                            gallery_width,
                            step,
                            &mut keyboard_navigation_handled,
                        );
                    }
                    if edge_inset > 0.0 { cards_ui.add_space(edge_inset); }
                });
            });

        // A máscara permanece visível inclusive quando o carrossel está parado.
        // A cor sólida coincide com o CentralPanel (pal.bg), não com o fundo Aurora.
        if self.project_gallery_max_scroll > 0.5 {
            let painter = ui.painter().with_clip_rect(gallery_viewport_rect.intersect(ui.clip_rect()));
            if self.aurora_background.has_custom_image() {
                self.aurora_background.paint_gallery_edge_mask(&painter, gallery_viewport_rect, screen, self.pal.dark, background_overlay_color(&self.config));
            } else {
                style::paint_horizontal_edge_fade(&painter, gallery_viewport_rect, self.pal.bg, style::GALLERY_SOLID_FADE_STRENGTH);
            }
        }

        let forward = style::icon_button_at_rect(
            ui,
            &self.pal,
            Icon::Forward,
            &forward_tip,
            can_forward,
            forward_rect,
            egui::Id::new("home-project-gallery-forward"),
        );
        let forward_focused = forward.has_focus();
        if forward.clicked() {
            self.project_gallery_target_offset = (self.project_gallery_target_offset + step)
                .clamp(0.0, self.project_gallery_max_scroll);
            ui.ctx().request_repaint();
        }

        if back_focused || forward_focused {
            let (key_left, key_right) = ui.input(|input| (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
            ));
            if key_left {
                self.project_gallery_target_offset = (self.project_gallery_target_offset - step)
                    .clamp(0.0, self.project_gallery_max_scroll);
                ui.ctx().request_repaint();
            } else if key_right {
                self.project_gallery_target_offset = (self.project_gallery_target_offset + step)
                    .clamp(0.0, self.project_gallery_max_scroll);
                ui.ctx().request_repaint();
            }
        }

        // A roda/trackpad também atualiza o destino da animação.
        let offset = output.state.offset.x.clamp(0.0, self.project_gallery_max_scroll);
        if (offset - self.project_gallery_scroll_offset).abs() > 1.0 {
            self.project_gallery_scroll_offset = offset;
            self.project_gallery_target_offset = offset;
        }

    }

    fn draw_home(&mut self, ui: &mut egui::Ui) {
        // Home cards are a mixture of CardFrame and manually painted carousel cards.
        // Register the page as a glow group so Multi Card Glow Hover receives pointer state.
        style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
        #[cfg(target_os="linux")]
        if self.config.platform == TargetOs::Linux && !self.filtered_home_projects().contains(&self.selected_home_project) {
            self.select_home_project(HomeProjectCard::PengVIn);
            self.carousel.reset();
        }
        let inset = (style::page_margin(ui.ctx().screen_rect().width()) - style::HOME_GALLERY_PAGE_MARGIN).max(0.0);
        let margin = Margin { left: inset, right: inset, top: 0.0, bottom: 0.0 };
        if self.config.platform != TargetOs::Linux && self.config.smart_project_filter_enabled {
            Frame::none().inner_margin(margin).show(ui, |ui| self.draw_project_filter(ui));
        }
        self.draw_home_project_gallery(ui);
        Frame::none().inner_margin(margin).show(ui, |ui| self.draw_home_panels(ui));
    }

    fn draw_home_panels(&mut self, ui: &mut egui::Ui) {
        let total = ui.available_width().max(1.0);
        let columns = style::home_columns_for_width(total);
        let gap = style::home_column_gap(total);
        let col_pad = if self.config.infinite_carousel && ui.ctx().screen_rect().height()<820. {8.}else{style::home_column_padding(total)};

        self.home_layout = HomeLayout { col_pad, columns };
        self.layout_metrics = LayoutMetrics {
            content_width: total,
            columns,
            column_width: match columns {
                3 => ((total - gap * 2.0) / 3.0).max(1.0),
                2 => ((total - gap) / 2.0).max(1.0),
                _ => total,
            },
            gap,
        };

        // A alocação nativa de colunas fixa a largura máxima dos três painéis.
        // Não usar horizontal_top + vertical + set_width: o conteúdo interno podia
        // crescer além da largura declarada e recortar a coluna à direita.
        let old_item_spacing_x = ui.spacing().item_spacing.x;
        if columns > 1 {
            ui.spacing_mut().item_spacing.x = gap;
        }
        // Densidade própria da Home: controles de 30 pt para caber sem rolagem.
        ui.spacing_mut().interact_size.y = 26.0;
        ui.spacing_mut().button_padding.y = 4.0;
        ui.spacing_mut().item_spacing.y = 2.0;
        self.home_nat = [0.0; 3];
        match columns {
            3 => ui.columns(3, |cols| {
                self.home_col_slot = 0;
                self.draw_col_version(&mut cols[0]);
                self.home_col_slot = 1;
                self.draw_project_hud(&mut cols[1]);
                self.home_col_slot = 2;
                self.draw_col_info(&mut cols[2]);
            }),
            2 => {
                ui.columns(2, |cols| {
                    self.home_col_slot = 0;
                    self.draw_col_version(&mut cols[0]);
                    self.home_col_slot = 1;
                    self.draw_project_hud(&mut cols[1]);
                });
                ui.spacing_mut().item_spacing.x = old_item_spacing_x;
                ui.add_space(gap);
                self.home_col_slot = 2;
                self.draw_col_info(ui);
            }
            _ => {
                self.home_col_slot = 0;
                self.draw_col_version(ui);
                ui.add_space(gap);
                self.home_col_slot = 1;
                self.draw_project_hud(ui);
                ui.add_space(gap);
                self.home_col_slot = 2;
                self.draw_col_info(ui);
            }
        }
        // Colunas lado a lado ficam com a altura da mais alta (aplicada no próximo quadro).
        let equal_slots = match columns { 3 => 3, 2 => 2, _ => 0 };
        let target = self.home_nat[..equal_slots].iter().cloned().fold(0.0_f32, f32::max);
        if (target - self.home_eq_height).abs() > 0.5 {
            self.home_eq_height = target;
            ui.ctx().request_repaint();
        }
        ui.spacing_mut().item_spacing.x = old_item_spacing_x;
    }

    fn external_engine_supported(&self, project: HomeProjectCard) -> bool {
        external_engine_hardware_compatible(project, self.config.platform, self.gpu.vendor, cpu_supports_avx2(), &self.gpu.names)
    }

    fn external_engine_installation(&self, project: HomeProjectCard) -> Option<ExternalEngineInstallation> {
        if self.screen == Screen::GameSettings {
            if let Some(editor)=self.external_settings_record.as_ref().filter(|r|r.project==project) {
                return self.config.external_engine_installations.iter().find(|r|r.project==project && r.path==editor.path
                    && external_engine_record_gpu(r)==Some(self.gpu.vendor) && external_engine_installation_files_exist(r)).cloned();
            }
        }
        port_manager::preferred_external(&self.config, project, self.gpu.vendor).cloned()
    }

    /// Diretórios de jogo reconhecidos incluem projetos LARP e os diretórios associados aos motores externos.
    /// Usado somente para descobrir uma sessão já aberta quando ainda não há um port ativo conhecido.
    fn monitored_game_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = self.config.installations.iter().flat_map(game_scan_dirs_for).collect::<Vec<_>>();
        for record in &self.config.external_engine_installations {
            dirs.extend(external_engine_scan_dirs_for(record));
        }
        dirs.retain(|path| path.is_dir());
        dirs.sort();
        dirs.dedup();
        dirs
    }

    /// Depois de iniciar um port, limita a detecção e o STOP à instalação que originou a sessão.
    /// Uma chave não resolvida resulta em escopo vazio (além do PID do Child conhecido), nunca em
    /// varredura ampla que poderia atingir um segundo port ou outro jogo do usuário.
    fn native_launcher_game_pid(&self) -> Option<u32> {
        let key = self.active_game_session_key.as_deref()?;
        self.config.external_engine_installations.iter()
            .find(|record| external_engine_key(record) == key && record.project.uses_native_launcher())?;
        let launcher_pid = self.native_launcher_root_pid.or_else(|| self.game_process.as_ref().map(Child::id))?;
        ops::find_game_processes(&[], &[launcher_pid]).into_iter()
            .filter(|pid| *pid != launcher_pid)
            .find(|pid| {
                ops::process_executable_path(*pid)
                    .and_then(|path| path.file_name().map(|name| name.to_string_lossy().eq_ignore_ascii_case("game_scarlett_master.exe")))
                    .unwrap_or(false)
            })
    }

    fn active_game_scan_dirs(&self) -> Vec<PathBuf> {
        let Some(key) = self.active_game_session_key.as_deref() else {
            return self.monitored_game_dirs();
        };
        if let Some(record) = self.config.installations.iter().find(|record| record.id == key) {
            let mut dirs = game_scan_dirs_for(record);
            dirs.retain(|path| path.is_dir());
            dirs.sort();
            dirs.dedup();
            return dirs;
        }
        if let Some(record) = self.config.external_engine_installations.iter()
            .find(|record| external_engine_key(record) == key) {
            return external_engine_scan_dirs_for(record);
        }
        Vec::new()
    }

    fn preset_target_identity(&self, target: &LibraryTarget) -> Result<(String, String, String)> {
        match target {
            LibraryTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação selecionada não existe mais na Biblioteca Local."))?;
                let (port_id, port_name) = match record.project {
                    ProjectKind::LarpCity => ("larpcity/larp", "LarpCity"),
                    ProjectKind::LarpNeo => ("larpcity/larpcity-neo", "LarpCity Neo"),
                    ProjectKind::LarpAmd => ("iceboerg00/larp-amd", "Larp AMD"),
                    ProjectKind::LarpZero => ("Gatewayzero/larp-zer0-amd", "Larp Zer0 AMD"),
                };
                Ok((port_id.to_string(), port_name.to_string(), record.version.clone()))
            }
            LibraryTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O projeto selecionado não existe mais na Biblioteca Local."))?;
                let integration = project_registry::get(record.project)
                    .context("O projeto não possui uma identidade upstream no registro de integrações.")?;
                Ok((integration.upstream_id.to_string(), record.project.label().to_string(), record.version.clone()))
            }
        }
    }

    fn preset_payload_for_target(&self, target: &LibraryTarget) -> Result<serde_json::Value> {
        match target {
            LibraryTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está mais registrada."))?;
                let path = ops::settings_ini_path(record);
                // Mesmo sem settings.ini o preset exporta o catálogo completo com valores default.
                let ini = external_quick::read(&path)?;
                let mut settings = Vec::new();

                // Inclui a lista inteira que o Editor de Configurações reconhece, mesmo quando
                // a opção ainda não tem override no INI. "default" representa o padrão do jogo.
                // Opções de caminho locais (ex.: pipeline_cache_dir) são exportadas vazias.
                for definition in game_settings::GAME_SETTINGS.iter().filter(|definition| {
                    settings_page::setting_supported_for_project(record.project, definition.key)
                }) {
                    let value = if definition.choices.is_empty() {
                        String::new()
                    } else {
                        ini.get_in_section(definition.key, definition.section)
                            .filter(|value| value.len() <= 512
                                && !value.chars().any(char::is_control)
                                && (value == "default" || definition.for_project(record.project).iter().any(|choice| choice.eq_ignore_ascii_case(value))))
                            .unwrap_or_else(|| "default".to_string())
                    };
                    let group = settings_page::settings_group(definition.key, definition.section).to_string();
                    settings.push(LarpPresetSetting {
                        section: definition.section.to_string(),
                        key: definition.key.to_string(),
                        value,
                        group,
                    });
                }

                // Custom keys stay in the local INI. Only catalogued settings are portable.
                const GROUPS: [&str; 9] = [
                    "Tela", "Controles", "HUD e Estatísticas", "Memória", "Upscaling",
                    "Quadros", "Qualidade", "Sombras", "Texturas",
                ];
                let mut group_counts = GROUPS.into_iter().map(|group| (group.to_string(), 0usize)).collect::<BTreeMap<_, _>>();
                for setting in &settings {
                    *group_counts.entry(setting.group.clone()).or_insert(0) += 1;
                }
                Ok(serde_json::to_value(LarpPresetPayload {
                    kind: "larp-settings".to_string(),
                    settings,
                    group_counts,
                })?)
            }
            LibraryTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está registrada."))?;
                let payload = match record.project {
                    HomeProjectCard::MiniXs => serde_json::to_value(EngineConfigPresetPayload {
                        advanced:Some(self.capture_native_preset(record)?),
                        kind: "engine-config".to_string(), settings: self.config.minixs_preset,
                    })?,
                    HomeProjectCard::Vodka => serde_json::to_value(EngineConfigPresetPayload {
                        advanced:Some(self.capture_native_preset(record)?),
                        kind: "engine-config".to_string(), settings: self.config.vodka_preset,
                    })?,
                    HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => self.capture_native_preset(record)?,
                    HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => new_ports::capture(&self.config.install_root, record, self.config.engine_console(record.project))?,
                    HomeProjectCard::VodkaRdna => serde_json::to_value(rdna_preset::Portable::capture(
                        &external_quick::settings_path(&self.config.install_root,record,GpuVendor::Amd)?,
                        self.config.vodka_rdna_preset, record.path.join("nr/vodka_nr.dll").is_file())?)?,
                    HomeProjectCard::SherexAmd => serde_json::to_value(SherexPresetPayload {
                        advanced:Some(self.capture_native_preset(record)?),
                        kind: "sherex-settings".to_string(),
                        graphics_preset_index: self.config.sherex_graphics_preset_index,
                        settings: sherex_profile::read()?,
                    })?,
                    HomeProjectCard::Jaxe => serde_json::to_value(EngineConfigPresetPayload {
                        advanced:Some(self.capture_native_preset(record)?),
                        kind: "jaxe-settings".to_string(), settings: self.config.jaxe_preset,
                    })?,
                    _ => bail!("Este projeto não possui um formato de preset integrado."),
                };
                Ok(payload)
            }
        }
    }

    fn build_preset_document(&self, target: &LibraryTarget) -> Result<PresetDocument> {
        let (port_id, port_name, release_version) = self.preset_target_identity(target)?;
        let payload = self.preset_payload_for_target(target)?;
        Ok(PresetDocument::new(&port_id, &port_name, &release_version, payload))
    }

    fn validate_preset_payload(&self, target: &LibraryTarget, document: &PresetDocument) -> Result<()> {
        let (port_id, port_name, release_version) = self.preset_target_identity(target)?;
        document.validate_target(&port_id, &port_name, &release_version)?;
        validate_portable_fields(document)?;
        match target {
            LibraryTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está mais registrada."))?;
                let payload: LarpPresetPayload = serde_json::from_value(document.payload.clone())
                    .context("A estrutura de configurações LARP no JSON é inválida.")?;
                if payload.kind != "larp-settings" || payload.settings.is_empty()
                    || payload.settings.len() > game_settings::GAME_SETTINGS.len() + 512 {
                    bail!("O preset LARP não contém uma lista válida de configurações.");
                }
                let mut seen = HashSet::new();
                const GROUPS: [&str; 9] = [
                    "Tela", "Controles", "HUD e Estatísticas", "Memória", "Upscaling",
                    "Quadros", "Qualidade", "Sombras", "Texturas",
                ];
                let mut actual_group_counts = GROUPS.into_iter()
                    .map(|group| (group.to_string(), 0usize))
                    .collect::<BTreeMap<_, _>>();
                for item in &payload.settings {
                    if !safe_ini_identifier(&item.section, true) || !safe_ini_identifier(&item.key, false) {
                        bail!("A seção ou a chave '{}' contém caracteres não permitidos.", item.key);
                    }
                    if !seen.insert(item.key.to_ascii_lowercase()) {
                        bail!("O preset contém a opção '{}' repetida.", item.key);
                    }
                    if item.value.len() > 512 || item.value.chars().any(char::is_control) {
                        bail!("O valor da opção '{}' é inválido.", item.key);
                    }
                    let expected_group = settings_page::settings_group(&item.key, &item.section);
                    if !item.group.is_empty() && item.group != expected_group {
                        bail!("A categoria declarada para '{}' não corresponde à categoria reconhecida pelo RunnerAuto.", item.key);
                    }
                    *actual_group_counts.entry(expected_group.to_string()).or_insert(0) += 1;

                    if let Some(definition) = game_settings::lookup(&item.key)
                        .filter(|_| settings_page::setting_supported_for_project(record.project, &item.key)) {
                        if definition.section != item.section {
                            bail!("A opção '{}' está associada a uma seção INI incorreta.", item.key);
                        }
                        if definition.choices.is_empty() {
                            // Campos que armazenam caminhos locais nunca são importados de outro PC.
                            if !item.value.is_empty() && item.value != "default" {
                                bail!("A opção '{}' contém um caminho local e não pode ser transportada no preset.", item.key);
                            }
                        } else if item.value != "default"
                            && !definition.for_project(record.project).iter().any(|choice| choice.eq_ignore_ascii_case(&item.value)) {
                            bail!("Valor '{}' não é permitido para a opção '{}'.", item.value, item.key);
                        }
                    } else {
                        bail!("RA-PRESET-KEY-002 · {}",item.key);
                    }
                }
                if !payload.group_counts.is_empty() && payload.group_counts != actual_group_counts {
                    bail!("As contagens de opções por categoria não correspondem ao conteúdo do preset.");
                }
            }
            LibraryTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O projeto não está mais registrado."))?;
                if record.linked { bail!("{}",i18n::ui_text(self.locale,"profile.linked")); }
                if let Some(advanced)=document.payload.get("advanced") {
                    self.validate_native_preset(record,advanced)?;
                    if let Some(mode)=document.payload["settings"].get("console"){
                        anyhow::ensure!(*mode==advanced["console"],"RA-PRESET · console");
                    }
                }
                match record.project {
                    HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => { self.validate_native_preset(record, &document.payload)?; }
                    HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => {
                        new_ports::decode(record.project, document.payload.clone())?.validate_gpu(record.project, self.caps_for(external_engine_record_gpu(record).unwrap_or(self.gpu.vendor)))?;
                    }
                    HomeProjectCard::VodkaRdna => {
                        let payload: rdna_preset::Portable = serde_json::from_value(document.payload.clone())?;
                        payload.validate(record.path.join("nr/vodka_nr.dll").is_file())?;
                    }
                    HomeProjectCard::MiniXs | HomeProjectCard::Vodka => {
                        let payload: EngineConfigPresetPayload<EnginePreset> = serde_json::from_value(document.payload.clone())
                            .context("A estrutura do preset de motor é inválida.")?;
                        if payload.kind != "engine-config" || !(30..=240).contains(&payload.settings.fps_limit) {
                            bail!("O preset contém limite de FPS inválido.");
                        }
                    }
                    HomeProjectCard::SherexAmd => {
                        let payload: SherexPresetPayload = serde_json::from_value(document.payload.clone())
                            .context("A estrutura do preset Sherex é inválida.")?;
                        let settings = payload.settings;
                        if payload.kind != "sherex-settings" || payload.graphics_preset_index > 4
                            || !matches!(settings.upscaler.to_ascii_lowercase().as_str(), "off" | "fsr" | "xess" | "default")
                            || !matches!(settings.upscaler_mode.to_ascii_lowercase().as_str(), "default" | "native" | "ultra quality" | "quality" | "balanced" | "performance" | "ultra performance")
                            || !matches!(settings.frame_generator.as_str(), "fsr" | "xess" | "default")
                            || !matches!(settings.frame_generation.as_str(), "off" | "default" | "0" | "2x" | "3x" | "4x")
                            || (matches!(settings.frame_generation.as_str(), "3x" | "4x") && settings.frame_generator != "fsr")
                            || !(20..=240).contains(&settings.frame_rate)
                        {
                            bail!("O preset Sherex contém opções fora dos limites suportados.");
                        }
                    }
                    HomeProjectCard::Jaxe => {
                        let payload: EngineConfigPresetPayload<JaxePreset> = serde_json::from_value(document.payload.clone())
                            .context("A estrutura do preset JAXE é inválida.")?;
                        if payload.kind != "jaxe-settings" { bail!("O preset JAXE possui um tipo de conteúdo inválido."); }
                    }
                    _ => bail!("Este projeto não possui formato de preset importável."),
                }
            }
        }
        Ok(())
    }

    /// Cria uma cópia do preset atual antes de substituir configurações de um port externo.
    /// LARP já possui backup versionado do settings.ini, criado logo antes da gravação.
    fn backup_external_preset_before_import(&self, target: &LibraryTarget) -> Result<Option<PathBuf>> {
        let LibraryTarget::ExternalEngine(path) = target else { return Ok(None); };
        let current = self.build_preset_document(target)?;
        let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
            .context("O projeto não está mais registrado.")?;
        let folder = storage_layout::engine_dir(&self.config.install_root, storage_layout::PRESET_BACKUPS, record, GpuVendor::Unknown);
        fs::create_dir_all(&folder)?;
        let destination = update_storage::preset(&folder, &current.encode()?, true)?;
        Ok(Some(destination))
    }

    fn apply_preset_document(&mut self, target: &LibraryTarget, document: &PresetDocument) -> Result<String> {
        if self.working || self.game_workload_active() {
            bail!("{}",self.tr("Feche o jogo e aguarde o fim das operações antes de importar.", "Close the game and wait for other operations to finish before importing.", "Cierra el juego y espera a que terminen las operaciones antes de importar."));
        }
        self.apply_preset_document_with_persistence(target, document, true)
    }

    /// Aplica um preset sem persistir `settings.json` a cada item quando faz parte de um bundle.
    /// O chamador do lote grava a configuração uma única vez, por escrita temporária/atômica.
    fn apply_preset_document_with_persistence(
        &mut self,
        target: &LibraryTarget,
        document: &PresetDocument,
        persist_config: bool,
    ) -> Result<String> {
        self.validate_preset_payload(target, document)?;
        let backup_path = self.backup_external_preset_before_import(target)?;
        match target {
            LibraryTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id).cloned()
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está mais registrada."))?;
                let payload: LarpPresetPayload = serde_json::from_value(document.payload.clone())?;
                let path = ops::settings_ini_path(&record);
                let mut ini = external_quick::read(&path)?;
                let backup_path = if path.is_file() {
                    let folder = backup::dir_for(&record);
                    fs::create_dir_all(&folder)?;
                    let backup = update_storage::preset(&folder, &fs::read(&path)?, false)?;
                    Some(backup)
                } else { None };
                for item in &payload.settings {
                    if game_settings::lookup(&item.key).is_some_and(|def| def.choices.is_empty()) { continue; }
                    if item.value == "default" || item.value.is_empty() {
                        ini.remove_in_section(&item.key, &item.section);
                    } else {
                        ini.set(&item.key, &item.value, &item.section);
                    }
                }
                if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
                integrations::atomic_write(&path,ini.to_text().as_bytes()).context("RA-PRESET-FILE-002")?;
                let backup_note = backup_path.map(|path| i18n::ui_message(self.locale,"Previous settings saved to {path}.",&[("path",&path.display().to_string())])).unwrap_or_else(|| self.tr_source("Created settings.ini. There were no previous settings to back up."));
                Ok(format!("{} {backup_note}", i18n::ui_message(self.locale, "Imported preset for {project}. Options applied: {count}.", &[("count",&payload.settings.len().to_string()),("project",record.project.label())])))
            }
            LibraryTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path).cloned()
                    .ok_or_else(|| anyhow::anyhow!("O projeto não está mais registrado."))?;
                let prior=self.config.clone();
                let advanced=document.payload.get("advanced");
                match record.project {
                    HomeProjectCard::MiniXs => {
                        let payload: EngineConfigPresetPayload<EnginePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.minixs_preset = payload.settings;
                    }
                    HomeProjectCard::Vodka => {
                        let payload: EngineConfigPresetPayload<EnginePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.vodka_preset = payload.settings;
                    }
                    HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => { self.apply_native_preset(&record, &document.payload, persist_config.then_some(save_config_checked))?; }
                    HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => {
                        let mode = new_ports::apply(&self.config.install_root, &record, document.payload.clone())?;
                        self.config.set_engine_console(record.project, mode);
                    }
                    HomeProjectCard::VodkaRdna => {
                        let payload: rdna_preset::Portable = serde_json::from_value(document.payload.clone())?;
                        let path = external_quick::settings_path(&self.config.install_root,&record,GpuVendor::Amd)?;
                        payload.apply(&path,record.path.join("nr/vodka_nr.dll").is_file())?;
                        self.config.vodka_rdna_preset = payload.settings;
                    }
                    HomeProjectCard::SherexAmd => {
                        let payload: SherexPresetPayload = serde_json::from_value(document.payload.clone())?;
                        if advanced.is_none(){sherex_profile::save(&payload.settings)?;}
                        self.config.sherex_graphics_preset_index = payload.graphics_preset_index;
                    }
                    HomeProjectCard::Jaxe => {
                        let payload: EngineConfigPresetPayload<JaxePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.jaxe_preset = payload.settings;
                    }
                    _ => bail!("Este projeto não possui formato de preset importável."),
                }
                if let Some(data)=advanced {
                    if let Err(e)=self.apply_native_preset(&record,data,persist_config.then_some(save_config_checked)){
                        self.config=prior;
                        return Err(e);
                    }
                } else if persist_config && !matches!(record.project, HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder) {
                    if let Err(e)=save_config_checked(&self.config){self.config=prior;return Err(e);}
                }
                let backup_note = backup_path.map(|path| i18n::ui_message(self.locale,"Previous settings saved to {path}.",&[("path",&path.display().to_string())])).unwrap_or_default();
                Ok(format!("{} {backup_note}", i18n::ui_message(self.locale, "Imported and saved the preset for {project} in RunnerAuto.", &[("project",record.project.label())])).trim_end().to_owned())
            }
        }
    }

    fn open_port_preset_folder(&mut self, root:&Path, project_id: &str) {
        let safe_id = project_id.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') { ch } else { '-' }).collect::<String>();
        let folder = root.join("Presets").join(ops::safe_filename(&safe_id));
        match create_and_open_folder(&folder) {
            Ok(()) => self.status = i18n::ui_message(self.locale, "Opened presets folder: {path}", &[("path",&folder.display().to_string())]),
            Err(error) => self.error_dialog = Some(format!("RA-PRESET-FOLDER-001\n{}\n{error:#}", self.tr_source("Could not open the presets folder."))),
        }
    }

    fn export_preset_with_dialog(&mut self, target: LibraryTarget) {
        match self.build_preset_document(&target).and_then(|document| {
            let safe_id = document.port.id.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect::<String>();
            let safe_version = document.port.release_version.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.') { ch } else { '-' }).collect::<String>();
            let default_name = format!("RunnerAuto-{}-{}.json", safe_id, safe_version);
            let Some(destination) = rfd::FileDialog::new().set_title(self.tr("Exportar preset do projeto", "Export project preset", "Exportar preset del proyecto"))
                .add_filter(self.tr("Preset JSON", "Preset JSON", "JSON del preset"), &["json"]).set_file_name(&default_name).save_file() else { return Ok(None); };
            let bytes = document.encode()?;
            let mut staged=tempfile::NamedTempFile::new_in(destination.parent().context("RA-PRESET-FILE-002")?)?;
            std::io::Write::write_all(&mut staged,&bytes)?;
            staged.as_file().sync_all()?;
            staged.persist(&destination).context("RA-PRESET-FILE-002")?;
            #[cfg(target_os="linux")]
            { File::open(destination.parent().context("RA-PRESET-FILE-002")?)?.sync_all()?;
              anyhow::ensure!(fs::read(&destination)?==bytes,"RA-PRESET-FILE-002"); }
            Ok(Some((destination, document.port.name, document.port.release_version)))
        }) {
            Ok(Some((path, name, version))) => {
                self.status = i18n::ui_message(self.locale, "Preset for {project} ({version}) exported to {path}.", &[("project", &name), ("version", &version), ("path", &path.display().to_string())]);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "Preset for {project} ({version}) exported to {path}.", &[("project", &name), ("version", &version), ("path", &path.display().to_string())]));
            }
            Ok(None) => {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Export cancelled. No file was created."));
            }
            Err(error) => {
                self.error_dialog = Some(format!("RA-PRESET-EXPORT-001\n{}\n{error:#}", self.tr_source("Could not export the preset.")));
            }
        }
    }

    fn choose_preset_import_file(&mut self, target: LibraryTarget) {
        let Some(source) = rfd::FileDialog::new().set_title(self.tr("Importar preset do projeto", "Import project preset", "Importar preset del proyecto"))
            .add_filter(self.tr("Preset JSON", "Preset JSON", "JSON del preset"), &["json"]).pick_file() else {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Import cancelled. No settings were changed."));
                return;
            };
        let parsed = (|| -> Result<PresetDocument> {
            let bytes = preset_exchange::read_json(&source)?;
            let document = PresetDocument::decode(&bytes)?;
            self.validate_preset_payload(&target, &document)?;
            Ok(document)
        })();
        match parsed {
            Ok(document) => {
                self.preset_import_dialog = Some(PendingPresetImport { target, source, document });
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Preset JSON validated. Review the data and confirm to apply."));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PRESET-IMPORT-001\n{}\n{error:#}", self.tr("Preset recusado. Use um JSON exportado para o mesmo projeto e versão, com opções compatíveis. Nenhuma configuração foi alterada.", "Preset rejected. Use a JSON export for the same project and release with supported options. No settings were changed.", "Preset rechazado. Usa un JSON exportado para el mismo proyecto y versión con opciones compatibles. No se modificó ninguna configuración."))),
        }
    }

    fn port_bundle_entry_for_target(&self, target: &LibraryTarget) -> Result<PortBundleEntry> {
        let (id, name, release_version) = self.preset_target_identity(target)?;
        let (gpu, configuration_source) = match target {
            LibraryTarget::LarpInstallation(installation_id) => {
                let record = self.config.installations.iter().find(|item| &item.id == installation_id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação selecionada não existe mais."))?;
                (record.gpu, ConfigurationSource::RunnerAuto)
            }
            LibraryTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O projeto selecionado não existe mais."))?;
                let supports_runnerauto_preset = project_registry::get(record.project)
                    .is_some_and(|integration| integration.supports_preset_exchange);
                (
                    external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown),
                    if supports_runnerauto_preset { ConfigurationSource::RunnerAuto } else { ConfigurationSource::RuntimeNative },
                )
            }
        };
        let preset = match configuration_source {
            ConfigurationSource::RunnerAuto => Some(self.build_preset_document(target)?),
            ConfigurationSource::RuntimeNative => None,
        };
        Ok(PortBundleEntry {
            id,
            name,
            release_version,
            gpu,
            configuration_source,
            preset,
        })
    }

    fn build_selected_port_bundle(&self) -> Result<PortBundle> {
        let mut entries = Vec::new();
        for record in &self.config.installations {
            if self.selected_port_keys.contains(&local_larp_selection_key(&record.id)) {
                entries.push(self.port_bundle_entry_for_target(&LibraryTarget::LarpInstallation(record.id.clone()))?);
            }
        }
        for record in &self.config.external_engine_installations {
            if self.selected_port_keys.contains(&external_engine_selection_key(record))
                && external_engine_installation_files_exist(record)
            {
                entries.push(self.port_bundle_entry_for_target(&LibraryTarget::ExternalEngine(record.path.clone()))?);
            }
        }
        #[cfg(target_os="linux")]
        if self.selected_port_keys.contains("native-pengvin") {
            entries.push(pengvin_panel::bundle(self)?);
        }
        if entries.is_empty() {
            bail!("Selecione pelo menos um projeto instalado na Biblioteca Local.");
        }
        entries.sort_by(|left, right| {
            left.id.cmp(&right.id)
                .then_with(|| left.gpu.label().cmp(right.gpu.label()))
                .then_with(|| left.release_version.cmp(&right.release_version))
        });
        let bundle = PortBundle::new(entries);
        // Validação integral antes de abrir o diálogo de gravação.
        bundle.encode()?;
        Ok(bundle)
    }

    fn export_selected_ports_json(&mut self) {
        let bundle = match self.build_selected_port_bundle() {
            Ok(bundle) => bundle,
            Err(error) => {
                self.error_dialog = Some(format!("RA-PORT-BUNDLE-EXPORT-001\n{}\n{error:#}", self.tr_source("Could not prepare the package. No file was written.")));
                return;
            }
        };
        let default_name = format!("RunnerAuto-{}-{}.json", self.tr("Projetos", "Projects", "Proyectos"), Local::now().format("%Y%m%d-%H%M%S"));
        let Some(destination) = rfd::FileDialog::new()
            .set_title(self.tr("Exportar seleção da Biblioteca Local", "Export Local Library selection", "Exportar selección de la Biblioteca local"))
            .add_filter(self.tr("Pacote JSON do RunnerAuto", "RunnerAuto JSON package", "Paquete JSON de RunnerAuto"), &["json"])
            .set_file_name(&default_name)
            .save_file() else {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Export cancelled. No file was created."));
                return;
            };
        let result = (|| -> Result<()> {
            let bytes = bundle.encode()?;
            let temp_path = destination.with_file_name(format!(
                ".{}.{}.tmp",
                destination.file_name().and_then(|v| v.to_str()).unwrap_or("RunnerAuto.json"),
                Local::now().format("%Y%m%d%H%M%S%3f")
            ));
            let write_result = (|| -> Result<()> {
                let mut file = OpenOptions::new().write(true).create_new(true).open(&temp_path)
                    .with_context(|| format!("Não foi possível criar o arquivo temporário {}", temp_path.display()))?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                drop(file);
                if destination.exists() {
                    // O arquivo anterior só é removido depois que o novo JSON foi escrito e sincronizado.
                    let backup = destination.with_extension(format!("json.{}.bak", Local::now().format("%Y%m%d%H%M%S%3f")));
                    fs::rename(&destination, &backup)
                        .with_context(|| format!("Não foi possível preservar o arquivo existente em {}", backup.display()))?;
                    if let Err(error) = fs::rename(&temp_path, &destination) {
                        let _ = fs::rename(&backup, &destination);
                        return Err(error).with_context(|| format!("Não foi possível concluir a gravação em {}", destination.display()));
                    }
                } else {
                    fs::rename(&temp_path, &destination)
                        .with_context(|| format!("Não foi possível concluir a gravação em {}", destination.display()))?;
                }
                Ok(())
            })();
            if write_result.is_err() { let _ = fs::remove_file(&temp_path); }
            write_result
        })();
        match result {
            Ok(()) => {
                self.status = i18n::ui_message(self.locale, "{count} project(s) exported to {path}.", &[("count", &bundle.ports.len().to_string()), ("path", &destination.display().to_string())]);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{count} project(s) exported to {path}.", &[("count", &bundle.ports.len().to_string()), ("path", &destination.display().to_string())]));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PORT-BUNDLE-EXPORT-002\n{}\n{error:#}", self.tr_source("Could not save the JSON package. Installations were unchanged."))),
        }
    }

    fn resolve_port_bundle_target(&self, entry: &PortBundleEntry) -> Result<Option<LibraryTarget>> {
        let mut matches = Vec::new();
        for record in &self.config.installations {
            if record.version != entry.release_version || record.gpu != entry.gpu { continue; }
            let target = LibraryTarget::LarpInstallation(record.id.clone());
            let (id, name, version) = self.preset_target_identity(&target)?;
            if id == entry.id && name == entry.name && version == entry.release_version {
                matches.push(target);
            }
        }
        for record in &self.config.external_engine_installations {
            let Some(integration) = project_registry::get(record.project) else { continue; };
            // Um arquivo antigo com GPU desconhecida ou incompatível não pode ser escolhido
            // por aproximação: o pacote precisa corresponder a um backend declarado pelo projeto.
            if !integration.supported_gpus.contains(&entry.gpu)
                || !external_engine_installation_files_exist(record)
                || record.version != entry.release_version
                || external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown) != entry.gpu
            {
                continue;
            }
            let target = LibraryTarget::ExternalEngine(record.path.clone());
            let (id, name, version) = self.preset_target_identity(&target)?;
            if id == entry.id && name == entry.name && version == entry.release_version {
                matches.push(target);
            }
        }
        match matches.len() {
            0 => Ok(None),
            1 => Ok(matches.pop()),
            _ => bail!("O pacote encontrou mais de uma instalação para {} ({}, {}). Remova a duplicidade antes de importar.", entry.name, entry.release_version, entry.gpu.label()),
        }
    }

    fn choose_port_bundle_import_file(&mut self) {
        let Some(source) = rfd::FileDialog::new()
            .set_title(self.tr("Importar pacote de projetos", "Import project package", "Importar paquete de proyectos"))
            .add_filter(self.tr("Pacote JSON do RunnerAuto", "RunnerAuto JSON package", "Paquete JSON de RunnerAuto"), &["json"])
            .pick_file() else {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Import cancelled. No settings were changed."));
                return;
            };
        let parsed = (|| -> Result<PendingPortBundleImport> {
            let metadata = fs::metadata(&source).with_context(|| i18n::ui_message(self.locale,"Could not access {path}",&[("path",&source.display().to_string())]))?;
            if metadata.len() as usize > port_bundle::MAX_BUNDLE_BYTES {
                bail!("{}",i18n::ui_message(self.locale,"File exceeds the {size} MB limit.",&[("size",&(port_bundle::MAX_BUNDLE_BYTES / 1024 / 1024).to_string())]));
            }
            // Limita também a leitura efetiva, não apenas o metadata inicial (que pode mudar
            // entre a checagem e a abertura do arquivo).
            let mut bytes = Vec::with_capacity(metadata.len().min(port_bundle::MAX_BUNDLE_BYTES as u64) as usize);
            let mut limited_reader = File::open(&source)
                .with_context(|| i18n::ui_message(self.locale,"Could not open {path}",&[("path",&source.display().to_string())]))?
                .take(port_bundle::MAX_BUNDLE_BYTES as u64 + 1);
            limited_reader.read_to_end(&mut bytes)
                .with_context(|| format!("Não foi possível ler {}", source.display()))?;
            if bytes.len() > port_bundle::MAX_BUNDLE_BYTES {
                bail!("{}",i18n::ui_message(self.locale,"File exceeds the {size} MB limit.",&[("size",&(port_bundle::MAX_BUNDLE_BYTES / 1024 / 1024).to_string())]));
            }
            let bundle = PortBundle::decode(&bytes)?;
            let mut matched = Vec::new();
            let mut unmatched = Vec::new();
            #[cfg(target_os="linux")]
            let mut pengvin = None;
            #[cfg(not(target_os="linux"))]
            let pengvin = None;
            for entry in &bundle.ports {
                #[cfg(target_os="linux")]
                if entry.id=="pengvin" && self.config.pengvin.linked() && entry.release_version=="0.3.0" && entry.gpu==GpuVendor::Amd {
                    pengvin_panel::prepared(self,entry)?;
                    pengvin=Some(entry.clone());
                    continue;
                }
                match self.resolve_port_bundle_target(entry)? {
                    Some(target) => {
                        if let Some(preset) = entry.preset.as_ref() {
                            self.validate_preset_payload(&target, preset)
                                .with_context(|| format!("O preset de {} não passou na validação para esta instalação", entry.name))?;
                        }
                        matched.push((entry.clone(), target));
                    }
                    None => unmatched.push(entry.clone()),
                }
            }
            Ok(PendingPortBundleImport { source, bundle, matched, unmatched, pengvin })
        })();
        match parsed {
            Ok(pending) => {
                let applicable = usize::from(pending.pengvin.is_some()) + pending.matched.iter().filter(|(entry, _)| entry.preset.is_some()).count();
                self.port_bundle_import_dialog = Some(pending);
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Package validated. Settings available to import: {count}.", &[("count", &applicable.to_string())]));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PORT-BUNDLE-IMPORT-001\n{}\n{error:#}", self.tr_source("Package rejected during validation. No installations were changed."))),
        }
    }

    fn apply_port_bundle_import(&mut self, pending: &PendingPortBundleImport) -> Result<(NotificationKind, String)> {
        // Alguns adaptadores externos (MiniXS, VODKA, Sherex e JAXE) guardam um único
        // perfil no settings.json/perfil do RunnerAuto, compartilhado por todas as instalações
        // e GPUs daquele projeto. Não aplicar duas variantes diferentes em sequência.
        let mut shared_external_payloads: HashMap<String, serde_json::Value> = HashMap::new();
        let mut native_files = HashMap::new();
        let mut native_consoles = HashMap::new();
        let mut operations = Vec::new();
        for (entry, target) in &pending.matched {
            let Some(preset) = entry.preset.clone() else { continue; };
            if let LibraryTarget::ExternalEngine(path) = target {
                // Native INIs can be distinct across releases. The console selector is
                // shared per project and KOVAK may also use one shared data directory.
                if let Some(record) = self.config.external_engine_installations.iter()
                    .find(|r| &r.path == path && matches!(r.project, HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder)) {
                    self.validate_preset_payload(target,&preset)?;
                    let ini = self.validate_native_preset(record,&preset.payload)?;
                    let console = &preset.payload["console"];
                    if native_consoles.insert(entry.id.clone(),console.clone()).is_some_and(|old|old != *console)
                        || native_files.insert(ini,preset.payload.clone()).is_some_and(|old|old != preset.payload) {
                        bail!("RA-PRESET-CONFLICT · {} · {}",entry.name,self.tr("As variantes usam opções diferentes para o mesmo arquivo ou console. Importe uma variante por vez.", "Variants use different options for the same file or console. Import one variant at a time.", "Las variantes usan opciones distintas para el mismo archivo o consola. Importa una variante a la vez."));
                    }
                    operations.push((target.clone(),preset));
                    continue;
                }
                if let Some(previous_payload) = shared_external_payloads.get(&entry.id) {
                    if previous_payload != &preset.payload {
                        bail!(
                            "O pacote contém configurações divergentes para variantes do mesmo projeto ({}). Como este adaptador usa um perfil compartilhado entre GPUs/instalações, importe uma única variante ou exporte valores idênticos.",
                            entry.name
                        );
                    }
                    if preset.payload.get("advanced").is_some()||matches!(entry.id.as_str(),"larp-more-better/larp-more-better"|"rad:zAcnoYcDAjaT2pVwiEwrtdHZ2DRk"|"Stiven0101/StivenLVDK"|"ka1qux/clancy-larp"|"motatech2009/radeoncity")||preset.payload["kind"]=="vodka-rdna" {
                        operations.push((target.clone(),preset));
                        continue;
                    }
                    // Configuração idêntica já representada por outra GPU/release do mesmo
                    // projeto: uma única gravação mantém o perfil compartilhado consistente.
                    continue;
                }
                shared_external_payloads.insert(entry.id.clone(), preset.payload.clone());
            }
            operations.push((target.clone(), preset));
        }
        #[cfg(target_os="linux")]
        let pengvin = pending.pengvin.as_ref().map(|e| pengvin_panel::prepared(self,e)).transpose()?;
        if operations.is_empty() && pending.pengvin.is_none() {
            return Ok((NotificationKind::Info, self.tr_source("bundle.no_applicable_settings")));
        }
        if self.working || self.game_workload_active() {
            bail!("Feche o jogo e aguarde outras operações antes de importar configurações.");
        }

        // Reconfirma a correspondência de cada instalação depois da prévia, pois a pasta pode
        // ter sido removida/trocada externamente enquanto o diálogo estava aberto.
        for (entry, target) in &pending.matched {
            let live_target = self.resolve_port_bundle_target(entry)?;
            let same_target = match (target, live_target.as_ref()) {
                (LibraryTarget::LarpInstallation(left), Some(LibraryTarget::LarpInstallation(right))) => left == right,
                (LibraryTarget::ExternalEngine(left), Some(LibraryTarget::ExternalEngine(right))) => left == right,
                _ => false,
            };
            if !same_target {
                bail!("A instalação de {} mudou desde a prévia. Reabra o pacote para validar a seleção novamente.", entry.name);
            }
        }

        // Pré-valida novamente imediatamente antes da escrita e captura todos os arquivos envolvidos.
        for (target, document) in &operations { self.validate_preset_payload(target, document)?; }
        let original_config = self.config.clone();
        let mut file_snapshots: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        for (target, document) in &operations {
            let path = match target {
                LibraryTarget::LarpInstallation(id) => self.config.installations.iter()
                    .find(|record| &record.id == id)
                    .map(ops::settings_ini_path)
                    .ok_or_else(|| anyhow::anyhow!("Uma instalação LARP deixou de existir durante a importação."))?,
                LibraryTarget::ExternalEngine(path) => {
                    let record = self.config.external_engine_installations.iter()
                        .find(|record| &record.path == path)
                        .ok_or_else(|| anyhow::anyhow!("Um projeto externo deixou de existir durante a importação."))?;
                    let path=if let Some(data)=document.payload.get("advanced"){
                        self.validate_native_preset(record,data)?
                    }else if matches!(record.project,HomeProjectCard::ProjectKovak|HomeProjectCard::Shadder){
                        self.validate_native_preset(record,&document.payload)?
                    }else if matches!(record.project,HomeProjectCard::SherexAmd|HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::RadeonCity|HomeProjectCard::Clancy|HomeProjectCard::VodkaRdna){
                        external_quick::settings_path(&self.config.install_root,record,self.gpu.vendor)?
                    }else{continue;};
                    let sidecar=match record.project {
                        HomeProjectCard::VodkaRdna=>Some("runnerauto-resolution"),
                        HomeProjectCard::MiniXs|HomeProjectCard::Vodka=>Some("runnerauto-native-settings"),
                        _=>None
                    };
                    if let Some(name)=sidecar{
                        let side=path.with_file_name(name);
                        if !file_snapshots.iter().any(|(p,_)|p==&side){
                            let bytes=if side.try_exists()?{Some(fs::read(&side)?)}else{None};
                            file_snapshots.push((side,bytes));
                        }
                    }
                    path
                }
            };
            if file_snapshots.iter().any(|(existing, _)| existing == &path) { continue; }
            let previous = match fs::read(&path) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error).with_context(|| format!("Não foi possível preservar {} antes da importação", path.display())),
            };
            file_snapshots.push((path, previous));
        }

        for (target, document) in &operations {
            match self.apply_preset_document_with_persistence(target, document, false) {
                Ok(_message) => {}
                Err(apply_error) => {
                    self.config = original_config.clone();
                    let mut rollback_errors = Vec::new();
                    for (path, previous) in &file_snapshots {
                        let restore = match previous {
                            Some(bytes) => {
                                if let Some(parent) = path.parent() { fs::create_dir_all(parent).and_then(|_| fs::write(path, bytes)).map(|_| ()) }
                                else { fs::write(path, bytes) }
                            }
                            None => match fs::remove_file(path) {
                                Ok(()) => Ok(()),
                                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                                Err(error) => Err(error),
                            },
                        };
                        if let Err(error) = restore { rollback_errors.push(format!("{}: {}", path.display(), error)); }
                    }
                    let rollback_note = if rollback_errors.is_empty() {
                        "As alterações anteriores foram revertidas.".to_string()
                    } else {
                        format!("Atenção: houve falha ao restaurar: {}.", rollback_errors.join("; "))
                    };
                    bail!("Falha ao aplicar o pacote em uma das instalações: {apply_error:#}. {rollback_note}");
                }
            }
        }

        #[cfg(target_os="linux")]
        if let Some(settings)=pengvin { self.config.pengvin=settings; }
        if let Err(config_error) = save_config_checked(&self.config) {
            self.config = original_config;
            let mut rollback_errors = Vec::new();
            for (path, previous) in &file_snapshots {
                let restore = match previous {
                    Some(bytes) => {
                        if let Some(parent) = path.parent() { fs::create_dir_all(parent).and_then(|_| fs::write(path, bytes)).map(|_| ()) }
                        else { fs::write(path, bytes) }
                    }
                    None => match fs::remove_file(path) {
                        Ok(()) => Ok(()),
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                        Err(error) => Err(error),
                    },
                };
                if let Err(error) = restore { rollback_errors.push(format!("{}: {}", path.display(), error)); }
            }
            let rollback_note = if rollback_errors.is_empty() {
                "Os arquivos alterados foram restaurados; o settings.json anterior foi preservado.".to_string()
            } else {
                format!("Atenção: houve falha ao restaurar: {}.", rollback_errors.join("; "))
            };
            bail!("Não foi possível confirmar a gravação da configuração do RunnerAuto: {config_error:#}. {rollback_note}");
        }

        let count = operations.len()+usize::from(pending.pengvin.is_some());
        let native_only = pending.matched.iter().filter(|(entry, _)| entry.preset.is_none()).count();
        let missing = pending.unmatched.len();
        Ok((NotificationKind::Success, i18n::ui_message(self.locale, "Package imported. Settings applied: {count}. Projects using native settings: {native}. Unmatched items skipped: {missing}.",
            &[("count",&count.to_string()),("native",&native_only.to_string()),("missing",&missing.to_string())])))
    }

    /// Biblioteca de ports externos: runtimes CLI e scripts de execução direta independentes.
    /// Cabeçalho compacto da Biblioteca Local: título, pasta raiz e contador em uma única faixa.
    fn open_external_game_settings(&mut self, record: &ExternalEngineInstallation, return_screen: Screen) {
        self.external_settings_record = Some(record.clone());
        self.external_settings_return_screen = return_screen;
        self.external_settings_tab = native_catalog::GROUPS.len();
        self.vodka_settings_filter.clear();
        self.settings_editor = None;
        self.screen = Screen::GameSettings;
    }

    fn jaxe_settings_path(&self, record: &ExternalEngineInstallation) -> PathBuf {
        storage_layout::engine_data(&self.config.install_root, record, self.gpu.vendor).join(SAVE_PROFILE).join("settings.ini")
    }

    fn draw_jaxe_native_settings(&mut self, ui: &mut egui::Ui, slot: egui::Rect, record: &ExternalEngineInstallation) {
        let path = self.jaxe_settings_path(record);
        self.draw_shared_native_settings(ui, slot, "JAXE", path, jaxe_catalog::entries());
    }

    fn minixs_settings_path(&self, record: &ExternalEngineInstallation) -> PathBuf {
        storage_layout::engine_data(&self.config.install_root, record, self.gpu.vendor).join(SAVE_PROFILE).join("settings.ini")
    }

    fn draw_minixs_native_settings(&mut self, ui: &mut egui::Ui, slot: egui::Rect, record: &ExternalEngineInstallation) {
        let path = self.minixs_settings_path(record);
        self.draw_shared_native_settings(ui, slot, "MiniXS", path, minixs_catalog::entries());
    }

    fn external_editor_target(&mut self, ui: &mut egui::Ui, slot: egui::Rect, record: &ExternalEngineInstallation, path: &Path) -> Option<performance_profiles::Target> {
        let caps = self.caps_for(external_engine_record_gpu(record).unwrap_or(self.gpu.vendor));
        match performance_profiles::Target::external(&self.config.install_root, record, caps) {
            Ok(target) if target.path == path => {
                self.settings_strip(ui, &target, &[], Some(slot));
                Some(target)
            }
            Ok(_) => { ui.label(i18n::ui_text(self.locale, "profile.concurrent_edit")); None }
            Err(error) => { ui.label(format!("{error:#}")); None }
        }
    }

    fn draw_shared_native_settings(&mut self, ui: &mut egui::Ui, slot: egui::Rect, engine: &str, path: PathBuf, entries: Vec<native_catalog::Entry>) {
        let Some(record) = self.external_settings_record.clone() else { return };
        let Some(target) = self.external_editor_target(ui, slot, &record, &path) else { return };
        let pal = self.pal;
        let project = match engine { "Larp More Better"=>HomeProjectCard::LarpMoreBetter, "Victory Bogdy"=>HomeProjectCard::VictoryBogdy, "StivenLVDK"=>HomeProjectCard::StivenLvdk, "Clancy" => HomeProjectCard::Clancy, "Radeon City" => HomeProjectCard::RadeonCity, "JAXE" => HomeProjectCard::Jaxe, "MiniXS" => HomeProjectCard::MiniXs, "KOVAK" => HomeProjectCard::ProjectKovak, "SHADDER" => HomeProjectCard::Shadder, _ => HomeProjectCard::SherexAmd };
        let gpu = self.external_settings_record.as_ref().and_then(external_engine_record_gpu).unwrap_or(self.gpu.vendor);
        let caps = self.caps_for(gpu);
        let groups: Vec<String> = native_catalog::GROUPS.iter().map(|name| self.tr_source(name)).collect();


        let experimental_notice = self.tr_source("Experimental: the effect on the host is not confirmed by the project.");
        let counts:Vec<_>=(0..groups.len()).map(|i|entries.iter().filter(|s|s.tab==i).count()).collect();
        let parent=ui;
        let mut content=inspector::tabs(parent,&pal,engine,&groups,&counts,&mut self.external_settings_tab,&mut self.vodka_settings_filter,self.locale);
        let ui=&mut content;
        let tab=self.external_settings_tab.min(groups.len());
        let all=tab==groups.len();
        let needle=self.vodka_settings_filter.trim().to_lowercase();
        if tab==5 {ui.label(style::body(&pal,&experimental_notice));}
        let original = match performance_profiles::read_source(&path, self.locale) {
            Ok(source) => source,
            Err(error) => { ui.label(format!("{error:#}")); return; }
        };
        let mut ini = ini::IniFile::parse(original.as_deref().unwrap_or_default());
        let mut changed = false;
        let enabled=!self.working&&!self.game_workload_active()&&!record.linked;
        let changes: Vec<inspector::ChangeItem> = entries.iter().filter_map(|entry| {
            let current = ini.get(entry.persistence_key)?;
            if current.is_empty() || current == "default" { return None; }
            let default = entry.default.unwrap_or("default");
            Some(inspector::ChangeItem {
                label: i18n::translate_source(self.locale, entry.label).unwrap_or_else(|| entry.label.to_owned()),
                key: format!("{}::{}", entry.section, entry.key),
                from: if default == "default" { self.tr("Padrão", "Default", "Predeterminado").to_string() } else { i18n::translate_option_value(self.locale, default) },
                to: i18n::translate_option_value(self.locale, &current),
            })
        }).collect();
        let count = changes.len();
        let mut did_reset = false;
        ui.scope(|ui|{
        let actions=self.inspector_side(ui,&target,&record.version,count,tab,enabled,&changes);
        if actions.reset || actions.reset_all {
            did_reset = true;
            for e in entries.iter().filter(|e|actions.reset_all || all || e.tab==tab) {
                if ini.get(e.persistence_key).is_some(){ini.remove(e.persistence_key);changed=true;}
            }
        }
        let mut shown=0;
        ui.add_enabled_ui(enabled, |ui| {
            if project == HomeProjectCard::RadeonCity && (all||tab==0) && needle.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (near, label) in [(false,self.tr_source("City · 30 FPS target")),(true,self.tr_source("City · Near textures"))] {
                        if style::button_dense(ui,&pal,&label,BtnKind::Secondary,Icon::Gear,true).clicked() {
                            new_ports::city_preset(&mut ini,near);
                            changed=true;
                        }
                    }
                });
                ui.add_space(style::SP_SM);
            }
            for s in entries.iter().filter(|s| all || s.tab == tab) {
                let label = i18n::translate_source(self.locale, s.label).unwrap_or_else(|| s.label.to_owned());
                let description = if project == HomeProjectCard::MiniXs && s.key == "frame_generation" {
                    i18n::ui_text(self.locale, "profile.mini_fg")
                } else { i18n::translate_description(self.locale, s.description) };
                let section = s.section;
                let current = ini.get(s.persistence_key).unwrap_or_else(|| "default".into());
                let marked=!current.is_empty()&&current!="default";
                if !inspector::matches(&needle,&[s.key,s.label,&label,&description,s.environment.unwrap_or("")]){continue;}
                shown+=1;
                let mut next = current.clone();
                inspector::card(&pal,marked).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    inspector::row(ui, |ui| {
                            ui.label(RichText::new(&label).font(style::sans_medium(14.0)).color(pal.success));
                            ui.label(RichText::new(s.key).font(style::mono(11.0)).color(pal.text_disabled));
                            if !description.is_empty() { ui.label(RichText::new(description).font(style::sans(12.0)).color(pal.text_secondary)); }
                            if let Some(var) = s.environment {
                                let message = match std::env::var_os(var) {
                                    Some(value) => self.tr_source("Environment variable set: {var} = {value}").replace("{var}", var).replace("{value}", &value.to_string_lossy()),
                                    None => self.tr_source("Environment variable not set: {var}").replace("{var}", var),
                                };
                                ui.label(RichText::new(message).font(style::sans(11.)).color(pal.text_disabled));
                            }
                        }, |ui| {
                            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr_source("Auto / default"))];
                            let generator = ini.get("frame_generator").unwrap_or_else(|| "default".into());
                            options.extend(s.options.iter().filter(|&&v| external_quick::allows(project, s.key, v, &generator, caps)).map(|&c| {
                                let label = match (s.key,c) {
                                    ("CLANCY_XESS_FG","2")=>"XeSS 2x".to_owned(),
                                    ("frame_gen","xess 2x")=>"XeSS 2x".to_owned(),
                                    ("rc_draw_scale","0.75")=>"75%".to_string(),
                                    ("rc_rdna3","0")=>self.tr_source("Disabled"),
                                    ("rc_dense_detail"|"rc_city_streaming"|"rc_near_textures"|"rc_pool_limit","1")=>self.tr_source("Enabled"),
                                    ("rc_pool_limit","cenas")=>self.tr("Cenas","Scenes","Escenas").to_string(),
                                    ("rc_pool_limit","total")=>self.tr("Total","Full","Total").to_string(),
                                    _=>i18n::translate_option_value(self.locale,c),
                                };
                                let option = style::SelectOption::new(c.to_string(),label);
                                if external_quick::needs_mfg_runtime(project, s.key, c, &generator, caps) {
                                    option.description(i18n::ui_text(self.locale, "profile.mfg_runtime"))
                                } else if external_quick::experimental_cap(project, s.key, c) {
                                    option.description(i18n::ui_text(self.locale, "profile.experimental_cap"))
                                } else { option }
                            }));
                            let selected_label = options.iter().find(|o|o.value==current).map(|o|o.title.clone()).unwrap_or_else(|| i18n::translate_option_value(self.locale, &current));
                            inspector::control(ui,&pal,s.key,&mut next,&selected_label,&options);
                        });
                });
                if next != current { if engine == "JAXE" && s.key == "display_mode" { ini.remove("borderless"); } if engine == "JAXE" && s.key == "borderless" { ini.remove("display_mode"); } ini.remove(s.persistence_key); if next != "default" { ini.set(s.persistence_key, &next, section); } external_quick::normalize(&mut ini, project, s.key, &next, caps); changed = true; }
                ui.add_space(style::SP_SM);
            }
        });
                if shown==0{ui.label(self.tr("Nenhuma opção corresponde ao filtro nesta categoria.", "No option matches the filter in this tab.", "Ninguna opción coincide con el filtro en esta pestaña."));}
        });
        parent.advance_cursor_after_rect(ui.min_rect());
        if changed {
            match target.save_manual_with_console(original, &ini, None, false, target.console(&self.config), self.locale) {
                Ok(()) => {
                    self.manual_saved(ui.ctx());
                    if did_reset { self.notifications.push(NotificationKind::Success, self.tr("Seção restaurada para os valores padrão.", "Section restored to defaults.", "Sección restaurada a los valores predeterminados.")); }
                }
                Err(e) => self.error_dialog = Some(format!("{engine}: {e:#}")),
            }
        } else if did_reset {
            self.notifications.push(NotificationKind::Info, self.tr("Esta seção já está nos valores padrão.", "This section is already at its defaults.", "Esta sección ya está en sus valores predeterminados."));
        }
    }

    fn draw_vodka_native_settings(&mut self, ui: &mut egui::Ui, slot: egui::Rect, record: &ExternalEngineInstallation) {
        let path = storage_layout::engine_data(&self.config.install_root, &record, self.gpu.vendor).join("7952987A").join("settings.ini");
        let Some(target) = self.external_editor_target(ui, slot, record, &path) else { return };
        let original = match performance_profiles::read_source(&path, self.locale) {
            Ok(source) => source,
            Err(error) => { ui.label(format!("{error:#}")); return; }
        };
        let mut ini = ini::IniFile::parse(original.as_deref().unwrap_or_default());
        let mut changed = false;
        let rdna = record.project == HomeProjectCard::VodkaRdna;
        if rdna {
            ui.label(self.tr("VODKA RDNA · FSR até 2x. O pacote neural é opcional.", "VODKA RDNA · FSR up to 2x. The neural package is optional.", "VODKA RDNA · FSR hasta 2x. El paquete neuronal es opcional."));
        } else { ui.label(self.tr_source("Native catalog v0.7.6 — compatibility depends on version, GPU and runtimes. Values in English are original identifiers.")); }
        let catalog = vodka_catalog::options(rdna, record.path.join("nr/vodka_nr.dll").is_file());
        ui.label(self.tr_source("Installed version: {version}").replace("{version}", &record.version));
        let pal = self.pal;
        let groups: Vec<String> = native_catalog::GROUPS.iter().map(|name| self.tr_source(name)).collect();


        let experimental_notice = self.tr_source("Experimental: engine options have not been fully validated. Use defaults if you encounter issues.");
        let group_for = |key: &str, section: &str| -> usize { if section == "untested" { 5 } else if key.starts_with("upscaler") || key.starts_with("frame_generat") || key.starts_with("neural_") || key.starts_with("frame_warp") || matches!(key, "reflex" | "ray_reconstruction") { 1 } else if matches!(key, "texture_detail" | "draw_scale" | "crowd_density" | "traffic_density") { 2 } else if matches!(key, "depth_of_field" | "first_person" | "first_person_fov" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze" | "motion_blur") { 3 } else if key.starts_with("hdr") || matches!(key, "display_mode" | "frame_rate" | "gamma" | "panel_scale") { 0 } else { 4 } };
        let mut counts = [0usize; 6];
        counts[0] = 1;
        for &(key, section, _) in &catalog { counts[group_for(key, section)] += 1; }
        let engine=record.project.label();
        let parent=ui;
        let mut content=inspector::tabs(parent,&pal,engine,&groups,&counts,&mut self.external_settings_tab,&mut self.vodka_settings_filter,self.locale);
        let ui=&mut content;
        let tab=self.external_settings_tab.min(groups.len());
        let all=tab==groups.len();
        let needle=self.vodka_settings_filter.trim().to_lowercase();
        if tab==5 {ui.label(style::body(&pal,&experimental_notice));}
        let gpu = external_engine_record_gpu(record).unwrap_or(self.gpu.vendor);
        let enabled=!self.working&&!self.game_workload_active()&&!record.linked;
        let resolution_path=path.with_file_name("runnerauto-resolution");
        let before = match performance_profiles::read_source(&resolution_path, self.locale) {
            Ok(source) => source,
            Err(error) => { ui.label(format!("{error:#}")); return; }
        };
        let mut resolution = before.clone().unwrap_or_default();
        let mut changes: Vec<inspector::ChangeItem> = catalog.iter().filter_map(|(key,section,_)| {
            let current = ini.get(key)?;
            if current.is_empty() || current == "default" { return None; }
            Some(inspector::ChangeItem {
                label: self.tr_source(&key.replace('_', " ")),
                key: format!("{}::{}", section, key),
                from: self.tr("Padrão", "Default", "Predeterminado").to_string(),
                to: i18n::translate_option_value(self.locale, &current),
            })
        }).collect();
        if !resolution.is_empty() {
            changes.push(inspector::ChangeItem {
                label: self.tr_source("Resolution"), key: "display::resolution".to_string(),
                from: self.tr("Auto", "Auto", "Auto").to_string(), to: resolution.clone(),
            });
        }
        let count = changes.len();
        let mut did_reset = false;
        ui.scope(|ui|{
        let actions=self.inspector_side(ui,&target,&record.version,count,tab,enabled,&changes);
        if actions.reset || actions.reset_all {
            did_reset = true;
            for &(k,section,_) in &catalog {
                if (actions.reset_all || all || group_for(k,section)==tab)&&ini.get(k).is_some(){ini.remove(k);changed=true;}
            }
            if (actions.reset_all || all || tab==0) && !resolution.is_empty() { resolution.clear(); }
        }
        let mut shown=0;
        ui.add_enabled_ui(enabled, |ui| {
            if (all||tab==0)&&inspector::matches(&needle,&["resolution",&self.tr_source("Resolution")]) {
                shown+=1;
                let current=resolution.clone();
                let marked=!current.is_empty();
                let mut next = current.clone();
                inspector::card(&pal,marked).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    inspector::row(ui, |ui| {
                        ui.label(RichText::new(self.tr_source("Resolution")).font(style::sans_medium(14.0)).color(pal.success));
                        }, |ui| {
                            let mut options = vec![style::SelectOption::new(String::new(), i18n::translate_option_value(self.locale, "auto"))];
                            options.extend(vodka_catalog::RESOLUTIONS.iter().map(|&v| style::SelectOption::new(v.to_string(), v)));
                            let selected_label = if current.is_empty() { i18n::translate_option_value(self.locale, "auto") } else { current.clone() };
                            inspector::control(ui,&pal,"resolution",&mut next,&selected_label,&options);
                        });
                });
                ui.add_space(style::SP_SM);
                if next != current {
                    resolution = next;
                }
            }
            for &(key, section, choices) in &catalog {
                if !all && group_for(key, section) != tab { continue; }
                let raw_label = key.replace('_', " ");
                let label = self.tr_source(&raw_label);
                let current = ini.get(key).unwrap_or_else(|| "default".to_string());
                let marked=!current.is_empty()&&current!="default";
                if !inspector::matches(&needle,&[key,&raw_label,&label,section]){continue;}
                shown+=1;
                let mut next = current.clone();
                inspector::card(&pal,marked).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    inspector::row(ui, |ui| {
                            ui.label(RichText::new(&label).font(style::sans_medium(14.0)).color(pal.success));
                            ui.label(RichText::new(key).font(style::mono(11.0)).color(pal.text_disabled));
                            ui.label(RichText::new(format!("settings.ini · [{}]", section)).font(style::sans(12.0)).color(pal.text_secondary));
                        }, |ui| {
                            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr_source("Auto / default"))];
                            let generator = ini.get("frame_generator").unwrap_or_else(|| "default".into());
                            let caps = self.caps_for(gpu);
                            for &value in choices {
                                let allowed = external_quick::allows(record.project, key, value, &generator, caps);
                                if !allowed && key != "frame_generation" { continue; }
                                if gpu != GpuVendor::Nvidia && (value == "dlss" || (matches!(key, "reflex" | "frame_warp" | "neural_rendering" | "ray_reconstruction") && value != "off")) { continue; }
                                let mut option = style::SelectOption::new(value.to_string(), i18n::translate_option_value(self.locale, value));
                                if external_quick::needs_mfg_runtime(record.project, key, value, &generator, caps) {
                                    option = option.description(i18n::ui_text(self.locale, "profile.mfg_runtime"));
                                } else if external_quick::experimental_cap(record.project, key, value) {
                                    option = option.description(i18n::ui_text(self.locale, "profile.experimental_cap"));
                                }
                                options.push(if allowed { option } else { option.unavailable(external_quick::vodka_fg_unavailable_reason(&generator, caps, self.locale)) });
                            }
                            let selected_label = i18n::translate_option_value(self.locale, &current);
                            let response=inspector::control(ui,&pal,key,&mut next,&selected_label,&options);
                            if !rdna && key == "frame_generation" {
                                response.on_hover_text(self.tr_source("VODKA 0.7.6: native maximum 4x; FSR and XeSS on AMD, 2x. 8x is not available in this version."));
                            }
                        });
                });
                if next != current { external_quick::set(&mut ini, key, &next, section); external_quick::normalize(&mut ini, record.project, key, &next, self.caps_for(gpu)); changed = true; }
                ui.add_space(style::SP_SM);
            }
        });
                if shown==0{ui.label(self.tr("Nenhuma opção corresponde ao filtro nesta categoria.", "No option matches the filter in this tab.", "Ninguna opción coincide con el filtro en esta pestaña."));}
        });
        parent.advance_cursor_after_rect(ui.min_rect());
        let resolution_edit = (before.as_deref().unwrap_or_default() != resolution).then_some((before, resolution));
        if changed || resolution_edit.is_some() {
            match target.save_manual_with_console(original, &ini, resolution_edit, false, target.console(&self.config), self.locale) {
                Ok(()) => {
                    self.manual_saved(ui.ctx());
                    if did_reset { self.notifications.push(NotificationKind::Success, self.tr("Seção restaurada para os valores padrão.", "Section restored to defaults.", "Sección restaurada a los valores predeterminados.")); }
                }
                Err(e) => self.error_dialog = Some(format!("{engine}: {e:#}")),
            }
        } else if did_reset {
            self.notifications.push(NotificationKind::Info, self.tr("Esta seção já está nos valores padrão.", "This section is already at its defaults.", "Esta sección ya está en sus valores predeterminados."));
        }
    }

    /// A página externa apresenta as opções por projeto. Quando o runtime não publica
    /// um formato seguro de edição externa, a interface informa onde o próprio jogo as mantém.
    pub(crate) fn draw_external_project_settings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let Some(record) = self.external_settings_record.clone() else {
            self.screen = Screen::Installed;
            return;
        };
        let Some(_integration) = project_registry::get(record.project) else {
            self.screen = Screen::Installed;
            return;
        };
        let mut back = false;
        let mut open_settings_folder = false;
        let mut open_folder_action = false;
        style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
        egui::Frame::none()
            .fill(pal.bg)
            .inner_margin(egui::Margin::same(style::SUPPORT_OUTER_MARGIN))
            .show(ui, |ui| {
                let slot=inspector::title(ui,&pal,self.locale,record.project.label(),&record.version,external_engine_record_gpu(&record).unwrap_or(self.gpu.vendor).label(),&mut back);
                ui.scope(|ui|{
                if matches!(record.project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) {
                    self.draw_vodka_native_settings(ui, slot, &record);
                } else if record.project == HomeProjectCard::Jaxe {
                    self.draw_jaxe_native_settings(ui, slot, &record);
                } else if record.project == HomeProjectCard::MiniXs {
                    self.draw_minixs_native_settings(ui, slot, &record);
                } else {
                    let entries = match record.project {
                        HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy | HomeProjectCard::StivenLvdk | HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => new_ports::entries(record.project),
                        HomeProjectCard::ProjectKovak => kovak_catalog::entries(),
                        HomeProjectCard::Shadder => shadder_catalog::entries(),
                        HomeProjectCard::SherexAmd => sherex_catalog::entries(),
                        _ => Vec::new(),
                    };
                    match external_quick::settings_path(&self.config.install_root, &record, self.gpu.vendor) {
                        Ok(path) => self.draw_shared_native_settings(ui, slot, match record.project { HomeProjectCard::LarpMoreBetter=>"Larp More Better", HomeProjectCard::VictoryBogdy=>"Victory Bogdy", HomeProjectCard::StivenLvdk=>"StivenLVDK", HomeProjectCard::Clancy => "Clancy", HomeProjectCard::RadeonCity => "Radeon City", HomeProjectCard::ProjectKovak => "KOVAK", HomeProjectCard::Shadder => "SHADDER", _ => "Sherex AMD" }, path, entries),
                        Err(error) => { ui.label(format!("{error:#}")); }
                    }
                }
                });
                ui.add_space(style::SP_MD);
                ui.horizontal_wrapped(|ui| {
                    if style::button_dense(ui, &pal, self.tr("Pasta de configurações", "Settings folder", "Carpeta de ajustes"), BtnKind::Primary, Icon::Gear, !self.working && !self.game_workload_active()).clicked() {
                        open_settings_folder = true;
                    }
                    if style::button_dense(ui, &pal, self.tr("ABRIR PASTA DO PROJETO", "OPEN PROJECT FOLDER", "ABRIR CARPETA DEL PROYECTO"), BtnKind::Secondary, Icon::Folder, true).clicked() {
                        open_folder_action = true;
                    }
                });
                ui.add_space(style::SP_SM);
                ui.label(RichText::new(self.tr(
                    "O RunnerAuto só grava parâmetros com formato documentado. Opções avançadas que não possuem interface externa documentada permanecem no menu interno do jogo. Nenhum launcher gráfico de terceiros é aberto.",
                    "RunnerAuto writes only documented settings. Advanced options without a documented external interface remain in the in-game menu. No third-party graphical launcher is opened.",
                    "RunnerAuto solo escribe parámetros documentados. Las opciones avanzadas sin interfaz externa documentada permanecen en el menú del juego. No se abre ningún launcher gráfico de terceros."
                )).font(style::sans(10.5)).color(pal.text_disabled));
            });
        if back {
            self.external_settings_record = None;
            self.screen = self.external_settings_return_screen;
        }
        if open_folder_action {
            if let Err(error) = open_folder(&record.path) {
                self.error_dialog = Some(format!("RA-ENGINE-FOLDER-001\n{:#}", error));
            }
        }
        if open_settings_folder {
            // O botão de arquivos abre a localização real do arquivo de configuração,
            // não uma pasta genérica do port.
            let folder_result: Result<PathBuf> = external_quick::settings_path(&self.config.install_root, &record, self.gpu.vendor)
                .and_then(|path| path.parent().map(Path::to_path_buf).context("O settings.ini não possui pasta-pai."));
            let result = folder_result.and_then(|folder| create_and_open_folder(&folder));
            if let Err(error) = result {
                self.error_dialog = Some(format!("RA-ENGINE-SETTINGS-001\n{:#}", error));
            } else {
                self.status = i18n::ui_message(self.locale, "Opened the settings folder for {project}. No external launcher was started.", &[("project",record.project.label())]);
            }
        }
    }

    fn library_shortcut(&mut self, ctx: &egui::Context, blocked: bool) {
        if self.screen == Screen::GameSettings {
            return;
        }
        if blocked || ctx.memory(|m| m.any_popup_open()) { return; }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            self.screen = Screen::Installed;
            self.library_search_open = true;
            self.pending_focus_library_search = true;
            ctx.request_repaint();
        }
    }

    fn draw_installed(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os="linux")]
        let peng = self.config.pengvin.linked();

        // Reconcilia PID encerrado antes de calcular `idle`, para que os botões não permaneçam bloqueados.
        if let Some(pid) = self.external_game_pid {
            match ops::process_is_alive(pid) {
                Some(true) | None => {
                    // Estado desconhecido não equivale a processo encerrado. Mantém a sessão
                    // ocupada até o próximo scan ou até PARAR confirmar a saída.
                }
                Some(false) => {
                    let replacement = ops::find_game_process(&self.active_game_scan_dirs())
                        .filter(|candidate| ops::process_is_alive(*candidate) != Some(false));
                    if let Some(next_pid) = replacement {
                        self.external_game_pid = Some(next_pid);
                    } else {
                        self.finish_game_session();
                    }
                }
            }
        }
        // Instalações removidas manualmente não devem continuar aparecendo como "instaladas".
        // Keep filesystem reconciliation off the per-keystroke path.
        if self.library_scan.map_or(true, |at| at.elapsed() >= Duration::from_secs(3)) {
            self.library_scan = Some(Instant::now());
            let previous_engine_snapshot = serde_json::to_vec(&self.config.external_engine_installations).unwrap_or_default();
            prune_external_engine_installations(&mut self.config.external_engine_installations, &self.config.install_root);
            dedupe_external_engine_installations(&mut self.config.external_engine_installations, self.config.active_engine_path.as_deref());
            if self.config.active_engine_path.as_ref().is_some_and(|active| {
                !self.config.external_engine_installations.iter().any(|record| &record.path == active)
            }) {
                self.config.active_engine_path = None;
            }
            let engine_registry_changed = previous_engine_snapshot != serde_json::to_vec(&self.config.external_engine_installations).unwrap_or_default();
            if engine_registry_changed {
                save_config(&self.config);
                self.disk = None;
                self.disk_dirty = true;
            }
        }
        let rows=self.library_rows();
        #[cfg(target_os="linux")] let mut rows=rows;
        #[cfg(target_os="linux")]
        rows.retain(|row| row.engine.as_ref().map_or(row.record.platform == TargetOs::Linux && row.record.project == ProjectKind::LarpCity, |r| PROTON_PORTS.contains(&r.project)));
        #[cfg(target_os="linux")]
        if peng {if let Some(row)=self.pengvin_library(){rows.push(row);}}
        self.installed_workspace(ui,rows);
    }

    fn draw_help(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        // Grupo local da página para aplicar Multi Card Glow Hover em todas as seções de ajuda.
        style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
        // Mesmo padrão da página Apoiar: camada de fundo #1A1A1A, título verde e recuo de 32 px.
        style::preferences_page_frame(&pal)
            .inner_margin(Margin::symmetric(style::SUPPORT_CARD_PAD_X, style::SUPPORT_CARD_PAD_Y))
            .show(ui, |ui| {
                let content_width = ui.available_width();
                ui.set_min_width(content_width);
                ui.set_max_width(content_width);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("Ajuda & Diagnóstico", "Help & Diagnostics", "Ayuda y diagnóstico"))
                        .font(style::sans_medium(style::SUPPORT_TITLE_FONT))
                        .color(pal.success));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if style::button(ui, &pal, self.tr("Voltar", "Back", "Volver"), BtnKind::Secondary, Icon::Back, true).clicked() { self.screen = Screen::Home; }
                    });
                });
                ui.add_space(style::SP_MD);
                ui.add(egui::Label::new(
                    RichText::new(self.tr(
                        "Guias rápidos para configurar, iniciar e manter seus projetos LARP.",
                        "Quick guides to configure, launch, and maintain your LARP projects.",
                        "Guías rápidas para configurar, iniciar y mantener tus proyectos LARP."
                    ))
                        .font(style::sans(style::SUPPORT_BODY_FONT))
                        .color(pal.text_secondary),
                ).wrap());
                ui.add_space(style::SP_XL);
                if style::button(ui, &pal, self.tr("Rever guia rápido", "Show quick guide", "Ver guía rápida"), BtnKind::Secondary, Icon::Help, true).clicked() {
                    self.open_guide();
                    ui.ctx().request_repaint();
                }
                ui.add_space(style::SP_MD);
                self.draw_help_sections(ui);
            });
    }

    fn draw_help_sections(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let sections = [
            (self.tr("01 · DEFINIR A PASTA DO GAME", "01 · SET THE GAME FOLDER", "01 · DEFINIR LA CARPETA DEL JUEGO"), self.tr("Abra Instalados e clique em Pasta do Game. Selecione a pasta que contém game_scarlett_master.exe. O RunnerAuto grava game-dir.txt sem abrir uma janela de terminal.", "Open Installed and choose Game Folder. Select the folder containing game_scarlett_master.exe. RunnerAuto writes game-dir.txt without opening a terminal window.", "Abre Instalados y elige Carpeta del juego. Selecciona la carpeta que contiene game_scarlett_master.exe. RunnerAuto guarda game-dir.txt sin abrir una ventana de terminal.")),
            (self.tr("02 · INSTALAR UM PROJETO", "02 · INSTALL A PROJECT", "02 · INSTALAR UN PROYECTO"), self.tr("No Catálogo, escolha LarpCity (principal) ou LarpCity Neo (experimental), selecione uma release compatível com sua GPU e clique em Instalar projeto. O assistente mostra os discos, o espaço disponível e o destino antes de baixar.", "In Catalog, choose LarpCity (main) or LarpCity Neo (experimental), select a release compatible with your GPU, and choose Install project. The wizard shows drives, free space, and destination before downloading.", "En Catálogo, elige LarpCity (principal) o LarpCity Neo (experimental), selecciona una versión compatible con tu GPU y pulsa Instalar proyecto. El asistente muestra las unidades, el espacio disponible y el destino antes de descargar.")),
            (self.tr("03 · ATUALIZAR", "03 · UPDATE", "03 · ACTUALIZAR"), self.tr("Quando houver uma nova release compatível, o RunnerAuto informa a atualização no Catálogo e em Instalados. As atualizações preservam os saves e as configurações conhecidas.", "When a compatible release is available, RunnerAuto reports the update in Catalog and Installed. Updates preserve saves and known settings.", "Cuando hay una nueva versión compatible, RunnerAuto informa de la actualización en Catálogo e Instalados. Las actualizaciones conservan las partidas y la configuración conocida.")),
            (self.tr("04 · CACHE", "04 · CACHE", "04 · CACHÉ"), self.tr("Em Instalados, abra Cache para revisar os caches detectados e remover arquivos de shader/cache selecionados. Feche o jogo antes; arquivos em uso serão ignorados.", "In Installed, open Cache to review detected caches and remove selected shader/cache files. Close the game first; files in use are skipped.", "En Instalados, abre Caché para revisar las cachés detectadas y eliminar archivos de sombreadores/caché seleccionados. Cierra el juego antes; los archivos en uso se omiten.")),
            (self.tr("05 · PERFIS GRÁFICOS", "05 · GRAPHICS PROFILES", "05 · PERFILES GRÁFICOS"), i18n::installation_text(self.locale, "profile.help")),
            (self.tr("06 · ARMAZENAMENTO", "06 · STORAGE", "06 · ALMACENAMIENTO"), self.tr("O indicador soma as pastas dos projetos registrados e o cache compartilhado do RunnerAuto. Downloads temporários, logs e backups não entram no total.", "The indicator adds registered project folders and RunnerAuto's shared cache. Temporary downloads, logs, and backups are not included.", "El indicador suma las carpetas de los proyectos registrados y la caché compartida de RunnerAuto. Las descargas temporales, los registros y las copias de seguridad no se incluyen.")),
            (self.tr("07 · ERROS E LOGS", "07 · ERRORS AND LOGS", "07 · ERRORES Y REGISTROS"), self.tr("As mensagens incluem códigos RA-* e detalhes técnicos. RA-GPU-001 identifica HRESULTs DirectX de dispositivo gráfico removido ou redefinido, como 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). O código não prova que shaders ou pipelines causaram a falha; a causa interna depende de GetDeviceRemovedReason. O log do launcher fica em RunnerAuto/Logs e o log do runtime em projeto/logs/play.log ou projeto/bin/logs/play.log.", "Messages include RA-* codes and technical details. RA-GPU-001 identifies DirectX HRESULTs for a removed or reset graphics device, such as 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). This code does not prove shaders or pipelines caused the failure; the internal reason depends on GetDeviceRemovedReason. The launcher log is in RunnerAuto/Logs; the runtime log is in project/logs/play.log or project/bin/logs/play.log.", "Los mensajes incluyen códigos RA-* y detalles técnicos. RA-GPU-001 identifica HRESULT de DirectX para un dispositivo gráfico eliminado o reiniciado, como 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). El código no demuestra que los sombreadores o las canalizaciones causaran el fallo; la causa interna depende de GetDeviceRemovedReason. El registro del launcher está en RunnerAuto/Logs y el del runtime en proyecto/logs/play.log o proyecto/bin/logs/play.log.")),
            (self.tr("08 · PASTAS E PROJETOS", "08 · FOLDERS AND PROJECTS", "08 · CARPETAS Y PROYECTOS"), self.tr("As instalações e os downloads ficam em pastas separadas por GPU e projeto. O RunnerAuto organiza as instalações antigas ao iniciar e preserva as pastas em caso de conflito.", "Installations and downloads are grouped by GPU and project. RunnerAuto organizes older installations at startup and preserves folders in case of conflicts.", "Las instalaciones y descargas se agrupan por GPU y proyecto. RunnerAuto organiza las instalaciones antiguas al iniciar y conserva las carpetas en caso de conflicto.")),
            (self.tr("09 · BAIXO CONSUMO DURANTE O JOGO", "09 · LOW RESOURCE USE WHILE PLAYING", "09 · BAJO CONSUMO DURANTE EL JUEGO"), self.tr("Ao detectar o jogo, RunnerAuto pausa consultas remotas e varreduras de saves/disco, reduz a leitura de logs e a repintura da interface e solicita prioridade de segundo plano somente para si. A verificação do processo continua espaçada para manter STOP e detectar o encerramento. O uso residual não é literalmente zero.", "When a game is detected, RunnerAuto pauses remote queries and save/disk scans, reduces log polling and interface repainting, and requests background priority only for itself. Process checks continue at wider intervals so STOP remains available and game exit is detected. Residual use is not literally zero.", "Cuando detecta el juego, RunnerAuto pausa las consultas remotas y los análisis de partidas/disco, reduce la lectura de registros y el repintado de la interfaz y solicita prioridad en segundo plano solo para sí mismo. La comprobación del proceso continúa a intervalos para mantener STOP y detectar el cierre. El consumo residual no es literalmente cero.")),
            (self.tr("10 · EXPORTAR SAVE", "10 · EXPORT SAVE", "10 · EXPORTAR PARTIDA"), self.tr("Feche o jogo. Em Instalados, localize o projeto e abra o menu de saves. Escolha Exportar save e selecione uma pasta fora do perfil ativo. Aguarde a confirmação e guarde a pasta criada inteira.", "Close the game. Under Installed, find the project, open the save menu and choose Export save. Select a folder outside the active profile. Wait for confirmation and keep the entire exported folder.", "Cierra el juego. En Instalados, busca el proyecto y abre el menú de partidas. Elige Exportar partida y selecciona una carpeta fuera del perfil activo. Espera la confirmación y conserva la carpeta completa.")),
            (self.tr("11 · IMPORTAR SAVE", "11 · IMPORT SAVE", "11 · IMPORTAR PARTIDA"), self.tr("Com o jogo fechado, exporte primeiro o progresso atual. Em Instalados, abra o menu de saves do projeto de destino e escolha Importar save. Selecione o backup ou a pasta saves com slots SARC completos do título 7952987A. No LarpCity para Linux, selecione 7952987A com saves e storage. Teste o progresso antes de descartar a cópia.", "Close the game and export your current progress first. Under Installed, open the target project’s save menu and choose Import save. Select the backup or saves folder with complete SARC slots for title 7952987A. For LarpCity on Linux, select 7952987A with saves and storage. Verify your progress before discarding the copy.", "Cierra el juego y exporta primero tu progreso. En Instalados, abre el menú de partidas del proyecto de destino y elige Importar partida. Selecciona la copia o la carpeta saves con ranuras SARC completas del título 7952987A. Para LarpCity en Linux, selecciona 7952987A con saves y storage. Comprueba tu progreso antes de descartar la copia.")),
            (self.tr("12 · EXPORTAR PRESET", "12 · EXPORT PRESET", "12 · EXPORTAR PRESET"), self.tr("Salve os ajustes e feche o jogo. Em Instalados, no projeto desejado, abra PRESET › Exportar preset JSON. Escolha onde salvar o arquivo. Ele contém ajustes do projeto e a versão compatível, sem o progresso do jogo.", "Save your settings and close the game. Under Installed, open PRESET › Export preset JSON for your project. Choose where to save the file. It includes project settings and the compatible release, without game progress.", "Guarda los ajustes y cierra el juego. En Instalados, abre PRESET › Exportar preset JSON en tu proyecto. Elige dónde guardar el archivo. Contiene los ajustes y la versión compatible, sin el progreso del juego.")),
            (self.tr("13 · IMPORTAR PRESET", "13 · IMPORT PRESET", "13 · IMPORTAR PRESET"), self.tr("Feche o jogo e exporte o preset atual. Em Instalados, abra PRESET › Importar preset JSON. Selecione o JSON do mesmo projeto e versão. Confira os ajustes e confirme. Se o ID, nome ou versão divergirem, exporte um preset compatível.", "Close the game and export the current preset. Under Installed, choose PRESET › Import preset JSON. Select a JSON file for the same project and release. Review and confirm. If the ID, name or release differs, export a compatible preset.", "Cierra el juego y exporta el preset actual. En Instalados, elige PRESET › Importar preset JSON. Selecciona el JSON del mismo proyecto y versión. Revisa y confirma. Si el identificador, nombre o versión difieren, exporta un preset compatible.")),
        ];
        for (title, body) in sections {
            // Cada seção é um cartão independente, com o mesmo Multi Card Glow Hover de Apoiar.
            style::card_frame(&pal)
                .inner_margin(Margin::symmetric(style::SP_LG, style::SP_MD))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::CollapsingHeader::new(RichText::new(title).font(style::mono(12.0)).color(pal.text_secondary))
                        .id_salt(("help", title)).default_open(false).show(ui, |ui| {
                            ui.add_space(style::SP_SM);
                            ui.add(egui::Label::new(style::body(&pal, body)).wrap());
                        });
                });
            ui.add_space(style::SP_SM);
        }
        ui.add_space(style::SP_LG);
        ui.horizontal_wrapped(|ui| {
            if style::button(ui, &pal, self.tr("Abrir diretório de logs", "Open log directory", "Abrir directorio de registros"), BtnKind::Secondary, Icon::External, true).clicked() {
                let path = self.config.install_root.join("Logs");
                if ensure_runnerauto_layout(&self.config.install_root).is_ok() {
                    let _ = fs::create_dir_all(&path);
                    let _ = open_folder(&path);
                }
            }
            if style::button(ui, &pal, self.tr("Exportar diagnóstico", "Export diagnostics", "Exportar diagnóstico"), BtnKind::Success, Icon::Download, true).clicked() {
                if let Some(destination) = rfd::FileDialog::new().set_file_name("runnerauto-diagnostico.txt").save_file() {
                    match self.export_diagnostic(&destination) {
                        Ok(()) => self.status = i18n::ui_message(self.locale, "Diagnostics exported to {path}.", &[("path", &destination.display().to_string())]),
                        Err(error) => self.error_dialog = Some(format!("RA-HELP-001\n{}\n\n{}", self.tr_source("Could not export diagnostics. Check the destination folder."), error)),
                    }
                }
            }
        });
    }

    fn export_diagnostic(&self, destination: &Path) -> Result<()> {
        let root = &self.config.install_root;
        let (free, total) = ops::disk_space(root).unwrap_or((0, 0));
        let used = ops::runnerauto_usage(root, &self.config.installations);
        let mut report = String::new();
        report.push_str("RUNNERAUTO - DIAGNÓSTICO\n");
        report.push_str(&format!("Versão: {}\n", env!("CARGO_PKG_VERSION")));
        report.push_str(&format!("Sistema: {}\n", std::env::consts::OS));
        report.push_str(&format!("GPU: {}\n", self.gpu.vendor.label()));
        for name in &self.gpu.names { report.push_str(&format!("GPU detectada: {}\n", name)); }
        report.push_str("Performance profiles: native settings files (per adapter)\n");
        report.push_str(&format!("Destino: {}\n", root.display()));
        report.push_str(&format!("Uso RunnerAuto (projetos + cache compartilhado): {}\n", format_bytes(used)));
        report.push_str(&format!("Livre no volume: {}\nTotal do volume: {}\n", format_bytes(free), format_bytes(total)));
        report.push_str(&format!("Status: {}\n", self.status));
        if let Some(error) = &self.error_dialog { report.push_str(&format!("Último erro exibido: {}\n", error)); }
        report.push_str("\nINSTALAÇÕES\n");
        for installation in &self.config.installations {
            report.push_str(&format!("- {} {} | {} | {} | game_dir={}\n", installation.project.label(), installation.version,
                installation.path.display(), installation.platform.label(),
                installation.game_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "não configurado".into())));
        }
        for engine in &self.config.external_engine_installations {
            report.push_str(&format!("- {} {} | {} | GPU={} | executable={}\n", engine.project.label(), engine.version,
                engine.path.display(), external_engine_record_gpu(engine).unwrap_or(GpuVendor::Unknown).label(), engine.executable.display()));
        }
        report.push_str("\nLOGS RECENTES\n");
        let log_dir = root.join("Logs");
        if log_dir.is_dir() {
            for entry in fs::read_dir(&log_dir)?.flatten().take(20) {
                let path = entry.path();
                if path.is_file() {
                    report.push_str(&format!("\n--- {} ---\n", path.file_name().unwrap_or_default().to_string_lossy()));
                    report.push_str(&ops::tail_lines(&path, 40));
                    report.push('\n');
                }
            }
        }
        fs::write(destination, report).with_context(|| format!("Não foi possível gravar {}", destination.display()))?;
        Ok(())
    }

    fn start_tray(&mut self, ctx: egui::Context) {
        #[cfg(target_os = "windows")]
        {
            if self.tray_stop_tx.is_some() {
                return;
            }
            let (stop_tx, stop_rx) = mpsc::channel();
            let actions = self.tray_actions_tx.clone();
            let tip = format!("RunnerAuto · PID {} · {}", std::process::id(),
                self.tr("Clique para restaurar", "Click to restore", "Haz clic para restaurar"));
            let handle = thread::spawn(move || windows_tray::run(actions, stop_rx, ctx, tip));
            if let Ok(mut slot) = TRAY_THREAD.lock() { *slot = Some(handle); }
            self.tray_stop_tx = Some(stop_tx);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = ctx;
        }
    }

    /// Próximo quadro agendado. Na bandeja, o aplicativo dorme quase todo o tempo;
    /// mensagens do Windows e do watcher do jogo ainda acordam o egui imediatamente.
    fn next_repaint_delay(&self, hidden: bool, focused: bool) -> Duration {
        let game_running = self.game_is_running();
        if hidden {
            let work_pending = self.working || self.catalog_fetching || self.connection.is_probing() || self.stopping_game;
            // Mantém a reconciliação de processo ativa na bandeja caso o Windows não permita
            // abrir o handle de sincronização usado pelo watcher do kernel.
            let watch_game = self.game_launch_watch_until.is_some()
                || self.game_process.is_some()
                || self.external_game_pid.is_some()
                || self.game_stop_requested;
            return hidden_repaint_delay(work_pending, watch_game);
        }
        if self.working || (!game_running && (self.catalog_fetching || self.connection.is_probing())) {
            return Duration::from_millis(250);
        }
        if self.game_launch_watch_until.is_some() {
            return Duration::from_secs(2);
        }
        if game_running {
            return if !focused { Duration::from_secs(45) } else { Duration::from_secs(30) };
        }
        if !focused { Duration::from_secs(10) } else { Duration::from_secs(3) }
    }

    fn sync_process_power_mode(&mut self, hidden: bool, focused: bool) {
        // Preserve legacy power behavior when the optional mode is off. When on,
        // never throttle active preparation, installation or foreground interaction.
        let should_be_background = if self.config.smart_game_mode {
            (hidden || (self.game_is_running() && !focused))
                && !self.working && !self.game_launch_pending && !self.stopping_game
                && !self.game_stop_requested && self.game_launch_watch_until.is_none()
        } else { hidden || self.game_workload_active() };
        let was_background = self.background_mode_active;
        if was_background != should_be_background {
            set_runnerauto_background_mode(should_be_background);
            self.background_mode_active = should_be_background;
        }
        // Ao restaurar a janela, só retomamos tarefas locais. A seção de referências é
        // alimentada pelo JSON embutido e não inicia consultas de rede.
        if was_background && !should_be_background {
            self.disk_dirty = true;
            if self.screen == Screen::Installed && !self.game_workload_active() { self.refresh_saves(); }
        }
    }

    fn draw_smart_game_mode_preferences(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let locale = self.locale;
        let text = |key: &str| i18n::ui_text(locale, key);
        ui.label(style::caps_accent(&pal, &text("game_mode.section")));
        ui.add_space(style::SP_XS);
        let mut enabled = self.config.smart_game_mode;
        style::row_card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 72.0).max(80.0));
                    ui.label(RichText::new(text("game_mode.title")).font(style::mono(style::FS_11)).color(pal.text_primary));
                    ui.add(egui::Label::new(RichText::new(text("game_mode.description"))
                        .font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    style::toggle(ui, &pal, &mut enabled);
                });
            });
        });
        if enabled != self.config.smart_game_mode {
            let previous = self.config.smart_game_mode;
            self.config.smart_game_mode = enabled;
            match save_config_checked(&self.config) {
                Ok(()) => { ui.ctx().request_repaint(); }
                Err(error) => {
                    self.config.smart_game_mode = previous;
                    let message = format!("{}: {error:#}", text("game_mode.save_failed"));
                    self.status = message.clone();
                    self.notifications.push(NotificationKind::Warning, message);
                }
            }
        }
    }

    fn update_game_resources(&mut self, ctx: &egui::Context, hidden: bool) {
        // Use the existing lifecycle for both native Larp and external engines.
        // Do not evict while a launch is only pending or during stop reconciliation.
        let running = self.external_game_pid.is_some() || (self.game_process.is_some()
            && !self.game_launch_pending && self.game_launch_watch_until.is_none());
        let now = Instant::now();
        let running = running && !self.stopping_game && !self.game_stop_requested;
        let active = self.config.smart_game_mode && running;
        let cards_visible = !hidden && matches!(self.screen, Screen::Home | Screen::Installed);
        if self.game_resources.unused_cards_due(now, active, cards_visible) {
            if !self.card_textures.is_empty() {
                self.card_textures.clear();
                self.card_texture_order.clear();
            }
        } else if active && !cards_visible && !self.card_textures.is_empty() {
            if let Some(delay) = self.game_resources.next_unused_cards_in(now) {
                ctx.request_repaint_after(delay);
            }
        }
        match self.game_resources.tick(now, self.config.smart_game_mode, running, hidden) {
            smart_game_mode::Action::Release => {
                self.card_textures.clear();
                self.card_texture_order.clear();
                self.aurora_background.aurora_texture = None;
                // These exact cache entries are reconstructible. Do not clear egui memory
                // globally: it contains the current page, editor state and user interactions.
                ctx.data_mut(|data| {
                    for dark in [false, true] {
                        data.remove::<egui::TextureHandle>(egui::Id::new(("runnerauto_logo", dark)));
                        data.remove::<egui::TextureHandle>(egui::Id::new(("runnerauto_about_app_icon", dark)));
                    }
                });
                // Only release a custom image if its source is still available.
                if self.config.background_image.as_ref().is_some_and(|p| p.is_file())
                    && self.aurora_background.has_custom_image() {
                    self.aurora_background.clear_custom_image();
                    self.game_resources.background_image_released = true;
                }
            }
            smart_game_mode::Action::Restore => {
                if std::mem::take(&mut self.game_resources.background_image_released) {
                    if let Some(path) = self.config.background_image.clone() {
                        if let Err(error) = self.aurora_background.set_custom_image(ctx, &path, background_base_rgb(self.pal.dark)) {
                            let message = format!("{}: {error:#}", self.tr_source("game_mode.background_failed"));
                            self.status = message.clone();
                            self.notifications.push(NotificationKind::Warning, message);
                        }
                    }
                }
                // Cards and procedural Aurora are already lazy-loaded by the renderer.
            }
            smart_game_mode::Action::None => {}
        }
        if let Some(delay) = self.game_resources.next_release_in(now) {
            ctx.request_repaint_after(delay);
        }
    }

    fn stop_tray(&mut self) {
        if let Some(stop_tx) = self.tray_stop_tx.take() {
            let _ = stop_tx.send(());
            // Espera a thread remover o ícone da bandeja antes de o processo terminar.
            let handle = TRAY_THREAD.lock().ok().and_then(|mut slot| slot.take());
            if let Some(handle) = handle { let _ = handle.join(); }
        }
    }

    fn open_project_link(&mut self, url: &str) {
        if let Err(error) = open_url(url) {
            let message = format!("{}: {} ({error:#})", self.tr("Não foi possível abrir o endereço", "Could not open the link", "No se pudo abrir el enlace"), url);
            self.status = message.clone();
            self.notifications.push(NotificationKind::Warning, message);
        }
    }

    /// Abre a página de apoio fora da thread da interface; falhas retornam pelo canal de eventos.
    fn start_kofi_open(&mut self) {
        if self.kofi_opening { return; }
        let Some(url) = configured_kofi_url() else {
            self.status = self.tr_source("The Ko-fi link will be added after account creation.");
            return;
        };
        self.kofi_opening = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = webbrowser::open(&url)
                .map(|_| ())
                .map_err(|error| format!("{:#}", error));
            let _ = tx.send(WorkerEvent::KoFiOpenFinished(result));
        });
    }

    /// Com imagem personalizada, agrupa o conteúdo em uma superfície sólida para preservar a leitura.
    fn page_needs_panel(&self) -> bool {
        self.aurora_background.has_custom_image()
    }

    /// Executa `content` dentro de um painel sólido quando a página está sobre imagem personalizada.
    fn with_page_panel(&mut self, ui: &mut egui::Ui, content: impl FnOnce(&mut Self, &mut egui::Ui)) {
        if self.page_needs_panel() {
            let pal = self.pal;
            // Todas as páginas de Preferências compartilham o mesmo recuo externo da aba Support.
            // Outras telas continuam usando a margem padrão do sistema de cartões.
            let frame = if matches!(self.screen, Screen::Settings | Screen::Help) {
                style::card_frame(&pal).inner_margin(Margin::same(style::SUPPORT_OUTER_MARGIN))
            } else {
                style::card_frame(&pal)
            };
            frame.show_panel(ui, |ui| {
                ui.set_width(ui.available_width());
                content(self, ui);
            });
        } else {
            content(self, ui);
        }
    }

    /// Prévia do fundo (recorte exato usado pela janela, já com o overlay aplicado).
    fn draw_background_preview(&self, ui: &mut egui::Ui, width: f32) {
        let pal = self.pal;
        if let Some(texture) = self.aurora_background.custom_image.as_ref().map(|(_, texture)| texture.clone()) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, (width * 9.0 / 16.0).round()), egui::Sense::hover());
            let rounding = Rounding::same(10.0);
            let uv = AuroraBackground::cover_uv(texture.size_vec2(), rect);
            egui::Image::new(egui::load::SizedTexture::new(texture.id(), rect.size()))
                .uv(uv)
                .rounding(rounding)
                .paint_at(ui, rect);
            if let Some(overlay) = background_overlay_color(&self.config) {
                ui.painter().rect_filled(rect, rounding, overlay);
            }
            ui.painter().rect_stroke(rect, rounding, Stroke::new(1.0_f32, pal.border_visible));
        } else {
            // Sem imagem personalizada: moldura vazia com a mesma proporção do recorte.
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, (width * 9.0 / 16.0).round()), egui::Sense::hover());
            let rounding = Rounding::same(10.0);
            ui.painter().rect_filled(rect, rounding, pal.surface_raised);
            ui.painter().rect_stroke(rect, rounding, Stroke::new(1.0_f32, pal.border_visible));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.tr("Fundo padrão", "Default background", "Fondo predeterminado"),
                style::mono(10.5),
                pal.text_secondary,
            );
        }
    }

    /// Informações, botões e inputs do fundo: ficam à direita da prévia.
    fn draw_background_controls(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        ui.label(style::caps_accent(&pal, self.tr("Imagem de fundo", "Background image", "Imagen de fondo")));
        ui.add_space(style::SP_XS);
        ui.label(style::body(&pal, self.tr(
            "Formatos: PNG, JPG, WebP, BMP, GIF, TIFF, ICO, TGA, QOI e PNM. Recomendado: 1920 × 1080 ou superior (ultrawide: 3440 × 1440). A imagem cobre a janela sem distorção e pode ter as bordas cortadas.",
            "Formats: PNG, JPG, WebP, BMP, GIF, TIFF, ICO, TGA, QOI and PNM. Recommended: 1920 × 1080 or higher (ultrawide: 3440 × 1440). The image covers the window without distortion; edges may be cropped.",
            "Formatos: PNG, JPG, WebP, BMP, GIF, TIFF, ICO, TGA, QOI y PNM. Recomendado: 1920 × 1080 o superior (ultrapanorámico: 3440 × 1440). La imagen cubre la ventana sin deformarse; los bordes pueden recortarse."
        )));
        ui.add_space(style::SP_SM);
        let current_background = self.config.background_image.as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| self.tr("Fundo padrão", "Default background", "Fondo predeterminado").to_string());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(current_background).font(style::mono(10.5)).color(pal.text_secondary));
            if style::button(ui, &pal, self.tr("Escolher imagem", "Choose image", "Elegir imagen"), BtnKind::Secondary, Icon::Folder, true).clicked() {
                let mut dialog = rfd::FileDialog::new()
                    .set_title(self.tr("Selecione uma imagem para o fundo", "Choose a background image", "Seleccione una imagen para el fondo"))
                    .add_filter("Imagens", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "ico", "tga", "qoi", "pnm", "ppm", "pgm", "pbm"]);
                if let Some(parent) = self.config.background_image.as_ref().and_then(|path| path.parent()).filter(|path| path.is_dir()) {
                    dialog = dialog.set_directory(parent);
                }
                if let Some(path) = dialog.pick_file() {
                    match self.aurora_background.set_custom_image(ui.ctx(), &path, background_base_rgb(self.pal.dark)) {
                        Ok(()) => {
                            self.config.background_image = Some(path.clone());
                            save_config(&self.config);
                            self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "Background image applied: {file}.", &[("file", &path.file_name().unwrap_or_default().to_string_lossy())]));
                            self.status = i18n::ui_message(self.locale, "Background image applied: {file}.", &[("file", &path.file_name().unwrap_or_default().to_string_lossy())]);
                            ui.ctx().request_repaint();
                        }
                        Err(error) => {
                            self.notifications.push(NotificationKind::Error, i18n::ui_message(self.locale, "Could not apply the background image: {error}", &[("error", &format!("{error:#}") )]));
                            self.error_dialog = Some(format!("RA-APPEARANCE-BG-001\n{:#}", error));
                        }
                    }
                } else {
                    self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Selection cancelled. Current settings were kept."));
                }
            }
            if self.config.background_image.is_some()
                && style::button(ui, &pal, self.tr("Remover imagem", "Remove image", "Quitar imagen"), BtnKind::Danger, Icon::Trash, true).clicked() {
                self.config.background_image = None;
                self.aurora_background.clear_custom_image();
                save_config(&self.config);
                self.notifications.push(NotificationKind::Success, i18n::ui_text(self.locale, "Custom image removed. Default background restored."));
                self.status = self.tr_source("Custom image removed. Default background restored.");
                ui.ctx().request_repaint();
            }
        });

        // Background Overlay permanece integrado à superfície da página, sem cartão/fundo próprio.
        Frame::none()
            .inner_margin(Margin::symmetric(style::SP_MD, style::SP_SM))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Cabeçalho enxuto: título e switch compartilham a mesma linha.
                ui.horizontal(|ui| {
                    ui.label(style::caps_accent(&pal, self.tr("OVERLAY DO BACKGROUND", "BACKGROUND OVERLAY", "SUPERPOSICIÓN DEL FONDO")));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut enabled = self.config.background_overlay_enabled;
                        if style::toggle(ui, &pal, &mut enabled).changed() {
                            self.config.background_overlay_enabled = enabled;
                            save_config(&self.config);
                            ui.ctx().request_repaint();
                        }
                    });
                });

                let current_hex = self.config.background_overlay_color.to_ascii_uppercase();
                let selected_preset_name = BACKGROUND_OVERLAY_PRESETS
                    .iter()
                    .find(|(_, hex, _)| hex.eq_ignore_ascii_case(&current_hex))
                    .map(|(name, _, _)| *name)
                    .unwrap_or(self.tr("Personalizada", "Custom", "Personalizada"));

                // Presets de fundo usam o menu global, com amostra cromática em cada opção.
                let overlay_options: Vec<style::SelectOption<String>> = BACKGROUND_OVERLAY_PRESETS.iter()
                    .map(|(name, hex, group)| {
                        let rgb = parse_hex_rgb(hex).unwrap_or([255, 255, 255]);
                        let swatch = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        let description = if *group == "sunset" {
                            self.tr("Pôr do sol e luz do dia", "Sunset and daytime", "Atardecer y luz diurna")
                        } else {
                            self.tr("Noturno e neon", "Night and neon", "Noche y neón")
                        };
                        style::SelectOption::new((*hex).to_string(), *name).description(description).swatch(swatch)
                    })
                    .collect();
                let mut selected_hex = current_hex.clone();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("PRESET", "PRESET", "PREAJUSTE"))
                        .font(style::mono(9.0)).color(pal.text_secondary));
                    let width = (ui.available_width() - 82.0).clamp(150.0, 250.0);
                    let (_, changed_preset) = style::select_menu(ui, &pal, "background_overlay_preset", &mut selected_hex, selected_preset_name, &overlay_options, width);
                    if changed_preset {
                        self.config.background_overlay_color = selected_hex.clone();
                        self.background_overlay_hex_edit = selected_hex.clone();
                        save_config(&self.config);
                        ui.ctx().request_repaint();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if style::button_dense(ui, &pal, self.tr("RESTAURAR", "RESET", "RESTABLECER"), BtnKind::Ghost, Icon::Refresh, true).clicked() {
                            self.config.background_overlay_color = default_background_overlay_color();
                            self.background_overlay_hex_edit = self.config.background_overlay_color.clone();
                            self.config.background_overlay_opacity = DEFAULT_BACKGROUND_OVERLAY_OPACITY;
                            save_config(&self.config);
                            ui.ctx().request_repaint();
                        }
                    });
                });

                // Cor, seletor visual e valor HEX em uma única linha compacta.
                let current_rgb = parse_hex_rgb(&self.config.background_overlay_color)
                    .unwrap_or([19, 249, 192]);
                let mut picker_color = egui::Color32::from_rgb(current_rgb[0], current_rgb[1], current_rgb[2]);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("COR DO OVERLAY", "OVERLAY COLOR", "COLOR DE SUPERPOSICIÓN"))
                        .font(style::mono(9.0)).color(pal.text_secondary));
                    let (swatch, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                    ui.painter().rect_filled(swatch, egui::Rounding::same(6.0), pal.surface_raised);
                    ui.painter().rect_filled(
                        swatch.shrink(2.0),
                        egui::Rounding::same(4.0),
                        egui::Color32::from_rgb(current_rgb[0], current_rgb[1], current_rgb[2]),
                    );
                    ui.painter().rect_stroke(swatch, egui::Rounding::same(6.0), egui::Stroke::new(1.0_f32, pal.border_visible));

                    let picker = egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut picker_color,
                        egui::color_picker::Alpha::Opaque,
                    );
                    if picker.changed() {
                        let rgb = [picker_color.r(), picker_color.g(), picker_color.b()];
                        self.config.background_overlay_color = format_hex_rgb(rgb);
                        self.background_overlay_hex_edit = self.config.background_overlay_color.clone();
                        save_config(&self.config);
                        ui.ctx().request_repaint();
                    }

                    ui.label(RichText::new("HEX").font(style::mono(9.0)).color(pal.text_secondary));
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.background_overlay_hex_edit)
                            .font(style::mono(11.0))
                            .desired_width(82.0)
                            .char_limit(7)
                            .hint_text("#13F9C0"),
                    );
                    if edit.changed() {
                        if let Some(rgb) = parse_hex_rgb(&self.background_overlay_hex_edit) {
                            self.config.background_overlay_color = format_hex_rgb(rgb);
                            self.background_overlay_hex_edit = self.config.background_overlay_color.clone();
                            save_config(&self.config);
                            ui.ctx().request_repaint();
                        }
                    }
                });

                // O percentual fica imediatamente ao lado do slider, alinhado à direita.
                let mut opacity = self.config.background_overlay_opacity.min(100);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("OPACIDADE", "OPACITY", "OPACIDAD"))
                        .font(style::mono(9.0)).color(pal.text_secondary));
                    let value_width = 42.0;
                    let slider_width = (ui.available_width() - value_width - style::SP_XS).clamp(96.0, 232.0);
                    if style::percent_slider(ui, &pal, &mut opacity, slider_width).changed() {
                        self.config.background_overlay_opacity = opacity;
                        save_config(&self.config);
                        ui.ctx().request_repaint();
                    }
                    ui.add_sized(
                        egui::vec2(value_width, 18.0),
                        egui::Label::new(RichText::new(format!("{}%", opacity)).font(style::mono(11.0)).color(pal.success)),
                    );
                });

                if self.config.background_image.is_none() {
                    ui.label(RichText::new(self.tr(
                        "Selecione uma imagem de fundo para visualizar o overlay.",
                        "Choose a background image to preview the overlay.",
                        "Seleccione una imagen de fondo para previsualizar la superposición."
                    )).font(style::sans(10.0)).color(pal.text_disabled));
                } else if !self.config.background_overlay_enabled {
                    ui.label(RichText::new(self.tr(
                        "Overlay desativado — imagem sem tonalização.",
                        "Overlay off — image shown without tint.",
                        "Superposición desactivada: imagen sin tonalidad."
                    )).font(style::sans(10.0)).color(pal.text_secondary));
                }
            });
    }

    fn draw_settings_tabs(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let available_width = ui.available_width();
        ui.set_width(available_width);
        // Uma linha só, nunca quebra; a faixa ocupa toda a largura da página e rola se necessário.
        egui::ScrollArea::horizontal()
            .id_salt("settings-tabs-scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in PreferencesTab::ALL {
                        if style::nav_tab(ui, &pal, tab.label(self.locale), tab.icon(), self.preferences_tab == tab).clicked() {
                            self.preferences_tab = tab;
                        }
                    }
                });
            });
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let panelled = self.page_needs_panel();
        // Preferências usa a mesma largura horizontal da Biblioteca Local.
        let page_width = ui.available_width();
        ui.set_width(page_width);

        // As abas ficam numa faixa sólida própria para manter contraste sobre a imagem.
        if panelled {
            style::card_frame(&pal)
                .inner_margin(Margin::symmetric(style::SP_SM, style::SP_XS + 2.0))
                .rounding(egui::Rounding::same(style::TAB_HEIGHT * 0.5 + style::SP_XS + 2.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.draw_settings_tabs(ui);
                });
            ui.add_space(style::SP_MD);
        } else {
            self.draw_settings_tabs(ui);
            ui.add_space(style::SP_XL);
        }
        self.with_page_panel(ui, |this, ui| {
            let pal = this.pal;
            let padding = if this.preferences_tab == PreferencesTab::Support {
                Margin::symmetric(style::SUPPORT_CARD_PAD_X, style::SUPPORT_CARD_PAD_Y)
            } else {
                Margin::same(style::SP_LG)
            };
            if this.preferences_tab == PreferencesTab::About {
                style::card_frame(&pal)
                    .fill(pal.about_background())
                    .stroke(Stroke::new(style::STROKE_HAIRLINE, pal.border))
                    .rounding(Rounding::same(style::RADIUS_CARD))
                    .inner_margin(Margin::same(style::SP_LG))
                    .show(ui, |ui| {
                        let content_width = ui.available_width();
                        ui.set_min_width(content_width);
                        ui.set_max_width(content_width);
                        this.draw_settings_body(ui);
                    });
            } else {
                style::card_frame(&pal)
                    .fill(pal.surface_raised)
                    .inner_margin(padding)
                    .show(ui, |ui| {
                        let content_width = ui.available_width();
                        ui.set_min_width(content_width);
                        ui.set_max_width(content_width);
                        this.draw_settings_body(ui);
                    });
            }
        });
    }

    fn draw_language_selector_content(&self, ui: &mut egui::Ui, language: &mut AppLanguage) {
        let pal = self.pal;
        ui.set_min_height(LANGUAGE_CARD_CONTENT_MIN_HEIGHT);
        ui.label(style::body(&pal, self.tr(
            "Escolha o idioma da interface ou use o idioma detectado no sistema.",
            "Choose the interface language or follow the language detected from your system.",
            "Elige el idioma de la interfaz o usa el idioma detectado en el sistema.",
        )));
        ui.add_space(style::SP_SM);
        let language_options: Vec<style::SelectOption<AppLanguage>> = AppLanguage::OPTIONS.iter().copied()
            .map(|option| {
                let description = match option {
                    AppLanguage::Auto => self.tr("Segue o idioma detectado no sistema", "Follows the language detected by the system", "Sigue el idioma detectado por el sistema"),
                    _ => self.tr("Idioma da interface do RunnerAuto", "RunnerAuto interface language", "Idioma de la interfaz de RunnerAuto"),
                };
                style::SelectOption::new(option, if option == AppLanguage::Auto { self.tr("Automático (sistema)", "Automatic (system)", "Automático (sistema)").to_string() } else { option.label().to_string() }).description(description)
            })
            .collect();
        let selected_language_label = if *language == AppLanguage::Auto { self.tr("Automático (sistema)", "Automatic (system)", "Automático (sistema)") } else { language.label() };
        let selector_width = ui.available_width().min(320.0);
        style::select_menu(ui, &pal, "app_language_selector", language, selected_language_label, &language_options, selector_width);
        ui.add_space(style::SP_SM);
        ui.label(RichText::new(self.tr(
            "As alterações são aplicadas imediatamente.",
            "Changes apply immediately.",
            "Los cambios se aplican inmediatamente.",
        )).font(style::sans(style::FS_12)).color(pal.text_secondary));
    }

    fn draw_active_language_content(&self, ui: &mut egui::Ui, selected: AppLanguage) {
        let pal = self.pal;
        ui.set_min_height(LANGUAGE_CARD_CONTENT_MIN_HEIGHT);
        let effective = selected.effective();
        ui.label(style::caps_accent(&pal, self.tr("IDIOMA ATIVO", "ACTIVE LANGUAGE", "IDIOMA ACTIVO")));
        ui.add_space(style::SP_MD);
        ui.horizontal(|ui| {
            let (flag_rect, _) = ui.allocate_exact_size(egui::vec2(88.0, 58.0), egui::Sense::hover());
            style::flags::paint(ui.painter(), ui.ctx(), effective.flag_code(), flag_rect);
            ui.vertical(|ui| {
                ui.label(RichText::new(effective.label()).font(style::sans_medium(14.0)).color(pal.text_primary));
                ui.add_space(3.0);
                ui.label(RichText::new(if selected == AppLanguage::Auto {
                    self.tr("Detectado pelo sistema", "Detected from system", "Detectado por el sistema")
                } else {
                    self.tr("Escolhido manualmente", "Selected manually", "Elegido manualmente")
                }).font(style::sans(style::FS_12)).color(pal.text_secondary));
            });
        });
        ui.add_space(style::SP_MD);
    }

    fn draw_settings_body(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        match self.preferences_tab {
            PreferencesTab::Language => {
                let mut language = self.config.language;
                let available = ui.available_width();
                ui.label(style::caps_accent(&pal, self.tr("Idioma do aplicativo", "Application language", "Idioma de la aplicación")));
                ui.add_space(style::SP_MD);
                if available >= 620.0 {
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.x = style::SP_MD;
                        ui.columns(2, |columns| {
                            let width = columns[0].available_width();
                            let inner = (width - 2.0 * style::SP_LG - 2.0 * style::STROKE_HAIRLINE).max(0.0);
                            style::card_frame(&pal).show(&mut columns[0], |ui| {
                                ui.set_width(inner);
                                self.draw_language_selector_content(ui, &mut language);
                            });
                            style::card_frame(&pal).show(&mut columns[1], |ui| {
                                ui.set_width(inner);
                                self.draw_active_language_content(ui, language);
                            });
                        });
                    });
                } else {
                    let inner = (available - 2.0 * style::SP_LG - 2.0 * style::STROKE_HAIRLINE).max(0.0);
                    style::card_frame(&pal).show(ui, |ui| { ui.set_width(inner); self.draw_language_selector_content(ui, &mut language); });
                    ui.add_space(style::SP_MD);
                    style::card_frame(&pal).show(ui, |ui| { ui.set_width(inner); self.draw_active_language_content(ui, language); });
                }
                if language != self.config.language {
                    self.config.language = language;
                    self.locale = language.resolve();
                    self.notifications.retranslate_update_notice(self.locale);
                    self.status = self.tr("Idioma do aplicativo alterado.", "Application language changed.", "Idioma de la aplicación cambiado.").to_string();
                    save_config(&self.config);
                }
            }
            PreferencesTab::Appearance => {
                ui.label(style::caps_accent(&pal, self.tr("Aparência", "Appearance", "Apariencia")));
                ui.add_space(style::SP_MD);
                let mut mode = self.config.theme;
                if style::segmented(ui, &pal, "theme", &mut mode, &[
                    (ThemeMode::Dark, self.tr("Escuro", "Dark", "Oscuro")),
                    (ThemeMode::Light, self.tr("Claro", "Light", "Claro")),
                ], None) {
                    self.config.theme = mode;
                    self.pal = Palette::for_mode(mode);
                    if let Some(path) = self.config.background_image.clone() {
                        if let Err(error) = self.aurora_background.set_custom_image(
                            ui.ctx(),
                            &path,
                            background_base_rgb(self.pal.dark),
                        ) {
                            self.notifications.push(
                                NotificationKind::Warning,
                                i18n::ui_message(self.locale, "Could not rebuild the background for the new theme: {error}", &[("error", &format!("{error:#}"))]),
                            );
                        }
                    }
                    style::apply_theme(ui.ctx(), &self.pal);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(app_icon(self.pal.dark)))));
                    APP_ICON_THEME_DARK.store(self.pal.dark as usize, std::sync::atomic::Ordering::Release);
                    apply_native_window_icon(self.pal.dark);
                    save_config(&self.config);
                    ui.ctx().request_repaint();
                }

                ui.add_space(style::SP_LG);
                ui.label(style::caps_accent(&pal, self.tr(
                    "EFEITOS VISUAIS", "VISUAL EFFECTS", "EFECTOS VISUALES"
                )));
                ui.add_space(style::SP_XS);
                let mut glow_enabled = self.config.multi_card_glow_hover_enabled;
                let mut glow_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(self.tr(
                                "BRILHO NOS CARTÕES AO PASSAR O MOUSE", "CARD GLOW ON HOVER", "BRILLO AL PASAR EL CURSOR SOBRE LAS TARJETAS"
                            )).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(self.tr(
                                "Ativa o brilho interativo individual dos cartões em todas as páginas do RunnerAuto.",
                                "Enables the individual interactive glow on cards throughout RunnerAuto.",
                                "Activa el brillo interactivo individual de las tarjetas en todas las páginas de RunnerAuto."
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            glow_changed = style::toggle(ui, &pal, &mut glow_enabled).changed();
                        });
                    });
                });
                if glow_changed {
                    self.config.multi_card_glow_hover_enabled = glow_enabled;
                    style::glow::set_enabled(ui.ctx(), glow_enabled);
                    self.status = if glow_enabled {
                        self.tr("Multi Card Glow Hover ativado.", "Multi Card Glow Hover enabled.", "Multi Card Glow Hover activado.")
                    } else {
                        self.tr("Multi Card Glow Hover desativado.", "Multi Card Glow Hover disabled.", "Multi Card Glow Hover desactivado.")
                    }.to_string();
                    save_config(&self.config);
                    ui.ctx().request_repaint();
                }

                ui.add_space(style::SP_LG);
                ui.separator();
                ui.add_space(style::SP_MD);
                // Prévia à esquerda; informações, botões e inputs alinhados à direita da imagem.
                let total_width = ui.available_width();
                if total_width >= 760.0 {
                    let preview_width = style::BACKGROUND_PREVIEW_WIDTH.min(total_width * 0.45);
                    let column_gap = style::SP_XL;
                    let base_spacing = ui.spacing().item_spacing;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(preview_width, ui.available_height()),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(preview_width);
                                ui.spacing_mut().item_spacing = base_spacing;
                                self.draw_background_preview(ui, preview_width);
                            },
                        );
                        ui.add_space(column_gap);
                        let controls_width = (ui.available_width()).max(240.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(controls_width, ui.available_height()),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(controls_width);
                                ui.spacing_mut().item_spacing = base_spacing;
                                self.draw_background_controls(ui);
                            },
                        );
                    });
                } else {
                    // Janela estreita: a prévia vem primeiro e os controles descem logo abaixo.
                    let preview_width = ui.available_width().min(style::BACKGROUND_PREVIEW_WIDTH);
                    self.draw_background_preview(ui, preview_width);
                    ui.add_space(style::SP_MD);
                    self.draw_background_controls(ui);
                }
            }
            PreferencesTab::Notifications => {
                ui.label(style::caps_accent(&pal, self.tr("Notificação sonora", "Sound notification", "Notificación sonora")));
                ui.add_space(style::SP_SM);
                ui.label(style::body(&pal, self.tr(
                    "Avisar ao concluir instalações, atualizações e a compilação inicial de shaders e pipelines.",
                    "Play a sound when installs, updates, or the initial shader and pipeline build finish.",
                    "Avisar al terminar instalaciones, actualizaciones y la compilación inicial de shaders y pipelines."
                )));
                ui.add_space(style::SP_LG);
                style::card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        if style::button(ui, &pal, self.tr("Tocar som", "Play sound", "Probar sonido"), BtnKind::Secondary, Icon::None, true).clicked() {
                            self.status = self.tr("Reproduzindo som de teste.", "Playing test sound.", "Reproduciendo sonido de prueba.").to_string();
                            play_completion_sound();
                            ui.ctx().request_repaint();
                        }
                        ui.add_space(style::SP_MD);
                        ui.label(style::caps_accent(&pal, self.tr("Ativar aviso", "Enable sound", "Activar sonido")));
                        let mut enabled = self.config.sound_notifications;
                        if style::toggle(ui, &pal, &mut enabled).changed() {
                            self.config.sound_notifications = enabled;
                            self.status = if enabled {
                                self.tr("Notificação sonora ativada.", "Sound notification enabled.", "Notificación sonora activada.").to_string()
                            } else {
                                self.tr("Notificação sonora desativada.", "Sound notification disabled.", "Notificación sonora desactivada.").to_string()
                            };
                            save_config(&self.config);
                        }
                    });
                    ui.add_space(style::SP_SM);
                    ui.label(RichText::new(self.tr(
                        "O som é reproduzido ao concluir a instalação, a atualização e a compilação inicial de shaders/pipelines.",
                        "The sound plays when installation, updating, and the initial shader/pipeline compilation are completed.",
                        "El sonido se reproduce al finalizar la instalación, la actualización y la compilación inicial de shaders y pipelines.",
                    )).font(style::sans(12.0)).color(pal.text_disabled));
                });
                ui.add_space(style::SP_SM);
                ui.label(RichText::new(completion_audio_source_label(self.locale)).font(style::mono(10.5)).color(pal.text_disabled));
            }
            PreferencesTab::Shortcuts => self.draw_shortcut_preferences(ui),
            PreferencesTab::Behavior => {
                ui.label(style::caps_accent(&pal, self.tr("Comportamento", "Behavior", "Comportamiento")));
                ui.add_space(style::SP_XS);
                ui.label(style::body(&pal, self.tr(
                    "Configure como o RunnerAuto inicia os projetos, executa verificações e permanece ativo.",
                    "Configure how RunnerAuto starts projects, performs checks, and stays active.",
                    "Configura cómo RunnerAuto inicia los proyectos, realiza verificaciones y permanece activo.",
                )));
                ui.add_space(style::SP_LG);
                self.draw_startup_switch(ui);
                ui.add_space(style::SP_SM);
                let mut smart_filter = self.config.smart_project_filter_enabled;
                let mut smart_filter_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(self.tr("FILTRO INTELIGENTE DE PROJETOS", "SMART PROJECT FILTER", "FILTRO INTELIGENTE DE PROYECTOS")).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(self.tr(
                                "Mostra filtros por GPU, VRAM e RAM no catálogo. Dados ausentes aparecem como NÃO VERIFICADO; consumo reportado não é tratado como requisito oficial.",
                                "Shows GPU, VRAM and RAM filters in the catalog. Missing data is marked NOT VERIFIED; reported usage is not treated as an official requirement.",
                                "Muestra filtros de GPU, VRAM y RAM en el catálogo. Los datos ausentes se marcan como NO VERIFICADOS; el consumo reportado no es un requisito oficial."
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            smart_filter_changed = style::toggle(ui, &pal, &mut smart_filter).changed();
                        });
                    });
                });
                if smart_filter_changed {
                    self.config.smart_project_filter_enabled = smart_filter;
                    if !smart_filter {
                        self.project_filter = 0;
                        self.project_filter_vram_gb = None;
                        self.project_filter_ram_gb = None;
                        self.project_filter_documented_only = false;
                        self.project_filter_panel_open = false;
                    }
                    self.ensure_selected_project_visible();
                    self.status = if smart_filter {
                        self.tr("Filtro inteligente de projetos ativado.", "Smart project filter enabled.", "Filtro inteligente de proyectos activado.").to_string()
                    } else {
                        self.tr("Filtro inteligente de projetos desativado.", "Smart project filter disabled.", "Filtro inteligente de proyectos desactivado.").to_string()
                    };
                    save_config(&self.config);
                }
                ui.add_space(style::SP_LG);
                self.carousel_preferences(ui);
                self.draw_edge_docking_preferences(ui);
                ui.add_space(style::SP_LG);
                self.draw_smart_game_mode_preferences(ui);
                ui.add_space(style::SP_LG);
                self.draw_backup_preferences(ui);
                ui.add_space(style::SP_LG);
                ui.label(style::caps_accent(&pal, self.tr("Inicialização dos projetos", "Project startup", "Inicio de los proyectos")));
                ui.add_space(style::SP_XS);
                ui.label(style::body(&pal, self.tr(
                    "Defina como as janelas de console e os processos auxiliares aparecem durante a inicialização.",
                    "Choose how console windows and helper processes appear during startup.",
                    "Define cómo aparecen las ventanas de consola y los procesos auxiliares durante el inicio.",
                )));
                ui.add_space(style::SP_SM);

                let mut show_cmd = self.config.show_port_cmd_windows;
                let mut show_cmd_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(self.tr("JANELAS CMD DOS PROJETOS", "PROJECT CMD WINDOWS", "VENTANAS CMD DE LOS PROYECTOS")).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(self.tr(
                                "Exibe as janelas de console dos motores e scripts durante a inicialização. Os registros continuam sendo salvos nos logs.",
                                "Shows the console windows used by engines and scripts during startup. Logs continue to be saved.",
                                "Muestra las ventanas de consola de los motores y scripts durante el inicio. Los registros siguen guardándose en los logs.",
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            show_cmd_changed = style::toggle(ui, &pal, &mut show_cmd).changed();
                        });
                    });
                });
                if show_cmd_changed {
                    self.config.show_port_cmd_windows = show_cmd;
                    self.status = if show_cmd {
                        self.tr("Janelas CMD dos projetos ativadas.", "Project CMD windows enabled.", "Ventanas CMD de los proyectos activadas.")
                    } else {
                        self.tr("Janelas CMD dos projetos ocultadas.", "Project CMD windows hidden.", "Ventanas CMD de los proyectos ocultadas.")
                    }.to_string();
                    save_config(&self.config);
                }
                ui.add_space(style::SP_SM);

                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(style::caps(&pal,self.tr("VALIDAÇÃO AUTOMÁTICA SHA-256","AUTOMATIC SHA-256 VALIDATION","VALIDACIÓN AUTOMÁTICA SHA-256")));
                    ui.label(self.tr(
                        "A verificação é obrigatória quando há SHA-256 oficial. Um valor inválido ou divergente bloqueia a instalação. Pacotes de projetos sem hash recebem um aviso e ficam sem selo.",
                        "Verification is mandatory when an official SHA-256 is available. An invalid or mismatched value blocks installation. Project packages without a hash get a warning and no badge.",
                        "La verificación es obligatoria cuando hay SHA-256 oficial. Un valor inválido o diferente bloquea la instalación. Los paquetes de proyectos sin hash reciben un aviso y quedan sin distintivo."
                    ));
                });
                ui.add_space(style::SP_SM);

                let mut minimize_on_start = self.config.minimize_on_game_start;
                let mut minimize_on_start_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(self.tr("MINIMIZAR AO INICIAR UM JOGO", "MINIMIZE WHEN STARTING A GAME", "MINIMIZAR AL INICIAR UN JUEGO")).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(self.tr(
                                "Minimiza o RunnerAuto para a barra de tarefas quando a inicialização do jogo é confirmada. O aplicativo continua ativo em segundo plano.",
                                "Minimizes RunnerAuto to the taskbar after game startup is confirmed. The app stays active in the background.",
                                "Minimiza RunnerAuto en la barra de tareas cuando se confirma el inicio del juego. La aplicación sigue activa en segundo plano."
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            minimize_on_start_changed = style::toggle(ui, &pal, &mut minimize_on_start).changed();
                        });
                    });
                });
                if minimize_on_start_changed {
                    self.config.minimize_on_game_start = minimize_on_start;
                    self.status = if minimize_on_start { "RunnerAuto será minimizado ao iniciar um jogo." } else { "Minimização automática ao iniciar um jogo desativada." }.to_string();
                    save_config(&self.config);
                }

                ui.add_space(style::SP_LG);
                ui.label(style::caps_accent(&pal, self.tr("Minimizar para a bandeja", "Minimize to system tray", "Minimizar a la bandeja")));
                ui.add_space(style::SP_XS);
                ui.label(style::body(&pal, self.tr(
                    "Ao fechar a janela, o RunnerAuto continua em execução na bandeja do Windows. Use o ícone ao lado do relógio para restaurar a janela ou sair do aplicativo.",
                    "When the window is closed, RunnerAuto keeps running in the Windows notification area. Use its tray icon to restore the window or exit the app.",
                    "Al cerrar la ventana, RunnerAuto sigue ejecutándose en la bandeja de Windows. Use su icono para restaurar la ventana o salir."
                )));
                ui.add_space(style::SP_MD);
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(self.tr("MINIMIZAR AO FECHAR", "MINIMIZE ON CLOSE", "MINIMIZAR AL CERRAR")).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.label(RichText::new(self.tr(
                                "X fecha a janela, mas mantém o RunnerAuto ativo.",
                                "X closes the window but keeps RunnerAuto running.",
                                "X cierra la ventana, pero mantiene RunnerAuto activo.",
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if cfg!(target_os = "windows") {
                                let mut enabled = self.config.minimize_to_tray;
                                if style::toggle(ui, &pal, &mut enabled).changed() {
                                    self.config.minimize_to_tray = enabled;
                                    if enabled {
                                        self.start_tray(ui.ctx().clone());
                                        self.status = self.tr_source("Minimize to tray enabled.");
                                    } else {
                                        self.stop_tray();
                                        self.status = self.tr_source("Minimize to tray disabled.");
                                    }
                                    save_config(&self.config);
                                }
                            } else {
                                ui.label(RichText::new(self.tr("DISPONÍVEL NO WINDOWS", "WINDOWS ONLY", "SOLO EN WINDOWS")).font(style::mono(style::FS_10)).color(pal.text_disabled));
                            }
                        });
                    });
                });
                if self.config.minimize_to_tray && cfg!(target_os = "windows") {
                    ui.add_space(style::SP_SM);
                    ui.label(RichText::new(self.tr(
                        "O ícone do RunnerAuto permanece na área de notificação enquanto o aplicativo estiver ativo.",
                        "The RunnerAuto icon remains in the notification area while the app is running.",
                        "El icono de RunnerAuto permanece en el área de notificación mientras la aplicación esté activa.",
                    )).font(style::sans(style::FS_12)).color(pal.text_disabled));
                }
                ui.add_space(style::SP_SM);
                let motion_title = self.tr("MOVIMENTO REDUZIDO", "REDUCED MOTION", "MOVIMIENTO REDUCIDO").to_string();
                let motion_text = self.tr(
                    "Desliga as animações do overlay de instalação (spinner e pontos). O progresso continua sendo mostrado.",
                    "Turns off the install overlay animations (spinner and dots). Progress still updates.",
                    "Apaga las animaciones del overlay de instalación (spinner y puntos). El progreso sigue actualizando.",
                ).to_string();
                let mut motion = self.config.reduce_motion;
                let mut motion_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(motion_title).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(motion_text).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            motion_changed = style::toggle(ui, &pal, &mut motion).changed();
                        });
                    });
                });
                if motion_changed {
                    self.config.reduce_motion = motion;
                    self.status = if motion {
                        self.tr("Animações reduzidas.", "Animations reduced.", "Animaciones reducidas.").to_string()
                    } else {
                        self.tr("Animações completas.", "Full animations.", "Animaciones completas.").to_string()
                    };
                    save_config(&self.config);
                }
                ui.add_space(style::SP_LG);
                ui.label(style::caps_accent(&pal, self.tr("Restaurar padrões", "Restore defaults", "Restaurar valores predeterminados")));
                ui.add_space(style::SP_MD);
                self.draw_reset_card(ui, ResetKind::App);
                ui.add_space(style::SP_MD);
                self.draw_reset_card(ui, ResetKind::Projects);
            }
            PreferencesTab::Install => self.draw_storage_page(ui),
            PreferencesTab::Hardware => {
                style::card_frame(&pal).show(ui, |ui| {
                    ui.label(style::caps_accent(&pal, self.tr("Hardware", "Hardware", "Hardware")));
                    ui.add_space(style::SP_SM);
                    style::stat_row(ui, &pal, self.tr("Fabricante", "Manufacturer", "Fabricante"), &self.gpu.vendor.label().to_uppercase(), pal.text_primary);
                    if self.gpu.names.is_empty() {
                        ui.add_space(style::SP_SM);
                        ui.label(style::body(&pal, self.tr("Nenhum nome de GPU foi retornado pelo sistema.", "The system did not return a GPU name.", "El sistema no devolvió ningún nombre de GPU.")));
                    }
                    for name in &self.gpu.names {
                        style::stat_row(ui, &pal, self.tr("GPU", "GPU", "GPU"), name, pal.text_primary);
                    }
                    #[cfg(target_os="linux")]
                    linux_hardware::details(ui, &pal, self.locale);
                    ui.add_space(style::SP_MD);
                    if style::button(ui, &pal, self.tr("Detectar novamente", "Detect again", "Detectar nuevamente"), BtnKind::Secondary, Icon::None, true).clicked() {
                        #[cfg(target_os="linux")]
                        linux_hardware::refresh(ui);
                        self.gpu = detect_gpu();
                        self.selected_release_tag.clear();
                    }
                });
            }
            PreferencesTab::About => {
                self.draw_about_page(ui);
            }
            PreferencesTab::Support => {
                let content_width = ui.available_width();
                ui.set_width(content_width);
                // Todo o espaçamento vertical/horizontal desta composição é explícito.
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                ui.set_min_height(style::SUPPORT_CONTENT_MIN_HEIGHT);
                ui.add_space(style::SUPPORT_TOP_GAP);

                if content_width >= 820.0 {
                    // A coluna textual ocupa a maior parte da largura; o conjunto
                    // xícara + botão fica ancorado à direita, como no layout de referência.
                    let right_width = style::SUPPORT_RIGHT_COLUMN_WIDTH;
                    let right_pad = style::SUPPORT_RIGHT_PAD;
                    let left_width = (content_width * style::SUPPORT_LEFT_COLUMN_FRACTION)
                        .min((content_width - right_width - right_pad).max(1.0));
                    let center_gap = (content_width - left_width - right_width - right_pad).max(0.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_width, style::SUPPORT_ROW_HEIGHT),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left_width);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(style::SP_SM);
                                ui.label(RichText::new(self.tr("Apoie o RunnerAuto", "Support RunnerAuto", "Apoya a RunnerAuto"))
                                    .font(style::sans_medium(style::SUPPORT_TITLE_FONT))
                                    .color(pal.success));
                                ui.add_space(style::SP_MD);
                                ui.add(egui::Label::new(RichText::new(self.tr(
                                    "O RunnerAuto é um projeto independente, sem fins lucrativos e de código aberto. Se este aplicativo facilitou sua vida e você deseja contribuir para que o desenvolvimento continue, você pode me pagar um café!",
                                    "RunnerAuto is an independent, non-profit, open-source project. If this app made your life easier and you would like to help development continue, you can buy me a coffee!",
                                    "RunnerAuto es un proyecto independiente, sin fines de lucro y de código abierto. Si esta aplicación te facilitó las cosas y quieres contribuir a que el desarrollo continúe, ¡puedes invitarme a un café!"
                                )).font(style::sans(style::SUPPORT_BODY_FONT)).color(pal.text_secondary)).wrap());
                            },
                        );
                        ui.add_space(center_gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_width, style::SUPPORT_ROW_HEIGHT),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_sized(
                                    egui::vec2(style::SUPPORT_CUP_BOX[0], style::SUPPORT_CUP_BOX[1]),
                                    egui::Label::new(RichText::new("☕")
                                        .font(style::sans_medium(style::SUPPORT_CUP_FONT))
                                        .color(pal.success))
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                ui.add_space(style::SUPPORT_CUP_BUTTON_GAP);
                                if style::button_full(ui, &pal, self.tr("Apoiar via Ko-fi", "Support via Ko-fi", "Apoyar a través de Ko-fi"), BtnKind::Success, Icon::Coffee, !self.kofi_opening).clicked() {
                                    self.start_kofi_open();
                                }
                                if self.kofi_opening {
                                    ui.add_space(style::SP_SM);
                                    ui.label(RichText::new(self.tr("Abrindo Ko-fi no navegador padrão…", "Opening Ko-fi in your default browser…", "Abriendo Ko-fi en el navegador predeterminado…"))
                                        .font(style::mono(10.5)).color(pal.text_disabled));
                                }
                            },
                        );
                        ui.add_space(right_pad);
                    });
                } else {
                    // Em janelas estreitas, mantém a hierarquia sem comprimir o botão.
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.tr("Apoie o RunnerAuto", "Support RunnerAuto", "Apoya a RunnerAuto"))
                            .font(style::sans_medium(style::SUPPORT_TITLE_FONT))
                            .color(pal.success));
                        ui.add_space(style::SP_MD);
                        ui.add(egui::Label::new(RichText::new(self.tr(
                            "O RunnerAuto é um projeto independente, sem fins lucrativos e de código aberto. Se este aplicativo facilitou sua vida e você deseja contribuir para que o desenvolvimento continue, você pode me pagar um café!",
                            "RunnerAuto is an independent, non-profit, open-source project. If this app made your life easier and you would like to help development continue, you can buy me a coffee!",
                            "RunnerAuto es un proyecto independiente, sin fines de lucro y de código abierto. Si esta aplicación te facilitó las cosas y quieres contribuir a que el desarrollo continúe, ¡puedes invitarme a un café!"
                        )).font(style::sans(style::SUPPORT_BODY_FONT)).color(pal.text_secondary)).wrap());
                        ui.add_space(style::SP_MD);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("☕").font(style::sans_medium(style::SUPPORT_CUP_FONT)).color(pal.success));
                            ui.add_space(style::SUPPORT_CUP_BUTTON_GAP);
                            if style::button(ui, &pal, self.tr("Apoiar via Ko-fi", "Support via Ko-fi", "Apoyar a través de Ko-fi"), BtnKind::Success, Icon::Coffee, !self.kofi_opening).clicked() {
                                self.start_kofi_open();
                            }
                            if self.kofi_opening {
                                ui.add_space(style::SP_SM);
                                ui.label(RichText::new(self.tr("Abrindo Ko-fi no navegador padrão…", "Opening Ko-fi in your default browser…", "Abriendo Ko-fi en el navegador predeterminado…"))
                                    .font(style::mono(10.5)).color(pal.text_disabled));
                            }
                        });
                    });
                }

                let footer_gap = if content_width >= 820.0 {
                    style::SUPPORT_FOOTER_GAP
                } else {
                    style::SP_LG
                };
                ui.add_space(footer_gap);
                ui.separator();
                ui.add_space(style::SP_MD + style::SP_XS);
                ui.add(egui::Label::new(RichText::new(self.tr(
                    "As doações são 100% voluntárias e não concedem acesso a recursos exclusivos, arquivos de jogos ou projetos pagos. O RunnerAuto continuará sendo gratuito e de código aberto. O RunnerAuto não é afiliado, endossado ou autorizado por desenvolvedoras, publicadoras ou empresas detentoras dos direitos de jogos. As doações destinam-se exclusivamente à manutenção do código-fonte e da infraestrutura deste launcher.",
                    "Donations are 100% voluntary and do not grant access to exclusive features, game files, or paid projects. RunnerAuto will remain free and open source. RunnerAuto is not affiliated with, endorsed by, or authorized by game developers, publishers, or companies that hold game rights. Donations are used exclusively to maintain this launcher's source code and infrastructure.",
                    "Las donaciones son 100% voluntarias y no conceden acceso a funciones exclusivas, archivos de juegos ni proyectos de pago. RunnerAuto seguirá siendo gratuito y de código abierto. RunnerAuto no está afiliado, respaldado ni autorizado por desarrolladores, editores o empresas titulares de derechos de juegos. Las donaciones se destinan exclusivamente al mantenimiento del código fuente y la infraestructura de este launcher."
                )).font(style::sans(style::SUPPORT_LEGAL_FONT)).color(pal.text_disabled)).wrap());
            }
        }
    }

    /// Capacidades para uma instalação: usa o modelo detectado quando o fabricante confere.
    fn caps_for(&self, vendor: GpuVendor) -> gpu_caps::GpuCaps {
        if vendor == self.gpu.vendor { self.gpu.caps() } else { gpu_caps::GpuCaps::detect(vendor, &[]) }
    }

    fn draw_about_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        // Mantém todos os cards de Sobre no mesmo grupo de hover, inclusive grids e chips.
        style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
        let page_width = ui.available_width();
        ui.set_width(page_width);
        ui.spacing_mut().item_spacing = egui::vec2(style::SP_MD, style::SP_MD);
        let mut open_target: Option<&'static str> = None;

        // Título da página: fora do card do RunnerAuto, verde e alinhado à esquerda.
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.label(style::caps_accent(&pal, self.tr("Sobre", "About", "Acerca de")));
        });
        ui.add_space(style::SP_XS);

        // Hero — mesma hierarquia e distribuição do mockup HTML premium.
        style::card_frame(&pal)
            .inner_margin(Margin::same(30.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let inner_width = ui.available_width();
                if inner_width >= 760.0 {
                    let right_width = 272.0;
                    let left_width = (inner_width - right_width - style::SP_LG).max(320.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_width, 124.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = style::SP_MD;
                                draw_about_logo_icon(ui, &pal, 76.0);
                                ui.vertical(|ui| {
                                    ui.set_width((left_width - 100.0).max(180.0));
                                    ui.label(RichText::new("RunnerAuto").font(style::sans_medium(34.0)).color(pal.text_primary));
                                    ui.add_space(style::SP_XS);
                                    ui.add(egui::Label::new(RichText::new(self.tr(
                                        "No RunnerAuto, cada projeto tem seu próprio catálogo de versões. Você pode consultar, instalar e atualizar pacotes e gerenciar as instalações locais.",
                                        "Each project has its own version catalog in RunnerAuto. You can browse, install and update packages and manage local installations.",
                                        "Cada proyecto tiene su propio catálogo de versiones en RunnerAuto. Puedes consultar, instalar y actualizar paquetes y gestionar las instalaciones locales.",
                                    )).font(style::sans(14.0)).color(pal.text_secondary)).wrap());
                                });
                            },
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_width, 124.0),
                            Layout::top_down(Align::Max),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add_space(6.0);
                                // Versão, licença e GitHub; texto de atualização abaixo.
                                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                    self.about_hero_links(ui, &pal, &mut open_target);
                                });
                                ui.add_space(style::SP_XS);
                                about_meta_line(ui, &pal, self.tr("Criador do projeto", "Project creator", "Creador del proyecto"), "Kayber");
                                about_meta_line(ui, &pal, self.tr("Estilo visual", "Visual style", "Estilo visual"), style::STYLE_NAME);
                            },
                        );
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            draw_about_logo_icon(ui, &pal, 64.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("RunnerAuto").font(style::sans_medium(30.0)).color(pal.text_primary));
                            });
                        });
                        ui.add_space(style::SP_SM);
                        ui.add(egui::Label::new(style::body(&pal, self.tr(
                            "No RunnerAuto, cada projeto tem seu próprio catálogo de versões. Você pode consultar, instalar e atualizar pacotes e gerenciar as instalações locais.",
                            "Each project has its own version catalog in RunnerAuto. You can browse, install and update packages and manage local installations.",
                            "Cada proyecto tiene su propio catálogo de versiones en RunnerAuto. Puedes consultar, instalar y actualizar paquetes y gestionar las instalaciones locales.",
                        ))).wrap());
                        ui.add_space(style::SP_SM);
                        self.about_hero_links(ui, &pal, &mut open_target);
                        ui.add_space(style::SP_XS);
                        about_meta_line_left(ui, &pal, self.tr("Criador do projeto", "Project creator", "Creador del proyecto"), "Kayber");
                        about_meta_line_left(ui, &pal, self.tr("Estilo visual", "Visual style", "Estilo visual"), style::STYLE_NAME);
                    });
                }
            });

        ui.add_space(style::SP_SM);
        let feature_items = [
            (
                Icon::Download,
                self.tr("Instalar e atualizar", "Install & update", "Instalar y actualizar"),
                self.tr(
                    "Consulte as versões publicadas pelas fontes de cada projeto e use o RunnerAuto para baixar, instalar ou atualizar os pacotes disponíveis.",
                    "Check the versions published by each project's sources and use RunnerAuto to download, install, or update available packages.",
                    "Consulta las versiones publicadas por las fuentes de cada proyecto y usa RunnerAuto para descargar, instalar o actualizar los paquetes disponibles.",
                ),
            ),
            (
                Icon::Database,
                self.tr("Saves e backups", "Saves & backups", "Partidas y copias de seguridad"),
                self.tr(
                    "Importe, exporte e faça cópias de segurança dos saves dos projetos instalados. Também é possível limpar caches e ajustar presets e configurações compatíveis com cada projeto.",
                    "Import, export, and back up saves from installed projects. You can also clear caches and adjust presets and settings supported by each project.",
                    "Importa, exporta y crea copias de seguridad de las partidas de los proyectos instalados. También puedes limpiar cachés y ajustar presets y configuraciones compatibles con cada proyecto.",
                ),
            ),
            (
                Icon::Hardware,
                self.tr("Leve e eficiente", "Light & efficient", "Ligero y eficiente"),
                self.tr(
                    "Quando um jogo está ativo ou o RunnerAuto está na bandeja, o aplicativo solicita ao Windows um modo de execução mais econômico para o próprio RunnerAuto. O efeito depende do suporte e das configurações do sistema.",
                    "When a game is active or RunnerAuto is in the system tray, the app asks Windows to use a more power-efficient mode for RunnerAuto itself. The effect depends on system support and settings.",
                    "Cuando hay un juego activo o RunnerAuto está en la bandeja del sistema, la aplicación solicita a Windows un modo de ejecución más eficiente para el propio RunnerAuto. El efecto depende del soporte y la configuración del sistema.",
                ),
            ),
            (
                Icon::Check,
                self.tr("Privacidade por design", "Private by design", "Privacidad desde el diseño"),
                self.tr(
                    "O RunnerAuto não implementa coleta própria de métricas de uso. Ele se conecta às fontes configuradas para consultar versões e baixar arquivos solicitados; cada serviço pode registrar essas solicitações conforme sua própria política de privacidade.",
                    "RunnerAuto does not implement its own usage analytics. It connects to configured sources to check versions and download requested files; each service may log those requests under its own privacy policy.",
                    "RunnerAuto no implementa recopilación propia de métricas de uso. Se conecta a las fuentes configuradas para consultar versiones y descargar archivos solicitados; cada servicio puede registrar esas solicitudes según su propia política de privacidad.",
                ),
            ),
        ];
        // Com o texto ao lado do ícone, no máximo 2 colunas mantêm linhas legíveis.
        let feature_columns = if page_width >= 720.0 { 2 } else { 1 };
        // Altura única: o maior conteúdo entre todos os cards define a altura de cada um.
        let feature_col_width = (page_width - style::SP_MD * (feature_columns as f32 - 1.0)) / feature_columns as f32;
        let feature_text_width = feature_col_width
            - 2.0 * (ABOUT_FEATURE_MARGIN + style::STROKE_HAIRLINE)
            - ABOUT_FEATURE_TILE
            - ABOUT_FEATURE_GAP_TILE;
        let feature_content_height = feature_items
            .iter()
            .map(|(_, title, description)| {
                let text_height = about_text_height(ui, title, style::sans_medium(15.0), feature_text_width)
                    + ABOUT_FEATURE_GAP_TITLE
                    + about_text_height(ui, description, style::sans(12.5), feature_text_width);
                text_height.max(ABOUT_FEATURE_TILE)
            })
            .fold(0.0_f32, f32::max);
        for chunk in feature_items.chunks(feature_columns) {
            ui.columns(feature_columns, |columns| {
                for (index, (icon, title, description)) in chunk.iter().enumerate() {
                    about_feature_card(&mut columns[index], &pal, *icon, title, description, feature_content_height);
                }
            });
            ui.add_space(style::SP_SM);
        }

        ui.add_space(style::SP_SM);
        style::card_frame(&pal)
            .inner_margin(Margin::same(26.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(style::caps(&pal, self.tr("Fontes dos projetos", "Project sources", "Fuentes de los proyectos")));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(self.tr(
                            "{count} fontes de projetos · versões consultadas sob demanda",
                            "{count} project sources · versions checked on demand",
                            "{count} fuentes de proyectos · versiones consultadas bajo demanda",
                        ).replace("{count}", &HomeProjectCard::ALL.len().to_string())).font(style::sans(12.0)).color(pal.text_secondary));
                    });
                });
                ui.add_space(style::SP_MD);
                let columns: usize = if ui.available_width() >= 820.0 { 4 } else if ui.available_width() >= 440.0 { 2 } else { 1 };
                let gap = style::SP_SM;
                let chip_width = ((ui.available_width() - gap * (columns.saturating_sub(1) as f32)) / columns as f32).max(130.0);
                for chunk in HomeProjectCard::ALL.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for card in chunk {
                            if about_repository_chip(ui, &pal, *card, chip_width) {
                                open_target = Some(card.repository_url());
                            }
                        }
                    });
                    ui.add_space(style::SP_SM);
                }
            });

        ui.add_space(style::SP_SM);
        let legal_items = [
            (
                Icon::About,
                self.tr("Créditos e forks", "Credit & forks", "Créditos y forks"),
                self.tr(
                    "Ao redistribuir cópias ou partes substanciais do código do RunnerAuto, preserve o aviso de direitos autorais e o texto da licença MIT. Em forks, recomendamos identificar as modificações realizadas.",
                    "When redistributing copies or substantial portions of RunnerAuto's code, preserve the copyright notice and MIT license text. For forks, we recommend identifying the changes made.",
                    "Al redistribuir copias o partes sustanciales del código de RunnerAuto, conserva el aviso de derechos de autor y el texto de la licencia MIT. En los forks, recomendamos identificar las modificaciones realizadas.",
                ),
            ),
            (
                Icon::Install,
                self.tr("Sem arquivos originais de jogos", "No original game files included", "Sin archivos originales de juegos"),
                self.tr(
                    "O pacote do RunnerAuto não contém arquivos originais de jogos. Na instalação, o aplicativo baixa o pacote de projeto publicado pela fonte indicada para aquele projeto. O conteúdo e as licenças desse pacote são definidos por seus responsáveis.",
                    "The RunnerAuto package does not contain original game files. During installation, the app downloads the project package published by the source listed for that project. The package's contents and licenses are determined by its maintainers.",
                    "El paquete de RunnerAuto no contiene archivos originales de juegos. Durante la instalación, la aplicación descarga el paquete del proyecto publicado por la fuente indicada para ese proyecto. El contenido y las licencias del paquete los determinan sus responsables.",
                ),
            ),
            (
                Icon::Help,
                self.tr("Disponibilidade e remoção legal", "Availability & legal removal", "Disponibilidad y retirada legal"),
                self.tr(
                    "A disponibilidade depende da fonte de cada projeto. Se ela remover um release ou restringir o acesso, novas instalações e atualizações podem ficar indisponíveis. Isso não exclui automaticamente os arquivos que já foram baixados para o computador.",
                    "Availability depends on each project's source. If it removes a release or restricts access, new installations and updates may become unavailable. This does not automatically delete files already downloaded to the computer.",
                    "La disponibilidad depende de la fuente de cada proyecto. Si elimina un release o restringe el acceso, las nuevas instalaciones y actualizaciones pueden dejar de estar disponibles. Esto no elimina automáticamente los archivos ya descargados en el equipo.",
                ),
            ),
            (
                Icon::Check,
                self.tr("Licença MIT", "MIT License", "Licencia MIT"),
                self.tr(
                    "A licença MIT cobre o código original deste aplicativo. Ela não substitui as licenças dos projetos, motores, jogos, bibliotecas ou outros materiais de terceiros. Consulte os avisos de licença de cada componente.",
                    "The MIT License covers this app's original code. It does not replace the licenses for third-party projects, engines, games, libraries, or other materials. Check the license notices for each component.",
                    "La licencia MIT cubre el código original de esta aplicación. No sustituye las licencias de proyectos, motores, juegos, bibliotecas ni otros materiales de terceros. Consulta los avisos de licencia de cada componente.",
                ),
            ),
        ];
        // Colunas responsivas: os cards nunca passam da largura da página (sem barra horizontal).
        let legal_gap = style::SP_SM;
        let legal_columns: usize = if page_width >= 1040.0 { 4 } else if page_width >= 560.0 { 2 } else { 1 };
        let legal_card_width = ((page_width - legal_gap * (legal_columns as f32 - 1.0)) / legal_columns as f32 - 1.0).floor();
        let legal_text_width = legal_card_width
            - 2.0 * (ABOUT_LEGAL_MARGIN + style::STROKE_HAIRLINE)
            - ABOUT_LEGAL_TILE
            - style::SP_SM;
        let legal_content_height = legal_items
            .iter()
            .map(|(_, title, description)| {
                (about_text_height(ui, title, style::sans_medium(13.0), legal_text_width)
                    + ABOUT_LEGAL_GAP_TITLE
                    + about_text_height(ui, description, style::sans(11.5), legal_text_width))
                    .max(ABOUT_LEGAL_TILE)
            })
            .fold(0.0_f32, f32::max);
        for chunk in legal_items.chunks(legal_columns) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = legal_gap;
                for (icon, title, description) in chunk.iter().copied() {
                    ui.scope(|ui| {
                        ui.set_min_width(legal_card_width);
                        ui.set_max_width(legal_card_width);
                        about_legal_card(ui, &pal, icon, title, description, legal_card_width, legal_text_width, legal_content_height);
                    });
                }
            });
            ui.add_space(legal_gap);
        }

        ui.add_space(style::SP_MD);
        style::card_frame(&pal)
            .inner_margin(Margin::symmetric(style::SP_MD, style::SP_SM))
            .show(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(self.tr(
                    "Aviso Legal e Isenção de Responsabilidade",
                    "Legal Notice and Disclaimer",
                    "Aviso legal y exención de responsabilidad",
                )).font(style::mono(10.5)).color(pal.text_secondary))
                    .id_salt("runnerauto_about_legal_notice")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.add_space(style::SP_SM);
                        let notice = match self.locale {
                            UiLocale::PtBr => ABOUT_LEGAL_NOTICE_PT,
                            UiLocale::En => ABOUT_LEGAL_NOTICE_EN,
                            UiLocale::Es => ABOUT_LEGAL_NOTICE_ES,
                        };
                        ui.add(egui::Label::new(
                            RichText::new(notice)
                                .font(style::sans(10.0))
                                .color(pal.text_secondary),
                        ).wrap());
                    });
            });

        if let Some(url) = open_target {
            self.open_project_link(url);
        }
    }

    fn draw_reset_card(&mut self, ui: &mut egui::Ui, kind: ResetKind) {
        let pal = self.pal;
        let (title, desc, button) = match kind {
            ResetKind::App => (
                self.tr("RESETAR CONFIGURAÇÕES DO APP", "RESET APP SETTINGS", "RESTABLECER AJUSTES DE LA APP"),
                self.tr(
                    "Volta as preferências ao padrão de fábrica, reinicia o app e pede a pasta do jogo novamente. Projetos instalados são mantidos.",
                    "Restores preferences to factory defaults, restarts the app and asks for the game folder again. Installed projects are kept.",
                    "Restaura las preferencias de fábrica, reinicia la app y pide de nuevo la carpeta del juego. Los proyectos instalados se conservan.",
                ),
                self.tr("Resetar", "Reset", "Restablecer"),
            ),
            ResetKind::Projects => (
                self.tr("PREDEFINIÇÕES DOS PROJETOS", "PROJECT PRESETS", "VALORES DE LOS PROYECTOS"),
                self.tr(
                    "Volta os presets de cada projeto instalado ao padrão do app, sem reinstalar. Os arquivos atuais vão para o backup. Saves não são tocados.",
                    "Returns each installed project's presets to the app default without reinstalling. Current files are backed up. Saves are not touched.",
                    "Devuelve los ajustes de cada proyecto instalado al valor predeterminado de la app sin reinstalar. Se guarda una copia. Los saves no se tocan.",
                ),
                self.tr("Restaurar", "Restore", "Restaurar"),
            ),
        };
        style::row_card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 240.0).max(220.0));
                    ui.label(RichText::new(title).font(style::mono(11.0)).color(pal.text_primary));
                    ui.add(egui::Label::new(RichText::new(desc).font(style::sans(12.0)).color(pal.text_secondary)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.confirm_reset == Some(kind) {
                        if style::button(ui, &pal, self.tr("Confirmar", "Confirm", "Confirmar"), BtnKind::Danger, Icon::None, true).clicked() {
                            self.confirm_reset = None;
                            self.run_reset(kind, ui.ctx());
                        }
                        if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Ghost, Icon::None, true).clicked() {
                            self.confirm_reset = None;
                        }
                    } else if style::button(ui, &pal, button, BtnKind::Secondary, Icon::None, !self.working).clicked() {
                        self.confirm_reset = Some(kind);
                    }
                });
            });
        });
    }

    fn run_reset(&mut self, kind: ResetKind, ctx: &egui::Context) {
        if self.working || self.game_workload_active() || self.game_launch_pending {
            self.status = self.tr(
                "Feche o jogo e aguarde as operações terminarem antes de restaurar.",
                "Close the game and wait for operations to finish before restoring.",
                "Cierre el juego y espere a que terminen las operaciones antes de restaurar.",
            ).to_string();
            return;
        }
        match kind {
            ResetKind::App => self.reset_app(ctx),
            ResetKind::Projects => self.reset_project_presets(ctx),
        }
    }

    /// Saves the factory configuration and restarts, so no in-memory state survives.
    fn reset_app(&mut self, ctx: &egui::Context) {
        let next = factory_config(&self.config);
        if let Err(error) = save_config_checked(&next) {
            self.error_dialog = Some(format!("RA-RESET-002\n{}\n{error:#}", self.tr_source("Could not save settings.")));
            return;
        }
        self.config = next;
        self.edge_dock.suspend();
        self.stop_tray();
        let restarted = std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg(RELAUNCH_ARG).spawn());
        match restarted {
            Ok(_) => {
                self.exit_from_tray = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // Without a new process, still force the wizard in this one.
            Err(error) => {
                eprintln!("RunnerAuto: relaunch failed: {error}");
                self.pal = Palette::for_mode(self.config.theme);
                style::apply_theme(ctx, &self.pal);
                self.locale = self.config.language.resolve();
                self.aurora_background.clear_custom_image();
                self.setup_wizard = Some(setup_wizard::Wizard::new());
            }
        }
    }

    fn draw_install_overlay(&self, ctx: &egui::Context) {
        let complete=matches!(self.operation,Operation::Restore|Operation::Repair) && self.restored_at.is_some_and(|t|t.elapsed()<Duration::from_millis(900));
        if !self.installing && !self.rollback_in_progress && self.removing_id.is_none() && !complete{return;}
        let local=!self.installing;

        let pal = self.pal;
        let screen = ctx.screen_rect();
        let time = ctx.input(|i| i.time);
        // Com movimento reduzido o spinner fica parado e sem pontos; o progresso continua.
        let phase = if self.config.reduce_motion { 0 } else { (time * 10.0).floor() as usize % 12 };
        let dots = if self.config.reduce_motion { String::new() } else { "…".repeat((time * 2.5).floor() as usize % 3) };
        let text = |key| i18n::installation_text(self.locale, key);

        let progress_label = if local || self.operation==Operation::Repair {self.operation_target.clone()}else{install_display(self.locale, self.progress
            .map(|value| text("Download progress: {percent}%").replace("{percent}", &format!("{:.0}", value * 100.0)))
            .unwrap_or_else(|| text("STEP IN PROGRESS").to_owned()))};

        egui::Area::new(egui::Id::new("install_processing_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                let (full_rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    full_rect,
                    egui::Rounding::ZERO,
                    egui::Color32::from_black_alpha(if pal.dark { 224 } else { 176 }),
                );

                // O painel é clampado à tela: em janelas do multitarefas (1/3, 1/4) ele não sai da
                // viewport nem mantém altura fixa que cortaria a barra de progresso.
                let panel_w = (screen.width() - 32.0).clamp(280.0, 560.0);
                let panel_h = (screen.height() - 32.0).clamp(220.0, 470.0);
                let panel = egui::Rect::from_center_size(full_rect.center(), egui::vec2(panel_w, panel_h));
                ui.painter().rect_filled(panel, egui::Rounding::same(14.0), pal.surface);
                ui.painter().rect_stroke(
                    panel,
                    egui::Rounding::same(14.0),
                    egui::Stroke::new(1.0_f32, pal.border_visible),
                );

                let inner = if panel_w < 420.0 { egui::vec2(16.0, 14.0) } else { egui::vec2(30.0, 24.0) };
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel.shrink2(inner)), |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("install_overlay_steps").max_height((panel_h - 2.0 * inner.y).max(100.0)).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(style::caps(&pal, &self.operation.processing(self.locale).to_owned()));
                        ui.add_space(16.0);

                        let (spinner_rect, _) = ui.allocate_exact_size(
                            egui::vec2(44.0, 44.0),
                            egui::Sense::hover(),
                        );
                        let center = spinner_rect.center();
                        if complete {
                            let reveal=if self.config.reduce_motion{1.0}else{self.restored_at.map_or(1.,|t|(t.elapsed().as_secs_f32()/0.24).clamp(0.,1.))};
                            ui.painter().circle_stroke(center,17.,Stroke::new(2_f32,pal.success));
                            let a=center+egui::vec2(-9.,0.);
                            let b=center+egui::vec2(-2.,7.);
                            let c=center+egui::vec2(10.,-7.);
                            let stroke=Stroke::new(2.5_f32,pal.success);
                            ui.painter().line_segment([a,a+(b-a)*(reveal*2.).min(1.)],stroke);
                            if reveal>0.5{ui.painter().line_segment([b,b+(c-b)*(reveal*2.-1.)],stroke);}
                        }else{for index in 0..12 {
                            let angle = (index as f32 / 12.0) * std::f32::consts::TAU;
                            let direction = egui::Vec2::new(angle.cos(), angle.sin());
                            let inner = center + direction * 11.0;
                            let outer = center + direction * 18.0;
                            let distance = (index + 12 - phase) % 12;
                            let opacity = 1.0 - (distance as f32 / 14.0);
                            ui.painter().line_segment(
                                [inner, outer],
                                egui::Stroke::new(
                                    2.5_f32,
                                    pal.text_display.gamma_multiply(opacity.clamp(0.16, 1.0)),
                                ),
                            );
                        }}
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(if complete{self.operation.finished(self.locale).to_owned()}else{install_display(self.locale, format!("{}{}", self.operation.ongoing(self.locale), dots))})
                                .font(style::sans_medium(24.0))
                                .color(pal.text_display),
                        );
                        #[cfg(target_os="linux")]
                        if let Some((start, name)) = &self.pengvin_activity {
                            let secs = start.elapsed().as_secs();
                            let info = if name.is_empty() { String::new() } else { format!(" · Cargo · {name}") };
                            ui.label(RichText::new(format!("{:02}:{:02}{info}",secs/60,secs%60)).font(style::mono(11.)).color(pal.text_display));
                        }
                        if !complete && !self.install_steps.is_empty(){
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(self.install_steps.iter().rev().find(|(_, done)| !*done).map(|(label, _)| self.operation.stage(self.locale,label,true)).unwrap_or_else(|| self.operation.processing(self.locale).to_owned()))
                                .font(style::mono(10.5))
                                .color(pal.text_secondary),
                        );
                        }
                        ui.add_space(18.0);
                        let bar_width = ui.available_width().min(360.0);
                        style::segment_bar(
                            ui,
                            &pal,
                            if complete {Some(1.)}else if local&&self.config.reduce_motion{Some(0.)}else if local{None}else{self.progress},
                            bar_width,
                            8.0,
                            pal.text_display,
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(progress_label)
                                .font(style::mono(10.0))
                                .extra_letter_spacing(0.8)
                                .color(pal.text_disabled),
                        );
                        if !self.install_steps.is_empty() {
                            ui.add_space(12.0);
                            ui.separator();
                            egui::ScrollArea::vertical().id_salt("install_real_steps").max_height(150.0)
                                .stick_to_bottom(true).show(ui, |ui| {
                                for (label, done) in &self.install_steps {
                                    ui.horizontal_wrapped(|ui| {
                                        if *done {
                                            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                                            let center = icon_rect.center();
                                            ui.painter().circle_stroke(center, 7.5, egui::Stroke::new(1.3_f32, pal.success));
                                            let stroke = egui::Stroke::new(1.7_f32, pal.success);
                                            ui.painter().line_segment([center + egui::vec2(-3.5, 0.0), center + egui::vec2(-0.6, 2.8)], stroke);
                                            ui.painter().line_segment([center + egui::vec2(-0.6, 2.8), center + egui::vec2(4.1, -3.0)], stroke);
                                        } else if self.config.reduce_motion {
                                            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                                            ui.painter().circle_stroke(rect.center(), 7.5, egui::Stroke::new(1.3_f32, pal.text_secondary));
                                        } else {
                                            ui.spinner();
                                        }
                                        ui.label(RichText::new(self.operation.stage(self.locale, label, false)).font(style::sans(12.0)).color(if *done { pal.success } else { pal.text_primary }));
                                    });
                                }
                            });
                        }
                    });
                    });
                });
            });
        ctx.request_repaint_after(Duration::from_millis(if complete{16}else{80}));
    }

    /// Painel de diagnóstico: mostra a largura medida da viewport e a grade escolhida na página inicial.
    /// Serve para auditar o comportamento no multitarefas do Windows (1/2, 1/3, 1/4) sem abrir prints.
    fn draw_layout_debug(&self, ctx: &egui::Context) {
        if !self.layout_debug {
            return;
        }
        let pal = self.pal;
        let screen = ctx.screen_rect();
        let m = self.layout_metrics;
        egui::Area::new(egui::Id::new("layout_debug"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min + egui::vec2(style::SP_MD, style::SP_MD))
            .show(ctx, |ui| {
                egui::Frame {
                    fill: pal.surface,
                    stroke: Stroke::new(1.0_f32, pal.border_visible),
                    rounding: Rounding::same(10.0),
                    inner_margin: Margin::same(style::SP_MD),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.label(style::caps(&pal, self.tr("Diagnóstico de layout", "Layout diagnostics", "Diagnóstico de diseño")));
                    ui.add_space(style::SP_XS);
                    ui.label(RichText::new(format!("viewport {:.0} · conteúdo {:.0}", screen.width(), m.content_width))
                        .font(style::mono(11.0)).color(pal.text_primary));
                    ui.label(RichText::new(format!("colunas {} · {:.0} px · gap {:.0}", m.columns, m.column_width, m.gap))
                        .font(style::mono(11.0)).color(pal.text_primary));
                    ui.label(RichText::new(format!("dpi {:.2}", ctx.pixels_per_point()))
                        .font(style::mono(11.0)).color(pal.text_secondary));
                    ui.add_space(style::SP_XS);
                    ui.label(style::body(&pal, self.tr("Ctrl+D alterna este painel.", "Ctrl+D toggles this panel.", "Ctrl+D cambia este panel.")));
                });
            });
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        let pal = self.pal;

        // Assistente de destino: pré-checagem do espaço e das permissões antes de instalar.
        if let Some(mut dialog) = self.install_location_dialog.clone() {
            let mut confirm = false;
            let mut cancel = false;
            let mut choose_custom = false;
            let closed = style::modal(ctx, &pal, "install_location_modal", dialog.operation.destination(self.locale), 620.0, |ui| {
                ui.label(RichText::new(&dialog.title).font(style::sans_medium(22.0)).color(pal.text_display));
                if dialog.title=="PengVIn" {
                    ui.label(style::body(&pal,self.tr(
                        "Instala o Radicle se necessário, verifica a assinatura e compila o PengVIn em Ports/Linux. O instalador do projeto pode criar um Distrobox e instalar dependências nele. A primeira autenticação abre o terminal. O espaço varia conforme a compilação.",
                        "Installs Radicle if needed, verifies the signature and builds PengVIn in Ports/Linux. The project installer may create a Distrobox and install dependencies inside it. Initial authentication opens a terminal. Disk use varies by build.",
                        "Instala Radicle si es necesario, verifica la firma y compila PengVIn en Ports/Linux. El instalador puede crear un Distrobox e instalar dependencias dentro. La primera autenticación abre la terminal. El espacio varía según la compilación.")));
                } else {
                ui.label(RichText::new(self.tr("Versão {version} · Pacote {package}", "{version} · Package {package}", "Versión {version} · Paquete {package}").replace("{version}", &dialog.version).replace("{package}", &format_bytes(dialog.package_size))).font(style::mono(11.0)).color(pal.text_secondary));
                ui.add_space(style::SP_MD);
                ui.label(style::body(&pal, self.tr("Estimativa conservadora: download + extração. O destino precisa ter espaço e permissão de escrita.", "Estimated conservatively: download + extraction. The destination needs enough free space and write permission.", "Estimación conservadora: descarga + extracción. El destino necesita espacio libre y permisos de escritura suficientes.")));
                }
                style::stat_row(ui, &pal, self.tr("Necessário (estimado)", "Required (estimated)", "Necesario (estimado)"), &format_bytes(dialog.required_bytes), pal.text_primary);
                ui.add_space(style::SP_MD);
                ui.label(style::caps(&pal, self.tr("Discos encontrados", "Detected drives", "Unidades detectadas")));
                let recommended_root = dialog.drives.iter().find(|d| d.writable && d.free >= dialog.required_bytes)
                    .map(|d| d.install_root.clone());
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for drive in &dialog.drives {
                        let enough = drive.free >= dialog.required_bytes;
                        let valid = enough && drive.writable;
                        let selected = drive.install_root == dialog.selected_root;
                        ui.horizontal(|ui| {
                            let title = format!("{}  ·  {}", drive.label, drive.install_root.display());
                            if ui.selectable_label(selected, RichText::new(title).font(style::mono(11.0)).color(if valid { pal.text_primary } else { pal.warning })).clicked() {
                                dialog.selected_root = drive.install_root.clone();
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let status = if !drive.writable { self.tr("SEM ESCRITA", "READ-ONLY", "SOLO LECTURA") }
                                    else if !enough { self.tr("ESPAÇO INSUFICIENTE", "INSUFFICIENT SPACE", "ESPACIO INSUFICIENTE") }
                                    else if recommended_root.as_ref() == Some(&drive.install_root) { self.tr("RECOMENDADO", "RECOMMENDED", "RECOMENDADO") }
                                    else { self.tr("DISPONÍVEL", "AVAILABLE", "DISPONIBLE") };
                                ui.label(RichText::new(self.tr("{status} · {free} LIVRES", "{status} · {free} FREE", "{status} · {free} LIBRES").replace("{status}", status).replace("{free}", &format_bytes(drive.free))).font(style::mono(10.0)).color(if recommended_root.as_ref() == Some(&drive.install_root) { pal.success } else if valid { pal.text_secondary } else { pal.warning }));
                            });
                        });
                        ui.label(RichText::new(format!("{}  /  {}  ·  {}", format_bytes(drive.total), drive.media, drive.install_root.display())).font(style::mono(10.0)).color(pal.text_disabled));
                        ui.add_space(style::SP_XS);
                    }
                });
                ui.add_space(style::SP_SM);
                if style::button(ui, &pal, self.tr("Escolher pasta personalizada", "Choose custom folder", "Elegir carpeta personalizada"), BtnKind::Ghost, Icon::None, true).clicked() { choose_custom = true; }
                if !dialog.custom_error.is_empty() {
                    ui.label(RichText::new(&dialog.custom_error).font(style::sans(12.0)).color(pal.warning));
                }
                if let Some(selected) = dialog.drives.iter().find(|d| d.install_root == dialog.selected_root) {
                    let valid = selected.writable && selected.free >= dialog.required_bytes;
                    let recommendation = if valid && recommended_root.as_ref() == Some(&selected.install_root) {
                        self.tr("Recomendado: {path} por ter {free} livres e ser {media}.", "Recommended: {path}, with {free} free and {media}.", "Recomendado: {path}, con {free} libres y {media}.")
                            .replace("{path}", &selected.install_root.display().to_string())
                            .replace("{free}", &format_bytes(selected.free))
                            .replace("{media}", &selected.media)
                    } else if valid {
                        self.tr("Destino selecionado: {path} com {free} livres; tipo de disco: {media}.", "Selected destination: {path}, with {free} free; drive type: {media}.", "Destino seleccionado: {path}, con {free} libres; tipo de unidad: {media}.")
                            .replace("{path}", &selected.install_root.display().to_string())
                            .replace("{free}", &format_bytes(selected.free))
                            .replace("{media}", &selected.media)
                    } else {
                        self.tr("O destino selecionado não passou na pré-checagem de espaço/permissão.", "The selected destination failed the space/permission pre-check.", "El destino seleccionado no superó la comprobación previa de espacio/permisos.").to_string()
                    };
                    ui.label(RichText::new(recommendation).font(style::sans(12.0)).color(if valid { pal.success } else { pal.warning }));
                }
                ui.add_space(style::SP_MD);
                ui.horizontal(|ui| {
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { cancel = true; }
                    let valid = dialog.drives.iter().find(|d| d.install_root == dialog.selected_root)
                        .map(|d| d.writable && d.free >= dialog.required_bytes).unwrap_or(false);
                    if style::button(ui, &pal, dialog.operation.verb(self.locale), BtnKind::Success, Icon::Download, valid && !self.installing).clicked() { confirm = true; }
                });
            });
            if choose_custom {
                if let Some(path) = rfd::FileDialog::new().set_title(self.tr("Escolha a pasta raiz do RunnerAuto", "Choose the RunnerAuto root folder", "Elija la carpeta raíz de RunnerAuto")).set_directory(&dialog.selected_root).pick_folder() {
                    dialog.selected_root = path;
                    if let Some((free, total)) = ops::disk_space(&dialog.selected_root) {
                        dialog.drives.push(ops::DriveCandidate { label: i18n::installation_text(self.locale, "drive.custom").into(), install_root: dialog.selected_root.clone(), free, total, writable: true, media: self.tr("Tipo não identificado", "Unknown type", "Tipo no identificado").into() });
                    } else {
                        dialog.custom_error = self.tr("Não foi possível consultar o disco selecionado.", "Could not inspect the selected drive.", "No se pudo consultar la unidad seleccionada.").into();
                    }
                }
            }
            if cancel || closed {
                self.status=dialog.operation.cancelled(self.locale).into();
                self.install_location_dialog = None;
                self.retry_action = None;
            } else if confirm {
                self.confirm_install_location(dialog);
            } else {
                self.install_location_dialog = Some(dialog);
            }
        }

        // Fluxo legado de seleção Series S/X, mantido para compatibilidade com instalações antigas.
        if let Some(dialog) = self.play_dialog.as_ref() {
            let id = dialog.id.clone();
            let launchers = dialog.launchers.clone();
            let record = self.index_of(&id).map(|i| self.config.installations[i].clone());
            let last = self.config.last_mode;
            let mut chosen: Option<XboxMode> = None;
            let closed = style::modal(ctx, &pal, "play_modal", self.tr("Iniciar jogo", "Start game", "Iniciar juego"), 560.0, |ui| {
                ui.label(RichText::new(self.tr("Escolha o modo", "Choose a mode", "Elija el modo")).font(style::sans_medium(24.0)).color(pal.text_display));
                if let Some(record) = &record {
                    ui.label(RichText::new(format!("{}  /  {}  /  {}", record.project.label(), record.version, record.id).to_uppercase()).font(style::mono(11.0)).color(pal.text_secondary));
                }
                ui.add_space(style::SP_LG);
                let card_w = (ui.available_width() - 12.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (mode, path) in &launchers {
                        let subtitle = if path.is_some() {
                            match mode {
                                XboxMode::SeriesS => self.tr("Detalhe menor e texturas um nível abaixo. Para placas com 8 a 10 GB de VRAM.", "Lower detail and textures one level down. For GPUs with 8 to 10 GB of VRAM.", "Menor detalle y texturas un nivel por debajo. Para GPU con 8 a 10 GB de VRAM.").to_string(),
                                XboxMode::SeriesX => self.tr("Imagem completa. Para placas com 12 GB de VRAM ou mais.", "Full image quality. For GPUs with 12 GB of VRAM or more.", "Imagen completa. Para GPU con 12 GB de VRAM o más.").to_string(),
                            }
                        } else {
                            format!("{}: {}.bat", self.tr("Launcher não encontrado nesta instalação.", "The launcher file was not found in this installation.", "No se encontró el launcher en esta instalación."), mode.stem())
                        };
                        if style::choice_card(ui, &pal, card_w, 132.0, mode.label(), &subtitle, last == Some(*mode), path.is_some()).clicked() {
                            chosen = Some(*mode);
                        }
                    }
                });
                ui.add_space(style::SP_MD);
                ui.label(style::body(&pal, self.tr("O botão STOP encerra o jogo e o launcher.", "The STOP button closes the game and the launcher.", "El botón STOP cierra el juego y el launcher.")));
            });
            if let Some(mode) = chosen {
                self.play_dialog = None;
                self.start_game_mode(&id, mode);
            } else if closed {
                self.play_dialog = None;
            }
        }

        // Limpeza de cache.
        if self.cache_dialog.is_some() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let (title, scan, mut selected) = {
                let d = self.cache_dialog.as_ref().unwrap();
                (d.title.clone(), d.scan.clone(), d.selected.clone())
            };
            let mut act = Act::None;
            let closed = style::modal(ctx, &pal, "cache_modal", "Cache", 560.0, |ui| {
                ui.label(RichText::new(self.tr("Revisar os arquivos de cache?", "Review cache files?", "¿Revisar los archivos de caché?")).font(style::sans_medium(24.0)).color(pal.text_display));
                ui.label(RichText::new(title.to_uppercase()).font(style::mono(11.0)).color(pal.text_secondary));
                ui.add_space(style::SP_LG);
                match &scan {
                    None => {
                        ui.label(RichText::new(self.tr("[LOADING] CALCULANDO TAMANHOS", "[LOADING] CALCULATING SIZES", "[CARGANDO] CALCULANDO TAMAÑOS")).font(style::mono(11.0)).extra_letter_spacing(0.9).color(pal.text_secondary));
                        ui.add_space(style::SP_SM);
                        let width = ui.available_width();
                        style::segment_bar(ui, &pal, None, width, 8.0, pal.text_display);
                    }
                    Some(items) => {
                        let mut total = 0u64;
                        for (i, item) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(ui.available_width() - 64.0);
                                    ui.label(RichText::new(&item.label).font(style::sans(14.0)).color(if item.exists { pal.text_primary } else { pal.text_disabled }));
                                    let scope = if item.system { self.tr("SISTEMA", "SYSTEM", "SISTEMA") } else { self.tr("PROJETO", "PROJECT", "PROYECTO") };
                                    let detail = if !item.exists { format!("{} · {}", scope, self.tr("NÃO EXISTE", "DOES NOT EXIST", "NO EXISTE")) } else if item.bytes == 0 { format!("{} · {}", scope, self.tr("VAZIA", "EMPTY", "VACÍA")) } else { format!("{} · {}", scope, format_bytes(item.bytes).to_uppercase()) };
                                    ui.label(RichText::new(detail).font(style::mono(11.0)).color(pal.text_secondary));
                                    ui.label(RichText::new(display_path(&item.path)).font(style::mono(10.5)).color(pal.text_disabled));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if item.exists && item.bytes > 0 {
                                        if let Some(flag) = selected.get_mut(i) { style::toggle(ui, &pal, flag); }
                                    }
                                });
                            });
                            if selected.get(i).copied().unwrap_or(false) { total += item.bytes; }
                            if i + 1 < items.len() { ui.add_space(style::SP_XS); style::divider(ui, &pal); ui.add_space(style::SP_XS); }
                        }
                        ui.add_space(style::SP_MD);
                        if items.iter().all(|i| !i.exists || i.bytes == 0) {
                            ui.label(style::body(&pal, self.tr("Não há cache para limpar nesta instalação.", "There is no cache to clear in this installation.", "No hay caché para limpiar en esta instalación.")));
                        } else {
                            ui.label(RichText::new(self.tr("{size} serão liberados.", "{size} will be freed.", "Se liberarán {size}.").replace("{size}", &format_bytes(total))).font(style::sans(14.0)).color(pal.text_primary));
                            ui.label(RichText::new(self.tr("Os shaders são recompilados na próxima execução. A primeira partida pode levar de 10 a 30 minutos.", "Shaders are recompiled at the next launch. The first launch may take 10 to 30 minutes.", "Los shaders se vuelven a compilar en el próximo inicio. El primer inicio puede tardar de 10 a 30 minutos.")).font(style::sans(14.0)).color(pal.warning));
                        }
                    }
                }
                ui.add_space(style::SP_XL);
                let any = scan.as_ref().map(|items| items.iter().enumerate().any(|(i, it)| it.exists && it.bytes > 0 && selected.get(i).copied().unwrap_or(false))).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Limpar cache", "Clear cache", "Limpiar caché"), BtnKind::Danger, Icon::None, any && !self.working && !self.game_workload_active()).clicked() { act = Act::Confirm; }
                });
            });
            if let Some(dialog) = self.cache_dialog.as_mut() { dialog.selected = selected.clone(); }
            if closed || act == Act::Cancel {
                self.cache_dialog = None;
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Manage cache")), ("project", &title)]));
            }
            if act == Act::Confirm {
                let paths: Vec<PathBuf> = scan.unwrap_or_default().into_iter().enumerate()
                    .filter(|(i, s)| s.exists && selected.get(*i).copied().unwrap_or(false))
                    .map(|(_, s)| s.path).collect();
                self.cache_dialog = None;
                self.start_clear_cache(paths);
            }
        }

        // Restaurar settings.ini.
        if self.reset_settings_dialog {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let closed = style::modal(ctx, &pal, "reset_settings_modal", self.tr("Restaurar padrões", "Restore defaults", "Restaurar valores predeterminados"), 460.0, |ui| {
                ui.label(RichText::new(self.tr("Restaurar o settings.ini?", "Restore settings.ini?", "¿Restaurar settings.ini?")).font(style::sans_medium(24.0)).color(pal.text_display));
                ui.add_space(style::SP_SM);
                ui.label(style::body(&pal, self.tr("Todas as opções conhecidas voltam para default, o padrão do jogo. Chaves que o RunnerAuto não conhece são mantidas. O conteúdo atual fica em settings.ini.bak.", "Known options will be reset to the game's default values. Keys RunnerAuto does not recognize are preserved. The current file is saved as settings.ini.bak.", "Todas las opciones conocidas volverán a los valores predeterminados del juego. Se conservarán las claves que RunnerAuto no reconozca. El archivo actual se guardará como settings.ini.bak.")));
                ui.add_space(style::SP_XL);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Restaurar", "Restore", "Restaurar"), BtnKind::Danger, Icon::None, true).clicked() { act = Act::Confirm; }
                });
            });
            if closed || act == Act::Cancel { self.reset_settings_dialog = false; }
            if act == Act::Confirm {
                self.reset_settings_dialog = false;
                self.apply_settings_reset(ctx);
            }
        }

        #[cfg(target_os="linux")]
        self.draw_pengvin_removal(ctx);
        if let Some(target) = self.uninstall_dialog.clone() {
            let info = match &target {
                LibraryTarget::LarpInstallation(id) => self.index_of(id).map(|index| {
                    let r = &self.config.installations[index];
                    (r.project.label(), r.clone(), false)
                }),
                LibraryTarget::ExternalEngine(path) => self.config.external_engine_installations.iter()
                    .find(|r| &r.path == path).map(|r| (r.project.label(),
                        external_engine_as_installation(r, &self.config.install_root), r.linked)),
            };
            if let Some((name, record, linked)) = info {
                let mut options = self.removal;
                let (mut cancel, mut confirm) = (false, false);
                let ready = !self.working && !self.game_workload_active()
                    && self.save_jobs.iter().all(|job| job.is_finished());
                let closed = style::modal(ctx, &pal, "uninstall_modal", Operation::removal(linked).destination(self.locale), 460.0, |ui| {
                    let title = (if linked{self.tr("Desvincular {project}?","Unlink {project}?","¿Desvincular {project}?")}else{self.tr("Desinstalar {project}?","Uninstall {project}?","¿Desinstalar {project}?")}).replace("{project}", name);
                    ui.label(RichText::new(title).font(style::sans_medium(24.0)).color(pal.text_display));
                    ui.label(RichText::new(format!("{}  /  {}  /  {}", record.version, record.platform.label(), record.gpu.label())).font(style::mono(11.0)).color(pal.text_secondary));
                    ui.label(RichText::new(&record.id).font(style::mono(11.0)).color(pal.text_secondary));
                    ui.label(style::body(&pal, &display_path(&record.path)));
                    ui.add_space(style::SP_MD);
                    if linked {
                        ui.label(style::body(&pal, self.tr("O RunnerAuto removerá apenas o vínculo salvo. Os arquivos originais, jogos, saves e configurações permanecerão intactos.", "RunnerAuto will only remove the saved link. Original files, games, saves, and settings will remain untouched.", "RunnerAuto solo eliminará el vínculo guardado. Los archivos originales, juegos, partidas guardadas y ajustes permanecerán intactos.")));
                    }
                    let toggle = |ui: &mut egui::Ui, label: &str, value: &mut bool| {
                        ui.horizontal(|ui| {
                            ui.label(style::caps(&pal, label));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { style::toggle(ui, &pal, value); });
                        });
                    };
                    if options.has_save {
                        toggle(ui, self.tr("Salvar cópia do save", "Save a copy of the save", "Guardar una copia de la partida"), &mut options.preserve);
                        if options.preserve {
                            ui.label(style::body(&pal, self.tr("O save será copiado para Backup/Save antes da remoção.", "The save will be copied to Backup/Save before removal.", "La partida se copiará en Backup/Save antes de la eliminación.")));
                        } else if !linked {
                            ui.label(RichText::new(self.tr("Os saves dentro desta pasta serão apagados sem uma nova cópia.", "Saves inside this folder will be deleted without a new backup.", "Las partidas de esta carpeta se eliminarán sin crear una nueva copia.")).font(style::mono(11.0)).color(pal.accent));
                        }
                    }
                    if !linked {
                        ui.label(style::body(&pal, self.tr("Os arquivos baixados desta versão e GPU serão removidos.", "Downloaded files for this version and GPU will be removed.", "Se eliminarán los archivos descargados de esta versión y GPU.")));
                        if options.sdk != sdk_cache::Availability::Absent {
                            ui.add_enabled_ui(options.sdk == sdk_cache::Availability::Removable, |ui| {
                                toggle(ui,self.tr("Remover SDK", "Remove SDK", "Eliminar SDK"), &mut options.remove_sdk);
                            });
                            let hint = if options.sdk == sdk_cache::Availability::Shared {
                                self.tr("O SDK compartilhado será mantido enquanto houver outras instalações.", "The shared SDK is kept while other installations exist.", "El SDK compartido se conserva mientras haya otras instalaciones.")
                            } else if options.remove_sdk {
                                self.tr("Ao reinstalar, será necessário baixar o SDK novamente.", "Reinstalling will require downloading the SDK again.", "Al reinstalar, tendrás que descargar el SDK de nuevo.")
                            } else {
                                self.tr("O SDK ficará em Cache/SDK para reutilização.", "The SDK will be kept in Cache/SDK for reuse.", "El SDK se guardará en Cache/SDK para reutilizarlo.")
                            };
                            ui.label(style::body(&pal, hint));
                        }
                        toggle(ui,self.tr("Apagar cache", "Delete cache", "Borrar caché"), &mut options.clear_cache);
                        ui.label(style::body(&pal, self.tr("Somente o cache do projeto. O cache do driver de vídeo será mantido.", "Only the project cache. The graphics driver cache will be kept.", "Solo la caché del proyecto. Se conservará la caché del controlador gráfico.")));
                    }
                    ui.add_space(style::SP_XL);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        cancel = style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked();
                        let action=Operation::removal(linked).verb(self.locale);
                        confirm = style::button(ui, &pal, action, BtnKind::Danger, Icon::Trash, ready).clicked();
                    });
                });
                self.removal = options;
                if closed || cancel {
                    self.status=Operation::removal(linked).cancelled(self.locale).into();
                    self.uninstall_dialog = None;
                } else if confirm && ready {
                    self.start_uninstall(target, record);
                }
            } else { self.uninstall_dialog = None; }
        }

        // Importação de preset é sempre confirmada depois da validação do formato e da identidade.
        if let Some(pending) = self.preset_import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let identity = &pending.document.port;
            let payload_count = pending.document.payload.get("advanced").unwrap_or(&pending.document.payload).get("settings")
                .and_then(|items| items.as_array().map(Vec::len).or_else(|| items.as_object().map(|map| map.len())));
            let closed = style::modal(ctx, &pal, "preset_import_modal", self.tr("Confirmar importação de preset", "Confirm preset import", "Confirmar importación del preset"), 560.0, |ui| {
                ui.label(RichText::new(self.tr("Aplicar preset de {project}?", "Apply preset for {project}?", "¿Aplicar el preset de {project}?").replace("{project}", &identity.name)).font(style::sans_medium(23.0)).color(pal.text_display));
                ui.add_space(style::SP_SM);
                ui.label(RichText::new(format!("ID: {}", identity.id)).font(style::mono(10.5)).color(pal.text_secondary));
                ui.label(RichText::new(self.tr("Versão {version}", "Release {version}", "Versión {version}").replace("{version}", &identity.release_version)).font(style::mono(10.5)).color(pal.text_secondary));
                ui.label(RichText::new(self.tr("Exportado em {date}", "Exported on {date}", "Exportado el {date}").replace("{date}", &pending.document.exported_at)).font(style::mono(10.0)).color(pal.text_disabled));
                if let Some(count) = payload_count {
                    ui.label(RichText::new(self.tr("Opções incluídas: {count}", "Options included: {count}", "Opciones incluidas: {count}").replace("{count}", &count.to_string())).font(style::mono(10.5)).color(pal.text_secondary));
                }
                ui.add_space(style::SP_SM);
                if let Some(console)=pending.document.payload.get("advanced").unwrap_or(&pending.document.payload).get("console").and_then(|v|v.as_str()) {
                    if matches!(console,"SeriesS"|"SeriesX") {
                        ui.label(style::body(&pal,if console=="SeriesS" {"Series S"} else {"Series X"}));
                    }
                }
                ui.label(style::caps(&pal, self.tr("ARQUIVO DE ORIGEM", "SOURCE FILE", "ARCHIVO DE ORIGEN")));
                ui.add(egui::Label::new(RichText::new(pending.source.display().to_string()).font(style::mono(10.0)).color(pal.text_primary)).wrap());
                ui.add_space(style::SP_MD);
                ui.label(style::body(&pal, self.tr("A identidade do projeto, o nome e a versão da release foram conferidos. Ao confirmar, as opções contidas no arquivo serão aplicadas somente a este projeto. Um backup das configurações atuais será preservado quando aplicável.", "The project identity, name, and release version were checked. After confirmation, the options in the file will be applied only to this project. A backup of the current settings will be kept when applicable.", "Se verificaron la identidad, el nombre y la versión de lanzamiento del proyecto. Al confirmar, las opciones del archivo se aplicarán solo a este proyecto. Se conservará una copia de seguridad de la configuración actual cuando corresponda.")));
                ui.add_space(style::SP_LG);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Aplicar preset", "Apply preset", "Aplicar preset"), BtnKind::Success, Icon::Check, true).clicked() { act = Act::Confirm; }
                });
            });
            if closed || act == Act::Cancel {
                self.preset_import_dialog = None;
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Import project preset")), ("project", &identity.name)]));
            } else if act == Act::Confirm {
                self.preset_import_dialog = None;
                match self.apply_preset_document(&pending.target, &pending.document) {
                    Ok(message) => {
                        performance_profiles::invalidate(ctx);
                        self.status = message.clone();
                        self.notifications.push(NotificationKind::Success, message);
                    }
                    Err(error) => {
                        self.error_dialog = Some(format!("RA-PRESET-IMPORT-002\n{}\n{error:#}", self.tr_source("The preset passed validation but could not be applied.")));
                    }
                }
            }
        }

        // Pacote com vários ports: nenhuma escrita ocorre antes da confirmação explícita.
        if let Some(pending) = self.port_bundle_import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let applicable = usize::from(pending.pengvin.is_some()) + pending.matched.iter().filter(|(entry, _)| entry.preset.is_some()).count();
            let launcher_owned = pending.matched.iter().filter(|(entry, _)| entry.preset.is_none()).count();
            let closed = style::modal(ctx, &pal, "port_bundle_import_modal", self.tr("Importar seleção de projetos", "Import project selection", "Importar selección de proyectos"), 620.0, |ui| {
                ui.label(RichText::new(self.tr("{count} projeto(s) no pacote", "{count} projects in package", "{count} proyectos en el paquete").replace("{count}", &pending.bundle.ports.len().to_string()))
                    .font(style::sans_medium(23.0)).color(pal.text_display));
                ui.add_space(style::SP_XS);
                let bundle_summary = format!("{} · {} · {}",
                    self.tr("{count} configuração(ões) pronta(s) para aplicar", "{count} configurations ready to apply", "{count} configuraciones listas para aplicar").replace("{count}", &applicable.to_string()),
                    self.tr("{count} mantida(s) como nativa(s) do projeto", "{count} kept as native project settings", "{count} conservadas como configuración nativa del proyecto").replace("{count}", &launcher_owned.to_string()),
                    self.tr("{count} sem correspondência", "{count} unmatched", "{count} sin correspondencia").replace("{count}", &pending.unmatched.len().to_string()));
                ui.label(RichText::new(bundle_summary).font(style::mono(10.5)).color(pal.text_secondary));
                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("PROJETOS IDENTIFICADOS", "IDENTIFIED PROJECTS", "PROYECTOS IDENTIFICADOS")));
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for entry in pending.matched.iter().map(|(e,_)|e).chain(pending.pengvin.iter()) {
                        let detail = if entry.preset.is_some() {
                            self.tr("Configuração RunnerAuto será aplicada após backup", "RunnerAuto settings will be applied after a backup", "La configuración de RunnerAuto se aplicará después de la copia de seguridad") 
                        } else {
                            self.tr("Configuração nativa do runtime preservada; nenhuma escrita será feita", "Native runtime settings preserved; no files will be written", "Se conservará la configuración nativa del runtime; no se escribirán archivos")
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✓").color(pal.success).font(style::mono(11.0)));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("{} · {} · {}", entry.name, entry.release_version, entry.gpu.label()))
                                    .font(style::sans_medium(11.5)).color(pal.text_primary));
                                ui.label(RichText::new(detail).font(style::sans(9.5)).color(pal.text_disabled));
                            });
                        });
                    }
                    for entry in &pending.unmatched {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("–").color(pal.warning).font(style::mono(11.0)));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("{} · {} · {}", entry.name, entry.release_version, entry.gpu.label()))
                                    .font(style::sans_medium(11.5)).color(pal.text_secondary));
                                ui.label(RichText::new(self.tr("Instalação com a mesma identidade, release e GPU não encontrada; item será ignorado.", "No installation with the same identity, release, and GPU was found; this item will be skipped.", "No se encontró una instalación con la misma identidad, versión y GPU; se omitirá este elemento."))
                                    .font(style::sans(9.5)).color(pal.text_disabled));
                            });
                        });
                    }
                });
                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("ARQUIVO DE ORIGEM", "SOURCE FILE", "ARCHIVO DE ORIGEN")));
                ui.add(egui::Label::new(RichText::new(pending.source.display().to_string()).font(style::mono(9.5)).color(pal.text_secondary)).wrap());
                ui.add_space(style::SP_SM);
                ui.label(style::body(&pal,
                    self.tr("As identidades, versões, GPUs e estruturas JSON foram verificadas. Os valores e arquivos existentes serão preservados em backups antes da importação. Se qualquer etapa falhar, o RunnerAuto tentará restaurar os arquivos e preferências alterados. Executáveis e saves nunca são importados.", "The identities, versions, GPUs, and JSON structures were verified. Existing values and files will be backed up before import. If any step fails, RunnerAuto will try to restore the changed files and preferences. Executables and saves are never imported.", "Se verificaron las identidades, versiones, GPU y estructuras JSON. Los valores y archivos existentes se respaldarán antes de importar. Si algún paso falla, RunnerAuto intentará restaurar los archivos y preferencias modificados. Nunca se importan ejecutables ni partidas guardadas.")));
                ui.add_space(style::SP_MD);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Importar compatíveis", "Import compatible items", "Importar elementos compatibles"), BtnKind::Success, Icon::Check, applicable > 0 && !self.working && !self.game_workload_active()).clicked() { act = Act::Confirm; }
                });
            });
            if closed || act == Act::Cancel {
                self.port_bundle_import_dialog = None;
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Import cancelled. No settings were changed."));
            } else if act == Act::Confirm {
                self.port_bundle_import_dialog = None;
                match self.apply_port_bundle_import(&pending) {
                    Ok((kind, message)) => {
                        self.status = message.clone();
                        self.notifications.push(kind, message);
                    }
                    Err(error) => self.error_dialog = Some(format!(
                        "RA-PORT-BUNDLE-IMPORT-002\n{}\n{error:#}", self.tr_source("Import interrupted. RunnerAuto tried to restore all previous settings.")
                    )),
                }
            }
        }

        if let Some(PendingSave{id,source,destination,storage}) = self.import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let closed = style::modal(ctx, &pal, "import_modal", self.tr("Confirmar importação", "Confirm import", "Confirmar importación"), 460.0, |ui| {
                ui.label(RichText::new(self.tr("Importar save?", "Import save?", "¿Importar la partida?")).font(style::sans_medium(24.0)).color(pal.text_display));
                ui.add_space(style::SP_SM);
                ui.label(style::body(&pal,self.tr("O RunnerAuto fará um backup do progresso atual e substituirá os slots de mesmo número.","RunnerAuto will back up current progress and replace matching slots.","RunnerAuto hará una copia del progreso actual y sustituirá las ranuras coincidentes.")));
                if let Some(found)=storage {
                    if found {
                        ui.label(style::body(&pal,self.tr("Perfil completo. Os arquivos de saves e storage serão mesclados. Em conflitos, vale a origem. As configurações locais serão mantidas.","Both saves and storage will be merged. Source files replace conflicts. Local settings are kept.","Se combinarán saves y storage. En caso de conflicto prevalece el origen. Se mantienen los ajustes locales.")));
                    } else {
                        ui.colored_label(pal.accent,self.tr("Falta storage. O LarpCity pode começar do início. Para migrar do Windows, cancele e selecione 7952987A com saves e storage.","Missing storage. LarpCity may start over. To migrate from Windows, cancel and select 7952987A with saves and storage.","Falta storage. LarpCity puede empezar de cero. Para migrar desde Windows, cancela y selecciona 7952987A con saves y storage."));
                    }
                }
                ui.label(style::caps(&pal,self.tr("Destino","Destination","Destino")));
                ui.label(RichText::new(destination.display().to_string()).font(style::mono(11.0)).color(pal.text_primary));
                ui.add_space(style::SP_MD);
                ui.label(style::caps(&pal, self.tr("Origem", "ORIGIN", "Origen")));
                ui.label(RichText::new(source.display().to_string()).font(style::mono(11.0)).color(pal.text_primary));
                ui.add_space(style::SP_XL);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Importar", "Import", "Importar"), BtnKind::Primary, Icon::None, true).clicked() { act = Act::Confirm; }
                });
            });
            if closed || act == Act::Cancel {
                self.import_dialog = None;
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Save import cancelled. No file was changed."));
            }
            if act == Act::Confirm {
                self.import_dialog = None;
                if let Some(record) = self.save_record(&id) {
                    self.start_import_save(record, source);
                } else {
                    self.error_dialog=Some(self.tr("Instalação ausente. Save preservado.","Installation missing. Save preserved.","Instalación ausente. Partida conservada.").into());
                }
            }
        }

        if let Some(message) = self.error_dialog.clone() {
            let mut open_help = false;
            let mut retry = false;
            let mut copy_kofi_link = false;
            let code = message.lines().next().filter(|line| line.starts_with("RA-")).unwrap_or("RA-UNKNOWN-001");
            let content = if message.starts_with("RA-") { message.split_once('\n').map(|(_, rest)| rest).unwrap_or(&message) } else { message.as_str() };
            let mut lines = content.lines();
            let friendly = lines.next().unwrap_or(self.tr("A operação não foi concluída.", "The operation did not complete.", "La operación no se completó."));
            let details = lines.collect::<Vec<_>>().join("\n");
            let has_retry = self.retry_action.is_some();
            let modal_title = if code == "RA-GAME-006" {
                self.tr("Jogo encerrado inesperadamente", "Game closed unexpectedly", "El juego se cerró inesperadamente")
            } else {
                self.tr("Ajuda necessária", "Help needed", "Ayuda necesaria")
            };
            let closed = style::modal(ctx, &pal, "error_modal", modal_title, 540.0, |ui| {
                ui.label(RichText::new(format!("{} · {}", self.tr("Erro", "Error", "Error"), code)).font(style::mono(12.0)).extra_letter_spacing(0.6).color(pal.accent));
                ui.add_space(style::SP_XS);
                ui.label(RichText::new(friendly).font(style::sans(14.0)).color(pal.text_primary));
                if code == "RA-KOFI-001" {
                    if let Some(url) = configured_kofi_url() {
                        ui.add_space(style::SP_SM);
                        ui.label(style::caps(&pal, "LINK DO KO-FI"));
                        ui.add(egui::Label::new(RichText::new(&url).font(style::mono(11.0)).color(pal.success)).selectable(true));
                        if style::button(ui, &pal, "Copiar link", BtnKind::Secondary, Icon::None, true).clicked() {
                            copy_kofi_link = true;
                        }
                    }
                }
                if !details.trim().is_empty() {
                    ui.add_space(style::SP_SM);
                    egui::CollapsingHeader::new(RichText::new(self.tr("Ver detalhes técnicos", "See technical details", "Ver detalles técnicos")).font(style::mono(11.0)).color(pal.text_secondary))
                        .default_open(false).show(ui, |ui| {
                            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                ui.label(RichText::new(&details).font(style::mono(10.5)).color(pal.text_disabled));
                            });
                        });
                }
                ui.add_space(style::SP_LG);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if style::button(ui, &pal, self.tr("Como resolver", "How to fix", "Cómo resolver"), BtnKind::Secondary, Icon::Help, true).clicked() { open_help = true; }
                    if has_retry && style::button(ui, &pal, self.tr("Tentar novamente", "Try again", "Reintentar"), BtnKind::Success, Icon::Refresh, true).clicked() { retry = true; }
                });
            });
            if copy_kofi_link {
                if let Some(url) = configured_kofi_url() {
                    ctx.output_mut(|output| output.copied_text = url);
                    self.status = self.tr_source("Ko-fi link copied to clipboard.");
                }
            }
            if retry {
                self.error_dialog = None;
                match self.retry_action.take() {
                    Some(RetryAction::CheckCatalog) => self.refresh_catalog(),
                    Some(RetryAction::Play(id, mode)) => self.start_game_mode(&id, mode),
                    Some(RetryAction::PlayEngine(project)) => self.request_external_adapter_play(project),
                    Some(RetryAction::Install(option, update)) => self.start_install(option, update),
                    Some(RetryAction::ClearCache(paths)) => self.start_clear_cache(paths),
                    #[cfg(target_os="linux")]
                    Some(RetryAction::InstallPengvin(root)) => self.begin_pengvin(root),
                    None => {}
                }
            } else if open_help { self.screen = Screen::Help; self.error_dialog = None; self.retry_action = None; }
            else if closed { self.error_dialog = None; self.retry_action = None; }
        }
    }

    /// Faixa temporária para tornar as notificações visíveis sem exigir que o usuário abra a central.
    fn draw_notification_toast(&mut self, ctx: &egui::Context) {
        const TOAST_LIFETIME: Duration = Duration::from_secs(6);
        const UPDATE_TOAST_LIFETIME: Duration = Duration::from_secs(12);
        let notice = self.notifications.entries().iter().find(|item|
            item.app_update_tag.is_some() && item.created_at.elapsed() < UPDATE_TOAST_LIFETIME);
        let recent_warning=self.notifications.latest().filter(|item|item.kind==NotificationKind::Warning && item.created_at.elapsed()<TOAST_LIFETIME);
        let Some(item) = recent_warning.or(notice).or_else(|| self.notifications.latest()).cloned() else { return; };
        let actionable = item.app_update_tag.is_some();
        if actionable && self.app_update.dialog_open() { return; }
        let lifetime = if actionable { UPDATE_TOAST_LIFETIME } else { TOAST_LIFETIME };
        let elapsed = item.created_at.elapsed();
        if elapsed >= lifetime { return; }
        let mut open_update = false;
        ctx.request_repaint_after(Duration::from_millis(120));
        let pal = self.pal;
        let (label, color) = match item.kind {
            NotificationKind::Info => (self.tr("INFORMAÇÃO", "INFO", "INFORMACIÓN"), pal.text_secondary),
            NotificationKind::Success => (self.tr("CONCLUÍDO", "COMPLETED", "COMPLETADO"), pal.success),
            NotificationKind::Warning => (self.tr("AVISO", "WARNING", "AVISO"), pal.warning),
            NotificationKind::Error => (self.tr("ERRO", "ERROR", "ERROR"), pal.accent),
        };
        let fade = if elapsed > lifetime - Duration::from_millis(900) {
            ((lifetime.as_secs_f32() - elapsed.as_secs_f32()) / 0.9).clamp(0.0, 1.0)
        } else { 1.0 };
        egui::Area::new(egui::Id::new("runnerauto_notification_toast"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-22.0, 74.0))
            .order(egui::Order::Foreground)
            .interactable(actionable)
            .show(ctx, |ui| {
                let frame = Frame::none()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, color.gamma_multiply(fade)))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(14.0, 10.0));
                frame.show(ui, |ui| {
                    ui.set_max_width(ctx.screen_rect().width().min(420.0).max(250.0));
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 22.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, color.gamma_multiply(fade));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(label).font(style::mono(9.5)).extra_letter_spacing(0.6).color(color.gamma_multiply(fade)));
                            let response = ui.add(egui::Label::new(
                                RichText::new(&item.message)
                                    .font(style::sans(12.0))
                                    .color((if actionable { pal.success } else { pal.text_primary }).gamma_multiply(fade)),
                            ).wrap().sense(if actionable { egui::Sense::click() } else { egui::Sense::hover() }));
                            if actionable {
                                if response.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                open_update |= response.clicked();
                            }
                        });
                    });
                });
            });
        if open_update {
            if let Some(tag) = item.app_update_tag.as_deref() {
                self.activate_app_update_notice(tag);
            }
        }
    }

    fn draw_notification_center(&mut self, ctx: &egui::Context) {
        if !self.show_notifications { return; }
        let pal = self.pal;
        let title = self.tr("Central de notificações", "Notification center", "Centro de notificaciones");
        let activity_label = self.tr("Atividade recente", "Recent activity", "Actividad reciente");
        let clear_label = self.tr("Limpar", "Clear", "Limpiar");
        let empty_label = self.tr("Nenhuma atividade registrada.", "No activity recorded.", "No hay actividad registrada.");
        let tags = [
            i18n::installation_text(self.locale, "notification.info.short"),
            self.tr("AVISO", "WARNING", "AVISO"),
            self.tr("CONCLUÍDO", "COMPLETED", "COMPLETADO"),
            self.tr("ERRO", "ERROR", "ERROR"),
        ];
        let mut clear = false;
        let mut open_update = None;
        let notifications = &self.notifications;
        egui::Window::new(title)
            .id(egui::Id::new("runnerauto_notification_center"))
            .open(&mut self.show_notifications)
            .collapsible(false)
            .resizable(true)
            .default_width(ctx.screen_rect().width().min(460.0).max(300.0))
            .default_height(300.0)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18.0, 66.0))
            .frame(Frame { fill: pal.surface, stroke: Stroke::new(1.0_f32, pal.border_visible), rounding: Rounding::same(12.0), inner_margin: Margin::same(14.0), ..Default::default() })
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(style::caps(&pal, activity_label));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if style::button_dense(ui, &pal, clear_label, BtnKind::Ghost, Icon::None, !notifications.is_empty()).clicked() { clear = true; }
                    });
                });
                ui.add_space(style::SP_SM);
                if notifications.is_empty() {
                    ui.add_space(style::SP_LG);
                    ui.label(style::body(&pal, empty_label));
                } else {
                    // Linha única por evento: hora, tipo e texto. Sem divisórias, só o espaço faz a hierarquia.
                    egui::ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                        for item in notifications.entries() {
                            let tag_index = match item.kind {
                                NotificationKind::Info => 0,
                                NotificationKind::Warning => 1,
                                NotificationKind::Success => 2,
                                NotificationKind::Error => 3,
                            };
                            let color = match item.kind {
                                NotificationKind::Info => pal.text_secondary,
                                NotificationKind::Warning => pal.warning,
                                NotificationKind::Success => pal.success,
                                NotificationKind::Error => pal.accent,
                            };
                            let tag = format!("[{}]", tags[tag_index]);
                            let time_w = Self::measure_header_text(ui, "00:00:00", 10.0, 0.0) + 4.0;
                            let tag_w = Self::measure_header_text(ui, &tag, 9.5, 0.0) + 4.0;
                            let row_width = ui.available_width().max(160.0);
                            let msg_w = (row_width - time_w - tag_w - 16.0).max(60.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.add_sized(egui::vec2(time_w, 18.0), egui::Label::new(RichText::new(&item.time).font(style::mono(10.0)).color(pal.text_disabled)));
                                ui.add_sized(egui::vec2(tag_w, 18.0), egui::Label::new(RichText::new(&tag).font(style::mono(9.5)).color(color)));
                                let actionable = item.app_update_tag.is_some();
                                let response = ui.add_sized(egui::vec2(msg_w, 18.0), egui::Label::new(RichText::new(&item.message).font(style::sans(12.0)).color(if actionable { pal.success } else { pal.text_primary })).wrap_mode(egui::TextWrapMode::Truncate)
                                    .sense(if actionable { egui::Sense::click() } else { egui::Sense::hover() }))
                                    .on_hover_text(item.message.clone());
                                if actionable {
                                    if response.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                    if response.clicked() { open_update = item.app_update_tag.clone(); }
                                }
                            });
                            ui.add_space(style::SP_XS);
                        }
                    });
                }
            });
        if clear {
            self.notifications.clear();
        }
        if let Some(tag) = open_update {
            self.activate_app_update_notice(&tag);
        }
    }
}

const ABOUT_LEGAL_NOTICE_PT: &str = r#"1. O que é o RunnerAuto

O RunnerAuto é uma ferramenta de código aberto para automatizar o gerenciamento de projetos — versões adaptadas de jogos ou aplicativos — e ferramentas relacionadas. O aplicativo facilita a consulta de versões, o download de pacotes publicados por terceiros, a instalação, a atualização e o backup de dados locais, como saves e presets. As fontes são repositórios de terceiros, por exemplo, o GitHub.

2. O RunnerAuto não hospeda conteúdo de terceiros

O RunnerAuto não cria, não hospeda nem mantém cópias de projetos ou jogos em servidores próprios, e não atua como distribuidor dos arquivos de terceiros. Ele funciona como um cliente: consulta repositórios públicos e transfere para o computador do usuário os arquivos que o próprio projeto disponibiliza. Os arquivos baixados e instalados ficam armazenados localmente no computador do usuário, nos locais definidos pelo aplicativo e pelos respectivos projetos.

Cada projeto de origem controla o conteúdo que publica e sua disponibilidade. O RunnerAuto não verifica de forma independente todos os direitos sobre cada arquivo nem exerce controle editorial sobre os repositórios consultados.

3. Responsabilidade do usuário

Antes de baixar ou utilizar qualquer projeto, pacote ou arquivo associado, o usuário deve verificar se possui as licenças, permissões ou outros direitos necessários e se o uso respeita os termos aplicáveis.

A licença MIT do RunnerAuto aplica-se somente ao código original deste aplicativo. Ela não concede direitos sobre projetos, jogos, arquivos ou outros materiais de terceiros.

O usuário é responsável pelas decisões de download, instalação e uso do conteúdo de terceiros, inclusive pelas consequências de eventual utilização sem autorização. O RunnerAuto destina-se a usos legítimos e não concede licença ou autorização para conteúdo de terceiros.

4. Isenção de garantias e limitação de responsabilidade

O RunnerAuto é fornecido “COMO ESTÁ” ("AS IS"), sem garantias expressas ou implícitas, na máxima extensão permitida pela legislação aplicável. Os autores e titulares dos direitos do RunnerAuto não se responsabilizam por danos diretos, indiretos, incidentais ou consequentes, incluindo perda de saves, presets ou outros dados, falhas de software, danos ao dispositivo ou reclamações relacionadas ao uso ou à impossibilidade de uso do aplicativo ou de conteúdo obtido por meio dele, exceto quando essa limitação não for permitida pela lei aplicável.

5. Não afiliação e marcas registradas

O RunnerAuto é um projeto independente. Não é afiliado, endossado ou patrocinado por desenvolvedoras de jogos, publicadoras, titulares de plataformas ou mantenedores dos repositórios que consulta. Marcas registradas, logotipos, nomes de jogos e títulos mencionados pertencem aos respectivos proprietários e são utilizados apenas para identificar os projetos ou produtos correspondentes.

6. DMCA e notificações de direitos autorais

O RunnerAuto respeita os direitos de propriedade intelectual de terceiros. Como não hospeda esses arquivos, pedidos de remoção — incluindo notificações com base na DMCA (lei de direitos autorais dos Estados Unidos) ou em legislação equivalente — devem ser encaminhados ao serviço que hospeda o conteúdo (por exemplo, o GitHub) ou aos responsáveis pelo repositório. O RunnerAuto não tem autoridade para remover arquivos de repositórios que não administra.

Este aviso tem finalidade informativa, não constitui aconselhamento jurídico e não substitui a análise das leis e circunstâncias aplicáveis a cada caso."#;

const ABOUT_LEGAL_NOTICE_EN: &str = r#"1. What RunnerAuto is

RunnerAuto is an open-source tool for automating the management of projects—adapted versions of games or applications—and related tools. It helps users check versions, download packages published by third parties, install and update them, and back up local data such as game saves and presets. Sources are third-party repositories, such as GitHub.

2. RunnerAuto does not host third-party content

RunnerAuto does not create, host, or keep copies of projects or games on its own servers, and it does not act as a distributor of third-party files. It works as a client: it checks public repositories and transfers to the user's computer the files made available by each project. Downloaded and installed files are stored locally on the user's computer, in locations defined by the application and the respective projects.

Each source project controls the content it publishes and its availability. RunnerAuto does not independently verify all rights associated with every file and does not exercise editorial control over the repositories it accesses.

3. User responsibility

Before downloading or using any project, package, or associated file, users should verify that they have the required licenses, permissions, or other rights and that their use complies with applicable terms.

The MIT License for RunnerAuto applies only to this application's original code. It does not grant rights to third-party projects, games, files, or other materials.

Users are responsible for their decisions to download, install, and use third-party content, including the consequences of any unauthorized use. RunnerAuto is intended for lawful use and does not grant a license or authorization to third-party content.

4. Disclaimer of warranties and limitation of liability

RunnerAuto is provided "AS IS", without express or implied warranties, to the maximum extent permitted by applicable law. The authors and copyright holders of RunnerAuto are not liable for direct, indirect, incidental, or consequential damages, including loss of saves, presets, or other data, software failures, device damage, or claims related to the use of or inability to use the application or content obtained through it, except where such a limitation is not permitted by applicable law.

5. No affiliation and trademarks

RunnerAuto is an independent project. It is not affiliated with, endorsed by, or sponsored by game developers, publishers, platform owners, or maintainers of the repositories it accesses. Trademarks, logos, game names, and titles belong to their respective owners and are used only to identify the corresponding projects or products.

6. DMCA and copyright notices

RunnerAuto respects third-party intellectual property rights. Since it does not host these files, takedown requests—including notices under the U.S. Digital Millennium Copyright Act (DMCA) or equivalent laws—should be sent to the service hosting the content (for example, GitHub) or to the repository maintainers. RunnerAuto has no authority to remove files from repositories it does not administer.

This notice is for informational purposes only, is not legal advice, and does not replace an assessment of the laws and circumstances applicable to each case."#;

const ABOUT_LEGAL_NOTICE_ES: &str = r#"1. Qué es RunnerAuto

RunnerAuto es una herramienta de código abierto para automatizar la gestión de proyectos — versiones adaptadas de juegos o aplicaciones — y herramientas relacionadas. Ayuda a consultar versiones, descargar paquetes publicados por terceros, instalarlos y actualizarlos, y respaldar datos locales como partidas guardadas y presets. Las fuentes son repositorios de terceros, por ejemplo, GitHub.

2. RunnerAuto no aloja contenido de terceros

RunnerAuto no crea, aloja ni mantiene copias de proyectos o juegos en servidores propios, y no actúa como distribuidor de archivos de terceros. Funciona como cliente: consulta repositorios públicos y transfiere al ordenador del usuario los archivos que cada proyecto pone a disposición. Los archivos descargados e instalados se almacenan localmente en el equipo del usuario, en las ubicaciones definidas por la aplicación y los respectivos proyectos.

Cada proyecto de origen controla el contenido que publica y su disponibilidad. RunnerAuto no verifica de forma independiente todos los derechos asociados a cada archivo ni ejerce control editorial sobre los repositorios que consulta.

3. Responsabilidad del usuario

Antes de descargar o utilizar cualquier proyecto, paquete o archivo asociado, el usuario debe comprobar que dispone de las licencias, permisos u otros derechos necesarios y que su uso cumple los términos aplicables.

La licencia MIT de RunnerAuto se aplica únicamente al código original de esta aplicación. No concede derechos sobre proyectos, juegos, archivos ni otros materiales de terceros.

El usuario es responsable de sus decisiones de descarga, instalación y uso de contenido de terceros, incluidas las consecuencias de cualquier uso no autorizado. RunnerAuto está destinado a usos legítimos y no concede licencias ni autorizaciones sobre contenido de terceros.

4. Exención de garantías y limitación de responsabilidad

RunnerAuto se proporciona "TAL CUAL" ("AS IS"), sin garantías expresas ni implícitas, en la máxima medida permitida por la legislación aplicable. Los autores y titulares de los derechos de RunnerAuto no serán responsables de daños directos, indirectos, incidentales o consecuentes, incluida la pérdida de partidas guardadas, presets u otros datos, fallos de software, daños al dispositivo o reclamaciones relacionadas con el uso o la imposibilidad de usar la aplicación o el contenido obtenido mediante ella, salvo cuando dicha limitación no esté permitida por la ley aplicable.

5. Ausencia de afiliación y marcas registradas

RunnerAuto es un proyecto independiente. No está afiliado, respaldado ni patrocinado por desarrolladores de juegos, editores, titulares de plataformas ni mantenedores de los repositorios que consulta. Las marcas registradas, logotipos, nombres de juegos y títulos pertenecen a sus respectivos propietarios y se utilizan únicamente para identificar los proyectos o productos correspondientes.

6. DMCA y notificaciones de derechos de autor

RunnerAuto respeta los derechos de propiedad intelectual de terceros. Como no aloja esos archivos, las solicitudes de retirada —incluidas las notificaciones basadas en la DMCA (ley de derechos de autor de Estados Unidos) o en leyes equivalentes— deben dirigirse al servicio que aloja el contenido (por ejemplo, GitHub) o a los responsables del repositorio. RunnerAuto no tiene autoridad para eliminar archivos de repositorios que no administra.

Este aviso tiene fines informativos, no constituye asesoramiento jurídico y no sustituye el análisis de las leyes y circunstancias aplicables a cada caso."#;

/// Desenha o ícone original do aplicativo na apresentação da página Sobre.
fn draw_about_logo_icon(ui: &mut egui::Ui, pal: &Palette, size: f32) {
    let texture_id = egui::Id::new(("runnerauto_about_app_icon", pal.dark));
    let cached = ui.ctx().data_mut(|data| data.get_temp::<egui::TextureHandle>(texture_id));
    let texture = match cached {
        Some(texture) => texture,
        None => {
            let bytes = if pal.dark { ABOUT_ICON_DARK_PNG } else { ABOUT_ICON_LIGHT_PNG };
            let texture = ui.ctx().load_texture(
                "runnerauto-about-app-icon",
                decode_rgba_png(bytes),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|data| data.insert_temp(texture_id, texture.clone()));
            texture
        }
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

/// Tile de ícone usado exclusivamente pela composição da página About.
fn about_icon_tile(ui: &mut egui::Ui, pal: &Palette, icon: Icon, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(10.0), pal.success.gamma_multiply(0.12));
    ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, pal.success.gamma_multiply(0.35)));
    style::icons::paint_icon(ui.painter(), icon, rect.shrink(size * 0.28), pal.success);
}

/// Selo compacto: 24 px de altura, a mesma do ícone do GitHub ao lado. Com `link_tooltip`, é clicável.
fn about_badge(ui: &mut egui::Ui, pal: &Palette, label: &str, accent: bool, link_tooltip: Option<&str>) -> egui::Response {
    const HEIGHT: f32 = 24.0;
    let (fill, line, ink) = if accent {
        (pal.success.gamma_multiply(0.12), pal.success.gamma_multiply(0.34), pal.success)
    } else {
        (pal.text_secondary.gamma_multiply(0.10), pal.border_visible, pal.text_secondary)
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), style::mono(9.5), ink);
    let size = egui::vec2(galley.size().x + 20.0, HEIGHT);
    let sense = if link_tooltip.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hovered = link_tooltip.is_some() && response.hovered();
    let line = if hovered { ink } else { line };
    ui.painter().rect_filled(rect, Rounding::same(HEIGHT / 2.0), fill);
    ui.painter().rect_stroke(rect, Rounding::same(HEIGHT / 2.0), Stroke::new(1.0_f32, line));
    let text_pos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, ink);
    match link_tooltip {
        Some(tip) => {
            if hovered { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            response.on_hover_text(tip)
        }
        None => response,
    }
}

/// Linha "RÓTULO  valor" alinhada à direita (card do RunnerAuto).
fn about_meta_line(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(value).font(style::sans_medium(12.5)).color(pal.text_primary));
        ui.label(RichText::new(label.to_uppercase()).font(style::mono(9.0)).extra_letter_spacing(0.6).color(pal.text_disabled));
    });
}

/// Versão da linha de metadados alinhada à esquerda, usada no layout estreito.
fn about_meta_line_left(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(label.to_uppercase()).font(style::mono(9.0)).extra_letter_spacing(0.6).color(pal.text_disabled));
        ui.label(RichText::new(value).font(style::sans_medium(12.5)).color(pal.text_primary));
    });
}

impl RunnerAutoApp {
    /// Versão, licença e GitHub, com o estado da atualização sob a primeira linha.
    fn about_hero_links(&mut self, ui: &mut egui::Ui, pal: &Palette, open_target: &mut Option<&'static str>) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                about_badge(ui, pal, &format!("v{}", env!("CARGO_PKG_VERSION")), true, None);
                if about_badge(ui, pal, "MIT License", false, Some(self.tr("Abrir o texto da licença MIT", "Open the MIT license text", "Abrir el texto de la licencia MIT"))).clicked() {
                    *open_target = Some(RUNNERAUTO_LICENSE_URL);
                }
                if style::icon_button_sized_tinted(ui, pal, Icon::Github,
                    self.tr("Repositório do RunnerAuto no GitHub", "RunnerAuto repository on GitHub", "Repositorio de RunnerAuto en GitHub"),
                    true, 24.0, pal.success).clicked() {
                    *open_target = Some(RUNNERAUTO_REPOSITORY_URL);
                }
            });
            self.draw_app_update_status(ui);
        });
    }
}

const ABOUT_FEATURE_MARGIN: f32 = 22.0;
const ABOUT_FEATURE_TILE: f32 = 44.0;
const ABOUT_FEATURE_GAP_TILE: f32 = 16.0;
const ABOUT_FEATURE_GAP_TITLE: f32 = 10.0;
const ABOUT_LEGAL_MARGIN: f32 = 20.0;
const ABOUT_LEGAL_TILE: f32 = 40.0;
const ABOUT_LEGAL_GAP_TITLE: f32 = 8.0;

/// Altura que um texto ocupa quando quebrado na largura indicada.
/// Usada para dar a mesma altura a todos os cards de uma página.
fn about_text_height(ui: &egui::Ui, text: &str, font: egui::FontId, wrap_width: f32) -> f32 {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat { font_id: font, color: egui::Color32::WHITE, ..Default::default() },
    );
    job.wrap.max_width = wrap_width.max(1.0);
    ui.fonts(|fonts| fonts.layout_job(job)).size().y.ceil() + 1.0
}

fn about_feature_card(ui: &mut egui::Ui, pal: &Palette, icon: Icon, title: &str, description: &str, content_height: f32) {
    style::card_frame(pal)
        .inner_margin(Margin::same(ABOUT_FEATURE_MARGIN))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(content_height);
            // Layout alinhado à esquerda: dentro de `ui.columns` o layout padrão é "justified",
            // o que justificava o texto e abria espaços largos entre as palavras.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    about_icon_tile(ui, pal, icon, ABOUT_FEATURE_TILE);
                    ui.add_space(ABOUT_FEATURE_GAP_TILE);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(title).font(style::sans_medium(15.0)).color(pal.text_primary)).wrap());
                        ui.add_space(ABOUT_FEATURE_GAP_TITLE);
                        ui.add(egui::Label::new(RichText::new(description).font(style::sans(12.5)).color(pal.text_secondary)).wrap());
                    });
                });
            });
        });
}

fn about_repository_chip(ui: &mut egui::Ui, pal: &Palette, card: HomeProjectCard, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 38.0), egui::Sense::click());
    let fill = if response.hovered() { pal.about_repository_hover_surface() } else { pal.about_repository_surface() };
    let border = if response.hovered() { pal.border_visible } else { pal.border };
    ui.painter().rect_filled(rect, Rounding::same(style::RADIUS_ROW), fill);
    if let Some(glow) = style::glow::card_shape(ui.ctx(), rect, style::RADIUS_ROW) {
        ui.painter().add(glow);
    }
    ui.painter().rect_stroke(rect, Rounding::same(style::RADIUS_ROW), Stroke::new(1.0_f32, border));
    style::icons::paint_icon(ui.painter(), Icon::Link, egui::Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y), egui::vec2(16.0, 16.0)), pal.success);
    ui.painter().text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        card.repository(),
        style::mono(10.5),
        pal.text_primary,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

#[allow(clippy::too_many_arguments)]
fn about_legal_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    title: &str,
    description: &str,
    card_width: f32,
    text_width: f32,
    content_height: f32,
) {
    style::card_frame(pal)
        .inner_margin(Margin::same(ABOUT_LEGAL_MARGIN))
        .show(ui, |ui| {
            ui.set_width(card_width - 2.0 * (ABOUT_LEGAL_MARGIN + style::STROKE_HAIRLINE));
            ui.set_min_height(content_height);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal_top(|ui| {
                about_icon_tile(ui, pal, icon, ABOUT_LEGAL_TILE);
                ui.add_space(style::SP_SM);
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(RichText::new(title).font(style::sans_medium(13.0)).color(pal.text_primary)).wrap());
                    ui.add_space(ABOUT_LEGAL_GAP_TITLE);
                    ui.add(egui::Label::new(RichText::new(description).font(style::sans(11.5)).color(pal.text_secondary)).wrap());
                });
            });
        });
}

impl eframe::App for RunnerAutoApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Native client gutters must match the theme, even before the first panel is painted.
        let c = self.pal.bg;
        [c.r() as f32 / 255., c.g() as f32 / 255., c.b() as f32 / 255., 1.]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os="linux")]
        self.poll_pengvin(ctx);
        self.fps.panel_visible.store(false, Ordering::Relaxed);
        self.fps.drain();
        if std::mem::take(&mut self.fps.storage_changed) { self.disk_dirty=true; }
        #[cfg(windows)]
        self.resume_fps_if_ready();
        APP_ICON_THEME_DARK.store(self.pal.dark as usize, std::sync::atomic::Ordering::Release);
        let hidden_at_frame_start = self.hidden_to_tray || self.edge_dock.hidden()
            || launcher_window_minimized(ctx);
        // Background gaming does not need an unsolicited connectivity probe. In-flight
        // requests and explicit user actions still use their existing worker paths.
        let focused_at_frame_start = ctx.input(|input| input.viewport().focused.unwrap_or(true));
        if !hidden_at_frame_start && !(self.config.smart_game_mode && self.game_is_running() && !focused_at_frame_start) {
            self.tick_connection();
        }
#[cfg(windows)]
        while let Ok(action) = self.tray_actions_rx.try_recv() {
            // The tray thread wakes the native window asynchronously. Restore the
            // taskbar entry here, on the UI thread, before drawing or closing.
            #[cfg(target_os = "windows")]
            if self.hidden_to_tray { windows_tray::restore_taskbar_tab(); }
            self.hidden_to_tray = false;
            match action {
                TrayAction::Restore => {
                    self.exit_from_tray = false;
                    EXIT_REQUESTED.store(false, std::sync::atomic::Ordering::SeqCst);
                    self.edge_dock.suspend();
                    // Tray restoration is not a manual pin.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.status = self.tr("RunnerAuto restaurado da bandeja.", "RunnerAuto restored from the tray.", "RunnerAuto restaurado desde la bandeja.").to_string();
                }
                TrayAction::Exit => {
                    self.exit_from_tray = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // Alt+Tab or the taskbar may restore a minimized window directly, for
        // example if Explorer recreated its taskbar entry. Never keep it logically hidden.
        #[cfg(target_os = "windows")]
        if self.hidden_to_tray && edge_docking::native_minimized() == Some(false) {
            windows_tray::restore_taskbar_tab();
            self.hidden_to_tray = false;
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            if self.rollback_in_progress {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.exit_from_tray = false;
                EXIT_REQUESTED.store(false, std::sync::atomic::Ordering::SeqCst);
            } else if cfg!(target_os = "windows") && self.config.minimize_to_tray && !self.exit_from_tray && !EXIT_REQUESTED.load(std::sync::atomic::Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if !self.hidden_to_tray {
                    self.edge_dock.suspend();
                    #[cfg(target_os = "windows")]
                    { self.hidden_to_tray = windows_tray::minimize_to_notification_area(); }
                    if !self.hidden_to_tray {
                        // Fail open: if the tray icon or shell API is unavailable,
                        // ordinary minimization keeps the app reachable.
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                }
                self.status = i18n::ui_text(self.locale, if self.hidden_to_tray { "tray.hidden" } else { "tray.minimize_fallback" });
            } else {
                self.edge_dock.suspend();
                self.stop_tray();
            }
        }

        self.process_events(ctx);
        self.poll_app_update(ctx);
        #[cfg(windows)]
        if ctx.cumulative_pass_nr() > 0 && self.setup_wizard.is_none() && !self.game_workload_active() {
            static MAINTENANCE: std::sync::Once = std::sync::Once::new();
            MAINTENANCE.call_once(|| { thread::spawn(|| { update_storage::run(true); }); });
        }
        // Viewport commands are applied after update returns. Do not paint a
        // full frame on the launch-minimize transition before Win32 reflects it.
        let minimizing_this_frame = std::mem::take(&mut self.minimize_after_game_launch);
        if minimizing_this_frame {
            self.edge_dock.suspend();
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        let mut finished = None;
        if let Some(child) = self.game_process.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                finished = Some(status);
            }
        }
        if let Some(status) = finished {
            self.game_process = None;
            if self.stopping_game || self.game_stop_requested {
                // O worker de PARAR está cuidando da árvore. Um exit code causado pelo kill
                // intencional nunca deve abrir um falso diálogo de falha do launcher.
                if !self.stopping_game && self.external_game_pid.is_none() {
                    self.finish_game_session();
                }
            } else {
            let launcher_name = self.game_process_name.take().unwrap_or_else(|| "não identificado".to_string());
            let reported_exit_code = self.game_log.as_ref()
                .and_then(|path| ops::reported_launcher_exit_code(path))
                .filter(|code| *code != 0);
            let secs = self.game_started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
            let game_dirs = self.active_game_scan_dirs();
            if let Some(pid) = self.native_launcher_game_pid().or_else(|| ops::find_game_process(&game_dirs)) {
                self.external_game_pid = Some(pid);
                self.adopt_active_session_key();
                self.game_launch_watch_until = None;
                self.status = self.tr(
                    "Jogo iniciado e detectado em execução. Use PARAR para encerrá-lo.",
                    "Game started and detected as running. Use STOP to close it.",
                    "Juego iniciado y detectado en ejecución. Use DETENER para cerrarlo."
                ).to_string();
            } else if status.success() && reported_exit_code.is_none() {
                self.status = self.tr(
                    "Launcher iniciado; aguardando o processo principal do jogo...",
                    "Launcher started; waiting for the main game process...",
                    "Launcher iniciado; esperando el proceso principal del juego..."
                ).to_string();
                // O launcher pode retornar antes de o processo principal ficar visível.
                self.game_launch_watch_until = Some(Instant::now() + Duration::from_secs(30));
                self.process_scan_checked = Instant::now() - Duration::from_secs(5);
            } else {
                self.game_launch_watch_until = None;
                // Prefere o HRESULT explícito impresso pelo launcher quando o cmd.exe mascara
                // o retorno do jogo com status 0; caso contrário, usa o status do processo filho.
                let exit_code = reported_exit_code.or_else(|| status.code());
                let code_text = formatted_exit_code(exit_code);
                let (error_id, hresult_name, friendly) = launch_exit_diagnosis(exit_code);
                let retry_after_failure = self.retry_action_for_active_session();
                let launch_tail = self.game_log.as_ref().map(|path| ops::tail_lines(path, 30)).unwrap_or_default();
                let log_path = self.game_log.as_ref().map(|path| path.display().to_string()).unwrap_or_else(|| "não registrado".to_string());
                let active_record = self.pipeline_installation_id.as_deref()
                    .and_then(|id| self.config.installations.iter().find(|record| record.id == id));
                let active_engine = self.active_game_session_key.as_deref()
                    .and_then(|key| self.config.external_engine_installations.iter().find(|record| external_engine_key(record) == key));
                let runtime_excerpt = active_record.map(ops::runtime_play_log_excerpt)
                    .or_else(|| active_engine.map(|record| format!("Motor externo: {}\nPasta: {}\nLog de inicialização: {}", record.project.label(), record.path.display(), self.game_log.as_ref().map(|path| path.display().to_string()).unwrap_or_else(|| "não registrado".to_string()))))
                    .unwrap_or_else(|| "Instalação associada à sessão não identificada; logs play.log não puderam ser associados.".to_string());
                let pipeline_state = if self.pipeline_completion_notified {
                    "O marcador de conclusão inicial foi detectado antes do encerramento."
                } else {
                    "O RunnerAuto não detectou o marcador de conclusão inicial antes do encerramento; isso não confirma que a compilação ainda estava ativa."
                };
                let install_context = active_record.map(|record| format!(
                    "Projeto: {} {}\nGPU registrada: {}\nPasta do projeto: {}\nExecutável do jogo: {}",
                    record.project.label(), record.version, record.gpu.label(), record.path.display(),
                    record.game_dir.as_ref().map(|dir| dir.join("game_scarlett_master.exe").display().to_string()).unwrap_or_else(|| "não informado".to_string())
                )).or_else(|| active_engine.map(|record| format!(
                    "Projeto: {} {}\nGPU registrada: {}\nPasta do projeto: {}\nExecutável do motor: {}\nExecutável do jogo: {}",
                    record.project.label(), record.version, external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown).label(), record.path.display(), record.executable.display(),
                    record.game_executable.as_ref().map(|path| path.display().to_string()).or_else(|| record.game_dir.as_ref().map(|dir| dir.join("game_scarlett_master.exe").display().to_string())).unwrap_or_else(|| "não informado".to_string())
                ))).unwrap_or_else(|| "Projeto: não identificado".to_string());
                let runtime_summary = format!("{}\n{}", pipeline_state, runtime_excerpt);
                let diagnostic_block = format!(
                    "\n\n=== RUNNERAUTO DIAGNÓSTICO ===\nData/hora: {}\nClassificação: {} ({})\nCódigo de saída efetivo: {}\nStatus do processo cmd.exe: {}\nDuração: {} s\nLauncher: {}\n{}\n{}\n",
                    Local::now().format("%Y-%m-%d %H:%M:%S"), error_id, hresult_name, code_text,
                    formatted_exit_code(status.code()), secs, launcher_name, install_context, runtime_summary
                );
                if let Some(path) = self.game_log.as_ref() {
                    let _ = ops::append_launch_diagnostic(path, &diagnostic_block);
                }
                self.status = i18n::ui_message(self.locale, "Failure: {name} ({code}) after {seconds} s.", &[("name",&hresult_name.to_string()),("code",&code_text.to_string()),("seconds",&secs.to_string())]);
                self.error_dialog = Some(format!(
                    "{}\n{} {}\n\n{} · {} s\nLauncher: {}\n{}\n\n{}\n\n{}\n\n{}", error_id, self.tr_source("A launch failure does not necessarily mean the installation is damaged. Try again. The game may reuse cached shaders and pipelines."), friendly, code_text, secs,
                    launcher_name, install_context,
                    runtime_summary,
                    if launch_tail.is_empty() { "(nenhuma saída capturada pelo launcher)".to_string() } else { launch_tail },
                    log_path
                ));
                self.retry_action = retry_after_failure;
                self.fps.finish(true);
                self.finish_save_monitor();
                self.external_game_pid = None;
                self.active_game_session_key = None;
                self.game_launch_pending = false;
                self.watched_game_pid = None;
                self.game_launch_watch_until = None;
                self.game_started = None;
                self.game_process_name = None;
                self.pipeline_installation_id = None;
                self.pipeline_log_offsets.clear();
                self.pipeline_completion_notified = false;
                self.game_log = None;
                self.stopping_game = false;
            }
            }
        }
        if !hidden_at_frame_start && !minimizing_this_frame && !self.hidden_to_tray
            && self.screen == Screen::Installed && !self.game_workload_active()
            && self.saves_checked.elapsed() > SAVES_RESCAN_AFTER {
            self.refresh_saves();
        }
        if !self.stopping_game {
            if let Some(pid) = self.external_game_pid {
                self.ensure_game_exit_watcher(pid, ctx.clone());
            }
        }
        let launch_watch_active = self.game_launch_watch_until
            .map(|deadline| Instant::now() < deadline)
            .unwrap_or(false);
        let process_scan_interval = if self.external_game_pid.is_some() {
            PROCESS_LIVENESS_AFTER
        } else if launch_watch_active {
            PROCESS_SCAN_LAUNCH_AFTER
        } else if self.game_process.is_some() {
            PROCESS_SCAN_LAUNCHER_AFTER
        } else {
            PROCESS_SCAN_IDLE_AFTER
        };
        if !self.stopping_game && self.process_scan_checked.elapsed() >= process_scan_interval {
            self.process_scan_checked = Instant::now();
            // Com PID conhecido, consulta apenas seu estado com uma chamada leve ao SO. Só faz
            // snapshot completo quando o processo terminou ou quando o PID não pôde ser validado.
            let game_dirs = self.active_game_scan_dirs();
            let detected = match self.external_game_pid {
                Some(pid) => match ops::process_is_alive(pid) {
                    Some(true) if game_dirs.is_empty() || ops::process_matches_any_dir(pid, &game_dirs) => Some(pid),
                    Some(true) | Some(false) => self.native_launcher_game_pid().or_else(|| ops::find_game_process(&game_dirs)),
                    None => self.native_launcher_game_pid().or_else(|| ops::find_game_process(&game_dirs)).or(Some(pid)),
                },
                None => self.native_launcher_game_pid().or_else(|| ops::find_game_process(&game_dirs)),
            };
            let previous = self.external_game_pid;
            if let Some(pid) = detected {
                self.external_game_pid = Some(pid);
                self.adopt_active_session_key();
                self.ensure_game_exit_watcher(pid, ctx.clone());
            } else if previous.is_some() {
                // Sem PID vivo ou outro processo reconhecido no diretório do jogo, libera a sessão.
                self.finish_game_session();
            } else {
                self.external_game_pid = None;
            }
            if detected.is_some() && previous.is_none() {
                self.game_launch_watch_until = None;
                self.status = self.tr("Jogo detectado em execução. Use PARAR para encerrá-lo.", "Running game detected. Use STOP to close it.", "Juego en ejecución detectado. Use DETENER para cerrarlo.").to_string();
                if self.game_process.is_none() && (self.pipeline_installation_id.is_none() || self.pipeline_completion_notified) {
                    if let Some(index) = self.active_installation_index() {
                        let record = self.config.installations[index].clone();
                        self.pipeline_installation_id = Some(record.id.clone());
                        self.pipeline_log_offsets = ops::play_log_offsets(&record);
                        self.pipeline_completion_notified = false;
                        self.pipeline_check_at = Instant::now();
                    }
                }
            }
        }
        if self.game_launch_watch_until.map(|deadline| Instant::now() >= deadline).unwrap_or(false) {
            self.game_launch_watch_until = None;
            if self.game_process.is_none() && self.external_game_pid.is_none() {
                let reported_code = self.game_log.as_ref().and_then(|path| ops::reported_launcher_exit_code(path));
                if !self.report_unexpected_game_exit(reported_code) {
                    self.game_started = None;
                    self.game_process_name = None;
                    self.pipeline_installation_id = None;
                    self.pipeline_log_offsets.clear();
                    self.pipeline_completion_notified = false;
                    self.game_log = None;
                    // Sem processo algum, a chave de sessão ficaria presa ao cartão e o rótulo/estado dos
                    // botões da Biblioteca Local seguiria apontando para uma sessão que já acabou.
                    self.finish_save_monitor();
                    self.active_game_session_key = None;
                    self.status = self.tr(
                        "O launcher terminou, mas o processo do jogo não foi detectado. Confira a pasta do jogo.",
                        "The launcher exited, but the game process was not detected. Check the game folder.",
                        "El launcher terminó, pero no se detectó el proceso del juego. Revise la carpeta."
                    ).to_string();
                }
            } else if !cfg!(target_os="linux") && self.game_process.is_some() && self.external_game_pid.is_none() {
                // O wrapper do launcher segue aberto sem que o jogo tenha aparecido: os botões continuam
                // bloqueados (EXECUTANDO). Avisa como sair desse estado em vez de parecer travado.
                self.status = self.tr(
                    "O launcher continua aberto, mas o jogo ainda não foi detectado. Aguarde ou use PARAR para liberar os botões.",
                    "The launcher is still open but the game has not been detected yet. Wait or use STOP to unlock the buttons.",
                    "El launcher sigue abierto, pero aún no se detectó el juego. Espere o use DETENER para liberar los botones."
                ).to_string();
            }
        }

        // O LARP grava o marcador de conclusão em play.log. Monitoramos logs/ e bin/logs/,
        // pois as builds do runtime usam ambos os locais. Só vale conteúdo novo da sessão atual.
        if !self.pipeline_completion_notified
            && self.pipeline_installation_id.is_some()
            && (self.game_process.is_some() || self.external_game_pid.is_some())
            && self.pipeline_check_at.elapsed() >= PIPELINE_LOG_SCAN_AFTER
        {
            self.pipeline_check_at = Instant::now();
            let found = self.pipeline_installation_id.as_deref()
                .and_then(|id| self.config.installations.iter().find(|r| r.id == id))
                .map(|record| ops::shader_pipelines_ready_after(record, &mut self.pipeline_log_offsets))
                .unwrap_or(false);
            if found {
                self.pipeline_completion_notified = true;
                self.status = self.tr(
                    "Compilação inicial de shaders e pipelines concluída.",
                    "Initial shader and pipeline compilation finished.",
                    "Terminó la compilación inicial de shaders y pipelines."
                ).to_string();
                self.notifications.push(NotificationKind::Success, self.tr(
                    "Compilação inicial de shaders concluída.",
                    "Initial shader compilation finished.",
                    "Compilación inicial de shaders completada."));
                if self.config.sound_notifications {
                    play_completion_sound();
                }
            }
        }
        self.capture_error_notification();

        // Janela minimizada ou escondida na bandeja: nada de layout/pintura da interface.
        // O estado do jogo, a conclusão dos pipelines e as ações da bandeja continuam sendo tratados acima.
        // Do not tie the hidden state to a live game PID. A window minimized
        // at launch remains minimized even when the session ends.
        let minimized = minimizing_this_frame || launcher_window_minimized(ctx);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let tray_hidden = self.hidden_to_tray || minimized;
        let modal_active = !self.locator.choices.is_empty() || self.install_location_dialog.is_some() || self.play_dialog.is_some()
            || self.cache_dialog.is_some() || self.uninstall_dialog.is_some() || self.pengvin_removal.is_some()
            || self.import_dialog.is_some() || self.preset_import_dialog.is_some() || self.port_bundle_import_dialog.is_some()
            || self.error_dialog.is_some() || self.rollback_dialog.is_some() || self.confirm_reset.is_some()
            || self.reset_settings_dialog || self.installing || self.rollback_in_progress || self.removing_id.is_some() || self.show_notifications || self.app_update.dialog_open();
        let select_open = ctx.data_mut(|data| {
            let id = egui::Id::new("runnerauto_edge_select_open");
            let open = data.get_temp::<bool>(id).unwrap_or(false);
            data.insert_temp(id, false); open
        });
        self.carousel.blocked = self.working || modal_active || select_open || self.quick_guide_open || self.recovery.is_some() || self.game_workload_active();
        let block_hide = self.quick_guide_open || modal_active || select_open || ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open())
            || ctx.input(|i| i.pointer.any_down());
        let game = self.game_workload_active();
        let dock_hidden = self.edge_dock.tick(&self.config.edge_docking, ctx,
            tray_hidden || self.setup_wizard.is_some() || self.exit_from_tray,
            block_hide, game, self.config.reduce_motion);
        let hidden = tray_hidden || dock_hidden;
        self.sync_process_power_mode(hidden, focused);
        self.update_game_resources(ctx, hidden);
        if hidden {
            ctx.request_repaint_after(self.next_repaint_delay(true, focused));
            // Limit unsolicited redraw bursts even if eframe/winit requests immediate
            // frames on a hidden surface. Keep handling worker events above. A short,
            // bounded wait only occurs on excess callbacks; no idle polling is added.
            let pause = self.hidden_frame_pacer.pause(Instant::now(), tray_hidden);
            if !pause.is_zero() { thread::sleep(pause); }
            return;
        }
        self.hidden_frame_pacer.reset();
        #[cfg(target_os = "windows")]
        {
            apply_native_titlebar_overlay_color(self.pal.dark);
            apply_native_window_icon(self.pal.dark);
        }

        if self.setup_wizard.is_some() {
            self.draw_setup_wizard(ctx);
            return;
        }
        let guide = self.quick_guide_open && !modal_active && self.recovery.is_none() && !game;
        if !guide { self.guide_visible = false; }
        let escape_guide = guide && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if guide {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key {
                key: egui::Key::F | egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::D, ..
            } | egui::Event::Text(_))));
        }
        let custom_background_active = self.aurora_background.has_custom_image();
        let background_overlay = if custom_background_active { background_overlay_color(&self.config) } else { None };
        if custom_background_active {
            // Pintura direta em Order::Background: sem Area, widgets ou hit-testing.
            // A imagem e o overlay ficam atrás dos painéis; nenhum evento de mouse é capturado.
            self.aurora_background.draw(ctx, self.pal.dark, background_overlay);
        }
        let pal = self.pal;
        let transparent_panels = custom_background_active;
        let panel_fill = if transparent_panels { egui::Color32::TRANSPARENT } else { pal.bg };
        let viewport_width = ctx.screen_rect().width();
        self.library_shortcut(ctx, guide || modal_active || select_open || self.recovery.is_some());
        if ctx.input(|i| i.key_pressed(egui::Key::D) && i.modifiers.ctrl) {
            self.layout_debug = !self.layout_debug;
            ctx.request_repaint();
        }
        let horizontal_margin = (viewport_width * 0.018).clamp(6.0, 32.0);
        // Sobre o fundo com imagem/aurora, o fio divisor padrão do painel cortaria a arte de ponta a ponta.
        egui::TopBottomPanel::top("header")
            .show_separator_line(!transparent_panels)
            .frame(Frame { fill: panel_fill, inner_margin: Margin::symmetric(horizontal_margin, 12.0), ..Default::default() })
            .show(ctx, |ui| {
                if guide { ui.disable(); }
                // Não espelhar a hierarquia do cabeçalho em árabe: isso invertia navegação,
                // controles e espaçamentos. Somente os glifos árabes são preparados em RTL.
                self.draw_header(ui);
            });
        egui::TopBottomPanel::bottom("status")
            .show_separator_line(!transparent_panels)
            .frame(Frame { fill: panel_fill, inner_margin: Margin::symmetric(horizontal_margin, 0.0), ..Default::default() })
            .show(ctx, |ui| {
                if guide { ui.disable(); }
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().button_padding = egui::vec2(2.0, 0.0);
                ui.spacing_mut().interact_size.y = 12.0;
                let total = ui.available_width();
                let error = is_error_status(&self.status);
                let (tag, tag_color) = if error {
                    (self.tr("[ERRO]", "[ERROR]", "[ERROR]"), pal.accent)
                } else if self.working {
                    (self.tr("Em andamento", "In progress", "En curso"), pal.warning)
                } else { ("", pal.text_disabled) };
                let version = concat!("RUNNERAUTO ", env!("CARGO_PKG_VERSION"), " | CAROUSEL");
                let events = format!("{} {}", self.tr("EVENTOS", "EVENTS", "EVENTOS"), self.notifications.len());
                // Conectividade é um evento, não um estado padrão: só aparece quando não há rede.
                let net_label = match self.connection.state() {
                    NetState::Offline => Some(self.tr("SEM CONEXÃO", "NO CONNECTION", "SIN CONEXIÓN")),
                    _ => None,
                };
                // O cluster à direita é medido com o texto real (PT/EN/ES mudam a largura de "EVENTOS"),
                // em vez de um valor fixo que deixa o status cortado ou sobrando.
                let net_width = net_label.as_deref().map(|label| 6.0 + 8.0 + Self::measure_header_text(ui, label, 7.8, 0.15)).unwrap_or(0.0);
                let right_width = Self::measure_header_text(ui, &events, 7.8, 0.15) + 18.0
                    + Self::measure_header_text(ui, version, 7.8, 0.15) + 12.0 + net_width + if net_width > 0.0 { 12.0 } else { 0.0 };
                let single_row = total >= right_width + 190.0;
                let net_pill = |ui: &mut egui::Ui, pal: &style::Palette, label: &str| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, 9.0), egui::Sense::hover());
                        ui.painter().circle_stroke(dot.center(), 2.6, Stroke::new(1.0_f32, pal.warning));
                        ui.label(RichText::new(label).font(style::mono(7.8)).extra_letter_spacing(0.15).color(pal.warning));
                    });
                };
                if single_row {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        if self.working { style::segment_bar(ui, &pal, self.progress, 42.0, 3.0, pal.text_display); }
                        ui.label(RichText::new(tag).font(style::mono(7.8)).extra_letter_spacing(0.15).color(tag_color));
                        let message_width = (ui.available_width() - right_width - 20.0).max(120.0);
                        ui.add_sized(egui::vec2(message_width, 10.0), egui::Label::new(
                            RichText::new(&self.status).font(style::mono(7.8)).color(if error { pal.text_primary } else { pal.success })
                        ).wrap_mode(egui::TextWrapMode::Truncate)).on_hover_text(self.status.clone());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new(version).font(style::mono(7.8)).extra_letter_spacing(0.15).color(pal.text_disabled));
                            if let Some(label) = net_label.as_deref() {
                                net_pill(ui, &pal, label);
                            }
                            if ui.add(egui::Label::new(
                                RichText::new(&events).font(style::mono(7.8)).extra_letter_spacing(0.15).color(pal.text_secondary)
                            ).sense(egui::Sense::click())).on_hover_text(self.tr("Abrir notificações", "Open notifications", "Abrir notificaciones")).clicked() {
                                self.show_notifications = !self.show_notifications;
                                self.notifications.mark_read();
                            }
                        });
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if self.working { style::segment_bar(ui, &pal, self.progress, 38.0, 3.0, pal.text_display); }
                            ui.label(RichText::new(tag).font(style::mono(7.8)).extra_letter_spacing(0.15).color(tag_color));
                            let message_width = ui.available_width().max(1.0);
                            ui.add_sized(egui::vec2(message_width, 10.0), egui::Label::new(
                                RichText::new(&self.status).font(style::mono(7.8)).color(if error { pal.text_primary } else { pal.success })
                            ).wrap_mode(egui::TextWrapMode::Truncate)).on_hover_text(self.status.clone());
                        });
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                ui.label(RichText::new(version).font(style::mono(7.8)).color(pal.text_disabled));
                                if let Some(label) = net_label.as_deref() {
                                    net_pill(ui, &pal, label);
                                }
                                if ui.add(egui::Label::new(
                                    RichText::new(&events).font(style::mono(7.8)).color(pal.text_secondary)
                                ).sense(egui::Sense::click())).on_hover_text(self.tr("Abrir notificações", "Open notifications", "Abrir notificaciones")).clicked() {
                                    self.show_notifications = !self.show_notifications;
                                    self.notifications.mark_read();
                                }
                            });
                        });
                    });
                }
            });
        if self.screen!=Screen::Installed {self.library_selected.clear();}
        let content_margin = if self.screen==Screen::Installed {0.}else if self.screen == Screen::Home { style::HOME_GALLERY_PAGE_MARGIN } else { horizontal_margin };
        egui::CentralPanel::default()
            .frame(if matches!(self.screen,Screen::Installed|Screen::Benchmarks) {Frame::none().fill(style::installed::BG())}else{Frame { fill: panel_fill, inner_margin: Margin { left: content_margin, right: 4.0, top: 8.0, bottom: 0.0 }, ..Default::default() }})
            .show(ctx, |ui| {
                if guide { ui.disable(); }
                let render_content = |ui: &mut egui::Ui, this: &mut RunnerAutoApp| {
                // Preferência global do Multi Card Glow Hover (persistida em aparência).
                style::glow::set_enabled(ui.ctx(), this.config.multi_card_glow_hover_enabled
                    && !smart_game_mode::quiet_visuals(this.config.smart_game_mode, this.game_is_running(), focused));
                // Grupo do brilho dos cartões (equivalente ao `#cards` do CodePen): a área central inteira.
                style::glow::update_group(ui.ctx(), ui.clip_rect(), ui.layer_id());
                // Barra nativa da egui permanece visível quando o conteúdo ultrapassa o viewport.
                // Navegação entre o início e o fim do editor.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
                if this.screen==Screen::Installed {this.draw_installed(ui);return;}
                if this.screen==Screen::Benchmarks {this.draw_benchmarks(ui);return;}
                let scroll_key = egui::Id::new("runnerauto-main-content-smooth");
                let offset_key = scroll_key.with("offset");
                let target_key = scroll_key.with("target");
                let current_offset = ctx.data(|d| d.get_temp::<f32>(offset_key)).unwrap_or(0.0);
                // Forward one request to egui so scrolling can be interrupted by the wheel.
                let target_offset = ctx.data_mut(|d| d.remove_temp::<f32>(target_key));
                let mut scroll_area = egui::ScrollArea::vertical()
                    .id_salt(if this.screen==Screen::Benchmarks {"runnerauto-benchmarks"} else {"runnerauto-main-content"})
                    .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false]);
                if let Some(offset) = target_offset.filter(|_| this.screen == Screen::GameSettings && this.config.reduce_motion) {
                    scroll_area = scroll_area.vertical_scroll_offset(offset);
                }
                let output = scroll_area.show(ui, |ui| Frame::none().inner_margin(Margin { right: (content_margin - 4.0).max(12.0), ..Default::default() }).show(ui, |ui| {
                        match this.screen {
                            Screen::Home => this.draw_home(ui),
                            Screen::Installed => this.draw_installed(ui),
                            Screen::Benchmarks => this.with_page_panel(ui, |app, ui| app.draw_benchmarks(ui)),
                            Screen::GameSettings => this.draw_game_settings(ui),
                            Screen::Settings => this.draw_settings(ui),
                            Screen::Help => this.with_page_panel(ui, |this, ui| this.draw_help(ui)),
                        }
                        ui.add_space(if this.screen==Screen::GameSettings {style::page_bottom_gap(viewport_width).max(64.)} else if this.screen==Screen::Home && this.config.infinite_carousel && ctx.screen_rect().height()<980. {5.} else {style::page_bottom_gap(viewport_width)});
                        if let Some(target) = target_offset.filter(|_| this.screen==Screen::GameSettings && !this.config.reduce_motion) {
                            let delta = current_offset - target;
                            let duration = (0.27 + delta.abs() / 14000.).min(0.72);
                            ui.scroll_with_delta_animation(egui::vec2(0., delta), egui::style::ScrollAnimation::duration(duration));
                        }
                    }));
                ctx.data_mut(|d| d.insert_temp(offset_key, output.state.offset.y));
                let max_offset = (output.content_size.y - output.inner_rect.height()).max(0.0);
                let direction_key = scroll_key.with("direction");
                let mut scroll_direction = ctx.data(|d| d.get_temp::<i8>(direction_key)).unwrap_or(1);
                let movement = output.state.offset.y - current_offset;
                if movement.abs() > 0.6 {
                    // +Y é avanço para baixo; -Y é retorno para cima.
                    scroll_direction = if movement > 0.0 { 1 } else { -1 };
                    ctx.data_mut(|d| d.insert_temp(direction_key, scroll_direction));
                }
                if this.screen == Screen::GameSettings && output.content_size.y > output.inner_rect.height() + 24.0 {
                    let can_scroll_up = output.state.offset.y > 1.0;
                    let can_scroll_down = output.state.offset.y < max_offset - 1.0;
                    // Um único botão muda de seta conforme a direção da navegação. Nos extremos,
                    // sempre oferece a única direção que ainda é possível.
                    let show_up = can_scroll_up && (!can_scroll_down || scroll_direction < 0);
                    let icon = if show_up { Icon::ScrollUp } else { Icon::ScrollDown };
                    let tooltip = if show_up {
                        this.tr("Rolar para cima", "Scroll up", "Desplazar hacia arriba")
                    } else {
                        this.tr("Rolar para baixo", "Scroll down", "Desplazar hacia abajo")
                    };
                    egui::Area::new(egui::Id::new("runnerauto-floating-scroll-controls"))
                        .order(egui::Order::Foreground)
                        .pivot(egui::Align2::CENTER_BOTTOM)
                        .fixed_pos(output.inner_rect.center_bottom() - egui::vec2(0., 10.))
                        .movable(false)
                        .show(ctx, |ui| {
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(40.0, 40.0), egui::Sense::click(),
                            );
                            let hovered = response.hovered();
                            let fill = if hovered {style::mix(pal.success,pal.text_primary,0.12)} else {pal.success};
                            ui.painter().circle_filled(rect.center()+egui::vec2(0.,2.),21.,egui::Color32::from_black_alpha(30));
                            ui.painter().circle_filled(rect.center(),20.,fill);
                            style::icons::paint_icon(
                                ui.painter(), icon,
                                egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0)),
                                if pal.dark {pal.on_success()} else {egui::Color32::WHITE},
                            );
                            if hovered { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if response.clicked() {
                                let next = if show_up {0.0} else {max_offset};
                                ctx.data_mut(|d| {
                                    d.insert_temp(target_key, next);
                                    d.insert_temp(direction_key, if show_up { -1_i8 } else { 1_i8 });
                                });
                                ctx.request_repaint();
                            }
                            response.on_hover_text(tooltip);
                        });
                }
                };
                // Não espelhar toda a árvore de widgets em árabe. O egui não oferece BiDi
                // completo nesta versão; manter o fluxo da UI evita inversão de colunas/combos.
                render_content(ui, self);
            });
        if guide {
            self.draw_quick_guide(ctx, escape_guide);
            ctx.request_repaint_after(self.next_repaint_delay(false, focused));
            return;
        }
        self.draw_dialogs(ctx);
        self.poll_locator(ctx);
        self.draw_rollback(ctx);
        self.draw_app_update_dialog(ctx);
        self.draw_notification_center(ctx);
        self.draw_notification_toast(ctx);
        if self.recovery.is_some() { self.draw_recovery(ctx); } else { self.draw_install_overlay(ctx); }
        self.draw_layout_debug(ctx);
        ctx.request_repaint_after(self.next_repaint_delay(false, focused));
    }
}

/// Procura o efeito indicado pelo usuário na pasta de assets da instalação ou do código-fonte.
/// O WAV embutido permanece como fallback para pacotes que ainda não incluem o arquivo solicitado.
fn external_completion_wav_path() -> Option<PathBuf> {
    let file_name = "runnerauto-done-sound.wave";
    let mut candidates = Vec::new();

    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            candidates.push(parent.join("assets").join("audio").join(file_name));
            candidates.push(parent.join(file_name));
        }
    }
    // Only development builds may consult the source tree. Release binaries
    // must not embed the absolute build-machine path (env! is not remapped).
    #[cfg(debug_assertions)]
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("audio")
            .join(file_name),
    );

    candidates.into_iter().find(|path| path.is_file())
}

fn completion_audio_source_label(locale: UiLocale) -> String {
    match external_completion_wav_path() {
        Some(path) => format!("{}: {}", crate::i18n::tr(locale, "ÁUDIO", "AUDIO", "AUDIO"), path.display()),
        None => crate::i18n::tr(
            locale,
            "som interno (completion.wav, 44,1 kHz, 16 bits)",
            "Built-in sound (completion.wav, 44.1 kHz, 16-bit)",
            "sonido integrado (completion.wav, 44,1 kHz, 16 bits)",
        ).to_string(),
    }
}

#[cfg(windows)]
fn load_completion_wav() -> Vec<u8> {
    external_completion_wav_path()
        .and_then(|path| fs::read(path).ok())
        .unwrap_or_else(|| include_bytes!("../assets/audio/completion.wav").to_vec())
}

/// Reproduz o efeito de conclusão sem abrir shell ou PowerShell.
/// O WAV externo tem prioridade para preservar a qualidade e a taxa de amostragem originais.
fn play_completion_sound() {
    #[cfg(target_os = "windows")]
    {
        let wav = load_completion_wav();
        // PlaySoundW exige buffer alinhado; a conversão mantém os bytes RIFF em ordem little-endian.
        let aligned: Vec<u16> = wav.chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]))
            .collect();
        thread::spawn(move || unsafe {
            #[link(name = "winmm")]
            extern "system" { fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32; }
            const SND_MEMORY: u32 = 0x0004;
            const SND_NODEFAULT: u32 = 0x0002;
            // Sem SND_ASYNC: a thread mantém o buffer vivo até o áudio terminar.
            let played = PlaySoundW(aligned.as_ptr(), std::ptr::null_mut(), SND_MEMORY | SND_NODEFAULT);
            if played == 0 {
                #[link(name = "user32")]
                extern "system" { fn MessageBeep(beep_type: u32) -> i32; }
                const MB_ICONASTERISK: u32 = 0x00000040;
                let _ = MessageBeep(MB_ICONASTERISK);
            }
        });
    }
    #[cfg(target_os = "linux")]
    {
        // Usa o evento de conclusão do tema de sons desktop, sem abrir terminal.
        let _ = Command::new("canberra-gtk-play")
            .args(["-i", "complete"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

/// Encurta nomes de releases para caber em controles/popup sem alterar o valor original.
/// O nome completo permanece disponível no tooltip de cada opção.
#[allow(dead_code)]
fn truncate_release_label(value: &str, available_width: f32) -> String {
    let max_chars = ((available_width - 54.0) / 7.0).floor().max(3.0) as usize;
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max_chars {
        return value.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    format!("{}…", chars.iter().take(keep).copied().collect::<String>())
}

fn is_error_status(status: &str) -> bool {
    status.starts_with("Falha") || status.starts_with("Não foi possível") || status.starts_with("A instalação não")
}

fn cpu_supports_avx2() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    { std::is_x86_feature_detected!("avx2") }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    { false }
}

fn cpu_supports_bmi2_fma() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    { std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("fma") }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    { false }
}

fn external_engine_is_compatible(project: HomeProjectCard, platform: TargetOs, gpu: GpuVendor, avx2: bool) -> bool {
    if (platform == TargetOs::Linux && !PROTON_PORTS.contains(&project)) || !project_registry::supports_gpu(project, gpu) {
        return false;
    }
    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) && !avx2 {
        return false;
    }
    // Both upstream runtimes document AVX2; Victory Bogdy also requires BMI2 and FMA.
    if matches!(project, HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy) && (!avx2 || !cpu_supports_bmi2_fma()) {
        return false;
    }
    true
}

fn known_legacy_radeon(names: &[String]) -> bool {
    !vodka_amd_gpu_is_rdna2_plus(names) && names.iter().any(|name| {
        let name = name.to_ascii_lowercase().replace('-', " ");
        ["rx 4", "rx 5", "vega", "radeon vii", "r9 ", "r7 "].iter().any(|model| name.contains(*model))
    })
}

/// Unknown AMD model names are not proof of incompatible hardware. Retain the
/// documented generation requirement for explicitly recognized older models.
fn external_engine_hardware_compatible(project: HomeProjectCard, platform: TargetOs, gpu: GpuVendor, avx2: bool, names: &[String]) -> bool {
    if !external_engine_is_compatible(project, platform, gpu, avx2) { return false; }
    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna | HomeProjectCard::Clancy) && gpu == GpuVendor::Intel && !names.iter().any(|name| name.to_ascii_lowercase().contains("arc")) { return false; }
    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna | HomeProjectCard::RadeonCity | HomeProjectCard::Jaxe) && gpu == GpuVendor::Amd {
        if known_legacy_radeon(names) { return false; }
    }
    true
}

/// Normalize only the effective runtime settings, not the persisted user preset.
fn effective_engine_preset(project: HomeProjectCard, gpu: GpuVendor, mut preset: EnginePreset) -> EnginePreset {
    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) && gpu != GpuVendor::Nvidia {
        if preset.upscaler == EngineUpscalerMode::Native { preset.upscaler = EngineUpscalerMode::Auto; }
    }
    preset
}

fn external_engine_gpu_group(project: HomeProjectCard, gpu: GpuVendor) -> Result<&'static str> {
    if !project_registry::supports_gpu(project, gpu) {
        let message = match project {
            HomeProjectCard::StivenLvdk => "StivenLVDK · Windows x64 · RTX / AMD experimental",
            HomeProjectCard::Jaxe => "JAXE requer GPU AMD Radeon RX 6000 ou mais recente.",
            HomeProjectCard::MiniXs => "MiniXS requer GPU AMD ou NVIDIA.",
            HomeProjectCard::Vodka => "VODKA requer NVIDIA ou Radeon RDNA2+, Windows x64 e CPU com AVX2.",
            HomeProjectCard::VodkaRdna => "VODKA RDNA · Windows x64 · AVX2 · AMD RDNA2+",
            HomeProjectCard::SherexAmd => "Sherex AMD requer GPU AMD Radeon.",
            HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => "Este projeto não declara compatibilidade com a GPU selecionada.",
            _ => "Este projeto não utiliza um motor CLI externo.",
        };
        bail!(message);
    }
    project_registry::gpu_group(gpu).context("GPU não possui grupo de instalação conhecido.")
}

fn external_engine_install_parent(root: &Path, project: HomeProjectCard, gpu: GpuVendor) -> Result<PathBuf> {
    let group = external_engine_gpu_group(project, gpu)?;
    let engine_slug = project.engine_slug().context("Projeto não é um motor CLI externo.")?;
    Ok(root.join(if cfg!(target_os="linux") && PROTON_PORTS.contains(&project) {"Ports/Linux"}else{"Ports"}).join(group).join(engine_slug))
}

fn external_engine_record_gpu(record: &ExternalEngineInstallation) -> Option<GpuVendor> {
    // O caminho atual da instalação prevalece sobre metadados antigos potencialmente incorretos.
    record.path.ancestors().filter_map(|path| path.file_name().and_then(|name| name.to_str()))
        .find_map(|name| match name.to_ascii_uppercase().as_str() {
            "AMD" => Some(GpuVendor::Amd),
            "NVIDIA" => Some(GpuVendor::Nvidia),
            "INTEL" => Some(GpuVendor::Intel),
            _ => None,
        })
        .or_else(|| record.gpu.filter(|gpu| *gpu != GpuVendor::Unknown))
}

fn external_engine_executable_name(project: HomeProjectCard) -> Option<&'static str> {
    project_registry::get(project).map(|integration| integration.executable)
}

/// Confere se o registro ainda representa uma instalação utilizável, sem confiar apenas no
/// settings.json. Ports gerenciados pelo RunnerAuto são normalizados para o layout ports/GPU/motor/versão.
fn normalize_external_engine_installation(record: &mut ExternalEngineInstallation, root: &Path) -> bool {
    if record.linked { return external_engine_installation_files_exist(record); }
    let Some(engine_slug) = record.project.engine_slug() else { return false; };
    let Some(executable_name) = external_engine_executable_name(record.project) else { return false; };
    let Ok(ports_root) = fs::canonicalize(root.join("Ports")) else { return false; };
    let Ok(install_path) = fs::canonicalize(&record.path) else { return false; };
    let Ok(relative) = install_path.strip_prefix(&ports_root) else { return false; };
    let relative=if cfg!(target_os="linux") && PROTON_PORTS.contains(&record.project){relative.strip_prefix("Linux").unwrap_or(relative)}else{relative};
    let parts: Vec<_> = relative.components().collect();
    if parts.len() != 3 || parts[2].as_os_str().to_string_lossy().eq_ignore_ascii_case("SDK") { return false; }

    let gpu_group = parts[0].as_os_str().to_string_lossy();
    let gpu = if gpu_group.eq_ignore_ascii_case("AMD") {
        GpuVendor::Amd
    } else if gpu_group.eq_ignore_ascii_case("NVIDIA") {
        GpuVendor::Nvidia
    } else if gpu_group.eq_ignore_ascii_case("Intel") {
        GpuVendor::Intel
    } else {
        return false;
    };
    let Ok(expected_group) = external_engine_gpu_group(record.project, gpu) else { return false; };
    if !gpu_group.eq_ignore_ascii_case(expected_group)
        || !parts[1].as_os_str().to_string_lossy().eq_ignore_ascii_case(engine_slug)
    {
        return false;
    }

    // Prefere o runtime de execução direta do registro. Isso migra manifests antigos
    // que apontavam para kovak-launcher.exe / Shadder.exe sem iniciar esses arquivos.
    let executable = if matches!(record.project,HomeProjectCard::LarpMoreBetter|HomeProjectCard::VictoryBogdy){direct_ports::runtime(record.project,&install_path).ok()} else if record.project==HomeProjectCard::StivenLvdk {
        Some(integrations::stiven::core(&install_path,gpu))
    } else { WalkDir::new(&install_path).max_depth(12).into_iter().filter_map(|item| item.ok())
        .find(|item| item.file_type().is_file()
            && project_registry::runtime_matches(record.project,&item.file_name().to_string_lossy(),executable_name))
        .map(|item| item.path().to_path_buf())
        .or_else(|| record.executable.canonicalize().ok()
            .filter(|path| path.starts_with(&install_path) && path.is_file())) };
    let Some(executable) = executable else { return false; };
    let Ok(executable) = fs::canonicalize(executable) else { return false; };
    if !executable.starts_with(&install_path) || !executable.is_file() { return false; }

    // O diretório é a fonte de verdade para a GPU e para os caminhos normalizados.
    record.gpu = Some(gpu);
    record.path = install_path;
    record.executable = executable;
    let manifest = record.path.join("runnerauto-engine.json");
    if let Ok(serialized) = serde_json::to_vec_pretty(record) {
        let needs_update = fs::read(&manifest).map(|current| current != serialized).unwrap_or(true);
        if needs_update { let _ = fs::write(manifest, serialized); }
    }
    true
}

fn external_engine_installation_files_exist(record: &ExternalEngineInstallation) -> bool {
    if !record.path.is_dir() || !record.executable.is_file() { return false; }
    // Executável deve pertencer à pasta da instalação, não ser um caminho externo reaproveitado.
    if !record.executable.starts_with(&record.path) { return false; }
    match record.project {
        HomeProjectCard::LarpMoreBetter|HomeProjectCard::VictoryBogdy => direct_ports::program(record.project).is_some_and(|p|record.path.join(p)==record.executable),
        HomeProjectCard::StivenLvdk => record.gpu.is_some_and(|gpu| integrations::stiven::core(&record.path,gpu)==record.executable),
        HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => new_ports::layout(record.project,&record.path).is_ok_and(|path| path == record.executable),
        HomeProjectCard::ProjectKovak => record.executable.file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("kovak.exe")),
        HomeProjectCard::Shadder => record.executable.file_name()
            .is_some_and(|name| project_registry::runtime_matches(HomeProjectCard::Shadder,&name.to_string_lossy(),"")),
        _ => true,
    }
}

fn dedupe_external_engine_installations(
    records: &mut Vec<ExternalEngineInstallation>,
    active_path: Option<&Path>,
) -> usize {
    let original_len = records.len();
    let mut unique: Vec<ExternalEngineInstallation> = Vec::with_capacity(records.len());
    for mut record in records.drain(..) {
        if let Some(index) = unique.iter().position(|existing| existing.path == record.path) {
            let existing_active = active_path.is_some_and(|path| unique[index].path == path);
            let candidate_active = active_path.is_some_and(|path| record.path == path);
            let candidate_is_newer = record.installed_at >= unique[index].installed_at;
            if candidate_active || (!existing_active && candidate_is_newer) { unique[index] = record; }
            continue;
        }
        // Se o registro não informa GPU, o caminho ports/<GPU> já foi usado como fonte de verdade.
        record.gpu = external_engine_record_gpu(&record);
        let gpu = external_engine_record_gpu(&record);
        if let Some(index) = unique.iter().position(|existing| {
            existing.project == record.project && external_engine_record_gpu(existing) == gpu
        }) {
            let existing_active = active_path.is_some_and(|path| unique[index].path == path);
            let candidate_active = active_path.is_some_and(|path| record.path == path);
            let candidate_is_newer = record.installed_at >= unique[index].installed_at;
            if candidate_active || (!existing_active && candidate_is_newer) {
                unique[index] = record;
            }
        } else {
            unique.push(record);
        }
    }
    *records = unique;
    original_len.saturating_sub(records.len())
}


fn prune_external_engine_installations(records: &mut Vec<ExternalEngineInstallation>, root: &Path) -> usize {
    let previous = records.len();
    records.retain_mut(|record| {
        // Normaliza o layout quando possível. Se a migração do layout falhou por algum motivo,
        // preserva instalações legadas que ainda têm pasta e executável reais: nunca descarta
        // um port utilizável apenas por estar fora da estrutura esperada.
        normalize_external_engine_installation(record, root)
            || external_engine_installation_files_exist(record)
    });
    dedupe_external_engine_installations(records, None);
    previous - records.len()
}

/// Conjunto da Biblioteca Local: preserva uma instalação por projeto e GPU,
/// permitindo manter simultaneamente as variantes AMD e NVIDIA. A versão ativa
/// vence duplicatas legadas; na ausência dela, fica a instalação mais recente.
fn dedupe_library_engine_records(
    records: &mut Vec<ExternalEngineInstallation>,
    active_path: Option<&Path>,
) -> usize {
    dedupe_external_engine_installations(records, active_path)
}

fn local_larp_selection_key(id: &str) -> String {
    format!("larp:{id}")
}

fn external_engine_selection_key(record: &ExternalEngineInstallation) -> String {
    format!("external:{}", external_engine_key(record))
}

fn library_search_key(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn library_matches(label: &str, query: &str) -> bool {
    query.is_empty() || library_search_key(label).contains(query)
}

#[cfg(test)]
#[test]
fn library_search_ignores_case_whitespace_and_separators() {
    assert!(library_matches("Sherex AMD", &library_search_key("sherex-amD")));
    assert!(library_matches("LarpCity Neo", &library_search_key("CITY n")));
    assert!(!library_matches("LarpCity", "neo"));
    assert!(library_matches("MiniXS", ""));
}

fn external_engine_key(record: &ExternalEngineInstallation) -> String {
    let slug = record.project.engine_slug().unwrap_or("engine").to_ascii_lowercase();
    format!("cli-{}-{}", slug, ops::make_installation_id(ProjectKind::LarpCity, &record.path))
}

/// Adapta o port ao formato comum usado pelas rotinas de save/cache. O ID identifica o adaptador
/// para que ops.rs resolva os diretórios específicos de MiniXS, Sherex e JAXE sem alterar o schema persistido.
fn external_engine_as_installation(record: &ExternalEngineInstallation, install_root: &Path) -> Installation {
    Installation {
        id: external_engine_key(record),
        project: ProjectKind::LarpCity,
        version: record.version.clone(),
        platform: if cfg!(target_os="linux") && PROTON_PORTS.contains(&record.project){TargetOs::Linux}else{TargetOs::Windows},
        gpu: external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown),
        path: record.path.clone(),
        install_root: storage_layout::engine_root(install_root, record).to_path_buf(),
        installed_at: record.installed_at.clone(),
        game_dir: record.game_dir.clone(),
        applied_profile: None,
        applied_profile_revision: 0,
    }
}

/// Caminho canônico do Agility SDK: a pasta D3D12 fica ao lado do MiniXS.exe,
/// mesmo quando a instalação vinculada usa um diretório diferente de record.path.
fn minixs_runtime_core_path(record: &ExternalEngineInstallation) -> PathBuf {
    record.executable.parent().unwrap_or(&record.path).join("D3D12").join("D3D12Core.dll")
}

fn minixs_runtime_core_ready(path: &Path) -> bool {
    fs::metadata(path).map(|metadata| metadata.is_file() && metadata.len() > 0).unwrap_or(false)
}

fn find_minixs_runtime_core(record: &ExternalEngineInstallation) -> Option<PathBuf> {
    let exe_dir = record.executable.parent().unwrap_or(&record.path);
    for root in [exe_dir.to_path_buf(), record.path.clone()] {
        if !root.is_dir() { continue; }
        if let Some(found) = WalkDir::new(&root).max_depth(5).into_iter().filter_map(|entry| entry.ok())
            .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("D3D12Core.dll")) {
            return Some(found.path().to_path_buf());
        }
    }
    None
}

/// Provisiona o runtime Direct3D 12 Agility SDK usado pelo MiniXS.
/// O upstream documenta `get-d3d12` sem argumentos e coloca D3D12Core.dll em
/// `D3D12` ao lado do próprio MiniXS.exe. A forma `--dir <exe_dir>` é fallback.
fn ensure_minixs_runtime(record: &ExternalEngineInstallation, tx: &Sender<WorkerEvent>) -> Result<()> {
    if cfg!(target_os="linux") || record.project != HomeProjectCard::MiniXs { return Ok(()); }
    let exe_dir = record.executable.parent().unwrap_or(&record.path).to_path_buf();
    let core = minixs_runtime_core_path(record);
    if minixs_runtime_core_ready(&core) { return Ok(()); }
    if !record.executable.is_file() { bail!("MiniXS.exe não existe: {}", record.executable.display()); }
    install_step(tx, InstallStage::Runtime("Direct3D 12 Agility SDK".to_owned()), false);
    let _ = tx.send(WorkerEvent::Status("Baixando runtime Direct3D 12 Agility SDK do MiniXS...".to_string()));
    let log_dir = record.path.join("logs");
    fs::create_dir_all(&log_dir)?;
    let log_path = log_dir.join("runtime-setup.log");
    let mut log = String::from("RunnerAuto · provisionamento Direct3D 12 Agility SDK\n\n");

    // Primeiro tenta exatamente a forma documentada pelo upstream.
    let first = Command::new(&record.executable)
        .arg("get-d3d12")
        .current_dir(&exe_dir)
        .output()
        .context("Não foi possível executar MiniXS.exe get-d3d12.")?;
    log.push_str("COMMAND: MiniXS.exe get-d3d12\nSTDOUT:\n");
    log.push_str(&String::from_utf8_lossy(&first.stdout));
    log.push_str("\nSTDERR:\n");
    log.push_str(&String::from_utf8_lossy(&first.stderr));
    log.push_str(&format!("\nEXIT CODE: {}", first.status));

    // Algumas builds aceitam apenas o destino explícito; o destino é o diretório do EXE,
    // não a pasta pai da instalação. Isto garante <exe_dir>\\D3D12\\D3D12Core.dll.
    if !minixs_runtime_core_ready(&core) {
        let fallback = Command::new(&record.executable)
            .arg("get-d3d12").arg("--dir").arg(&exe_dir)
            .current_dir(&exe_dir)
            .output()
            .context("Não foi possível executar MiniXS.exe get-d3d12 --dir.")?;
        log.push_str("\n\nCOMMAND: MiniXS.exe get-d3d12 --dir <exe_dir>\nSTDOUT:\n");
        log.push_str(&String::from_utf8_lossy(&fallback.stdout));
        log.push_str("\nSTDERR:\n");
        log.push_str(&String::from_utf8_lossy(&fallback.stderr));
        log.push_str(&format!("\nEXIT CODE: {}", fallback.status));
    }
    log.push_str(&format!("\n\nEXPECTED: {}\n", core.display()));

    // Se a CLI criou o DLL em uma subpasta do pacote, normaliza-o para o layout ao lado do EXE.
    if !minixs_runtime_core_ready(&core) {
        if let Some(found) = find_minixs_runtime_core(record).filter(|path| minixs_runtime_core_ready(path)) {
            if let Some(parent) = core.parent() { fs::create_dir_all(parent)?; }
            if found != core {
                fs::copy(&found, &core).with_context(|| format!(
                    "O MiniXS baixou D3D12Core.dll em {}, mas não foi possível movê-lo para {}.",
                    found.display(), core.display()
                ))?;
                if let Some(found_dir) = found.parent() {
                    let layers = found_dir.join("d3d12SDKLayers.dll");
                    if layers.is_file() {
                        let destination = core.parent().unwrap().join("d3d12SDKLayers.dll");
                        let _ = fs::copy(layers, destination);
                    }
                }
            }
        }
    }
    log.push_str(&format!("\nRESULT: {}\n", if minixs_runtime_core_ready(&core) { "D3D12Core.dll presente e não vazio" } else { "D3D12Core.dll ausente ou vazio" }));
    let _ = fs::write(&log_path, log);

    if !minixs_runtime_core_ready(&core) {
        bail!("MiniXS get-d3d12 não deixou um D3D12Core.dll válido no local esperado. Verifique a conexão e as permissões de download do Agility SDK. Esperado: {}. Consulte {}.", core.display(), log_path.display());
    }
    install_step(tx, InstallStage::Runtime("Direct3D 12 Agility SDK".to_owned()), true);
    Ok(())
}

/// Localiza o script de execução direta do Sherex. O .cmd é preferido quando o pacote
/// contém ambas as variantes; nenhum launcher gráfico é necessário para registrar o port.
fn find_sherex_direct_script(root: &Path) -> Result<PathBuf> {
    for wanted in ["JOGAR-sem-launcher.cmd", "JOGAR-sem-launcher.bat"] {
        if let Some(found) = WalkDir::new(root)
            .max_depth(12)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case(wanted))
        {
            return Ok(found.path().to_path_buf());
        }
    }
    bail!("O pacote Sherex não contém JOGAR-sem-launcher.cmd/.bat.");
}

/// VODKA releases sometimes wrap the Windows runtime in a single top-level folder.
/// Normalize it so uninstall and integrity receipts always refer to the managed version root.
fn flatten_vodka_package_tree(destination: &Path, executable: &Path) -> Result<PathBuf> {
    let package_root = executable.parent().context("O executável VODKA não possui pasta pai.")?;
    if package_root == destination { return Ok(executable.to_path_buf()); }
    if !package_root.starts_with(destination) {
        bail!("O ZIP VODKA criou arquivos fora da pasta de instalação gerenciada.");
    }
    let entries: Vec<_> = fs::read_dir(package_root)
        .with_context(|| format!("Não foi possível ler a pasta do pacote VODKA {}.", package_root.display()))?
        .collect::<std::io::Result<Vec<_>>>()?;
    for entry in entries {
        let target = destination.join(entry.file_name());
        if target.exists() {
            bail!("O ZIP VODKA contém uma estrutura ambígua: {} já existe.", target.display());
        }
        fs::rename(entry.path(), &target)
            .with_context(|| format!("Não foi possível organizar o arquivo VODKA {}.", entry.path().display()))?;
    }
    let mut wrapper = Some(package_root.to_path_buf());
    while let Some(directory) = wrapper {
        if directory == destination || !directory.starts_with(destination) { break; }
        match fs::remove_dir(&directory) {
            Ok(()) => wrapper = directory.parent().map(Path::to_path_buf),
            Err(_) => break,
        }
    }
    let normalized = destination.join("vodka.exe");
    if !normalized.is_file() { bail!("O pacote VODKA não preservou vodka.exe na raiz da instalação."); }
    Ok(normalized)
}
/// Cleanup is scoped to a freshly created managed installation leaf.
struct PendingEngineDirectory {
    path: PathBuf,
    committed: bool,
}
impl PendingEngineDirectory {
    fn new(path: PathBuf) -> Self { Self { path, committed: false } }
    fn commit(mut self) { self.committed = true; }
}
impl Drop for PendingEngineDirectory {
    fn drop(&mut self) {
        if !self.committed {
            if let Err(error) = fs::remove_dir_all(&self.path) {
                eprintln!("RunnerAuto: não foi possível limpar instalação incompleta {}: {error}", self.path.display());
            }
        }
    }
}

fn install_step(tx: &Sender<WorkerEvent>, stage: InstallStage, done: bool) {
    let _ = tx.send(WorkerEvent::InstallStep(stage, done));
}

/// Hashes publicados pelos próprios upstreams para os artefatos integrados nesta versão.
/// O pin evita aceitar um launcher substituído mesmo quando a API não entrega digest.
fn pinned_upstream_asset_sha256(project: HomeProjectCard, tag: &str, asset_name: &str) -> Option<&'static str> {
    let normalized_name = asset_name.to_ascii_lowercase();
    match (project, tag, normalized_name.as_str()) {
        (HomeProjectCard::LarpMoreBetter, "v0.8.1", "larpmorebetter-0.8.1.zip") =>
            Some("4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724"),
        (HomeProjectCard::VictoryBogdy, "v3.1.0", direct_ports::VICTORY) =>
            Some(direct_ports::HASH),
        _ => None,
    }
}

fn validate_pe_executable(path: &Path, label: &str) -> Result<()> {
    let mut file = File::open(path).with_context(|| format!("Não foi possível abrir {label}."))?;
    let mut signature = [0u8; 2];
    file.read_exact(&mut signature).with_context(|| format!("{label} está vazio ou truncado."))?;
    anyhow::ensure!(&signature == b"MZ", "{label} não possui assinatura PE/Windows válida.");
    Ok(())
}

fn install_external_engine_package(project: HomeProjectCard, source: &Path, root: &Path, gpu: GpuVendor, release: Option<&str>, tx: &Sender<WorkerEvent>) -> Result<ExternalEngineInstallation> {
    use std::io::Read;

    if !source.is_file() { bail!("O arquivo selecionado não existe."); }
    if release.is_none(){verify_local_asset_sha256(source,true,tx)?;}
    ensure_runnerauto_layout(root)?;
    #[cfg(target_os="linux")]
    if PROTON_PORTS.contains(&project) {storage_layout::linux_group(root,external_engine_gpu_group(project,gpu)?)?;}
    let install_parent = external_engine_install_parent(root, project, gpu)?;
    let direct = matches!(project,HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy);
    let group_parent=if direct {install_parent.parent().context("RA-PORT")?} else {install_parent.as_path()};
    fs::create_dir_all(group_parent)?;
    #[cfg(all(target_os="linux",not(test)))]
    {
        proton::setup::install_latest(tx)?;
        proton::prepare(project,tx)?;
    }
    let installed_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let destination = tempfile::Builder::new().prefix(".runnerauto-stage-").tempdir_in(group_parent)?.keep();
    let pending = PendingEngineDirectory::new(destination.clone());

    install_step(tx, InstallStage::EngineFiles, false);
    let executable = match project {
        HomeProjectCard::MiniXs => {
            if source.file_name().and_then(|x| x.to_str()).map(|x| !project_registry::package_name_matches(project, x)).unwrap_or(true) {
                bail!("Para MiniXS, selecione exatamente o arquivo MiniXS.exe baixado das releases oficiais.");
            }
            let mut file = File::open(source)?;
            let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("Não foi possível ler o executável MiniXS.")?;
            if &signature != b"MZ" { bail!("O arquivo selecionado não possui assinatura de executável Windows (MZ)."); }
            let target = destination.join("MiniXS.exe");
            fs::copy(source, &target).context("Não foi possível copiar MiniXS.exe para a pasta do motor.")?;
            target
        }
        HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna => {
            if !source.file_name().and_then(|n| n.to_str()).is_some_and(|n| project_registry::package_name_matches(project,n)) {
                if project == HomeProjectCard::VodkaRdna { bail!("VODKA RDNA: vodka-rdna-win64.zip"); }
                bail!("Para VODKA, selecione o pacote vodka-win64.zip.");
            }
            extract_zip_safe(source, &destination).context("Não foi possível extrair o pacote VODKA.")?;
            // O launcher/runtime oficial precisa permanecer junto aos demais arquivos do ZIP.
            // Normaliza wrappers de versão para que a instalação e a remoção usem a raiz gerenciada.
            let discovered = WalkDir::new(&destination).max_depth(10).into_iter()
                .filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("vodka.exe"))
                .map(|entry| entry.path().to_path_buf())
                .context("O ZIP selecionado não contém vodka.exe. Selecione o pacote de runtime ZIP.")?;
            let target = flatten_vodka_package_tree(&destination, &discovered)?;
            let mut file = File::open(&target).context("Não foi possível abrir vodka.exe após extrair o pacote.")?;
            let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("vodka.exe está vazio ou truncado.")?;
            if &signature != b"MZ" { bail!("vodka.exe não possui assinatura PE válida. Verifique o asset ZIP da release oficial."); }
            target
        }
        HomeProjectCard::SherexAmd => {
            if source.extension().and_then(|x| x.to_str()).map(|x| !x.eq_ignore_ascii_case("zip")).unwrap_or(true) {
                bail!("Para Sherex AMD, selecione o pacote Sherex-AMD-<versão>-win64.zip.");
            }
            let filename = source.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !project_registry::package_name_matches(project, &filename) {
                bail!("O nome do pacote não corresponde ao artefato oficial Sherex-AMD-<versão>-win64.zip.");
            }
            extract_zip_safe(source, &destination).context("Não foi possível extrair o pacote Sherex AMD.")?;
            find_sherex_direct_script(&destination)
                .context("O pacote precisa incluir JOGAR-sem-launcher.cmd/.bat para execução sem launcher gráfico.")?
        }
        HomeProjectCard::Jaxe => {
            if gpu != GpuVendor::Amd { bail!("JAXE requer GPU AMD Radeon RX 6000 ou mais recente."); }
            let filename = source.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !project_registry::package_name_matches(project, &filename) {
                bail!("O pacote não corresponde ao ZIP oficial jaxe-v<versão>.zip.");
            }
            extract_zip_safe(source, &destination).context("Não foi possível extrair o pacote oficial JAXE.")?;
            let executable = WalkDir::new(&destination).max_depth(12).into_iter()
                .filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("jaxe.exe"))
                .map(|entry| entry.path().to_path_buf())
                .context("O pacote JAXE não contém jaxe.exe; verifique se foi baixada a release Windows AMD e não o código-fonte.")?;
            let mut file = File::open(&executable)?;
            let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("Não foi possível validar jaxe.exe.")?;
            if &signature != b"MZ" { bail!("jaxe.exe não possui assinatura PE/Windows válida."); }
            executable
        }
        HomeProjectCard::StivenLvdk => integrations::stiven::extract(source,&destination,gpu)?,
        HomeProjectCard::Clancy | HomeProjectCard::RadeonCity => {
            let name = source.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            anyhow::ensure!(project_registry::package_name_matches(project, name), "RA-PACKAGE-001 · {}", project.label());
            extract_zip_safe(source, &destination)?;
            let runtime=new_ports::verify(project, &destination)?;
            if project==HomeProjectCard::RadeonCity {
                install_step(tx,InstallStage::Runtime("Sherex AMD 2.4.28 · shaders".into()),false);
                new_ports::prepare_city(root,&destination.join("RUNTIME"),tx)?;
                install_step(tx,InstallStage::Runtime("Sherex AMD 2.4.28 · shaders".into()),true);
            }
            runtime
        }
        HomeProjectCard::ProjectKovak => {
            let filename = source.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !project_registry::package_name_matches(project, &filename) { bail!("O pacote deve ser o asset oficial kovak-win64.zip."); }
            extract_zip_safe(source, &destination).context("Não foi possível extrair Project-Kovak.")?;
            let runtime = WalkDir::new(&destination).max_depth(12).into_iter().filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("kovak.exe"))
                .map(|entry| entry.path().to_path_buf()).context("O pacote Kovak não contém o runtime kovak.exe; o launcher gráfico não será usado como substituto.")?;
            let mut file = File::open(&runtime)?; let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("Executável Kovak truncado.")?;
            if &signature != b"MZ" { bail!("{} não possui assinatura PE/Windows válida.", runtime.display()); }
            runtime
        }
        HomeProjectCard::Shadder => {
            let filename = source.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !project_registry::package_name_matches(project, &filename) { bail!("RA-SHADDER-PACKAGE · SHADDER-v11.5-Windows.zip / SHADDER-v10.0-Windows.zip"); }
            extract_zip_safe(source, &destination).context("Não foi possível extrair SHADDER.")?;
            let runtime = WalkDir::new(&destination).max_depth(12).into_iter().filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && project_registry::runtime_matches(HomeProjectCard::Shadder,&entry.file_name().to_string_lossy(),""))
                .map(|entry| entry.path().to_path_buf()).context("A release SHADDER não contém SHADDER (v10/v11); Shadder.exe não será usado como substituto.")?;
            let mut file = File::open(&runtime)?; let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("SHADDER (v10/v11) truncado.")?;
            if &signature != b"MZ" { bail!("SHADDER (v10/v11) não possui assinatura PE/Windows válida."); }
            runtime
        }
        HomeProjectCard::LarpMoreBetter | HomeProjectCard::VictoryBogdy => {
            let name=source.file_name().and_then(|s|s.to_str()).context("RA-PORT")?;
            let tag=if project==HomeProjectCard::VictoryBogdy {"v3.1.0"}else{"v0.8.1"};
            let pin=pinned_upstream_asset_sha256(project,tag,name).context("RA-PORT-PACKAGE")?;
            anyhow::ensure!(sha256_file(source)?==pin,"RA-INTEGRITY-FAILED · {name}");
            extract_zip_safe(source,&destination)?;
            direct_ports::runtime(project,&destination)?
        }
        _ => bail!("Projeto inválido para instalação standalone."),
    };

    let record = ExternalEngineInstallation {
        project,
        gpu: Some(gpu),
        version: release.map(str::to_owned).unwrap_or_else(|| format!("Pacote local · {}", source.file_name().unwrap_or_else(|| std::ffi::OsStr::new("motor")).to_string_lossy())),
        path: destination.clone(),
        executable: executable.clone(),
        installed_at,
        game_dir: None,
        game_executable: None,
        linked: false,
    };
    install_step(tx, InstallStage::EngineFiles, true);
    #[cfg(not(test))]
    integrations::runtimes::prepare(project, &executable, gpu, &storage_layout::engine_dir(root, "logs", &record, gpu), root, Some(tx))?;
    if !direct { pending.commit(); return Ok(record); }
    let relative=record.executable.strip_prefix(&destination)?.to_owned();
    let mut record=record;
    record.path=install_parent.join(destination.file_name().context("RA-PORT")?);
    record.executable=record.path.join(relative);
    let created=!install_parent.exists();
    fs::create_dir_all(&install_parent)?;
    if let Err(error)=fs::rename(&destination,&record.path){
        if created {let _=fs::remove_dir(&install_parent);}
        return Err(error.into());
    }
    pending.commit();
    Ok(record)
}

/// Compara componentes de caminho segundo as regras do sistema operacional.
/// No Windows, caminhos válidos podem aparecer com capitalização diferente.
fn path_component_eq_os(left: &std::ffi::OsStr, right: &std::ffi::OsStr) -> bool {
    #[cfg(windows)]
    { left.to_string_lossy().eq_ignore_ascii_case(&right.to_string_lossy()) }
    #[cfg(not(windows))]
    { left == right }
}

fn path_is_within_os_semantics(path: &Path, base: &Path) -> bool {
    let path_parts: Vec<_> = path.components().collect();
    let base_parts: Vec<_> = base.components().collect();
    path_parts.len() >= base_parts.len()
        && path_parts.iter().zip(base_parts.iter()).all(|(actual, expected)| {
            path_component_eq_os(actual.as_os_str(), expected.as_os_str())
        })
}

fn external_engine_manifest_matches(record: &ExternalEngineInstallation, target: &Path) -> bool {
    let manifest_path = target.join("runnerauto-engine.json");
    let Ok(bytes) = fs::read(manifest_path) else { return false; };
    let Ok(manifest) = serde_json::from_slice::<ExternalEngineInstallation>(&bytes) else { return false; };
    if manifest.project != record.project || manifest.version != record.version || manifest.linked {
        return false;
    }
    let saved_path = fs::canonicalize(&manifest.path).unwrap_or(manifest.path);
    if !path_is_within_os_semantics(&saved_path, target) || !path_is_within_os_semantics(target, &saved_path) {
        return false;
    }
    let saved_executable = fs::canonicalize(&manifest.executable).unwrap_or(manifest.executable);
    let current_executable = fs::canonicalize(&record.executable).unwrap_or_else(|_| record.executable.clone());
    path_is_within_os_semantics(&saved_executable, &current_executable)
        && path_is_within_os_semantics(&current_executable, &saved_executable)
}

fn uninstall_external_engine_installation(record: &ExternalEngineInstallation, root: &Path, options: removal::Options) -> Result<PathBuf> {
    // Uma instalação vinculada pertence ao usuário; desinstalar no RunnerAuto significa só desvincular.
    if record.linked { return Ok(record.path.clone()); }

    // Registro órfão: a pasta já foi apagada; a UI pode remover apenas o registro salvo.
    let metadata = match fs::symlink_metadata(&record.path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(record.path.clone()),
        Err(error) => return Err(error).with_context(|| format!("Não foi possível verificar {}", record.path.display())),
        Ok(metadata) => metadata,
    };
    if metadata.file_type().is_symlink() {
        bail!("Por segurança, o RunnerAuto não remove uma instalação apontada por link simbólico.");
    }
    if !metadata.is_dir() {
        bail!("O caminho registrado para o projeto não é uma pasta. Nenhum arquivo foi removido.");
    }

    let target = fs::canonicalize(&record.path).context("Não foi possível resolver a pasta desta instalação.")?;

    // A remoção não depende da matriz de GPU usada para instalar/executar o port. Isso é
    // especialmente importante para VODKA: uma cópia AMD experimental/legada deve continuar
    // removível mesmo que a versão atual do RunnerAuto não ofereça instalação AMD.
    // A estrutura real ports/<GPU>/<PORT>/<versão> é validada separadamente.
    let ports_root = target.ancestors().skip(1)
        .find(|ancestor| ancestor.file_name().is_some_and(|name| path_component_eq_os(name, std::ffi::OsStr::new("Ports"))))
        .map(Path::to_path_buf)
        .context("Por segurança, só é permitido remover instalações dentro de uma pasta de projetos gerenciada.")?;
    let relative = target.strip_prefix(&ports_root)
        .context("Não foi possível validar a estrutura da instalação.")?;
    let relative=if cfg!(target_os="linux") && PROTON_PORTS.contains(&record.project){relative.strip_prefix("Linux").unwrap_or(relative)}else{relative};
    let parts: Vec<_> = relative.components().collect();
    if parts.len() != 3 || parts[2].as_os_str().to_string_lossy().eq_ignore_ascii_case("SDK") || !path_component_eq_os(parts[1].as_os_str(), std::ffi::OsStr::new(
        record.project.engine_slug().context("Projeto não é um motor CLI externo.")?
    )) {
        bail!("A estrutura da instalação não corresponde ao projeto registrado. Nenhum arquivo foi removido.");
    }
    let path_gpu = if path_component_eq_os(parts[0].as_os_str(), std::ffi::OsStr::new("AMD")) {
        GpuVendor::Amd
    } else if path_component_eq_os(parts[0].as_os_str(), std::ffi::OsStr::new("NVIDIA")) {
        GpuVendor::Nvidia
    } else if path_component_eq_os(parts[0].as_os_str(), std::ffi::OsStr::new("Intel")) {
        GpuVendor::Intel
    } else {
        bail!("O grupo de GPU na pasta de instalação não é reconhecido. Nenhum arquivo foi removido.");
    };
    if record.gpu.is_some_and(|saved_gpu| saved_gpu != GpuVendor::Unknown && saved_gpu != path_gpu) {
        bail!("A GPU salva no registro não corresponde à pasta da instalação. Nenhum arquivo foi removido.");
    }

    // Se a raiz atual foi alterada, só removemos um diretório que traga um manifesto
    // válido do próprio RunnerAuto. Nunca inferimos propriedade apenas pelo nome da pasta.
    let configured_ports = fs::canonicalize(root.join("Ports")).ok();
    let under_configured_root = configured_ports.as_ref()
        .is_some_and(|ports| path_is_within_os_semantics(&target, ports));
    if !under_configured_root && !external_engine_manifest_matches(record, &target) {
        bail!("A instalação está fora da pasta raiz configurada e não possui um manifesto válido do RunnerAuto. Nenhum arquivo foi removido.");
    }

    let install = external_engine_as_installation(record,root);
    removal::prepare_cache(&install,options.clear_cache)?;
    if matches!(record.project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) {
        sdk_cache::prepare_removal(&target,path_gpu,options.remove_sdk)?;
    }
    fs::remove_dir_all(&target).with_context(|| format!("Não foi possível remover {}", target.display()))?;
    let parent = target.parent().context("RA-ENGINE-REMOVE-001")?;
    if fs::read_dir(parent)?.next().is_none() { fs::remove_dir(parent)?; }
    Ok(record.path.clone())
}

fn engine_release_supported_for_gpu(project: HomeProjectCard, gpu: GpuVendor, release: &GithubRelease) -> bool {
    if project == HomeProjectCard::LarpMoreBetter {
        return gpu != GpuVendor::Unknown && !release.prerelease && release.tag_name == "v0.8.1";
    }
    if project == HomeProjectCard::VictoryBogdy {
        return gpu == GpuVendor::Amd && !release.prerelease && release.tag_name == "v3.1.0";
    }
    if project==HomeProjectCard::StivenLvdk {
        return project_registry::supports_gpu(project,gpu) && release_version_triplet(&release.tag_name).is_some_and(|v|v>=(3,9,0));
    }
    if project == HomeProjectCard::VodkaRdna { return gpu == GpuVendor::Amd; }
    if project != HomeProjectCard::Vodka { return true; }
    match gpu {
        GpuVendor::Nvidia => true,
        // O upstream só declara suporte Radeon a partir de v0.7.0 e o classifica
        // como experimental. Não permitir RC/pré-release no caminho AMD.
        GpuVendor::Amd => !release.prerelease && release_version_triplet(&release.tag_name)
            .is_some_and(|version| version >= (0, 7, 0)),
        GpuVendor::Intel => !release.prerelease && release_version_triplet(&release.tag_name).is_some_and(|version| version >= (0, 7, 6)),
        GpuVendor::Unknown => false,
    }
}

fn release_version_triplet(tag: &str) -> Option<(u64, u64, u64)> {
    let version = tag.trim().trim_start_matches(|ch| ch == 'v' || ch == 'V');
    let core = version.split(|ch| ch == '-' || ch == '+').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// O VODKA só documenta o caminho Radeon a partir de RDNA 2. Identificamos gerações
/// explícitas nos nomes retornados pelo Windows; nome genérico/sem modelo não é presumido.
fn vodka_amd_gpu_is_rdna2_plus(names: &[String]) -> bool {
    names.iter().any(|name| {
        let lower = name.to_ascii_lowercase();
        let compact = lower.replace('-', " ");
        if compact.contains("rx 6000") || compact.contains("rx 6")
            || compact.contains("rx 7000") || compact.contains("rx 7")
            || compact.contains("rx 9000") || compact.contains("rx 9")
        {
            return true;
        }
        ["680m", "740m", "760m", "780m", "790m", "840m", "860m", "870m", "880m", "890m"]
            .iter().any(|model| compact.contains(model))
    })
}
fn engine_release_installable(project: HomeProjectCard, gpu: GpuVendor, release: &GithubRelease) -> bool {
    // JAXE integration is AMD-only; explicitly NVIDIA-labelled historical builds are view-only.
    let nvidia_jaxe = project == HomeProjectCard::Jaxe && [release.tag_name.as_str(), release.name.as_deref().unwrap_or("")].iter().any(|text| {
        let text = text.to_ascii_lowercase();
        text.contains("(nvidia)") || text.contains("nvidia-only") || text.contains("-nvidia")
    });
    !nvidia_jaxe && project_registry::supports_gpu(project, gpu)
        && engine_release_supported_for_gpu(project, gpu, release)
        && engine_asset(project, release).is_some()
}

fn engine_asset(project: HomeProjectCard, release: &GithubRelease) -> Option<&GithubAsset> {
    release.assets.iter().find(|asset| project_registry::package_name_matches(project, &asset.name))
}

/// Look up alternatives by release tag and asset identity instead of rewriting arbitrary URLs.
fn alternate_engine_releases(client: &Client, project: HomeProjectCard, release: &GithubRelease, original: &GithubAsset, errors: &mut Vec<String>) -> Vec<(GithubRelease, GithubAsset)> {
    let repo = project.repository();
    let mut sources = Vec::new();
    if project != HomeProjectCard::Jaxe {
        let mut url = reqwest::Url::parse(&format!("{}/{}/releases/tags", GITHUB_API, repo)).expect("configured GitHub repository");
        if let Ok(mut segments) = url.path_segments_mut() { segments.push(&release.tag_name); }
        sources.push(client.get(url).header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send().and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.json::<GithubRelease>())
            .map(|r| vec![r]).map_err(anyhow::Error::from));
    }
    for url in forgejo_release_sources(repo) {
        sources.push(fetch_forgejo_releases(client, url, repo));
    }
    let mut candidates = Vec::new();
    let mut seen = HashSet::from([original.browser_download_url.clone()]);
    for source in sources {
        match source {
            Ok(releases) => {
                for candidate in releases {
                    if let Some(asset) = same_engine_asset(project, release, original, &candidate) {
                        if seen.insert(asset.browser_download_url.clone()) {
                            candidates.push((candidate.clone(), asset.clone()));
                        }
                    }
                }
            }
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    candidates
}

fn same_engine_asset<'a>(project: HomeProjectCard, release: &GithubRelease, original: &GithubAsset, candidate: &'a GithubRelease) -> Option<&'a GithubAsset> {
    if candidate.tag_name != release.tag_name { return None; }
    let asset = engine_asset(project, candidate)?;
    if !asset.name.eq_ignore_ascii_case(&original.name) { return None; }
    if original.size != 0 && asset.size != 0 && original.size != asset.size { return None; }
    if let (Some(a), Some(b)) = (original.digest.as_deref().and_then(normalize_sha256), asset.digest.as_deref().and_then(normalize_sha256)) {
        if a != b { return None; }
    }
    Some(asset)
}

/// Baixa o pacote para `Download\ports\<motor>\<versão>` (o arquivo é mantido) e instala.
fn download_and_install_engine(
    project: HomeProjectCard,
    release: &GithubRelease,
    root: &Path,
    gpu: GpuVendor,
    previous: Option<&ExternalEngineInstallation>,
    auto_sha256: bool,
    tx: &Sender<WorkerEvent>,
) -> Result<ExternalEngineInstallation> {
    ensure_runnerauto_layout(root)?;
    let group = external_engine_gpu_group(project, gpu)?;
    if !engine_release_installable(project, gpu, release) { bail!("Release is not supported by this integration or GPU"); }
    let mut effective_release = release.clone();
    let mut asset = engine_asset(project, &effective_release)
        .context("Esta release não tem o pacote do motor.")?.clone();
    let tag: String = release.tag_name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' { ch } else { '_' })
        .collect();
    let folder = root.join("Download").join("ports").join(group).join(project.engine_slug().context("Motor inválido.")?).join(tag);
    fs::create_dir_all(&folder)?;
    if Path::new(&asset.name).file_name().and_then(|name| name.to_str()) != Some(asset.name.as_str()) || asset.name.contains(['/', '\\']) {
        bail!("Nome de pacote inválido.");
    }
    let target = folder.join(&asset.name);
    install_step(tx, InstallStage::Download, false);
    if project==HomeProjectCard::VictoryBogdy { direct_ports::download(&target,tx)?; } else if let Err(primary_error) = download_asset(&asset, &target, tx) {
        if primary_error.to_string().starts_with("RA-INTEGRITY-FAILED") || declared_sha256(&asset).is_err(){return Err(primary_error)}
        let client = release_client()?;
        let mut errors = vec![format!("{}: {primary_error:#}", asset.browser_download_url)];
        let candidates = alternate_engine_releases(&client, project, release, &asset, &mut errors);
        let mut recovered = false;
        for (candidate, alternate) in candidates {
            match download_asset(&alternate, &target, tx) {
                Ok(()) => {
                    effective_release = candidate;
                    let original_digest = asset.digest.clone();
                    asset = alternate;
                    if asset.digest.as_deref().and_then(normalize_sha256).is_none() { asset.digest = original_digest; }
                    recovered = true;
                    let _ = tx.send(WorkerEvent::Status(format!("{}: pacote da mesma versão obtido pela origem alternativa.", project.label())));
                    break;
                }
                Err(error) => errors.push(format!("{}: {error:#}", alternate.browser_download_url)),
            }
        }
        if !recovered {
            bail!("{}: nenhuma origem disponível para a mesma versão {}. {}. Atualize VERSÕES ou use o pacote oficial local.", project.label(), release.tag_name, errors.join("; "));
        }
    }
    install_step(tx, InstallStage::Download, true);
    let mut checksum_sources = release.assets.clone();
    checksum_sources.extend(effective_release.assets.iter().cloned());
    let mut verified_sha256 = match verify_release_asset_sha256(&asset, &checksum_sources, &target, &folder, auto_sha256, tx) {
        Ok(hash) => hash,
        Err(error) => {
            // Um pacote com hash divergente não deve permanecer como download utilizável.
            let _ = fs::remove_file(&target);
            return Err(error);
        }
    };
    if let Some(pinned) = pinned_upstream_asset_sha256(project, &effective_release.tag_name, &asset.name) {
        let actual = sha256_file(&target)?;
        if actual != pinned {
            let _ = fs::remove_file(&target);
            bail!("RA-INTEGRITY-FAILED\nO SHA-256 do artefato publicado não corresponde ao hash fixado pelo RunnerAuto.\nPacote: {}\nSHA-256 oficial: {}\nSHA-256 calculado: {}", asset.name, pinned, actual);
        }
        if let Some(api_hash) = verified_sha256.as_ref() {
            anyhow::ensure!(api_hash == &actual, "RA-SHA256-CONFLICT · {}", asset.name);
        }
        verified_sha256 = Some(actual);
        let _ = tx.send(WorkerEvent::ChecksumNotice("SHA-256 verified for {file}.", asset.name.to_owned(), String::new(), false));
    }
    if verified_sha256.is_some() { install_step(tx, InstallStage::Integrity, true); }
    let parent = external_engine_install_parent(root,project,gpu)?;
    let _cleanup = direct_ports::EmptyParent::new(&parent);
    let mut record = install_external_engine_package(project, &target, root, gpu, Some(&effective_release.tag_name), tx)?;
    let pending = PendingEngineDirectory::new(record.path.clone());
    if project == HomeProjectCard::MiniXs { ensure_minixs_runtime(&record, tx)?; }
    install_step(tx, InstallStage::Finalize, false);
    if project == HomeProjectCard::Jaxe {
        if let Some(old) = previous.filter(|old| old.project == HomeProjectCard::Jaxe) {
            preserve_jaxe_user_files(&old.path, &record.path)?;
        }
    }
    record.version = effective_release.tag_name.clone();
    if let Some(hash) = verified_sha256 {
        write_integrity_receipt(&record.path, &asset.browser_download_url, &effective_release.tag_name, &asset.name, &hash)?;
    } else {
        clear_integrity_receipt(&record.path);
    }
    let record = engine_replace::publish_with_recovery(record, previous, Some(tx))?;
    pending.commit();
    install_step(tx, InstallStage::Finalize, true);
    Ok(record)
}

fn copy_directory_overlay(source: &Path, destination: &Path) -> Result<()> {
    if !source.is_dir() { return Ok(()); }
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source).with_context(|| format!("Não foi possível ler {}.", source.display()))? {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_directory_overlay(&source_path, &destination_path)?;
        } else if kind.is_file() {
            if let Some(parent) = destination_path.parent() { fs::create_dir_all(parent)?; }
            fs::copy(&source_path, &destination_path).with_context(|| format!("Não foi possível preservar {}.", source_path.display()))?;
        }
    }
    Ok(())
}

/// O README/release JAXE solicita preservar settings, data, cache, logs e ultrawide entre updates.
fn preserve_jaxe_user_files(previous: &Path, current: &Path) -> Result<()> {
    if !previous.is_dir() || !current.is_dir() { return Ok(()); }
    let ini = previous.join("jaxe.ini");
    if ini.is_file() {
        fs::copy(&ini, current.join("jaxe.ini"))
            .with_context(|| format!("Não foi possível preservar {}.", ini.display()))?;
    }
    for folder in ["data", "cache", "logs", "ultrawide"] {
        let source = previous.join(folder);
        if source.is_dir() {
            copy_directory_overlay(&source, &current.join(folder))?;
        }
    }
    Ok(())
}

fn default_install_root() -> PathBuf {
    if cfg!(target_os = "windows") {
        PathBuf::from(r"C:\Games\RunnerAuto")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join("Games").join("RunnerAuto")
    } else {
        PathBuf::from("Games/RunnerAuto")
    }
}

/// Migra instalações antigas para a estrutura agrupada por GPU:
/// - MiniXS: `ports/AMD/MiniXS` ou `ports/NVIDIA/MiniXS`;
/// - VODKA: `ports/AMD/VODKA` (Radeon RDNA2+ experimental) ou `ports/NVIDIA/VODKA`;
/// - JAXE: `ports/AMD/JAXE`;
/// - LARP: `ports/AMD/<instalação>` ou `ports/NVIDIA/<instalação>`;
/// - downloads CLI: `Download/ports/<GPU>/<motor>`.
/// Manifestos e registros persistidos são regravados com os caminhos novos.
fn migrate_legacy_port_layout(
    root: &Path,
    larp_records: &mut [Installation],
    engine_records: &mut [ExternalEngineInstallation],
    detected_gpu: GpuVendor,
) -> Result<()> {
    storage_layout::capitalize(root)?;
    let ports_root = root.join("Ports");
    fs::create_dir_all(&ports_root)?;
    let mut remaps: Vec<(PathBuf, PathBuf)> = Vec::new();

    // Migra o layout legado Engines/<motor>/<versão>.
    let legacy_engines = root.join("Engines");
    migrate_engine_container_children(&legacy_engines, &ports_root, detected_gpu, &mut remaps)?;

    // Migra o layout anterior ports/<motor>/<versão> para ports/<GPU>/<motor>/<versão>.
    for engine_root in [ports_root.join("MiniXS"), ports_root.join("VODKA"), ports_root.join("VODKA-RDNA"), ports_root.join("Sherex-AMD"), ports_root.join("JAXE"), ports_root.join("Project-Kovak"), ports_root.join("SHADDER"), ports_root.join("LarpMoreBetter"), ports_root.join("Victory-Bogdy")] {
        migrate_one_engine_container(&engine_root, &ports_root, detected_gpu, &mut remaps)?;
    }

    // Organiza downloads CLI antigos que ainda não possuíam a categoria de GPU.
    let old_download_ports = root.join("Download").join("ports");
    if old_download_ports.is_dir() {
        for (slug, project) in [("MiniXS", HomeProjectCard::MiniXs), ("VODKA", HomeProjectCard::Vodka), ("VODKA-RDNA", HomeProjectCard::VodkaRdna), ("Sherex-AMD", HomeProjectCard::SherexAmd), ("JAXE", HomeProjectCard::Jaxe), ("Project-Kovak", HomeProjectCard::ProjectKovak), ("SHADDER", HomeProjectCard::Shadder), ("LarpMoreBetter", HomeProjectCard::LarpMoreBetter), ("Victory-Bogdy", HomeProjectCard::VictoryBogdy)] {
            let old = old_download_ports.join(slug);
            if !old.is_dir() { continue; }
            let gpu = match project {
                HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
                HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => detected_gpu,
                HomeProjectCard::Vodka => GpuVendor::Nvidia,
                HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
                HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
                _ => continue,
            };
            let group = external_engine_gpu_group(project, gpu)?;
            let target = old_download_ports.join(group).join(slug);
            migrate_directory_children(&old, &target, &mut remaps)?;
        }
    }

    // Downloads legados sem GPU: só mover quando a instalação registrada identifica
    // inequivocamente o fabricante para a mesma release.
    for record in larp_records.iter() {
        let old = old_download_ports.join(record.project.slug()).join(ops::safe_filename(&record.version));
        let target = storage_layout::release_dir(&root.join("Download"), "ports", record.gpu, record.project.slug(), &record.version);
        let unique = larp_records.iter().filter(|r| r.project == record.project && r.version == record.version).all(|r| r.gpu == record.gpu);
        if unique && record.gpu != GpuVendor::Unknown && old.is_dir() && !target.exists() {
            if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
            fs::rename(&old, &target)?;
        }
    }

    // Distribuições LARP antigas instaladas diretamente na raiz RunnerAuto.
    let root_entries: Vec<_> = fs::read_dir(root)
        .with_context(|| format!("Não foi possível ler {}", root.display()))?
        .filter_map(|item| item.ok())
        .collect();
    for entry in root_entries {
        let source = entry.path();
        let name = entry.file_name();
        if !source.is_dir() || !is_larp_port_directory_name(&name.to_string_lossy()) {
            continue;
        }
        let target_parent = larp_gpu_parent(&ports_root, &name.to_string_lossy());
        fs::create_dir_all(&target_parent)?;
        let desired = target_parent.join(&name);
        let target = if desired.exists() {
            unique_migration_destination(&target_parent, &name)
        } else { desired };
        fs::rename(&source, &target).with_context(|| format!(
            "Não foi possível mover a distribuição {} para {}", source.display(), target.display()
        ))?;
        remaps.push((source, target));
    }

    // Distribuições LARP que estavam diretamente em ports/ também são separadas por GPU.
    let port_entries: Vec<_> = fs::read_dir(&ports_root)
        .with_context(|| format!("Não foi possível ler {}", ports_root.display()))?
        .filter_map(|item| item.ok())
        .collect();
    for entry in port_entries {
        let source = entry.path();
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        if !source.is_dir() || !is_larp_port_directory_name(&name_text) {
            continue;
        }
        let Some(group) = larp_gpu_group(&name_text) else { continue; };
        let target_parent = ports_root.join(group);
        fs::create_dir_all(&target_parent)?;
        let desired = target_parent.join(&name);
        let target = if desired.exists() {
            unique_migration_destination(&target_parent, &name)
        } else { desired };
        fs::rename(&source, &target).with_context(|| format!(
            "Não foi possível organizar a distribuição {} em {}", source.display(), target.display()
        ))?;
        remaps.push((source, target));
    }

    // O caminho mais específico prevalece, para remaps de versões dentro de Engines/ports.
    let remap_path = |path: &Path| -> PathBuf {
        let normalized = storage_layout::remap(root,path);
        let path=normalized.as_path();
        let best = remaps.iter()
            .filter(|(from, _)| path.starts_with(from))
            .max_by_key(|(from, _)| from.components().count());
        if let Some((from, to)) = best {
            path.strip_prefix(from).map(|relative| to.join(relative)).unwrap_or_else(|_| path.to_path_buf())
        } else { path.to_path_buf() }
    };

    for record in larp_records.iter_mut() {
        record.path = remap_path(&record.path);
        if record.path.starts_with(&ports_root) && record.path.is_dir() {
            ops::write_marker(record);
        }
    }
    for record in engine_records.iter_mut() {
        record.path = remap_path(&record.path);
        record.executable = remap_path(&record.executable);
        if record.gpu.is_none() {
            record.gpu = external_engine_record_gpu(record).or_else(|| match record.project {
                HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => Some(detected_gpu),
                HomeProjectCard::Vodka => Some(GpuVendor::Nvidia),
                HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => Some(GpuVendor::Amd),
                HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => Some(detected_gpu),
                HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => Some(detected_gpu),
                _ => None,
            });
        }
        if record.path.starts_with(&ports_root) {
            let manifest = record.path.join("runnerauto-engine.json");
            fs::write(&manifest, serde_json::to_vec_pretty(record)?)
                .with_context(|| format!("Não foi possível atualizar o manifesto {}", manifest.display()))?;
        }
    }

    // Atualiza manifestos de todas as versões externas, inclusive as não selecionadas no app.
    for entry in WalkDir::new(&ports_root).follow_links(false).into_iter().filter_map(|item| item.ok()) {
        if !entry.file_type().is_file() || !entry.file_name().to_string_lossy().eq_ignore_ascii_case("runnerauto-engine.json") { continue; }
        let manifest = entry.path();
        let Ok(bytes) = fs::read(manifest) else { continue; };
        let Ok(mut record) = serde_json::from_slice::<ExternalEngineInstallation>(&bytes) else { continue; };
        record.path = remap_path(&record.path);
        record.executable = remap_path(&record.executable);
        if record.gpu.is_none() {
            record.gpu = external_engine_record_gpu(&record).or_else(|| match record.project {
                HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => Some(detected_gpu),
                HomeProjectCard::Vodka => Some(GpuVendor::Nvidia),
                HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => Some(GpuVendor::Amd),
                HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => Some(detected_gpu),
                HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => Some(detected_gpu),
                _ => None,
            });
        }
        fs::write(manifest, serde_json::to_vec_pretty(&record)?)?;
    }
    Ok(())
}

/// Move as pastas de versão de um container legado sem sobrescrever destinos existentes.
fn migrate_engine_container_children(
    legacy_root: &Path,
    ports_root: &Path,
    detected_gpu: GpuVendor,
    remaps: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<()> {
    if !legacy_root.is_dir() { return Ok(()); }
    for entry in fs::read_dir(legacy_root)
        .with_context(|| format!("Não foi possível ler {}", legacy_root.display()))?
    {
        let entry = entry?;
        let source = entry.path();
        if !source.is_dir() { continue; }
        let slug = entry.file_name().to_string_lossy().to_string();
        let project = if slug.eq_ignore_ascii_case("MiniXS") {
            HomeProjectCard::MiniXs
        } else if slug.eq_ignore_ascii_case("VODKA") {
            HomeProjectCard::Vodka
        } else if slug.eq_ignore_ascii_case("VODKA-RDNA") { HomeProjectCard::VodkaRdna
        } else if slug.eq_ignore_ascii_case("Sherex-AMD") {
            HomeProjectCard::SherexAmd
        } else if slug.eq_ignore_ascii_case("JAXE") {
            HomeProjectCard::Jaxe
        } else {
            let target = ports_root.join(&slug);
            migrate_directory_children(&source, &target, remaps)?;
            continue;
        };
        let gpu = match project {
            HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
            HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => detected_gpu,
            HomeProjectCard::Vodka => GpuVendor::Nvidia,
            HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
            _ => {
                let target = ports_root.join(&slug);
                migrate_directory_children(&source, &target, remaps)?;
                continue;
            }
        };
        let group = external_engine_gpu_group(project, gpu)?;
        let target = ports_root.join(group).join(project.engine_slug().expect("motor CLI possui pasta própria"));
        migrate_directory_children(&source, &target, remaps)?;
    }
    let _ = fs::remove_dir(legacy_root);
    Ok(())
}

fn migrate_one_engine_container(
    source: &Path,
    ports_root: &Path,
    detected_gpu: GpuVendor,
    remaps: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<()> {
    if !source.is_dir() { return Ok(()); }
    let slug = source.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let project = if slug.eq_ignore_ascii_case("MiniXS") {
        HomeProjectCard::MiniXs
    } else if slug.eq_ignore_ascii_case("VODKA") {
        HomeProjectCard::Vodka
    } else if slug.eq_ignore_ascii_case("VODKA-RDNA") { HomeProjectCard::VodkaRdna
        } else if slug.eq_ignore_ascii_case("Sherex-AMD") {
        HomeProjectCard::SherexAmd
    } else if slug.eq_ignore_ascii_case("JAXE") {
        HomeProjectCard::Jaxe
    } else { return Ok(()); };
    let gpu = match project {
        HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
        HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => detected_gpu,
        HomeProjectCard::Vodka => GpuVendor::Nvidia,
        HomeProjectCard::VodkaRdna | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
        _ => return Ok(()),
    };
    let group = external_engine_gpu_group(project, gpu)?;
    let target = ports_root.join(group).join(project.engine_slug().expect("motor CLI possui pasta própria"));
    migrate_directory_children(source, &target, remaps)
}

fn migrate_directory_children(source: &Path, target: &Path, remaps: &mut Vec<(PathBuf, PathBuf)>) -> Result<()> {
    if !source.is_dir() { return Ok(()); }
    let children: Vec<_> = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    if children.is_empty() { let _ = fs::remove_dir(source); return Ok(()); }
    fs::create_dir_all(target)?;
    for child in children {
        let child_source = child.path();
        let child_name = child.file_name();
        let desired = target.join(&child_name);
        let destination = if desired.exists() {
            unique_migration_destination(target, &child_name)
        } else { desired };
        fs::rename(&child_source, &destination).with_context(|| format!(
            "Não foi possível mover {} para {}", child_source.display(), destination.display()
        ))?;
        remaps.push((child_source, destination));
    }
    let _ = fs::remove_dir(source);
    Ok(())
}

/// Extrai os três campos do nome do port. Também reconhece nomes `-legacy-N` produzidos
/// por migrações anteriores, para que possam ser organizados sem deixar instalações para trás.
fn larp_port_name_parts(name: &str) -> Option<(&str, &str, &str)> {
    let parts: Vec<&str> = name.split('-').collect();
    match parts.len() {
        3 => Some((parts[0], parts[1], parts[2])),
        5 if parts[3] == "legacy" && !parts[4].is_empty() && parts[4].chars().all(|ch| ch.is_ascii_digit()) => {
            Some((parts[0], parts[1], parts[2]))
        }
        _ => None,
    }
}

/// Reconhece nomes emitidos pelo catálogo: `<slug>-<sistema>-<GPU>`.
fn is_larp_port_directory_name(name: &str) -> bool {
    let Some((project, platform, gpu)) = larp_port_name_parts(name) else { return false; };
    let known_project = matches!(project, "LarpAMD" | "LarpCity" | "LarpCityNeo");
    let known_platform = matches!(platform, "Windows" | "Linux");
    let known_gpu = matches!(gpu, "AMD" | "NVIDIA" | "Intel" | "GPU");
    known_project && known_platform && known_gpu
}

/// Retorna a categoria AMD/NVIDIA; instalações Intel/GPU permanecem diretamente em ports/.
fn larp_gpu_group(name: &str) -> Option<&'static str> {
    let (_, _, gpu) = larp_port_name_parts(name)?;
    match gpu {
        "AMD" => Some("AMD"),
        "NVIDIA" => Some("NVIDIA"),
        _ => None,
    }
}

fn larp_gpu_parent(ports_root: &Path, name: &str) -> PathBuf {
    larp_gpu_group(name)
        .map(|group| ports_root.join(group))
        .unwrap_or_else(|| ports_root.to_path_buf())
}

fn unique_migration_destination(parent: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let base = name.to_string_lossy();
    for index in 1u32..=9999 {
        let candidate = parent.join(format!("{}-legacy-{}", base, index));
        if !candidate.exists() { return candidate; }
    }
    parent.join(format!("{}-legacy-{}", base, std::process::id()))
}

/// Cria a estrutura fixa gerenciada pelo RunnerAuto no diretório escolhido pelo usuário.
/// Todos os projetos instalados ficam em `Ports`; downloads, cache, logs e backups têm pastas próprias.
fn ensure_runnerauto_layout(root: &Path) -> Result<()> {
    storage_layout::capitalize(root)?;
    for folder in ["Logs", "Ports", "Download", "Download/ports", "Data", "Cache"] {
        fs::create_dir_all(root.join(folder))
            .with_context(|| format!("Não foi possível preparar a pasta {}", root.join(folder).display()))?;
    }
    storage_layout::prepare_backups(root)
}

/// Remove somente os diretórios vazios que versões anteriores criavam antecipadamente.
/// Nunca remove arquivos, releases, SDKs ou árvores recursivamente.
fn prune_legacy_empty_project_folders(root: &Path) {
    for category in ["Ports", "Download/ports"] {
        for (gpu, projects) in [("AMD", &["MiniXS", "VODKA", "Sherex-AMD"][..]),
                                ("NVIDIA", &["MiniXS", "VODKA"][..])] {
            let group = root.join(category).join(gpu);
            // Não atravessar links simbólicos ou junctions de diretórios.
            if !is_plain_layout_directory(&root.join(category)) || !is_plain_layout_directory(&group) { continue; }
            if category == "Download/ports" && !is_plain_layout_directory(&root.join("Download")) { continue; }
            for project in projects {
                let path = group.join(project);
                if is_plain_layout_directory(&path) { let _ = fs::remove_dir(&path); }
            }
            let _ = fs::remove_dir(&group);
        }
    }
}

fn is_plain_layout_directory(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else { return false; };
    if !metadata.is_dir() || metadata.file_type().is_symlink() { return false; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 { return false; }
    }
    true
}

#[cfg(test)]
#[test]
fn layout_is_lazy_and_pruning_preserves_content() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    ensure_runnerauto_layout(root).unwrap();
    for category in ["Ports", "Download/ports", "Data", "Cache", "Logs", storage_layout::PRESET_BACKUPS, storage_layout::SAVE_BACKUPS] {
        assert_eq!(fs::read_dir(root.join(category)).unwrap().count(), 0);
    }
    let empty = root.join("Ports/AMD/MiniXS");
    let installed = root.join("Ports/AMD/VODKA/SDK");
    let download = root.join("Download/ports/NVIDIA/VODKA");
    fs::create_dir_all(&empty).unwrap();
    fs::create_dir_all(&installed).unwrap();
    fs::create_dir_all(&download).unwrap();
    fs::write(installed.join("keep.dll"), b"keep").unwrap();
    prune_legacy_empty_project_folders(root);
    assert!(!empty.exists());
    assert!(!download.exists());
    assert!(installed.join("keep.dll").is_file());
}

fn config_file() -> Option<PathBuf> {
    update_storage::config_path()
}

#[cfg(test)]
#[test]
fn sound_notifications_default_on_and_preserve_explicit_opt_out() {
    let config = UserConfig::default();
    assert!(config.sound_notifications);
    let mut json = serde_json::to_value(&config).unwrap();
    json.as_object_mut().unwrap().remove("sound_notifications");
    assert!(serde_json::from_value::<UserConfig>(json.clone()).unwrap().sound_notifications);
    json["sound_notifications"] = serde_json::Value::Bool(false);
    assert!(!serde_json::from_value::<UserConfig>(json).unwrap().sound_notifications);
}

fn load_config() -> UserConfig {
    let Some(path) = config_file() else { return UserConfig::default(); };
    // Never silently overwrite an unreadable/corrupt settings file with defaults.
    // A valid recent backup is preferred when the primary file is damaged.
    let read_primary = fs::read_to_string(&path)
        .and_then(|data| serde_json::from_str::<UserConfig>(&data)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error)));
    let mut config = match read_primary {
        Ok(config) => config,
        Err(error) => {
            if path.exists() {
                eprintln!("RunnerAuto: não foi possível ler configurações em {}: {error}", path.display());
            }
            let Some(parent) = path.parent() else { return UserConfig::default(); };
            let mut backups: Vec<PathBuf> = fs::read_dir(parent).ok().into_iter().flatten()
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|candidate| candidate.file_name().and_then(|n| n.to_str())
                    .map(|n| n.starts_with("settings.json.bundle-") && n.ends_with(".bak"))
                    .unwrap_or(false))
                .collect();
            backups.sort();
            let recovered = backups.into_iter().rev().find_map(|backup| {
                fs::read_to_string(&backup).ok()
                    .and_then(|data| serde_json::from_str::<UserConfig>(&data).ok())
            });
            // Do not write defaults or a recovered backup automatically: preserve evidence
            // of the original failure for manual recovery.
            let Some(mut config) = recovered else { return UserConfig::default(); };
            apply_console_default(&mut config);
            eprintln!("RunnerAuto: configuração recuperada de backup; arquivo principal preservado.");
            return config;
        }
    };
    let migrated_console = !config.console_default_applied;
    apply_console_default(&mut config);
    let previous_count = config.external_engine_installations.len();
    let stale_paths: HashSet<PathBuf> = config.external_engine_installations.iter()
        .filter(|record| record.project == HomeProjectCard::LegacyUnsupported)
        .map(|record| record.path.clone()).collect();
    config.external_engine_installations.retain(|record| record.project != HomeProjectCard::LegacyUnsupported);
    if config.active_engine_path.as_ref().map(|path| stale_paths.contains(path)).unwrap_or(false) {
        config.active_engine_path = None;
    }
    if migrated_console || config.external_engine_installations.len() != previous_count {
        save_config(&config);
    }
    config
}

const RELAUNCH_ARG: &str = "--relaunch";

/// Factory preferences. Everything that describes what is installed is kept.
fn factory_config(old: &UserConfig) -> UserConfig {
    let mut pengvin = old.pengvin.clone();
    pengvin.game_dir = None;
    UserConfig {
        pengvin,
        installations: old.installations.clone(),
        active_installation: old.active_installation.clone(),
        active_id: old.active_id.clone(),
        last_mode: old.last_mode.clone(),
        external_engine_installations: old.external_engine_installations.clone(),
        active_engine_path: old.active_engine_path.clone(),
        recovery_roots: old.recovery_roots.clone(),
        require_game_folder: true,
        ..UserConfig::default()
    }
}

#[test]
fn factory_config_keeps_projects_and_forces_the_wizard() {
    let mut old = UserConfig { setup_completed: true, game_root_dir: Some("/game".into()), sound_notifications: false, ..Default::default() };
    old.active_engine_path = Some("/ports/x".into());
    old.pengvin.executable = Some("/peng".into());
    old.pengvin.game_dir = Some("/game".into());
    let new = factory_config(&old);
    assert!(!new.setup_completed && new.require_game_folder && new.sound_notifications && new.show_port_cmd_windows == console_default());
    assert!(new.game_root_dir.is_none() && new.pengvin.game_dir.is_none());
    assert_eq!(new.active_engine_path, old.active_engine_path);
    assert_eq!(new.pengvin.executable, old.pengvin.executable);
}

fn console_default() -> bool { false }

fn apply_console_default(config: &mut UserConfig) {
    if !config.console_default_applied {
        config.show_port_cmd_windows = console_default();
        config.console_default_applied = true;
    }
}

fn save_config(config: &UserConfig) {
    if let Err(error) = save_config_checked(config) {
        // Do not silently swallow I/O failures. The original configuration remains intact
        // and the diagnostic is visible in terminal/debug output.
        eprintln!("RunnerAuto: falha ao salvar configurações: {error:#}");
    }
}

/// Commit de settings.json usado pela importação em lote: escreve e sincroniza um temporário
/// no mesmo volume, preserva a versão anterior e só então publica o novo arquivo.
fn save_config_checked(config: &UserConfig) -> Result<()> {
    let destination = config_file().context("Não foi possível determinar o caminho de settings.json.")?;
    let parent = destination.parent().context("O caminho de settings.json não possui diretório pai.")?;
    // A damaged settings file must never be overwritten with defaults silently.
    if destination.is_file() {
        let current = fs::read_to_string(&destination)
            .with_context(|| format!("Não foi possível ler {} antes de salvar", destination.display()))?;
        serde_json::from_str::<UserConfig>(&current)
            .with_context(|| format!("Configuração existente inválida em {}; preserve o arquivo e restaure um backup antes de salvar", destination.display()))?;
    }
    fs::create_dir_all(parent).with_context(|| format!("Não foi possível criar {}", parent.display()))?;
    let bytes = serde_json::to_vec_pretty(config).context("Não foi possível serializar a configuração do RunnerAuto")?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S-%6f");
    let temporary = parent.join(format!(".settings.json.{}.{}.tmp", std::process::id(), stamp));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)
        .with_context(|| format!("Não foi possível criar o temporário {}", temporary.display()))?;
    let write_result = file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .with_context(|| format!("Não foi possível escrever/sincronizar {}", temporary.display()));
    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    let backup = if destination.is_file() {
        let backup = destination.with_extension(format!("json.bundle-{}.bak", stamp));
        if backup.exists() {
            let _ = fs::remove_file(&temporary);
            bail!("O backup de configuração já existe: {}", backup.display());
        }
        if let Err(error) = fs::rename(&destination, &backup) {
            let _ = fs::remove_file(&temporary);
            return Err(error).with_context(|| format!("Não foi possível preservar settings.json em {}", backup.display()));
        }
        Some(backup)
    } else {
        None
    };

    if let Err(error) = fs::rename(&temporary, &destination) {
        let _ = fs::remove_file(&temporary);
        if let Some(backup) = backup.as_ref() {
            if let Err(restore_error) = fs::rename(backup, &destination) {
                bail!("Falha ao publicar settings.json: {error}. A restauração de {} também falhou: {restore_error}", backup.display());
            }
        }
        return Err(error).with_context(|| format!("Não foi possível publicar {}", destination.display()));
    }
    #[cfg(target_os="linux")]
    {File::open(parent)?.sync_all()?;
     anyhow::ensure!(fs::read(&destination)?==bytes,"RA-WRITE-VERIFY {}",destination.display());}
    update_storage::prune_config(parent);
    Ok(())
}

impl GpuInfo {
    fn caps(&self) -> gpu_caps::GpuCaps {
        gpu_caps::GpuCaps::detect(self.vendor, &self.names)
    }
}

fn detect_gpu() -> GpuInfo {
    #[cfg(target_os = "windows")]
    let names: Vec<String> = {
        use std::mem::{size_of, zeroed};
        #[repr(C)]
        struct DisplayDeviceW {
            cb: u32,
            device_name: [u16; 32],
            device_string: [u16; 128],
            state_flags: u32,
            device_id: [u16; 128],
            device_key: [u16; 128],
        }
        #[link(name = "user32")]
        extern "system" {
            fn EnumDisplayDevicesW(device: *const u16, dev_num: u32, display_device: *mut DisplayDeviceW, flags: u32) -> i32;
        }
        let mut found = Vec::new();
        for index in 0..16u32 {
            let mut device: DisplayDeviceW = unsafe { zeroed() };
            device.cb = size_of::<DisplayDeviceW>() as u32;
            let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut device, 0) };
            if ok == 0 { break; }
            let name = String::from_utf16_lossy(&device.device_string).trim_end_matches('\0').trim().to_string();
            if !name.is_empty() && !found.iter().any(|v| v == &name) { found.push(name); }
        }
        found
    };
    #[cfg(target_os = "linux")]
    let names = linux_hardware::names();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let names: Vec<String> = Vec::new();

    let vendor = classify_gpu_names(&names);
    let mut names = names;
    prioritize_gpu_names(&mut names, vendor);
    GpuInfo { vendor, names }
}

/// Prioriza a GPU discreta quando coexistir com a integrada Intel. Se houver AMD e
/// NVIDIA simultaneamente, não escolhe arbitrariamente um pacote: deixa como Unknown
/// para que o filtro/instalador não recomende um binário errado.
fn classify_gpu_names(names: &[String]) -> GpuVendor {
    let joined = names.join(" ").to_ascii_lowercase();
    let has_nvidia = joined.contains("nvidia") || joined.contains("10de");
    let has_amd = joined.contains("amd") || joined.contains("radeon") || joined.contains("1002") || joined.contains("advanced micro devices");
    let has_intel = joined.contains("intel") || joined.contains("8086");

    match (has_nvidia, has_amd, has_intel) {
        (true, true, _) => GpuVendor::Unknown,
        (true, false, _) => GpuVendor::Nvidia,
        (false, true, _) => GpuVendor::Amd,
        (false, false, true) => GpuVendor::Intel,
        _ => GpuVendor::Unknown,
    }
}

/// Mantém a placa que determina o pacote na primeira posição da lista exibida no HUD.
fn prioritize_gpu_names(names: &mut [String], vendor: GpuVendor) {
    names.sort_by_key(|name| {
        let lower = name.to_ascii_lowercase();
        let preferred = match vendor {
            GpuVendor::Amd => lower.contains("amd") || lower.contains("radeon") || lower.contains("1002"),
            GpuVendor::Nvidia => lower.contains("nvidia") || lower.contains("10de"),
            GpuVendor::Intel => lower.contains("intel") || lower.contains("8086"),
            GpuVendor::Unknown => true,
        };
        !preferred
    });
}

fn fetch_releases(project: ProjectKind) -> Result<Vec<GithubRelease>> {
    port_manager::releases(port_manager::native_card(project), GpuVendor::Unknown)
}

/// Merge complete API catalogues by tag without mixing assets from different sources.
/// A usable runtime from a secondary source can replace a metadata-only entry.
fn merge_release_catalog(target: &mut Vec<GithubRelease>, incoming: Vec<GithubRelease>, eligible: &impl Fn(&GithubRelease) -> bool) {
    for release in incoming {
        if release.tag_name.trim().is_empty() { continue; }
        if let Some(existing) = target.iter_mut().find(|item| item.tag_name == release.tag_name) {
            if !eligible(existing) && eligible(&release) { *existing = release; }
        } else { target.push(release); }
    }
}

/// Page through API responses; keep earlier pages if a later page fails, recording a diagnostic warning.
fn fetch_paginated_releases(client: &Client, endpoint: &str, github: bool) -> Result<(Vec<GithubRelease>, Option<String>)> {
    let mut base = reqwest::Url::parse(endpoint)?;
    base.set_query(None);
    let mut all = Vec::new();
    let mut seen = HashSet::new();
    for page in 1..=50 {
        let mut url = base.clone();
        url.query_pairs_mut().append_pair(if github { "per_page" } else { "limit" }, if github { "100" } else { "50" }).append_pair("page", &page.to_string());
        let mut request = client.get(url).header(reqwest::header::ACCEPT, if github { "application/vnd.github+json" } else { "application/json" });
        if github { request = request.header("X-GitHub-Api-Version", "2022-11-28"); }
        let result = (|| -> Result<(Vec<GithubRelease>, bool)> {
            let response = request.timeout(Duration::from_secs(20)).send()?.error_for_status()?;
            let next = response.headers().get(reqwest::header::LINK).and_then(|value| value.to_str().ok())
                .is_some_and(|links| links.split(',').any(|part| part.contains("rel=\"next\"")));
            let entries: Vec<GithubRelease> = response.json()?;
            Ok((entries, next))
        })();
        let (entries, next) = match result {
            Ok(result) => result,
            Err(error) if !all.is_empty() => return Ok((all, Some(format!("Incomplete release history at {endpoint}, page {page}: {error:#}")))),
            Err(error) => return Err(error),
        };
        if entries.is_empty() { return Ok((all, None)); }
        let previous = all.len();
        for release in entries {
            if seen.insert(release.tag_name.clone()) { all.push(release); }
        }
        if all.len() == previous { return Ok((all, Some(format!("Repeated release page at {endpoint}, page {page}")))); }
        if github && !next { return Ok((all, None)); }
    }
    Ok((all, Some(format!("Release pagination safety limit reached at {endpoint}"))))
}

fn fetch_repo_catalog(repo: &str, eligible: &impl Fn(&GithubRelease) -> bool, mirror_first: bool, mirror_only: bool) -> Result<Vec<GithubRelease>> {
    let client = release_client()?;
    let mut errors = Vec::new();
    let mut all = Vec::new();
    let github_url = format!("{}/{}/releases", GITHUB_API, repo);
    let mut endpoints: Vec<(&str, bool)> = Vec::new();
    if !mirror_first && !mirror_only { endpoints.push((&github_url, true)); }
    for &url in forgejo_release_sources(repo) { endpoints.push((url, false)); }
    if mirror_first && !mirror_only { endpoints.push((&github_url, true)); }
    for (endpoint, github) in endpoints {
        match fetch_paginated_releases(&client, endpoint, github) {
            Ok((mut releases, warning)) => {
                if repo=="victory-bogdy/victory-bogdy" {direct_ports::catalog(&mut releases);}
                merge_release_catalog(&mut all, releases, eligible);
                if let Some(warning) = warning { errors.push(warning); }
            }
            Err(error) => errors.push(format!("{endpoint}: {error:#}")),
        }
    }
    // Atom and HTML are bounded compatibility fallbacks, not authoritative full histories.
    if !mirror_only && (all.is_empty() || all.iter().all(|release| release.assets.is_empty())) {
        for (label, fetch) in [("GitHub Atom", fetch_github_releases_from_atom as fn(&Client, &str) -> Result<Vec<GithubRelease>>), ("GitHub HTML", fetch_github_releases_from_html)] {
            match fetch(&client, repo) {
                Ok(releases) => merge_release_catalog(&mut all, releases, eligible),
                Err(error) => errors.push(format!("{label}: {error:#}")),
            }
            if all.iter().any(eligible) { break; }
        }
    }
    if all.is_empty() { bail!("No releases available for {repo}: {}", errors.join("; ")); }
    if !errors.is_empty() { eprintln!("Release sources for {repo}: {}", errors.join("; ")); }
    all.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    Ok(all)
}

fn package_client_builder() -> reqwest::blocking::ClientBuilder {
    let builder=Client::builder().https_only(true);
    // Integration tests may run behind a proxy trusted by the CI system.
    #[cfg(test)]
    if let Some(path)=std::env::var_os("RUNNERAUTO_TEST_CA_BUNDLE") {
        let certs=reqwest::Certificate::from_pem_bundle(&fs::read(path).expect("CI trust store")).expect("PEM");
        return certs.into_iter().fold(builder, |builder,cert|builder.add_root_certificate(cert));
    }
    builder
}

fn release_client() -> Result<Client> {
    Ok(package_client_builder().connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(45)).user_agent(USER_AGENT).build()?)
}

#[cfg(test)]
fn usable_releases(result: Result<Vec<GithubRelease>>, eligible: &impl Fn(&GithubRelease) -> bool, label: &str, errors: &mut Vec<String>) -> Option<Vec<GithubRelease>> {
    match result {
        Ok(mut releases) => {
            releases.retain(eligible);
            releases.sort_by(|a, b| b.published_at.cmp(&a.published_at));
            if !releases.is_empty() { return Some(releases); }
            errors.push(format!("{label}: nenhum pacote instalável"));
        }
        Err(error) => errors.push(format!("{label}: {error:#}")),
    }
    None
}

/// Only known upstream or documented mirror identities; never the MiniXS GUI launcher.
fn forgejo_release_sources(repo: &str) -> &'static [&'static str] { port_manager::mirrors(repo) }

fn fetch_forgejo_releases(client: &Client, url: &str, repo: &str) -> Result<Vec<GithubRelease>> {
    let releases: Vec<GithubRelease> = client.get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .timeout(Duration::from_secs(25)).send()?
        .error_for_status().with_context(|| format!("A origem Forgejo recusou a consulta de {repo}."))?
        .json().with_context(|| format!("JSON inválido de {repo}."))?;
    Ok(releases)
}

fn fetch_engine_releases(project: HomeProjectCard, gpu: GpuVendor) -> Result<Vec<GithubRelease>> { port_manager::releases(project, gpu) }

fn fetch_github_releases_from_html(client: &Client, repo: &str) -> Result<Vec<GithubRelease>> {
    let page_url = format!("https://github.com/{}/releases", repo);
    let html = client
        .get(&page_url)
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")
        .timeout(Duration::from_secs(20))
        .send()
        .with_context(|| format!("Não foi possível abrir a página Releases de {}.", repo))?
        .error_for_status()
        .with_context(|| format!("A página Releases de {} recusou a consulta.", repo))?
        .text()?;

    let expected_prefix = format!("/{}/releases/tag/", repo);
    let mut tags = Vec::<String>::new();
    let mut rest = html.as_str();
    while let Some(anchor_start) = find_html_tag_start(rest, "a") {
        rest = &rest[anchor_start..];
        let Some(tag_end) = rest.find('>') else { break; };
        let opening_tag = &rest[..=tag_end];
        let Some(raw_href) = html_attribute(opening_tag, "href") else {
            rest = &rest[tag_end + 1..];
            continue;
        };
        let href = xml_unescape(raw_href);
        if let Some(suffix) = href.strip_prefix(&expected_prefix) {
            let tag = percent_decode_url_component(suffix.split(['?', '#']).next().unwrap_or_default());
            if !tag.is_empty() && !tags.iter().any(|existing| existing == &tag) {
                tags.push(tag);
            }
        }
        rest = &rest[tag_end + 1..];
    }
    if tags.is_empty() {
        bail!("A página HTML de {} não contém links de tag de release reconhecíveis.", repo);
    }

    let mut releases = Vec::new();
    for tag in tags.into_iter().take(25) {
        let release_url = format!("https://github.com/{}/releases/tag/{}", repo, tag);
        let assets_url = format!("https://github.com/{}/releases/expanded_assets/{}", repo, tag);
        let mut assets = client
            .get(&assets_url)
            .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")
            .timeout(Duration::from_secs(15))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.text())
            .map(|source| parse_github_expanded_assets(&source))
            .unwrap_or_default();
        if assets.is_empty() {
            if let Ok(source) = client
                .get(&release_url)
                .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")
                .timeout(Duration::from_secs(15))
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(|response| response.text())
            {
                assets = parse_github_expanded_assets(&source);
            }
        }
        if assets.is_empty() { continue; }
        let lower = tag.to_ascii_lowercase();
        let prerelease = ["alpha", "beta", "preview", "pre-release", "prerelease", "-rc", "_rc", "test"]
            .iter().any(|needle| lower.contains(needle));
        releases.push(GithubRelease {
            tag_name: tag.clone(),
            name: Some(tag.clone()),
            body: None,
            published_at: None,

            prerelease,
            assets,
        });
    }
    if releases.is_empty() {
        bail!("A página HTML de {} foi acessível, mas nenhum asset de release foi reconhecido.", repo);
    }
    Ok(releases)
}

fn fetch_github_releases_from_atom(client: &Client, repo: &str) -> Result<Vec<GithubRelease>> {
    let feed_url = format!("https://github.com/{}/releases.atom", repo);
    let feed = client
        .get(&feed_url)
        .header(reqwest::header::ACCEPT, "application/atom+xml, application/xml;q=0.9, text/xml;q=0.8")
        .timeout(Duration::from_secs(15))
        .send()?
        .error_for_status()?
        .text()?;

    let entries = parse_github_atom_entries(&feed);
    if entries.is_empty() {
        bail!("O feed Atom de {} não contém entradas de release reconhecíveis.", repo);
    }
    let mut releases = Vec::new();
    let mut asset_errors = Vec::new();
    for (tag, title, published_at, release_url, prerelease) in entries.into_iter().take(25) {
        let assets_html_url = format!("https://github.com/{}/releases/expanded_assets/{}", repo, tag);
        let assets_result = client
            .get(&assets_html_url)
            .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .timeout(Duration::from_secs(15))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.text());
        let mut assets = match assets_result {
            Ok(html) => parse_github_expanded_assets(&html),
            Err(error) => {
                if asset_errors.len() < 3 { asset_errors.push(format!("{}: {}", tag, error)); }
                Vec::new()
            }
        };
        // Algumas versões do GitHub alteram a marcação da página expanded_assets.
        // O HTML completo da release é uma segunda fonte oficial para os mesmos links.
        if assets.is_empty() {
            let page_result = client
                .get(&release_url)
                .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")
                .timeout(Duration::from_secs(15))
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(|response| response.text());
            if let Ok(html) = page_result {
                assets = parse_github_expanded_assets(&html);
            }
        }
        if assets.is_empty() { continue; }
        releases.push(GithubRelease {
            tag_name: tag,
            name: Some(title),
            body: None,
            published_at,

            prerelease,
            assets,
        });
    }
    if releases.is_empty() {
        let detail = if asset_errors.is_empty() {
            "As páginas oficiais responderam, mas nenhum link de pacote foi reconhecido no HTML das releases.".to_string()
        } else {
            format!("Falhas ao consultar assets: {}", asset_errors.join("; "))
        };
        bail!("O GitHub listou versões de {}, mas não foi possível montar a lista de pacotes. {}", repo, detail);
    }
    releases.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    Ok(releases)
}

fn parse_github_atom_entries(feed: &str) -> Vec<(String, String, Option<String>, String, bool)> {
    let mut output = Vec::new();
    let mut rest = feed;
    while let Some(start) = rest.find("<entry") {
        rest = &rest[start..];
        let Some(end) = rest.find("</entry>") else { break; };
        let entry = &rest[..end + "</entry>".len()];
        rest = &rest[end + "</entry>".len()..];
        let title = xml_element_text(entry, "title").unwrap_or_default();
        // Atom usa <link ... /> auto-fechado; não procurar </link>.
        let link_element = find_xml_start_tag(entry, "link").unwrap_or_default();
        let Some(release_url) = xml_attribute(link_element, "href") else { continue; };
        if !release_url.contains("/releases/tag/") { continue; }
        let tag = release_url.rsplit('/').next().unwrap_or_default();
        let tag = percent_decode_url_component(tag);
        if tag.is_empty() { continue; }
        let published_at = xml_element_text(entry, "updated").or_else(|| xml_element_text(entry, "published"));
        let lower = format!("{} {}", title, tag).to_ascii_lowercase();
        let prerelease = ["alpha", "beta", "preview", "pre-release", "prerelease", "-rc", "_rc", "test"]
            .iter().any(|needle| lower.contains(needle));
        output.push((tag, title, published_at, release_url.to_string(), prerelease));
    }
    output
}

fn find_xml_start_tag<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!("<{}", name);
    let mut search_from = 0;
    while let Some(relative) = source[search_from..].find(&opening) {
        let start = search_from + relative;
        let after_name = start + opening.len();
        // Evita confundir <link> com elementos como <linker>.
        if source.as_bytes().get(after_name).map(|byte| byte.is_ascii_whitespace() || *byte == b'>' || *byte == b'/') == Some(true) {
            let end = source[start..].find('>')? + start + 1;
            return Some(&source[start..end]);
        }
        search_from = after_name;
    }
    None
}

fn find_xml_element<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let start_tag = find_xml_start_tag(source, name)?;
    let start = source.find(start_tag)?;
    let after_open = start + start_tag.len();
    if start_tag.trim_end().ends_with("/>") {
        return Some(start_tag);
    }
    let closing = format!("</{}>", name);
    let end = source[after_open..].find(&closing)? + after_open;
    Some(&source[start..end + closing.len()])
}

fn xml_element_text(source: &str, name: &str) -> Option<String> {
    let element = find_xml_element(source, name)?;
    let start = element.find('>')? + 1;
    let end = element.rfind("</")?;
    Some(xml_unescape(element[start..end].trim()))
}

fn xml_attribute<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{}=\"", name);
    let start = element.find(&needle)? + needle.len();
    let end = element[start..].find('"')? + start;
    Some(&element[start..end])
}

fn xml_unescape(value: &str) -> String {
    value.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn parse_github_expanded_assets(html: &str) -> Vec<GithubAsset> {
    let mut output = Vec::new();
    let mut rest = html;
    while let Some(anchor_start) = find_html_tag_start(rest, "a") {
        rest = &rest[anchor_start..];
        let Some(tag_end) = rest.find('>') else { break; };
        let opening_tag = &rest[..=tag_end];
        rest = &rest[tag_end + 1..];
        let Some(raw_href) = html_attribute(opening_tag, "href") else { continue; };
        let href = xml_unescape(raw_href);
        if !href.contains("/releases/download/") { continue; }
        let url = if href.starts_with("http://") || href.starts_with("https://") {
            href
        } else if href.starts_with('/') {
            format!("https://github.com{}", href)
        } else {
            continue;
        };
        let path = url.split('?').next().unwrap_or(&url);
        let name = percent_decode_url_component(path.rsplit('/').next().unwrap_or_default());
        let lower = name.to_ascii_lowercase();
        if name.is_empty()
            || lower.contains("source code")
            || lower.ends_with(".tar.gz")
            || (lower.ends_with(".zip") && lower.contains("source"))
        {
            continue;
        }
        if output.iter().any(|asset: &GithubAsset| asset.name.eq_ignore_ascii_case(&name)) { continue; }
        output.push(GithubAsset { name, browser_download_url: url, size: 0, digest: None });
    }
    output
}

fn find_html_tag_start(source: &str, name: &str) -> Option<usize> {
    let lower = source.to_ascii_lowercase();
    let pattern = format!("<{}", name.to_ascii_lowercase());
    let mut search_from = 0;
    while let Some(relative) = lower[search_from..].find(&pattern) {
        let start = search_from + relative;
        let after_name = start + pattern.len();
        if lower.as_bytes().get(after_name).map(|byte| byte.is_ascii_whitespace() || *byte == b'>' || *byte == b'/') == Some(true) {
            return Some(start);
        }
        search_from = after_name;
        if search_from >= lower.len() { break; }
    }
    None
}

fn html_attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        while index < bytes.len() && !(bytes[index].is_ascii_alphabetic() || bytes[index] == b'_') { index += 1; }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_' || bytes[index] == b'-') { index += 1; }
        if start == index { index += 1; continue; }
        let attr_name = &tag[start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() { index += 1; }
        if index >= bytes.len() || bytes[index] != b'=' { continue; }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() { index += 1; }
        if index >= bytes.len() { break; }
        let quote = bytes[index];
        if quote != b'"' && quote != b'\'' { continue; }
        index += 1;
        let value_start = index;
        while index < bytes.len() && bytes[index] != quote { index += 1; }
        if attr_name.eq_ignore_ascii_case(name) {
            return Some(&tag[value_start..index]);
        }
        if index < bytes.len() { index += 1; }
    }
    None
}

fn percent_decode_url_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Some(hex) = std::str::from_utf8(&bytes[index + 1..index + 3]).ok().and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
                output.push(hex);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}
fn available_release_options(project: ProjectKind, releases: &[GithubRelease], platform: TargetOs, gpu: GpuVendor) -> Vec<ReleaseOption> {
    let mut output = Vec::new();
    for release in releases {
        // O catálogo lista exclusivamente builds compatíveis com o sistema e a GPU ativos.
        if let Some(asset) = choose_asset(project, release, platform, gpu, true) {
            output.push(ReleaseOption { project, release: release.clone(), asset });
        }
    }
    // Estáveis antes de RC/teste; a ordem por data se mantém dentro de cada grupo.
    output.sort_by_key(|o| (o.release.prerelease, std::cmp::Reverse(o.release.published_at.as_deref().and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok()))));
    output
}

fn asset_is_compatible(project: ProjectKind, release: &GithubRelease, asset: &GithubAsset, platform: TargetOs, gpu: GpuVendor) -> bool {
    let name = asset.name.to_ascii_lowercase();
    if !name.ends_with(".zip") || name.contains("source code") || name.contains("sources") || name.contains("debug") {
        return false;
    }
    let release_title = release.name.as_deref().unwrap_or("").to_ascii_lowercase();
    let release_tag = release.tag_name.to_ascii_lowercase();
    let release_body = release.body.as_deref().unwrap_or("").to_ascii_lowercase();
    let release_metadata = format!("{} {} {}", release_title, release_tag, release_body);
    let explicitly_nvidia_only = release_metadata.contains("nvidia only")
        || release_metadata.contains("nvidia-only")
        || release_metadata.contains("windows nvidia")
        || release_metadata.contains("not for amd")
        || release_metadata.contains("don't install it on the amd")
        || release_metadata.contains("do not install it on the amd");
    let explicitly_amd_only = release_metadata.contains("amd only")
        || release_metadata.contains("amd-only")
        || release_metadata.contains("not for nvidia");
    // Releases unificadas citam NVIDIA e AMD no título/notas: o nome do arquivo decide.
    let labeled = release.assets.iter().any(|a| { let n = a.name.to_ascii_lowercase(); n.contains("amd") || n.contains("nvidia") });
    let has_amd = name.contains("amd") || (!labeled && (release_title.contains("amd") || release_tag.contains("amd")));
    let has_nvidia = name.contains("nvidia") || (!labeled && (release_title.contains("nvidia") || release_tag.contains("nvidia")));
    let explicitly_nvidia_only = explicitly_nvidia_only && !(labeled && has_amd);
    let explicitly_amd_only = explicitly_amd_only && (!labeled || has_amd);
    let zip_count = release.assets.iter().filter(|candidate| {
        let candidate_name = candidate.name.to_ascii_lowercase();
        candidate_name.ends_with(".zip")
            && !candidate_name.contains("source code")
            && !candidate_name.contains("sources")
            && !candidate_name.contains("debug")
    }).count();

    match project {
        ProjectKind::LarpZero => platform == TargetOs::Windows
            && matches!(gpu, GpuVendor::Amd | GpuVendor::Nvidia)
            && larp_zero::matches_package(&release_tag, &name),
        ProjectKind::LarpAmd => platform == TargetOs::Windows
            && gpu == GpuVendor::Amd
            && !has_nvidia
            && !explicitly_nvidia_only
            // Alguns releases do repositório AMD têm um único ZIP sem sufixo de GPU.
            && (has_amd || zip_count == 1),
        // Neo é experimental e atualmente publica FULL separados para Windows NVIDIA e AMD.
        // O nome do asset determina a GPU; não reutilizar um zip de outra arquitetura.
        ProjectKind::LarpNeo => platform == TargetOs::Windows
            && !name.contains("linux") && !name.contains("proton")
            && match gpu {
                GpuVendor::Amd => has_amd && !has_nvidia && !explicitly_nvidia_only,
                GpuVendor::Nvidia => has_nvidia && !has_amd && !explicitly_amd_only,
                GpuVendor::Intel | GpuVendor::Unknown => false,
            },
        ProjectKind::LarpCity => match platform {
            TargetOs::Linux => (name.contains("linux") || name.contains("proton"))
                && !["windows","win64","aarch64","arm64","i686"].iter().any(|x| name.contains(x))
                && (!name.contains("nvidia") || gpu == GpuVendor::Nvidia)
                && (!name.replace("amd64", "").contains("amd") || gpu == GpuVendor::Amd),
            TargetOs::Windows => match gpu {
                GpuVendor::Amd => has_amd && !has_nvidia && !explicitly_nvidia_only,
                GpuVendor::Nvidia => !has_amd && !explicitly_amd_only
                    && (has_nvidia || (name.contains("windows") && !name.contains("linux"))),
                // Builds Windows Intel não são documentadas; não herdar binário de outra GPU.
                GpuVendor::Intel | GpuVendor::Unknown => false,
            },
        },
    }
}

fn choose_asset(project: ProjectKind, release: &GithubRelease, platform: TargetOs, gpu: GpuVendor, prefer_full: bool) -> Option<GithubAsset> {
    let mut candidates: Vec<GithubAsset> = release.assets.iter().filter(|asset| {
        let name = asset.name.to_ascii_lowercase();
        name.ends_with(".zip") && !name.contains("source code") && !name.contains("sources") && !name.contains("debug")
    }).cloned().collect();
    if candidates.is_empty() { return None; }

    // Nunca mostrar um pacote de outra GPU: a própria lista só recebe candidatos compatíveis.
    candidates.retain(|asset| asset_is_compatible(project, release, asset, platform, gpu));
    if candidates.is_empty() { return None; }

    if prefer_full {
        candidates.sort_by_key(|asset| {
            let name = asset.name.to_ascii_lowercase();
            if name.contains("full") { 0 } else if name.contains("update") { 2 } else { 1 }
        });
    }
    candidates.into_iter().next()
}

#[cfg(test)]
mod release_compatibility_tests {
    use super::*;

    fn test_release(title: &str, tag: &str, body: &str, asset_name: &str) -> GithubRelease {
        GithubRelease {
            tag_name: tag.to_string(),
            name: Some(title.to_string()),
            body: Some(body.to_string()),
            published_at: None,

            prerelease: true,
            assets: vec![GithubAsset {
                name: asset_name.to_string(),
                browser_download_url: "https://example.invalid/package.zip".to_string(),
                size: 1024,
                digest: None,
            }],
        }
    }


    #[test]
    #[cfg(target_os="linux")]
    fn linux_catalog_and_screens() {
        let ctx=egui::Context::default();
        let dir=tempfile::tempdir().unwrap();
        let mut app=RunnerAutoApp::new_with_config(&ctx,UserConfig{install_root:dir.path().into(),platform:TargetOs::Linux,..Default::default()},false);
        app.selected_home_project=HomeProjectCard::PengVIn;
        app.gpu.vendor=GpuVendor::Unknown;
        for asset in ["windows-amd.zip","linux-arm64.zip","linux-UPDATE.zip","linux-nvidia.zip"] {
            app.larp_city_releases.push(test_release("LarpCity","v1","",asset));
            assert_eq!(app.filtered_home_projects().as_slice(),&[HomeProjectCard::PengVIn]);
        }
        app.larp_city_releases.push(test_release("LarpCity","v2","","linux-FULL.zip"));
        assert_eq!(app.filtered_home_projects().as_slice(),&[HomeProjectCard::PengVIn,HomeProjectCard::LarpCity]);
        assert_eq!(app.current_releases().len(),1);
        app.gpu.vendor=GpuVendor::Amd; app.gpu.names=vec!["AMD Radeon RX 9060 XT".into()];
        for card in PROTON_PORTS{assert_eq!(app.filtered_home_projects().contains(&card),app.external_engine_supported(card));}
        for locale in [UiLocale::PtBr,UiLocale::En,UiLocale::Es] {
            app.locale=locale;
            for w in [320.,800.,1240.,1920.] {
                for screen in [Screen::Home,Screen::GameSettings,Screen::Installed,Screen::Benchmarks,Screen::Settings] {
                    app.screen=screen;
                    app.preferences_tab=PreferencesTab::Hardware;
                    let _=ctx.run(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(w,840.))),..Default::default()},|ctx|{
                        egui::CentralPanel::default().show(ctx,|ui|{
                            egui::ScrollArea::vertical().show(ui,|ui| {
                                match screen {
                                    Screen::Home=>app.draw_home(ui),
                                    Screen::GameSettings=>app.draw_game_settings(ui),
                                    Screen::Installed=>app.draw_installed(ui),
                                    Screen::Benchmarks=>app.draw_benchmarks(ui),
                                    _=>app.draw_settings(ui)
                                }
                            });
                        });
                    });
                    assert_eq!(app.screen,screen);
                    if w>=1240. && screen==Screen::Home {assert!(app.home_nat.iter().all(|h|*h>0.));}
                }
            }
        }
    }

    #[test]
    fn merged_catalog_preserves_history_and_prefers_installable_duplicate() {
        let mut list = vec![test_release("First", "v1", "", "source.zip")];
        let eligible = |release: &GithubRelease| engine_asset(HomeProjectCard::Vodka, release).is_some();
        merge_release_catalog(&mut list, vec![test_release("First", "v1", "", "vodka-win64.zip"), test_release("Older", "v0", "", "vodka-win64.zip")], &eligible);
        assert_eq!(list.len(), 2);
        assert!(eligible(&list[0]));
        assert_eq!(list[1].tag_name, "v0");
    }

    #[test]
    fn historical_entries_do_not_bypass_runtime_or_gpu_checks() {
        let old = test_release("Old", "v0.6.3", "", "vodka-win64.zip");
        assert!(!engine_release_installable(HomeProjectCard::Vodka, GpuVendor::Amd, &old));
        assert!(engine_release_installable(HomeProjectCard::Vodka, GpuVendor::Nvidia, &old));
        let old_shadder = test_release("Old", "v9.0", "", "SHADDER-v9.0-Windows.zip");
        assert!(!engine_release_installable(HomeProjectCard::Shadder, GpuVendor::Amd, &old_shadder));
    }

    #[test]
    fn malformed_percent_escapes_do_not_panic_on_utf8() {
        assert_eq!(percent_decode_url_component("v1%20beta"), "v1 beta");
        assert_eq!(percent_decode_url_component("v1%aé"), "v1%aé");
    }

    #[test]
    fn empty_or_uninstallable_release_sources_do_not_stop_fallback() {
        let mut errors = Vec::new();
        let eligible = |release: &GithubRelease| engine_asset(HomeProjectCard::Vodka, release).is_some();
        let checksum = test_release("VODKA", "v0.7.0", "", "vodka-win64.zip.sha256");
        assert!(usable_releases(Ok(vec![checksum]), &eligible, "first", &mut errors).is_none());
        assert_eq!(errors.len(), 1);
        let package = test_release("VODKA", "v0.7.0", "", "vodka-win64.zip");
        assert_eq!(usable_releases(Ok(vec![package]), &eligible, "second", &mut errors).unwrap().len(), 1);
    }

    #[test]
    fn fallback_requires_identical_tag_package_size_and_digest() {
        let mut release = test_release("JAXE", "v1.0.0", "", "jaxe-v1.0.0.zip");
        release.assets[0].digest = Some("a".repeat(64));
        let original = &release.assets[0];
        let mut candidate = release.clone();
        candidate.assets[0].browser_download_url = "https://example.invalid/alternate.zip".into();
        assert!(same_engine_asset(HomeProjectCard::Jaxe, &release, original, &candidate).is_some());
        candidate.tag_name = "v2.0.0".into();
        assert!(same_engine_asset(HomeProjectCard::Jaxe, &release, original, &candidate).is_none());
        candidate.tag_name = release.tag_name.clone();
        candidate.assets[0].size = 999;
        assert!(same_engine_asset(HomeProjectCard::Jaxe, &release, original, &candidate).is_none());
        candidate.assets[0].size = original.size;
        candidate.assets[0].digest = Some("b".repeat(64));
        assert!(same_engine_asset(HomeProjectCard::Jaxe, &release, original, &candidate).is_none());
    }

    #[test]
    fn vodka_amd_effective_preset_does_not_mutate_saved_choices() {
        let preset = EnginePreset { upscaler: EngineUpscalerMode::Native, frame_generation: EngineFrameGeneration::TwoX, ..Default::default() };
        let amd = effective_engine_preset(HomeProjectCard::Vodka, GpuVendor::Amd, preset);
        let nvidia = effective_engine_preset(HomeProjectCard::Vodka, GpuVendor::Nvidia, preset);
        assert_eq!(amd.upscaler, EngineUpscalerMode::Auto);
        assert_eq!(amd.frame_generation, EngineFrameGeneration::TwoX);
        assert_eq!(nvidia.upscaler, preset.upscaler);
        assert_eq!(nvidia.frame_generation, preset.frame_generation);
        assert!(external_engine_hardware_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Amd, true, &["AMD Radeon RX 6800".into()]));
        assert!(!external_engine_hardware_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Amd, true, &["AMD Radeon RX 580".into()]));
        assert!(external_engine_hardware_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Amd, true, &["AMD Radeon Graphics".into()]));
    }

    #[test]
    fn failed_install_cleans_only_the_new_directory() {
        let root = tempfile::tempdir().unwrap();
        let existing = root.path().join("existing");
        let pending = root.path().join("pending");
        fs::create_dir(&existing).unwrap();
        fs::create_dir(&pending).unwrap();
        { let _guard = PendingEngineDirectory::new(pending.clone()); }
        assert!(!pending.exists());
        assert!(existing.exists());
        fs::create_dir(&pending).unwrap();
        PendingEngineDirectory::new(pending.clone()).commit();
        assert!(pending.exists());
    }
    #[test]
    fn platform_console_default_and_auto_minimize() {
        let config = UserConfig::default();
        assert!(!config.show_port_cmd_windows);
        assert!(config.minimize_on_game_start);
        assert!(!config.minimize_to_tray);
    }

    #[test]
    fn console_visibility_migrates_once_and_preserves_later_choices() {
        let mut old = UserConfig { show_port_cmd_windows: !console_default(), console_default_applied: false, ..Default::default() };
        apply_console_default(&mut old);
        assert_eq!(old.show_port_cmd_windows, console_default());
        old.show_port_cmd_windows = !console_default();
        apply_console_default(&mut old);
        assert_ne!(old.show_port_cmd_windows, console_default());
        let mut json = serde_json::to_value(UserConfig::default()).unwrap();
        json.as_object_mut().unwrap().remove("show_port_cmd_windows");
        assert_eq!(serde_json::from_value::<UserConfig>(json.clone()).unwrap().show_port_cmd_windows, console_default());
        for enabled in [false, true] {
            json["show_port_cmd_windows"] = serde_json::Value::Bool(enabled);
            let config = serde_json::from_value::<UserConfig>(json.clone()).unwrap();
            assert_eq!(config.show_port_cmd_windows, enabled);
            let saved = serde_json::to_string(&config).unwrap();
            let reloaded: UserConfig = serde_json::from_str(&saved).unwrap();
            assert_eq!(reloaded.show_port_cmd_windows, enabled);
        }
    }

    #[test]
    fn official_project_release_links_point_to_the_requested_repositories() {
        assert_eq!(ProjectKind::LarpCity.releases_url(), "https://github.com/larpcity/larp/releases");
        assert_eq!(ProjectKind::LarpNeo.releases_url(), "https://github.com/larpcity/larpcity-neo/releases");
    }

    #[test]
    fn github_atom_parser_reads_self_closing_release_links() {
        let feed = r#"<?xml version="1.0"?><feed>
            <entry>
                <title>MiniXS v2.2.0-rc.2</title>
                <link rel="alternate" type="text/html" href="https://github.com/Androtim/MiniXS/releases/tag/v2.2.0-rc.2" />
                <updated>2026-12-12T12:00:00Z</updated>
            </entry>
        </feed>"#;
        let parsed = parse_github_atom_entries(feed);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "v2.2.0-rc.2");
        assert_eq!(parsed[0].1, "MiniXS v2.2.0-rc.2");
        assert_eq!(parsed[0].2.as_deref(), Some("2026-12-12T12:00:00Z"));
        assert!(parsed[0].4, "-rc deve ser classificado como pré-lançamento");
    }

    #[test]
    fn github_expanded_assets_parser_extracts_download_links_and_skips_sources() {
        let html = r#"
            <a href="/Androtim/MiniXS/releases/download/v2.2.0-rc.2/MiniXS.exe">MiniXS.exe</a>
            <a href="/Androtim/MiniXS/releases/download/v2.2.0-rc.2/MiniXS.exe.sha256">MiniXS.exe.sha256</a>
            <a href="/Androtim/MiniXS/archive/refs/tags/v2.2.0-rc.2.zip">Source code (zip)</a>
            <a href='/Androtim/MiniXS/releases/download/v2.2.0-rc.2/README.txt'>README.txt</a>
        "#;
        let assets = parse_github_expanded_assets(html);
        assert_eq!(assets.len(), 3);
        assert!(assets.iter().any(|asset| asset.name == "MiniXS.exe"));
        assert!(assets.iter().any(|asset| asset.name == "MiniXS.exe.sha256"));
        assert!(assets.iter().any(|asset| asset.name == "README.txt"));
    }

    #[test]
    fn github_release_assets_match_current_port_package_names() {
        let mini = test_release("MiniXS", "v2.2.0-rc.2", "", "MiniXS.exe");
        assert!(engine_asset(HomeProjectCard::MiniXs, &mini).is_some());

        let vodka = test_release("VODKA", "v0.7.0", "", "vodka-win64.zip");
        assert!(engine_asset(HomeProjectCard::Vodka, &vodka).is_some());

        let amd = test_release("Larp AMD", "larp-amd-4.7.1", "", "larp-amd-4.7.1.zip");
        assert!(asset_is_compatible(ProjectKind::LarpAmd, &amd, &amd.assets[0], TargetOs::Windows, GpuVendor::Amd));

        let city = test_release("LarpCity", "v1.3.1", "", "larp-v1.3.1-amd-windows-amd-FULL.zip");
        assert!(asset_is_compatible(ProjectKind::LarpCity, &city, &city.assets[0], TargetOs::Windows, GpuVendor::Amd));

        let mut lmb = test_release("Larp More Better", "v0.8.1", "", "LarpMoreBetter-0.8.1.zip");
        lmb.prerelease=false;
        assert!(engine_asset(HomeProjectCard::LarpMoreBetter, &lmb).is_some());
        assert!(engine_release_supported_for_gpu(HomeProjectCard::LarpMoreBetter, GpuVendor::Intel, &lmb));
        let mut lmb_old = lmb.clone(); lmb_old.tag_name = "v0.8.0".into();
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::LarpMoreBetter, GpuVendor::Amd, &lmb_old));

        let mut victory = test_release("Victory Bogdy", "v3.1.0", "", direct_ports::VICTORY);
        victory.prerelease=false;
        assert!(engine_asset(HomeProjectCard::VictoryBogdy, &victory).is_some());
        assert!(engine_release_supported_for_gpu(HomeProjectCard::VictoryBogdy, GpuVendor::Amd, &victory));
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::VictoryBogdy, GpuVendor::Nvidia, &victory));
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::VictoryBogdy, GpuVendor::Amd, &test_release("Victory", "launcher-v2.3.0", "", "VIctory-Bogdy-Launcher.exe")));
    }

    #[test]
    fn vodka_forgejo_api_parser_reads_universal_windows_asset_and_sha_manifest() {
        let json = serde_json::json!([
            {
                "tag_name": "v0.7.0",
                "name": "VODKA v0.7.0 - Experimental Radeon support",
                "body": "Experimental AMD Radeon support.",
                "published_at": "2026-12-12T20:19:16Z",
                "html_url": "https://git.gtahub.st/skuza/vodka/releases/tag/v0.7.0",
                "prerelease": false,
                "assets": [
                    {"name":"vodka-win64.zip","browser_download_url":"https://git.gtahub.st/skuza/vodka/releases/download/v0.7.0/vodka-win64.zip","size":17000000},
                    {"name":"SHA256SUMS.txt","browser_download_url":"https://git.gtahub.st/skuza/vodka/releases/download/v0.7.0/SHA256SUMS.txt","size":166}
                ]
            },
            {
                "tag_name": "v0.6.3",
                "name": "VODKA v0.6.3",
                "published_at": "2026-12-12T08:32:28Z",
                "html_url": "https://git.gtahub.st/skuza/vodka/releases/tag/v0.6.3",
                "prerelease": false,
                "assets": [
                    {"name":"vodka-win64.zip","browser_download_url":"https://git.gtahub.st/skuza/vodka/releases/download/v0.6.3/vodka-win64.zip","size":16000000}
                ]
            }
        ]).to_string();
        let releases = usable_releases(serde_json::from_str(&json).map_err(anyhow::Error::from), &|r| engine_asset(HomeProjectCard::Vodka, r).is_some(), "fixture", &mut Vec::new()).unwrap();
        assert_eq!(releases.len(), 2);
        assert_eq!(engine_asset(HomeProjectCard::Vodka, &releases[0]).unwrap().name, "vodka-win64.zip");
        assert!(releases[0].assets.iter().any(|asset| asset.name == "SHA256SUMS.txt"));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Amd, &releases[0]));
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Amd, &releases[1]));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia, &releases[0]));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia, &releases[1]));
    }

    #[test]
    fn sherex_direct_launch_script_is_discovered_in_official_package() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join("JOGAR-sem-launcher.bat");
        fs::write(&legacy, "@echo off\r\n").unwrap();
        assert_eq!(find_sherex_direct_script(temp.path()).unwrap(), legacy);
        let current = temp.path().join("JOGAR-sem-launcher.cmd");
        fs::write(&current, "@echo off\r\n").unwrap();
        assert_eq!(find_sherex_direct_script(temp.path()).unwrap(), current);
    }

    #[test]
    fn memory_filter_keeps_unknown_projects_visible_and_flags_reported_pressure() {
        // Sem dados de consumo, Larp Neo permanece não verificado; seu perfil publicado
        // identifica apenas uma faixa de configuração, não uma garantia de compatibilidade.
        assert_eq!(project_memory_status(HomeProjectCard::LarpNeo, None, None), ProjectMemoryStatus::Unverified);
        assert_eq!(project_memory_status(HomeProjectCard::LarpNeo, Some(16), Some(8)), ProjectMemoryStatus::DocumentedProfile);
        assert_eq!(project_memory_status(HomeProjectCard::ProjectKovak, Some(16), Some(8)), ProjectMemoryStatus::PotentialPressure);
        assert_eq!(project_memory_status(HomeProjectCard::ProjectKovak, Some(16), Some(12)), ProjectMemoryStatus::ReportedUnverified);
        assert_eq!(project_memory_status(HomeProjectCard::Shadder, Some(16), Some(8)), ProjectMemoryStatus::DocumentedProfile);
    }

    #[test]
    fn gpu_project_filter_is_driven_by_the_memory_json() {
        assert!(external_engine_is_compatible(HomeProjectCard::ProjectKovak, TargetOs::Windows, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::ProjectKovak, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::ProjectKovak, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Shadder, TargetOs::Windows, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Shadder, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Shadder, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(project_gpu_filter_matches(HomeProjectCard::ProjectKovak, 1));
        assert!(project_gpu_filter_matches(HomeProjectCard::ProjectKovak, 2));
        assert!(project_gpu_filter_matches(HomeProjectCard::Shadder, 1));
        assert!(project_gpu_filter_matches(HomeProjectCard::Shadder, 2));
        assert!(project_gpu_filter_matches(HomeProjectCard::Shadder, 0));
        assert!(!project_gpu_filter_matches(HomeProjectCard::Jaxe, 2));
        assert!(project_gpu_filter_matches(HomeProjectCard::LarpNeo, 0));
    }

    #[test]
    fn project_gallery_carousel_breakpoints_are_responsive() {
        let card_width = 150.0;
        let gap = 8.0;
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(0.0, card_width, gap), 1);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(307.0, card_width, gap), 1);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(308.0, card_width, gap), 2);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(466.0, card_width, gap), 3);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(624.0, card_width, gap), 4);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(782.0, card_width, gap), 5);
        // Em janelas largas, a área continua limitada a cinco cards; o sexto é rolável.
        let wide_card = 215.0;
        let five_cards_width = wide_card * 5.0 + 12.0 * 4.0;
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(five_cards_width, wide_card, 12.0), 5);
        assert_eq!(HomeProjectCard::ALL.len(), 16);
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::LarpAmd));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::MiniXs));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::Vodka));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::SherexAmd));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::Jaxe));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::ProjectKovak));
        assert!(HomeProjectCard::ALL.contains(&HomeProjectCard::Shadder));
        assert_eq!(HomeProjectCard::LarpCity.releases_url(), "https://github.com/larpcity/larp/releases");
        assert_eq!(HomeProjectCard::LarpCity.alternative_releases_url(), Some("https://git.larpcity.xyz/larpcity/larp/releases"));
        assert_eq!(HomeProjectCard::LarpNeo.alternative_releases_url(), Some("https://git.larpcity.xyz/larpcity/larpcity-neo/releases"));
        assert_eq!(HomeProjectCard::MiniXs.alternative_releases_url(), Some("https://github.com/Androtim/MiniXS/releases"));
        assert_eq!(HomeProjectCard::Vodka.alternative_releases_url(), Some("https://git.gtahub.st/skuza/vodka/releases"));
        assert_eq!(HomeProjectCard::ProjectKovak.repository_url(), "https://git.gtahub.st/github/wagnur--Project-Kovak");
        assert_eq!(HomeProjectCard::ProjectKovak.releases_url(), "https://git.gtahub.st/github/wagnur--Project-Kovak/releases");
        assert_eq!(HomeProjectCard::LarpAmd.alternative_releases_url(), None);
        assert_eq!(HomeProjectCard::LarpAmd.releases_url(), "https://git.gtahub.st/github/iceboerg00--larp-amd/releases");
        assert_eq!(HomeProjectCard::MiniXs.releases_url(), "https://git.gtahub.st/github/Androtim--MiniVI/releases");
        assert_eq!(HomeProjectCard::Vodka.releases_url(), "https://github.com/skuza-oss/vodka/releases");
        assert_eq!(HomeProjectCard::Vodka.repository_url(), "https://github.com/skuza-oss/vodka");
        assert_eq!(HomeProjectCard::VodkaRdna.repository_url(), "https://git.gtahub.st/github/VGLALALA--vodka-rdna");
        assert_eq!(HomeProjectCard::VodkaRdna.releases_url(), "https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases");
        assert_eq!(HomeProjectCard::Vodka.repository(), "skuza-oss/vodka");
        assert_eq!(HomeProjectCard::ProjectKovak.repository(), "wagnur/Project-Kovak");
        assert!(HomeProjectCard::MiniXs.is_external_engine());
        assert!(HomeProjectCard::Vodka.is_external_engine());
        assert!(HomeProjectCard::SherexAmd.is_external_engine());
        assert!(HomeProjectCard::Vodka.has_play_integration());
        assert!(HomeProjectCard::MiniXs.has_play_integration());
        assert!(HomeProjectCard::SherexAmd.has_play_integration());
        assert_eq!(HomeProjectCard::SherexAmd.releases_url(), "https://github.com/lyrio4148-code/Sherex-AMD/releases");
        assert_eq!(HomeProjectCard::Jaxe.releases_url(), "https://git.gtahub.st/MrEikka/jaxe/releases");
        assert_eq!(HomeProjectCard::Jaxe.repository_url(), "https://git.gtahub.st/MrEikka/jaxe");
        assert_eq!(HomeProjectCard::LarpCity.releases_url(), "https://github.com/larpcity/larp/releases");
        assert_eq!(HomeProjectCard::MiniXs.releases_url(), "https://git.gtahub.st/github/Androtim--MiniVI/releases");
        assert_eq!(HomeProjectCard::Vodka.releases_url(), "https://github.com/skuza-oss/vodka/releases");
        assert!(HomeProjectCard::Jaxe.is_external_engine());
        assert!(HomeProjectCard::Jaxe.has_play_integration());
        assert!(HomeProjectCard::ProjectKovak.has_play_integration());
        assert!(HomeProjectCard::Shadder.has_play_integration());
    }

    #[test]
    fn external_console_defaults_and_persists_independently() {
        let mut config = UserConfig::default();
        let engines = [
            HomeProjectCard::MiniXs, HomeProjectCard::Vodka, HomeProjectCard::VodkaRdna, HomeProjectCard::Jaxe,
            HomeProjectCard::SherexAmd, HomeProjectCard::ProjectKovak, HomeProjectCard::Shadder, HomeProjectCard::StivenLvdk, HomeProjectCard::Clancy, HomeProjectCard::RadeonCity,
        ];
        for project in engines { assert_eq!(config.engine_console(project), EngineConsoleMode::SeriesS); }
        for project in engines {
            config.set_engine_console(project, EngineConsoleMode::SeriesX);
            let encoded = serde_json::to_string(&config).unwrap();
            let reloaded: UserConfig = serde_json::from_str(&encoded).unwrap();
            for other in engines {
                assert_eq!(reloaded.engine_console(other), if other == project { EngineConsoleMode::SeriesX } else { EngineConsoleMode::SeriesS });
            }
            config.set_engine_console(project, EngineConsoleMode::SeriesS);
        }
    }

    #[test]
    fn jaxe_profile_defaults_to_series_s_and_only_persists_supported_mode() {
        let preset = JaxePreset::default();
        assert_eq!(preset.console, JaxeProfile::SeriesS);
        let encoded = serde_json::to_string(&preset).unwrap();
        assert!(encoded.contains("console"));
        assert!(!encoded.contains("stream_budget_mb"));
        assert!(!encoded.contains("card_budget_mb"));
    }

    #[test]
    fn jaxe_release_asset_filter_accepts_only_official_windows_zip_name() {
        let release = GithubRelease {
            tag_name: "v2026.12.12.2".to_string(), name: None, body: None,
            published_at: None, prerelease: false,
            assets: vec![GithubAsset {
                name: "jaxe-v2026.12.12.2.zip".to_string(),
                browser_download_url: "https://git.gtahub.st/MrEikka/jaxe/releases/download/v2026.12.12.2/jaxe-v2026.12.12.2.zip".to_string(),
                size: 90 * 1024 * 1024, digest: None,
            }],
        };
        assert!(engine_asset(HomeProjectCard::Jaxe, &release).is_some());
    }

    #[test]
    fn jaxe_user_files_are_preserved_when_installation_is_updated() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join("old-jaxe");
        let new = temp.path().join("new-jaxe");
        fs::create_dir_all(old.join("data").join("profiles")).unwrap();
        fs::create_dir_all(old.join("cache")).unwrap();
        fs::create_dir_all(old.join("logs")).unwrap();
        fs::create_dir_all(old.join("ultrawide")).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(old.join("jaxe.ini"), "profile=High end\n").unwrap();
        fs::write(old.join("data").join("profiles").join("custom.ini"), "quality=custom\n").unwrap();
        fs::write(old.join("cache").join("shader.bin"), b"shader-cache").unwrap();
        fs::write(old.join("logs").join("session.log"), "session log\n").unwrap();
        fs::write(old.join("ultrawide").join("custom.ini"), "aspect=21:9\n").unwrap();

        preserve_jaxe_user_files(&old, &new).unwrap();

        assert_eq!(fs::read_to_string(new.join("jaxe.ini")).unwrap(), "profile=High end\n");
        assert_eq!(fs::read_to_string(new.join("data").join("profiles").join("custom.ini")).unwrap(), "quality=custom\n");
        assert_eq!(fs::read(new.join("cache").join("shader.bin")).unwrap(), b"shader-cache");
        assert_eq!(fs::read_to_string(new.join("logs").join("session.log")).unwrap(), "session log\n");
        assert_eq!(fs::read_to_string(new.join("ultrawide").join("custom.ini")).unwrap(), "aspect=21:9\n");
    }

    #[test]
    fn engine_presets_keep_legacy_upscaler_settings_compatible() {
        let legacy: EnginePreset = serde_json::from_str(
            r#"{"console":"SeriesX","upscaler":"Quality","fps_limit":120}"#,
        ).expect("legacy engine preset should deserialize");
        assert_eq!(legacy.console, EngineConsoleMode::SeriesX);
        assert_eq!(legacy.upscaler, EngineUpscalerMode::Quality);
        assert_eq!(legacy.fps_limit, 120);

        let without_upscaler: EnginePreset = serde_json::from_str(
            r#"{"console":"SeriesS","fps_limit":60}"#,
        ).expect("preset without optional legacy field should deserialize");
        assert_eq!(without_upscaler.upscaler, EngineUpscalerMode::Auto);
        assert_eq!(without_upscaler.window_mode, EngineWindowMode::default());
        let serialized = serde_json::to_value(without_upscaler).expect("preset should serialize");
        assert_eq!(serialized["upscaler"], "Auto");
    }

    #[test]
    fn vodka_archive_wrapper_is_flattened_into_managed_version_root() {
        let temp = tempfile::tempdir().unwrap();
        let destination = temp.path().join("Ports/AMD/VODKA/v0.7.0-test");
        let wrapper = destination.join("vodka-win64");
        fs::create_dir_all(&wrapper).unwrap();
        fs::write(wrapper.join("vodka.exe"), b"MZ\x00\x00vodka").unwrap();
        fs::write(wrapper.join("vodka-launcher.exe"), b"MZ\x00\x00launcher").unwrap();
        let discovered = wrapper.join("vodka.exe");
        let normalized = flatten_vodka_package_tree(&destination, &discovered).unwrap();
        assert_eq!(normalized, destination.join("vodka.exe"));
        assert!(destination.join("vodka-launcher.exe").is_file());
        assert!(!wrapper.exists());
    }

    #[test]
    fn project_badges_are_localized_without_translating_brand_names() {
        use HomeProjectCard::*;
        for (locale,only) in [(UiLocale::PtBr,"SOMENTE AMD"),(UiLocale::En,"AMD ONLY"),(UiLocale::Es,"SOLO AMD")] {
            for p in [LarpZero,LarpCity,LarpNeo,MiniXs,Vodka,Clancy,ProjectKovak,Shadder] {
                assert_eq!(p.badge(locale),"AMD - NVIDIA");
            }
            for p in [LarpAmd,VodkaRdna,SherexAmd,Jaxe,RadeonCity] {assert_eq!(p.badge(locale),only);}
            for p in [Clancy,Vodka]{assert!(p.hardware(locale).contains("Intel Arc"));}
            assert_eq!(ProjectKovak.hardware(locale),"AMD experimental");
        }
    }

    #[test]
    fn project_gallery_has_the_same_vertical_margin_above_and_below() {
        // Acima: margem do CentralPanel. Abaixo: reserva até as colunas. As duas usam
        // a mesma função, então o carrossel fica centrado entre cabeçalho e painéis.
        for width in [640.0, 960.0, 1240.0, 1600.0, 1920.0, 2560.0, 3840.0] {
            let margin = style::central_vertical_margin(width);
            assert!((16.0..=32.0).contains(&margin), "margem {margin} em {width}");
        }
        assert_eq!(style::central_vertical_margin(1240.0), 31.0);
    }

    #[test]
    fn project_gallery_controls_share_the_cards_vertical_center() {
        for height in [78.0, 112.0, 150.5] {
            let section = egui::Rect::from_min_size(
                egui::pos2(20.0, 40.0),
                egui::vec2(1000.0, height + 8.0),
            );
            let (back, gallery, forward) = RunnerAutoApp::project_gallery_control_rects(
                section, 820.0, height, 32.0, 2.0,
            );
            assert!((back.center().y - gallery.center().y).abs() < 0.001);
            assert!((forward.center().y - gallery.center().y).abs() < 0.001);
            assert!((back.top() - gallery.top()).abs() < 0.001);
            assert!((forward.bottom() - gallery.bottom()).abs() < 0.001);
            assert!((back.right() + 2.0 - gallery.left()).abs() < 0.001);
            assert!((gallery.right() + 2.0 - forward.left()).abs() < 0.001);
        }
    }

    #[test]
    fn project_gallery_transition_is_smooth_and_respects_reduced_motion() {
        let first = RunnerAutoApp::project_gallery_interpolate(0.0, 100.0, 1.0 / 60.0, false);
        let second = RunnerAutoApp::project_gallery_interpolate(first, 100.0, 1.0 / 60.0, false);
        assert!(first > 0.0 && first < 100.0);
        assert!(second > first && second < 100.0);
        assert_eq!(RunnerAutoApp::project_gallery_interpolate(0.0, 100.0, 1.0 / 60.0, true), 100.0);
        assert_eq!(RunnerAutoApp::project_gallery_interpolate(25.0, 100.0, 0.0, false), 25.0);
    }

    #[test]
    fn home_grid_breakpoints_collapse_from_three_to_one_column() {
        assert_eq!(style::home_columns_for_width(900.0), 3);
        assert_eq!(style::home_columns_for_width(999.0), 3);
        assert_eq!(style::home_columns_for_width(899.0), 2);
        assert_eq!(style::home_columns_for_width(640.0), 2);
        assert_eq!(style::home_columns_for_width(639.0), 1);
        assert_eq!(style::home_columns_for_width(320.0), 1);
    }

    /// (nome, largura útil da Home, altura da janela). A largura útil é a da janela
    /// menos as margens laterais do painel central (3,5% da largura, 16 a 40 px).
    fn gallery_window_modes() -> [(&'static str, f32, f32); 7] {
        let inner = |w: f32| w - 2.0 * (w * 0.035).clamp(16.0, 40.0);
        [
            ("pequena", inner(800.0), 600.0),
            ("padrão", inner(1240.0), 840.0),
            ("média", inner(1500.0), 900.0),
            ("grande", inner(1920.0), 1080.0),
            ("muito grande", inner(2560.0), 1440.0),
            ("tela cheia 4K", inner(3840.0), 2160.0),
            ("tela cheia ultrawide", inner(3440.0), 1440.0),
        ]
    }

    #[test]
    fn project_gallery_fits_five_cards_at_compact_desktop_widths() {
        let m = style::project_gallery_metrics(764.0, 600.0);
        assert!(m.block_width <= 764.0);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(m.gallery_width, m.card_width, m.gap), 5);
        assert!((m.card_width * style::PROJECT_CARD_ASPECT - m.card_height).abs() < 0.01);
    }

    #[test]
    fn project_gallery_arrows_flank_the_strip_on_every_width() {
        // O bloco (seta + faixa + seta) precisa caber na área disponível em qualquer
        // largura de janela, inclusive estreita, e sem panic em alturas extremas.
        for width in [200.0, 360.0, 640.0, 1240.0, 1900.0, 3700.0] {
            for height in [1.0, 300.0, 840.0, 2160.0] {
                let m = style::project_gallery_metrics(width, height);
                assert!(m.block_width <= width.max(1.0) + m.card_width, "bloco {} em {width}", m.block_width);
                assert!(m.gallery_width <= m.block_width);
                assert!(m.card_width >= style::PROJECT_CARD_MIN_WIDTH);
                assert!((m.card_width * style::PROJECT_CARD_ASPECT - m.card_height).abs() < 0.01);
                let visible = RunnerAutoApp::project_gallery_columns_for_width(m.gallery_width, m.card_width, m.gap);
                assert!((1..=5).contains(&visible));
            }
        }
        // Janela padrão: cinco cards visíveis; os quatro restantes percorrem quatro passos.
        let m = style::project_gallery_metrics(1156.0, 840.0);
        assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(m.gallery_width, m.card_width, m.gap), 5);
        let content = HomeProjectCard::ALL.len() as f32 * m.card_width
            + (HomeProjectCard::ALL.len() - 1) as f32 * m.gap;
        let steps = (content - m.gallery_width) / (m.card_width + m.gap);
        let expected = (HomeProjectCard::ALL.len() - 5) as f32;
        assert!((steps - expected).abs() <= 0.01, "esperados {expected} passos, obtido {steps}");
    }

    #[test]
    fn project_gallery_cards_grow_proportionally_with_the_window() {
        let mut previous_width = 0.0;
        for (mode, total, height) in gallery_window_modes().into_iter().take(5) {
            let m = style::project_gallery_metrics(total, height);
            // O card cresce a cada modo e respeita a proporção.
            assert!(m.card_width > previous_width, "{mode}: {} <= {previous_width}", m.card_width);
            previous_width = m.card_width;
            assert!((m.card_height / m.card_width - style::PROJECT_CARD_ASPECT).abs() < 0.001, "{mode}");
            // Nunca ocupa mais de 23% da altura da janela (as colunas continuam visíveis).
            assert!(m.card_height <= height * style::PROJECT_CARD_MAX_HEIGHT_RATIO + 0.01, "{mode}: {}", m.card_height);
            // Os cinco cards continuam visíveis e o bloco cabe na área útil.
            assert_eq!(RunnerAutoApp::project_gallery_columns_for_width(m.gallery_width, m.card_width, m.gap), 5, "{mode}");
            assert!(m.block_width <= total + 0.01, "{mode}");
        }
        // Janela padrão mantém ~212x148 (o tamanho aprovado nos prints).
        let (_, total, height) = gallery_window_modes()[1];
        let m = style::project_gallery_metrics(total, height);
        assert!((205.0..=220.0).contains(&m.card_width), "{}", m.card_width);
        // Tela cheia: cards bem maiores que o antigo teto de 215x150.
        let (_, total, height) = gallery_window_modes()[3];
        let m = style::project_gallery_metrics(total, height);
        assert!(m.card_width > 300.0 && m.card_height > 210.0, "{}x{}", m.card_width, m.card_height);
    }

    #[test]
    fn project_gallery_fullscreen_modes_stay_within_the_height_budget() {
        // Em telas muito largas e baixas a altura limita o card; a faixa fica centrada.
        for (mode, total, height) in gallery_window_modes().into_iter().skip(4) {
            let m = style::project_gallery_metrics(total, height);
            assert!(m.card_height <= height * style::PROJECT_CARD_MAX_HEIGHT_RATIO + 0.01, "{mode}");
            assert!(m.block_width <= total + 0.01, "{mode}");
            let scale = style::project_card_scale(m.card_width);
            assert!(scale > 1.5 && scale <= 3.2, "{mode}: escala {scale}");
        }
    }

    #[test]
    fn project_gallery_gap_is_compact_and_proportional() {
        // A faixa recebeu mais largura; o espaçamento foi reduzido para os cards crescerem.
        let default = style::project_gallery_metrics(1156.0, 840.0);
        assert!(default.gap >= 8.0 && default.gap <= 12.0, "{}", default.gap);
        let large = style::project_gallery_metrics(1840.0, 1080.0);
        assert!(large.gap > default.gap && large.gap <= 16.0);
        for (_, total, height) in gallery_window_modes() {
            let m = style::project_gallery_metrics(total, height);
            assert!(m.gap >= 8.0 && m.gap <= 16.0);
            assert!(m.gap <= m.card_width * 0.10, "espaço desproporcional ao card");
            assert!((m.block_width - total).abs() < 0.1, "a faixa deve ocupar toda a largura útil");
        }
    }

    #[test]
    fn project_card_details_scale_with_the_card() {
        assert!((style::project_card_scale(style::PROJECT_CARD_REFERENCE_WIDTH) - 1.0).abs() < 0.001);
        assert_eq!(style::project_card_scale(10.0), 0.75);
        assert_eq!(style::project_card_scale(5000.0), 3.2);
        assert!((8.0..=24.0).contains(&style::project_card_rounding(112.0)));
        assert!(style::project_card_rounding(600.0) > style::project_card_rounding(212.0));
    }

    #[test]
    fn carousel_arrow_buttons_are_larger_and_spaced_from_cards() {
        // Os anéis circulares passam a ter ~32 px de diâmetro e os cards ganham respiro.
        let m = style::project_gallery_metrics(1156.0, 840.0);
        let half = style::carousel_chevron_half_height(m.card_height);
        let ring = style::carousel_control_ring_radius(m.arrow_width, m.card_height);
        assert!(m.arrow_width >= 35.0, "área clicável: {}", m.arrow_width);
        assert!(m.arrow_gap >= 9.0, "afastamento dos cards: {}", m.arrow_gap);
        assert!(ring * 2.0 >= 30.0, "diâmetro do círculo: {}", ring * 2.0);
        assert!(half * 2.0 >= 12.0 && half * 2.0 <= 15.0, "chevron: {}", half * 2.0);
        for (_, total, height) in gallery_window_modes() {
            let m = style::project_gallery_metrics(total, height);
            let half = style::carousel_chevron_half_height(m.card_height);
            let ring = style::carousel_control_ring_radius(m.arrow_width, m.card_height);
            assert!(ring * 2.0 >= 28.0, "círculo insuficiente em {total}: {}", ring * 2.0);
            assert!(half * 2.0 <= 18.0 + 0.01);
            // O ícone e o círculo cabem com folga dentro da área lateral.
            assert!(half * 1.1 * 2.0 < m.arrow_width);
            assert!(ring * 2.0 < m.arrow_width);
        }
    }

    #[test]
    fn local_library_keeps_separate_gpu_variants_and_dedupes_per_project_gpu() {
        let make_record = |gpu: GpuVendor, folder: &str, installed_at: &str| ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(gpu),
            version: "v2.1.1".to_string(),
            path: PathBuf::from("ports").join(gpu.label().replace(" Radeon", "")).join("MiniXS").join(folder),
            executable: PathBuf::from("ports").join(gpu.label().replace(" Radeon", "")).join("MiniXS").join(folder).join("MiniXS.exe"),
            installed_at: installed_at.to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let mut records = vec![
            make_record(GpuVendor::Amd, "amd-old", "2026-12-10 10:00:00"),
            make_record(GpuVendor::Amd, "amd-new", "2026-12-11 12:00:00"),
            make_record(GpuVendor::Nvidia, "nvidia", "2026-12-09 12:00:00"),
        ];
        let removed = dedupe_library_engine_records(&mut records, None);
        assert_eq!(removed, 1);
        assert_eq!(records.len(), 2);
        assert!(records.iter().any(|record| external_engine_record_gpu(record) == Some(GpuVendor::Amd) && record.path.ends_with("amd-new")));
        assert!(records.iter().any(|record| external_engine_record_gpu(record) == Some(GpuVendor::Nvidia) && record.path.ends_with("nvidia")));
    }

    #[test]
    fn unknown_legacy_gpu_metadata_is_not_assumed_to_match_current_gpu() {
        let mut record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Unknown),
            version: "legacy".to_string(),
            path: PathBuf::from("Engines/MiniXS/legacy"),
            executable: PathBuf::from("Engines/MiniXS/legacy/MiniXS.exe"),
            installed_at: "legacy".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        assert_eq!(external_engine_record_gpu(&record), None);
        record.path = PathBuf::from("Ports/AMD/MiniXS/legacy");
        assert_eq!(external_engine_record_gpu(&record), Some(GpuVendor::Amd));
    }

    #[test]
    fn vodka_supports_nvidia_and_experimental_rdna2_amd_in_catalog_and_install_layout() {
        let mut stable = test_release("VODKA", "v0.7.0", "VODKA", "vodka-win64.zip");
        stable.prerelease = false;
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Amd, &stable));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia, &stable));
        let mut old = stable.clone();
        old.tag_name = "v0.6.9".to_string();
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Amd, &old));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia, &old));
        let mut rc = stable.clone();
        rc.tag_name = "v0.7.6-rc.1".to_string();
        rc.prerelease = true;
        assert!(!engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Amd, &rc));
        assert!(engine_release_supported_for_gpu(HomeProjectCard::Vodka, GpuVendor::Nvidia, &rc));
        assert!(HomeProjectCard::filtered(1).contains(&HomeProjectCard::Vodka));
        assert!(HomeProjectCard::filtered(2).contains(&HomeProjectCard::Vodka));
        assert!(!HomeProjectCard::filtered(2).contains(&HomeProjectCard::Jaxe), "JAXE é AMD-only e não deve aparecer no filtro NVIDIA");
        assert!(HomeProjectCard::filtered(1).contains(&HomeProjectCard::ProjectKovak));
        assert!(HomeProjectCard::filtered(2).contains(&HomeProjectCard::ProjectKovak));
        assert!(HomeProjectCard::filtered(1).contains(&HomeProjectCard::Shadder));
        assert!(HomeProjectCard::filtered(2).contains(&HomeProjectCard::Shadder));
    }

    #[test]
    fn vodka_amd_detection_requires_a_recognizable_rdna2_or_newer_model() {
        assert!(vodka_amd_gpu_is_rdna2_plus(&["AMD Radeon RX 9060 XT".to_string()]));
        assert!(vodka_amd_gpu_is_rdna2_plus(&["AMD Radeon RX 6800".to_string()]));
        assert!(vodka_amd_gpu_is_rdna2_plus(&["AMD Radeon 780M".to_string()]));
        assert!(!vodka_amd_gpu_is_rdna2_plus(&["AMD Radeon RX 580".to_string()]));
        assert!(!vodka_amd_gpu_is_rdna2_plus(&["AMD Radeon Graphics".to_string()]));
    }

    #[test]
    fn external_engine_paths_are_separated_by_gpu_for_vodka_amd_and_nvidia() {
        let root = PathBuf::from("C:/Games/RunnerAuto");
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::MiniXs, GpuVendor::Amd).unwrap(),
            root.join(if cfg!(target_os="linux"){"Ports/Linux"}else{"Ports"}).join("AMD").join("MiniXS")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::MiniXs, GpuVendor::Nvidia).unwrap(),
            root.join(if cfg!(target_os="linux"){"Ports/Linux"}else{"Ports"}).join("NVIDIA").join("MiniXS")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::Vodka, GpuVendor::Nvidia).unwrap(),
            root.join(if cfg!(target_os="linux"){"Ports/Linux"}else{"Ports"}).join("NVIDIA").join("VODKA")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::Vodka, GpuVendor::Amd).unwrap(),
            root.join(if cfg!(target_os="linux"){"Ports/Linux"}else{"Ports"}).join("AMD").join("VODKA")
        );
        assert_eq!(external_engine_install_parent(&root, HomeProjectCard::SherexAmd, GpuVendor::Amd).unwrap(), root.join(if cfg!(target_os="linux"){"Ports/Linux"}else{"Ports"}).join("AMD").join("Sherex-AMD"));
        assert!(external_engine_install_parent(&root, HomeProjectCard::SherexAmd, GpuVendor::Nvidia).is_err());
        assert_eq!(external_engine_install_parent(&root, HomeProjectCard::Jaxe, GpuVendor::Amd).unwrap(), root.join("Ports").join("AMD").join("JAXE"));
        assert!(external_engine_install_parent(&root, HomeProjectCard::Jaxe, GpuVendor::Nvidia).is_err());
        assert!(external_engine_install_parent(&root, HomeProjectCard::MiniXs, GpuVendor::Intel).is_err());
    }

    #[test]
    fn external_engine_compatibility_requires_supported_os_gpu_and_cpu() {
        assert!(external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Nvidia, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Linux, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Nvidia, false));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Linux, GpuVendor::Nvidia, true));
        assert!(external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Linux, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Linux, GpuVendor::Amd, true));
    }

    #[test]
    fn home_layout_breakpoints_keep_every_column_in_the_flow() {
        assert_eq!(style::home_columns_for_width(0.0), 1);
        assert_eq!(style::home_columns_for_width(639.9), 1);
        assert_eq!(style::home_columns_for_width(640.0), 2);
        assert_eq!(style::home_columns_for_width(899.9), 2);
        assert_eq!(style::home_columns_for_width(1000.0), 3);
    }

    #[test]
    fn release_labels_are_truncated_without_losing_the_full_release_value() {
        let full = "LarpCity v1.3.1-amd-rc.3 — Windows AMD FULL";
        assert_eq!(truncate_release_label(full, 1000.0), full);
        let compact = truncate_release_label(full, 110.0);
        assert!(compact.ends_with('…'));
        assert!(compact.chars().count() < full.chars().count());
    }

    #[test]
    fn gpu_detection_prefers_discrete_over_intel_and_rejects_ambiguous_dual_gpu() {
        let amd_plus_intel = vec!["AMD Radeon RX 9060 XT".to_string(), "Intel UHD Graphics".to_string()];
        let nvidia_plus_intel = vec!["NVIDIA GeForce RTX".to_string(), "Intel UHD Graphics".to_string()];
        let amd_plus_nvidia = vec!["AMD Radeon RX".to_string(), "NVIDIA GeForce RTX".to_string()];
        assert_eq!(classify_gpu_names(&amd_plus_intel), GpuVendor::Amd);
        assert_eq!(classify_gpu_names(&nvidia_plus_intel), GpuVendor::Nvidia);
        assert_eq!(classify_gpu_names(&amd_plus_nvidia), GpuVendor::Unknown);

        let mut detected_order = vec!["Intel UHD Graphics".to_string(), "AMD Radeon RX 9060 XT".to_string()];
        prioritize_gpu_names(&mut detected_order, GpuVendor::Amd);
        assert!(detected_order[0].contains("AMD Radeon"));
    }

    #[test]
    fn real_v121_release_resolves_per_gpu() {
        let body = "## LARP `v1.2.1` (NVIDIA · AMD · Linux/Proton)\n- **`main` (Windows NVIDIA):** 2d63cd7\n- **`amd-test` (Windows AMD):** 0b5e87d\n- **`linux-test` (Linux / Proton):** dbba389";
        let names = ["larp-v1.2.1-windows-FULL.zip", "larp-v1.2.1-windows-UPDATE.zip", "larp-v1.2.1-windows-amd-FULL.zip",
            "larp-v1.2.1-windows-amd-UPDATE.zip", "larp-v1.2.1-linux-FULL.zip", "larp-v1.2.1-linux-UPDATE.zip"];
        let mut release = test_release("LARP v1.2.1", "v1.2.1", body, names[0]);
        release.prerelease = false;
        release.assets = names.iter().map(|n| GithubAsset { name: n.to_string(), browser_download_url: "https://example.invalid/x.zip".into(), size: 1, digest: None }).collect();
        let amd = choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Amd, true).unwrap();
        assert_eq!(amd.name, "larp-v1.2.1-windows-amd-FULL.zip");
        let nv = choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Nvidia, true).unwrap();
        assert_eq!(nv.name, "larp-v1.2.1-windows-FULL.zip");
        let lx = choose_asset(ProjectKind::LarpCity, &release, TargetOs::Linux, GpuVendor::Amd, true).unwrap();
        assert_eq!(lx.name, "larp-v1.2.1-linux-FULL.zip");
    }

    #[test]
    fn official_larpcity_release_assets_are_selected_by_gpu() {
        let mut nvidia_release = test_release(
            "LarpCity v1.3.1-rc.3 — Windows NVIDIA",
            "v1.3.1-rc.3",
            "Stable Windows NVIDIA package.",
            "larp-v1.3.1-rc.3-windows-nvidia-FULL.zip",
        );
        nvidia_release.assets = vec![GithubAsset {
            name: "larp-v1.3.1-rc.3-windows-nvidia-FULL.zip".to_string(),
            browser_download_url: "https://example.invalid/nvidia.zip".to_string(),
            size: 1024, digest: None,
        }];
        assert!(choose_asset(ProjectKind::LarpCity, &nvidia_release, TargetOs::Windows, GpuVendor::Nvidia, true).is_some());
        assert!(choose_asset(ProjectKind::LarpCity, &nvidia_release, TargetOs::Windows, GpuVendor::Amd, true).is_none());

        let mut amd_release = test_release(
            "LarpCity v1.3.1-amd-rc.3 — Windows AMD",
            "v1.3.1-amd-rc.3",
            "AMD Radeon pre-release.",
            "larp-v1.3.1-amd-rc.3-windows-amd-FULL.zip",
        );
        amd_release.assets = vec![GithubAsset {
            name: "larp-v1.3.1-amd-rc.3-windows-amd-FULL.zip".to_string(),
            browser_download_url: "https://example.invalid/amd.zip".to_string(),
            size: 1024, digest: None,
        }];
        assert!(choose_asset(ProjectKind::LarpCity, &amd_release, TargetOs::Windows, GpuVendor::Amd, true).is_some());
        assert!(choose_asset(ProjectKind::LarpCity, &amd_release, TargetOs::Windows, GpuVendor::Nvidia, true).is_none());
    }

    #[test]
    fn neo_selects_the_matching_windows_gpu_asset() {
        let mut release = test_release(
            "LarpCity Neo — Test 5 (Windows NVIDIA and AMD)",
            "neo-t5",
            "Experimental. Windows NVIDIA and AMD.",
            "larpcity-neo-t5-windows-nvidia-FULL.zip",
        );
        release.assets = [
            "larpcity-neo-t5-windows-nvidia-FULL.zip",
            "larpcity-neo-t5-windows-amd-FULL.zip",
        ].iter().map(|name| GithubAsset {
            name: (*name).to_string(),
            browser_download_url: "https://example.invalid/package.zip".to_string(),
            size: 1024,
            digest: None,
        }).collect();

        let nvidia = choose_asset(ProjectKind::LarpNeo, &release, TargetOs::Windows, GpuVendor::Nvidia, true).unwrap();
        let amd = choose_asset(ProjectKind::LarpNeo, &release, TargetOs::Windows, GpuVendor::Amd, true).unwrap();
        assert!(nvidia.name.contains("nvidia"));
        assert!(amd.name.contains("amd"));
        assert!(choose_asset(ProjectKind::LarpNeo, &release, TargetOs::Linux, GpuVendor::Nvidia, true).is_none());
        assert!(choose_asset(ProjectKind::LarpNeo, &release, TargetOs::Windows, GpuVendor::Intel, true).is_none());
    }

    #[test]
    fn unified_release_title_does_not_hide_amd_asset() {
        let mut release = test_release("LARP v1.2.1 (NVIDIA · AMD · Linux)", "v1.2.1", "`main` (Windows NVIDIA)", "larp-v1.2.1-windows-FULL.zip");
        let mut amd = release.assets[0].clone();
        amd.name = "larp-v1.2.1-windows-amd-FULL.zip".into();
        release.assets.push(amd);
        let found = choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Amd, true).unwrap();
        assert!(found.name.contains("amd"));
    }

    #[test]
    fn stable_release_comes_before_newer_rc() {
        let mut rc = test_release("rc", "v1.3.1-rc.1", "", "larp-v1.3.1-windows-amd-FULL.zip");
        let mut stable = test_release("stable", "v1.3.0", "", "larp-v1.3.0-windows-amd-FULL.zip");
        rc.prerelease = true;
        stable.prerelease = false;
        let list = available_release_options(ProjectKind::LarpCity, &[rc, stable], TargetOs::Windows, GpuVendor::Amd);
        assert_eq!(list[0].release.tag_name, "v1.3.0");
    }

    #[test]
    fn release_catalog_never_mixes_gpu_builds() {
        let release = test_release(
            "LarpCity v1.3.1-rc.3-test1 - Windows NVIDIA [Test build]",
            "v1.3.1-rc.3-test1",
            "Test build, not a release. Windows NVIDIA only.",
            "larp-v1.3.1-rc.3-test1-windows-nvidia-UPDATE.zip",
        );
        let amd_catalog = available_release_options(
            ProjectKind::LarpCity,
            &[release.clone()],
            TargetOs::Windows,
            GpuVendor::Amd,
        );
        let nvidia_catalog = available_release_options(
            ProjectKind::LarpCity,
            &[release],
            TargetOs::Windows,
            GpuVendor::Nvidia,
        );
        assert!(amd_catalog.is_empty(), "build NVIDIA não pode aparecer no catálogo AMD");
        assert_eq!(nvidia_catalog.len(), 1, "a build deve continuar disponível para NVIDIA");
    }

    #[test]
    fn nvidia_test_build_is_not_selectable_for_amd() {
        let release = test_release(
            "LarpCity v1.3.1-rc.3-test1 - Windows NVIDIA [Test build]",
            "v1.3.1-rc.3-test1",
            "Test build, not a release. Windows NVIDIA only: don't install it on the AMD, Linux or Arc builds.",
            "larp-v1.3.1-rc.3-test1-windows-nvidia-UPDATE.zip",
        );
        assert!(choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Amd, true).is_none());
    }

    #[test]
    fn nvidia_test_build_remains_available_for_nvidia() {
        let release = test_release(
            "LarpCity v1.3.1-rc.3-test1 - Windows NVIDIA [Test build]",
            "v1.3.1-rc.3-test1",
            "Windows NVIDIA only.",
            "larp-v1.3.1-rc.3-test1-windows-nvidia-UPDATE.zip",
        );
        assert!(choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Nvidia, true).is_some());
    }

    #[test]
    fn amd_package_is_accepted_for_amd() {
        let release = test_release(
            "LarpCity v1.3.0-amd - Windows AMD",
            "v1.3.0-amd",
            "AMD Radeon build.",
            "larp-v1.3.0-windows-amd-FULL.zip",
        );
        assert!(choose_asset(ProjectKind::LarpCity, &release, TargetOs::Windows, GpuVendor::Amd, true).is_some());
    }
}

fn validate_install_destination(root: &Path, required_bytes: u64) -> Result<()> {
    ensure_runnerauto_layout(root).with_context(|| format!("Sem permissão para preparar {}", root.display()))?;
    let probe = root.join(format!(".runnerauto-write-check-{}", std::process::id()));
    File::create(&probe).with_context(|| format!("Sem permissão de escrita em {}", root.display()))?;
    let _ = fs::remove_file(probe);
    let (free, _) = ops::disk_space(root).context("Não foi possível consultar o espaço livre do destino.")?;
    if free < required_bytes {
        bail!(
            "Espaço insuficiente em {}. Necessário: {}; livre: {}.",
            root.display(),
            format_bytes(required_bytes),
            format_bytes(free)
        );
    }
    Ok(())
}

fn install_release(
    option: ReleaseOption,
    install_root: PathBuf,
    platform: TargetOs,
    gpu: GpuVendor,
    auto_sha256: bool,
    previous: Option<Installation>,
    tx: Sender<WorkerEvent>,
) -> Result<Installation> {
    if option.project == ProjectKind::LarpZero && !cpu_supports_avx2() { bail!("Larp Zer0 AMD: AVX2"); }
    if !asset_is_compatible(option.project, &option.release, &option.asset, platform, gpu) {
        bail!("O pacote {} não é compatível com a plataforma/GPU selecionada; a instalação foi bloqueada.", option.asset.name);
    }
    fs::create_dir_all(&install_root).with_context(|| format!("Não foi possível criar {}", install_root.display()))?;
    let folder_name = format!("{}-{}-{}", option.project.slug(), match platform { TargetOs::Windows => "Windows", TargetOs::Linux => "Linux" }, match gpu { GpuVendor::Amd => "AMD", GpuVendor::Nvidia => "NVIDIA", GpuVendor::Intel => "Intel", GpuVendor::Unknown => "GPU" });
    ensure_runnerauto_layout(&install_root)?;
    let ports_root = install_root.join("Ports");
    fs::create_dir_all(&ports_root)?;
    let gpu_group = project_registry::gpu_group(gpu);
    let install_parent = gpu_group.map(|group| ports_root.join(group)).unwrap_or_else(|| ports_root.clone());
    if platform!=TargetOs::Linux {fs::create_dir_all(&install_parent)?;}
    let (install_parent,folder_name)=if platform==TargetOs::Linux{
        let group=storage_layout::group(gpu);
        #[cfg(target_os="linux")]
        let parent=storage_layout::linux_group(&install_root,group)?;
        #[cfg(not(target_os="linux"))]
        let parent=ports_root.join("Linux").join(group);
        (parent,option.project.slug().to_owned())
    }else{(install_parent,folder_name)};
    let destination = install_parent.join(&folder_name);
    if platform==TargetOs::Linux && fs::symlink_metadata(&destination).is_ok(){
        anyhow::ensure!(is_plain_layout_directory(&destination) && destination.join("runnerauto.json").is_file(),"RA-FOLDER-CONFLICT {}",destination.display());
    }
    let is_update_asset = option.asset.name.to_ascii_lowercase().contains("update");
    if is_update_asset && !destination.exists() {
        bail!("O pacote {} é apenas UPDATE e não existe uma instalação para atualizar.", option.asset.name);
    }

    #[cfg(all(target_os="linux",not(test)))]
    if platform == TargetOs::Linux && option.project == ProjectKind::LarpCity {
        proton::setup::install_latest(&tx)?;
    }

    let working = install_parent.join(format!(".runnerauto-stage-{}", Local::now().format("%Y%m%d%H%M%S%3f")));
    let download_dir = install_root.join("Download").join("ports")
        .join(storage_layout::group(gpu)).join(option.project.slug())
        .join(ops::safe_filename(&option.release.tag_name));
    fs::create_dir_all(&download_dir)?;
    if working.exists() { fs::remove_dir_all(&working)?; }
    fs::create_dir_all(&working)?;
    let archive_path = download_dir.join(ops::safe_filename(&option.asset.name));

    install_step(&tx, InstallStage::Download, false);
    let _ = tx.send(WorkerEvent::Status(format!("Baixando {} ({})...", option.asset.name, format_bytes(option.asset.size))));
    let part = archive_path.with_extension("part");
    download_asset(&option.asset, &part, &tx)?;
    fs::rename(&part, &archive_path)?;
    install_step(&tx, InstallStage::Download, true);
    let verified_sha256 = match verify_release_asset_sha256(&option.asset, &option.release.assets, &archive_path, &download_dir, auto_sha256, &tx) {
        Ok(hash) => hash,
        Err(error) => {
            let _ = fs::remove_dir_all(&working);
            let _ = fs::remove_file(&archive_path);
            return Err(error);
        }
    };
    let _ = tx.send(WorkerEvent::Status(if verified_sha256.is_some() {
        "SHA-256 confirmado. Extraindo arquivos...".to_string()
    } else {
        "Extraindo arquivos sem confirmação SHA-256; consulte o aviso de integridade.".to_string()
    }));

    if verified_sha256.is_some() { install_step(&tx, InstallStage::Integrity, true); }
    install_step(&tx, InstallStage::Extraction, false);
    let extracted = working.join("extracted");
    fs::create_dir_all(&extracted)?;
    extract_zip_safe(&archive_path, &extracted)?;
    install_step(&tx, InstallStage::Extraction, true);
    let package_root = locate_package_root(&extracted);

    let installed_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    // Both full and incremental packages are assembled away from the live installation.
    // This prevents a failed UPDATE copy from leaving a half-updated playable tree.
    install_step(&tx, InstallStage::PrepareVersion, false);
    let new_tree = working.join("new-install");
    fs::create_dir_all(&new_tree)?;
    if is_update_asset {
        let _ = tx.send(WorkerEvent::Status("Preparando UPDATE isoladamente...".to_string()));
        ops::copy_tree_merge(&destination, &new_tree)?;
        ops::copy_tree_merge(&package_root, &new_tree)?;
    } else {
        let _ = tx.send(WorkerEvent::Status("Preparando a nova versão e preservando dados existentes...".to_string()));
        ops::copy_tree_merge(&package_root, &new_tree)?;
        if destination.exists() {
            preserve_user_data(&destination, &new_tree)?;
        }
    }
    if platform == TargetOs::Windows && new_tree.join("bin/larp.exe").is_file() {
        integrations::runtimes::prepare(port_manager::native_card(option.project), &new_tree.join("bin/larp.exe"),
            gpu, &new_tree.join("logs"), &new_tree, Some(&tx))?;
    }
    if option.project == ProjectKind::LarpZero {
        larp_zero::prepare(&new_tree)?;
        // Keep the separate launcher settings together with the existing profile.
        for file in ["config/options.ini", "config/user.env"] {
            let old = destination.join(file);
            if old.symlink_metadata().is_ok_and(|m| m.is_file()) && new_tree.join(file).is_file() {
                fs::copy(old, new_tree.join(file))?;
            }
        }
    }
    install_step(&tx, InstallStage::PrepareVersion, true);
    install_step(&tx, InstallStage::ActivateVersion, false);
    let reinstall = previous.as_ref().is_some_and(|old| old.version == option.release.tag_name
        && old.project == option.project && old.platform == platform && old.gpu == gpu
        && fs::canonicalize(&destination).is_ok_and(|p|fs::canonicalize(&old.path).ok()==Some(p)));
    if reinstall {
        engine_replace::preserve(&destination, &new_tree)?;
        engine_replace::swap(&new_tree, &destination, true)?;
    } else if destination.exists() {
        // Preserve the original until the new tree is successfully activated.
        // Keep the previous version in a project-scoped directory, not a shared pool.
        let rollback_root = install_parent.join(".runnerauto-rollback").join(&folder_name);
        fs::create_dir_all(&rollback_root)?;
        let snapshot = rollback_root.join(format!("{}-{}", Local::now().format("%Y%m%d%H%M%S%3f"),
            ops::safe_filename(previous.as_ref().map(|p| p.version.as_str()).unwrap_or("unknown"))));
        if let Some(record) = previous.as_ref().filter(|r| r.path == destination) {
            rollback::prepare_snapshot(record, &snapshot)?;
        }
        fs::rename(&destination, &snapshot)
            .with_context(|| "Não foi possível preservar a versão anterior; feche o jogo e tente novamente.")?;
        if let Err(error) = fs::rename(&new_tree, &destination) {
            // Do not hide a failed recovery: report both errors if necessary.
            match fs::rename(&snapshot, &destination) {
                Ok(()) => return Err(error).context("Falha na ativação; instalação anterior restaurada."),
                Err(recovery) => bail!("Falha na ativação: {error}; falha na recuperação: {recovery}. Backup preservado em {}", snapshot.display()),
            }
        }
        // The snapshot is intentionally retained. A separate, validated restore
        // operation is required before exposing a rollback action in the UI.
    } else {
        let staged = Installation {
            id: ops::make_installation_id(option.project, &destination),
            project: option.project, version: option.release.tag_name.clone(), platform, gpu,
            path: new_tree.clone(), install_root: install_root.clone(), installed_at: installed_at.clone(),
            game_dir: None, applied_profile: None, applied_profile_revision: 0,
        };
        let pending = PendingEngineDirectory::new(working.clone());
        let recovery = recovery::prepare(&staged,&tx)?;
        fs::rename(&new_tree, &destination).with_context(|| "Não foi possível finalizar a instalação.")?;
        recovery.commit();
        pending.commit();
    }

    install_step(&tx, InstallStage::ActivateVersion, true);
    install_step(&tx, InstallStage::Finalize, false);
    let _ = fs::remove_dir_all(&working);

    let old_record = previous.clone();
    let id = previous
        .as_ref()
        .map(|p| p.id.clone())
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| ops::make_installation_id(option.project, &destination));
    let record = Installation {
        id,
        project: option.project,
        version: option.release.tag_name.clone(),
        platform,
        gpu,
        path: destination,
        install_root,
        installed_at,
        game_dir: previous.and_then(|p| p.game_dir),
        // Pacote novo/atualizado: aplicar perfil novamente na próxima seleção/inicialização.
        applied_profile: None,
        applied_profile_revision: 0,
    };

    ops::write_marker(&record);
    if let Some(old) = &old_record { backup::carry_over(old, &record); }
    if let Some(hash) = verified_sha256 {
        write_integrity_receipt(&record.path, option.project.releases_url(), &option.release.tag_name, &option.asset.name, &hash)?;
    } else {
        clear_integrity_receipt(&record.path);
    }
    install_step(&tx, InstallStage::Finalize, true);
    Ok(record)
}

fn declared_sha256(asset:&GithubAsset)->Result<Option<String>>{
    let Some(raw)=asset.digest.as_deref().map(str::trim).filter(|v|!v.is_empty()) else{return Ok(None)};
    if let Some(hash)=normalize_sha256(raw){return Ok(Some(hash))}
    if let Some((kind,_))=raw.split_once(':') {
        if matches!(kind.to_ascii_lowercase().as_str(),"sha1"|"sha512"|"md5"){return Ok(None)}
    }
    bail!("RA-SHA256-INVALID · {}",asset.name)
}

fn download_asset(asset: &GithubAsset, target: &Path, tx: &Sender<WorkerEvent>) -> Result<()> {
    download_limited(asset,target,tx,MAX_ARCHIVE_BYTES)
}
fn download_limited(asset: &GithubAsset, target: &Path, tx: &Sender<WorkerEvent>,limit:u64) -> Result<()> {
    download_with_progress(asset,target,tx,limit,None)
}
fn download_with_progress(asset:&GithubAsset,target:&Path,tx:&Sender<WorkerEvent>,limit:u64,part:Option<(u64,u64)>)->Result<()> {
    let progress=|done,total| match part {
        Some((offset,full))=>WorkerEvent::Progress(offset+done,full),
        None=>WorkerEvent::Progress(done,total),
    };
    let digest=declared_sha256(asset)?;
    anyhow::ensure!(asset.size<=limit,"RA-ASSET-SIZE");
    let client = package_client_builder().timeout(Duration::from_secs(600)).user_agent(USER_AGENT).build()?;
    let mut response = None;
    let mut last_error = None;
    for attempt in 0..3 {
        match client.get(&asset.browser_download_url).send() {
            Ok(reply) => match reply.error_for_status() {
                Ok(ok) => { response = Some(ok); break; }
                Err(error) => {
                    let retryable = error.status().is_some_and(|status| matches!(status.as_u16(), 502 | 503 | 504 | 429));
                    if !retryable || attempt == 2 { return Err(error).with_context(|| format!("Falha ao baixar {}.", asset.name)); }
                    last_error = Some(error);
                }
            },
            Err(error) => {
                if attempt == 2 { return Err(error).with_context(|| format!("Falha de conexão ao baixar {}.", asset.name)); }
                last_error = Some(error);
            }
        }
        // Backoff curto e limitado: 500 ms, depois 1 s. Não cria tarefa em segundo plano.
        thread::sleep(Duration::from_millis(500 * (attempt as u64 + 1)));
    }
    let mut response = response.context("O download não pôde ser iniciado após três tentativas.")
        .with_context(|| last_error.map(|error| format!("Última falha: {error:#}")).unwrap_or_else(|| "Nenhum detalhe adicional foi retornado.".to_string()))?;
    if let Some(length) = response.content_length() {
        if length > limit { bail!("O pacote excede o limite de download configurado."); }
    }
    let expected = response.content_length();
    let total = expected.unwrap_or(asset.size);
    static DOWNLOAD_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = DOWNLOAD_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let partial = target.with_file_name(format!("{}.{}.{sequence}.runnerauto.part", target.file_name().context("Arquivo sem nome")?.to_string_lossy(), std::process::id()));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&partial)
        .with_context(|| format!("Arquivo temporário ocupado: {}", partial.display()))?;
    let result = (|| -> Result<u64> {
        let mut buffer = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        let mut hash=Sha256::new();
        let mut last_sent = 0u64;
        loop {
            let count = response.read(&mut buffer)?;
            if count == 0 { break; }
            done = done.checked_add(count as u64).context("Tamanho de download inválido.")?;
            if done > limit { bail!("O pacote excede o limite de download configurado."); }
            hash.update(&buffer[..count]);
            file.write_all(&buffer[..count])?;
            if total > 0 && (done - last_sent).saturating_mul(200) >= total {
                last_sent = done;
                let _ = tx.send(progress(done, total));
            }
        }
        if expected.is_some_and(|length| length != done) || (asset.size != 0 && asset.size != done) || done == 0 {
            bail!("Download incompleto: {} bytes recebidos.", done);
        }
        if let Some(value)=digest {
            let actual=hex::encode(hash.finalize());
            if actual!=value {bail!("RA-INTEGRITY-FAILED\nSHA-256\nPacote: {}\nSHA-256 esperado: {}\nSHA-256 calculado: {}",asset.name,value,actual)}
        }
        file.sync_all()?;
        Ok(done)
    })();
    drop(file);
    let done = match result.and_then(|done| {
        fs::rename(&partial, target).context("Não foi possível publicar o download completo.")?;
        Ok(done)
    }) {
        Ok(done) => done,
        Err(error) => { let _ = fs::remove_file(&partial); return Err(error); }
    };
    let _ = tx.send(progress(done, total.max(done)));

    Ok(())
}

// Limits are deliberately independent: a small archive with millions of tiny files
// must not exhaust the filesystem, and a single inflated entry must be bounded.
const MAX_ARCHIVE_ENTRIES: usize = 100_000;
const MAX_ARCHIVE_ENTRY_BYTES: u64 = 8 * 1024 * 1024 * 1024;

fn extract_zip_safe(archive_path: &Path, destination: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file).context("O arquivo baixado não é um ZIP válido.")?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        bail!("O pacote contém entradas demais para uma extração segura.");
    }
    // Preflight all entries before writing anything. Never silently skip unsafe paths.
    let mut total = 0u64;
    let mut paths = HashSet::new();
    // SHADDER ships Windows separators even when extracted on Linux.
    let normalized = |name: &str| -> Result<PathBuf> {
        let path = name.replace('\\', "/");
        anyhow::ensure!(!path.starts_with('/') && !path.contains(':') && !path.split('/').any(|s|s==".." || s=="."), "RA-ZIP-PATH");
        Ok(PathBuf::from(path))
    };
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        entry.enclosed_name().context("O ZIP contém um caminho inválido ou externo.")?;
        let relative = normalized(entry.name())?;
        if relative.as_os_str().is_empty() { bail!("O ZIP contém uma entrada sem nome."); }
        let key = relative.to_string_lossy().replace('\\', "/").to_lowercase();
        if !paths.insert(key) { bail!("O ZIP contém caminhos duplicados."); }
        // UNIX symlinks must not be followed or materialized as regular files.
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
            bail!("O ZIP contém um link simbólico não permitido.");
        }
        if entry.size() > MAX_ARCHIVE_ENTRY_BYTES {
            bail!("O ZIP contém um arquivo acima do limite individual de segurança.");
        }
        total = total.checked_add(entry.size()).context("Tamanho total do ZIP inválido.")?;
        if total > MAX_ARCHIVE_BYTES { bail!("O conteúdo extraído excede o limite de segurança de 30 GB."); }
    }
    fs::create_dir_all(destination)?;
    let canonical_destination = fs::canonicalize(destination)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let relative = normalized(entry.name())?;
        let output = destination.join(&relative);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
            // Refuse pre-existing symlinks/junctions that could redirect writes.
            let resolved = fs::canonicalize(parent)?;
            if !resolved.starts_with(&canonical_destination) {
                bail!("Destino do ZIP redirecionado para fora da pasta permitida.");
            }
        }
        if entry.is_dir() || entry.name().ends_with('\\') {
            fs::create_dir_all(&output)?;
            if !fs::canonicalize(&output)?.starts_with(&canonical_destination) {
                bail!("Diretório do ZIP fora da pasta permitida.");
            }
        } else {
            // create_new prevents overwriting files and following existing links.
            let mut outfile = OpenOptions::new().write(true).create_new(true).open(&output)
                .with_context(|| format!("Não foi possível criar {} com segurança", output.display()))?;
            let declared_size = entry.size();
            let copied = io::copy(&mut (&mut entry).take(declared_size.saturating_add(1)), &mut outfile)?;
            if copied != declared_size { bail!("Tamanho extraído diferente do declarado no ZIP."); }
        }
    }
    Ok(())
}

fn locate_package_root(extracted: &Path) -> PathBuf {
    let entries: Vec<_> = WalkDir::new(extracted).max_depth(6).into_iter().filter_map(|entry| entry.ok()).collect();
    // Scripts/launchers têm prioridade sobre bin\larp.exe para não instalar apenas a pasta bin.
    for entry in &entries {
        if !entry.file_type().is_file() { continue; }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if matches!(name.as_str(), "configure.cmd" | "configure.bat" | "configure.sh" | "series-x.cmd" | "series-s.cmd" | "launcher.exe" | "launcher.cmd") {
            let parent = entry.path().parent().unwrap_or(extracted);
            return if parent.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("bin")).unwrap_or(false) { parent.parent().unwrap_or(extracted).to_path_buf() } else { parent.to_path_buf() };
        }
    }
    for entry in &entries {
        if entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("larp.exe") && entry.path().parent().map(|p| p.ends_with("bin")).unwrap_or(false) {
            return entry.path().parent().and_then(Path::parent).unwrap_or(extracted).to_path_buf();
        }
    }
    let top_level: Vec<_> = fs::read_dir(extracted).ok().into_iter().flatten().filter_map(|entry| entry.ok()).collect();
    if top_level.len() == 1 && top_level[0].path().is_dir() {
        return top_level[0].path();
    }
    extracted.to_path_buf()
}

fn preserve_user_data(old_install: &Path, new_install: &Path) -> Result<()> {
    for directory in ["data", "cache", "shader_cache"] {
        let source = old_install.join(directory);
        if source.is_dir() {
            ops::copy_tree_merge(&source, &new_install.join(directory))?;
        }
    }
    for file in ["options.ini", "controls.ini", "bindings.ini", "game-dir.txt", "launcher-settings.json"] {
        let source = old_install.join(file);
        if source.is_file() {
            let target = new_install.join(file);
            if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
            fs::copy(source, target)?;
        }
    }
    Ok(())
}


fn backup_before_removal(record: &Installation, preserve: bool) -> Result<String> {
    if !preserve { return Ok(String::new()); }
    let profile = ops::profile_dir_readonly(record);
    if !ops::profile_has_save(&profile)? { return Ok(String::new()); }
    let backups = storage_layout::release_dir(&record.install_root, storage_layout::SAVE_BACKUPS,
        record.gpu, ops::save_project(record), &record.version);
    recovery::check(&backups)?;
    fs::create_dir_all(&backups)?;
    let resolved = fs::canonicalize(&backups)?;
    if resolved.starts_with(fs::canonicalize(&profile)?) || (record.path.try_exists()? && resolved.starts_with(fs::canonicalize(&record.path)?)) {
        bail!("RA-BACKUP-004");
    }
    recovery::check_save_space(&profile,&backups)?;
    let temp = tempfile::tempdir_in(&backups)?;
    let copy = temp.path().join(SAVE_PROFILE);
    ops::copy_tree_merge(&profile, &copy)?;
    for entry in WalkDir::new(&profile).follow_root_links(false) {
        let entry = entry?;
        if entry.file_type().is_dir() && is_plain_layout_directory(entry.path()) { continue; }
        if !entry.file_type().is_file() || session_backup::digest(entry.path())? != session_backup::digest(&copy.join(entry.path().strip_prefix(&profile)?))? {
            bail!("RA-BACKUP-002 {}", entry.path().display());
        }
    }
    recovery::seal_save(record,temp.path())?;
    let target = backups.join(format!("uninstall-v2-{}", Local::now().format("%Y%m%d-%H%M%S-%6f")));
    fs::rename(temp.path(), &target)?;
    Ok(display_path(&target))
}

fn remove_library_port(record: &Installation, engine: Option<&ExternalEngineInstallation>, root: &Path, options: removal::Options) -> Result<String> {
    let download = if engine.is_some_and(|e| e.linked) {
        None
    } else {
        let path = removal::download_path(record, engine.is_some())?;
        removal::download_preflight(&record.install_root, &path)?;
        Some(path)
    };
    let backup = backup_before_removal(record, options.preserve || !options.has_save)?;
    if let Some(engine) = engine {
        uninstall_external_engine_installation(engine, root, options)?;
    } else {
        uninstall_installation(record, options.clear_cache)?;
    }
    if let Some(path) = download {
        removal::remove_download(&record.install_root, &path)?;
    }
    Ok(backup)
}

fn uninstall_installation(record: &Installation, clear_cache: bool) -> Result<()> {
    let install_root = &record.install_root;
    if !record.path.exists() {
        return Ok(());
    }
    let canonical_root = fs::canonicalize(install_root).unwrap_or_else(|_| install_root.to_path_buf());
    let canonical_target = fs::canonicalize(&record.path).context("Não foi possível validar o diretório da instalação.")?;
    if canonical_target == canonical_root || !canonical_target.starts_with(&canonical_root) {
        bail!("Por segurança, o RunnerAuto só remove subpastas dentro do diretório de instalação configurado.");
    }

    removal::prepare_cache(record,clear_cache)?;
    fs::remove_dir_all(&record.path).with_context(|| "Não foi possível remover a pasta. Feche o jogo/launcher e tente novamente.")?;
    Ok(())
}

fn configure_game(record: &Installation, game_dir: &Path) -> Result<PathBuf> {
    if !game_dir.is_dir() { bail!("A pasta selecionada não existe."); }
    let game_exe = game_dir.join("game_scarlett_master.exe");
    if !game_exe.is_file() {
        bail!("Não encontrei game_scarlett_master.exe na pasta selecionada. Escolha a pasta que contém esse executável.");
    }
    if !record.path.is_dir() { bail!("A instalação do projeto não foi encontrada."); }

    // O configure.cmd oficial grava o caminho escolhido em game-dir.txt.
    // Fazemos a mesma operação diretamente para evitar abrir o CMD ou pedir digitação.
    let target = record.path.join("game-dir.txt");
    // Preserve o caminho retornado pelo seletor: canonicalize() no Windows pode
    // produzir o prefixo \\?\, que alguns launchers/scripts não reconhecem.
    let normalized = game_dir.to_path_buf();
    let value = normalized.to_string_lossy();
    fs::write(&target, format!("{}\r\n", value))
        .with_context(|| format!("Não foi possível gravar {}", target.display()))?;

    Ok(normalized)
}


fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= MB * 1024.0 { format!("{:.2} GB", value / (MB * 1024.0)) }
    else if value >= MB { format!("{:.1} MB", value / MB) }
    else { format!("{} KB", bytes / 1024) }
}

/// Cria uma pasta (se necessário) e abre-a no gerenciador de arquivos.
/// Mantém o tipo de erro `anyhow::Result` em ambas as etapas.
fn create_and_open_folder(path: &Path) -> Result<()> {
    fs::create_dir_all(path)
        .with_context(|| format!("Não foi possível criar a pasta {}.", path.display()))?;
    open_folder(path)
}

/// Abre uma pasta no gerenciador de arquivos do sistema.
fn open_folder(path: &Path) -> Result<()> {
    if !path.is_dir() {
        bail!("A pasta {} não existe.", path.display());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name="shell32")]
        extern "system" {
            fn ShellExecuteW(hwnd: isize, operation: *const u16, file: *const u16,
                parameters: *const u16, directory: *const u16, show: i32) -> isize;
        }
        // Explorer does not consistently understand verbatim paths from canonicalize().
        let absolute = std::path::absolute(path)?;
        let readable = display_path(&absolute);
        let folder: Vec<u16> = std::ffi::OsStr::new(&readable).encode_wide().chain([0]).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain([0]).collect();
        let code = unsafe { ShellExecuteW(0,verb.as_ptr(),folder.as_ptr(),std::ptr::null(),std::ptr::null(),1) };
        anyhow::ensure!(code > 32, "ShellExecuteW ({code}) · {readable}");
    }
    #[cfg(target_os = "linux")]
    { Command::new("xdg-open").arg(path).spawn()?; }
    #[cfg(target_os = "macos")]
    { Command::new("open").arg(path).spawn()?; }
    Ok(())
}

fn open_url(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url)?;
    if !matches!(parsed.scheme(), "https" | "http") || parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        bail!("Invalid web URL");
    }
    webbrowser::open(parsed.as_str()).context("Could not open the default browser")?;
    Ok(())
}

#[cfg(target_os = "windows")]
mod windows_tray {
    use super::TrayAction;
    use eframe::egui;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::{Receiver, Sender};
    use std::sync::atomic::{AtomicBool, Ordering};

    // Only remove the taskbar tab when the notification icon was actually registered.
    static ICON_READY: AtomicBool = AtomicBool::new(false);

    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type Hicon = *mut c_void;
    type Hcursor = *mut c_void;
    type Hbrush = *mut c_void;
    type Hmenu = *mut c_void;
    type Lresult = isize;
    type Wparam = usize;
    type Lparam = isize;

    const WM_NCDESTROY: u32 = 0x0082;
    const WM_COMMAND: u32 = 0x0111;
    const WM_APP_TRAY: u32 = 0x8001;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const GWLP_USERDATA: i32 = -21;
    const HWND_MESSAGE: Hwnd = -3isize as Hwnd;
    const NIM_ADD: u32 = 0x00000000;
    const NIM_MODIFY: u32 = 0x00000001;
    const NIM_DELETE: u32 = 0x00000002;
    const NIF_MESSAGE: u32 = 0x00000001;
    const NIF_ICON: u32 = 0x00000002;
    const NIF_TIP: u32 = 0x00000004;
    const PM_REMOVE: u32 = 0x0001;
    const QS_ALLINPUT: u32 = 0x04FF;
    const MF_STRING: u32 = 0x0000;
    const MF_SEPARATOR: u32 = 0x0800;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const ID_TRAY_OPEN: usize = 41001;
    const ID_TRAY_EXIT: usize = 41002;
    const TRAY_ICON_ID: u32 = 1;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: Wparam,
        l_param: Lparam,
        time: u32,
        point: Point,
        l_private: u32,
    }

    type WindowProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: Option<WindowProc>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: Hcursor,
        hbr_background: Hbrush,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: Hicon,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: Guid,
        h_balloon_icon: Hicon,
    }

    struct TrayState {
        actions: Sender<TrayAction>,
        ctx: egui::Context,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: Hmenu,
            instance: Hinstance,
            param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, message: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
        fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        fn LoadIconW(instance: Hinstance, name: *const u16) -> Hicon;
        fn GetModuleHandleW(module_name: *const u16) -> Hinstance;
        fn PeekMessageW(message: *mut Msg, hwnd: Hwnd, min: u32, max: u32, remove: u32) -> i32;
        fn MsgWaitForMultipleObjects(count: u32, handles: *const *mut c_void, wait_all: i32, milliseconds: u32, wake_mask: u32) -> u32;
        fn TranslateMessage(message: *const Msg) -> i32;
        fn DispatchMessageW(message: *const Msg) -> Lresult;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(menu: Hmenu, flags: u32, item: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(menu: Hmenu, flags: u32, x: i32, y: i32, reserved: i32, hwnd: Hwnd, rect: *const c_void) -> i32;
        fn DestroyMenu(menu: Hmenu) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Hwnd;
        fn FindWindowExW(parent: Hwnd, after: Hwnd, class_name: *const u16, window_name: *const u16) -> Hwnd;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        fn ShowWindowAsync(hwnd: Hwnd, cmd: i32) -> i32;
        fn IsIconic(hwnd: Hwnd) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn PostMessageW(hwnd: Hwnd, message: u32, w_param: Wparam, l_param: Lparam) -> i32;
        fn CreateIconFromResourceEx(resource: *const u8, size: u32, is_icon: i32, version: u32, width: i32, height: i32, flags: u32) -> Hicon;
        fn DestroyIcon(icon: Hicon) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    const SW_SHOW: i32 = 5;
    const SW_MINIMIZE: i32 = 6;
    const SW_RESTORE: i32 = 9;
    const WM_NULL: u32 = 0x0000;
    const TPM_RETURNCMD: u32 = 0x0100;
    const ERROR_ALREADY_EXISTS: u32 = 183;

    fn main_window() -> Hwnd {
        let title = wide("RunnerAuto");
        unsafe { FindWindowW(null(), title.as_ptr()) }
    }

    // ITaskbarList is a small shell COM interface. Removing its tab does not
    // make the window invisible to winit, alter styles, or change its placement.
    // Keep the minimized window alive, so eframe follows its ordinary idle path.
    #[repr(C)]
    struct TaskbarList { vtable: *const TaskbarVtable }
    #[repr(C)]
    struct TaskbarVtable {
        query_interface: unsafe extern "system" fn(*mut TaskbarList, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut TaskbarList) -> u32,
        release: unsafe extern "system" fn(*mut TaskbarList) -> u32,
        hr_init: unsafe extern "system" fn(*mut TaskbarList) -> i32,
        add_tab: unsafe extern "system" fn(*mut TaskbarList, Hwnd) -> i32,
        delete_tab: unsafe extern "system" fn(*mut TaskbarList, Hwnd) -> i32,
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, context: u32, iid: *const Guid, object: *mut *mut c_void) -> i32;
    }
    fn owned_main_window() -> Hwnd {
        let hwnd = main_window();
        let mut pid = 0;
        if hwnd.is_null() || unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } == 0 || pid != std::process::id() {
            null_mut()
        } else { hwnd }
    }
    fn change_taskbar_tab(hwnd: Hwnd, add: bool) -> bool {
        if hwnd.is_null() { return false; }
        const CLSID: Guid = Guid { data1: 0x56fdf344, data2: 0xfd6d, data3: 0x11d0, data4: [0x95,0x8a,0x00,0x60,0x97,0xc9,0xa0,0x90] };
        const IID: Guid = Guid { data1: 0x56fdf342, data2: 0xfd6d, data3: 0x11d0, data4: [0x95,0x8a,0x00,0x60,0x97,0xc9,0xa0,0x90] };
        const RPC_E_CHANGED_MODE: i32 = 0x80010106u32 as i32;
        unsafe {
            let init = CoInitializeEx(null_mut(), 2); // COINIT_APARTMENTTHREADED
            if init < 0 && init != RPC_E_CHANGED_MODE { return false; }
            let mut object: *mut c_void = null_mut();
            let hr = CoCreateInstance(&CLSID, null_mut(), 1, &IID, &mut object);
            let mut ok = false;
            if hr >= 0 && !object.is_null() {
                let taskbar = object as *mut TaskbarList;
                let v = &*(*taskbar).vtable;
                if (v.hr_init)(taskbar) >= 0 {
                    ok = if add { (v.add_tab)(taskbar, hwnd) >= 0 } else { (v.delete_tab)(taskbar, hwnd) >= 0 };
                }
                (v.release)(taskbar);
            }
            if init >= 0 { CoUninitialize(); }
            ok
        }
    }
    pub(super) fn minimize_to_notification_area() -> bool {
        let hwnd = owned_main_window();
        if hwnd.is_null() || !ICON_READY.load(Ordering::Acquire) { return false; }
        unsafe {
            if IsIconic(hwnd) == 0 { let _ = ShowWindow(hwnd, SW_MINIMIZE); }
            if IsIconic(hwnd) == 0 { return false; }
        }
        if change_taskbar_tab(hwnd, false) { true } else {
            let _ = change_taskbar_tab(hwnd, true);
            false
        }
    }
    pub(super) fn restore_taskbar_tab() {
        let hwnd = owned_main_window();
        let _ = change_taskbar_tab(hwnd, true);
        // A minimized HWND has an off-screen iconic rectangle; do not treat that
        // rectangle as a broken docking position. Native SW_RESTORE restores it.
        if !hwnd.is_null() && unsafe { IsIconic(hwnd) } == 0 {
            super::edge_docking::recover_offscreen(hwnd as usize);
        }
    }

    /// Called from the tray thread or a second instance. Avoid synchronous
    /// ShowWindow calls across threads (the UI can be waiting for tray shutdown).
    unsafe fn show_main_window() {
        let main = main_window();
        if !main.is_null() {
            let cmd = if IsIconic(main) != 0 { SW_RESTORE } else { SW_SHOW };
            let _ = ShowWindowAsync(main, cmd);
            let _ = SetForegroundWindow(main);
        }
    }

    /// Garante uma única instância. Se já houver uma, pede a ela que restaure a janela e devolve `false`.
    pub fn acquire_single_instance() -> bool {
        unsafe {
            let name = wide("Local\\RunnerAutoSingleInstance");
            let handle = CreateMutexW(null(), 1, name.as_ptr());
            if handle.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return true; // o handle fica aberto até o processo terminar
            }
            let class_name = wide("RunnerAutoTrayWindow");
            let tray = FindWindowExW(HWND_MESSAGE, null_mut(), class_name.as_ptr(), null());
            if !tray.is_null() {
                let _ = PostMessageW(tray, WM_APP_TRAY, 0, WM_LBUTTONUP as isize);
            } else {
                show_main_window();
            }
            false
        }
    }

    fn create_tray_icon(dark: bool) -> Hicon {
        unsafe {
            // A mesma arte ICO multirresolução da janela, com transparência PNG preservada.
            let ico = if dark { super::ICON_DARK_ICO } else { super::ICON_LIGHT_ICO };
            if let Some(resource) = super::largest_icon_resource(ico) {
                const LR_DEFAULTSIZE: u32 = 0x0000_0040;
                let icon = CreateIconFromResourceEx(
                    resource.as_ptr(), resource.len() as u32, 1, 0x0003_0000, 0, 0, LR_DEFAULTSIZE,
                );
                if !icon.is_null() { return icon; }
            }
            // Fallback: ícone embutido no .exe (recurso 1) e, por fim, o ícone genérico.
            let icon = LoadIconW(GetModuleHandleW(null()), 1usize as *const u16);
            if !icon.is_null() { return icon; }
            LoadIconW(null_mut(), 32512usize as *const u16)
        }
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn notify_data(hwnd: Hwnd, icon: Hicon, tip: &str) -> NotifyIconDataW {
        let mut data = NotifyIconDataW {
            cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
            hwnd,
            u_id: TRAY_ICON_ID,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_APP_TRAY,
            h_icon: icon,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: Guid { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            h_balloon_icon: null_mut(),
        };
        for (slot, ch) in data.sz_tip.iter_mut().zip(tip.encode_utf16()) {
            *slot = ch;
        }
        data
    }

    unsafe fn send_action(hwnd: Hwnd, action: TrayAction) {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
        if !state.is_null() {
            if (*state).actions.send(action).is_ok() {
                // Both restore and exit need a reachable UI event loop. Exit is
                // then handled by the regular close path, including its guards.
                show_main_window();
                (*state).ctx.request_repaint();
            }
        }
    }

    unsafe fn request_exit(hwnd: Hwnd) {
        super::EXIT_REQUESTED.store(true, Ordering::SeqCst);
        send_action(hwnd, TrayAction::Exit);
    }

    unsafe fn show_menu(hwnd: Hwnd) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open = wide("Abrir RunnerAuto");
        let exit = wide("Sair");
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, open.as_ptr());
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, exit.as_ptr());
        let mut point = Point { x: 0, y: 0 };
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        // TPM_RETURNCMD devolve o item escolhido direto; não depende de WM_COMMAND chegar à janela oculta.
        let chosen = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD, point.x, point.y, 0, hwnd, null());
        let _ = PostMessageW(hwnd, WM_NULL, 0, 0);
        let _ = DestroyMenu(menu);
        match chosen as usize {
            ID_TRAY_OPEN => send_action(hwnd, TrayAction::Restore),
            ID_TRAY_EXIT => request_exit(hwnd),
            _ => {}
        }
    }

    unsafe extern "system" fn window_proc(hwnd: Hwnd, message: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
        match message {
            WM_APP_TRAY => {
                match l_param as u32 {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => send_action(hwnd, TrayAction::Restore),
                    WM_RBUTTONUP => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match w_param & 0xffff {
                    ID_TRAY_OPEN => send_action(hwnd, TrayAction::Restore),
                    ID_TRAY_EXIT => request_exit(hwnd),
                    _ => {}
                }
                0
            }
            WM_NCDESTROY => {
                let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
                if !state.is_null() {
                    let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(state));
                }
                DefWindowProcW(hwnd, message, w_param, l_param)
            }
            _ => DefWindowProcW(hwnd, message, w_param, l_param),
        }
    }

    pub fn run(actions: Sender<TrayAction>, stop: Receiver<()>, ctx: egui::Context, tip: String) {
        unsafe {
            let class_name = wide("RunnerAutoTrayWindow");
            let instance = GetModuleHandleW(null());
            let class = WndClassW {
                style: 0,
                lpfn_wnd_proc: Some(window_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: instance,
                h_icon: null_mut(),
                h_cursor: null_mut(),
                hbr_background: null_mut(),
                lpsz_menu_name: null(),
                lpsz_class_name: class_name.as_ptr(),
            };
            let _ = RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0, 0, 0, 0,
                (-3isize) as Hwnd,
                null_mut(),
                instance,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }

            let mut icon_dark = super::APP_ICON_THEME_DARK.load(std::sync::atomic::Ordering::Acquire) != 0;
            let mut icon = create_tray_icon(icon_dark);
            let state = Box::into_raw(Box::new(TrayState { actions, ctx }));
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            let mut data = notify_data(hwnd, icon, &tip);
            if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                if !icon.is_null() { let _ = DestroyIcon(icon); }
                let _ = DestroyWindow(hwnd);
                return;
            }

            ICON_READY.store(true, Ordering::Release);
            let mut message: Msg = std::mem::zeroed();
            let mut running = true;
            while running {
                // O usuário pode alternar o tema enquanto o app permanece na bandeja.
                let requested_dark = super::APP_ICON_THEME_DARK.load(std::sync::atomic::Ordering::Acquire) != 0;
                if requested_dark != icon_dark {
                    let new_icon = create_tray_icon(requested_dark);
                    if !new_icon.is_null() {
                        let old_icon = data.h_icon;
                        data.h_icon = new_icon;
                        if Shell_NotifyIconW(NIM_MODIFY, &data) != 0 {
                            icon = new_icon;
                            icon_dark = requested_dark;
                            if !old_icon.is_null() { let _ = DestroyIcon(old_icon); }
                        } else {
                            data.h_icon = old_icon;
                            let _ = DestroyIcon(new_icon);
                        }
                    }
                }
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    let _ = TranslateMessage(&message);
                    let _ = DispatchMessageW(&message);
                }
                if !matches!(stop.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                    running = false;
                }
                if running {
                    // Dorme até chegar mensagem da bandeja ou por 2 s; reduz despertares ociosos.
                    // O menu continua responsivo, pois mensagens do Windows acordam a espera imediatamente.
                    let result = MsgWaitForMultipleObjects(0, null(), 0, 2000, QS_ALLINPUT);
                    // If the OS rejects the wait, avoid a tight PeekMessage loop.
                    if result == u32::MAX { std::thread::sleep(std::time::Duration::from_millis(100)); }
                }
            }

            ICON_READY.store(false, Ordering::Release);
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            if !icon.is_null() { let _ = DestroyIcon(icon); }
            let _ = DestroyWindow(hwnd);
        }
    }
}

#[cfg(test)]
mod runnerauto_revision_tests {
    use super::*;

    #[test]
    fn tray_idle_mode_waits_one_minute_between_safety_wakeups() {
        assert_eq!(hidden_repaint_delay(false, false), Duration::from_secs(60));
    }

    #[test]
    fn tray_mode_keeps_short_wakeup_only_while_work_is_pending() {
        assert_eq!(hidden_repaint_delay(true, false), Duration::from_secs(5));
        assert_eq!(hidden_repaint_delay(false, true), Duration::from_secs(2));
    }

    #[test]
    fn minixs_runtime_path_is_next_to_cli_and_nonempty_dll_is_accepted() {
        let root = unique_test_root("minixs-runtime");
        let exe_dir = root.join("package");
        fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("MiniXS.exe");
        fs::write(&exe, b"MZtest").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "test".to_string(),
            path: exe_dir.clone(),
            executable: exe,
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let expected = exe_dir.join("D3D12").join("D3D12Core.dll");
        assert_eq!(minixs_runtime_core_path(&record), expected);
        assert!(!minixs_runtime_core_ready(&expected));
        fs::create_dir_all(expected.parent().unwrap()).unwrap();
        fs::write(&expected, b"").unwrap();
        assert!(!minixs_runtime_core_ready(&expected), "um DLL vazio não pode ser aceito como runtime instalado");
        fs::write(&expected, b"runtime").unwrap();
        assert!(minixs_runtime_core_ready(&expected));
        fs::remove_dir_all(root).unwrap();
    }

    fn unique_test_root(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos()).unwrap_or(0);
        std::env::temp_dir().join(format!("runnerauto-{}-{}-{}", label, std::process::id(), nanos))
    }

    #[test]
    fn external_engine_uninstall_prunes_empty_project_folder() {
        let root = unique_test_root("external-engine-uninstall");
        let path = root.join("Ports").join("AMD").join("MiniXS").join("install-1");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("MiniXS.exe"), b"MZtest").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "test".to_string(),
            path: path.clone(),
            executable: path.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let removed = uninstall_external_engine_installation(&record, &root, removal::Options::default()).unwrap();
        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(!root.join("Ports/AMD/MiniXS").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vodka_uninstall_removes_empty_project_root_and_keeps_gpu_group() {
        let root = unique_test_root("vodka-uninstall");
        let path = root.join("Ports").join("NVIDIA").join("VODKA").join("0.7.3");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("vodka.exe"), b"MZtest").unwrap();
        fs::write(path.join("settings.ini"), b"[picture]\nframe_rate = 60\n").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::Vodka,
            gpu: Some(GpuVendor::Nvidia),
            version: "v0.7.3".to_string(),
            path: path.clone(),
            executable: path.join("vodka.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };

        let removed = uninstall_external_engine_installation(&record, &root, removal::Options::default()).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(!root.join("Ports/NVIDIA/VODKA").exists());
        assert!(root.join("Ports/NVIDIA").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vodka_amd_legacy_installation_can_be_uninstalled_without_enabling_amd_execution() {
        let root = unique_test_root("vodka-amd-legacy-uninstall");
        let path = root.join("Ports").join("AMD").join("VODKA").join("v0.7.0-experimental");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("vodka.exe"), b"MZtest").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::Vodka,
            gpu: Some(GpuVendor::Amd),
            version: "v0.7.0".to_string(),
            path: path.clone(),
            executable: path.join("vodka.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };

        assert!(project_registry::supports_gpu(HomeProjectCard::Vodka, GpuVendor::Amd));
        let removed = uninstall_external_engine_installation(&record, &root, removal::Options::default()).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(!root.join("Ports/AMD/VODKA").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_engine_uninstall_accepts_managed_installation_after_install_root_changes() {
        let old_root = unique_test_root("external-engine-old-root");
        let new_root = unique_test_root("external-engine-new-root");
        let path = old_root.join("Ports").join("NVIDIA").join("VODKA").join("install-1");
        fs::create_dir_all(&path).unwrap();
        let executable = path.join("vodka.exe");
        fs::write(&executable, b"MZtest").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::Vodka,
            gpu: Some(GpuVendor::Nvidia),
            version: "v0.7.3".to_string(),
            path: path.clone(),
            executable: executable.clone(),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        fs::write(path.join("runnerauto-engine.json"), serde_json::to_vec_pretty(&record).unwrap()).unwrap();

        let removed = uninstall_external_engine_installation(&record, &new_root, removal::Options::default()).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(!old_root.join("Ports/NVIDIA/VODKA").exists());
        fs::remove_dir_all(old_root).unwrap();
        if new_root.exists() { fs::remove_dir_all(new_root).unwrap(); }
    }

    #[test]
    fn external_engine_uninstall_cleans_registration_when_installation_folder_is_missing() {
        let root = unique_test_root("external-engine-uninstall-stale");
        fs::create_dir_all(root.join("Ports")).unwrap();
        let missing = root.join("Engines").join("MiniXS").join("20261211-012024-822");
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "v2.1.1".to_string(),
            path: missing.clone(),
            executable: missing.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let result = uninstall_external_engine_installation(&record, &root, removal::Options::default()).unwrap();
        assert_eq!(result, missing);
        assert!(!result.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_prunes_stale_external_engine_records_and_keeps_valid_ports() {
        let root = unique_test_root("external-engine-prune-stale");
        let valid_path = root.join("Ports").join("AMD").join("MiniXS").join("valid-install");
        fs::create_dir_all(&valid_path).unwrap();
        fs::write(valid_path.join("MiniXS.exe"), b"MZtest").unwrap();
        let valid = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "v2.1.1".to_string(),
            path: valid_path.clone(),
            executable: valid_path.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let stale_path = root.join("Engines").join("MiniXS").join("20261211-012024-822");
        let stale = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "v2.1.1".to_string(),
            path: stale_path.clone(),
            executable: stale_path.join("MiniXS.exe"),
            installed_at: "2026-12-11 01:20:24".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let mut records = vec![stale, valid];

        let removed = prune_external_engine_installations(&mut records, &root);

        assert_eq!(removed, 1);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].path, fs::canonicalize(&valid_path).unwrap());
        assert!(records[0].executable.is_file());
        let manifest: ExternalEngineInstallation = serde_json::from_slice(
            &fs::read(valid_path.join("runnerauto-engine.json")).unwrap()
        ).unwrap();
        assert_eq!(manifest.gpu, Some(GpuVendor::Amd));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_engine_records_with_missing_executable_are_pruned() {
        let root = unique_test_root("external-engine-missing-exe");
        let path = root.join("Ports").join("AMD").join("MiniXS").join("missing-exe");
        fs::create_dir_all(&path).unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "v2.1.1".to_string(),
            path,
            executable: root.join("Ports").join("AMD").join("MiniXS").join("missing-exe").join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        let mut records = vec![record];
        assert_eq!(prune_external_engine_installations(&mut records, &root), 1);
        assert!(records.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_engine_uninstall_rejects_paths_outside_ports() {
        let root = unique_test_root("external-engine-uninstall-guard");
        let outside = root.join("important-data");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.txt"), b"do not delete").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "test".to_string(),
            path: outside.clone(),
            executable: outside.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        assert!(uninstall_external_engine_installation(&record, &root, removal::Options::default()).is_err());
        assert!(outside.join("keep.txt").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dxgi_device_removed_decimal_code_is_classified_and_formatted() {
        let code = -2005270523i32;
        let (id, name, _) = launch_exit_diagnosis(Some(code));
        assert_eq!(id, "RA-GPU-001");
        assert_eq!(name, "DXGI_ERROR_DEVICE_REMOVED");
        assert_eq!(formatted_exit_code(Some(code)), "-2005270523 (0x887A0005)");
    }

    #[test]
    fn legacy_engines_folder_migrates_into_central_ports_and_rewrites_manifest_paths() {
        let root = unique_test_root("ports-migration");
        let old_path = root.join("Engines").join("MiniXS").join("0.1.0");
        fs::create_dir_all(&old_path).unwrap();
        let executable = old_path.join("MiniXS.exe");
        fs::write(&executable, b"MZtest").unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: None,
            version: "0.1.0".to_string(),
            path: old_path.clone(),
            executable: executable.clone(),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        };
        fs::write(old_path.join("runnerauto-engine.json"), serde_json::to_vec_pretty(&record).unwrap()).unwrap();
        let mut records = vec![record];

        migrate_legacy_port_layout(&root, &mut [], &mut records, GpuVendor::Nvidia).unwrap();

        let expected = root.join("Ports").join("NVIDIA").join("MiniXS").join("0.1.0");
        assert_eq!(records[0].path, expected);
        assert_eq!(records[0].executable, expected.join("MiniXS.exe"));
        assert!(records[0].executable.is_file());
        assert!(!root.join("Engines").exists());
        let manifest: ExternalEngineInstallation = serde_json::from_slice(
            &fs::read(expected.join("runnerauto-engine.json")).unwrap()
        ).unwrap();
        assert_eq!(manifest.path, expected);
        assert_eq!(manifest.executable, expected.join("MiniXS.exe"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn root_larp_distribution_migrates_into_ports_and_is_discoverable() {
        let root = unique_test_root("larp-port-migration");
        let old_path = root.join("LarpCity-Windows-NVIDIA");
        fs::create_dir_all(&old_path).unwrap();
        fs::write(old_path.join("series-x.bat"), b"@echo off").unwrap();
        let record = Installation {
            id: "larpcity-stable-id".to_string(),
            project: ProjectKind::LarpCity,
            version: "v1.2.4".to_string(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Nvidia,
            path: old_path.clone(),
            install_root: root.clone(),
            installed_at: "test".to_string(),
            game_dir: None,
            applied_profile: None,
            applied_profile_revision: 0,
        };
        ops::write_marker(&record);
        let mut larp_records = vec![record];
        let mut engine_records = Vec::new();

        migrate_legacy_port_layout(&root, &mut larp_records, &mut engine_records, GpuVendor::Nvidia).unwrap();

        let expected = root.join("Ports").join("NVIDIA").join("LarpCity-Windows-NVIDIA");
        assert_eq!(larp_records[0].path, expected);
        assert_eq!(larp_records[0].id, "larpcity-stable-id");
        assert!(expected.join("series-x.bat").is_file());
        assert!(!old_path.exists());
        let discovered = ops::discover_installations(&root);
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].path, expected);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn amd_and_nvidia_larp_ports_are_separated_into_gpu_folders() {
        let root = unique_test_root("ports-gpu-groups");
        let amd_path = root.join("Ports").join("LarpAMD-Windows-AMD");
        let nvidia_path = root.join("Ports").join("LarpCity-Windows-NVIDIA");
        fs::create_dir_all(&amd_path).unwrap();
        fs::create_dir_all(&nvidia_path).unwrap();
        fs::write(amd_path.join("series-s.bat"), b"@echo off").unwrap();
        fs::write(nvidia_path.join("series-x.bat"), b"@echo off").unwrap();
        let amd = Installation { id: "larp-amd-id".into(), project: ProjectKind::LarpAmd, version: "v1".into(), platform: TargetOs::Windows, gpu: GpuVendor::Amd, path: amd_path.clone(), install_root: root.clone(), installed_at: "test".into(), game_dir: None, applied_profile: None, applied_profile_revision: 0 };
        let nvidia = Installation { id: "larpcity-nvidia-id".into(), project: ProjectKind::LarpCity, version: "v2".into(), platform: TargetOs::Windows, gpu: GpuVendor::Nvidia, path: nvidia_path.clone(), install_root: root.clone(), installed_at: "test".into(), game_dir: None, applied_profile: None, applied_profile_revision: 0 };
        ops::write_marker(&amd);
        ops::write_marker(&nvidia);
        let mut records = vec![amd, nvidia];

        let mut no_engine_records = Vec::<ExternalEngineInstallation>::new();
        migrate_legacy_port_layout(&root, &mut records, &mut no_engine_records, GpuVendor::Nvidia).unwrap();

        let expected_amd = root.join("Ports").join("AMD").join("LarpAMD-Windows-AMD");
        let expected_nvidia = root.join("Ports").join("NVIDIA").join("LarpCity-Windows-NVIDIA");
        assert_eq!(records[0].path, expected_amd);
        assert_eq!(records[1].path, expected_nvidia);
        assert!(expected_amd.join("series-s.bat").is_file());
        assert!(expected_nvidia.join("series-x.bat").is_file());
        let discovered = ops::discover_installations(&root);
        assert_eq!(discovered.len(), 2);
        assert!(discovered.iter().any(|item| item.path == expected_amd));
        assert!(discovered.iter().any(|item| item.path == expected_nvidia));

        // Uma segunda inicialização não deve mover nada novamente.
        migrate_legacy_port_layout(&root, &mut records, &mut no_engine_records, GpuVendor::Nvidia).unwrap();
        assert_eq!(records[0].path, expected_amd);
        assert_eq!(records[1].path, expected_nvidia);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_minixs_folder_is_migrated_to_the_detected_amd_group() {
        let root = unique_test_root("ports-minixs-amd-migration");
        let old_path = root.join("Engines").join("MiniXS").join("0.2.0");
        fs::create_dir_all(&old_path).unwrap();
        fs::write(old_path.join("MiniXS.exe"), b"MZtest").unwrap();
        let mut records = vec![ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: None,
            version: "0.2.0".to_string(),
            path: old_path.clone(),
            executable: old_path.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        }];
        migrate_legacy_port_layout(&root, &mut [], &mut records, GpuVendor::Amd).unwrap();
        let expected = root.join("Ports").join("AMD").join("MiniXS").join("0.2.0");
        assert_eq!(records[0].path, expected);
        assert_eq!(records[0].gpu, Some(GpuVendor::Amd));
        assert!(records[0].executable.is_file());
        let manifest: ExternalEngineInstallation = serde_json::from_slice(
            &fs::read(expected.join("runnerauto-engine.json")).unwrap()
        ).unwrap();
        assert_eq!(manifest.gpu, Some(GpuVendor::Amd));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_port_migration_keeps_existing_port_and_uses_legacy_suffix() {
        let root = unique_test_root("ports-collision");
        let old_path = root.join("Engines").join("MiniXS").join("same-version");
        let existing_path = root.join("Ports").join("NVIDIA").join("MiniXS").join("same-version");
        fs::create_dir_all(&old_path).unwrap();
        fs::create_dir_all(&existing_path).unwrap();
        fs::write(old_path.join("MiniXS.exe"), b"legacy").unwrap();
        fs::write(existing_path.join("MiniXS.exe"), b"current").unwrap();
        let mut records = vec![ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: None,
            version: "same-version".to_string(),
            path: old_path.clone(),
            executable: old_path.join("MiniXS.exe"),
            installed_at: "test".to_string(),
            game_dir: None,
            game_executable: None,
            linked: false,
        }];
        migrate_legacy_port_layout(&root, &mut [], &mut records, GpuVendor::Nvidia).unwrap();
        assert_eq!(fs::read(existing_path.join("MiniXS.exe")).unwrap(), b"current".to_vec());
        assert!(records[0].path.ends_with("same-version-legacy-1"));
        assert!(records[0].executable.is_file());
        fs::remove_dir_all(root).unwrap();
    }

}

#[cfg(test)]
mod integrity_tests {
    use super::{checksum_for_asset, checksum_from_text, normalize_sha256, sha256_file, verify_local_asset_sha256, verify_release_asset_sha256, GithubAsset};
    use std::fs;
    use std::io::Write;

    #[test]
    fn accepts_github_sha256_digest_format() {
        let digest = format!("sha256:{}", "a".repeat(64));
        assert_eq!(normalize_sha256(&digest), Some("a".repeat(64)));
    }

    #[test]
    fn parses_common_sha256_sidecar_formats() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(checksum_from_text(&format!("{}  runner.zip\n", hash)), Some(hash.to_string()));
        assert_eq!(checksum_from_text(&format!("SHA256 (runner.zip) = {}\n", hash)), Some(hash.to_string()));
        assert_eq!(checksum_from_text(hash), Some(hash.to_string()));
        let manifest = format!("{}  other.zip\n{}  runner.zip\n", "b".repeat(64), hash);
        assert_eq!(checksum_for_asset(&manifest, "runner.zip"), Some(hash.to_string()));
        let manifest = format!("{}  old-runner.zip\n{}  vodka-win64.zip\n", "b".repeat(64), hash);
        assert_eq!(checksum_for_asset(&manifest, "vodka-win64.zip"), Some(hash.to_string()));
        let ambiguous = format!("{}  old-runner.zip\n", hash);
        assert_eq!(checksum_for_asset(&ambiguous, "runner.zip"), None);
    }

    #[test]
    fn manifest_binds_exact_name_and_rejects_conflict(){
        let a="a".repeat(64);let b="b".repeat(64);
        assert_eq!(checksum_for_asset(&format!("{a} *my app.zip"),"my app.zip"),Some(a.clone()));
        assert_eq!(checksum_for_asset(&format!("{a} old my app.zip"),"my app.zip"),None);
        assert_eq!(checksum_for_asset(&format!("{a} *a.zip\\n{b} *a.zip").replace("\\n","\n"),"a.zip"),None);
        let asset=GithubAsset{name:"a.zip".into(),browser_download_url:"https://example.invalid".into(),size:1,digest:Some("sha256:abc".into())};
        assert!(super::declared_sha256(&asset).is_err());
    }

    #[test]
    fn computes_sha256_streaming_for_downloaded_file() {
        let mut file = tempfile::NamedTempFile::new().expect("temporary test file");
        file.write_all(b"abc").expect("write test data");
        let hash = sha256_file(file.path()).expect("calculate SHA-256");
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn accepts_download_only_when_official_api_digest_matches() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let archive = dir.path().join("payload.zip");
        fs::write(&archive, b"abc").expect("write test archive");
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let asset = GithubAsset {
            name: "payload.zip".to_string(),
            browser_download_url: "https://example.invalid/payload.zip".to_string(),
            size: 3,
            digest: Some(format!("sha256:{}", hash)),
        };
        let (tx, _rx) = std::sync::mpsc::channel();
        let verified = verify_release_asset_sha256(&asset, &[], &archive, dir.path(), true, &tx)
            .expect("matching official digest should pass");
        assert_eq!(verified, Some(hash.to_string()));
    }

    #[test]
    fn aborts_download_when_official_api_digest_differs() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let archive = dir.path().join("payload.zip");
        fs::write(&archive, b"abc").expect("write test archive");
        let asset = GithubAsset {
            name: "payload.zip".to_string(),
            browser_download_url: "https://example.invalid/payload.zip".to_string(),
            size: 3,
            digest: Some(format!("sha256:{}", "0".repeat(64))),
        };
        let (tx, _rx) = std::sync::mpsc::channel();
        let error = verify_release_asset_sha256(&asset, &[], &archive, dir.path(), true, &tx)
            .expect_err("mismatched official digest must fail");
        assert!(format!("{:#}", error).contains("RA-INTEGRITY-FAILED"));
    }

    #[test]
    fn continues_with_warning_when_release_has_no_sha256() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let archive = dir.path().join("payload.zip");
        fs::write(&archive, b"abc").expect("write archive");
        let asset = GithubAsset {
            name: "payload.zip".to_string(),
            browser_download_url: "https://example.invalid/payload.zip".to_string(),
            size: 3,
            digest: None,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let result = verify_release_asset_sha256(&asset, &[], &archive, dir.path(), true, &tx)
            .expect("a missing upstream checksum should warn instead of failing");
        assert_eq!(result, None);
        let key = rx.try_iter().find_map(|event| match event {
            super::WorkerEvent::ChecksumNotice(key, file, _, true) if file == "payload.zip" => Some(key),
            _ => None,
        }).expect("missing checksum must warn for the correct package");
        assert_eq!(key, "No official SHA-256 is available for {file}. Installation will continue without hash verification or a SHA-256 badge.");
        use super::UiLocale::*;
        for (locale, expected) in [(PtBr,"sem verificar o hash"),(En,"without hash verification"),(Es,"sin verificar el hash")] {
            let text = super::i18n::ui_message(locale, key, &[("file","payload.zip")]);
            assert!(text.contains(expected) && text.contains("payload.zip") && text.contains("SHA-256"));
        }
    }

    #[test]
    fn legacy_preference_cannot_skip_published_hash() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let archive = dir.path().join("payload.zip");
        fs::write(&archive, b"abc").expect("write archive");
        let asset = GithubAsset {
            name: "payload.zip".to_string(),
            browser_download_url: "https://example.invalid/payload.zip".to_string(),
            size: 3,
            digest: Some(format!("sha256:{}", "0".repeat(64))),
        };
        let (tx, _rx) = std::sync::mpsc::channel();
        let result = verify_release_asset_sha256(&asset, &[], &archive, dir.path(), false, &tx)
            .expect_err("published digest must be enforced");
        assert!(result.to_string().contains("RA-INTEGRITY-FAILED"));
    }

    #[test]
    fn validates_manually_selected_asset_with_adjacent_checksum() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let asset = dir.path().join("manual.zip");
        fs::write(&asset, b"abc").expect("write archive");
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        fs::write(dir.path().join("manual.zip.sha256"), format!("{}  manual.zip\n", hash)).expect("write checksum");
        let (tx, _rx) = std::sync::mpsc::channel();
        let result = verify_local_asset_sha256(&asset, true, &tx).expect("valid local checksum should pass");
        assert_eq!(result, Some(hash.to_string()));
    }

    #[test]
    fn aborts_manual_import_when_local_checksum_does_not_match() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let asset = dir.path().join("manual.zip");
        fs::write(&asset, b"abc").expect("write archive");
        fs::write(dir.path().join("manual.zip.sha256"), format!("{}  manual.zip\n", "0".repeat(64)))
            .expect("write incorrect checksum");
        let (tx, _rx) = std::sync::mpsc::channel();
        let error = verify_local_asset_sha256(&asset, true, &tx)
            .expect_err("mismatched local checksum must abort installation");
        assert!(format!("{:#}", error).contains("RA-INTEGRITY-FAILED"));
    }

    #[test]
    fn continues_unverified_when_manual_asset_has_no_checksum() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let asset = dir.path().join("manual.zip");
        fs::write(&asset, b"abc").expect("write archive");
        let (tx, rx) = std::sync::mpsc::channel();
        let result = verify_local_asset_sha256(&asset, true, &tx)
            .expect("missing local checksum should warn and continue");
        assert_eq!(result, None);
        let key = rx.try_iter().find_map(|event| match event {
            super::WorkerEvent::ChecksumNotice(key, file, _, true) if file == "manual.zip" => Some(key),
            _ => None,
        }).expect("missing checksum must warn for the correct package");
        assert_eq!(key, "No SHA-256 file found next to {file}. Installation will continue without hash verification or a SHA-256 badge.");
        use super::UiLocale::*;
        for (locale, expected) in [(PtBr,"sem verificar o hash"),(En,"without hash verification"),(Es,"sin verificar el hash")] {
            let text = super::i18n::ui_message(locale, key, &[("file","manual.zip")]);
            assert!(text.contains(expected) && text.contains("manual.zip") && text.contains("SHA-256"));
        }
    }
}


#[cfg(test)]
mod sha256_preference_tests {
    use super::UserConfig;

    #[test]
    fn sha256_validation_defaults_to_enabled_for_existing_settings_files() {
        let config: UserConfig = serde_json::from_str(
            r#"{"install_root":"C:\\Games\\RunnerAuto","platform":"Windows","installations":[]}"#,
        ).expect("legacy settings without the new field should still load");
        assert!(config.auto_sha256_validation);
    }

    #[test]
    fn legacy_disabled_sha256_migrates_to_mandatory() {
        let mut config = UserConfig::default();
        config.auto_sha256_validation = false;
        let serialized = serde_json::to_string(&config).expect("serialize settings");
        let restored: UserConfig = serde_json::from_str(&serialized).expect("deserialize settings");
        assert!(restored.auto_sha256_validation);
    }
}

#[cfg(test)]
mod kofi_link_tests {
    use super::configured_kofi_url;

    #[test]
    fn project_kofi_link_uses_the_requested_account() {
        assert_eq!(configured_kofi_url().as_deref(), Some("https://ko-fi.com/runnerauto"));
    }
}

#[cfg(test)]
mod app_language_tests {
    use super::{AppLanguage, UiLocale};
    #[test]
    fn system_display_locale_maps_to_three_supported_languages() {
        use AppLanguage::*;
        for (name, expected) in [("pt-BR", PortugueseBrazil), ("pt-PT", PortugueseBrazil), ("pt-MO", PortugueseBrazil), ("en-US", English), ("en-GB", English), ("es-ES", Spanish), ("es-MX", Spanish), ("es-AR", Spanish), ("zh-Hans-CN", English), ("ja-JP", English), ("fr_CA.UTF-8", English), ("", English), ("sv-SE", English)] {
            assert_eq!(AppLanguage::from_locale_name(name), expected, "{name}");
        }
        assert_eq!(AppLanguage::default(), Auto);
    }
    #[test]
    fn old_language_preferences_deserialize_without_resetting_config() {
        use AppLanguage::*;
        for (name, expected) in [("PortuguesePortugal", PortugueseBrazil), ("PortugueseAsia", PortugueseBrazil), ("EnglishUk", English), ("ChineseMandarin", English), ("Japanese", English), ("Italian", English), ("German", English), ("French", English), ("KoreanSouth", English), ("Russian", English), ("Arabic", English), ("Thai", English), ("Indonesian", English), ("Hindi", English), ("Dutch", English), ("SpanishArgentina", Spanish), ("SpanishMexico", Spanish)] {
            let json = format!("\"{name}\"");
            assert_eq!(serde_json::from_str::<AppLanguage>(&json).unwrap(), expected);
        }
    }
    #[test]
    fn selector_has_only_three_languages_and_auto() {
        use AppLanguage::*;
        assert_eq!(AppLanguage::OPTIONS, [Auto, English, PortugueseBrazil, Spanish]);
        for language in AppLanguage::OPTIONS { assert!(!language.label().is_empty()); assert!(!language.flag_code().is_empty()); }
        assert_eq!(PortugueseBrazil.resolve(), UiLocale::PtBr);
        assert_eq!(English.resolve(), UiLocale::En);
        assert_eq!(Spanish.resolve(), UiLocale::Es);
    }
}

#[cfg(test)]
mod preferences_icon_tests {
    use super::{Icon, PreferencesTab};

    #[test]
    fn every_preferences_tab_has_a_distinct_non_empty_icon() {
        let icons: Vec<Icon> = PreferencesTab::ALL.iter().map(|tab| tab.icon()).collect();
        assert_eq!(icons.len(), 9);
        assert!(icons.iter().all(|icon| *icon != Icon::None));
        for (index, icon) in icons.iter().enumerate() {
            assert!(icons[index + 1..].iter().all(|other| other != icon));
        }
    }

    #[test]
    fn preferences_icons_match_their_sections() {
        assert_eq!(PreferencesTab::Language.icon(), Icon::Language);
        assert_eq!(PreferencesTab::Appearance.icon(), Icon::Appearance);
        assert_eq!(PreferencesTab::Notifications.icon(), Icon::Bell);
        assert_eq!(PreferencesTab::Behavior.icon(), Icon::Sliders);
        assert_eq!(PreferencesTab::Install.icon(), Icon::Database);
        assert_eq!(PreferencesTab::Hardware.icon(), Icon::Hardware);
        assert_eq!(PreferencesTab::About.icon(), Icon::About);
        assert_eq!(PreferencesTab::Support.icon(), Icon::Coffee);
    }
}

impl Drop for RunnerAutoApp {
    fn drop(&mut self) {
        if self.guide_visible { self.dismiss_guide(); }
        self.fps.finish(true);
        self.finish_save_monitor();
        for job in self.save_jobs.drain(..) { let _ = job.join(); }
        self.edge_dock.suspend();
        if self.background_mode_active {
            set_runnerauto_background_mode(false);
            self.background_mode_active = false;
        }
        self.stop_tray();
    }
}

fn main() -> eframe::Result<()> {
    // Uma única instância: abrir de novo restaura a janela existente em vez de duplicar processo e ícone da bandeja.
    #[cfg(target_os = "windows")]
    {
        // After a reset, give the closing instance time to release its mutex.
        if std::env::args().any(|a| a == RELAUNCH_ARG) {
            std::thread::sleep(Duration::from_secs(2));
        }
        if !windows_tray::acquire_single_instance() {
            return Ok(());
        }
    }
    update_storage::prepare();
    let options = eframe::NativeOptions {
        // Glow é suficiente para a interface 2D e evita inicializar o backend WGPU por padrão.
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_app_id(if cfg!(target_os="linux") {"io.github.Kayber2.RunnerAuto"}else{"RunnerAuto"})
            .with_inner_size([1240.0, 840.0])
            // 320 x 300 pontos egui (unidades lógicas) permite Snap em quadrantes;
            // o cabeçalho e a Home empilham os painéis e rolam verticalmente.
            .with_min_inner_size([320.0, 300.0])
            .with_icon(std::sync::Arc::new(app_icon(Palette::for_mode(load_config().theme).dark))),
        ..Default::default()
    };
    eframe::run_native(
        "RunnerAuto",
        options,
        Box::new(|cc| Ok(Box::new(RunnerAutoApp::new(cc)))),
    )
}

#[cfg(test)]
mod header_logo_tests {
    use super::*;

    #[test]
    fn header_logo_has_transparent_background_and_matches_aspect() {
        for (name, bytes) in [("escura", LOGO_DARK_PNG), ("clara", LOGO_LIGHT_PNG)] {
            let image = decode_rgba_png(bytes);
            let [w, h] = image.size;
            assert!((w as f32 / h as f32 - style::HEADER_LOGO_ASPECT).abs() < 0.01, "{name}: proporção {w}x{h}");
            // Sem quadrado de fundo: os quatro cantos são totalmente transparentes.
            for corner in [0, w - 1, (h - 1) * w, h * w - 1] {
                assert_eq!(image.pixels[corner].a(), 0, "{name}: canto {corner} opaco");
            }
            // Mas a arte existe: há pixels opacos.
            assert!(image.pixels.iter().filter(|p| p.a() == 255).count() > w * h / 5, "{name}: arte ausente");
        }
    }
}

#[cfg(test)]
mod home_layout_probe {
    use super::*;

    // A geometria é independente das imagens reais, validadas por outros testes.
    fn seed_layout_textures(app: &mut RunnerAutoApp, ctx: &egui::Context) {
        for card in HomeProjectCard::ALL {
            let texture = ctx.load_texture(format!("probe-{card:?}"), egui::ColorImage::new([8, 8], egui::Color32::WHITE), egui::TextureOptions::LINEAR);
            app.card_textures.insert(card, texture);
            app.card_texture_order.push_back(card);
        }
    }

    /// Simula vários quadros da Home, sem janela, usando o mesmo contêiner do `update` real
    /// (CentralPanel + ScrollArea vertical + Frame) e imprime a altura equalizada por quadro.
    fn run_frames(project: HomeProjectCard, width: f32, frames: usize) -> Vec<(f32, [f32; 3], f32)> {
        let ctx = egui::Context::default();
        let root = tempfile::tempdir().unwrap();
        let mut config = UserConfig::default();
        config.install_root = root.path().to_path_buf();
        let mut app = RunnerAutoApp::new_with_config(&ctx, config, false);
        seed_layout_textures(&mut app, &ctx);
        app.selected_home_project = project;
        app.screen = Screen::Home;
        app.disk_project = Some(app.selected_home_project);
        app.disk = Some(Default::default());
        let mut out = Vec::new();
        for i in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0))),
                time: Some(i as f64 * 0.016),
                ..Default::default()
            };
            let mut content_h = 0.0;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("probe")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::none().show(ui, |ui| {
                                app.draw_home(ui);
                            });
                            content_h = ui.min_rect().height();
                        });
                });
            });
            out.push((app.home_eq_height, app.home_nat, content_h));
        }
        out
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pengvin_and_vodka_profile_selects_align() {
        fn fields(project: HomeProjectCard, width: f32) -> Vec<egui::Rect> {
            let ctx = egui::Context::default();
            let root = tempfile::tempdir().unwrap();
            let config = UserConfig { install_root: root.path().to_owned(), ..Default::default() };
            let mut app = RunnerAutoApp::new_with_config(&ctx, config, false);
            app.locale = UiLocale::PtBr;
            app.selected_home_project = project;
            app.screen = Screen::Home;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.draw_project_hud(ui));
            });
            if project == HomeProjectCard::PengVIn {
                let text: Vec<_> = out.shapes.iter().filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) => Some(t.galley.text()),
                    _ => None,
                }).collect();
                let rows = ["PRESET DO MOTOR", "MODO JANELA", "UPSCALING", "MODO DE UPSCALING",
                    "GERADOR DE QUADROS", "GERAÇÃO DE QUADROS", "LIMITE DE FPS"];
                assert!(!text.contains(&"PRESET GRÁFICO"), "{text:?}");
                let mut labels = text.iter();
                for expected in rows {
                    assert!(labels.any(|s| *s == expected), "{expected}: {text:?}");
                }
            }
            let mut rects = Vec::new();
            for shape in out.shapes {
                if let egui::Shape::Rect(r) = shape.shape {
                    if r.rect.height() == 26. && r.rect.width() > 60. && !rects.contains(&r.rect) {
                        rects.push(r.rect);
                    }
                }
            }
            rects
        }
        for width in [320., 380., 480.] {
            let vodka = fields(HomeProjectCard::Vodka, width);
            assert_eq!(vodka.len(), 10, "{vodka:?}");
            assert_eq!(fields(HomeProjectCard::PengVIn, width), vodka[..8]);
        }
    }

    fn fake_release(i: usize, body_lines: usize) -> GithubRelease {
        GithubRelease {
            tag_name: format!("v1.{i}.0-amd"),
            name: Some(format!("LARP AMD 1.{i}.0")),
            body: Some((0..body_lines).map(|n| format!("Linha de notas {n} com texto longo o bastante para quebrar em varias linhas dentro da coluna")).collect::<Vec<_>>().join("\n")),
            published_at: Some("2026-12-01T10:00:00Z".into()),

            prerelease: false,
            assets: vec![GithubAsset { name: format!("LARP-AMD-1.{i}.0.zip"), browser_download_url: "https://example.invalid/x.zip".into(), size: 123456, digest: None }],
        }
    }

    fn run_frames_state(width: f32, frames: usize, storage_open: bool, notes: bool, releases: usize) -> Vec<(f32, [f32; 3], f32)> {
        let ctx = egui::Context::default();
        let root = tempfile::tempdir().unwrap();
        let mut config = UserConfig::default();
        config.install_root = root.path().to_path_buf();
        let mut app = RunnerAutoApp::new_with_config(&ctx, config, false);
        seed_layout_textures(&mut app, &ctx);
        app.gpu.vendor = GpuVendor::Amd;
        app.config.platform = TargetOs::Windows;
        app.selected_project = ProjectKind::LarpAmd;
        app.selected_home_project = HomeProjectCard::LarpAmd;
        app.screen = Screen::Home;
        app.larp_amd_releases = (0..releases).map(|i| fake_release(i, 30)).collect();
        app.catalog_loaded = true;
        app.storage_open = storage_open;
        app.show_release_notes = notes;
        app.disk_project = Some(app.selected_home_project);
        app.disk = Some(Default::default());
        let mut out = Vec::new();
        for i in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0))),
                time: Some(i as f64 * 0.016),
                ..Default::default()
            };
            let mut content_h = 0.0;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().id_salt("probe").auto_shrink([false, false]).show(ui, |ui| {
                        Frame::none().show(ui, |ui| { app.draw_home(ui); });
                        content_h = ui.min_rect().height();
                    });
                });
            });
            out.push((app.home_eq_height, app.home_nat, content_h));
        }
        out
    }

    /// Regressão: a altura equalizada das colunas da Home NÃO pode crescer a cada quadro.
    #[test]
    fn home_columns_height_is_stable() {
        for width in [1500.0_f32, 1000.0, 600.0] {
            for mask in 0..4u8 {
                let (st, n) = (mask & 1 != 0, mask & 2 != 0);
                let f = run_frames_state(width, 40, st, n, 12);
                assert!(
                    (f[39].0 - f[20].0).abs() < 0.5 && (f[39].2 - f[20].2).abs() < 0.5,
                    "colunas crescendo em loop: w={width} storage={st} notes={n} eq {:.1}->{:.1} h {:.0}->{:.0}",
                    f[20].0, f[39].0, f[20].2, f[39].2
                );
            }
        }
    }

    #[test]
    fn probe_home_eq_height() {
        for project in HomeProjectCard::ALL {
            for width in [1500.0_f32, 1000.0, 600.0] {
                let frames = run_frames(project, width, 40);
                let first = frames[5];
                let last = frames[39];
                println!("{:?} w={} f5 eq={:.1} nat={:?} | f39 eq={:.1} nat={:?}", project, width, first.0, first.1, last.0, last.1);
                assert!(last.0.is_finite() && last.1.iter().all(|height| height.is_finite()));
                assert!((last.0 - frames[20].0).abs() < 1.0, "unstable home height: {project:?}, {width}");
            }
        }
    }
}

#[cfg(test)]
mod game_exit_diagnostic_tests {
    use super::*;

    #[test]
    fn normal_exit_does_not_create_failure() {
        assert!(game_exit_failure_reason(Some(0), "game closed normally").is_none());
    }

    #[test]
    fn non_zero_exit_is_reported_without_claiming_a_root_cause() {
        let reason = game_exit_failure_reason(Some(1), "").unwrap();
        assert!(reason.contains("código de saída diferente de zero"));
    }

    #[test]
    fn shader_and_pipeline_errors_are_detected_from_logs() {
        assert!(game_exit_log_signal("ERROR: shader compilation failed")
            .unwrap().contains("compilação de shaders"));
        assert!(game_exit_log_signal("pipeline compilation failed")
            .unwrap().contains("pipelines gráficos"));
    }

    #[test]
    fn missing_pipeline_completion_is_not_itself_a_crash_signal() {
        assert!(game_exit_failure_reason(None, "still loading shaders and pipelines").is_none());
    }
}

#[cfg(test)]
mod direct_external_engine_tests {
    use super::*;

    #[test]
    fn external_ports_are_registered_for_direct_runtime_execution() {
        for project in [HomeProjectCard::MiniXs, HomeProjectCard::Vodka, HomeProjectCard::SherexAmd, HomeProjectCard::Jaxe, HomeProjectCard::ProjectKovak, HomeProjectCard::Shadder] {
            assert!(project_registry::get(project).is_some());
            assert!(project.has_play_integration());
        }
        assert!(!HomeProjectCard::ProjectKovak.uses_native_launcher());
        assert!(!HomeProjectCard::Shadder.uses_native_launcher());
    }

    #[test]
    fn release_assets_match_the_current_official_windows_packages() {
        let kovak = GithubRelease {
            tag_name: "v0.8.0".into(), name: None, body: None,
            published_at: None, prerelease: false,
            assets: vec![GithubAsset {
                name: "kovak-win64.zip".into(),
                browser_download_url: "https://example.invalid/kovak-win64.zip".into(),
                size: 1024, digest: None,
            }],
        };
        let shadder = GithubRelease {
            tag_name: "v10.0".into(), name: None, body: None,
            published_at: None, prerelease: false,
            assets: vec![GithubAsset {
                name: "SHADDER-v10.0-Windows.zip".into(),
                browser_download_url: "https://example.invalid/SHADDER-v10.0-Windows.zip".into(),
                size: 1024, digest: None,
            }],
        };
        assert!(engine_asset(HomeProjectCard::ProjectKovak, &kovak).is_some());
        assert!(engine_asset(HomeProjectCard::Shadder, &shadder).is_some());
    }
}

#[cfg(test)]
mod library_button_tests {
    use super::*;

    fn install(id: &str, project: ProjectKind, game_dir: Option<&str>) -> Installation {
        Installation {
            id: id.to_string(),
            project,
            version: "1.0.0".into(),
            platform: TargetOs::Windows,
            gpu: GpuVendor::Amd,
            path: PathBuf::from(format!("C:/ports/{id}")),
            install_root: PathBuf::from("C:/ports"),
            installed_at: "2026-12-13".into(),
            game_dir: game_dir.map(PathBuf::from),
            applied_profile: None,
            applied_profile_revision: 0,
        }
    }

    /// Duas instalações: "a" sem Pasta do Game, "b" configurada.
    fn app_with_two() -> RunnerAutoApp {
        let ctx = egui::Context::default();
        let mut app = RunnerAutoApp::new_with_ctx(&ctx);
        app.config.installations = vec![
            install("a", ProjectKind::LarpAmd, None),
            install("b", ProjectKind::LarpCity, Some("C:/game")),
        ];
        app.config.external_engine_installations.clear();
        app.config.active_engine_path = None;
        app.config.active_id = Some("b".into());
        app.active_game_session_key = None;
        app.working = false;
        app.game_process = None;
        app.external_game_pid = None;
        app.game_launch_pending = false;
        app.game_launch_watch_until = None;
        app.stopping_game = false;
        app.game_stop_requested = false;
        app
    }

    #[test]
    fn neo_export_roundtrips_and_invalid_import_never_touches_ini() {
        let dir=tempfile::tempdir().unwrap();
        let mut app=app_with_two();
        let rec=&mut app.config.installations[0];
        rec.path=dir.path().join("LarpCityNeo-Windows-AMD");
        rec.install_root=dir.path().to_owned();
        rec.project=ProjectKind::LarpNeo;
        rec.version="neo-t13".into();
        let path=ops::settings_ini_path(rec);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original="[Local]\nprivate_option=stay\n";
        fs::write(&path,original).unwrap();
        let target=LibraryTarget::LarpInstallation(rec.id.clone());
        let doc=app.build_preset_document(&target).unwrap();
        let doc=PresetDocument::decode(&doc.encode().unwrap()).unwrap();
        app.validate_preset_payload(&target,&doc).unwrap();
        assert!(!doc.payload.to_string().contains("private_option"));
        for (key,value) in [("key","unknown_injected_key"),("value","invalid\nline"),("section","wrong")] {
            let mut bad=doc.clone();
            bad.payload["settings"][0][key]=serde_json::json!(value);
            assert!(app.apply_preset_document(&target,&bad).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(),original);
        }
        app.apply_preset_document(&target,&doc).unwrap();
        assert!(fs::read_to_string(path).unwrap().contains("private_option"));
    }

    fn state(app: &RunnerAutoApp, index: usize) -> (&'static str, bool) {
        let record = app.config.installations[index].clone();
        app.local_card_action(&record, index)
    }

    #[test]
    fn use_is_enabled_on_other_project_even_without_game_folder() {
        let app = app_with_two();
        assert_eq!(state(&app, 1), ("JOGAR", true), "projeto ativo deve oferecer JOGAR");
        // Antes: USAR ficava desabilitado porque "a" não tinha game_dir.
        assert_eq!(state(&app, 0), ("USAR", true), "outro projeto deve poder ser selecionado com USAR");
    }

    #[test]
    fn switching_active_project_swaps_labels() {
        let mut app = app_with_two();
        app.config.active_id = Some("a".into());
        assert_eq!(state(&app, 0), ("JOGAR", true));
        assert_eq!(state(&app, 1), ("USAR", true));
    }

    #[test]
    fn external_port_active_means_no_local_card_is_active() {
        let mut app = app_with_two();
        app.config.active_engine_path = Some(PathBuf::from("C:/ports/minixs"));
        app.config.active_id = None;
        // Antes: o fallback de active_installation_index() deixava um cartão LARP como "JOGAR".
        assert_eq!(state(&app, 0), ("USAR", true));
        assert_eq!(state(&app, 1), ("USAR", true));
    }

    #[test]
    fn running_game_shows_in_use_on_its_card_and_blocks_the_rest() {
        let mut app = app_with_two();
        app.external_game_pid = Some(4242);
        app.active_game_session_key = Some("b".into());
        app.selected_home_project=HomeProjectCard::Jaxe;
        assert_eq!(app.session_project(),Some(port_manager::native_card(app.config.installations[1].project)));
        assert_eq!(state(&app, 1), ("EM USO", false));
        assert_eq!(state(&app, 0), ("USAR", false), "troca fica bloqueada enquanto o jogo roda");
    }

    #[test]
    fn pending_launch_shows_running() {
        let mut app = app_with_two();
        app.game_launch_pending = true;
        app.active_game_session_key = Some("b".into());
        assert_eq!(state(&app, 1), ("EXECUTANDO", false));
    }

    #[test]
    fn buttons_return_to_normal_after_session_ends() {
        let mut app = app_with_two();
        app.external_game_pid = Some(4242);
        app.active_game_session_key = Some("b".into());
        app.finish_game_session();
        assert_eq!(state(&app, 1), ("JOGAR", true));
        assert_eq!(state(&app, 0), ("USAR", true));
    }

    #[test]
    fn busy_worker_blocks_buttons() {
        let mut app = app_with_two();
        app.working = true;
        assert_eq!(state(&app, 0), ("USAR", false));
    }
}

#[cfg(test)]
mod background_tests {
    use super::*;

    #[test]
    fn removed_glass_preference_is_not_written_to_settings() {
        let serialized = serde_json::to_value(UserConfig::default()).expect("serializar configuração padrão");
        assert!(serialized.get("glass_effect_enabled").is_none());
        assert_eq!(serialized.get("multi_card_glow_hover_enabled").and_then(|v| v.as_bool()), Some(true));
    }

    #[test]
    fn aurora_overlay_is_transparent_away_from_the_corner() {
        let image = make_aurora_overlay(AuroraBackground::WIDTH, AuroraBackground::HEIGHT);
        let [w, h] = image.size;
        let at = |nx: f32, ny: f32| image.pixels[((ny * (h - 1) as f32) as usize) * w + (nx * (w - 1) as f32) as usize];
        assert!(at(0.0, 0.5).a() <= 1, "lado esquerdo deve ficar sem brilho");
        assert!(at(0.4, 0.1).a() <= 1, "o brilho não pode chegar ao centro da janela");
        assert!(at(1.0, 0.0).a() > 190, "o pixel do canto superior direito deve receber a Aurora");
        assert!(at(0.97, 0.06).a() > 60, "a transição continua visível logo abaixo do canto");
        assert!(at(0.91, 0.68).a() <= 1, "não há mais um segundo brilho na lateral direita");
        assert!(at(0.97, 0.60).a() <= 1, "o brilho não desce além do canto superior");
    }

    #[test]
    fn aurora_is_soft_with_no_hard_edge() {
        // Percorre o raio em linha reta: o alfa só pode diminuir, sem degraus bruscos.
        let image = make_aurora_overlay(AuroraBackground::WIDTH, AuroraBackground::HEIGHT);
        let [w, height] = image.size;
        assert!(height > 0);
        let row = 0usize;
        let mut previous = image.pixels[row * w + (w - 1)].a();
        for x in (0..w).rev().step_by(4) {
            let alpha = image.pixels[row * w + x].a();
            assert!(alpha <= previous.saturating_add(2), "alfa subiu de {previous} para {alpha} em x={x}");
            assert!(previous.saturating_sub(alpha) < 14, "degrau de alfa em x={x}: {previous} -> {alpha}");
            previous = alpha;
        }
    }

    #[test]
    fn aurora_radius_is_smaller_than_the_original_glow() {
        // O brilho original ainda tinha alfa expressivo a 0.30 de distância do foco; agora não.
        let image = make_aurora_overlay(AuroraBackground::WIDTH, AuroraBackground::HEIGHT);
        let [w, h] = image.size;
        let pixel = image.pixels[(0.10 * (h - 1) as f32) as usize * w + (0.67 * (w - 1) as f32) as usize];
        assert!(pixel.a() < 12, "alfa a 0.30 do foco: {}", pixel.a());
    }

    #[test]
    fn fade_and_native_titlebar_follow_the_active_theme() {
        assert_eq!(fade_rgb(true), [0, 0, 0], "tema escuro usa o overlay escuro");
        assert_eq!(fade_rgb(false), [255, 255, 255], "tema claro usa overlay branco");
        assert_eq!(background_base_rgb(true), [0, 0, 0]);
        assert_eq!(background_base_rgb(false), [238, 238, 238]);
    }

    #[test]
    fn theme_icons_have_valid_multiresolution_ico_payloads() {
        for icon in [ICON_DARK_ICO, ICON_LIGHT_ICO] {
            let resource = largest_icon_resource(icon).expect("ICO válido e com pelo menos uma imagem");
            assert!(resource.starts_with(b"\x89PNG\r\n\x1a\n"), "a maior variante do ICO deve preservar o payload PNG e a transparência");
        }
    }

    #[test]
    fn background_overlay_hex_parser_accepts_rgb_and_rejects_partial_values() {
        assert_eq!(parse_hex_rgb("#13F9C0"), Some([19, 249, 192]));
        assert_eq!(parse_hex_rgb("13f9c0"), Some([19, 249, 192]));
        assert_eq!(parse_hex_rgb("#FFF"), None);
        assert_eq!(parse_hex_rgb("#GG0000"), None);
        assert_eq!(format_hex_rgb([19, 249, 192]), "#13F9C0");
    }

    #[test]
    fn background_overlay_presets_match_the_sunset_and_night_palettes() {
        let sunset: Vec<_> = BACKGROUND_OVERLAY_PRESETS.iter().filter(|(_, _, group)| *group == "sunset").collect();
        let night: Vec<_> = BACKGROUND_OVERLAY_PRESETS.iter().filter(|(_, _, group)| *group == "night").collect();
        assert_eq!(sunset.len(), 9);
        assert_eq!(night.len(), 7);
        for (name, hex, _) in BACKGROUND_OVERLAY_PRESETS {
            assert!(!name.trim().is_empty());
            assert!(parse_hex_rgb(hex).is_some(), "preset {name} tem HEX inválido: {hex}");
        }
        assert!(BACKGROUND_OVERLAY_PRESETS.iter().any(|(_, hex, _)| *hex == "#FFD36E"));
        assert!(BACKGROUND_OVERLAY_PRESETS.iter().any(|(_, hex, _)| *hex == "#141B4D"));
    }

    #[test]
    fn background_overlay_opacity_is_persisted_as_percent_and_can_be_disabled() {
        let mut config = UserConfig::default();
        assert_eq!(config.background_overlay_opacity, 8);
        assert_eq!(background_overlay_color(&config).unwrap().a(), 20);
        config.background_overlay_opacity = 100;
        assert_eq!(background_overlay_color(&config).unwrap().a(), 255);
        config.background_overlay_enabled = false;
        assert!(background_overlay_color(&config).is_none());
    }

    #[test]
    fn popular_background_extensions_are_supported_case_insensitively() {
        for extension in ["png", "JPG", "jpeg", "webp", "BMP", "gif", "tif", "TIFF", "ico", "tga", "qoi", "pnm", "ppm", "pgm", "pbm"] {
            assert!(supported_background_extension(Path::new(&format!("wallpaper.{extension}"))), "{extension}");
        }
        assert!(!supported_background_extension(Path::new("wallpaper.svg")));
    }



    #[test]
    fn cover_uv_fills_different_viewports_without_distorting_the_image() {
        let cases = [
            (egui::vec2(1920.0, 1080.0), egui::vec2(1600.0, 900.0)), // 16:9
            (egui::vec2(2560.0, 1080.0), egui::vec2(1600.0, 900.0)), // 21:9
            (egui::vec2(1000.0, 1000.0), egui::vec2(1600.0, 900.0)), // 1:1
            (egui::vec2(900.0, 1600.0), egui::vec2(1600.0, 900.0)), // retrato
        ];
        for (viewport, image_size) in cases {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, viewport);
            let uv = AuroraBackground::cover_uv(image_size, screen);
            let visible_image_aspect = (image_size.x * uv.width()) / (image_size.y * uv.height());
            let viewport_aspect = viewport.x / viewport.y;
            assert!((visible_image_aspect - viewport_aspect).abs() < 1e-4,
                "proporção visível {visible_image_aspect} deve acompanhar a janela {viewport_aspect}; uv={uv:?}");
            assert!(uv.width() <= 1.0 && uv.height() <= 1.0 && uv.width() > 0.0 && uv.height() > 0.0);
        }
    }
}

#[cfg(test)]
mod smart_game_mode_config_tests {
    use super::*;
    #[test]
    fn default_legacy_and_roundtrip() {
        let mut config = UserConfig::default();
        assert!(config.smart_game_mode);
        let mut json = serde_json::to_value(&config).unwrap();
        json.as_object_mut().unwrap().remove("smart_game_mode");
        assert!(serde_json::from_value::<UserConfig>(json).unwrap().smart_game_mode);
        // An explicitly saved opt-out must survive an upgrade and restart.
        config.smart_game_mode = false;
        let loaded: UserConfig = serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert!(!loaded.smart_game_mode);
        config.smart_game_mode = true;
        let loaded: UserConfig = serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert!(loaded.smart_game_mode);
    }
}

#[cfg(test)]
#[test]
fn global_library_search_is_modal_safe_and_focus_is_consumed_once() {
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig::default(), false);
    app.library_query = "Ação".into();
    for page in [Screen::Home, Screen::Settings, Screen::Installed] {
        app.screen = page;
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key { key: egui::Key::F, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        let _ = ctx.run(input, |ctx| {
            app.library_shortcut(ctx, true);
            assert!(!app.pending_focus_library_search);
            app.library_shortcut(ctx, false);
            assert!(app.screen == Screen::Installed && app.library_search_open && app.pending_focus_library_search);
            egui::CentralPanel::default().show(ctx, |ui| app.draw_installed_header(ui, 0, true));
            app.library_shortcut(ctx, false);
            assert!(!app.pending_focus_library_search);
            let id = egui::Id::new("library_port_filter");
            assert!(ctx.memory(|m| m.has_focus(id)));
            let range = egui::TextEdit::load_state(ctx,id).unwrap().cursor.char_range().unwrap();
            assert_eq!(range.sorted().map(|cursor| cursor.index), [0,4]);
        });
    }
}



#[cfg(test)]
#[test]
fn responsive_header_layout() {
    let ctx = egui::Context::default();
    let root = tempfile::tempdir().unwrap();
    let mut app = RunnerAutoApp::new_with_config(&ctx, UserConfig {
        install_root: root.path().to_owned(), ..Default::default()
    }, false);
    style::install_fonts(&ctx);
    for lang in [UiLocale::PtBr, UiLocale::Es, UiLocale::En] {
        app.locale = lang;
        for width in (320..=1600).step_by(13).chain([320, 360, 480, 768, 1024, 1280, 1320, 1920, 2560]) {
            #[cfg(target_os = "linux")]
            { app.selected_home_project = if width % 2 == 0 { HomeProjectCard::PengVIn } else { HomeProjectCard::LarpCity }; }
            let w = width as f32;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 300.))),
                ..Default::default()
            };
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some([1., 1.25, 1.5, 2.][width % 4]);
            let out = ctx.run(input, |ctx| {
                egui::TopBottomPanel::top("test-header").frame(egui::Frame {
                    inner_margin: egui::Margin::symmetric((w * 0.018).clamp(6.,32.),12.),
                    ..Default::default()
                }).show(ctx, |ui| {
                    let available = ui.max_rect();
                    app.draw_header(ui);
                    let used = ui.min_rect();
                    assert!(used.left() >= available.left()-1. && used.right() <= available.right()+1. && used.height() < 170.,
                        "width={w} available={available:?} used={used:?}");
                });
            });
            // At 1320 px the responsive header may intentionally switch to icon-only
            // navigation to keep the logo, utilities and play controls within the row.
            // Verify the visible text tab at a width where the full navigation is selected.
            // Compact tabs retain the same translated label through WidgetInfo and hover text.
            if width == 1920 {
                let home = app.tr("Início", "Home", "Inicio").to_uppercase();
                assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == home)), "missing full navigation tab {home}");
            }
        }
    }
}
