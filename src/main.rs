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
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use walkdir::WalkDir;
use zip::ZipArchive;

mod connectivity;
mod game_settings;
mod gpu_caps;
mod home_panels;
pub(crate) mod ini;
mod benchmarks;
#[allow(dead_code)]
mod style;
mod backup;
mod rollback;
mod storage_layout;
mod storage_page;
mod app_update;
mod setup_wizard;
mod notifications;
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
mod jaxe_catalog;
mod minixs_catalog;
mod native_catalog;
mod external_quick;
mod kovak_catalog;
mod shadder_catalog;
mod sherex_catalog;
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
const USER_AGENT: &str = "RunnerAuto/1.0.0 (+https://github.com/Kayber2/RunnerAuto)";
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

/// Caminhos absolutos de uma máquina nunca devem ser carregados para outro computador num preset.
fn looks_like_local_path_value(value: &str) -> bool {
    let value = value.trim();
    value.starts_with("\\")
        || value.starts_with('/')
        || value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with(".\\")
        || value.starts_with("..\\")
        || (value.len() >= 3
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value.as_bytes()[1] == b':'
            && matches!(value.as_bytes()[2], b'\\' | b'/'))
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
/// Tema escuro: #0A0F14 com texto claro. Tema claro: branco com texto escuro.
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
static ICON_DARK_ICO: &[u8] = include_bytes!("../assets/icons/runnerauto-dark.ico");
static ICON_LIGHT_ICO: &[u8] = include_bytes!("../assets/icons/runnerauto-light.ico");
static APP_ICON_THEME_DARK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// Extrai a imagem de maior resolução de um arquivo .ico (incluindo payload PNG).
/// O Windows recebe o RT_ICON diretamente via CreateIconFromResourceEx.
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
fn card_background_bytes(card: HomeProjectCard) -> &'static [u8] {
    match card {
        HomeProjectCard::LarpCity => include_bytes!("../assets/cards/larpcity.png"),
        HomeProjectCard::LarpNeo => include_bytes!("../assets/cards/larpcity_neo.png"),
        HomeProjectCard::LarpAmd => include_bytes!("../assets/cards/larp_amd.png"),
        HomeProjectCard::MiniXs => include_bytes!("../assets/cards/minixs.png"),
        HomeProjectCard::Vodka => include_bytes!("../assets/cards/vodka.png"),
        HomeProjectCard::SherexAmd => include_bytes!("../assets/cards/sherex_amd.png"),
        HomeProjectCard::Jaxe => include_bytes!("../assets/cards/jaxe.png"),
        HomeProjectCard::ProjectKovak => include_bytes!("../assets/cards/project_kovak.png"),
        HomeProjectCard::Shadder => include_bytes!("../assets/cards/shadder.png"),
        HomeProjectCard::LegacyUnsupported => &[],
    }
}

fn decode_card_png(bytes: &[u8]) -> egui::ColorImage {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("PNG de card embutido inválido");
    let mut buffer = vec![0; reader.output_buffer_size().expect("PNG de card grande demais")];
    let info = reader.next_frame(&mut buffer).expect("PNG de card embutido corrompido");
    assert_eq!(info.color_type, png::ColorType::Rgb, "os fundos dos cards devem ser PNG RGB");
    let width = info.width as usize;
    let height = info.height as usize;
    let source = &buffer[..info.buffer_size()];
    // Os cards têm apresentação reduzida: metade da dimensão conserva nitidez suficiente
    // e utiliza apenas 25% dos bytes da textura original.
    let out_w = (width / 2).max(1);
    let out_h = (height / 2).max(1);
    let mut reduced = Vec::with_capacity(out_w * out_h * 3);
    for y in 0..out_h {
        for x in 0..out_w {
            let x0=(x*2).min(width-1); let y0=(y*2).min(height-1);
            let x1=(x0+1).min(width-1); let y1=(y0+1).min(height-1);
            for c in 0..3 {
                let sum=source[(y0*width+x0)*3+c] as u16+source[(y0*width+x1)*3+c] as u16
                    +source[(y1*width+x0)*3+c] as u16+source[(y1*width+x1)*3+c] as u16;
                reduced.push((sum/4) as u8);
            }
        }
    }
    egui::ColorImage::from_rgb([out_w, out_h], &reduced)
}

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
    LarpCity,
    LarpNeo,
}

impl ProjectKind {
    fn releases_url(self) -> &'static str { port_manager::port(port_manager::native_card(self)).expect("registered native port").releases_url }

    fn label(self) -> &'static str {
        match self {
            Self::LarpAmd => "Larp AMD",
            Self::LarpCity => "LarpCity",
            Self::LarpNeo => "LarpCity Neo",
        }
    }

    fn repo(self) -> &'static str { port_manager::port(port_manager::native_card(self)).expect("registered native port").repository }

    /// Canal de distribuição: LarpCity (larpcity/larp) é o principal; o Neo (larpcity/larpcity-neo)
    /// é a edição experimental em C++ e só publica pré-releases.
    fn channel(self) -> ProjectChannel {
        match self {
            Self::LarpAmd | Self::LarpCity => ProjectChannel::Principal,
            Self::LarpNeo => ProjectChannel::Experimental,
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::LarpAmd => "LarpAMD",
            Self::LarpNeo => "LarpCityNeo",
            Self::LarpCity => "LarpCity",
        }
    }
}

/// Cartões do catálogo. LARP usa o instalador integrado; MiniXS/VODKA são pacotes externos;
/// Sherex AMD pode iniciar pelo script oficial sem abrir a interface gráfica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
enum HomeProjectCard {
    LarpCity,
    LarpNeo,
    LarpAmd,
    MiniXs,
    Vodka,
    SherexAmd,
    Jaxe,
    ProjectKovak,
    Shadder,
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
            "MiniXs" => Self::MiniXs,
            "Vodka" => Self::Vodka,
            "SherexAmd" => Self::SherexAmd,
            "Jaxe" => Self::Jaxe,
            "ProjectKovak" => Self::ProjectKovak,
            "Shadder" => Self::Shadder,
            _ => Self::LegacyUnsupported,
        })
    }
}

impl HomeProjectCard {
    fn releases_url(self) -> &'static str { port_manager::port(self).map(|entry| entry.releases_url).unwrap_or("") }

    /// Origens alternativas verificadas do runtime, não launchers gráficos.
    fn alternative_releases_url(self) -> Option<&'static str> { port_manager::port(self).and_then(|entry| entry.alternative) }

    const ALL: [Self; 9] = [Self::LarpCity, Self::LarpNeo, Self::LarpAmd, Self::MiniXs, Self::Vodka, Self::SherexAmd, Self::Jaxe, Self::ProjectKovak, Self::Shadder];

    fn filtered(filter: u8) -> Vec<Self> {
        Self::ALL.into_iter().filter(|card| project_gpu_filter_matches(*card, filter)).collect()
    }

    fn memory_filter_id(self) -> &'static str {
        match self {
            Self::LarpCity => "larpcity",
            Self::LarpNeo => "larpcity_neo",
            Self::LarpAmd => "larp_amd",
            Self::MiniXs => "minixs",
            Self::Vodka => "vodka",
            Self::SherexAmd => "sherex_amd",
            Self::Jaxe => "jaxe",
            Self::ProjectKovak => "project_kovak",
            Self::Shadder => "shadder",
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
            Self::MiniXs => "MiniXS",
            Self::Vodka => "VODKA",
            Self::SherexAmd => "Sherex AMD",
            Self::Jaxe => "JAXE",
            Self::ProjectKovak => "Project-Kovak",
            Self::Shadder => "SHADDER",
            Self::LegacyUnsupported => "Unsupported",
        }
    }

    fn badge(self, locale: UiLocale) -> &'static str {
        match self {
            Self::LarpCity => i18n::tr(locale, "Principal", "Main", "Principal"),
            Self::LarpNeo => i18n::tr(locale, "Experimental", "Experimental", "Experimental"),
            Self::LarpAmd => "AMD",
            Self::MiniXs => i18n::tr(locale, "Motor", "Engine", "Motor"),
            Self::Vodka => "AMD · NVIDIA",
            Self::SherexAmd => i18n::tr(locale, "Somente AMD", "AMD Only", "Solo AMD"),
            Self::Jaxe => i18n::tr(locale, "Somente AMD", "AMD Only", "Solo AMD"),
            Self::ProjectKovak => i18n::tr(locale, "AMD EXP. · NVIDIA", "AMD EXP. · NVIDIA", "AMD EXP. · NVIDIA"),
            Self::Shadder => i18n::tr(locale, "AMD · NVIDIA", "AMD · NVIDIA", "AMD · NVIDIA"),
            Self::LegacyUnsupported => "",
        }
    }

    fn hardware(self, locale: UiLocale) -> &'static str {
        match self {
            Self::LarpCity | Self::LarpNeo | Self::MiniXs => "AMD  /  NVIDIA",
            Self::LarpAmd => i18n::tr(locale, "Somente AMD", "AMD Only", "Solo AMD"),
            Self::Vodka => "AMD / NVIDIA",
            Self::SherexAmd => "AMD Radeon",
            Self::Jaxe => "AMD Radeon RX 6000+",
            Self::ProjectKovak => "NVIDIA · AMD EXPERIMENTAL",
            Self::Shadder => "AMD  /  NVIDIA",
            Self::LegacyUnsupported => "",
        }
    }

    fn larp_kind(self) -> Option<ProjectKind> {
        match self {
            Self::LarpCity => Some(ProjectKind::LarpCity),
            Self::LarpNeo => Some(ProjectKind::LarpNeo),
            Self::LarpAmd => Some(ProjectKind::LarpAmd),
            Self::MiniXs | Self::Vodka | Self::SherexAmd | Self::Jaxe | Self::ProjectKovak | Self::Shadder | Self::LegacyUnsupported => None,
        }
    }

    fn is_external_engine(self) -> bool {
        matches!(self, Self::MiniXs | Self::Vodka | Self::SherexAmd | Self::Jaxe | Self::ProjectKovak | Self::Shadder)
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

impl EngineWindowMode {
    fn cli_value(self) -> &'static str {
        match self {
            Self::Windowed => "windowed",
            Self::BorderlessWindowed => "borderless-windowed",
            Self::Borderless => "borderless",
            Self::Fullscreen => "fullscreen",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Windowed => "Janela",
            Self::BorderlessWindowed => "Janela sem bordas",
            Self::Borderless => "Sem bordas",
            Self::Fullscreen => "Tela cheia",
        }
    }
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
    /// GPU-alvo do port. Option mantém compatibilidade com manifestos antigos.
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

/// Resolve the same game directory for UI and launch, including older installations.
fn resolve_engine_game_dir(record: &ExternalEngineInstallation, global: Option<&Path>) -> Option<PathBuf> {
    record.game_dir.as_deref().into_iter().chain(global)
        .find(|dir| dir.join("game_scarlett_master.exe").is_file())
        .map(Path::to_path_buf)
}

/// Estado derivado do catálogo para o projeto selecionado, compartilhado pelas três colunas.
struct CatalogState {
    option: Option<ReleaseOption>,
    existing: bool,
    option_compatible: bool,
    is_update_asset: bool,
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
    fn western_label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic", Self::PortugueseBrazil => "Portuguese (Brazil)",
            Self::English => "English (United States)", Self::Spanish => "Spanish (Spain)",
        }
    }
    fn display_label(self) -> String { format!("{} — {}", self.label(), self.western_label()) }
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
    install_root: PathBuf,
    /// Pasta raiz do jogo compartilhada por todos os ports instalados.
    #[serde(default)]
    game_root_dir: Option<PathBuf>,
    #[serde(default)]
    setup_completed: bool,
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
    /// Exibe a janela de console dos CLIs/scripts dos ports durante a inicialização. Desativado por padrão.
    #[serde(default)]
    show_port_cmd_windows: bool,
    /// Valida automaticamente os pacotes quando o upstream fornece um checksum SHA-256.
    #[serde(default = "default_true")]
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
    /// Desliga as animações do overlay (spinner e pontos) para movimento reduzido.
    #[serde(default)]
    reduce_motion: bool,
    /// Exibe o filtro inteligente de GPU, VRAM e RAM na galeria de projetos.
    #[serde(default = "default_true")]
    smart_project_filter_enabled: bool,
    /// Ativa o Multi Card Glow Hover individual em todos os cartões da interface.
    #[serde(default = "default_true")]
    multi_card_glow_hover_enabled: bool,
    /// Presets CLI independentes: não reaproveitam settings.ini dos projetos LARP.
    #[serde(default)]
    minixs_preset: EnginePreset,
    #[serde(default)]
    vodka_preset: EnginePreset,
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
    kovak_console: EngineConsoleMode,
    #[serde(default)]
    shadder_console: EngineConsoleMode,
}

impl UserConfig {
    fn engine_console(&self, project: HomeProjectCard) -> EngineConsoleMode {
        match project {
            HomeProjectCard::MiniXs => self.minixs_preset.console,
            HomeProjectCard::Vodka => self.vodka_preset.console,
            HomeProjectCard::Jaxe => if self.jaxe_preset.console == JaxeProfile::SeriesS { EngineConsoleMode::SeriesS } else { EngineConsoleMode::SeriesX },
            HomeProjectCard::SherexAmd => self.sherex_console,
            HomeProjectCard::ProjectKovak => self.kovak_console,
            HomeProjectCard::Shadder => self.shadder_console,
            _ => EngineConsoleMode::default(),
        }
    }
    fn set_engine_console(&mut self, project: HomeProjectCard, console: EngineConsoleMode) {
        match project {
            HomeProjectCard::MiniXs => self.minixs_preset.console = console,
            HomeProjectCard::Vodka => self.vodka_preset.console = console,
            HomeProjectCard::Jaxe => self.jaxe_preset.console = if console == EngineConsoleMode::SeriesS { JaxeProfile::SeriesS } else { JaxeProfile::SeriesX },
            HomeProjectCard::SherexAmd => self.sherex_console = console,
            HomeProjectCard::ProjectKovak => self.kovak_console = console,
            HomeProjectCard::Shadder => self.shadder_console = console,
            _ => {}
        }
    }
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            install_root: default_install_root(),
            game_root_dir: None,
            setup_completed: false,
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
            show_port_cmd_windows: false,
            auto_sha256_validation: true,
            minimize_on_game_start: true,
            minimize_to_tray: false,
            edge_docking: edge_docking::Settings::default(),
            smart_game_mode: true,
            reduce_motion: false,
            smart_project_filter_enabled: true,
            multi_card_glow_hover_enabled: true,
            minixs_preset: EnginePreset::default(),
            vodka_preset: EnginePreset::default(),
            external_engine_installations: Vec::new(),
            active_engine_path: None,
            graphics_preset_index: 0,
            sherex_graphics_preset_index: 0,
            jaxe_preset: JaxePreset::default(),
            sherex_console: EngineConsoleMode::default(),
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
    html_url: Option<String>,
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
fn checksum_from_text(text: &str) -> Option<String> {
    text.split(|ch: char| !ch.is_ascii_hexdigit())
        .find_map(normalize_sha256)
}

/// Em manifestos com vários pacotes, só aceita a linha que identifica o asset que está sendo baixado.
fn checksum_for_asset(text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.to_ascii_lowercase();
    for line in text.lines() {
        // Aceita os formatos usuais: `HASH  arquivo`, `HASH *arquivo` e `SHA256 (arquivo) = HASH`.
        // A comparação do nome é por token completo para não confundir `game.zip` com `old-game.zip`.
        let references_asset = line.split_whitespace().any(|token| {
            token.trim_matches(|ch: char| matches!(ch, '*' | '(' | ')' | '"' | '\'' | ':'))
                .eq_ignore_ascii_case(&target)
        });
        if references_asset {
            if let Some(hash) = checksum_from_text(line) { return Some(hash); }
        }
    }
    // Um sidecar contendo somente um digest pode omitir o nome do arquivo.
    // Não aceitamos uma única linha com outro nome (por exemplo `old-runner.zip`) como fallback.
    let mut tokens = text.split_whitespace();
    let only_token = tokens.next()?;
    if tokens.next().is_none() { normalize_sha256(only_token) } else { None }
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Não foi possível abrir {} para SHA-256.", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 { break; }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Exige uma fonte oficial de hash: digest estruturado da API ou sidecar da mesma release.
/// A leitura e o cálculo ocorrem na thread de instalação, nunca na thread da UI egui.
fn verify_release_asset_sha256(
    asset: &GithubAsset,
    release_assets: &[GithubAsset],
    downloaded_file: &Path,
    download_dir: &Path,
    enabled: bool,
    tx: &Sender<WorkerEvent>,
) -> Result<Option<String>> {
    if !enabled {
        let _ = tx.send(WorkerEvent::Status(
            "Validação automática SHA-256 desativada nas Preferências. O pacote continuará sem verificação de hash.".to_string(),
        ));
        return Ok(None);
    }

    let mut expected = asset.digest.as_deref().and_then(normalize_sha256);

    if expected.is_none() {
        let asset_lower = asset.name.to_ascii_lowercase();
        let sidecar = release_assets.iter().find(|candidate| {
            let name = candidate.name.to_ascii_lowercase();
            name == format!("{}.sha256", asset_lower)
                || name == format!("{}.sha256sum", asset_lower)
                || name == format!("{}.sha256.txt", asset_lower)
                || name == format!("{}.sha256", asset_lower.trim_end_matches(".zip"))
                || matches!(name.as_str(), "sha256sums" | "sha256sums.txt" | "sha256sum.txt" | "checksums.txt" | "checksums.sha256")
        });
        if let Some(sidecar) = sidecar {
            let sidecar_path = download_dir.join(ops::safe_filename(&sidecar.name));
            let _ = tx.send(WorkerEvent::Status(format!("Obtendo checksum oficial {}...", sidecar.name)));
            download_asset(sidecar, &sidecar_path, tx)?;
            let checksum_text = fs::read_to_string(&sidecar_path)
                .with_context(|| format!("O checksum oficial {} não é um arquivo de texto legível.", sidecar.name))?;
            expected = checksum_for_asset(&checksum_text, &asset.name);
        }
    }

    let Some(expected) = expected else {
        let _ = tx.send(WorkerEvent::Status(format!(
            "AVISO: {} não publica um SHA-256 oficial verificável. A instalação continuará sem validação de hash e não receberá o selo SHA-256.",
            asset.name
        )));
        return Ok(None);
    };

    let _ = tx.send(WorkerEvent::Status(format!("Verificando SHA-256 de {}...", asset.name)));
    install_step(tx, InstallStage::Integrity, false);
    let actual = sha256_file(downloaded_file)?;
    if actual != expected {
        bail!("RA-INTEGRITY-FAILED\nFalha na verificação de integridade. O arquivo foi corrompido ou modificado. Instalação abortada.\nPacote: {}\nSHA-256 oficial: {}\nSHA-256 calculado: {}", asset.name, expected, actual);
    }
    let _ = tx.send(WorkerEvent::Status(format!("SHA-256 confirmado para {}.", asset.name)));
    Ok(Some(actual))
}

/// Valida um arquivo importado manualmente usando um sidecar local ou manifesto SHA-256 adjacente.
/// Se nenhum checksum válido for disponibilizado, avisa o usuário e permite continuar sem selo.
fn verify_local_asset_sha256(
    source: &Path,
    enabled: bool,
    tx: &Sender<WorkerEvent>,
) -> Result<Option<String>> {
    let asset_name = source.file_name().and_then(|name| name.to_str()).unwrap_or("pacote local");
    if !enabled {
        let _ = tx.send(WorkerEvent::Status(
            "Validação automática SHA-256 desativada nas Preferências. O pacote local continuará sem verificação de hash.".to_string(),
        ));
        return Ok(None);
    }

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

    let Some(sidecar_path) = candidates.into_iter().find(|candidate| candidate.is_file()) else {
        let _ = tx.send(WorkerEvent::Status(format!(
            "AVISO: nenhum checksum SHA-256 foi encontrado junto ao arquivo selecionado ({}). A instalação continuará sem validação de hash e não receberá o selo SHA-256.",
            asset_name
        )));
        return Ok(None);
    };

    let checksum_text = fs::read_to_string(&sidecar_path)
        .with_context(|| format!("Não foi possível ler o checksum local {}.", sidecar_path.display()))?;
    let Some(expected) = checksum_for_asset(&checksum_text, asset_name) else {
        let _ = tx.send(WorkerEvent::Status(format!(
            "AVISO: o checksum {} não contém um SHA-256 válido para {}. A instalação continuará sem validação de hash.",
            sidecar_path.file_name().unwrap_or_default().to_string_lossy(), asset_name
        )));
        return Ok(None);
    };

    let _ = tx.send(WorkerEvent::Status(format!("Verificando SHA-256 de {}...", asset_name)));
    install_step(tx, InstallStage::Integrity, false);
    let actual = sha256_file(source)?;
    if actual != expected {
        bail!("RA-INTEGRITY-FAILED\nO SHA-256 do arquivo local não corresponde ao checksum fornecido. A instalação foi abortada.\nPacote: {}\nSHA-256 esperado: {}\nSHA-256 calculado: {}", asset_name, expected, actual);
    }
    let _ = tx.send(WorkerEvent::Status(format!("SHA-256 confirmado para {}.", asset_name)));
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

    fn display_name(&self) -> String {
        let title = self.release.name.as_deref().unwrap_or(&self.release.tag_name);
        let date = self.release.published_at.as_deref().unwrap_or("data não informada");
        let date = date.get(0..10).unwrap_or(date);
        format!("{}  ·  {}  ·  {}", title, date, if self.release.prerelease { "Pré-lançamento" } else { "Release" })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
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
    Install,
    Hardware,
    About,
    Support,
}

impl PreferencesTab {
    const ALL: [Self; 8] = [
        Self::Language, Self::Appearance, Self::Notifications, Self::Behavior,
        Self::Install, Self::Hardware, Self::About, Self::Support,
    ];

    fn label(self, locale: UiLocale) -> &'static str {
        match self {
            Self::Language => i18n::tr(locale, "IDIOMA", "LANGUAGE", "IDIOMA"),
            Self::Appearance => i18n::tr(locale, "APARÊNCIA", "APPEARANCE", "APARIENCIA"),
            Self::Notifications => i18n::tr(locale, "NOTIFICAÇÕES", "NOTIFICATIONS", "NOTIFICACIONES"),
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
            Self::Install => Icon::Database,
            Self::Hardware => Icon::Hardware,
            Self::About => Icon::About,
            Self::Support => Icon::Coffee,
        }
    }
}

#[derive(Debug, Clone, Copy)]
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
    Runtime(String), PrepareVersion, ActivateVersion, Finalize,
}

impl InstallStage {
    fn raw_label(&self, locale: UiLocale) -> String {
        let key = match self {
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
    CatalogLoaded(std::result::Result<Vec<GithubRelease>, String>, std::result::Result<Vec<GithubRelease>, String>, std::result::Result<Vec<GithubRelease>, String>),
    Status(String),
    Progress(u64, u64),
    InstallStep(InstallStage, bool),
    InstallFinished(std::result::Result<Installation, String>),
    RollbackFinished(std::result::Result<rollback::Restored, String>),
    ExternalEngineInstallFinished(std::result::Result<ExternalEngineInstallation, String>),
    ExternalEngineLaunchFinished(HomeProjectCard, std::result::Result<(Child, PathBuf, String), String>),
    EngineReleasesLoaded(HomeProjectCard, std::result::Result<Vec<GithubRelease>, String>),
    UninstallFinished(std::result::Result<(String, String), String>),
    ExternalEngineUninstallFinished(std::result::Result<PathBuf, String>),
    ImportFinished(std::result::Result<String, String>),
    ExportFinished(std::result::Result<String, String>),
    CacheScanned(String, Vec<ops::CacheScan>),
    CacheCleared(std::result::Result<(u64, usize), String>),
    ConfigureFinished(std::result::Result<String, String>),
    DiskScanned(PathBuf, Option<(u64, u64)>, u64, u64),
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
    Release(ReleaseOption),
    EngineDownload(HomeProjectCard, GithubRelease),
    EngineLocal(HomeProjectCard, PathBuf),
}

#[derive(Clone)]
struct InstallLocationDialog {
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
enum PresetTarget {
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SherexPresetPayload {
    kind: String,
    graphics_preset_index: u8,
    settings: sherex_profile::SherexSettings,
}

#[derive(Clone)]
struct PendingPresetImport {
    target: PresetTarget,
    source: PathBuf,
    document: PresetDocument,
}

#[derive(Clone)]
struct PendingPortBundleImport {
    source: PathBuf,
    bundle: PortBundle,
    /// Instalações encontradas com identidade, GPU e release exatas. Um item sem `preset`
    /// pertence ao runtime do próprio port e não recebe escrita de preset pelo RunnerAuto.
    matched: Vec<(PortBundleEntry, PresetTarget)>,
    unmatched: Vec<PortBundleEntry>,
}

#[derive(Clone)]
enum RetryAction {
    CheckCatalog,
    Play(String, XboxMode),
    PlayEngine(HomeProjectCard),
    Install(ReleaseOption, bool),
    ClearCache(Vec<PathBuf>),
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
const BACKGROUND_BASE_RGB: [u8; 3] = [10, 15, 20];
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
// A cor é definida dinamicamente pelo tema: #0A0F14 no escuro e branco no claro.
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
        // Add the vertical fade breakpoints, plus small subdivisions so the source-over
        // weights also vary smoothly where the background has a gradient.
        let mut rows = vec![viewport.top(), viewport.bottom()];
        for y in [
            screen.top() + screen.height() * FADE_TOP_HEIGHT * FADE_PLATEAU,
            screen.top() + screen.height() * FADE_TOP_HEIGHT,
            screen.bottom() - screen.height() * FADE_BOTTOM_HEIGHT * FADE_PLATEAU,
            screen.bottom() - screen.height() * FADE_BOTTOM_HEIGHT,
        ] {
            if y > viewport.top() && y < viewport.bottom() { rows.push(y); }
        }
        let divisions = (viewport.height() / 18.0).ceil().max(1.0) as usize;
        for i in 1..divisions {
            rows.push(viewport.top() + viewport.height() * i as f32 / divisions as f32);
        }
        rows.sort_by(f32::total_cmp);
        rows.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        for row in rows.windows(2) {
            let strip = egui::Rect::from_min_max(egui::pos2(viewport.left(), row[0]), egui::pos2(viewport.right(), row[1]));
            let Some(base) = style::horizontal_edge_fade_mesh(strip, egui::Color32::WHITE, 1.0) else { continue; };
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
    storage_page: storage_page::State,
    app_update: app_update::State,
    setup_wizard: Option<setup_wizard::Wizard>,
    aurora_background: AuroraBackground,
    card_textures: HashMap<HomeProjectCard, egui::TextureHandle>,
    card_texture_order: VecDeque<HomeProjectCard>,
    config: UserConfig,
    pal: Palette,
    progress: Option<f32>,
    installing: bool,
    install_steps: Vec<(InstallStage, bool)>,
    gpu: GpuInfo,
    larp_amd_releases: Vec<GithubRelease>,
    larp_city_releases: Vec<GithubRelease>,
    larp_neo_releases: Vec<GithubRelease>,
    minixs_releases: Vec<GithubRelease>,
    vodka_releases: Vec<GithubRelease>,
    sherex_releases: Vec<GithubRelease>,
    jaxe_releases: Vec<GithubRelease>,
    kovak_releases: Vec<GithubRelease>,
    shadder_releases: Vec<GithubRelease>,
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
    uninstall_dialog: Option<String>,
    engine_uninstall_dialog: Option<PathBuf>,
    preserve_save_on_uninstall: bool,
    import_dialog: Option<(String, PathBuf)>,
    preset_import_dialog: Option<PendingPresetImport>,
    port_bundle_import_dialog: Option<PendingPortBundleImport>,
    /// Chaves estáveis dos cartões selecionados na Biblioteca Local (não são persistidas).
    selected_port_keys: HashSet<String>,
    play_dialog: Option<PlayDialog>,
    cache_dialog: Option<CacheDialog>,
    install_location_dialog: Option<InstallLocationDialog>,
    rollback_dialog: Option<rollback::Dialog>,
    rollback_in_progress: bool,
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
    disk: Option<(u64, u64)>,
    disk_root: Option<PathBuf>,
    disk_checked: Instant,
    disk_dirty: bool,
    disk_usage_bytes: u64,
    disk_cache_usage_bytes: u64,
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
    tray_actions_tx: Sender<TrayAction>,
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
    viewport_width: f32,
    content_width: f32,
    columns: u8,
    column_width: f32,
    gap: f32,
}

/// Decisão de layout da tela inicial, lida pelos componentes das colunas.
#[derive(Clone, Copy, Default)]
struct HomeLayout {
    gap: f32,
    col_pad: f32,
    columns: u8,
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

    /// Erro vira uma linha curta: código `RA-*` + a primeira frase explicativa.
    fn notify_error(&mut self, message: &str) {
        let code = message.lines().next().unwrap_or("").trim();
        let detail = message.lines().nth(1).unwrap_or(code).trim();
        self.notifications.push(NotificationKind::Error, format!("{code} · {detail}"));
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
        prune_legacy_empty_project_folders(&config.install_root);
        let root_layout_error = ensure_runnerauto_layout(&config.install_root).err().map(|error| {
            format!("RA-FOLDER-001\nNão foi possível criar a estrutura de pastas do RunnerAuto.\n{error:#}")
        }).or_else(|| migrate_legacy_port_layout(&config.install_root, &mut config.installations, &mut config.external_engine_installations, detected_gpu.vendor).err().map(|error| {
            format!("RA-FOLDER-002\nNão foi possível centralizar as instalações antigas dentro de ports. Nenhum arquivo foi apagado intencionalmente.\n{error:#}")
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
        for discovered in ops::discover_external_engine_installations(&config.install_root) {
            if !config.external_engine_installations.iter().any(|item| item.path == discovered.path) {
                config.external_engine_installations.push(discovered);
            }
        }
        // Um único cartão por motor e GPU: registros antigos de reinstalações ficam deduplicados.
        dedupe_external_engine_installations(&mut config.external_engine_installations, config.active_engine_path.as_deref());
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
            aurora_background,
            card_textures,
            card_texture_order: VecDeque::new(),
            config,
            pal,
            progress: None,
            installing: false,
            install_steps: Vec::new(),
            gpu: detected_gpu,
            larp_amd_releases: Vec::new(),
            larp_city_releases: Vec::new(),
            larp_neo_releases: Vec::new(),
            minixs_releases: Vec::new(),
            vodka_releases: Vec::new(),
            sherex_releases: Vec::new(),
            jaxe_releases: Vec::new(),
            kovak_releases: Vec::new(),
            shadder_releases: Vec::new(),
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
            uninstall_dialog: None,
            engine_uninstall_dialog: None,
            preserve_save_on_uninstall: true,
            import_dialog: None,
            preset_import_dialog: None,
            port_bundle_import_dialog: None,
            selected_port_keys: HashSet::new(),
            play_dialog: None,
            cache_dialog: None,
            install_location_dialog: None,
            rollback_dialog: None,
            rollback_in_progress: false,
            reset_settings_dialog: false,
            settings_editor: None,
            external_settings_record: None,
            external_settings_return_screen: Screen::Installed,
            external_settings_tab: 0,
            vodka_settings_filter: String::new(),
            has_saves: HashMap::new(),
            saves_checked: Instant::now(),
            disk: None,
            disk_root: None,
            disk_checked: Instant::now(),
            disk_dirty: false,
            disk_usage_bytes: 0,
            disk_cache_usage_bytes: 0,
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
            tray_actions_tx,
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
        #[cfg(target_os = "windows")]
        if app.config.minimize_to_tray {
            app.start_tray(egui_ctx.clone());
        }
        app.refresh_saves();
        app.refresh_catalog();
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
            for project in [ProjectKind::LarpAmd, ProjectKind::LarpCity, ProjectKind::LarpNeo] {
                let tx = result_tx.clone();
                thread::spawn(move || {
                    let result = fetch_releases(project).map_err(|error| format!("{:#}", error));
                    let _ = tx.send((project, result));
                });
            }
            drop(result_tx);
            let mut amd = Err("Consulta de Larp AMD não finalizada.".to_string());
            let mut city = Err("Consulta de LarpCity não finalizada.".to_string());
            let mut neo = Err("Consulta de LarpCity Neo não finalizada.".to_string());
            for (project, result) in result_rx.iter() {
                match project {
                    ProjectKind::LarpAmd => amd = result,
                    ProjectKind::LarpCity => city = result,
                    ProjectKind::LarpNeo => neo = result,
                }
            }
            let _ = tx_catalog.send(WorkerEvent::CatalogLoaded(amd, city, neo));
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
            ProjectKind::LarpCity => &self.larp_city_releases,
            ProjectKind::LarpNeo => &self.larp_neo_releases,
        };
        // O catálogo sempre lista apenas builds da GPU detectada. O campo de configuração
        // antigo é mantido somente para compatibilidade com settings.json anteriores.
        available_release_options(self.selected_project, raw, self.config.platform, self.gpu.vendor)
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
            ProjectKind::LarpCity => &self.larp_city_releases,
            ProjectKind::LarpNeo => &self.larp_neo_releases,
        };
        // A checagem de atualização nunca desativa a compatibilidade de GPU.
        // O parâmetro `false` permitia que um Windows NVIDIA fosse escolhido para AMD.
        available_release_options(install.project, raw, install.platform, install.gpu).into_iter().next()
    }

    fn start_install(&mut self, option: ReleaseOption, update_existing: bool) {
        if self.working { return; }
        if !asset_is_compatible(option.project, &option.release, &option.asset, self.config.platform, self.gpu.vendor) {
            self.error_dialog = Some("RA-INSTALL-GPU-001\nEste pacote não é compatível com a GPU/plataforma detectada. A instalação foi bloqueada.".to_string());
            return;
        }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some("RA-INSTALL-001\nFeche o jogo pelo botão STOP antes de instalar ou atualizar uma distribuição.".to_string());
            return;
        }
        if option.asset.name.to_ascii_lowercase().contains("update") && !update_existing {
            self.error_dialog = Some("RA-INSTALL-002\nEsta release oferece somente um pacote UPDATE. Instale primeiro uma versão FULL.".to_string());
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
            self.error_dialog = Some("RA-DISK-001\nNão foi possível localizar um disco disponível. Verifique a unidade e as permissões do destino em Preferências.".to_string());
            return;
        }
        drives.sort_by_key(|d| (d.writable && d.free >= required_bytes, d.writable, d.media == "SSD", d.free));
        drives.reverse();
        let selected_root = drives.iter().find(|d| d.writable && d.free >= required_bytes)
            .or_else(|| drives.first()).map(|d| d.install_root.clone()).unwrap_or(preferred);
        self.install_location_dialog = Some(InstallLocationDialog {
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
                        "RA-INSTALL-003\nAtualizações preservam o destino original da instalação. Para mover o projeto, use a reinstalação guiada.".to_string(),
                    );
                    return;
                }
            }
        }

        }
        // A confirmação consome o diálogo e inicia o worker no mesmo frame do clique.
        // A validação de disco também roda no worker, para a interface responder imediatamente.
        self.install_location_dialog = None;
        match dialog.request {
            InstallRequest::Release(option) => self.begin_install(option, dialog.update_existing, root),
            InstallRequest::EngineDownload(project, release) => self.begin_engine_download(project, release, root),
            InstallRequest::EngineLocal(project, source) => self.begin_engine_local(project, source, root),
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
        self.status = install_stage_status(self.locale, &InstallStage::Destination);
        let auto_sha256 = self.config.auto_sha256_validation;
        port_manager::InstallJob::Native { option, root, platform, gpu, auto_sha256, previous }.spawn(self.tx.clone());
    }

    fn start_external_engine_install(&mut self) {
        let project = self.selected_home_project;
        if !project.is_external_engine() || self.working { return; }
        if self.config.platform != TargetOs::Windows {
            self.error_dialog = Some("RA-ENGINE-PLATFORM-001\nMiniXS, VODKA, Sherex AMD, JAXE, Project-Kovak e SHADDER são integrados nesta versão somente no Windows x64.".to_string());
            return;
        }
        if !self.external_engine_supported(project) {
            self.error_dialog = Some(match project {
                HomeProjectCard::Vodka => "RA-ENGINE-GPU-001\nVODKA requer NVIDIA ou AMD Radeon RDNA 2+ e CPU x64 com AVX2. Em AMD, somente releases estáveis v0.7.0 ou posteriores são disponibilizadas.".to_string(),
                HomeProjectCard::SherexAmd => "RA-ENGINE-GPU-001\nSherex AMD requer Windows x64 com GPU AMD Radeon.".to_string(),
                HomeProjectCard::Jaxe => "RA-ENGINE-GPU-001\nJAXE é destinado a GPUs AMD Radeon RX 6000 ou mais recentes. A instalação foi bloqueada para GPU NVIDIA/Intel.".to_string(),
                _ => "RA-ENGINE-GPU-001\nMiniXS requer GPU AMD ou NVIDIA compatível.".to_string(),
            });
            return;
        }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some("RA-ENGINE-RUNNING-001\nFeche o jogo antes de instalar ou substituir um motor.".to_string());
            return;
        }

        let source = match project {
            HomeProjectCard::MiniXs => rfd::FileDialog::new()
                .set_title(self.tr("Selecione o executável MiniXS.exe baixado das releases oficiais", "Select the MiniXS.exe executable downloaded from official releases", "Seleccione el ejecutable MiniXS.exe descargado de las releases oficiales"))
                .add_filter(self.tr("MiniXS CLI", "MiniXS CLI", "MiniXS CLI"), &["exe"])
                .pick_file(),
            HomeProjectCard::Vodka => rfd::FileDialog::new()
                .set_title(self.tr("Selecione vodka-win64.zip baixado das releases oficiais", "Select vodka-win64.zip downloaded from official releases", "Seleccione vodka-win64.zip descargado de las releases oficiales"))
                .add_filter(self.tr("Pacote VODKA", "VODKA package", "Paquete VODKA"), &["zip"])
                .pick_file(),
            HomeProjectCard::SherexAmd => rfd::FileDialog::new()
                .set_title(self.tr("Selecione Sherex-AMD-<versão>-win64.zip das releases oficiais", "Select Sherex-AMD-<version>-win64.zip from official releases", "Seleccione Sherex-AMD-<versión>-win64.zip de las releases oficiales"))
                .add_filter(self.tr("Pacote Sherex AMD", "Sherex AMD package", "Paquete Sherex AMD"), &["zip"])
                .pick_file(),
            HomeProjectCard::Jaxe | HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => rfd::FileDialog::new()
                .set_title(self.tr("Selecione o ZIP oficial do runtime", "Select the official runtime ZIP", "Seleccione el ZIP oficial del runtime"))
                .add_filter(self.tr("Runtime ZIP", "Runtime ZIP", "ZIP del runtime"), &["zip"])
                .pick_file(),
            _ => None,
        };
        let Some(source) = source else { return; };
        let size = match fs::metadata(&source) { Ok(m) => m.len(), Err(e) => { self.error_dialog = Some(e.to_string()); return; } };
        self.choose_engine_destination(InstallRequest::EngineLocal(project, source), project, "Pacote local".into(), size);
    }

    fn choose_engine_destination(&mut self, request: InstallRequest, project: HomeProjectCard, version: String, package_size: u64) {
        let required_bytes = package_size.saturating_mul(2);
        let preferred = self.config.install_root.clone();
        let mut drives = ops::available_drives(&preferred);
        drives.sort_by_key(|d| (d.writable && d.free >= required_bytes, d.writable, d.media == "SSD", d.free));
        drives.reverse();
        let Some(selected_root) = drives.first().map(|d| d.install_root.clone()) else { self.error_dialog = Some("RA-DISK-001: Nenhum destino disponível.".into()); return; };
        self.retry_action = None;
        self.install_location_dialog = Some(InstallLocationDialog { request, title: project.label().to_string(), version, package_size, update_existing: false, drives, selected_root, required_bytes, custom_error: String::new() });
    }

    fn begin_engine_local(&mut self, project: HomeProjectCard, source: PathBuf, root: PathBuf) {
        self.working = true;
        self.installing = true;
        self.install_steps.clear();
        self.install_steps.push((InstallStage::Destination, false));
        self.progress = None;
        self.status = install_stage_status(self.locale, &InstallStage::Destination);
        let gpu = self.gpu.vendor;
        let auto_sha256 = self.config.auto_sha256_validation;
        let previous = self.external_engine_installation(project);
        port_manager::InstallJob::Local { project, source, root, gpu, auto_sha256, previous }.spawn(self.tx.clone());
    }

    /// Instala a release oficial JAXE automaticamente; nunca abre seletor de arquivo local.
    fn start_jaxe_installation(&mut self) {
        if self.working { return; }
        if self.config.platform != TargetOs::Windows {
            self.error_dialog = Some("RA-JAXE-PLATFORM-001\nJAXE está disponível pelo RunnerAuto somente no Windows x64.".to_string());
            return;
        }
        if !self.external_engine_supported(HomeProjectCard::Jaxe) {
            self.error_dialog = Some("RA-JAXE-GPU-001\nJAXE é exclusivo para GPUs AMD Radeon RX 6000 ou mais recentes. O RunnerAuto bloqueou a instalação para evitar usar o pacote em uma GPU incompatível.".to_string());
            return;
        }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some("RA-JAXE-RUNNING-001\nFeche o jogo antes de instalar ou atualizar o JAXE.".to_string());
            return;
        }
        let Some(release) = self.selected_engine_release(HomeProjectCard::Jaxe) else {
            self.error_dialog = Some("RA-JAXE-RELEASE-001\nNenhuma release instalável do JAXE foi encontrada. Atualize as versões e tente novamente.".to_string());
            return;
        };
        self.start_engine_download(HomeProjectCard::Jaxe, release);
    }

    /// Catálogo do motor; a elegibilidade de instalação é avaliada separadamente.
    fn engine_releases(&self, project: HomeProjectCard) -> &[GithubRelease] {
        let list = match project {
            HomeProjectCard::MiniXs => &self.minixs_releases,
            HomeProjectCard::Vodka => &self.vodka_releases,
            HomeProjectCard::SherexAmd => &self.sherex_releases,
            HomeProjectCard::Jaxe => &self.jaxe_releases,
            HomeProjectCard::ProjectKovak => &self.kovak_releases,
            HomeProjectCard::Shadder => &self.shadder_releases,
            _ => return &[],
        };
        list.as_slice()
    }

    /// Release escolhida na lista; sem escolha, a estável mais recente (ou a mais nova).
    fn selected_engine_release(&self, project: HomeProjectCard) -> Option<GithubRelease> {
        let list = self.engine_releases(project);
        list.iter().find(|r| self.selected_engine_tags.get(&project) == Some(&r.tag_name))
            .or_else(|| list.iter().find(|r| !r.prerelease && engine_release_installable(project, self.gpu.vendor, r)))
            .or_else(|| list.iter().find(|r| engine_release_installable(project, self.gpu.vendor, r)))
            .or_else(|| list.first())
            .cloned()
    }

    fn start_engine_download(&mut self, project: HomeProjectCard, release: GithubRelease) {
        if self.working || !self.external_engine_supported(project) { return; }
        if !engine_release_installable(project, self.gpu.vendor, &release) { return; }
        if self.game_process.is_some() || self.external_game_pid.is_some() {
            self.error_dialog = Some("RA-ENGINE-RUNNING-001\nFeche o jogo antes de instalar ou substituir um motor.".to_string());
            return;
        }
        let Some(size) = engine_asset(project, &release).map(|a| a.size) else { self.error_dialog = Some("Release sem pacote instalável.".into()); return; };
        let version = release.tag_name.clone();
        self.choose_engine_destination(InstallRequest::EngineDownload(project, release), project, version, size);
    }

    fn begin_engine_download(&mut self, project: HomeProjectCard, release: GithubRelease, root: PathBuf) {
        self.working = true;
        self.installing = true;
        self.install_steps.clear();
        self.install_steps.push((InstallStage::Destination, false));
        self.progress = None;
        self.status = install_stage_status(self.locale, &InstallStage::Destination);
        let gpu = self.gpu.vendor;
        let previous = self.external_engine_installation(project);
        let auto_sha256 = self.config.auto_sha256_validation;
        port_manager::InstallJob::External { project, release, root, gpu, auto_sha256, previous }.spawn(self.tx.clone());
    }

    fn start_uninstall(&mut self, index: usize) {
        if self.working || index >= self.config.installations.len() {
            return;
        }
        let record = self.config.installations[index].clone();
        let keep = self.preserve_save_on_uninstall;
        self.working = true;
        self.status = "Removendo instalação...".to_string();
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Uninstall")), ("project", &record.project.label())]));
        self.uninstall_dialog = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = uninstall_installation(&record, keep).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::UninstallFinished(result));
        });
    }

    fn start_external_engine_uninstall(&mut self, record: ExternalEngineInstallation) {
        if self.working { return; }
        let root = self.config.install_root.clone();
        self.working = true;
        self.status = if record.linked {
            format!("Desvinculando {} do RunnerAuto...", record.project.label())
        } else {
            format!("Removendo {}...", record.project.label())
        };
        self.notifications.push(NotificationKind::Info, if record.linked {
            i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Unlink")), ("project", &record.project.label())])
        } else {
            i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Remove")), ("project", &record.project.label())])
        });
        self.engine_uninstall_dialog = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = uninstall_external_engine_installation(&record, &root)
                .map_err(|error| format!("{:#}", error));
            let _ = tx.send(WorkerEvent::ExternalEngineUninstallFinished(result));
        });
    }

    fn start_import_save(&mut self, index: usize, source: PathBuf) {
        if self.working || index >= self.config.installations.len() {
            return;
        }
        let record = self.config.installations[index].clone();
        self.working = true;
        self.status = "Importando dados do save...".to_string();
        self.import_dialog = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ops::import_save(&record, &source).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::ImportFinished(result));
        });
    }

    fn start_import_engine_save(&mut self, record: ExternalEngineInstallation, source: PathBuf) {
        if self.working || !project_registry::get(record.project).is_some_and(|integration| integration.supports_save_management) { return; }
        let install = external_engine_as_installation(&record, &self.config.install_root);
        self.working = true;
        self.status = format!("Importando save do {}...", record.project.label());
        self.import_dialog = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ops::import_save(&install, &source).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::ImportFinished(result));
        });
    }

    fn set_global_game_root(&mut self, game_dir: PathBuf) {
        if !game_dir.join("game_scarlett_master.exe").is_file() {
            self.error_dialog = Some("RA-GAME-003\nA pasta selecionada não contém game_scarlett_master.exe. Selecione a pasta raiz correta do jogo.".to_string());
            return;
        }
        self.config.game_root_dir = Some(game_dir.clone());
        for record in &mut self.config.installations {
            record.game_dir = Some(game_dir.clone());
            let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
        }
        for record in &mut self.config.external_engine_installations {
            let Some(integration) = project_registry::get(record.project) else { continue; };
            match integration.game_path_mode {
                project_registry::GamePathMode::Directory => {
                    record.game_dir = Some(game_dir.clone());
                    let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
                }
                project_registry::GamePathMode::Executable => {
                    record.game_dir = Some(game_dir.clone());
                    record.game_executable = Some(game_dir.join("game_scarlett_master.exe"));
                }
                project_registry::GamePathMode::NativeLauncher => continue,
            }
            if let Ok(data) = serde_json::to_vec_pretty(record) { let _ = fs::write(record.path.join("runnerauto-engine.json"), data); }
        }
        save_config(&self.config);
        self.highlight_game_folder = false;
        self.status = i18n::ui_message(self.locale, "Game root folder applied to all installed ports: {path}", &[("path", &game_dir.display().to_string())]);
        self.notifications.push(NotificationKind::Success, self.status.clone());
    }

    fn start_configure(&mut self, index: usize, game_dir: PathBuf) {
        if self.working || index >= self.config.installations.len() {
            return;
        }
        let mut record = self.config.installations[index].clone();
        record.game_dir = Some(game_dir.clone());
        self.config.installations[index].game_dir = Some(game_dir.clone());
        self.config.active_id = Some(record.id.clone());
        save_config(&self.config);
        self.working = true;
        self.status = "Aplicando o caminho do jogo sem abrir o console...".to_string();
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
    fn local_card_action(&self, record: &Installation, index: usize) -> (&'static str, bool) {
        let idle = !self.working && !self.game_workload_active();
        let is_active = self.is_local_card_active(index);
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

    fn start_export_save(&mut self, index: usize, destination: PathBuf) {
        if self.working || index >= self.config.installations.len() {
            return;
        }
        let record = self.config.installations[index].clone();
        self.working = true;
        self.status = "Exportando save...".to_string();
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Export save")), ("project", &record.project.label())]));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ops::export_save(&record, &destination).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::ExportFinished(result));
        });
    }

    fn start_export_engine_save(&mut self, record: ExternalEngineInstallation, destination: PathBuf) {
        if self.working || !project_registry::get(record.project).is_some_and(|integration| integration.supports_save_management) { return; }
        let install = external_engine_as_installation(&record, &self.config.install_root);
        self.working = true;
        self.status = format!("Exportando save do {}...", record.project.label());
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Export save")), ("project", &record.project.label())]));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ops::export_save(&install, &destination).map_err(|e| format!("{:#}", e));
            let _ = tx.send(WorkerEvent::ExportFinished(result));
        });
    }

    fn open_cache_dialog(&mut self, id: &str) {
        let Some(index) = self.index_of(id) else { return };
        let record = self.config.installations[index].clone();
        self.cache_dialog = Some(CacheDialog { id: id.to_string(), title: format!("{} / {}", record.project.label(), record.id), scan: None, selected: Vec::new() });
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Opened: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Manage cache")), ("project", &record.project.label())]));
        let tx = self.tx.clone();
        let id = id.to_string();
        thread::spawn(move || {
            let scan = ops::scan_cache(&record);
            let _ = tx.send(WorkerEvent::CacheScanned(id, scan));
        });
    }

    fn open_engine_cache_dialog(&mut self, record: &ExternalEngineInstallation) {
        if !project_registry::get(record.project).is_some_and(|integration| integration.supports_cache_management) { return; }
        let install = external_engine_as_installation(record, &self.config.install_root);
        let id = external_engine_key(record);
        self.cache_dialog = Some(CacheDialog {
            id: id.clone(),
            title: format!("{} / {}", record.project.label(), external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown).label()),
            scan: None,
            selected: Vec::new(),
        });
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Opened: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Manage cache")), ("project", &record.project.label())]));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let scan = ops::scan_cache(&install);
            let _ = tx.send(WorkerEvent::CacheScanned(id, scan));
        });
    }

    fn configure_external_engine_game_dir(&mut self, path: &Path, game_dir: PathBuf) {
        if !game_dir.join("game_scarlett_master.exe").is_file() {
            self.error_dialog = Some("RA-ENGINE-GAME-001\nA pasta selecionada não contém game_scarlett_master.exe. Selecione a pasta correta do jogo.".to_string());
            return;
        }
        let Some(record) = self.config.external_engine_installations.iter_mut().find(|item| {
            item.path == path && project_registry::get(item.project)
                .is_some_and(|integration| integration.game_path_mode == project_registry::GamePathMode::Directory)
        }) else { return; };
        record.game_dir = Some(game_dir.clone());
        let manifest = record.path.join("runnerauto-engine.json");
        if let Ok(serialized) = serde_json::to_vec_pretty(record) {
            if let Err(error) = fs::write(&manifest, serialized) {
                self.error_dialog = Some(format!("RA-MINIXS-GAME-002\nNão foi possível salvar a pasta do jogo no manifesto.\n{}", error));
                return;
            }
        }
        let project = record.project;
        let active_path = record.path.clone();
        self.config.active_engine_path = Some(active_path);
        save_config(&self.config);
        self.selected_home_project = project;
        self.refresh_saves();
        self.status = i18n::ui_message(self.locale, "Game folder configured for {project}: {path}", &[("project", project.label()), ("path", &game_dir.display().to_string())]);
        self.notifications.push(NotificationKind::Success, self.status.clone());
    }

    fn configure_external_engine_game_file(&mut self, path: &Path, game_executable: PathBuf) {
        if !game_executable.is_file()
            || game_executable.extension().and_then(|ext| ext.to_str()).map(|ext| !ext.eq_ignore_ascii_case("exe")).unwrap_or(true)
        {
            self.error_dialog = Some("RA-ENGINE-GAME-001\nSelecione um executável .exe válido do jogo.".to_string());
            return;
        }
        let Some(record) = self.config.external_engine_installations.iter_mut()
            .find(|item| item.path == path && matches!(item.project, HomeProjectCard::Jaxe)) else { return; };
        record.game_dir = game_executable.parent().map(Path::to_path_buf);
        record.game_executable = Some(game_executable.clone());
        let project = record.project;
        let active_path = record.path.clone();
        self.config.active_engine_path = Some(active_path);
        save_config(&self.config);
        self.selected_home_project = project;
        self.status = i18n::ui_message(self.locale, "Game executable configured for {project}: {path}", &[("project", project.label()), ("path", &game_executable.display().to_string())]);
        self.notifications.push(NotificationKind::Success, self.status.clone());
    }

    fn start_clear_cache(&mut self, paths: Vec<PathBuf>) {
        if self.working || paths.is_empty() {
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
            .unwrap_or_else(|| "Port não identificado".to_string());
        let pipeline_incomplete = self.pipeline_installation_id.is_some() && !self.pipeline_completion_notified;
        let pipeline_context = if pipeline_incomplete {
            "\n\nO RunnerAuto não conseguiu confirmar a conclusão da compilação inicial de shaders/pipelines antes do encerramento. Isso não prova que essa etapa causou a falha, mas pode ser uma pista útil para o diagnóstico."
        } else { "" };
        let code = formatted_exit_code(effective_exit_code);
        self.finish_game_session_after_failure();
        self.retry_action = retry;
        self.status = "O jogo foi encerrado após uma falha. Você pode tentar iniciar novamente.".to_string();
        self.notifications.push(NotificationKind::Warning, i18n::ui_text(self.locale, "The game closed unexpectedly. Details and retry are available."));
        let log_tail = if logs.trim().is_empty() { "Nenhum detalhe adicional foi gravado nos logs desta sessão.".to_string() } else { logs };
        self.error_dialog = Some(format!(
            "RA-GAME-006\nO jogo foi encerrado inesperadamente durante a sessão de {}. Fique tranquilo: isso não significa, por si só, que a instalação ou os arquivos estejam danificados. Em algumas primeiras inicializações, shaders e pipelines ainda estão sendo preparados. Feche aplicativos pesados em segundo plano e tente iniciar novamente; os caches já gravados poderão ser reaproveitados pelo próprio port.\n\nMotivo identificado: {}{}\nCódigo de saída: {}\nTempo até o encerramento: {} s\n\nOs detalhes técnicos foram preservados para ajudar a identificar a causa caso aconteça novamente:\n{}",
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

    fn card_session_state(&self, key: &str) -> &'static str {
        if self.active_game_session_key.as_deref() == Some(key) {
            if self.external_game_pid.is_some() { "EM USO" }
            else if self.game_process.is_some() || self.stopping_game
                || self.game_launch_watch_until.map(|d| Instant::now() < d).unwrap_or(false) {
                "EXECUTANDO"
            } else { "JOGAR" }
        } else if self.config.active_id.as_deref() == Some(key)
            || self.config.external_engine_installations.iter().find(|r| external_engine_key(r) == key)
                .is_some_and(|r| self.config.active_engine_path.as_ref() == Some(&r.path)) {
            "JOGAR"
        } else {
            "USAR"
        }
    }

    /// Resolve the same project in the header, profile selector and PLAY action.
    fn selected_external_launch_project(&self) -> Option<HomeProjectCard> {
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
                HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd => record.game_dir.as_ref().is_some_and(|dir| dir.join("game_scarlett_master.exe").is_file()),
                _ => false,
            }
        });
        let first = ready.next()?.project;
        ready.next().is_none().then_some(first)
    }

    /// Botão PLAY GAME: abre a escolha do modo (Series S ou X). Se só existe um launcher para os
    /// dois modos (Linux), inicia direto.
    fn request_play(&mut self) {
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
            self.status = "Jogo detectado em execução. Use STOP para encerrar.".into();
            return;
        }
        let launch_index = if self.screen == Screen::Home {
            self.installed_record_for_selection().and_then(|record| self.index_of(&record.id))
        } else { self.active_installation_index() };
        let Some(index) = launch_index else {
            self.status = self.tr("Nenhum projeto instalado para iniciar.", "No installed project to launch.", "No hay ningún proyecto instalado para iniciar.").to_string();
            self.error_dialog = Some("RA-GAME-000\nNenhum projeto foi instalado. Abra o Catálogo e instale um pacote antes de iniciar.".to_string());
            return;
        };
        let mut record = self.config.installations[index].clone();
        if record.game_dir.is_none() { record.game_dir = self.config.game_root_dir.clone(); }
        let Some(game_dir) = record.game_dir.as_ref() else {
            self.status = self.tr("Configure a pasta do jogo antes de iniciar.", "Set the game folder before launching.", "Configure la carpeta del juego antes de iniciar.").to_string();
            self.error_dialog = Some("RA-GAME-001\nDefina a pasta raiz do jogo no início da Biblioteca Local ou use Pasta do Game no port. A indicação visual foi ativada.".to_string());
            self.highlight_game_folder = true;
            self.screen = Screen::Installed;
            return;
        };
        if !game_dir.join("game_scarlett_master.exe").is_file() {
            self.status = self.tr("O executável do jogo não foi encontrado na pasta configurada.", "The game executable was not found in the selected folder.", "No se encontró el ejecutable del juego en la carpeta configurada.").to_string();
            self.error_dialog = Some("RA-GAME-002\nA Pasta do Game configurada não contém game_scarlett_master.exe. Selecione novamente a pasta correta; o botão foi destacado.".to_string());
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
                "RA-GAME-006\nOs arquivos de inicialização não foram encontrados. Reinstale ou repare o pacote selecionado.\nLocal verificado: {}",
                record.path.display()
            ));
            return;
        }
        if launchers.iter().any(|(mode, path)| *mode == selected_mode && path.is_some()) {
            self.start_game_mode(&record.id, selected_mode);
        } else if let Some((mode, _)) = launchers.iter().find(|(_, path)| path.is_some()) {
            self.status = format!("O launcher do perfil {} não existe neste pacote; iniciando com {}.", selected_mode.label(), mode.label());
            self.start_game_mode(&record.id, *mode);
        }
    }

    fn request_minixs_play(&mut self) { self.request_external_adapter_play(HomeProjectCard::MiniXs); }
    fn request_sherex_play(&mut self) { self.request_external_adapter_play(HomeProjectCard::SherexAmd); }
    fn request_jaxe_play(&mut self) { self.request_external_adapter_play(HomeProjectCard::Jaxe); }
    fn request_native_project_play(&mut self, project: HomeProjectCard) { self.request_external_adapter_play(project); }

    /// Inicializa qualquer motor externo por seu adaptador independente. Nenhum launcher gráfico
    /// de terceiros é aberto: cada adaptador fornece apenas o executável de runtime e os argumentos.
    fn request_external_adapter_play(&mut self, project: HomeProjectCard) {
        if self.working || self.game_launch_pending || self.game_workload_active() {
            self.status = "O jogo ou outra operação está em andamento. Aguarde antes de iniciar outro port.".to_string();
            return;
        }
        let Some(mut record) = self.external_engine_installation(project) else {
            self.status = format!("{} não está instalado para a GPU detectada.", project.label());
            self.error_dialog = Some(format!("RA-PORT-PLAY-001\nInstale ou vincule uma versão compatível de {} pelo RunnerAuto.", project.label()));
            self.screen = Screen::Installed;
            return;
        };
        let Some(integration) = project_registry::get(project) else {
            self.status = "Não existe registro de integração para este projeto.".to_string();
            return;
        };
        let gpu = external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown);
        if !self.external_engine_supported(project) || gpu != self.gpu.vendor {
            self.status = format!("{} não declara suporte à GPU {}.", project.label(), gpu.label());
            self.error_dialog = Some(format!("RA-PORT-GPU-001\nA combinação {} / {} não está habilitada no registro de compatibilidade.", project.label(), gpu.label()));
            return;
        }

        // Resolve the saved selection first; ask directly when it is missing or stale.
        let game_executable = match integration.game_path_mode {
            project_registry::GamePathMode::Directory => {
                let folder = match resolve_engine_game_dir(&record, self.config.game_root_dir.as_deref()) {
                    Some(folder) => folder,
                    None => {
                        let previous = record.game_dir.as_deref().or(self.config.game_root_dir.as_deref());
                        let Some(folder) = pick_game_folder_dialog("Selecione a pasta que contém game_scarlett_master.exe", previous) else {
                            self.status = "Seleção cancelada; jogo não iniciado.".into();
                            return;
                        };
                        if !folder.join("game_scarlett_master.exe").is_file() {
                            self.error_dialog = Some("RA-PORT-GAME-001\nA pasta selecionada não contém game_scarlett_master.exe.".into());
                            return;
                        }
                        folder
                    }
                };
                record.game_dir = Some(folder.clone());
                folder.join("game_scarlett_master.exe")
            }
            project_registry::GamePathMode::Executable => {
                let valid = record.game_executable.clone().filter(|p| p.is_file());
                let fallback = resolve_engine_game_dir(&record, self.config.game_root_dir.as_deref()).map(|p| p.join("game_scarlett_master.exe"));
                let executable = match valid.or(fallback) {
                    Some(file) => file,
                    None => {
                        let Some(file) = rfd::FileDialog::new().set_title(self.tr("Selecione o executável do jogo", "Select the game executable", "Seleccione el ejecutable del juego")).add_filter(self.tr("Executável", "Executable", "Ejecutable"), &["exe"]).pick_file() else {
                            self.status = "Seleção cancelada; jogo não iniciado.".into();
                            return;
                        };
                        if !file.is_file() || !file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                            self.error_dialog = Some("RA-PORT-GAME-002\nSelecione um executável .exe válido.".into());
                            return;
                        }
                        file
                    }
                };
                record.game_dir = executable.parent().map(Path::to_path_buf);
                record.game_executable = Some(executable.clone());
                executable
            }
            project_registry::GamePathMode::NativeLauncher => {
                self.error_dialog = Some("RA-PORT-GAME-003\nEste adaptador não suporta inicialização direta.".into());
                return;
            }
        };
        if let Some(stored) = self.config.external_engine_installations.iter_mut().find(|item| item.path == record.path) {
            stored.game_dir = record.game_dir.clone();
            stored.game_executable = record.game_executable.clone();
            if !stored.linked {
                if let Ok(bytes) = serde_json::to_vec_pretty(stored) {
                    if let Err(error) = integrations::atomic_write(&stored.path.join("runnerauto-engine.json"), &bytes) {
                        self.error_dialog = Some(format!("Não foi possível salvar o caminho do jogo: {error:#}"));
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
        self.status = i18n::ui_message(self.locale, "Starting {project} directly without an external launcher.", &[("project", project.label())]);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let prepare = if project == HomeProjectCard::MiniXs { ensure_minixs_runtime(&record, &tx) } else { Ok(()) };
            let result = prepare
                .and_then(|_| integrations::launch(&record, &game_executable, &root, preset, gpu, show_console))
                .map_err(|error| format!("{:#}", error));
            let _ = tx.send(WorkerEvent::ExternalEngineLaunchFinished(project, result));
        });
        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Starting {project} directly without an external launcher.", &[("project", project.label())]));
    }

    fn start_game_mode(&mut self, id: &str, mode: XboxMode) {
        self.last_game_action_at = Some(Instant::now());
        if self.working || self.game_launch_pending || self.game_workload_active() {
            self.status = "O jogo está em execução ou encerrando. Aguarde ou use STOP para encerrar.".into();
            return;
        }
        let game_dirs = self.monitored_game_dirs();
        if let Some(pid) = ops::find_game_process(&game_dirs) {
            self.external_game_pid = Some(pid);
            self.adopt_active_session_key();
            self.status = "O jogo já está em execução. Use STOP para encerrar.".into();
            return;
        }
        self.retry_action = Some(RetryAction::Play(id.to_string(), mode));
        let Some(index) = self.index_of(id) else { return };
        let record = self.config.installations[index].clone();
        let log = storage_layout::release_dir(&record.install_root, "logs", record.gpu, record.project.slug(), &record.version).join(format!("{}-launch.log", ops::safe_filename(&record.id)));
        let pipeline_log_offsets = ops::play_log_offsets(&record);
        match ops::launch_project(&record, mode, &log, self.config.show_port_cmd_windows) {
            Ok((child, launcher)) => {
                self.game_stop_requested = false;
                self.active_game_session_key = Some(record.id.clone());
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
                self.status = format!("Launcher iniciado em {} por {}. Detectando o processo do jogo...", mode.label(), launcher);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} started via launcher {runtime}.", &[("project", record.project.label()), ("runtime", &launcher)]));
            }
            Err(error) => {
                self.active_game_session_key = None;
                self.status = "Não foi possível iniciar o jogo.".to_string();
                self.error_dialog = Some(format!("RA-GAME-005\nO jogo não conseguiu iniciar. Verifique a pasta do projeto e os arquivos do launcher.\n\n{:#}", error));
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
                    errors.push(format!("Diretórios do port considerados: {}", game_dirs.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(" | ")));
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
                WorkerEvent::CatalogLoaded(amd, city, neo) => {
                    let status_before_catalog = self.status.clone();
                    self.catalog_larp_pending = false;
                    self.catalog_fetching = !self.catalog_engine_pending.is_empty();
                    self.catalog_loaded = true;
                    let mut failures = Vec::new();
                    match amd {
                        Ok(releases) => { self.larp_amd_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpAmd); }
                        Err(err) => { failures.push(format!("Larp AMD: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpAmd, err); }
                    }
                    match city {
                        Ok(releases) => { self.larp_city_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpCity); }
                        Err(err) => { failures.push(format!("LarpCity: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpCity, err); }
                    }
                    match neo {
                        Ok(releases) => { self.larp_neo_releases = releases; self.catalog_release_errors.remove(&ProjectKind::LarpNeo); }
                        Err(err) => { failures.push(format!("LarpCity Neo: {}", err)); self.catalog_release_errors.insert(ProjectKind::LarpNeo, err); }
                    }
                    if failures.is_empty() {
                        self.retry_action = None;
                        self.connection.apply_probe(true, Instant::now());
                        self.offline_notified = false;
                        let updates = self.config.installations.iter().filter(|installed| {
                            self.latest_for_install(installed).map(|release| release.version() != installed.version).unwrap_or(false)
                        }).count();
                        self.status = if updates == 0 {
                            self.tr("Catálogo atualizado. Nenhuma atualização nova para as instalações registradas.",
                                "Catalog updated. No new update for the recorded installations.",
                                "Catálogo actualizado. No hay nueva actualización para las instalaciones registradas.").to_string()
                        } else {
                            self.tr("Uma nova versão está disponível", "A new version is available", "Una nueva versión está disponible")
                                .to_string()
                        };
                        if updates > 0 {
                            self.notifications.push(NotificationKind::Info, self.tr(
                                "{updates} instalação(ões) têm uma nova versão disponível.",
                                "{updates} installation(s) have a new version available.",
                                "{updates} instalación(es) tienen una nueva versión disponible.")
                                .replace("{updates}", &updates.to_string()));
                        }
                        self.selected_release_tag.clear();
                    } else {
                        // Falha por repositório não significa necessariamente que o PC esteja offline.
                        // Mantém o estado conectado quando ao menos uma das fontes LARP respondeu;
                        // os cards apresentam o erro individual da fonte que falhou.
                        self.retry_action = None;
                        self.last_error_snapshot = None;
                        if failures.len() < 3 {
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
                WorkerEvent::Status(message) => {
                    if !message.starts_with("Baixando") { self.progress = None; }
                    if message.contains("AVISO:") {
                        // O status seguinte (por exemplo, extração) pode substituir a mensagem,
                        // então avisos de ausência de checksum também ficam na central de notificações.
                        self.notifications.push(NotificationKind::Warning, message.clone());
                    }
                    if !self.installing { self.status = message; }
                }
                WorkerEvent::InstallStep(label, done) => {
                    if self.installing {
                        if let Some(step) = self.install_steps.iter_mut().find(|step| step.0 == label) {
                            step.1 = done;
                        } else {
                            self.install_steps.push((label.clone(), done));
                        }
                        self.progress = None;
                        if !done { self.status = install_stage_status(self.locale, &label); }
                    }
                }
                WorkerEvent::Progress(done, total) => {
                    self.progress = if total > 0 { Some((done as f32 / total as f32).clamp(0.0, 1.0)) } else { None };
                }
                WorkerEvent::RollbackFinished(result) => self.finish_rollback(result),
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
                            self.status = self.tr("Instalação concluída", "Installation finished", "Instalación completada")
                                .to_string();
                            // InstallFinished cobre tanto uma instalação nova quanto uma atualização.
                            if self.config.sound_notifications { play_completion_sound(); }
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "{project} {version} instalado em {path}.",
                                "{project} {version} installed at {path}.",
                                "{project} {version} instalado en {path}.")
                                .replace("{project}", record.project.label())
                                .replace("{version}", &record.version)
                                .replace("{path}", &record.path.display().to_string()));
                            self.config.installations.retain(|i| !(i.project == record.project && i.platform == record.platform && i.gpu == record.gpu));
                            let mut record = record;
                            if let Some(game_dir) = self.config.game_root_dir.clone() {
                                record.game_dir = Some(game_dir.clone());
                                let _ = fs::write(record.path.join("game-dir.txt"), format!("{}\r\n", game_dir.display()));
                            }
                            self.config.installations.push(record);
                            save_config(&self.config);
                            self.disk = None;
                            self.disk_dirty = true;
                            // Preserve the current screen when an installation finishes.
                        }
                        Err(err) => {
                            if err.starts_with("RA-INTEGRITY-FAILED") || err.starts_with("RA-INTEGRITY-MISSING") {
                                self.status = install_display(self.locale, i18n::installation_text(self.locale, "SHA-256 verification failed. Installation aborted.").to_owned());
                                self.error_dialog = Some(err);
                            } else if err.starts_with("RA-DISK-002") {
                                self.status = install_display(self.locale, i18n::installation_text(self.locale, "The selected destination failed the space/permission pre-check.").to_owned());
                                self.error_dialog = Some(err);
                            } else {
                                self.status = install_display(self.locale, i18n::installation_text(self.locale, "Installation did not finish.").to_owned());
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
                                HomeProjectCard::SherexAmd => self.sherex_releases = releases,
                                HomeProjectCard::Jaxe => self.jaxe_releases = releases,
                                HomeProjectCard::ProjectKovak => self.kovak_releases = releases,
                                HomeProjectCard::Shadder => self.shadder_releases = releases,
                                _ => {}
                            }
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
                            if let Some(game_dir) = self.config.game_root_dir.clone() {
                                if matches!(record.project, HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe) {
                                    record.game_dir = Some(game_dir.clone());
                                    if matches!(record.project, HomeProjectCard::Jaxe) { record.game_executable = Some(game_dir.join("game_scarlett_master.exe")); }
                                    if let Ok(data) = serde_json::to_vec_pretty(&record) { let _ = fs::write(record.path.join("runnerauto-engine.json"), data); }
                                }
                            }
                            self.config.external_engine_installations.push(record.clone());
                            dedupe_external_engine_installations(&mut self.config.external_engine_installations, Some(&record.path));
                            if matches!(record.project, HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe) {
                                self.config.active_engine_path = Some(record.path.clone());
                                self.selected_home_project = record.project;
                            }
                            save_config(&self.config);
                            self.refresh_saves();
                            self.disk = None;
                            self.disk_dirty = true;
                            // Preserve the current screen when an installation finishes.
                            self.status = self.tr("Instalação do motor concluída", "Engine installation finished", "Instalación del motor completada").to_string();
                            if self.config.sound_notifications { play_completion_sound(); }
                            let notification = if record.project == HomeProjectCard::Jaxe {
                                self.tr("JAXE instalado em {path}. Configure o executável do jogo em Instalados.", "JAXE installed at {path}. Set the game executable in Installed.", "JAXE instalado en {path}. Configura el ejecutable del juego en Instalados.")
} else if record.project == HomeProjectCard::SherexAmd {
                                self.tr(
                                    "{project} instalado em {path}. Configure a Pasta do Game e use Jogar sem abrir o launcher.",
                                    "{project} installed at {path}. Set the game folder and use Play without opening the launcher.",
                                    "{project} instalado en {path}. Configura la carpeta del juego y usa Jugar sin abrir el launcher.")
                            } else {
                                self.tr(
                                    "{project} instalado sem launcher em {path}.",
                                    "{project} installed without a launcher at {path}.",
                                    "{project} instalado sin launcher en {path}.")
                            };
                            self.notifications.push(NotificationKind::Success, notification
                                .replace("{project}", record.project.label())
                                .replace("{path}", &record.path.display().to_string()));
                        }
                        Err(error) => {
                            if error.starts_with("RA-INTEGRITY-FAILED") || error.starts_with("RA-INTEGRITY-MISSING") {
                                self.status = install_display(self.locale, i18n::installation_text(self.locale, "SHA-256 verification failed. Installation aborted.").to_owned());
                                self.error_dialog = Some(error);
                            } else {
                                self.status = self.tr("A instalação do motor externo não foi concluída.", "The external engine installation did not finish.", "La instalación del motor externo no se completó.").to_string();
                                self.error_dialog = Some(format!("RA-ENGINE-INSTALL-001\n{}\n\n{}", self.tr(
                                "A operação de instalação ou registro do motor não foi concluída. Consulte o detalhe técnico abaixo.",
                                "The engine installation or registration did not complete. See the technical details below.",
                                "La instalación o el registro del motor no se completó. Consulta el detalle técnico a continuación."), error));
                            }
                        }
                    }
                }
                WorkerEvent::ExternalEngineLaunchFinished(project, result) => {
                    self.working = false;
                    self.game_launch_pending = false;
                    match result {
                        Ok((child, log_path, runtime_name)) => {
                            // Todos os ports externos entram pelo runtime CLI ou pelo script sem launcher.
                            self.native_launcher_root_pid = None;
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
                            self.status = format!("{} iniciado diretamente por {}. Detectando o processo do jogo...", project.label(), runtime_name);
                            self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} started directly via {runtime}.", &[("project", project.label()), ("runtime", &runtime_name)]));
                            self.minimize_after_game_launch = self.config.minimize_on_game_start;
                            self.retry_action = None;
                        }
                        Err(error) => {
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
                            self.status = format!("Não foi possível iniciar {}.", project.label());
                            let (code, detail) = match project {
                                HomeProjectCard::SherexAmd => ("RA-SHEREX-PLAY-002", "O script de inicialização Sherex não conseguiu iniciar o jogo. Confira a Pasta do Game e o log."),
                                HomeProjectCard::Jaxe => ("RA-JAXE-PLAY-002", "O JAXE CLI não conseguiu iniciar o executável informado. Confira se a GPU AMD é RX 6000+, se a release está atualizada e consulte o log de inicialização."),
                                HomeProjectCard::ProjectKovak => ("RA-KOVAK-PLAY-004", "Não foi possível iniciar kovak.exe diretamente. Confira a integridade do pacote e os arquivos companions do runtime."),
                                HomeProjectCard::Shadder => ("RA-SHADDER-PLAY-004", "Não foi possível iniciar shadder-v10-engine.exe. Confira os arquivos do runtime da release oficial."),
                                _ => ("RA-MINIXS-PLAY-002", "O MiniXS CLI não conseguiu iniciar o jogo. Confira a Pasta do Game, os runtimes e o log de inicialização."),
                            };
                            self.error_dialog = Some(format!("{}\n{}\n\n{}", code, detail, error));
                        }
                    }
                }
                WorkerEvent::UninstallFinished(result) => {
                    self.working = false;
                    match result {
                        Ok((id, backup)) => {
                            self.config.installations.retain(|i| i.id != id);
                            if self.config.active_id.as_deref() == Some(id.as_str()) {
                                self.config.active_id = self.config.installations.iter().rev().find(|i| i.game_dir.is_some()).map(|i| i.id.clone());
                            }
                            if self.settings_editor.as_ref().map(|e| e.id == id).unwrap_or(false) {
                                self.settings_editor = None;
                                if self.screen == Screen::GameSettings { self.screen = Screen::Installed; }
                            }
                            save_config(&self.config);
                            self.refresh_saves();
                            self.disk_dirty = true;
                            self.status = if backup.is_empty() {
                                self.tr("Projeto desinstalado. Os dados locais foram removidos.", "Project uninstalled. Local data was removed.", "Proyecto desinstalado. Los datos locales fueron eliminados.").to_string()
                            } else {
                                self.tr("Save preservado em", "Save kept at", "Save conservado en").to_string()
                            };
                            self.notifications.push(NotificationKind::Success, if backup.is_empty() {
                                self.tr("Desinstalação concluída: dados locais removidos.", "Uninstall finished: local data removed.", "Desinstalación completada: datos locales eliminados.").to_string()
                            } else {
                                self.tr("Desinstalação concluída: save preservado em {backup}.", "Uninstall finished: save kept at {backup}.", "Desinstalación completada: save conservado en {backup}.")
                                    .replace("{backup}", &backup)
                            });
                        }
                        Err(err) => {
                            self.status = self.tr("Não foi possível concluir a desinstalação.", "Could not finish the uninstall.", "No se pudo completar la desinstalación.").to_string();
                            self.error_dialog = Some(format!("RA-REMOVE-001\n{}\n\n{}", self.tr(
                                "Não foi possível remover a instalação. Feche processos relacionados e tente novamente.",
                                "Could not remove the installation. Close related processes and try again.",
                                "No se pudo eliminar la instalación. Cierra los procesos relacionados e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::ExternalEngineUninstallFinished(result) => {
                    self.working = false;
                    match result {
                        Ok(path) => {
                            self.config.external_engine_installations.retain(|item| item.path != path);
                            if self.config.active_engine_path.as_ref() == Some(&path) {
                                self.config.active_engine_path = None;
                            }
                            save_config(&self.config);
                            self.refresh_saves();
                            self.disk = None;
                            self.disk_dirty = true;
                            self.status = self.tr("Registro removido de Instalados.", "Entry removed from Installed.", "Registro eliminado de Instalados.").to_string();
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "O registro foi removido da lista de Instalados do RunnerAuto.",
                                "The entry was removed from RunnerAuto's Installed list.",
                                "El registro se eliminó de la lista de Instalados de RunnerAuto.").to_string());
                        }
                        Err(error) => {
                            self.status = self.tr("Não foi possível remover o registro do RunnerAuto.", "Could not remove the RunnerAuto entry.", "No se pudo eliminar el registro de RunnerAuto.").to_string();
                            self.error_dialog = Some(format!("RA-ENGINE-REMOVE-001\n{}\n\n{}", self.status, error));
                        }
                    }
                }
                WorkerEvent::ImportFinished(result) => {
                    self.working = false;
                    self.disk = None;
                    self.disk_dirty = true;
                    match result {
                        Ok(path) => {
                            self.refresh_saves();
                            self.status = self.tr("Save importado para", "Save imported to", "Save importado a").to_string();
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "Save importado para {path}.", "Save imported to {path}.", "Save importado a {path}.")
                                .replace("{path}", &path));
                        }
                        Err(err) => {
                            self.status = self.tr("Falha na importação do save.", "Save import failed.", "Falha al importar el save.").to_string();
                            self.error_dialog = Some(format!("RA-SAVE-001\n{}\n\n{}", self.tr(
                                "Não foi possível importar o save. Confira a pasta de origem e tente novamente.",
                                "Could not import the save. Check the source folder and try again.",
                                "No se pudo importar el save. Verifica la carpeta de origen e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::ExportFinished(result) => {
                    self.working = false;
                    match result {
                        Ok(path) => {
                            self.status = self.tr("Save exportado para", "Save exported to", "Save exportado a").to_string();
                            self.notifications.push(NotificationKind::Success, self.tr(
                                "Save exportado para {path}.", "Save exported to {path}.", "Save exportado a {path}.")
                                .replace("{path}", &path));
                        }
                        Err(err) => {
                            self.status = self.tr("Falha ao exportar o save.", "Save export failed.", "Falha al exportar el save.").to_string();
                            self.error_dialog = Some(format!("RA-SAVE-002\n{}\n\n{}", self.tr(
                                "Não foi possível exportar o save. Confira o destino e tente novamente.",
                                "Could not export the save. Check the destination and try again.",
                                "No se pudo exportar el save. Verifica el destino e inténtalo de nuevo."), err));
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
                            self.status = self.tr("Falha ao limpar o cache.", "Cache clearing failed.", "Falha al limpiar el caché.").to_string();
                            self.error_dialog = Some(format!("RA-CACHE-001\n{}\n\n{}", self.tr(
                                "Não foi possível concluir a limpeza do cache. Feche o jogo e tente novamente.",
                                "Could not finish clearing the cache. Close the game and try again.",
                                "No se pudo completar la limpieza del caché. Cierra el juego e inténtalo de nuevo."), err));
                        }
                    }
                }
                WorkerEvent::ConfigureFinished(result) => {
                    self.working = false;
                    match result {
                        Ok(message) => {
                            self.status = message.clone();
                            self.notifications.push(NotificationKind::Success, message);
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
                            self.status = "Página de apoio Ko-fi aberta no navegador padrão.".to_string();
                        }
                        Err(error) => {
                            self.error_dialog = Some(format!(
                                "RA-KOFI-001\nNão foi possível abrir o navegador padrão. Copie o link abaixo e abra-o manualmente.\n{}\nURL: {}",
                                error, configured_kofi_url().unwrap_or_else(|| "Link do Ko-fi ainda não configurado".to_string())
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
                                self.status = "Não foi possível confirmar o encerramento de todos os processos.".to_string();
                                self.error_dialog = Some(format!(
                                    "RA-GAME-004\nO RunnerAuto tentou encerrar o jogo e seus subprocessos, mas ainda detecta processos ativos: {:?}.\n\nPort/sessão associada: {}\n\n{}",
                                    still_running, self.active_game_session_key.as_deref().unwrap_or("não identificada"), error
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
                WorkerEvent::DiskScanned(root, space, bytes, cache_bytes) => {
                    // Uma varredura antiga nunca sobrescreve o disco da instalação atualmente selecionada.
                    if self.disk_root.as_ref() == Some(&root) {
                        self.disk = space;
                        self.disk_usage_bytes = bytes;
                        self.disk_cache_usage_bytes = cache_bytes;
                        self.disk_scanning = false;
                        self.disk_checked = Instant::now();
                    }
                }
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
                                ui.label(RichText::new(self.tr_source("Configure the game folder once for all ports.")).size(14.0).color(pal.text_secondary));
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
                                            let check = egui::Stroke::new(1.8, egui::Color32::BLACK);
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
        if let Some(path) = chosen.and_then(|p| setup_wizard::validate(&p)) {
            let mut next = self.config.clone();
            next.game_root_dir = Some(path.clone());
            next.setup_completed = true;
            match save_config_checked(&next) {
                Ok(()) => {
                    self.config.setup_completed = true;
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

    fn draw_header_navigation(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        for (screen, label, icon) in [
            (Screen::Home, self.tr("Início", "Home", "Inicio"), Icon::Home),
            (Screen::Installed, self.tr("Instalados", "Installed", "Instalados"), Icon::Gamepad),
            (Screen::Settings, self.tr("Preferências", "Preferences", "Preferencias"), Icon::Gear),
        ] {
            let active = self.screen == screen || (screen == Screen::Installed && self.screen == Screen::GameSettings);
            if style::nav_tab(ui, &pal, label, icon, active).clicked() { self.screen = screen; }
        }
    }

    fn draw_header_play_controls(&mut self, ui: &mut egui::Ui) {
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
            let stopping = self.stopping_game;
            let label = if stopping { self.tr("Parando...", "Stopping...", "Deteniendo...") } else { self.tr("Parar", "Stop", "Detener") };
            if style::button(ui, &pal, label, BtnKind::Alert, Icon::Stop, !stopping)
                .on_hover_text(self.game_process_name.as_deref().unwrap_or("Encerrar o jogo e todos os processos auxiliares")).clicked() {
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
        let managed_external = matches!(selected_external_project, Some(HomeProjectCard::MiniXs | HomeProjectCard::SherexAmd));
        let jaxe_selected = selected_external_project == Some(HomeProjectCard::Jaxe);
        let direct_exe_engine_selected = jaxe_selected;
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
        let play_response = style::button(ui, &pal, self.tr("Jogar", "Play Game", "Jugar"), play_kind, Icon::Play, play_enabled);
        style::glow::button_border(ui, &play_response, play_response.rect.height() * 0.5, pal.success);
        if play_response.on_hover_text(if !launch_supported {
                self.tr("A integração de execução do VODKA ainda não está disponível. O botão permanecerá desabilitado.", "VODKA launch integration is not available yet. The button will remain disabled.", "La integración de inicio de VODKA aún no está disponible. El botón permanecerá deshabilitado.")
            } else if managed_external && !ready {
                self.tr("Configure Pasta do Game em Instalados para iniciar este port.", "Set the game folder in Installed to launch this port.", "Configure la carpeta del juego en Instalados para iniciar este port.")
            } else if selected_external_project == Some(HomeProjectCard::MiniXs) {
                self.tr("Inicia MiniXS diretamente e prepara o runtime D3D12 se necessário.", "Starts MiniXS directly and prepares D3D12 if needed.", "Inicia MiniXS directamente y prepara D3D12 si es necesario.")
            } else if selected_external_project == Some(HomeProjectCard::SherexAmd) {
                self.tr("Executa JOGAR-sem-launcher.cmd com a Pasta do Game configurada.", "Runs JOGAR-sem-launcher.cmd with the configured game folder.", "Ejecuta JOGAR-sem-launcher.cmd con la carpeta del juego configurada.")
            } else if direct_exe_engine_selected && selected_external_record.as_ref().and_then(|r| r.game_executable.as_ref()).is_none() {
                if jaxe_selected {
                    self.tr("Configure o executável do jogo em Instalados para iniciar diretamente pelo JAXE CLI.", "Set the game executable in Installed to launch directly through JAXE CLI.", "Configura el ejecutable del juego en Instalados para iniciar directamente con JAXE CLI.")
                } else {
                    self.tr("Configure o executável do jogo em Instalados para iniciar pelo CLI JAXE.", "Set the game executable in Installed to launch through the JAXE CLI.", "Configura el ejecutable del juego en Instalados para iniciar con CLI JAXE.")
                }
            } else if direct_exe_engine_selected {
                if jaxe_selected {
                    self.tr("Inicia o executável do jogo pelo JAXE CLI, sem abrir o launcher gráfico.", "Starts the game executable through JAXE CLI without opening the graphical launcher.", "Inicia el ejecutable del juego mediante JAXE CLI sin abrir el launcher gráfico.")
                } else {
                    self.tr("Inicia o executável do jogo pelo CLI JAXE sem abrir uma janela de launcher.", "Starts the game executable through the JAXE CLI without opening a launcher window.", "Inicia el ejecutable del juego mediante CLI JAXE sin abrir una ventana de launcher.")
                }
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
            if same && self.external_engine_supported(record.project) {
                performance_profiles::Target::external(&self.config.install_root, record, self.caps_for(external_engine_record_gpu(record).unwrap_or(self.gpu.vendor))).ok()
            } else { None }
        } else {
            selected_native_record.as_ref().map(|record| performance_profiles::Target::native(record, self.caps_for(record.gpu)))
        };
        self.draw_smart_profile(ui, "header_performance_mode", target, style::SELECT_WIDTH_HEADER);
    }

    /// Utilitários do cabeçalho: Ajuda, Notificações e atalho de apoio Ko-fi.
    fn draw_header_utilities(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        if self.config.edge_docking.enabled && edge_docking::Controller::supported() {
            let label = i18n::ui_text(self.locale, if self.edge_dock.pinned { "dock.unpin" } else { "dock.pin" });
            let response = if self.edge_dock.pinned {
                style::icon_button_sized_tinted(ui, &pal, Icon::Pin, &label, true, style::TAB_ICON_SIZE, pal.success)
            } else { style::icon_button_sized(ui, &pal, Icon::Pin, &label, true, style::TAB_ICON_SIZE) };
            if response.clicked() { self.edge_dock.pinned = !self.edge_dock.pinned; ui.ctx().request_repaint(); }
        }
        let help = self.tr("Ajuda", "Help", "Ayuda");
        if style::icon_button_sized(ui, &pal, Icon::About, help, true, style::TAB_ICON_SIZE).clicked() {
            self.screen = Screen::Help;
        }
        let label = self.notification_button_label();
        if style::icon_button_sized(ui, &pal, Icon::Bell, &label, true, style::TAB_ICON_SIZE).clicked() {
            self.show_notifications = !self.show_notifications;
            self.notifications.mark_read();
        }
        if style::icon_button_sized_tinted(ui, &pal, Icon::Coffee, "Ko-fi · Apoiar o RunnerAuto", true, style::KOFI_HEADER_ICON_SIZE, pal.success).clicked() {
            self.start_kofi_open();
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

    /// Largura das três abas de navegação, usando o mesmo cálculo de `style::nav_tab` (texto + ícone).
    fn navigation_width(&self, ui: &mut egui::Ui) -> f32 {
        let labels = [
            self.tr("Início", "Home", "Inicio"),
            self.tr("Instalados", "Installed", "Instalados"),
            self.tr("Preferências", "Preferences", "Preferencias"),
        ];
        let icon_w = style::TAB_ICON_SIZE + style::TAB_ICON_GAP;
        let mut total = 0.0;
        for (index, label) in labels.iter().enumerate() {
            total += Self::measure_header_text(ui, label, style::FS_LABEL, style::LS_CAPS) + icon_w + style::TAB_PAD_X * 2.0;
            if index > 0 { total += 8.0; }
        }
        total
    }

    /// Largura dos utilitários: Ajuda, Notificações e atalho de apoio Ko-fi.
    fn utilities_width(&self, _ui: &mut egui::Ui) -> f32 {
        let count = if self.config.edge_docking.enabled && edge_docking::Controller::supported() { 4.0 } else { 3.0 };
        style::ICON_BUTTON_SIZE * count + style::SP_SM * (count - 1.0)
    }

    /// Botão Jogar + seletor de modo de desempenho.
    fn play_controls_width(&self, ui: &mut egui::Ui) -> f32 {
        let running = self.game_workload_active();
        let label = if running { self.tr("Parar", "Stop", "Detener") } else { self.tr("Jogar", "Play Game", "Jugar") };
        let button = (Self::measure_header_text(ui, label, 12.5, 0.8) + 24.0 + 44.0).max(96.0);
        button + 8.0 + style::SELECT_WIDTH_HEADER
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

        if available >= brand_w + nav_w + util_w + play_w + style::SP_LG + 16.0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                self.draw_header_brand(ui);
                ui.add_space(style::SP_LG);
                self.draw_header_navigation(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    self.draw_header_play_controls(ui);
                    self.draw_header_utilities(ui);
                });
            });
        } else if available >= nav_w + util_w + 16.0 && available >= brand_w + play_w + 16.0 {
            // Marca e ação na primeira linha; navegação e utilitários dividem a mesma linha horizontal.
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    self.draw_header_brand(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.draw_header_play_controls(ui));
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    self.draw_header_navigation(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.draw_header_utilities(ui));
                });
            });
        } else {
            // Em Snap estreito, marca, controles, navegação e utilitários ocupam
            // faixas próprias. Não manter marca + PLAY na mesma linha evita corte
            // horizontal em quadrantes de 320–480 px.
            ui.vertical(|ui| {
                self.draw_header_brand(ui);
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.draw_header_play_controls(ui);
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.draw_header_navigation(ui);
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.draw_header_utilities(ui);
                });
            });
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

    fn draw_project_card_art(&mut self, ui: &egui::Ui, rect: egui::Rect, card: HomeProjectCard) {
        // Cards fora do viewport não precisam de textura: evita decodificar e descartar imagens
        // continuamente enquanto o layout horizontal mede todos os itens da galeria.
        if !rect.intersects(ui.clip_rect()) {
            return;
        }
        if !self.card_textures.contains_key(&card) {
            // Cards parcialmente visíveis podem exceder cinco; cache limitado ao catálogo.
            while self.card_textures.len() >= HomeProjectCard::ALL.len() {
                if let Some(oldest) = self.card_texture_order.pop_front() {
                    self.card_textures.remove(&oldest);
                } else { break; }
            }
            let texture = ui.ctx().load_texture(
                format!("card-bg-{:?}", card),
                decode_card_png(card_background_bytes(card)),
                egui::TextureOptions::LINEAR,
            );
            self.card_textures.insert(card, texture);
        }
        self.card_texture_order.retain(|item| *item != card);
        self.card_texture_order.push_back(card);
        let Some(texture) = self.card_textures.get(&card) else { return; };
        let texture_id = texture.id();
        let size = texture.size_vec2();
        let ratio = (rect.width() / rect.height()) / (size.x / size.y);
        let (u, v) = if ratio >= 1.0 { (1.0, 1.0 / ratio) } else { (ratio, 1.0) };
        let top = if card == HomeProjectCard::LarpCity { 0.0 } else { (1.0 - v) / 2.0 };
        let uv = egui::Rect::from_min_size(egui::Pos2::new((1.0 - u) / 2.0, top), egui::Vec2::new(u, v));
        egui::Image::new((texture_id, rect.size()))
            .uv(uv)
            .rounding(Rounding::same(style::project_card_rounding(rect.height() / style::PROJECT_CARD_ASPECT)))
            .paint_at(ui, rect);
    }

    /// Há uma instalação deste projeto presente no disco?
    fn home_card_is_installed(&self, card: HomeProjectCard) -> bool { port_manager::has_installation(&self.config, card, self.gpu.vendor, false) }

    /// Selo exibido somente quando o pacote da release foi comparado com um SHA-256 oficial.
    fn home_card_sha256_verified(&self, card: HomeProjectCard) -> bool { port_manager::has_installation(&self.config, card, self.gpu.vendor, true) }

    /// Nome do projeto com a tipografia própria de cada card.
    fn draw_card_name(&self, ui: &egui::Ui, rect: egui::Rect, card: HomeProjectCard) {
        use egui::{text::LayoutJob, Align2, Color32, FontFamily, FontId, Pos2, TextFormat, Vec2};
        let painter = ui.painter();
        let white = Color32::from_rgb(244, 244, 248);
        // Limita pela altura para o nome não estourar em cards compactos.
        let base = rect.width().min(rect.height() * 1.34);
        let font = |family: &str, size: f32| FontId::new(size, FontFamily::Name(family.into()));
        // Tamanho que faz `text` ocupar a mesma fração do card medida no print.
        let fit = |text: &str, family: &str, fraction: f32| {
            let reference = painter.layout_no_wrap(text.to_string(), font(family, 24.0), white).size().x;
            (24.0 * base * fraction / reference.max(1.0) * 2.0).round() / 2.0
        };
        let at = |y: f32| Pos2::new(rect.center().x, rect.top() + rect.height() * y);
        let text = |pos: Pos2, value: &str, family: &str, size: f32, color: Color32| {
            painter.text(pos, Align2::CENTER_CENTER, value, font(family, size), color);
        };

        match card {
            HomeProjectCard::LarpCity => {
                text(at(0.40), "LarpCity", style::CARD_SLAB, fit("LarpCity", style::CARD_SLAB, 0.66), white);
            }
            HomeProjectCard::LarpNeo => {
                let size = fit("LarpCity", style::CARD_SLAB, 0.58);
                text(at(0.29), "LarpCity", style::CARD_SLAB, size, white);
                let neo = at(0.475);
                let neo_size = size * 0.86;
                // Brilho violeta em volta de "Neo".
                for (radius, alpha) in [(3.0, 22), (1.6, 48)] {
                    for step in 0..8 {
                        let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                        text(neo + Vec2::angled(angle) * radius, "Neo", style::CARD_HEAVY, neo_size, Color32::from_rgba_unmultiplied(150, 80, 255, alpha));
                    }
                }
                text(neo, "Neo", style::CARD_HEAVY, neo_size, Color32::from_rgb(238, 228, 255));
            }
            HomeProjectCard::LarpAmd => {
                // Mesma tipografia do LarpCity: Zilla Slab Bold, em uma única linha.
                let size = fit("Larp AMD", style::CARD_SLAB, 0.62);
                text(at(0.40), "Larp AMD", style::CARD_SLAB, size, white);
            }
            HomeProjectCard::MiniXs => {
                let size = fit("MiniXS", style::CARD_ITALIC, 0.56);
                let mut job = LayoutJob::default();
                for (part, color) in [("Mini", white), ("XS", Color32::from_rgb(20, 125, 255))] {
                    job.append(part, 0.0, TextFormat { font_id: font(style::CARD_ITALIC, size), color, ..Default::default() });
                }
                let galley = painter.layout_job(job);
                painter.galley(at(0.39) - galley.size() / 2.0, galley, white);
            }
            HomeProjectCard::Vodka => {
                text(at(0.39), "VODKA", style::CARD_WIDE, fit("VODKA", style::CARD_WIDE, 0.58), white);
            }
            HomeProjectCard::SherexAmd => {
                let size = fit("Sherex AMD", style::CARD_WIDE, 0.58);
                text(at(0.39), "Sherex AMD", style::CARD_WIDE, size, white);
            }
            HomeProjectCard::Jaxe => {
                text(at(0.39), "JAXE", style::CARD_HEAVY, fit("JAXE", style::CARD_HEAVY, 0.44), white);
            }
            HomeProjectCard::ProjectKovak => {
                text(at(0.39), "KOVAK", style::CARD_HEAVY, fit("KOVAK", style::CARD_HEAVY, 0.48), white);
            }
            HomeProjectCard::Shadder => {
                text(at(0.39), "SHADDER", style::CARD_WIDE, fit("SHADDER", style::CARD_WIDE, 0.48), white);
            }
            HomeProjectCard::LegacyUnsupported => {}
        }
    }

    fn select_home_project(&mut self, card: HomeProjectCard) {
        if self.selected_home_project == card {
            return;
        }
        self.selected_home_project = card;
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
        use egui::{Align2, Color32, Pos2, Vec2};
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

        self.draw_card_name(ui, rect, card);
        let dark_ink = Color32::from_rgb(18, 14, 8);
        let (badge_fill, badge_ink) = match card {
            HomeProjectCard::LarpCity => (Color32::from_rgb(85, 48, 196), Color32::WHITE),
            HomeProjectCard::LarpNeo | HomeProjectCard::Vodka => (Color32::from_rgb(232, 147, 10), dark_ink),
            HomeProjectCard::LarpAmd | HomeProjectCard::SherexAmd => (Color32::from_rgb(37, 196, 90), dark_ink),
            HomeProjectCard::MiniXs => (Color32::from_rgb(10, 124, 204), Color32::WHITE),
            HomeProjectCard::Jaxe => (Color32::from_rgb(205, 70, 45), Color32::WHITE),
            HomeProjectCard::ProjectKovak => (Color32::from_rgb(33, 150, 93), Color32::WHITE),
            HomeProjectCard::Shadder => (Color32::from_rgb(205, 70, 45), Color32::WHITE),
            HomeProjectCard::LegacyUnsupported => (Color32::TRANSPARENT, Color32::TRANSPARENT),
        };
        let badge_font = (10.5 * scale).clamp(9.0, 30.0);
        let badge_label = card.badge(self.locale);
        let hardware_label = card.hardware(self.locale);
        let galley = ui.painter().layout_no_wrap(badge_label.to_string(), style::sans_medium(badge_font), badge_ink);
        let badge_height = (if height < 120.0 { 19.0 } else { 21.0 }) * scale.max(1.0);
        let badge_rect = egui::Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + height * 0.665),
            Vec2::new((galley.size().x + 18.0 * scale).min(width - 10.0 * scale), badge_height),
        );
        ui.painter().rect_filled(badge_rect, Rounding::same(6.0 * scale), badge_fill);
        ui.painter().galley(badge_rect.center() - galley.size() / 2.0, galley, badge_ink);
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + height * 0.835), Align2::CENTER_CENTER,
            hardware_label, style::mono((9.0 * scale).clamp(7.5, 28.0)), Color32::from_rgb(225, 226, 232),
        );
        if self.config.smart_project_filter_enabled {
            let memory_status = project_memory_status(card, self.project_filter_ram_gb, self.project_filter_vram_gb);
            let (status_text, status_color) = match memory_status {
                ProjectMemoryStatus::Unverified => (self.tr("NÃO VERIFICADO", "NOT VERIFIED", "NO VERIFICADO"), pal.warning),
                ProjectMemoryStatus::ReportedUnverified => (self.tr("DADOS NÃO VERIFICADOS", "UNVERIFIED DATA", "DATOS NO VERIFICADOS"), pal.text_secondary),
                ProjectMemoryStatus::DocumentedProfile => (self.tr("PERFIL DE HARDWARE DOCUMENTADO", "DOCUMENTED HARDWARE PROFILE", "PERFIL DE HARDWARE DOCUMENTADO"), pal.success),
                ProjectMemoryStatus::PotentialPressure => (self.tr("PRESSÃO POTENCIAL", "POTENTIAL PRESSURE", "PRESIÓN POTENCIAL"), pal.warning),
            };
            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() + height * 0.93), Align2::CENTER_CENTER,
                status_text, style::mono((7.2 * scale).clamp(6.5, 18.0)), status_color,
            );
        }

        let mut tooltip = format!("{}  ·  {}", card.repository(), hardware_label);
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
        response.widget_info(|| egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("{} — {}", card.label(), if selected {
                self.tr("projeto selecionado", "selected project", "proyecto seleccionado")
            } else {
                self.tr("selecionar projeto", "select project", "seleccionar proyecto")
            }),
        ));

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
        let _response_with_tooltip = response.on_hover_text(tooltip);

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
    ) -> Vec<HomeProjectCard> {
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

    fn filtered_home_projects_for_gpu(&self, gpu_filter: u8) -> Vec<HomeProjectCard> {
        self.filtered_home_projects_with(
            gpu_filter,
            self.project_filter_vram_gb,
            self.project_filter_ram_gb,
            self.project_filter_documented_only,
        )
    }

    fn filtered_home_projects(&self) -> Vec<HomeProjectCard> {
        self.filtered_home_projects_for_gpu(self.project_filter)
    }

    fn ensure_selected_project_visible(&mut self) {
        let visible = self.filtered_home_projects();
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
        .inner_margin(Margin::symmetric(pad_x, style::HOME_FILTER_BAR_PAD_Y))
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
                style::HOME_FILTER_TEXT,
            );
            let key_galley = painter.layout_no_wrap(
                "F".to_string(),
                style::mono(key_size),
                style::HOME_FILTER_MUTED,
            );
            let right_galley = painter.layout_no_wrap(
                right_label.clone(),
                style::sans(right_size),
                style::HOME_FILTER_MUTED,
            );
            let tab_galleys: Vec<_> = tab_labels.iter().map(|label| {
                painter.layout_no_wrap(
                    label.clone(),
                    style::sans_medium(tab_size),
                    style::HOME_FILTER_TEXT,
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
            painter.rect_filled(left_rect, left_round, style::HOME_FILTER_CONTROL_BG);
            painter.rect_stroke(
                left_rect,
                left_round,
                Stroke::new(
                    1.0_f32,
                    if left_response.hovered() { style::HOME_FILTER_BORDER_HOVER } else { style::HOME_FILTER_BORDER },
                ),
            );
            let mut text_x = left_rect.left() + left_pad;
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(text_x + icon_size * 0.5, left_rect.center().y),
                egui::Vec2::splat(icon_size),
            );
            style::icons::paint_icon(&painter, Icon::Sliders, icon_rect, style::HOME_FILTER_TEXT);
            text_x += icon_size + control_gap;
            painter.galley_with_override_text_color(
                egui::pos2(text_x, left_rect.center().y - left_galley.size().y * 0.5),
                left_galley.clone(),
                style::HOME_FILTER_TEXT,
            );
            text_x += left_galley.size().x + control_gap;
            let key_rect = egui::Rect::from_center_size(
                egui::pos2(text_x + key_w * 0.5, left_rect.center().y),
                egui::vec2(key_w, key_h),
            );
            painter.rect_filled(key_rect, Rounding::same(5.0), style::HOME_FILTER_KEYCAP_BG);
            painter.rect_stroke(key_rect, Rounding::same(5.0), Stroke::new(1.0_f32, style::HOME_FILTER_BORDER));
            painter.galley_with_override_text_color(
                egui::pos2(key_rect.center().x - key_galley.size().x * 0.5, key_rect.center().y - key_galley.size().y * 0.5),
                key_galley,
                style::HOME_FILTER_MUTED,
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
                style::HOME_FILTER_TRACK_BG,
            );
            painter.rect_stroke(
                center_rect,
                Rounding::same(center_height * 0.5),
                Stroke::new(1.0_f32, style::HOME_FILTER_BORDER),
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
                        style::HOME_FILTER_ACTIVE,
                    );
                }
                let text_color = if active {
                    style::HOME_FILTER_ACTIVE_TEXT
                } else if response.hovered() {
                    style::HOME_FILTER_TEXT
                } else {
                    style::HOME_FILTER_MUTED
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
                style::HOME_FILTER_MUTED,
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
        if filter_hotkey && !ui.ctx().wants_keyboard_input() {
            self.project_filter_panel_open = !self.project_filter_panel_open;
        }

        ui.add_space(style::SP_SM);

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

                ui.label(style::caps(&pal, self.tr("Perfis de PC", "PC PROFILES", "PERFILES DE PC")));
                ui.add_space(style::SP_XS);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_XS;
                    for preset in project_filter::HARDWARE_PRESETS {
                        let selected = next_vram == Some(preset.vram_gb) && next_ram == Some(preset.ram_gb);
                        let count = self.project_filter_count_for(
                            next_gpu,
                            Some(preset.vram_gb),
                            Some(preset.ram_gb),
                            next_documented,
                        );
                        let preset_name = match preset.label {
                            "Entrada" => self.tr("Entrada", "Entry-level", "Entrada"),
                            "Intermediário" => self.tr("Intermediário", "Mid-range", "Intermedio"),
                            "Avançado" => self.tr("Avançado", "Advanced", "Avanzado"),
                            _ => self.tr("Topo", "High-end", "Gama alta"),
                        };
                        let label = format!("{}  ·  {} GB / {} GB  ({count})", preset_name, preset.vram_gb, preset.ram_gb);
                        if style::button_dense(
                            ui,
                            &pal,
                            &label,
                            if selected { BtnKind::Success } else { BtnKind::Secondary },
                            Icon::None,
                            count > 0 || selected,
                        ).clicked() {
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
                style::paint_horizontal_edge_fade(&painter, gallery_viewport_rect, self.pal.bg, 1.0);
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
        let inset = (style::page_margin(ui.ctx().screen_rect().width()) - style::HOME_GALLERY_PAGE_MARGIN).max(0.0);
        let margin = Margin { left: inset, right: inset, top: 0.0, bottom: 0.0 };
        if self.config.smart_project_filter_enabled {
            Frame::none().inner_margin(margin).show(ui, |ui| self.draw_project_filter(ui));
        }
        self.draw_home_project_gallery(ui);
        Frame::none().inner_margin(margin).show(ui, |ui| self.draw_home_panels(ui));
    }

    fn draw_home_panels(&mut self, ui: &mut egui::Ui) {
        let total = ui.available_width().max(1.0);
        let columns = style::home_columns_for_width(total);
        let gap = style::home_column_gap(total);
        let col_pad = style::home_column_padding(total);

        self.home_layout = HomeLayout { gap, col_pad, columns };
        self.layout_metrics = LayoutMetrics {
            viewport_width: ui.ctx().screen_rect().width(),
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
        ui.spacing_mut().item_spacing.y = 4.0;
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

    fn catalog_state(&self) -> CatalogState {
        let mut option = self.selected_release();
        let installed_record = self.config.installations.iter().find(|i| {
            i.project == self.selected_project && i.platform == self.config.platform && i.gpu == self.gpu.vendor
        });
        if let Some(installed) = installed_record {
            // Para instalação existente, a release exibida é sempre a mais recente compatível.
            option = self.latest_for_install(installed);
        }
        let is_update_asset = option.as_ref()
            .map(|o| o.asset.name.to_ascii_lowercase().contains("update"))
            .unwrap_or(false);
        let existing_record = option.as_ref().and_then(|o| self.config.installations.iter().find(|i| {
            i.project == o.project && i.platform == self.config.platform && i.gpu == self.gpu.vendor
        }));
        let existing = existing_record.is_some();
        let option_compatible = option.as_ref().map(|selected| {
            asset_is_compatible(selected.project, &selected.release, &selected.asset, self.config.platform, self.gpu.vendor)
        }).unwrap_or(false);
        CatalogState { option, existing, option_compatible, is_update_asset }
    }

    fn external_engine_supported(&self, project: HomeProjectCard) -> bool {
        external_engine_hardware_compatible(project, self.config.platform, self.gpu.vendor, cpu_supports_avx2(), &self.gpu.names)
    }

    fn external_engine_installation(&self, project: HomeProjectCard) -> Option<ExternalEngineInstallation> { port_manager::preferred_external(&self.config, project, self.gpu.vendor).cloned() }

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

    fn preset_target_identity(&self, target: &PresetTarget) -> Result<(String, String, String)> {
        match target {
            PresetTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação selecionada não existe mais na Biblioteca Local."))?;
                let (port_id, port_name) = match record.project {
                    ProjectKind::LarpCity => ("larpcity/larp", "LarpCity"),
                    ProjectKind::LarpNeo => ("larpcity/larpcity-neo", "LarpCity Neo"),
                    ProjectKind::LarpAmd => ("iceboerg00/larp-amd", "Larp AMD"),
                };
                Ok((port_id.to_string(), port_name.to_string(), record.version.clone()))
            }
            PresetTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O port selecionado não existe mais na Biblioteca Local."))?;
                let integration = project_registry::get(record.project)
                    .context("O projeto não possui uma identidade upstream no registro de integrações.")?;
                Ok((integration.upstream_id.to_string(), record.project.label().to_string(), record.version.clone()))
            }
        }
    }

    fn preset_payload_for_target(&self, target: &PresetTarget) -> Result<serde_json::Value> {
        match target {
            PresetTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está mais registrada."))?;
                let path = ops::settings_ini_path(record);
                // Mesmo sem settings.ini o preset exporta o catálogo completo com valores default.
                let source = fs::read_to_string(&path).unwrap_or_default();
                let ini = ini::IniFile::parse(&source);
                let mut settings = Vec::new();
                let mut seen = HashSet::new();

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
                                && (value == "default" || definition.choices.iter().any(|choice| choice.eq_ignore_ascii_case(value))))
                            .unwrap_or_else(|| "default".to_string())
                    };
                    let group = settings_page::settings_group(definition.key, definition.section).to_string();
                    seen.insert(definition.key.to_ascii_lowercase());
                    settings.push(LarpPresetSetting {
                        section: definition.section.to_string(),
                        key: definition.key.to_string(),
                        value,
                        group,
                    });
                }

                // A interface também mostra opções personalizadas que ainda não existem no
                // catálogo estático. Incluí-las permite transportar os mesmos 140 itens (ou a
                // contagem real do settings.ini) sem descartar as opções customizadas do usuário.
                for entry in ini.entries() {
                    let identity = entry.key.to_ascii_lowercase();
                    let is_supported_catalog_key = game_settings::lookup(&entry.key)
                        .is_some_and(|_| settings_page::setting_supported_for_project(record.project, &entry.key));
                    if is_supported_catalog_key || !seen.insert(identity) {
                        continue;
                    }
                    if !safe_ini_identifier(&entry.section, true) || !safe_ini_identifier(&entry.key, false) {
                        continue;
                    }
                    let raw_value = ini.get_in_section(&entry.key, &entry.section).unwrap_or(entry.value);
                    let value = if raw_value.len() > 512 || raw_value.chars().any(char::is_control)
                        || looks_like_local_path_value(&raw_value) {
                        "default".to_string()
                    } else {
                        raw_value
                    };
                    let group = settings_page::settings_group(&entry.key, &entry.section).to_string();
                    settings.push(LarpPresetSetting { section: entry.section, key: entry.key, value, group });
                }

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
            PresetTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está registrada."))?;
                let payload = match record.project {
                    HomeProjectCard::MiniXs => serde_json::to_value(EngineConfigPresetPayload {
                        kind: "engine-config".to_string(), settings: self.config.minixs_preset,
                    })?,
                    HomeProjectCard::Vodka => serde_json::to_value(EngineConfigPresetPayload {
                        kind: "engine-config".to_string(), settings: self.config.vodka_preset,
                    })?,
                    HomeProjectCard::SherexAmd => serde_json::to_value(SherexPresetPayload {
                        kind: "sherex-settings".to_string(),
                        graphics_preset_index: self.config.sherex_graphics_preset_index,
                        settings: sherex_profile::read()?,
                    })?,
                    HomeProjectCard::Jaxe => serde_json::to_value(EngineConfigPresetPayload {
                        kind: "jaxe-settings".to_string(), settings: self.config.jaxe_preset,
                    })?,
                    _ => bail!("Este port não possui um formato de preset integrado."),
                };
                Ok(payload)
            }
        }
    }

    fn build_preset_document(&self, target: &PresetTarget) -> Result<PresetDocument> {
        let (port_id, port_name, release_version) = self.preset_target_identity(target)?;
        let payload = self.preset_payload_for_target(target)?;
        Ok(PresetDocument::new(&port_id, &port_name, &release_version, payload))
    }

    fn validate_preset_payload(&self, target: &PresetTarget, document: &PresetDocument) -> Result<()> {
        let (port_id, port_name, release_version) = self.preset_target_identity(target)?;
        document.validate_target(&port_id, &port_name, &release_version)?;
        match target {
            PresetTarget::LarpInstallation(id) => {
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
                            && !definition.choices.iter().any(|choice| choice.eq_ignore_ascii_case(&item.value)) {
                            bail!("Valor '{}' não é permitido para a opção '{}'.", item.value, item.key);
                        }
                    } else if looks_like_local_path_value(&item.value) {
                        // Também protege opções customizadas do INI: nunca importar caminhos de outro PC.
                        bail!("A opção personalizada '{}' contém um caminho local e não pode ser transportada no preset.", item.key);
                    }
                }
                if !payload.group_counts.is_empty() && payload.group_counts != actual_group_counts {
                    bail!("As contagens de opções por categoria não correspondem ao conteúdo do preset.");
                }
            }
            PresetTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O port não está mais registrado."))?;
                match record.project {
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
                            || !matches!(settings.upscaler.to_ascii_lowercase().as_str(), "off" | "fsr" | "default")
                            || !matches!(settings.upscaler_mode.to_ascii_lowercase().as_str(), "default" | "quality" | "balanced" | "performance" | "ultra performance")
                            || !matches!(settings.frame_generation.to_ascii_lowercase().as_str(), "off" | "default" | "0" | "2x")
                            || !(30..=240).contains(&settings.frame_rate)
                        {
                            bail!("O preset Sherex contém opções fora dos limites suportados.");
                        }
                    }
                    HomeProjectCard::Jaxe => {
                        let payload: EngineConfigPresetPayload<JaxePreset> = serde_json::from_value(document.payload.clone())
                            .context("A estrutura do preset JAXE é inválida.")?;
                        if payload.kind != "jaxe-settings" { bail!("O preset JAXE possui um tipo de conteúdo inválido."); }
                    }
                    _ => bail!("Este port não possui formato de preset importável."),
                }
            }
        }
        Ok(())
    }

    /// Cria uma cópia do preset atual antes de substituir configurações de um port externo.
    /// LARP já possui backup versionado do settings.ini, criado logo antes da gravação.
    fn backup_external_preset_before_import(&self, target: &PresetTarget) -> Result<Option<PathBuf>> {
        let PresetTarget::ExternalEngine(_) = target else { return Ok(None); };
        let current = self.build_preset_document(target)?;
        let preferred_folder = directories::UserDirs::new()
            .and_then(|dirs| dirs.document_dir().map(|dir| dir.join("RunnerAuto").join("Presets").join("Backups")))
            .unwrap_or_else(|| self.config.install_root.join("Backups").join("Presets"));
        let folder = if fs::create_dir_all(&preferred_folder).is_ok() {
            preferred_folder
        } else {
            let fallback = self.config.install_root.join("Backups").join("Presets");
            fs::create_dir_all(&fallback).with_context(|| format!("Não foi possível criar o diretório de backup {}", fallback.display()))?;
            fallback
        };
        let safe_id = current.port.id.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect::<String>();
        let safe_version = current.port.release_version.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.') { ch } else { '-' }).collect::<String>();
        let file_name = format!("{}-{}-before-import-{}.json", safe_id, safe_version, Local::now().format("%Y%m%d-%H%M%S-%3f"));
        let destination = folder.join(file_name);
        fs::write(&destination, current.encode()?).with_context(|| format!("Não foi possível salvar o backup do preset em {}", destination.display()))?;
        Ok(Some(destination))
    }

    fn apply_preset_document(&mut self, target: &PresetTarget, document: &PresetDocument) -> Result<String> {
        self.apply_preset_document_with_persistence(target, document, true)
    }

    /// Aplica um preset sem persistir `settings.json` a cada item quando faz parte de um bundle.
    /// O chamador do lote grava a configuração uma única vez, por escrita temporária/atômica.
    fn apply_preset_document_with_persistence(
        &mut self,
        target: &PresetTarget,
        document: &PresetDocument,
        persist_config: bool,
    ) -> Result<String> {
        self.validate_preset_payload(target, document)?;
        let backup_path = self.backup_external_preset_before_import(target)?;
        match target {
            PresetTarget::LarpInstallation(id) => {
                let record = self.config.installations.iter().find(|item| &item.id == id).cloned()
                    .ok_or_else(|| anyhow::anyhow!("A instalação não está mais registrada."))?;
                let payload: LarpPresetPayload = serde_json::from_value(document.payload.clone())?;
                let path = ops::settings_ini_path(&record);
                let source = fs::read_to_string(&path).unwrap_or_default();
                let mut ini = ini::IniFile::parse(&source);
                let backup_path = if path.is_file() {
                    let backup = path.with_file_name(format!("settings.ini.preset-{}.bak", Local::now().format("%Y%m%d-%H%M%S-%3f")));
                    fs::copy(&path, &backup).with_context(|| format!("Não foi possível criar backup antes de importar: {}", backup.display()))?;
                    Some(backup)
                } else { None };
                for item in &payload.settings {
                    if item.value == "default" || item.value.is_empty() {
                        ini.remove_in_section(&item.key, &item.section);
                    } else {
                        ini.set(&item.key, &item.value, &item.section);
                    }
                }
                if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
                fs::write(&path, ini.to_text()).with_context(|| format!("Não foi possível salvar o preset em {}", path.display()))?;
                let backup_note = backup_path.map(|path| format!(" Backup anterior: {}.", path.display())).unwrap_or_else(|| " O arquivo settings.ini foi criado agora; não havia configuração anterior para copiar.".to_string());
                Ok(format!("Preset de {} importado: {} opções aplicadas.{}", record.project.label(), payload.settings.len(), backup_note))
            }
            PresetTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path).cloned()
                    .ok_or_else(|| anyhow::anyhow!("O port não está mais registrado."))?;
                match record.project {
                    HomeProjectCard::MiniXs => {
                        let payload: EngineConfigPresetPayload<EnginePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.minixs_preset = payload.settings;
                    }
                    HomeProjectCard::Vodka => {
                        let payload: EngineConfigPresetPayload<EnginePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.vodka_preset = payload.settings;
                    }
                    HomeProjectCard::SherexAmd => {
                        let payload: SherexPresetPayload = serde_json::from_value(document.payload.clone())?;
                        sherex_profile::save(&payload.settings)?;
                        self.config.sherex_graphics_preset_index = payload.graphics_preset_index;
                    }
                    HomeProjectCard::Jaxe => {
                        let payload: EngineConfigPresetPayload<JaxePreset> = serde_json::from_value(document.payload.clone())?;
                        self.config.jaxe_preset = payload.settings;
                    }
                    _ => bail!("Este port não possui formato de preset importável."),
                }
                if persist_config { save_config(&self.config); }
                let backup_note = backup_path.map(|path| format!(" Backup anterior: {}.", path.display())).unwrap_or_default();
                Ok(format!("Preset de {} importado e salvo no RunnerAuto.{}", record.project.label(), backup_note))
            }
        }
    }

    fn open_port_preset_folder(&mut self, project_id: &str) {
        let safe_id = project_id.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') { ch } else { '-' }).collect::<String>();
        let folder = self.config.install_root.join("Presets").join(ops::safe_filename(&safe_id));
        match create_and_open_folder(&folder) {
            Ok(()) => self.status = format!("Pasta de presets aberta: {}", folder.display()),
            Err(error) => self.error_dialog = Some(format!("RA-PRESET-FOLDER-001\nNão foi possível abrir a pasta de presets.\n{error:#}")),
        }
    }

    fn export_preset_with_dialog(&mut self, target: PresetTarget) {
        match self.build_preset_document(&target).and_then(|document| {
            let safe_id = document.port.id.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect::<String>();
            let safe_version = document.port.release_version.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.') { ch } else { '-' }).collect::<String>();
            let default_name = format!("RunnerAuto-{}-{}.json", safe_id, safe_version);
            let Some(destination) = rfd::FileDialog::new().set_title(self.tr("Exportar preset do port", "Export port preset", "Exportar preset del port"))
                .add_filter(self.tr("Preset JSON", "Preset JSON", "JSON del preset"), &["json"]).set_file_name(&default_name).save_file() else { return Ok(None); };
            let bytes = document.encode()?;
            fs::write(&destination, bytes).with_context(|| format!("Não foi possível gravar {}", destination.display()))?;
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
                self.error_dialog = Some(format!("RA-PRESET-EXPORT-001\nNão foi possível exportar o preset.\n{error:#}"));
            }
        }
    }

    fn choose_preset_import_file(&mut self, target: PresetTarget) {
        let Some(source) = rfd::FileDialog::new().set_title(self.tr("Importar preset do port", "Import port preset", "Importar preset del port"))
            .add_filter(self.tr("Preset JSON", "Preset JSON", "JSON del preset"), &["json"]).pick_file() else {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Import cancelled. No settings were changed."));
                return;
            };
        let parsed = (|| -> Result<PresetDocument> {
            let metadata = fs::metadata(&source)?;
            if metadata.len() as usize > preset_exchange::MAX_DOCUMENT_BYTES {
                bail!("O arquivo excede o limite de 2 MB.");
            }
            let bytes = fs::read(&source).with_context(|| format!("Não foi possível ler {}", source.display()))?;
            let document = PresetDocument::decode(&bytes)?;
            self.validate_preset_payload(&target, &document)?;
            Ok(document)
        })();
        match parsed {
            Ok(document) => {
                self.preset_import_dialog = Some(PendingPresetImport { target, source, document });
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Preset JSON validated. Review the data and confirm to apply."));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PRESET-IMPORT-001\nO preset foi recusado e nenhuma configuração foi alterada.\n{error:#}")),
        }
    }

    fn port_bundle_entry_for_target(&self, target: &PresetTarget) -> Result<PortBundleEntry> {
        let (id, name, release_version) = self.preset_target_identity(target)?;
        let (gpu, configuration_source) = match target {
            PresetTarget::LarpInstallation(installation_id) => {
                let record = self.config.installations.iter().find(|item| &item.id == installation_id)
                    .ok_or_else(|| anyhow::anyhow!("A instalação selecionada não existe mais."))?;
                (record.gpu, ConfigurationSource::RunnerAuto)
            }
            PresetTarget::ExternalEngine(path) => {
                let record = self.config.external_engine_installations.iter().find(|item| &item.path == path)
                    .ok_or_else(|| anyhow::anyhow!("O port selecionado não existe mais."))?;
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
                entries.push(self.port_bundle_entry_for_target(&PresetTarget::LarpInstallation(record.id.clone()))?);
            }
        }
        for record in &self.config.external_engine_installations {
            if self.selected_port_keys.contains(&external_engine_selection_key(record))
                && external_engine_installation_files_exist(record)
            {
                entries.push(self.port_bundle_entry_for_target(&PresetTarget::ExternalEngine(record.path.clone()))?);
            }
        }
        if entries.is_empty() {
            bail!("Selecione pelo menos um port instalado na Biblioteca Local.");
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
                self.error_dialog = Some(format!("RA-PORT-BUNDLE-EXPORT-001\nNão foi possível preparar o pacote. Nenhum arquivo foi gravado.\n{error:#}"));
                return;
            }
        };
        let default_name = format!("RunnerAuto-Ports-{}.json", Local::now().format("%Y%m%d-%H%M%S"));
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
                destination.file_name().and_then(|v| v.to_str()).unwrap_or("RunnerAuto-Ports.json"),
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
                self.status = i18n::ui_message(self.locale, "{count} port(s) exported to {path}.", &[("count", &bundle.ports.len().to_string()), ("path", &destination.display().to_string())]);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{count} port(s) exported to {path}.", &[("count", &bundle.ports.len().to_string()), ("path", &destination.display().to_string())]));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PORT-BUNDLE-EXPORT-002\nFalha ao gravar o pacote JSON. As instalações não foram alteradas.\n{error:#}")),
        }
    }

    fn resolve_port_bundle_target(&self, entry: &PortBundleEntry) -> Result<Option<PresetTarget>> {
        let mut matches = Vec::new();
        for record in &self.config.installations {
            if record.version != entry.release_version || record.gpu != entry.gpu { continue; }
            let target = PresetTarget::LarpInstallation(record.id.clone());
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
            let target = PresetTarget::ExternalEngine(record.path.clone());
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
            .set_title(self.tr("Importar pacote de ports", "Import ports package", "Importar paquete de ports"))
            .add_filter(self.tr("Pacote JSON do RunnerAuto", "RunnerAuto JSON package", "Paquete JSON de RunnerAuto"), &["json"])
            .pick_file() else {
                self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Import cancelled. No settings were changed."));
                return;
            };
        let parsed = (|| -> Result<PendingPortBundleImport> {
            let metadata = fs::metadata(&source).with_context(|| format!("Não foi possível acessar {}", source.display()))?;
            if metadata.len() as usize > port_bundle::MAX_BUNDLE_BYTES {
                bail!("O arquivo excede o limite de {} MB.", port_bundle::MAX_BUNDLE_BYTES / 1024 / 1024);
            }
            // Limita também a leitura efetiva, não apenas o metadata inicial (que pode mudar
            // entre a checagem e a abertura do arquivo).
            let mut bytes = Vec::with_capacity(metadata.len().min(port_bundle::MAX_BUNDLE_BYTES as u64) as usize);
            let mut limited_reader = File::open(&source)
                .with_context(|| format!("Não foi possível abrir {}", source.display()))?
                .take(port_bundle::MAX_BUNDLE_BYTES as u64 + 1);
            limited_reader.read_to_end(&mut bytes)
                .with_context(|| format!("Não foi possível ler {}", source.display()))?;
            if bytes.len() > port_bundle::MAX_BUNDLE_BYTES {
                bail!("O arquivo excede o limite de {} MB.", port_bundle::MAX_BUNDLE_BYTES / 1024 / 1024);
            }
            let bundle = PortBundle::decode(&bytes)?;
            let mut matched = Vec::new();
            let mut unmatched = Vec::new();
            for entry in &bundle.ports {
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
            Ok(PendingPortBundleImport { source, bundle, matched, unmatched })
        })();
        match parsed {
            Ok(pending) => {
                let applicable = pending.matched.iter().filter(|(entry, _)| entry.preset.is_some()).count();
                self.port_bundle_import_dialog = Some(pending);
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Package validated. Settings available to import: {count}.", &[("count", &applicable.to_string())]));
            }
            Err(error) => self.error_dialog = Some(format!("RA-PORT-BUNDLE-IMPORT-001\nO pacote foi recusado na pré-validação. Nenhuma instalação foi modificada.\n{error:#}")),
        }
    }

    fn apply_port_bundle_import(&mut self, pending: &PendingPortBundleImport) -> Result<String> {
        // Alguns adaptadores externos (MiniXS, VODKA, Sherex e JAXE) guardam um único
        // perfil no settings.json/perfil do RunnerAuto, compartilhado por todas as instalações
        // e GPUs daquele projeto. Não aplicar duas variantes diferentes em sequência.
        let mut shared_external_payloads: HashMap<String, serde_json::Value> = HashMap::new();
        let mut operations = Vec::new();
        for (entry, target) in &pending.matched {
            let Some(preset) = entry.preset.clone() else { continue; };
            if matches!(target, PresetTarget::ExternalEngine(_)) {
                if let Some(previous_payload) = shared_external_payloads.get(&entry.id) {
                    if previous_payload != &preset.payload {
                        bail!(
                            "O pacote contém configurações divergentes para variantes do mesmo projeto ({}). Como este adaptador usa um perfil compartilhado entre GPUs/instalações, importe uma única variante ou exporte valores idênticos.",
                            entry.name
                        );
                    }
                    // Configuração idêntica já representada por outra GPU/release do mesmo
                    // projeto: uma única gravação mantém o perfil compartilhado consistente.
                    continue;
                }
                shared_external_payloads.insert(entry.id.clone(), preset.payload.clone());
            }
            operations.push((target.clone(), preset));
        }
        if operations.is_empty() {
            return Ok("Nenhuma configuração foi aplicada. Os ports presentes no pacote mantêm as opções no runtime próprio ou não possuem correspondência instalada desta release/GPU.".to_string());
        }
        if self.working || self.game_workload_active() {
            bail!("Feche o jogo e aguarde outras operações antes de importar configurações.");
        }

        // Reconfirma a correspondência de cada instalação depois da prévia, pois a pasta pode
        // ter sido removida/trocada externamente enquanto o diálogo estava aberto.
        for (entry, target) in &pending.matched {
            let live_target = self.resolve_port_bundle_target(entry)?;
            let same_target = match (target, live_target.as_ref()) {
                (PresetTarget::LarpInstallation(left), Some(PresetTarget::LarpInstallation(right))) => left == right,
                (PresetTarget::ExternalEngine(left), Some(PresetTarget::ExternalEngine(right))) => left == right,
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
        for (target, _) in &operations {
            let path = match target {
                PresetTarget::LarpInstallation(id) => self.config.installations.iter()
                    .find(|record| &record.id == id)
                    .map(ops::settings_ini_path)
                    .ok_or_else(|| anyhow::anyhow!("Uma instalação LARP deixou de existir durante a importação."))?,
                PresetTarget::ExternalEngine(path) => {
                    let record = self.config.external_engine_installations.iter()
                        .find(|record| &record.path == path)
                        .ok_or_else(|| anyhow::anyhow!("Um port externo deixou de existir durante a importação."))?;
                    if record.project == HomeProjectCard::SherexAmd { sherex_profile::settings_path()? }
                    else { continue; }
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

        let count = operations.len();
        let native_only = pending.matched.iter().filter(|(entry, _)| entry.preset.is_none()).count();
        let missing = pending.unmatched.len();
        Ok(format!(
            "Pacote importado: {count} configuração(ões) aplicada(s) com preservação prévia dos dados existentes; {native_only} port(s) mantido(s) com configuração nativa; {missing} item(ns) sem correspondência foram ignorados."
        ))
    }

    /// Biblioteca de ports externos: runtimes CLI e scripts de execução direta independentes.
    /// Cabeçalho compacto da Biblioteca Local: título, pasta raiz e contador em uma única faixa.
    fn open_external_game_settings(&mut self, record: &ExternalEngineInstallation, return_screen: Screen) {
        self.external_settings_record = Some(record.clone());
        self.external_settings_return_screen = return_screen;
        self.external_settings_tab = 0;
        self.vodka_settings_filter.clear();
        self.settings_editor = None;
        self.screen = Screen::GameSettings;
    }

    fn jaxe_settings_path(&self, record: &ExternalEngineInstallation) -> PathBuf {
        storage_layout::engine_data(&self.config.install_root, record, self.gpu.vendor).join(SAVE_PROFILE).join("settings.ini")
    }

    fn draw_jaxe_native_settings(&mut self, ui: &mut egui::Ui, record: &ExternalEngineInstallation) {
        let mut console = self.config.jaxe_preset.console;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut console, JaxeProfile::SeriesS, "Series S");
            ui.selectable_value(&mut console, JaxeProfile::SeriesX, "Series X");
        });
        if console != self.config.jaxe_preset.console { self.config.jaxe_preset.console = console; save_config(&self.config); }
        let path = self.jaxe_settings_path(record);
        self.draw_shared_native_settings(ui, "JAXE", path, jaxe_catalog::entries());
    }

    fn minixs_settings_path(&self, record: &ExternalEngineInstallation) -> PathBuf {
        storage_layout::engine_data(&self.config.install_root, record, self.gpu.vendor).join(SAVE_PROFILE).join("settings.ini")
    }

    fn draw_minixs_native_settings(&mut self, ui: &mut egui::Ui, record: &ExternalEngineInstallation) {
        let mut console = self.config.minixs_preset.console;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut console, EngineConsoleMode::SeriesS, "Series S");
            ui.selectable_value(&mut console, EngineConsoleMode::SeriesX, "Series X");
        });
        if console != self.config.minixs_preset.console { self.config.minixs_preset.console = console; save_config(&self.config); }
        let path = self.minixs_settings_path(record);
        self.draw_shared_native_settings(ui, "MiniXS", path, minixs_catalog::entries());
    }

    fn draw_shared_native_settings(&mut self, ui: &mut egui::Ui, engine: &str, path: PathBuf, entries: Vec<native_catalog::Entry>) {
        let pal = self.pal;
        let project = match engine { "JAXE" => HomeProjectCard::Jaxe, "MiniXS" => HomeProjectCard::MiniXs, "KOVAK" => HomeProjectCard::ProjectKovak, "SHADDER" => HomeProjectCard::Shadder, _ => HomeProjectCard::SherexAmd };
        let gpu = self.external_settings_record.as_ref().and_then(external_engine_record_gpu).unwrap_or(self.gpu.vendor);
        let caps = self.caps_for(gpu);
        let groups: Vec<String> = native_catalog::GROUPS.iter().map(|name| self.tr_source(name)).collect();
        let filter_hint = self.tr_source("FILTER OPTIONS IN THIS TAB");
        let options_label = self.tr_source("Options");
        let experimental_notice = self.tr_source("Experimental: the effect on the host is not confirmed by the project.");
        ui.add_space(style::SP_MD);
        egui::ScrollArea::horizontal().id_salt((engine, "category-tabs")).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| { for (i, name) in groups.iter().enumerate() {
                let count = entries.iter().filter(|s| s.tab == i).count();
                if style::nav_tab_accent(ui, &pal, &format!("{} · {:02}", name, count), Icon::None, self.external_settings_tab == i).clicked() { self.external_settings_tab = i; }
            }});
        });
        let tab = self.external_settings_tab.min(groups.len()-1);
        ui.add_space(style::SP_MD);
        style::text_input(ui, &pal, &mut self.vodka_settings_filter, 320.0, &filter_hint);
        let needle = self.vodka_settings_filter.trim().to_lowercase();
        ui.add_space(style::SP_LG);
        ui.label(style::caps_accent(&pal, &format!("{} / {}", groups[tab], options_label)));
        if tab == 5 { ui.label(experimental_notice); }
        let original = match fs::read_to_string(&path) { Ok(t) => t, Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(e) => { ui.label(format!("{engine}: {e}")); return; } };
        let mut ini = ini::IniFile::parse(&original);
        let mut changed = false;
        ui.add_enabled_ui(!self.working && !self.game_workload_active(), |ui| {
            for s in entries.iter().filter(|s| s.tab == tab) {
                let label = i18n::translate_source(self.locale, s.label).unwrap_or_else(|| s.label.to_owned());
                if !needle.is_empty() && !s.key.contains(&needle) && !s.label.to_lowercase().contains(&needle) && !label.to_lowercase().contains(&needle) { continue; }
                let description = i18n::translate_description(self.locale, s.description);
                let section = s.section;
                let current = ini.get(s.key).unwrap_or_else(|| "default".into());
                let mut next = current.clone();
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let width = ui.available_width();
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width * 0.52);
                            ui.label(RichText::new(&label).font(style::sans(14.0)).color(pal.success));
                            ui.label(RichText::new(s.key).font(style::mono(11.0)).color(pal.text_disabled));
                            if !description.is_empty() { ui.label(RichText::new(description).font(style::sans(12.0)).color(pal.text_secondary)); }
                            if let Some(var) = s.environment {
                                let message = match std::env::var_os(var) {
                                    Some(value) => self.tr_source("Environment variable set: {var} = {value}").replace("{var}", var).replace("{value}", &value.to_string_lossy()),
                                    None => self.tr_source("Environment variable not set: {var}").replace("{var}", var),
                                };
                                ui.label(RichText::new(message).color(pal.text_secondary));
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr_source("Auto / default"))];
                            let generator = ini.get("frame_generator").unwrap_or_else(|| "default".into());
                            options.extend(s.options.iter().filter(|&&v| external_quick::allows(project, s.key, v, &generator, caps)).map(|&c| {
                                style::SelectOption::new(c.to_string(), i18n::translate_option_value(self.locale, c))
                            }));
                            let selected_label = i18n::translate_option_value(self.locale, &current);
                            style::select_menu(ui, &pal, (engine, s.key), &mut next, &selected_label, &options, style::SELECT_WIDTH);
                        });
                    });
                });
                if next != current { if engine == "JAXE" && s.key == "display_mode" { ini.remove("borderless"); } if engine == "JAXE" && s.key == "borderless" { ini.remove("display_mode"); } ini.remove(s.persistence_key); if next != "default" { ini.set(s.persistence_key, &next, section); } external_quick::normalize(&mut ini, project, s.key, &next, caps); changed = true; }
                ui.add_space(style::SP_SM);
            }
        });
        if changed {
            let result = integrations::atomic_write(&path, ini.to_text().as_bytes()).and_then(|_| {
                if engine == "MiniXS" { integrations::atomic_write(&path.with_file_name("runnerauto-native-settings"), b"native") } else { Ok(()) }
            });
            match result { Ok(()) => { self.status = format!("{engine}: {}", self.tr_source("Native configuration saved.")); performance_profiles::invalidate(ui.ctx()); }, Err(e) => self.error_dialog = Some(format!("{engine}: {e:#}")) }
        }
    }

    fn draw_vodka_native_settings(&mut self, ui: &mut egui::Ui, record: &ExternalEngineInstallation) {
        let path = storage_layout::engine_data(&self.config.install_root, &record, self.gpu.vendor).join("7952987A").join("settings.ini");
        let marker = path.with_file_name("runnerauto-native-settings");
        let original = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => { ui.label(self.tr_source("Error reading settings.ini: {error}").replace("{error}", &e.to_string())); return; }
        };
        let mut ini = ini::IniFile::parse(&original);
        let mut changed = false;
        let mut console = self.config.vodka_preset.console;
        ui.label(self.tr_source("Console profile"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut console, EngineConsoleMode::SeriesS, "Series S");
            ui.selectable_value(&mut console, EngineConsoleMode::SeriesX, "Series X");
        });
        if console != self.config.vodka_preset.console {
            self.config.vodka_preset.console = console;
            save_config(&self.config);
        }
        ui.label(self.tr_source("Native catalog v0.7.6 — compatibility depends on version, GPU and runtimes. Values in English are original identifiers."));
        ui.label(self.tr_source("Installed version: {version}").replace("{version}", &record.version));
        let pal = self.pal;
        let groups: Vec<String> = native_catalog::GROUPS.iter().map(|name| self.tr_source(name)).collect();
        let filter_hint = self.tr_source("FILTER OPTIONS IN THIS TAB");
        let options_label = self.tr_source("Options");
        let experimental_notice = self.tr_source("Experimental: engine options have not been fully validated. Use defaults if you encounter issues.");
        let group_for = |key: &str, section: &str| -> usize { if section == "untested" { 5 } else if key.starts_with("upscaler") || key.starts_with("frame_generat") || key.starts_with("neural_") || key.starts_with("frame_warp") || matches!(key, "reflex" | "ray_reconstruction") { 1 } else if matches!(key, "texture_detail" | "draw_scale" | "crowd_density" | "traffic_density") { 2 } else if matches!(key, "depth_of_field" | "first_person" | "first_person_fov" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze" | "motion_blur") { 3 } else if key.starts_with("hdr") || matches!(key, "display_mode" | "frame_rate" | "gamma" | "panel_scale") { 0 } else { 4 } };
        let mut counts = [0usize; 6];
        counts[0] = 1;
        for &(key, section, _) in vodka_catalog::OPTIONS { counts[group_for(key, section)] += 1; }
        ui.add_space(style::SP_MD);
        egui::ScrollArea::horizontal().id_salt("vodka-category-tabs").auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in groups.iter().enumerate() {
                    if style::nav_tab_accent(ui, &pal, &format!("{} · {:02}", name, counts[i]), Icon::None, self.external_settings_tab == i).clicked() { self.external_settings_tab = i; }
                }
            });
        });
        let tab = self.external_settings_tab.min(groups.len() - 1);
        ui.add_space(style::SP_MD);
        style::text_input(ui, &pal, &mut self.vodka_settings_filter, 320.0, &filter_hint);
        let needle = self.vodka_settings_filter.trim().to_lowercase();
        ui.add_space(style::SP_LG);
        ui.label(style::caps_accent(&pal, &format!("{} / {}", groups[tab], options_label)));
        if tab == 5 { ui.label(style::body(&pal, &experimental_notice)); }
        let gpu = external_engine_record_gpu(record).unwrap_or(self.gpu.vendor);
        let enabled = !self.working && !self.game_workload_active();
        ui.add_enabled_ui(enabled, |ui| {
            if tab == 0 && (needle.is_empty() || "resolução resolution".contains(&needle)) {
                let resolution_path = path.with_file_name("runnerauto-resolution");
                let current = fs::read_to_string(&resolution_path).unwrap_or_default();
                let mut next = current.clone();
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(self.tr_source("Resolution")).font(style::sans(14.0)).color(pal.success));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut options = vec![style::SelectOption::new(String::new(), i18n::translate_option_value(self.locale, "auto"))];
                            options.extend(vodka_catalog::RESOLUTIONS.iter().map(|&v| style::SelectOption::new(v.to_string(), v)));
                            let selected_label = if current.is_empty() { i18n::translate_option_value(self.locale, "auto") } else { current.clone() };
                            style::select_menu(ui, &pal, "vodka_resolution", &mut next, &selected_label, &options, style::SELECT_WIDTH);
                        });
                    });
                });
                ui.add_space(style::SP_SM);
                if next != current {
                    if let Err(e) = integrations::atomic_write(&resolution_path, next.as_bytes()) { self.error_dialog = Some(format!("VODKA: {e:#}")); }
                }
            }
            for &(key, section, choices) in vodka_catalog::OPTIONS {
                if group_for(key, section) != tab { continue; }
                let raw_label = key.replace('_', " ");
                let label = self.tr_source(&raw_label);
                if !needle.is_empty() && !key.contains(&needle) && !raw_label.contains(&needle) && !label.to_lowercase().contains(&needle) { continue; }
                let current = ini.get(key).unwrap_or_else(|| "default".to_string());
                let mut next = current.clone();
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let width = ui.available_width();
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width * 0.52);
                            ui.label(RichText::new(&label).font(style::sans(14.0)).color(pal.success));
                            ui.label(RichText::new(key).font(style::mono(11.0)).color(pal.text_disabled));
                            ui.label(RichText::new(format!("settings.ini · [{}]", section)).font(style::sans(12.0)).color(pal.text_secondary));
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                            let mut options = vec![style::SelectOption::new("default".to_string(), self.tr_source("Auto / default"))];
                            let generator = ini.get("frame_generator").unwrap_or_else(|| "default".into());
                            let caps = self.caps_for(gpu);
                            for &value in choices {
                                let allowed = external_quick::allows(HomeProjectCard::Vodka, key, value, &generator, caps);
                                if !allowed && key != "frame_generation" { continue; }
                                if gpu != GpuVendor::Nvidia && (value == "dlss" || (matches!(key, "reflex" | "frame_warp" | "neural_rendering" | "ray_reconstruction") && value != "off")) { continue; }
                                let option = style::SelectOption::new(value.to_string(), i18n::translate_option_value(self.locale, value));
                                options.push(if allowed { option } else { option.unavailable(external_quick::vodka_fg_unavailable_reason(&generator, caps, self.locale)) });
                            }
                            let selected_label = i18n::translate_option_value(self.locale, &current);
                            let (response, _) = style::select_menu(ui, &pal, ("vodka_native", key), &mut next, &selected_label, &options, style::SELECT_WIDTH);
                            if key == "frame_generation" {
                                response.on_hover_text(self.tr_source("VODKA 0.7.6: native maximum 4x; FSR and XeSS on AMD, 2x. 8x is not available in this version."));
                            }
                        });
                    });
                });
                if next != current { external_quick::set(&mut ini, key, &next, section); external_quick::normalize(&mut ini, HomeProjectCard::Vodka, key, &next, self.caps_for(gpu)); changed = true; }
                ui.add_space(style::SP_SM);
            }
        });
        if changed {
            let result = integrations::atomic_write(&path, ini.to_text().as_bytes()).and_then(|_| integrations::atomic_write(&marker, b"native"));
            match result { Ok(()) => { self.status = format!("VODKA: {}", self.tr_source("Native configuration saved.")); performance_profiles::invalidate(ui.ctx()); }, Err(e) => self.error_dialog = Some(format!("VODKA: {e:#}")) }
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
        style::glow::update_group(ui.ctx(), ui.max_rect(), ui.layer_id());
        style::card_frame(&pal)
            .fill(pal.surface_raised)
            .inner_margin(egui::Margin::same(style::SUPPORT_OUTER_MARGIN))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if style::icon_button(ui, &pal, Icon::Back, self.tr("Voltar para Instalados", "Back to Installed", "Volver a Instalados"), true).clicked() {
                        back = true;
                    }
                    ui.label(style::caps_accent(&pal, self.tr("CONFIGURAÇÕES DO JOGO", "GAME SETTINGS", "CONFIGURACIÓN DEL JUEGO")));
                });
                ui.add_space(style::SP_MD);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(record.project.label()).font(style::sans_medium(24.0)).color(pal.success));
                        ui.label(RichText::new(format!("{} · {}", record.version, external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown).label()))
                            .font(style::mono(11.0)).color(pal.text_secondary));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let profile_kind = if record.project == HomeProjectCard::SherexAmd {
                            self.tr("PERFIL GERENCIADO", "MANAGED PROFILE", "PERFIL GESTIONADO")
                        } else {
                            self.tr("PERFIL NATIVO", "NATIVE PROFILE", "PERFIL NATIVO")
                        };
                        style::chip(ui, profile_kind, pal.success);
                    });
                });
                ui.add_space(style::SP_MD);
                if record.project == HomeProjectCard::Vodka {
                    self.draw_vodka_native_settings(ui, &record);
                } else if record.project == HomeProjectCard::Jaxe {
                    self.draw_jaxe_native_settings(ui, &record);
                } else if record.project == HomeProjectCard::MiniXs {
                    self.draw_minixs_native_settings(ui, &record);
                } else {
                    let mut console = self.config.engine_console(record.project);
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut console, EngineConsoleMode::SeriesS, "Series S");
                        ui.selectable_value(&mut console, EngineConsoleMode::SeriesX, "Series X");
                    });
                    if console != self.config.engine_console(record.project) {
                        self.config.set_engine_console(record.project, console);
                        save_config(&self.config);
                    }
                    let entries = match record.project {
                        HomeProjectCard::ProjectKovak => kovak_catalog::entries(),
                        HomeProjectCard::Shadder => shadder_catalog::entries(),
                        HomeProjectCard::SherexAmd => sherex_catalog::entries(),
                        _ => Vec::new(),
                    };
                    match external_quick::settings_path(&self.config.install_root, &record, self.gpu.vendor) {
                        Ok(path) => self.draw_shared_native_settings(ui, match record.project { HomeProjectCard::ProjectKovak => "KOVAK", HomeProjectCard::Shadder => "SHADDER", _ => "Sherex AMD" }, path, entries),
                        Err(error) => { ui.label(format!("{error:#}")); }
                    }
                }
                ui.add_space(style::SP_MD);
                ui.horizontal_wrapped(|ui| {
                    if style::button_dense(ui, &pal, self.tr("VER ARQUIVOS DE CONFIGURAÇÃO (PASTA)", "VIEW CONFIGURATION FILES (FOLDER)", "VER ARCHIVOS DE CONFIGURACIÓN (CARPETA)"), BtnKind::Primary, Icon::Gear, !self.working && !self.game_workload_active()).clicked() {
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
                self.status = format!("Pasta real de configuração de {} aberta. Nenhum launcher externo foi iniciado.", record.project.label());
            }
        }
    }

    fn draw_installed_header(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut visible_engines = self.config.external_engine_installations.iter()
            .filter(|record| external_engine_installation_files_exist(record))
            .cloned().collect::<Vec<_>>();
        dedupe_library_engine_records(&mut visible_engines, self.config.active_engine_path.as_deref());
        let installed_count = self.config.installations.len() + visible_engines.len();
        let current = self.config.game_root_dir.as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| self.tr("Não configurada", "Not configured", "No configurada").to_string());

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_SM;
            ui.label(style::caps(&pal, self.tr("Biblioteca local", "Local library", "Biblioteca local")));
            ui.separator();
            ui.label(RichText::new(self.tr("PASTA RAIZ DO JOGO", "GAME ROOT FOLDER", "CARPETA RAÍZ DEL JUEGO"))
                .font(style::mono(9.5)).color(pal.text_secondary));

            // Reserva espaço para o botão e a contagem; o caminho ocupa o restante e é truncado.
            let path_width = (ui.available_width() - 174.0).max(72.0);
            ui.add_sized(
                egui::vec2(path_width, 20.0),
                egui::Label::new(
                    RichText::new(current)
                        .font(style::mono(10.0))
                        .color(if self.config.game_root_dir.is_some() { pal.text_primary } else { pal.warning }),
                ).truncate(),
            );

            if style::button_dense(
                ui,
                &pal,
                self.tr("DEFINIR PASTA", "SET FOLDER", "DEFINIR CARPETA"),
                BtnKind::Secondary,
                Icon::Folder,
                !self.working && !self.game_workload_active(),
            ).clicked() {
                let title = self.tr(
                    "Selecione a pasta que contém game_scarlett_master.exe",
                    "Select the folder containing game_scarlett_master.exe",
                    "Seleccione la carpeta que contiene game_scarlett_master.exe",
                );
                if let Some(folder) = pick_game_folder_dialog(title, self.config.game_root_dir.as_deref()) {
                    self.set_global_game_root(folder);
                } else {
                    self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Selection cancelled. Current settings were kept."));
                }
            }
            ui.label(RichText::new(format!("{:02}", installed_count))
                .font(style::mono(10.5)).color(pal.text_disabled));
        });
    }

    fn draw_installed(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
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
        if self.config.installations.is_empty() && self.config.external_engine_installations.is_empty() {
            ui.add_space(96.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(self.tr("Nenhuma instalação", "No installations", "Ninguna instalación")).font(style::sans(14.0)).color(pal.text_secondary));
                ui.label(RichText::new(self.tr("Projetos e motores instalados aparecem aqui.", "Installed projects and engines appear here.", "Los proyectos y motores instalados aparecen aquí.")).font(style::sans(14.0)).color(pal.text_disabled));
                ui.add_space(style::SP_LG);
                if style::button(ui, &pal, self.tr("Ir para o catálogo", "Go to Catalog", "Ir al Catálogo"), BtnKind::Secondary, Icon::None, true).clicked() {
                    self.screen = Screen::Home;
                }
            });
            return;
        }

        if self.page_needs_panel() {
            style::card_frame(&pal)
                .inner_margin(egui::Margin::symmetric(style::SP_MD, style::SP_XS + 2.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.draw_installed_header(ui);
                });
        } else {
            self.draw_installed_header(ui);
        }
        ui.add_space(style::SP_MD);

        let records = self.config.installations.clone();
        let mut selectable_engine_records = self.config.external_engine_installations.iter()
            .filter(|record| external_engine_installation_files_exist(record))
            .cloned().collect::<Vec<_>>();
        dedupe_library_engine_records(&mut selectable_engine_records, self.config.active_engine_path.as_deref());
        let mut selectable_keys = records.iter().map(|record| local_larp_selection_key(&record.id)).collect::<HashSet<_>>();
        selectable_keys.extend(selectable_engine_records.iter().map(external_engine_selection_key));
        self.selected_port_keys.retain(|key| selectable_keys.contains(key));
        let idle = !self.working && !self.game_workload_active();
        ui.add_space(style::SP_XS);
        style::card_frame(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(style::caps_accent(&pal, self.tr("Presets portáteis", "Portable presets", "Presets portables")));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} / {}", self.selected_port_keys.len(), selectable_keys.len())).font(style::mono(12.0)).color(pal.accent));
                });
            });
            ui.add(egui::Label::new(style::body(&pal, self.tr(
                "Selecione os ports abaixo para exportar seus presets em JSON. Importe o arquivo para restaurar configurações compatíveis em outro PC. Saves e executáveis não são incluídos.",
                "Select ports below to export their presets as JSON. Import the file to restore compatible settings on another PC. Saves and executables are excluded.",
                "Seleccione los ports para exportar sus presets en JSON. Importe el archivo para restaurar ajustes compatibles en otro PC. No incluye partidas ni ejecutables."
            ))).wrap());
            ui.add_space(style::SP_XS);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if style::button_dense(ui, &pal, self.tr("Selecionar todos", "Select all", "Seleccionar todos"), BtnKind::Secondary, Icon::Check, !selectable_keys.is_empty()).clicked() {
                    self.selected_port_keys = selectable_keys.clone();
                }
                if style::button_dense(ui, &pal, self.tr("Limpar seleção", "Clear selection", "Limpiar selección"), BtnKind::Ghost, Icon::Close, !self.selected_port_keys.is_empty()).clicked() {
                    self.selected_port_keys.clear();
                }
                if style::button_dense(ui, &pal, self.tr("Exportar JSON", "Export JSON", "Exportar JSON"), BtnKind::Success, Icon::Save, !self.selected_port_keys.is_empty() && idle).clicked() {
                    self.export_selected_ports_json();
                }
                if style::button_dense(ui, &pal, self.tr("Importar JSON", "Import JSON", "Importar JSON"), BtnKind::Secondary, Icon::Folder, idle).clicked() {
                    self.choose_port_bundle_import_file();
                }
            });
        });
        ui.add_space(style::SP_SM);
        if !idle && !records.is_empty() {
            ui.label(RichText::new(self.tr(
                "Ações bloqueadas enquanto o jogo ou outra operação estiver em andamento. Use PARAR no topo para liberar a troca de projeto.",
                "Actions are paused while a game or another operation is running. Use STOP at the top to allow switching projects.",
                "Las acciones están pausadas mientras se ejecuta el juego u otra operación. Use DETENER arriba para poder cambiar de proyecto.",
            )).font(style::sans(11.0)).color(pal.text_disabled));
            ui.add_space(style::SP_XS);
        }
        let mut open_settings: Option<String> = None;
        let mut launch_internal: Option<String> = None;
        let mut export_preset: Option<PresetTarget> = None;
        let mut import_preset: Option<PresetTarget> = None;
        for (index, record) in records.iter().enumerate() {
            let latest = self.latest_for_install(record);
            let update_available = latest.as_ref().map(|r| r.version() != record.version).unwrap_or(false);
            let is_active = self.is_local_card_active(index);
            let saves = self.has_saves.get(&record.id).copied().unwrap_or(false);

            let state_stroke = Some(Stroke::new(
                1.0_f32,
                if self.highlight_game_folder && is_active { pal.success }
                else if is_active { pal.border_visible }
                else { pal.border },
            ));
            let mut card = style::card_frame(&pal)
                .inner_margin(egui::Margin::symmetric(style::SP_MD, style::SP_SM + 2.0));
            if let Some(stroke) = state_stroke {
                card = card.stroke(stroke);
            }
            let card = card
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let row_width = ui.available_width();
                    ui.horizontal(|ui| {
                        // Garante que a linha ocupe a largura toda; assim a versão encosta no limite direito.
                        ui.set_min_width(row_width);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let selection_key = local_larp_selection_key(&record.id);
                                let mut selected = self.selected_port_keys.contains(&selection_key);
                                if ui.checkbox(&mut selected, "").on_hover_text(self.tr("Incluir este port no pacote JSON", "Include this port in the JSON bundle", "Incluir este port en el paquete JSON")).changed() {
                                    if selected { self.selected_port_keys.insert(selection_key.clone()); }
                                    else { self.selected_port_keys.remove(&selection_key); }
                                }
                                ui.label(RichText::new(record.project.label()).font(style::sans_medium(18.0)).color(pal.text_display));
                                if has_verified_integrity(&record.path) {
                                    home_panels::integrity_hint(ui, &pal, self.tr("SHA-256 verificado", "SHA-256 verified", "SHA-256 verificado"), self.tr("O pacote oficial foi verificado antes da extração. Isso não monitora alterações posteriores nos arquivos locais.", "The official package was verified before extraction. This does not monitor later changes to local files.", "El paquete oficial se verificó antes de la extracción. Esto no supervisa cambios posteriores en los archivos locales."));
                                }
                                if style::icon_button(ui, &pal, Icon::Gear, self.tr("Configurações do jogo (settings.ini)", "Game settings (settings.ini)", "Configuración del juego (settings.ini)"), true).clicked() {
                                    open_settings = Some(record.id.clone());
                                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Opened: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Game settings")), ("project", &record.project.label())]));
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                channel_badge(ui, &pal, self.locale, record.project.channel());
                                if is_active { style::chip_dense(ui, self.tr("Ativo", "Active", "Activo"), pal.text_display); }
                                if update_available { style::chip_dense(ui, self.tr("Update disponível", "Update available", "Actualización disponible"), pal.warning); }
                                if record.game_dir.is_none() { style::chip_dense(ui, self.tr("Jogo não configurado", "Game not configured", "Juego no configurado"), pal.text_disabled); }
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                            style::hero_right(ui, &pal, &record.version, 24.0, 220.0);
                        });
                    });
                    ui.add_space(2.0);
                    // ID e Plataforma dividem a mesma linha; as demais usam a largura toda.
                    let platform_text = format!("{} / {}", record.platform.label(), record.gpu.label()).to_uppercase();
                    ui.columns(2, |cols| {
                        style::stat_row_tight(&mut cols[0], &pal, self.tr("ID", "ID", "ID"), &record.id, pal.text_secondary, true);
                        style::stat_row_tight(&mut cols[1], &pal, self.tr("Plataforma", "Platform", "Plataforma"), &platform_text, pal.text_primary, true);
                    });
                    style::stat_row_tight(ui, &pal, self.tr("Instalado em", "Installed on", "Instalado en"), &record.installed_at, pal.text_primary, true);
                    style::stat_row_tight(ui, &pal, self.tr("Pasta", "Folder", "Carpeta"), &record.path.display().to_string(), pal.text_primary, true);
                    match &record.game_dir {
                        Some(dir) => style::stat_row_tight(ui, &pal, self.tr("Jogo", "Game", "Juego"), &dir.display().to_string(), pal.text_primary, false),
                        None => style::stat_row_tight(ui, &pal, self.tr("Jogo", "Game", "Juego"), self.tr("NÃO CONFIGURADO", "NOT CONFIGURED", "NO CONFIGURADO"), pal.text_disabled, false),
                    }
                    ui.label(RichText::new(self.tr(
                        "O RunnerAuto não hospeda nem distribui os arquivos originais do jogo.",
                        "RunnerAuto does not host or distribute original game files.",
                        "RunnerAuto no aloja ni distribuye los archivos originales del juego."
                    )).font(style::sans(10.5)).color(pal.text_disabled));
                    ui.add_space(style::SP_XS);

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        if update_available {
                            if style::button_dense(ui, &pal, self.tr("Atualizar agora", "Update now", "Actualizar ahora"), BtnKind::Success, Icon::Download, !self.working).clicked() {
                                if let Some(option) = latest.clone() {
                                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Update")), ("project", &record.project.label())]));
                                    self.start_install(option, true);
                                }
                            }
                        }
                        let (action_label, action_enabled) = self.local_card_action(record, index);
                        let action_display = match action_label {
                            "USAR" => self.tr("USAR", "USE", "USAR"),
                            "JOGAR" => self.tr("JOGAR", "PLAY", "JUGAR"),
                            "EXECUTANDO" => self.tr("EXECUTANDO", "RUNNING", "EN EJECUCIÓN"),
                            "EM USO" => self.tr("EM USO", "IN USE", "EN USO"),
                            _ => action_label,
                        };
                        if style::button_dense(ui, &pal, action_display, BtnKind::Success, if action_label == "JOGAR" { Icon::Play } else { Icon::Check }, action_enabled)
                            .on_hover_text(match action_label {
                                "USAR" => self.tr("Define este port como ativo na Biblioteca Local.", "Sets this port as the active entry in the Local Library.", "Define este port como la entrada activa de la Biblioteca local."),
                                "JOGAR" => self.tr("Inicia o port selecionado pelo launcher configurado.", "Starts the selected port through the configured launcher.", "Inicia el port seleccionado mediante el launcher configurado."),
                                "EXECUTANDO" => self.tr("O runtime está inicializando o jogo.", "The runtime is starting the game.", "El runtime está iniciando el juego."),
                                _ => self.tr("O processo do jogo está ativo.", "The game process is active.", "El proceso del juego está activo."),
                            }).clicked() {
                            if is_active {
                                launch_internal = Some(record.id.clone());
                                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", &record.project.label())]));
                            } else {
                                self.config.active_id = Some(record.id.clone());
                                self.config.active_engine_path = None;
                                // Sem sessão em andamento (USAR só fica habilitado ocioso): descarta uma chave de
                                // sessão antiga para que EM USO/EXECUTANDO nunca apareça no cartão errado.
                                self.active_game_session_key = None;
                                self.selected_home_project = match record.project {
                                    ProjectKind::LarpAmd => HomeProjectCard::LarpAmd,
                                    ProjectKind::LarpCity => HomeProjectCard::LarpCity,
                                    ProjectKind::LarpNeo => HomeProjectCard::LarpNeo,
                                };
                                save_config(&self.config);
                                self.status = i18n::ui_message(self.locale, "{project} is now the active port.", &[("project", record.project.label())]);
                                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} is now the active port.", &[("project", record.project.label())]));
                            }
                        }
                        if style::button_dense(ui, &pal, self.tr("Pasta do Game", "Game folder", "Carpeta del Game"), if self.highlight_game_folder && is_active { BtnKind::Success } else { BtnKind::Secondary }, Icon::Folder, idle).clicked() {
                            self.highlight_game_folder = false;
                            let title = self.tr("Selecione a pasta que contém game_scarlett_master.exe", "Select the folder containing game_scarlett_master.exe", "Seleccione la carpeta que contiene game_scarlett_master.exe");
                            let previous_folder = record.game_dir.as_deref().or(self.config.game_root_dir.as_deref());
                            if let Some(folder) = pick_game_folder_dialog(title, previous_folder) {
                                self.start_configure(index, folder);
                            } else {
                                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Game folder")), ("project", &record.project.label())]));
                            }
                        }
                        if style::button_dense(ui, &pal, self.tr("Abrir pasta", "Open folder", "Abrir carpeta"), BtnKind::Secondary, Icon::External, true)
                            .on_hover_text(self.tr("Abre a pasta do projeto no explorador de arquivos.", "Opens the project folder in the file explorer.", "Abre la carpeta del proyecto en el explorador de archivos."))
                            .clicked()
                        {
                            if let Err(error) = open_folder(&record.path) {
                                self.notifications.push(NotificationKind::Error, i18n::ui_message(self.locale, "Could not open the project folder: {error}", &[("error", &format!("{error:#}"))]));
                            }
                        }
                        if self.highlight_game_folder && is_active {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(90));
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new(self.tr("Configure a pasta do game para iniciar este port.", "Set the game folder to launch this port.", "Configure la carpeta del juego para iniciar este port.")).font(style::sans(10.5)).color(pal.warning));
                            });
                        }
                        let preset_target = PresetTarget::LarpInstallation(record.id.clone());
                        let preset_popup_id = ui.make_persistent_id(("port-preset-actions", &record.id));
                        let preset_button = style::button_dense(ui, &pal, self.tr("PRESET", "PRESET", "PRESET"), BtnKind::Secondary, Icon::Save, idle);
                        if preset_button.clicked() { ui.memory_mut(|memory| memory.toggle_popup(preset_popup_id)); }
                        egui::popup::popup_below_widget(ui, preset_popup_id, &preset_button, egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui: &mut egui::Ui| {
                            ui.set_min_width(210.0);
                            if ui.button(self.tr("Exportar preset JSON", "Export preset JSON", "Exportar preset JSON")).clicked() {
                                export_preset = Some(preset_target.clone()); ui.memory_mut(|memory| memory.close_popup());
                            }
                            if ui.button(self.tr("Importar preset JSON", "Import preset JSON", "Importar preset JSON")).clicked() {
                                import_preset = Some(preset_target.clone()); ui.memory_mut(|memory| memory.close_popup());
                            }
                        });
                        if style::button_dense(ui, &pal, self.tr("Abrir pasta preset", "Open preset folder", "Abrir carpeta de presets"), BtnKind::Secondary, Icon::Folder, true)
                            .on_hover_text(self.tr("Abre a pasta de presets JSON do RunnerAuto para este projeto.", "Opens this project's RunnerAuto JSON preset folder.", "Abre la carpeta de presets JSON de RunnerAuto para este proyecto."))
                            .clicked()
                        {
                            let project_id = match record.project {
                                ProjectKind::LarpCity => "larpcity-larp",
                                ProjectKind::LarpNeo => "larpcity-neo",
                                ProjectKind::LarpAmd => "iceboerg00-larp-amd",
                            };
                            self.open_port_preset_folder(project_id);
                        }
                        let save_popup_id = ui.make_persistent_id(("save-actions", &record.id));
                        let save_button = style::button_dense(ui, &pal, self.tr("SALVAR", "SAVE", "GUARDAR"), BtnKind::Secondary, Icon::Save, true);
                        if save_button.clicked() {
                            ui.memory_mut(|memory| memory.toggle_popup(save_popup_id));
                        }
                        let mut export_save = false;
                        let mut import_save = false;
                        egui::popup::popup_below_widget(
                            ui,
                            save_popup_id,
                            &save_button,
                            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
                            |ui: &mut egui::Ui| {
                                ui.set_min_width(188.0);
                                if ui.add_enabled(idle && saves, egui::Button::new(self.tr("Exportar save", "Export save", "Exportar partida"))).clicked() {
                                    export_save = true;
                                    ui.memory_mut(|memory| memory.close_popup());
                                }
                                if ui.add_enabled(idle, egui::Button::new(self.tr("Importar save", "Import save", "Importar partida"))).clicked() {
                                    import_save = true;
                                    ui.memory_mut(|memory| memory.close_popup());
                                }
                            },
                        );
                        if export_save {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title(self.tr("Escolha onde salvar a cópia do save", "Choose where to save the save copy", "Elija dónde guardar la copia de la partida")).pick_folder() {
                                self.start_export_save(index, folder);
                            } else {
                                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Export save")), ("project", &record.project.label())]));
                            }
                        }
                        if import_save {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title(self.tr("Selecione a pasta do save (saves / storage) ou a pasta data", "Select the save folder (saves / storage) or the data folder", "Seleccione la carpeta de la partida (saves / storage) o la carpeta data")).pick_folder() {
                                self.import_dialog = Some((record.id.clone(), folder));
                            } else {
                                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Import save")), ("project", &record.project.label())]));
                            }
                        }
                        if style::button_dense(ui, &pal, self.tr("Cache", "Cache", "Caché"), BtnKind::Secondary, Icon::Trash, idle).clicked() {
                            self.open_cache_dialog(&record.id);
                        }
                        if style::button_dense(ui, &pal, self.tr("Desinstalar", "Uninstall", "Desinstalar"), BtnKind::Danger, Icon::Trash, idle).clicked() {
                            self.uninstall_dialog = Some(record.id.clone());
                            self.preserve_save_on_uninstall = true;
                            self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Confirmation opened: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Uninstall")), ("project", &record.project.label())]));
                        }
                    });
                });
            if is_active {
                let r = card.response.rect;
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + 12.0), egui::pos2(r.left() + 2.0, r.bottom() - 12.0)), Rounding::ZERO, pal.text_display);
            }
            ui.add_space(style::SP_SM);
        }
        if let Some(target) = export_preset.take() { self.export_preset_with_dialog(target); }
        if let Some(target) = import_preset.take() { self.choose_preset_import_file(target); }
        if let Some(id) = launch_internal {
            self.config.active_id = Some(id.clone());
            self.config.active_engine_path = None;
            if let Some(record) = self.config.installations.iter().find(|record| record.id == id) {
                self.selected_home_project = match record.project {
                    ProjectKind::LarpAmd => HomeProjectCard::LarpAmd,
                    ProjectKind::LarpCity => HomeProjectCard::LarpCity,
                    ProjectKind::LarpNeo => HomeProjectCard::LarpNeo,
                };
            }
            save_config(&self.config);
            self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", "LARP")]));
            self.request_play();
        }
        let previous_engine_records = self.config.external_engine_installations.len();
        dedupe_external_engine_installations(&mut self.config.external_engine_installations, self.config.active_engine_path.as_deref());
        if self.config.external_engine_installations.len() != previous_engine_records {
            save_config(&self.config);
            self.disk = None;
            self.disk_dirty = true;
        }
        let mut engine_records = self.config.external_engine_installations.iter()
            .filter(|record| external_engine_installation_files_exist(record))
            .cloned().collect::<Vec<_>>();
        dedupe_library_engine_records(&mut engine_records, self.config.active_engine_path.as_deref());
        engine_records.sort_by(|a, b| a.installed_at.cmp(&b.installed_at));
        let mut open_engine_uninstall: Option<PathBuf> = None;
        let mut export_engine_preset: Option<PresetTarget> = None;
        let mut import_engine_preset: Option<PresetTarget> = None;
        if !engine_records.is_empty() {
            ui.add_space(style::SP_LG);
            ui.label(style::caps(&pal, self.tr("Ports instalados", "Installed ports", "Ports instalados")));
            ui.add_space(style::SP_SM);
            let mut activate_engine: Option<ExternalEngineInstallation> = None;
            let mut choose_engine_game_folder: Option<PathBuf> = None;
            let mut open_engine_cache: Option<ExternalEngineInstallation> = None;
            let mut import_engine_save: Option<(String, PathBuf)> = None;
            let mut export_engine_save: Option<ExternalEngineInstallation> = None;
            let mut launch_minixs = false;
            let mut launch_vodka = false;
            let mut launch_sherex = false;
            let mut launch_jaxe = false;
            let mut launch_kovak = false;
            let mut launch_shadder = false;
            let mut open_native_options: Option<HomeProjectCard> = None;
            let mut choose_engine_game_executable: Option<PathBuf> = None;
            // Todos os ports instalados ficam visíveis na mesma lista, sem paginação/carrossel.
            for record in engine_records.iter().rev() {
                let gpu = external_engine_record_gpu(record).unwrap_or(GpuVendor::Unknown);
                let executable_exists = record.executable.is_file();
                let is_sherex = record.project == HomeProjectCard::SherexAmd;
                let is_jaxe = record.project == HomeProjectCard::Jaxe;
                let is_kovak = record.project == HomeProjectCard::ProjectKovak;
                let is_shadder = record.project == HomeProjectCard::Shadder;
                let is_native_launcher_engine = is_kovak || is_shadder;
                let game_path_mode = project_registry::get(record.project).map(|integration| integration.game_path_mode);
                let is_direct_exe_engine = game_path_mode == Some(project_registry::GamePathMode::Executable);
                let is_game_managed_engine = game_path_mode == Some(project_registry::GamePathMode::Directory);
                let active_engine = self.config.active_engine_path.as_ref() == Some(&record.path);
                let engine_key = external_engine_key(record);
                let engine_saves = self.has_saves.get(&engine_key).copied().unwrap_or(false);
                style::card_frame(&pal)
                    .stroke(Stroke::new(1.0_f32, if active_engine { pal.border_visible } else { pal.border }))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let selection_key = external_engine_selection_key(record);
                                    let mut selected = self.selected_port_keys.contains(&selection_key);
                                    if ui.checkbox(&mut selected, "").on_hover_text(self.tr("Incluir este port no pacote JSON", "Include this port in the JSON bundle", "Incluir este port en el paquete JSON")).changed() {
                                        if selected { self.selected_port_keys.insert(selection_key.clone()); }
                                        else { self.selected_port_keys.remove(&selection_key); }
                                    }
                                    ui.label(RichText::new(record.project.label()).font(style::sans_medium(18.0)).color(pal.text_display));
                                    if has_verified_integrity(&record.path) {
                                        home_panels::integrity_hint(ui, &pal, self.tr("SHA-256 verificado", "SHA-256 verified", "SHA-256 verificado"), self.tr("O pacote oficial foi verificado antes da extração. Isso não monitora alterações posteriores nos arquivos locais.", "The official package was verified before extraction. This does not monitor later changes to local files.", "El paquete oficial se verificó antes de la extracción. Esto no supervisa cambios posteriores en los archivos locales."));
                                    }
                                    let engine_kind = if is_native_launcher_engine { self.tr("Runtime nativo", "Native runtime", "Runtime nativo") } else if is_sherex { self.tr("Script direto", "Direct script", "Script directo") } else if is_jaxe { self.tr("CLI nativo", "Native CLI", "CLI nativo") } else { self.tr("Port CLI", "Port CLI", "CLI del port") };
                                    style::chip_dense(ui, engine_kind, pal.text_secondary);
                                    if active_engine { style::chip_dense(ui, self.tr("Ativo", "Active", "Activo"), pal.success); }
                                    if !executable_exists {
                                        style::chip_dense(ui, self.tr("Arquivos ausentes", "Files missing", "Archivos ausentes"), pal.warning);
                                    }
                                    if style::icon_button(ui, &pal, Icon::Gear,
                                        self.tr("Configurações do port", "Port settings", "Configuración del port"), idle).clicked()
                                    {
                                        if is_sherex {
                                            // Sherex segue o modelo do Larp AMD: presets editáveis diretamente no PERFIL da Home.
                                            self.selected_home_project = HomeProjectCard::SherexAmd;
                                            self.screen = Screen::Home;
                                        } else {
                                            self.open_external_game_settings(record, Screen::Installed);
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    style::chip_dense(ui, gpu.label(), if gpu == GpuVendor::Amd { pal.accent } else { pal.text_secondary });
                                    style::chip_dense(ui, self.tr("Windows x64", "Windows x64", "Windows x64"), pal.text_secondary);
                                    if (is_game_managed_engine && record.game_dir.is_none()) || (is_direct_exe_engine && record.game_executable.as_ref().map(|p| p.is_file()).unwrap_or(false) == false) {
                                        style::chip_dense(ui, self.tr("Jogo não configurado", "Game not configured", "Juego no configurado"), pal.warning);
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                style::hero(ui, &pal, &record.version, 22.0, 220.0);
                            });
                        });
                        ui.add_space(style::SP_XS);
                        style::stat_row_dense(ui, &pal, "GPU", gpu.label(), pal.text_primary, true);
                        style::stat_row_dense(ui, &pal, self.tr("Instalado em", "Installed on", "Instalado el"), &record.installed_at, pal.text_primary, true);
                        style::stat_row_dense(ui, &pal, self.tr("Pasta", "Folder", "Carpeta"), &record.path.display().to_string(), pal.text_primary, true);
                        style::stat_row_dense(ui, &pal, self.tr("Executável", "Executable", "Ejecutable"), &record.executable.file_name().unwrap_or_default().to_string_lossy(), if executable_exists { pal.text_primary } else { pal.warning }, true);
                        if is_game_managed_engine {
                            let game_label = record.game_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| self.tr("NÃO CONFIGURADO", "NOT CONFIGURED", "NO CONFIGURADO").to_string());
                            style::stat_row_last(ui, &pal, self.tr("Pasta do Game", "Game folder", "Carpeta del juego"), &game_label, if record.game_dir.is_some() { pal.text_primary } else { pal.warning });
                        } else if is_direct_exe_engine {
                            let game_label = record.game_executable.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| self.tr("NÃO CONFIGURADO", "NOT CONFIGURED", "NO CONFIGURADO").to_string());
                            style::stat_row_last(ui, &pal, self.tr("Executável do Game", "Game executable", "Ejecutable del juego"), &game_label, if record.game_executable.as_ref().map(|p| p.is_file()).unwrap_or(false) { pal.text_primary } else { pal.warning });
                        }
                        ui.label(RichText::new(self.tr(
                            "O RunnerAuto não hospeda nem distribui os arquivos originais do jogo.",
                            "RunnerAuto does not host or distribute original game files.",
                            "RunnerAuto no aloja ni distribuye los archivos originales del juego."
                        )).font(style::sans(10.5)).color(pal.text_disabled));
                        ui.add_space(style::SP_SM);
                        if !idle {
                            ui.label(RichText::new(self.tr("Ações bloqueadas enquanto o jogo ou outra operação estiver em andamento.", "Actions are paused while a game or another operation is running.", "Las acciones están pausadas mientras se ejecuta el juego u otra operación.")).font(style::sans(11.0)).color(pal.text_disabled));
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                            if record.project.is_external_engine() {
                                let engine_session_matches = self.active_game_session_key.as_deref() == Some(engine_key.as_str());
                                let engine_session_running = engine_session_matches && (
                                    self.game_launch_pending || self.stopping_game || self.game_stop_requested ||
                                    (self.game_process.is_some() && self.external_game_pid.is_none()) ||
                                    (self.external_game_pid.is_none() && self.game_launch_watch_until.map(|d| Instant::now() < d).unwrap_or(false))
                                );
                                let engine_session_in_use = engine_session_matches && self.external_game_pid.is_some() && !self.stopping_game;
                                let play_integrated = record.project.has_play_integration();
                                let project_gpu_compatible = gpu == GpuVendor::Unknown
                                    || project_registry::supports_gpu(record.project, gpu);
                                let action_label = if !project_gpu_compatible { "NÃO COMPATÍVEL" }
                                    else if !play_integrated && active_engine { "NÃO INTEGRADO" }
                                    else if engine_session_running { "EXECUTANDO" }
                                    else if engine_session_in_use { "EM USO" }
                                    else if active_engine { "JOGAR" } else { "USAR" };
                                let action_display = match action_label {
                                    "USAR" => self.tr("USAR", "USE", "USAR"),
                                    "JOGAR" => self.tr("JOGAR", "PLAY", "JUGAR"),
                                    "EXECUTANDO" => self.tr("EXECUTANDO", "RUNNING", "EN EJECUCIÓN"),
                                    "EM USO" => self.tr("EM USO", "IN USE", "EN USO"),
                                    "NÃO INTEGRADO" => self.tr("NÃO INTEGRADO", "NOT INTEGRATED", "NO INTEGRADO"),
                                    _ => self.tr("NÃO COMPATÍVEL", "NOT COMPATIBLE", "NO COMPATIBLE"),
                                };
                                let _game_ready = if is_native_launcher_engine {
                                    // Nenhum dos adaptadores externos ativos utiliza seleção por launcher.
                                    false
                                } else if is_game_managed_engine {
                                    resolve_engine_game_dir(record, self.config.game_root_dir.as_deref()).is_some()
                                } else {
                                    record.game_executable.as_ref().map(|path| path.is_file()).unwrap_or(false)
                                };
                                let action_enabled = idle && project_gpu_compatible && !engine_session_running
                                    && ((!active_engine && executable_exists) || (active_engine && play_integrated && executable_exists));
                                if style::button_dense(ui, &pal, action_display, BtnKind::Success,
                                    if action_label == "JOGAR" { Icon::Play } else { Icon::Check }, action_enabled)
                                    .on_hover_text(match action_label {
                                        "USAR" => self.tr("Define este port como o motor ativo da Biblioteca Local.", "Sets this port as the active engine in the Local Library.", "Define este port como el motor activo de la Biblioteca local."),
                                        "JOGAR" if is_kovak => self.tr("Inicia kovak.exe diretamente com o executável selecionado; não abre o launcher gráfico.", "Starts kovak.exe directly with the selected game executable; no graphical launcher is opened.", "Inicia kovak.exe directamente con el ejecutable seleccionado; no abre el launcher gráfico."),
                                        "JOGAR" if is_shadder => self.tr("Inicia shadder-v10-engine.exe diretamente; use F10 dentro do jogo para configurar o runtime.", "Starts shadder-v10-engine.exe directly; use F10 in-game to configure the runtime.", "Inicia shadder-v10-engine.exe directamente; usa F10 dentro del juego para configurar el runtime."),
                                        "JOGAR" => self.tr("Inicia o runtime do port diretamente pelo RunnerAuto.", "Starts the port runtime directly through RunnerAuto.", "Inicia el runtime del port directamente mediante RunnerAuto."),
                                        "EXECUTANDO" => self.tr("O runtime está inicializando o jogo.", "The runtime is starting the game.", "El runtime está iniciando el juego."),
                                        "NÃO INTEGRADO" => self.tr("Este CLI ainda não possui inicialização integrada no RunnerAuto.", "This CLI does not yet have launch integration in RunnerAuto.", "Este CLI todavía no tiene integración de inicio en RunnerAuto."),
                                        "NÃO COMPATÍVEL" => self.tr("Este projeto não é compatível com a GPU selecionada.", "This project is not compatible with the selected GPU.", "Este proyecto no es compatible con la GPU seleccionada."),
                                        _ => self.tr("O processo do jogo está ativo.", "The game process is active.", "El proceso del juego está activo."),
                                    }).clicked() {
                                    if active_engine {
                                        match record.project {
                                            HomeProjectCard::MiniXs => launch_minixs = true,
                                            HomeProjectCard::Vodka => launch_vodka = true,
                                            HomeProjectCard::SherexAmd => launch_sherex = true,
                                            HomeProjectCard::Jaxe => launch_jaxe = true,
                                            HomeProjectCard::ProjectKovak => launch_kovak = true,
                                            HomeProjectCard::Shadder => launch_shadder = true,
                                            _ => {}
                                        }
                                    } else {
                                        activate_engine = Some(record.clone());
                                    }
                                }
                            }
                            // O cartão não oferece mais botão para abrir launcher de terceiros.
                            if style::button_dense(ui, &pal, self.tr("Pasta do Game", "Game folder", "Carpeta del juego"), BtnKind::Secondary, Icon::Folder, idle).clicked() {
                                match project_registry::get(record.project).map(|integration| integration.game_path_mode) {
                                    Some(project_registry::GamePathMode::Directory) => choose_engine_game_folder = Some(record.path.clone()),
                                    Some(project_registry::GamePathMode::Executable) => choose_engine_game_executable = Some(record.path.clone()),
                                    Some(project_registry::GamePathMode::NativeLauncher) => open_native_options = Some(record.project),
                                    None => {}
                                }
                            }
                            if style::button_dense(ui, &pal, self.tr("Abrir pasta", "Open folder", "Abrir carpeta"), BtnKind::Secondary, Icon::External, true)
                                .on_hover_text(self.tr("Abre a pasta do projeto no explorador de arquivos.", "Opens the project folder in the file explorer.", "Abre la carpeta del proyecto en el explorador de archivos."))
                                .clicked()
                            {
                                if let Err(error) = open_folder(&record.path) {
                                    self.notifications.push(NotificationKind::Error, i18n::ui_message(self.locale, "Could not open the project folder: {error}", &[("error", &format!("{error:#}"))]));
                                }
                            }
                            let preset_target = PresetTarget::ExternalEngine(record.path.clone());
                            if !is_native_launcher_engine {
                                let preset_popup_id = ui.make_persistent_id(("engine-port-preset-actions", &engine_key));
                                let preset_button = style::button_dense(ui, &pal, self.tr("PRESET", "PRESET", "PRESET"), BtnKind::Secondary, Icon::Save, idle);
                                if preset_button.clicked() { ui.memory_mut(|memory| memory.toggle_popup(preset_popup_id)); }
                                egui::popup::popup_below_widget(ui, preset_popup_id, &preset_button, egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui: &mut egui::Ui| {
                                    ui.set_min_width(210.0);
                                    if ui.button(self.tr("Exportar preset JSON", "Export preset JSON", "Exportar preset JSON")).clicked() {
                                        export_engine_preset = Some(preset_target.clone()); ui.memory_mut(|memory| memory.close_popup());
                                    }
                                    if ui.button(self.tr("Importar preset JSON", "Import preset JSON", "Importar preset JSON")).clicked() {
                                        import_engine_preset = Some(preset_target.clone()); ui.memory_mut(|memory| memory.close_popup());
                                    }
                                });
                            }
                            let preset_folder_id = project_registry::get(record.project).map(|integration| integration.id).unwrap_or("external-engine");
                            if style::button_dense(ui, &pal, self.tr("Abrir pasta preset", "Open preset folder", "Abrir carpeta de presets"), BtnKind::Secondary, Icon::Folder, true)
                                .on_hover_text(self.tr("Abre a pasta de presets JSON do RunnerAuto para este projeto.", "Opens this project's RunnerAuto JSON preset folder.", "Abre la carpeta de presets JSON de RunnerAuto para este proyecto."))
                                .clicked()
                            {
                                self.open_port_preset_folder(preset_folder_id);
                            }
                            let engine_integration = project_registry::get(record.project);
                            let engine_save_supported = engine_integration.is_some_and(|integration| integration.supports_save_management);
                            let engine_cache_supported = engine_integration.is_some_and(|integration| integration.supports_cache_management);
                            if engine_save_supported {
                                let save_popup_id = ui.make_persistent_id(("engine-save-actions", &engine_key));
                                let save_button = style::button_dense(ui, &pal, self.tr("SALVAR", "SAVE", "GUARDAR"), BtnKind::Secondary, Icon::Save, idle);
                                if save_button.clicked() { ui.memory_mut(|memory| memory.toggle_popup(save_popup_id)); }
                                let mut export_save = false;
                                let mut import_save = false;
                                egui::popup::popup_below_widget(ui, save_popup_id, &save_button, egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui: &mut egui::Ui| {
                                    ui.set_min_width(188.0);
                                    if ui.add_enabled(idle && engine_saves, egui::Button::new(self.tr("Exportar save", "Export save", "Exportar partida"))).clicked() {
                                        export_save = true;
                                        ui.memory_mut(|memory| memory.close_popup());
                                    }
                                    if ui.add_enabled(idle, egui::Button::new(self.tr("Importar save", "Import save", "Importar partida"))).clicked() {
                                        import_save = true;
                                        ui.memory_mut(|memory| memory.close_popup());
                                    }
                                });
                                if export_save { export_engine_save = Some(record.clone()); }
                                if import_save {
                                    if let Some(folder) = rfd::FileDialog::new().set_title(self.tr("Selecione a pasta ou backup do save", "Select the save folder or backup", "Seleccione la carpeta o copia de seguridad")).pick_folder() {
                                        import_engine_save = Some((engine_key.clone(), folder));
                                    } else {
                                        self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Import save")), ("project", &record.project.label())]));
                                    }
                                }
                            }
                            if engine_cache_supported && style::button_dense(ui, &pal, self.tr("Cache", "Cache", "Caché"), BtnKind::Secondary, Icon::Database, idle).clicked() {
                                open_engine_cache = Some(record.clone());
                            }
                            if style::button_dense(ui, &pal, if record.linked { self.tr("Desvincular", "Unlink", "Desvincular") } else { self.tr("Desinstalar", "Uninstall", "Desinstalar") }, BtnKind::Danger, Icon::Trash, idle).clicked() {
                                open_engine_uninstall = Some(record.path.clone());
                                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Confirmation opened: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Remove")), ("project", &record.project.label())]));
                            }
                        });
                    });
                ui.add_space(style::SP_SM);
            }
            if let Some(record) = activate_engine {
                self.config.active_engine_path = Some(record.path.clone());
                self.config.active_id = None;
                self.active_game_session_key = None;
                self.selected_home_project = record.project;
                save_config(&self.config);
                self.notifications.push(NotificationKind::Success, i18n::ui_message(self.locale, "{project} is now the active port.", &[("project", record.project.label())]));
                self.status = if record.project == HomeProjectCard::Vodka {
                    "VODKA selecionado. O RunnerAuto inicia vodka.exe diretamente e aplica o preset documentado.".to_string()
                } else if record.project == HomeProjectCard::ProjectKovak {
                    "Project-Kovak ativo. O RunnerAuto inicia kovak.exe diretamente; configure a Pasta do Game na Biblioteca Local.".to_string()
                } else if record.project == HomeProjectCard::Shadder {
                    "SHADDER ativo. O RunnerAuto inicia shadder-v10-engine.exe diretamente; presets avançados são ajustados no menu F10 do jogo.".to_string()
                } else if record.project == HomeProjectCard::SherexAmd {
                    "Sherex AMD definido como ativo. Configure a Pasta do Game e use Jogar para iniciar sem launcher.".to_string()
                } else if matches!(record.project, HomeProjectCard::Jaxe) {
                    format!("{} definido como motor ativo. Configure o Executável do Game para iniciar diretamente pelo CLI.", record.project.label())
                } else {
                    format!("{} definido como motor ativo. Configure a Pasta do Game para habilitar Jogar.", record.project.label())
                };
            }
            if launch_minixs {
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", "MiniXS")]));
                self.request_minixs_play();
            }
            if launch_vodka {
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", "VODKA")]));
                self.request_external_adapter_play(HomeProjectCard::Vodka);
            }
            if launch_sherex {
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", "Sherex AMD")]));
                self.request_sherex_play();
            }
            if launch_jaxe {
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Start game")), ("project", "JAXE")]));
                self.request_jaxe_play();
            }
            if launch_kovak {
                self.request_native_project_play(HomeProjectCard::ProjectKovak);
            }
            if launch_shadder {
                self.request_native_project_play(HomeProjectCard::Shadder);
            }
            if let Some(path) = choose_engine_game_folder {
                let title = self.tr("Selecione a pasta que contém game_scarlett_master.exe", "Select the folder containing game_scarlett_master.exe", "Seleccione la carpeta que contiene game_scarlett_master.exe");
                let previous_folder = self.config.external_engine_installations.iter()
                    .find(|record| record.path == path)
                    .and_then(|record| record.game_dir.as_deref())
                    .or(self.config.game_root_dir.as_deref());
                if let Some(folder) = pick_game_folder_dialog(title, previous_folder) {
                    self.configure_external_engine_game_dir(&path, folder);
                } else {
                    self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Selection cancelled. Current settings were kept."));
                }
            }
            if let Some(path) = choose_engine_game_executable {
                let previous = self.config.external_engine_installations.iter()
                    .find(|record| record.path == path)
                    .and_then(|record| record.game_executable.as_deref());
                let mut dialog = rfd::FileDialog::new().set_title(self.tr("Selecione game_scarlett_master.exe", "Select game_scarlett_master.exe", "Seleccione game_scarlett_master.exe"))
                    .add_filter("Executável do jogo", &["exe"]);
                if let Some(previous) = previous.filter(|value| value.is_file()) {
                    if let Some(parent) = previous.parent() { dialog = dialog.set_directory(parent); }
                }
                if let Some(file) = dialog.pick_file() {
                    self.configure_external_engine_game_file(&path, file);
                } else {
                    self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Selection cancelled. Current settings were kept."));
                }
            }
            if let Some(record) = open_engine_cache { self.open_engine_cache_dialog(&record); }
            if let Some((key, folder)) = import_engine_save { self.import_dialog = Some((key, folder)); }
            if let Some(record) = export_engine_save {
                if let Some(folder) = rfd::FileDialog::new().set_title(self.tr("Selecione onde salvar a exportação", "Select where to save the export", "Seleccione dónde guardar la exportación")).pick_folder() {
                    self.start_export_engine_save(record, folder);
                } else {
                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Export save")), ("project", &record.project.label())]));
                }
            }
        }
        if let Some(target) = export_engine_preset { self.export_preset_with_dialog(target); }
        if let Some(target) = import_engine_preset { self.choose_preset_import_file(target); }
        if let Some(path) = open_engine_uninstall {
            self.engine_uninstall_dialog = Some(path);
        }
        if let Some(id) = open_settings {
            self.open_game_settings(&id);
        }
    }

    fn draw_help(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        // Grupo local da página para aplicar Multi Card Glow Hover em todas as seções de ajuda.
        style::glow::update_group(ui.ctx(), ui.max_rect(), ui.layer_id());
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
            (self.tr("05 · PERFIL NORMAL / SPORT / QUALITY", "05 · NORMAL / SPORT / QUALITY PROFILE", "05 · PERFIL NORMAL / SPORT / QUALITY"), i18n::installation_text(self.locale, "profile.help")),
            (self.tr("06 · ARMAZENAMENTO", "06 · STORAGE", "06 · ALMACENAMIENTO"), self.tr("O indicador soma as pastas dos projetos registrados e o cache compartilhado do RunnerAuto. Downloads temporários, logs e backups não entram no total.", "The indicator adds registered project folders and RunnerAuto's shared cache. Temporary downloads, logs, and backups are not included.", "El indicador suma las carpetas de los proyectos registrados y la caché compartida de RunnerAuto. Las descargas temporales, los registros y las copias de seguridad no se incluyen.")),
            (self.tr("07 · ERROS E LOGS", "07 · ERRORS AND LOGS", "07 · ERRORES Y REGISTROS"), self.tr("As mensagens incluem códigos RA-* e detalhes técnicos. RA-GPU-001 identifica HRESULTs DirectX de dispositivo gráfico removido ou redefinido, como 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). O código não prova que shaders ou pipelines causaram a falha; a causa interna depende de GetDeviceRemovedReason. O log do launcher fica em RunnerAuto/logs e o log do runtime em projeto/logs/play.log ou projeto/bin/logs/play.log.", "Messages include RA-* codes and technical details. RA-GPU-001 identifies DirectX HRESULTs for a removed or reset graphics device, such as 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). This code does not prove shaders or pipelines caused the failure; the internal reason depends on GetDeviceRemovedReason. The launcher log is in RunnerAuto/logs; the runtime log is in project/logs/play.log or project/bin/logs/play.log.", "Los mensajes incluyen códigos RA-* y detalles técnicos. RA-GPU-001 identifica HRESULT de DirectX para un dispositivo gráfico eliminado o reiniciado, como 0x887A0005 (DXGI_ERROR_DEVICE_REMOVED). El código no demuestra que los sombreadores o las canalizaciones causaran el fallo; la causa interna depende de GetDeviceRemovedReason. El registro del launcher está en RunnerAuto/logs y el del runtime en proyecto/logs/play.log o proyecto/bin/logs/play.log.")),
            (self.tr("08 · PASTAS E PORTS", "08 · FOLDERS AND PORTS", "08 · CARPETAS Y PORTS"), self.tr("Os projetos instalados ficam em ports. LARP e MiniXS são separados em ports/AMD ou ports/NVIDIA conforme a GPU; VODKA também fica separado por GPU. Downloads de motores são organizados em Download/ports. Na inicialização, instalações antigas são organizadas sem sobrescrever destinos em conflito.", "Installed projects are stored in ports. LARP and MiniXS are separated into ports/AMD or ports/NVIDIA according to the GPU; VODKA is also separated by GPU. Engine downloads are organized in Download/ports. On startup, older installations are organized without overwriting conflicting destinations.", "Los proyectos instalados se guardan en ports. LARP y MiniXS se separan en ports/AMD o ports/NVIDIA según la GPU; VODKA también se organiza por GPU. Las descargas de motores se guardan en Download/ports. Al iniciar, las instalaciones antiguas se organizan sin sobrescribir destinos en conflicto.")),
            (self.tr("09 · BAIXO CONSUMO DURANTE O JOGO", "09 · LOW RESOURCE USE WHILE PLAYING", "09 · BAJO CONSUMO DURANTE EL JUEGO"), self.tr("Ao detectar o jogo, RunnerAuto pausa consultas remotas e varreduras de saves/disco, reduz a leitura de logs e a repintura da interface e solicita prioridade de segundo plano somente para si. A verificação do processo continua espaçada para manter STOP e detectar o encerramento. O uso residual não é literalmente zero.", "When a game is detected, RunnerAuto pauses remote queries and save/disk scans, reduces log polling and interface repainting, and requests background priority only for itself. Process checks continue at wider intervals so STOP remains available and game exit is detected. Residual use is not literally zero.", "Cuando detecta el juego, RunnerAuto pausa las consultas remotas y los análisis de partidas/disco, reduce la lectura de registros y el repintado de la interfaz y solicita prioridad en segundo plano solo para sí mismo. La comprobación del proceso continúa a intervalos para mantener STOP y detectar el cierre. El consumo residual no es literalmente cero.")),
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
                let path = self.config.install_root.join("logs");
                if ensure_runnerauto_layout(&self.config.install_root).is_ok() {
                    let _ = fs::create_dir_all(&path);
                    let _ = open_folder(&path);
                }
            }
            if style::button(ui, &pal, self.tr("Exportar diagnóstico", "Export diagnostics", "Exportar diagnóstico"), BtnKind::Success, Icon::Download, true).clicked() {
                if let Some(destination) = rfd::FileDialog::new().set_file_name("runnerauto-diagnostico.txt").save_file() {
                    match self.export_diagnostic(&destination) {
                        Ok(()) => self.status = i18n::ui_message(self.locale, "Diagnostics exported to {path}.", &[("path", &destination.display().to_string())]),
                        Err(error) => self.error_dialog = Some(format!("RA-HELP-001\nNão foi possível exportar o diagnóstico. Verifique a pasta de destino.\n\n{}", error)),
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
        let log_dir = root.join("logs");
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
            let handle = thread::spawn(move || windows_tray::run(actions, stop_rx, ctx));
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
        let home_visible = !hidden && self.screen == Screen::Home;
        if self.game_resources.unused_cards_due(now, active, home_visible) {
            if !self.card_textures.is_empty() {
                self.card_textures.clear();
                self.card_texture_order.clear();
            }
        } else if active && !home_visible && !self.card_textures.is_empty() {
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
            self.status = "O link do Ko-fi será adicionado após a criação da conta.".to_string();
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
                            self.status = "Imagem de fundo atualizada.".to_string();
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
                self.status = "Fundo Fundo padrão restaurado.".to_string();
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
                Frame::none()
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
                                format!("Não foi possível recompor o fundo para o novo tema: {error:#}"),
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
                                "MULTI CARD GLOW HOVER", "MULTI CARD GLOW HOVER", "MULTI CARD GLOW HOVER"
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
            PreferencesTab::Behavior => {
                ui.label(style::caps_accent(&pal, self.tr("Comportamento", "Behavior", "Comportamiento")));
                ui.add_space(style::SP_XS);
                ui.label(style::body(&pal, self.tr(
                    "Configure como o RunnerAuto inicia os ports, executa verificações e permanece ativo.",
                    "Configure how RunnerAuto starts ports, performs checks, and stays active.",
                    "Configura cómo RunnerAuto inicia los ports, realiza verificaciones y permanece activo.",
                )));
                ui.add_space(style::SP_LG);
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
                self.draw_edge_docking_preferences(ui);
                ui.add_space(style::SP_LG);
                self.draw_smart_game_mode_preferences(ui);
                ui.add_space(style::SP_LG);
                ui.label(style::caps_accent(&pal, self.tr("Inicialização dos ports", "Port startup", "Inicio de los ports")));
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
                            ui.label(RichText::new(self.tr("JANELAS CMD DOS PORTS", "PORT CMD WINDOWS", "VENTANAS CMD DE LOS PORTS")).font(style::mono(style::FS_11)).color(pal.text_primary));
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
                        self.tr("Janelas CMD dos ports ativadas.", "Port CMD windows enabled.", "Ventanas CMD de los ports activadas.")
                    } else {
                        self.tr("Janelas CMD dos ports ocultadas.", "Port CMD windows hidden.", "Ventanas CMD de los ports ocultadas.")
                    }.to_string();
                    save_config(&self.config);
                }
                ui.add_space(style::SP_SM);

                let mut auto_sha256 = self.config.auto_sha256_validation;
                let mut auto_sha256_changed = false;
                style::row_card_frame(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 72.0).max(220.0));
                            ui.label(RichText::new(self.tr("VALIDAÇÃO AUTOMÁTICA SHA-256", "AUTOMATIC SHA-256 VALIDATION", "VALIDACIÓN AUTOMÁTICA SHA-256")).font(style::mono(style::FS_11)).color(pal.text_primary));
                            ui.add(egui::Label::new(RichText::new(self.tr(
                                "Calcula e compara o SHA-256 quando o projeto fornece um checksum oficial. Se não houver checksum, o RunnerAuto avisa durante a instalação e continua sem selo de verificação. Hash divergente sempre bloqueia a instalação.",
                                "Calculates and compares SHA-256 when the project provides an official checksum. If no checksum is available, RunnerAuto warns during installation and continues without a verification badge. A mismatched hash always blocks installation.",
                                "Calcula y compara SHA-256 cuando el proyecto proporciona un checksum oficial. Si no hay checksum, RunnerAuto avisa durante la instalación y continúa sin sello de verificación. Un hash diferente siempre bloquea la instalación."
                            )).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            auto_sha256_changed = style::toggle(ui, &pal, &mut auto_sha256).changed();
                        });
                    });
                });
                if auto_sha256_changed {
                    self.config.auto_sha256_validation = auto_sha256;
                    self.status = if auto_sha256 {
                        self.tr("Validação automática SHA-256 ativada. Hashes oficiais serão conferidos durante a instalação.", "Automatic SHA-256 validation enabled. Official hashes will be checked during installation.", "Validación automática SHA-256 activada. Los hashes oficiales se comprobarán durante la instalación.").to_string()
                    } else {
                        self.tr("Validação automática SHA-256 desativada. As instalações serão identificadas como não verificadas.", "Automatic SHA-256 validation disabled. Installations will be marked as unverified.", "Validación automática SHA-256 desactivada. Las instalaciones se marcarán como no verificadas.").to_string()
                    };
                    save_config(&self.config);
                }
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
                                        self.status = "Minimização para a bandeja ativada.".to_string();
                                    } else {
                                        self.stop_tray();
                                        self.status = "Minimização para a bandeja desativada.".to_string();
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
                ui.label(style::caps_accent(&pal, self.tr("Restaurar padrões", "Restore defaults", "Restaurar valores")));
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
                    ui.add_space(style::SP_MD);
                    if style::button(ui, &pal, self.tr("Detectar novamente", "Detect again", "Detectar nuevamente"), BtnKind::Secondary, Icon::None, true).clicked() {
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
                    "As doações são 100% voluntárias e não concedem acesso a recursos exclusivos, arquivos de jogos ou ports pagos. O RunnerAuto continuará sendo gratuito e de código aberto. O RunnerAuto não é afiliado, endossado ou autorizado por desenvolvedoras, publicadoras ou empresas detentoras dos direitos de jogos. As doações destinam-se exclusivamente à manutenção do código-fonte e da infraestrutura deste launcher.",
                    "Donations are 100% voluntary and do not grant access to exclusive features, game files, or paid ports. RunnerAuto will remain free and open source. RunnerAuto is not affiliated with, endorsed by, or authorized by game developers, publishers, or companies that hold game rights. Donations are used exclusively to maintain this launcher's source code and infrastructure.",
                    "Las donaciones son 100% voluntarias y no conceden acceso a funciones exclusivas, archivos de juegos ni ports de pago. RunnerAuto seguirá siendo gratuito y de código abierto. RunnerAuto no está afiliado, respaldado ni autorizado por desarrolladores, editores o empresas titulares de derechos de juegos. Las donaciones se destinan exclusivamente al mantenimiento del código fuente y la infraestructura de este launcher."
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
        style::glow::update_group(ui.ctx(), ui.max_rect(), ui.layer_id());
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
                                        "Ports são versões adaptadas de jogos ou aplicativos. O RunnerAuto permite consultar as versões publicadas pelos projetos, instalar e atualizar os pacotes disponíveis e gerenciar as instalações locais.",
                                        "Ports are adapted versions of games or applications. RunnerAuto lets you check versions published by projects, install and update available packages, and manage local installations.",
                                        "Los ports son versiones adaptadas de juegos o aplicaciones. RunnerAuto permite consultar las versiones publicadas por los proyectos, instalar y actualizar los paquetes disponibles y administrar las instalaciones locales.",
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
                            "Ports são versões adaptadas de jogos ou aplicativos. O RunnerAuto permite consultar as versões publicadas pelos projetos, instalar e atualizar os pacotes disponíveis e gerenciar as instalações locais.",
                            "Ports are adapted versions of games or applications. RunnerAuto lets you check versions published by projects, install and update available packages, and manage local installations.",
                            "Los ports son versiones adaptadas de juegos o aplicaciones. RunnerAuto permite consultar las versiones publicadas por los proyectos, instalar y actualizar los paquetes disponibles y administrar las instalaciones locales.",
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
                            "9 fontes de projetos · versões consultadas sob demanda",
                            "9 project sources · versions checked on demand",
                            "9 fuentes de proyectos · versiones consultadas bajo demanda",
                        )).font(style::sans(12.0)).color(pal.text_secondary));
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
                    "O pacote do RunnerAuto não contém arquivos originais de jogos. Na instalação, o aplicativo baixa o pacote de port publicado pela fonte indicada para aquele projeto. O conteúdo e as licenças desse pacote são definidos por seus responsáveis.",
                    "The RunnerAuto package does not contain original game files. During installation, the app downloads the port package published by the source listed for that project. The package's contents and licenses are determined by its maintainers.",
                    "El paquete de RunnerAuto no contiene archivos originales de juegos. Durante la instalación, la aplicación descarga el paquete del port publicado por la fuente indicada para ese proyecto. El contenido y las licencias del paquete los determinan sus responsables.",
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
                    "A licença MIT cobre o código original deste aplicativo. Ela não substitui as licenças dos ports, motores, jogos, bibliotecas ou outros materiais de terceiros. Consulte os avisos de licença de cada componente.",
                    "The MIT License covers this app's original code. It does not replace the licenses for third-party ports, engines, games, libraries, or other materials. Check the license notices for each component.",
                    "La licencia MIT cubre el código original de esta aplicación. No sustituye las licencias de ports, motores, juegos, bibliotecas ni otros materiales de terceros. Consulta los avisos de licencia de cada componente.",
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
                    "Volta idioma, aparência, perfil, som, bandeja, filtro de GPU e pasta de instalação ao padrão de fábrica. Projetos instalados são mantidos.",
                    "Restores language, appearance, profile, sound, tray, GPU filter and install folder to factory defaults. Installed projects are kept.",
                    "Restaura idioma, apariencia, perfil, sonido, bandeja, filtro de GPU y carpeta de instalación a los valores de fábrica. Los proyectos instalados se conservan.",
                ),
                self.tr("Resetar", "Reset", "Restablecer"),
            ),
            ResetKind::Projects => (
                self.tr("PREDEFINIÇÕES DOS PROJETOS", "PROJECT PRESETS", "VALORES DE LOS PROYECTOS"),
                self.tr(
                    "Restaura o settings.ini e o options.ini de cada projeto instalado para o padrão de quando foi instalado. Saves não são tocados.",
                    "Restores each installed project's settings.ini and options.ini to how they were when installed. Saves are not touched.",
                    "Restaura el settings.ini y el options.ini de cada proyecto instalado a como estaban al instalarse. Los saves no se tocan.",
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
        match kind {
            ResetKind::App => {
                self.edge_dock.suspend();
                self.edge_dock.pinned = false;
                let was_tray = self.config.minimize_to_tray;
                let old = std::mem::take(&mut self.config);
                // Preferências voltam ao padrão; a biblioteca de projetos instalados continua intacta.
                self.config = UserConfig {
                    installations: old.installations,
                    active_installation: old.active_installation,
                    active_id: old.active_id,
                    last_mode: old.last_mode,
                    ..UserConfig::default()
                };
                if was_tray { self.stop_tray(); }
                self.aurora_background.clear_custom_image();
                self.pal = Palette::for_mode(self.config.theme);
                style::apply_theme(ctx, &self.pal);
                ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(app_icon(self.pal.dark)))));
                APP_ICON_THEME_DARK.store(self.pal.dark as usize, std::sync::atomic::Ordering::Release);
                apply_native_window_icon(self.pal.dark);
                self.locale = self.config.language.resolve();
                self.selected_release_tag.clear();
                self.disk = None;
                self.disk_dirty = true;
                save_config(&self.config);
                self.status = self.tr(
                    "Configurações do app restauradas ao padrão de fábrica.",
                    "App settings restored to factory defaults.",
                    "Ajustes de la app restaurados a los valores de fábrica.",
                ).to_string();
            }
            ResetKind::Projects => {
                if self.game_is_running() {
                    self.status = self.tr(
                        "Feche o jogo antes de restaurar as predefinições dos projetos.",
                        "Close the game before restoring project presets.",
                        "Cierre el juego antes de restaurar los valores de los proyectos.",
                    ).to_string();
                    return;
                }
                let mut restored = 0usize;
                let mut errors = Vec::new();
                for index in 0..self.config.installations.len() {
                    let record = self.config.installations[index].clone();
                    match backup::reset_to_install_defaults(&record) {
                        Ok(true) => restored += 1,
                        Ok(false) => {}
                        Err(error) => errors.push(format!("{}: {}", record.project.label(), error)),
                    }
                    // Clear the legacy marker; profiles now reflect the actual native INI.
                    self.config.installations[index].applied_profile = None;
                    self.config.installations[index].applied_profile_revision = 0;
                    ops::write_marker(&self.config.installations[index]);
                }
                save_config(&self.config);
                if errors.is_empty() {
                    self.status = if self.config.installations.is_empty() {
                        "Nenhum projeto instalado para restaurar.".to_string()
                    } else if restored == 0 {
                        "Os projetos já estão com as configurações originais da instalação.".to_string()
                    } else {
                        format!("Predefinições restauradas em {} projeto(s).", restored)
                    };
                } else {
                    self.status = "Falha ao restaurar predefinições de projetos.".to_string();
                    self.error_dialog = Some(format!("RA-RESET-001\n{}", errors.join("\n")));
                }
            }
        }
    }

    fn draw_install_overlay(&self, ctx: &egui::Context) {
        if !self.installing {
            return;
        }

        let pal = self.pal;
        let screen = ctx.screen_rect();
        let time = ctx.input(|i| i.time);
        // Com movimento reduzido o spinner fica parado e sem pontos; o progresso continua.
        let phase = if self.config.reduce_motion { 0 } else { (time * 10.0).floor() as usize % 12 };
        let dots = if self.config.reduce_motion { String::new() } else { "…".repeat((time * 2.5).floor() as usize % 3) };
        let text = |key| i18n::installation_text(self.locale, key);
        let display = |key| install_display(self.locale, text(key).to_owned());
        let progress_label = install_display(self.locale, self.progress
            .map(|value| text("Download progress: {percent}%").replace("{percent}", &format!("{:.0}", value * 100.0)))
            .unwrap_or_else(|| text("STEP IN PROGRESS").to_owned()));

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
                        ui.label(style::caps(&pal, &display("Install processing")));
                        ui.add_space(16.0);

                        let (spinner_rect, _) = ui.allocate_exact_size(
                            egui::vec2(44.0, 44.0),
                            egui::Sense::hover(),
                        );
                        let center = spinner_rect.center();
                        for index in 0..12 {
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
                        }

                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(install_display(self.locale, format!("{}{}", text("Installing"), dots)))
                                .font(style::sans_medium(24.0))
                                .color(pal.text_display),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(self.install_steps.iter().rev().find(|(_, done)| !*done).map(|(label, _)| install_stage_status(self.locale, label)).unwrap_or_else(|| display("Install processing")))
                                .font(style::mono(10.5))
                                .color(pal.text_secondary),
                        );
                        ui.add_space(18.0);
                        let bar_width = ui.available_width().min(360.0);
                        style::segment_bar(
                            ui,
                            &pal,
                            self.progress,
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
                                            ui.painter().circle_stroke(center, 7.5, egui::Stroke::new(1.3, pal.success));
                                            let stroke = egui::Stroke::new(1.7, pal.success);
                                            ui.painter().line_segment([center + egui::vec2(-3.5, 0.0), center + egui::vec2(-0.6, 2.8)], stroke);
                                            ui.painter().line_segment([center + egui::vec2(-0.6, 2.8), center + egui::vec2(4.1, -3.0)], stroke);
                                        } else if self.config.reduce_motion {
                                            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                                            ui.painter().circle_stroke(rect.center(), 7.5, egui::Stroke::new(1.3, pal.text_secondary));
                                        } else {
                                            ui.spinner();
                                        }
                                        ui.label(RichText::new(label.format_label(self.locale, false)).font(style::sans(12.0)).color(if *done { pal.success } else { pal.text_primary }));
                                    });
                                }
                            });
                        }
                    });
                    });
                });
            });
        ctx.request_repaint_after(Duration::from_millis(100));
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
            let closed = style::modal(ctx, &pal, "install_location_modal", self.tr("Destino da instalação", "Installation destination", "Destino de instalación"), 620.0, |ui| {
                ui.label(RichText::new(&dialog.title).font(style::sans_medium(22.0)).color(pal.text_display));
                ui.label(RichText::new(self.tr("Versão {version} · Pacote {package}", "{version} · Package {package}", "Versión {version} · Paquete {package}").replace("{version}", &dialog.version).replace("{package}", &format_bytes(dialog.package_size))).font(style::mono(11.0)).color(pal.text_secondary));
                ui.add_space(style::SP_MD);
                ui.label(style::body(&pal, self.tr("Estimativa conservadora: download + extração. O destino precisa ter espaço e permissão de escrita.", "Estimated conservatively: download + extraction. The destination needs enough free space and write permission.", "Estimación conservadora: descarga + extracción. El destino necesita espacio libre y permisos de escritura suficientes.")));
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
                    if style::button(ui, &pal, if dialog.update_existing { self.tr("Atualizar neste destino", "Update this destination", "Actualizar en este destino") } else { self.tr("Instalar", "Install", "Instalar") }, BtnKind::Success, Icon::Download, valid && !self.installing).clicked() { confirm = true; }
                });
            });
            if choose_custom {
                if let Some(path) = rfd::FileDialog::new().set_title(self.tr("Escolha a pasta raiz do RunnerAuto", "Choose the RunnerAuto root folder", "Elija la carpeta raíz de RunnerAuto")).set_directory(&dialog.selected_root).pick_folder() {
                    dialog.selected_root = path;
                    if let Some((free, total)) = ops::disk_space(&dialog.selected_root) {
                        dialog.drives.push(ops::DriveCandidate { label: self.tr("Personalizado", "Custom", "Personalizado").into(), install_root: dialog.selected_root.clone(), free, total, writable: true, media: self.tr("Tipo não identificado", "Unknown type", "Tipo no identificado").into() });
                    } else {
                        dialog.custom_error = self.tr("Não foi possível consultar o disco selecionado.", "Could not inspect the selected drive.", "No se pudo consultar la unidad seleccionada.").into();
                    }
                }
            }
            if cancel || closed {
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
                                    ui.label(RichText::new(item.path.display().to_string()).font(style::mono(10.5)).color(pal.text_disabled));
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
                    if style::button(ui, &pal, self.tr("Limpar cache", "Clear cache", "Limpiar caché"), BtnKind::Danger, Icon::None, any && !self.working).clicked() { act = Act::Confirm; }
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
            let closed = style::modal(ctx, &pal, "reset_settings_modal", self.tr("Restaurar padrão", "Restore defaults", "Restaurar valores predeterminados"), 460.0, |ui| {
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
                self.apply_settings_reset();
            }
        }

        if let Some(id) = self.uninstall_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            if let Some(index) = self.index_of(&id) {
                let record = self.config.installations[index].clone();
                let mut preserve = self.preserve_save_on_uninstall;
                let mut act = Act::None;
                let closed = style::modal(ctx, &pal, "uninstall_modal", self.tr("Confirmar desinstalação", "Confirm uninstall", "Confirmar desinstalación"), 460.0, |ui| {
                    ui.label(RichText::new(format!("Remover {}?", record.project.label())).font(style::sans_medium(24.0)).color(pal.text_display));
                    ui.label(RichText::new(format!("{}  /  {}  /  {}", record.version, record.platform.label(), record.id).to_uppercase()).font(style::mono(11.0)).color(pal.text_secondary));
                    ui.add_space(style::SP_LG);
                    ui.horizontal(|ui| {
                        ui.label(style::caps(&pal, self.tr("Salvar cópia do save", "Save a copy of the save", "Guardar una copia de la partida")));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| { style::toggle(ui, &pal, &mut preserve); });
                    });
                    if preserve {
                        ui.label(style::body(&pal, self.tr("Uma cópia de data\\7952987A vai para a pasta Backups do RunnerAuto.", "A copy of data\\7952987A will be placed in the RunnerAuto Backups folder.", "Se colocará una copia de data\\7952987A en la carpeta Backups de RunnerAuto.")));
                    } else {
                        ui.label(RichText::new(self.tr("[AVISO] Os saves desta instalação também serão apagados.", "WARNING: Saves from this installation will also be deleted.", "[AVISO] También se eliminarán las partidas guardadas de esta instalación.")).font(style::mono(11.0)).color(pal.accent));
                    }
                    ui.add_space(style::SP_XL);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                        if style::button(ui, &pal, self.tr("Remover", "Remove", "Eliminar"), BtnKind::Danger, Icon::None, true).clicked() { act = Act::Confirm; }
                    });
                });
                self.preserve_save_on_uninstall = preserve;
                if closed || act == Act::Cancel {
                    self.uninstall_dialog = None;
                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Uninstall")), ("project", &record.project.label())]));
                }
                if act == Act::Confirm { self.start_uninstall(index); }
            } else {
                self.uninstall_dialog = None;
            }
        }

        if let Some(path) = self.engine_uninstall_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            if let Some(record) = self.config.external_engine_installations.iter().find(|item| item.path == path).cloned() {
                let mut act = Act::None;
                let modal_title = if record.linked { self.tr("Desvincular motor", "Unlink engine", "Desvincular motor") } else { self.tr("Remover port instalado", "Remove installed port", "Eliminar port instalado") };
                let confirmation_title = if record.linked {
                    self.tr("Desvincular esta instalação externa do RunnerAuto?", "Unlink this external installation from RunnerAuto?", "¿Desvincular esta instalación externa de RunnerAuto?")
                } else {
                    self.tr("Remover port instalado?", "Remove the installed port?", "¿Eliminar el port instalado?")
                };
                let action_label = if record.linked { self.tr("Desvincular", "Unlink", "Desvincular") } else { self.tr("Remover", "Remove", "Eliminar") };
                let action_icon = Icon::Trash;
                let closed = style::modal(ctx, &pal, "engine_uninstall_modal", modal_title, 460.0, |ui| {
                    ui.label(RichText::new(confirmation_title).font(style::sans_medium(24.0)).color(pal.text_display));
                    ui.label(RichText::new(format!("{}  /  {}", record.version, external_engine_record_gpu(&record).unwrap_or(GpuVendor::Unknown).label())).font(style::mono(11.0)).color(pal.text_secondary));
                    ui.add_space(style::SP_MD);
                    let confirm_copy = if record.linked {
                        self.tr("O RunnerAuto removerá apenas o vínculo salvo. Os arquivos originais, jogos, saves e configurações permanecerão intactos.", "RunnerAuto will only remove the saved link. Original files, games, saves, and settings will remain untouched.", "RunnerAuto solo eliminará el vínculo guardado. Los archivos originales, juegos, partidas guardadas y ajustes permanecerán intactos.")
                    } else {
                        self.tr("Somente esta pasta do port será removida. Os demais ports e as instalações LARP não serão alterados.", "Only this port folder will be removed. Other ports and LARP installations will not be changed.", "Solo se eliminará esta carpeta del port. Los demás ports y las instalaciones LARP no se modificarán.")
                    };
                    ui.label(style::body(&pal, confirm_copy));
                    ui.add_space(style::SP_XL);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                        if style::button(ui, &pal, action_label, BtnKind::Danger, action_icon, true).clicked() { act = Act::Confirm; }
                    });
                });
                if closed || act == Act::Cancel {
                    self.engine_uninstall_dialog = None;
                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Remove")), ("project", &record.project.label())]));
                }
                if act == Act::Confirm { self.start_external_engine_uninstall(record); }
            } else {
                self.engine_uninstall_dialog = None;
            }
        }

        // Importação de preset é sempre confirmada depois da validação do formato e da identidade.
        if let Some(pending) = self.preset_import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let identity = &pending.document.port;
            let payload_count = pending.document.payload.get("settings")
                .and_then(serde_json::Value::as_array).map(|items| items.len());
            let closed = style::modal(ctx, &pal, "preset_import_modal", self.tr("Confirmar importação de preset", "Confirm preset import", "Confirmar importación del preset"), 560.0, |ui| {
                ui.label(RichText::new(format!("Aplicar preset de {}?", identity.name)).font(style::sans_medium(23.0)).color(pal.text_display));
                ui.add_space(style::SP_SM);
                ui.label(RichText::new(format!("ID: {}", identity.id)).font(style::mono(10.5)).color(pal.text_secondary));
                ui.label(RichText::new(format!("Release: {}", identity.release_version)).font(style::mono(10.5)).color(pal.text_secondary));
                ui.label(RichText::new(format!("Exportado em: {}", pending.document.exported_at)).font(style::mono(10.0)).color(pal.text_disabled));
                if let Some(count) = payload_count {
                    ui.label(RichText::new(self.tr("Opções incluídas: {count}", "Options included: {count}", "Opciones incluidas: {count}").replace("{count}", &count.to_string())).font(style::mono(10.5)).color(pal.text_secondary));
                }
                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("ARQUIVO DE ORIGEM", "SOURCE FILE", "ARCHIVO DE ORIGEN")));
                ui.add(egui::Label::new(RichText::new(pending.source.display().to_string()).font(style::mono(10.0)).color(pal.text_primary)).wrap());
                ui.add_space(style::SP_MD);
                ui.label(style::body(&pal, self.tr("A identidade do port, o nome e a versão da release foram conferidos. Ao confirmar, as opções contidas no arquivo serão aplicadas somente a este port. Um backup das configurações atuais será preservado quando aplicável.", "The port identity, name, and release version were checked. After confirmation, the options in the file will be applied only to this port. A backup of the current settings will be kept when applicable.", "Se verificaron la identidad, el nombre y la versión de lanzamiento del port. Al confirmar, las opciones del archivo se aplicarán solo a este port. Se conservará una copia de seguridad de la configuración actual cuando corresponda.")));
                ui.add_space(style::SP_LG);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if style::button(ui, &pal, self.tr("Cancelar", "Cancel", "Cancelar"), BtnKind::Secondary, Icon::None, true).clicked() { act = Act::Cancel; }
                    if style::button(ui, &pal, self.tr("Aplicar preset", "Apply preset", "Aplicar preset"), BtnKind::Success, Icon::Check, true).clicked() { act = Act::Confirm; }
                });
            });
            if closed || act == Act::Cancel {
                self.preset_import_dialog = None;
                self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation cancelled: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Import port preset")), ("project", &identity.name)]));
            } else if act == Act::Confirm {
                self.preset_import_dialog = None;
                match self.apply_preset_document(&pending.target, &pending.document) {
                    Ok(message) => {
                        self.status = message.clone();
                        self.notifications.push(NotificationKind::Success, message);
                    }
                    Err(error) => {
                        self.error_dialog = Some(format!("RA-PRESET-IMPORT-002\nO preset passou pela pré-validação, mas não pôde ser aplicado. Nenhuma confirmação de sucesso foi registrada.\n{error:#}"));
                    }
                }
            }
        }

        // Pacote com vários ports: nenhuma escrita ocorre antes da confirmação explícita.
        if let Some(pending) = self.port_bundle_import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let applicable = pending.matched.iter().filter(|(entry, _)| entry.preset.is_some()).count();
            let launcher_owned = pending.matched.iter().filter(|(entry, _)| entry.preset.is_none()).count();
            let closed = style::modal(ctx, &pal, "port_bundle_import_modal", self.tr("Importar seleção de ports", "Import port selection", "Importar selección de ports"), 620.0, |ui| {
                ui.label(RichText::new(self.tr("{count} port(s) no pacote", "{count} ports in package", "{count} ports en el paquete").replace("{count}", &pending.bundle.ports.len().to_string()))
                    .font(style::sans_medium(23.0)).color(pal.text_display));
                ui.add_space(style::SP_XS);
                let bundle_summary = format!("{} · {} · {}",
                    self.tr("{count} configuração(ões) pronta(s) para aplicar", "{count} configurations ready to apply", "{count} configuraciones listas para aplicar").replace("{count}", &applicable.to_string()),
                    self.tr("{count} mantida(s) como nativa(s) do port", "{count} kept as native port settings", "{count} conservadas como configuración nativa del port").replace("{count}", &launcher_owned.to_string()),
                    self.tr("{count} sem correspondência", "{count} unmatched", "{count} sin correspondencia").replace("{count}", &pending.unmatched.len().to_string()));
                ui.label(RichText::new(bundle_summary).font(style::mono(10.5)).color(pal.text_secondary));
                ui.add_space(style::SP_SM);
                ui.label(style::caps(&pal, self.tr("PORTS IDENTIFICADOS", "IDENTIFIED PORTS", "PORTS IDENTIFICADOS")));
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (entry, _) in &pending.matched {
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
                    Ok(message) => {
                        self.status = message.clone();
                        self.notifications.push(NotificationKind::Success, message);
                    }
                    Err(error) => self.error_dialog = Some(format!(
                        "RA-PORT-BUNDLE-IMPORT-002\nA importação foi interrompida. O RunnerAuto tentou restaurar todas as configurações anteriores.\n{error:#}"
                    )),
                }
            }
        }

        if let Some((id, source)) = self.import_dialog.clone() {
            #[derive(PartialEq)]
            enum Act { None, Cancel, Confirm }
            let mut act = Act::None;
            let closed = style::modal(ctx, &pal, "import_modal", self.tr("Confirmar importação", "Confirm import", "Confirmar importación"), 460.0, |ui| {
                ui.label(RichText::new(self.tr("Importar save?", "Import save?", "¿Importar la partida?")).font(style::sans_medium(24.0)).color(pal.text_display));
                ui.add_space(style::SP_SM);
                ui.label(style::body(&pal, self.tr("Os arquivos serão copiados para o perfil ativo (saves e storage). Se houver saves existentes, uma cópia será exportada antes de qualquer substituição.", "Files will be copied to the active profile (saves and storage). If saves already exist, a copy will be exported before anything is replaced.", "Los archivos se copiarán al perfil activo (saves y storage). Si ya existen partidas guardadas, se exportará una copia antes de reemplazar nada.")));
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
                if let Some(index) = self.index_of(&id) {
                    self.notifications.push(NotificationKind::Info, i18n::ui_text(self.locale, "Save import started."));
                    self.start_import_save(index, source);
                } else if let Some(record) = self.config.external_engine_installations.iter().find(|record| {
                    external_engine_key(record) == id
                        && project_registry::get(record.project)
                            .is_some_and(|integration| integration.supports_save_management)
                }).cloned() {
                    self.notifications.push(NotificationKind::Info, i18n::ui_message(self.locale, "Operation started: {action} · {project}", &[("action", &i18n::ui_text(self.locale, "Import save")), ("project", &record.project.label())]));
                    self.start_import_engine_save(record, source);
                } else {
                    self.import_dialog = None;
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
                    self.status = "Link do Ko-fi copiado para a área de transferência.".to_string();
                }
            }
            if retry {
                self.error_dialog = None;
                match self.retry_action.take() {
                    Some(RetryAction::CheckCatalog) => self.refresh_catalog(),
                    Some(RetryAction::Play(id, mode)) => self.start_game_mode(&id, mode),
                    Some(RetryAction::PlayEngine(project)) => match project {
                        HomeProjectCard::MiniXs => self.request_minixs_play(),
                        HomeProjectCard::SherexAmd => self.request_sherex_play(),
                        HomeProjectCard::Jaxe => self.request_jaxe_play(),
                        _ => self.request_play(),
                    },
                    Some(RetryAction::Install(option, update)) => self.start_install(option, update),
                    Some(RetryAction::ClearCache(paths)) => self.start_clear_cache(paths),
                    None => {}
                }
            } else if open_help { self.screen = Screen::Help; self.error_dialog = None; self.retry_action = None; }
            else if closed { self.error_dialog = None; self.retry_action = None; }
        }
    }

    /// Faixa temporária para tornar as notificações visíveis sem exigir que o usuário abra a central.
    fn draw_notification_toast(&self, ctx: &egui::Context) {
        let Some(item) = self.notifications.latest() else { return; };
        let elapsed = item.created_at.elapsed();
        const TOAST_LIFETIME: Duration = Duration::from_secs(6);
        if elapsed >= TOAST_LIFETIME { return; }
        ctx.request_repaint_after(Duration::from_millis(120));
        let pal = self.pal;
        let (label, color) = match item.kind {
            NotificationKind::Info => (self.tr("INFORMAÇÃO", "INFO", "INFORMACIÓN"), pal.text_secondary),
            NotificationKind::Success => (self.tr("CONCLUÍDO", "COMPLETED", "COMPLETADO"), pal.success),
            NotificationKind::Warning => (self.tr("AVISO", "WARNING", "AVISO"), pal.warning),
            NotificationKind::Error => (self.tr("ERRO", "ERROR", "ERROR"), pal.accent),
        };
        let fade = if elapsed > TOAST_LIFETIME - Duration::from_millis(900) {
            ((TOAST_LIFETIME.as_secs_f32() - elapsed.as_secs_f32()) / 0.9).clamp(0.0, 1.0)
        } else { 1.0 };
        egui::Area::new(egui::Id::new("runnerauto_notification_toast"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-22.0, 74.0))
            .order(egui::Order::Foreground)
            .interactable(false)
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
                            ui.add(egui::Label::new(
                                RichText::new(&item.message)
                                    .font(style::sans(12.0))
                                    .color(pal.text_primary.gamma_multiply(fade)),
                            ).wrap());
                        });
                    });
                });
            });
    }

    fn draw_notification_center(&mut self, ctx: &egui::Context) {
        if !self.show_notifications { return; }
        let pal = self.pal;
        let title = self.tr("Central de notificações", "Notification center", "Centro de notificaciones");
        let activity_label = self.tr("Atividade recente", "Recent activity", "Actividad reciente");
        let clear_label = self.tr("Limpar", "Clear", "Limpiar");
        let empty_label = self.tr("Nenhuma atividade registrada.", "No activity recorded.", "No hay actividad registrada.");
        let tags = [
            self.tr("INFO", "INFO", "INFO"),
            self.tr("AVISO", "WARNING", "AVISO"),
            self.tr("CONCLUÍDO", "COMPLETED", "COMPLETADO"),
            self.tr("ERRO", "ERROR", "ERROR"),
        ];
        let mut clear = false;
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
                                ui.add_sized(egui::vec2(msg_w, 18.0), egui::Label::new(RichText::new(&item.message).font(style::sans(12.0)).color(pal.text_primary)).wrap_mode(egui::TextWrapMode::Truncate))
                                    .on_hover_text(item.message.clone());
                            });
                            ui.add_space(style::SP_XS);
                        }
                    });
                }
            });
        if clear {
            self.notifications.clear();
        }
    }
}

const ABOUT_LEGAL_NOTICE_PT: &str = r#"1. O que é o RunnerAuto

O RunnerAuto é uma ferramenta de código aberto para automatizar o gerenciamento de ports — versões adaptadas de jogos ou aplicativos — e ferramentas relacionadas. O aplicativo facilita a consulta de versões, o download de pacotes publicados por terceiros, a instalação, a atualização e o backup de dados locais, como saves e presets. As fontes são repositórios de terceiros, por exemplo, o GitHub.

2. O RunnerAuto não hospeda conteúdo de terceiros

O RunnerAuto não cria, não hospeda nem mantém cópias de ports ou jogos em servidores próprios, e não atua como distribuidor dos arquivos de terceiros. Ele funciona como um cliente: consulta repositórios públicos e transfere para o computador do usuário os arquivos que o próprio projeto disponibiliza. Os arquivos baixados e instalados ficam armazenados localmente no computador do usuário, nos locais definidos pelo aplicativo e pelos respectivos projetos.

Cada projeto de origem controla o conteúdo que publica e sua disponibilidade. O RunnerAuto não verifica de forma independente todos os direitos sobre cada arquivo nem exerce controle editorial sobre os repositórios consultados.

3. Responsabilidade do usuário

Antes de baixar ou utilizar qualquer port, pacote ou arquivo associado, o usuário deve verificar se possui as licenças, permissões ou outros direitos necessários e se o uso respeita os termos aplicáveis.

A licença MIT do RunnerAuto aplica-se somente ao código original deste aplicativo. Ela não concede direitos sobre ports, jogos, arquivos ou outros materiais de terceiros.

O usuário é responsável pelas decisões de download, instalação e uso do conteúdo de terceiros, inclusive pelas consequências de eventual utilização sem autorização. O RunnerAuto destina-se a usos legítimos e não concede licença ou autorização para conteúdo de terceiros.

4. Isenção de garantias e limitação de responsabilidade

O RunnerAuto é fornecido “COMO ESTÁ” ("AS IS"), sem garantias expressas ou implícitas, na máxima extensão permitida pela legislação aplicável. Os autores e titulares dos direitos do RunnerAuto não se responsabilizam por danos diretos, indiretos, incidentais ou consequentes, incluindo perda de saves, presets ou outros dados, falhas de software, danos ao dispositivo ou reclamações relacionadas ao uso ou à impossibilidade de uso do aplicativo ou de conteúdo obtido por meio dele, exceto quando essa limitação não for permitida pela lei aplicável.

5. Não afiliação e marcas registradas

O RunnerAuto é um projeto independente. Não é afiliado, endossado ou patrocinado por desenvolvedoras de jogos, publicadoras, titulares de plataformas ou mantenedores dos repositórios que consulta. Marcas registradas, logotipos, nomes de jogos e títulos mencionados pertencem aos respectivos proprietários e são utilizados apenas para identificar os projetos ou produtos correspondentes.

6. DMCA e notificações de direitos autorais

O RunnerAuto respeita os direitos de propriedade intelectual de terceiros. Como não hospeda esses arquivos, pedidos de remoção — incluindo notificações com base na DMCA (lei de direitos autorais dos Estados Unidos) ou em legislação equivalente — devem ser encaminhados ao serviço que hospeda o conteúdo (por exemplo, o GitHub) ou aos responsáveis pelo repositório. O RunnerAuto não tem autoridade para remover arquivos de repositórios que não administra.

Este aviso tem finalidade informativa, não constitui aconselhamento jurídico e não substitui a análise das leis e circunstâncias aplicáveis a cada caso."#;

const ABOUT_LEGAL_NOTICE_EN: &str = r#"1. What RunnerAuto is

RunnerAuto is an open-source tool for automating the management of ports—adapted versions of games or applications—and related tools. It helps users check versions, download packages published by third parties, install and update them, and back up local data such as game saves and presets. Sources are third-party repositories, such as GitHub.

2. RunnerAuto does not host third-party content

RunnerAuto does not create, host, or keep copies of ports or games on its own servers, and it does not act as a distributor of third-party files. It works as a client: it checks public repositories and transfers to the user's computer the files made available by each project. Downloaded and installed files are stored locally on the user's computer, in locations defined by the application and the respective projects.

Each source project controls the content it publishes and its availability. RunnerAuto does not independently verify all rights associated with every file and does not exercise editorial control over the repositories it accesses.

3. User responsibility

Before downloading or using any port, package, or associated file, users should verify that they have the required licenses, permissions, or other rights and that their use complies with applicable terms.

The MIT License for RunnerAuto applies only to this application's original code. It does not grant rights to third-party ports, games, files, or other materials.

Users are responsible for their decisions to download, install, and use third-party content, including the consequences of any unauthorized use. RunnerAuto is intended for lawful use and does not grant a license or authorization to third-party content.

4. Disclaimer of warranties and limitation of liability

RunnerAuto is provided "AS IS", without express or implied warranties, to the maximum extent permitted by applicable law. The authors and copyright holders of RunnerAuto are not liable for direct, indirect, incidental, or consequential damages, including loss of saves, presets, or other data, software failures, device damage, or claims related to the use of or inability to use the application or content obtained through it, except where such a limitation is not permitted by applicable law.

5. No affiliation and trademarks

RunnerAuto is an independent project. It is not affiliated with, endorsed by, or sponsored by game developers, publishers, platform owners, or maintainers of the repositories it accesses. Trademarks, logos, game names, and titles belong to their respective owners and are used only to identify the corresponding projects or products.

6. DMCA and copyright notices

RunnerAuto respects third-party intellectual property rights. Since it does not host these files, takedown requests—including notices under the U.S. Digital Millennium Copyright Act (DMCA) or equivalent laws—should be sent to the service hosting the content (for example, GitHub) or to the repository maintainers. RunnerAuto has no authority to remove files from repositories it does not administer.

This notice is for informational purposes only, is not legal advice, and does not replace an assessment of the laws and circumstances applicable to each case."#;

const ABOUT_LEGAL_NOTICE_ES: &str = r#"1. Qué es RunnerAuto

RunnerAuto es una herramienta de código abierto para automatizar la gestión de ports — versiones adaptadas de juegos o aplicaciones — y herramientas relacionadas. Ayuda a consultar versiones, descargar paquetes publicados por terceros, instalarlos y actualizarlos, y respaldar datos locales como partidas guardadas y presets. Las fuentes son repositorios de terceros, por ejemplo, GitHub.

2. RunnerAuto no aloja contenido de terceros

RunnerAuto no crea, aloja ni mantiene copias de ports o juegos en servidores propios, y no actúa como distribuidor de archivos de terceros. Funciona como cliente: consulta repositorios públicos y transfiere al ordenador del usuario los archivos que cada proyecto pone a disposición. Los archivos descargados e instalados se almacenan localmente en el equipo del usuario, en las ubicaciones definidas por la aplicación y los respectivos proyectos.

Cada proyecto de origen controla el contenido que publica y su disponibilidad. RunnerAuto no verifica de forma independiente todos los derechos asociados a cada archivo ni ejerce control editorial sobre los repositorios que consulta.

3. Responsabilidad del usuario

Antes de descargar o utilizar cualquier port, paquete o archivo asociado, el usuario debe comprobar que dispone de las licencias, permisos u otros derechos necesarios y que su uso cumple los términos aplicables.

La licencia MIT de RunnerAuto se aplica únicamente al código original de esta aplicación. No concede derechos sobre ports, juegos, archivos ni otros materiales de terceros.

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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        APP_ICON_THEME_DARK.store(self.pal.dark as usize, std::sync::atomic::Ordering::Release);
        let hidden_at_frame_start = self.hidden_to_tray || self.edge_dock.hidden()
            || launcher_window_minimized(ctx);
        // Background gaming does not need an unsolicited connectivity probe. In-flight
        // requests and explicit user actions still use their existing worker paths.
        let focused_at_frame_start = ctx.input(|input| input.viewport().focused.unwrap_or(true));
        if !hidden_at_frame_start && !(self.config.smart_game_mode && self.game_is_running() && !focused_at_frame_start) {
            self.tick_connection();
        }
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
                self.status = format!("Falha: {} ({}) após {}s.", hresult_name, code_text, secs);
                self.error_dialog = Some(format!(
                    "{}\n{} Fique tranquilo: uma falha ao iniciar não significa necessariamente que a instalação ou os arquivos do jogo estejam danificados. Na primeira execução, shaders e pipelines podem ainda estar sendo preparados. Tente novamente; os caches já gravados poderão ser reaproveitados.\n\nCódigo: {}\nDuração: {} s\nLauncher: {}\n{}\n\n{}\n\nTrecho final do log do launcher:\n{}\n\nLog de diagnóstico: {}",
                    error_id, friendly, code_text, secs,
                    launcher_name, install_context,
                    runtime_summary,
                    if launch_tail.is_empty() { "(nenhuma saída capturada pelo launcher)".to_string() } else { launch_tail },
                    log_path
                ));
                self.retry_action = retry_after_failure;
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
                    self.active_game_session_key = None;
                    self.status = self.tr(
                        "O launcher terminou, mas o processo do jogo não foi detectado. Confira a pasta do jogo.",
                        "The launcher exited, but the game process was not detected. Check the game folder.",
                        "El launcher terminó, pero no se detectó el proceso del juego. Revise la carpeta."
                    ).to_string();
                }
            } else if self.game_process.is_some() && self.external_game_pid.is_none() {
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
        let modal_active = self.install_location_dialog.is_some() || self.play_dialog.is_some()
            || self.cache_dialog.is_some() || self.uninstall_dialog.is_some() || self.engine_uninstall_dialog.is_some()
            || self.import_dialog.is_some() || self.preset_import_dialog.is_some() || self.port_bundle_import_dialog.is_some()
            || self.error_dialog.is_some() || self.rollback_dialog.is_some() || self.confirm_reset.is_some()
            || self.reset_settings_dialog || self.installing || self.show_notifications || self.app_update.dialog_open();
        let select_open = ctx.data_mut(|data| {
            let id = egui::Id::new("runnerauto_edge_select_open");
            let open = data.get_temp::<bool>(id).unwrap_or(false);
            data.insert_temp(id, false); open
        });
        let block_hide = modal_active || select_open || ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open())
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
        if ctx.input(|i| i.key_pressed(egui::Key::D) && i.modifiers.ctrl) {
            self.layout_debug = !self.layout_debug;
            ctx.request_repaint();
        }
        let horizontal_margin = (viewport_width * 0.035).clamp(16.0, 40.0);
        // Sobre o fundo com imagem/aurora, o fio divisor padrão do painel cortaria a arte de ponta a ponta.
        egui::TopBottomPanel::top("header")
            .show_separator_line(!transparent_panels)
            .frame(Frame { fill: panel_fill, inner_margin: Margin::symmetric(horizontal_margin, 12.0), ..Default::default() })
            .show(ctx, |ui| {
                // Não espelhar a hierarquia do cabeçalho em árabe: isso invertia navegação,
                // controles e espaçamentos. Somente os glifos árabes são preparados em RTL.
                self.draw_header(ui);
            });
        egui::TopBottomPanel::bottom("status")
            .show_separator_line(!transparent_panels)
            .frame(Frame { fill: panel_fill, inner_margin: Margin::symmetric(horizontal_margin, 0.0), ..Default::default() })
            .show(ctx, |ui| {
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
                let version = concat!("RUNNERAUTO ", env!("CARGO_PKG_VERSION"), " | R3.12.15 GALLERY + ABOUT");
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
        let content_margin = if self.screen == Screen::Home { style::HOME_GALLERY_PAGE_MARGIN } else { horizontal_margin };
        egui::CentralPanel::default()
            .frame(Frame { fill: panel_fill, inner_margin: Margin { left: content_margin, right: 4.0, top: 8.0, bottom: 0.0 }, ..Default::default() })
            .show(ctx, |ui| {
                let render_content = |ui: &mut egui::Ui, this: &mut RunnerAutoApp| {
                // Preferência global do Multi Card Glow Hover (persistida em aparência).
                style::glow::set_enabled(ui.ctx(), this.config.multi_card_glow_hover_enabled
                    && !smart_game_mode::quiet_visuals(this.config.smart_game_mode, this.game_is_running(), focused));
                // Grupo do brilho dos cartões (equivalente ao `#cards` do CodePen): a área central inteira.
                style::glow::update_group(ui.ctx(), ui.max_rect(), ui.layer_id());
                // Barra flutuante: não reserva largura, então o conteúdo não se desloca quando ela aparece.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
                egui::ScrollArea::vertical()
                    .id_salt("runnerauto-main-content")
                    .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| Frame::none().inner_margin(Margin { right: (content_margin - 4.0).max(12.0), ..Default::default() }).show(ui, |ui| {
                        match this.screen {
                            Screen::Home => this.draw_home(ui),
                            Screen::Installed => this.draw_installed(ui),
                            Screen::GameSettings => this.draw_game_settings(ui),
                            Screen::Settings => this.draw_settings(ui),
                            Screen::Help => this.with_page_panel(ui, |this, ui| this.draw_help(ui)),
                        }
                        // Respiro final igual em todas as telas: o último container nunca encosta no rodapé.
                        ui.add_space(style::page_bottom_gap(viewport_width));
                    }));
                };
                // Não espelhar toda a árvore de widgets em árabe. O egui não oferece BiDi
                // completo nesta versão; manter o fluxo da UI evita inversão de colunas/combos.
                render_content(ui, self);
            });
        self.draw_dialogs(ctx);
        self.draw_rollback(ctx);
        self.draw_app_update_dialog(ctx);
        self.draw_notification_center(ctx);
        self.draw_notification_toast(ctx);
        self.draw_install_overlay(ctx);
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

fn compatible_message(project: ProjectKind, platform: TargetOs, gpu: GpuVendor) -> &'static str {
    match (project, platform, gpu) {
        (ProjectKind::LarpNeo, TargetOs::Windows, GpuVendor::Nvidia | GpuVendor::Amd) => "Nenhuma pré-release do LarpCity Neo com pacote compatível com esta GPU foi encontrada. Verifique a release ou sua conexão.",
        (ProjectKind::LarpNeo, TargetOs::Linux, _) => "O LarpCity Neo é experimental e publica pacotes somente para Windows. Use o LarpCity principal para Linux / Proton.",
        (ProjectKind::LarpNeo, TargetOs::Windows, GpuVendor::Intel | GpuVendor::Unknown) => "O LarpCity Neo não possui pacote recomendado para a GPU detectada. Requer Windows NVIDIA ou AMD.",
        (ProjectKind::LarpAmd, TargetOs::Linux, _) => "O repositório LARP AMD consultado não publica um pacote Linux compatível. Selecione LarpCity para Linux / Proton.",
        (ProjectKind::LarpAmd, TargetOs::Windows, GpuVendor::Nvidia) => "O pacote LARP AMD é direcionado a Radeon. Para NVIDIA, escolha uma build LarpCity compatível.",
        (ProjectKind::LarpAmd, TargetOs::Windows, GpuVendor::Intel) => "Não foi identificada uma versão LARP AMD recomendada para GPU Intel.",
        (ProjectKind::LarpCity, TargetOs::Windows, GpuVendor::Intel) => "Não há pacote Windows específico para GPU Intel detectado. Builds NVIDIA e AMD são bloqueadas neste hardware.",
        _ => "Nenhuma release com pacote compatível foi encontrada. Verifique sua conexão e confirme se a GPU foi detectada corretamente.",
    }
}

fn cpu_supports_avx2() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    { std::is_x86_feature_detected!("avx2") }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    { false }
}

fn external_engine_is_compatible(project: HomeProjectCard, platform: TargetOs, gpu: GpuVendor, avx2: bool) -> bool {
    if platform != TargetOs::Windows || !project_registry::supports_gpu(project, gpu) {
        return false;
    }
    // O VODKA depende de AVX2; os demais projetos não recebem essa restrição adicional.
    if project == HomeProjectCard::Vodka && !avx2 {
        return false;
    }
    true
}

/// Unknown AMD model names are not proof of incompatible hardware. Retain the
/// documented generation requirement for explicitly recognized older models.
fn external_engine_hardware_compatible(project: HomeProjectCard, platform: TargetOs, gpu: GpuVendor, avx2: bool, names: &[String]) -> bool {
    if !external_engine_is_compatible(project, platform, gpu, avx2) { return false; }
    if project == HomeProjectCard::Vodka && gpu == GpuVendor::Intel && !names.iter().any(|name| name.to_ascii_lowercase().contains("arc")) { return false; }
    if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::Jaxe) && gpu == GpuVendor::Amd {
        let known_new = vodka_amd_gpu_is_rdna2_plus(names);
        let known_old = !known_new && names.iter().any(|name| {
            let name = name.to_ascii_lowercase().replace('-', " ");
            ["rx 4", "rx 5", "vega", "radeon vii", "r9 ", "r7 "].iter().any(|model| name.contains(*model))
        });
        if known_old { return false; }
    }
    true
}

/// Normalize only the effective runtime settings, not the persisted user preset.
fn effective_engine_preset(project: HomeProjectCard, gpu: GpuVendor, mut preset: EnginePreset) -> EnginePreset {
    if project == HomeProjectCard::Vodka && gpu != GpuVendor::Nvidia {
        if preset.upscaler == EngineUpscalerMode::Native { preset.upscaler = EngineUpscalerMode::Auto; }
    }
    preset
}

fn external_engine_gpu_group(project: HomeProjectCard, gpu: GpuVendor) -> Result<&'static str> {
    if !project_registry::supports_gpu(project, gpu) {
        let message = match project {
            HomeProjectCard::Jaxe => "JAXE requer GPU AMD Radeon RX 6000 ou mais recente.",
            HomeProjectCard::MiniXs => "MiniXS requer GPU AMD ou NVIDIA.",
            HomeProjectCard::Vodka => "VODKA requer NVIDIA ou Radeon RDNA2+, Windows x64 e CPU com AVX2.",
            HomeProjectCard::SherexAmd => "Sherex AMD requer GPU AMD Radeon.",
            HomeProjectCard::ProjectKovak | HomeProjectCard::Shadder => "Este projeto não declara compatibilidade com a GPU selecionada.",
            _ => "Projeto não é um port CLI externo.",
        };
        bail!(message);
    }
    project_registry::gpu_group(gpu).context("GPU não possui grupo de instalação conhecido.")
}

fn external_engine_install_parent(root: &Path, project: HomeProjectCard, gpu: GpuVendor) -> Result<PathBuf> {
    let group = external_engine_gpu_group(project, gpu)?;
    let engine_slug = project.engine_slug().context("Projeto não é um motor CLI externo.")?;
    Ok(root.join("ports").join(group).join(engine_slug))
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
    let Ok(ports_root) = fs::canonicalize(root.join("ports")) else { return false; };
    let Ok(install_path) = fs::canonicalize(&record.path) else { return false; };
    let Ok(relative) = install_path.strip_prefix(&ports_root) else { return false; };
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
    let executable = WalkDir::new(&install_path).max_depth(12).into_iter().filter_map(|item| item.ok())
        .find(|item| item.file_type().is_file()
            && item.file_name().to_string_lossy().eq_ignore_ascii_case(executable_name))
        .map(|item| item.path().to_path_buf())
        .or_else(|| record.executable.canonicalize().ok()
            .filter(|path| path.starts_with(&install_path) && path.is_file()));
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
        HomeProjectCard::ProjectKovak => record.executable.file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("kovak.exe")),
        HomeProjectCard::Shadder => record.executable.file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("shadder-v10-engine.exe")),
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
        platform: TargetOs::Windows,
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
    if record.project != HomeProjectCard::MiniXs { return Ok(()); }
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

fn install_external_engine_package(project: HomeProjectCard, source: &Path, root: &Path, gpu: GpuVendor, release: Option<&str>, tx: &Sender<WorkerEvent>) -> Result<ExternalEngineInstallation> {
    use std::io::Read;

    if !source.is_file() { bail!("O arquivo selecionado não existe."); }
    ensure_runnerauto_layout(root)?;
    let install_parent = external_engine_install_parent(root, project, gpu)?;
    fs::create_dir_all(&install_parent)?;
    let installed_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let folder_stamp = Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let destination = install_parent.join(match release { Some(tag) => format!("{}-{}", ops::safe_filename(tag), folder_stamp), None => folder_stamp });
    fs::create_dir(&destination)?;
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
        HomeProjectCard::Vodka => {
            if source.extension().and_then(|x| x.to_str()).map(|x| !x.eq_ignore_ascii_case("zip")).unwrap_or(true) {
                bail!("Para VODKA, selecione o pacote vodka-win64.zip.");
            }
            extract_zip_safe(source, &destination).context("Não foi possível extrair o pacote VODKA.")?;
            // O launcher/runtime oficial precisa permanecer junto aos demais arquivos do ZIP.
            // Normaliza wrappers de versão para que a instalação e a remoção usem a raiz gerenciada.
            let discovered = WalkDir::new(&destination).max_depth(10).into_iter()
                .filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("vodka.exe"))
                .map(|entry| entry.path().to_path_buf())
                .context("O ZIP selecionado não contém vodka.exe. Selecione o pacote de runtime vodka-win64.zip.")?;
            let target = flatten_vodka_package_tree(&destination, &discovered)?;
            let mut file = File::open(&target).context("Não foi possível abrir vodka.exe após extrair o pacote.")?;
            let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("vodka.exe está vazio ou truncado.")?;
            if &signature != b"MZ" { bail!("vodka.exe não possui assinatura PE válida. Verifique o asset vodka-win64.zip da release oficial."); }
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
            if !project_registry::package_name_matches(project, &filename) { bail!("O pacote deve ser o asset oficial SHADDER-v10.0-Windows.zip."); }
            extract_zip_safe(source, &destination).context("Não foi possível extrair SHADDER v10.0.")?;
            let runtime = WalkDir::new(&destination).max_depth(12).into_iter().filter_map(|entry| entry.ok())
                .find(|entry| entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("shadder-v10-engine.exe"))
                .map(|entry| entry.path().to_path_buf()).context("A release SHADDER não contém shadder-v10-engine.exe; Shadder.exe não será usado como substituto.")?;
            let mut file = File::open(&runtime)?; let mut signature = [0u8; 2];
            file.read_exact(&mut signature).context("shadder-v10-engine.exe truncado.")?;
            if &signature != b"MZ" { bail!("shadder-v10-engine.exe não possui assinatura PE/Windows válida."); }
            runtime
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
    let manifest = destination.join("runnerauto-engine.json");
    fs::write(&manifest, serde_json::to_vec_pretty(&record)?)
        .context("Não foi possível gravar o manifesto da instalação do motor.")?;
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

fn uninstall_external_engine_installation(record: &ExternalEngineInstallation, root: &Path) -> Result<PathBuf> {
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
        bail!("O caminho registrado para o port não é uma pasta. Nenhum arquivo foi removido.");
    }

    let target = fs::canonicalize(&record.path).context("Não foi possível resolver a pasta desta instalação.")?;

    // A remoção não depende da matriz de GPU usada para instalar/executar o port. Isso é
    // especialmente importante para VODKA: uma cópia AMD experimental/legada deve continuar
    // removível mesmo que a versão atual do RunnerAuto não ofereça instalação AMD.
    // A estrutura real ports/<GPU>/<PORT>/<versão> é validada separadamente.
    let ports_root = target.ancestors().skip(1)
        .find(|ancestor| ancestor.file_name().is_some_and(|name| path_component_eq_os(name, std::ffi::OsStr::new("ports"))))
        .map(Path::to_path_buf)
        .context("Por segurança, só é permitido remover instalações dentro de uma pasta ports gerenciada.")?;
    let relative = target.strip_prefix(&ports_root)
        .context("Não foi possível validar a estrutura da instalação.")?;
    let parts: Vec<_> = relative.components().collect();
    if parts.len() != 3 || parts[2].as_os_str().to_string_lossy().eq_ignore_ascii_case("SDK") || !path_component_eq_os(parts[1].as_os_str(), std::ffi::OsStr::new(
        record.project.engine_slug().context("Projeto não é um motor CLI externo.")?
    )) {
        bail!("A estrutura da instalação não corresponde ao port registrado. Nenhum arquivo foi removido.");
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
    let configured_ports = fs::canonicalize(root.join("ports")).ok();
    let under_configured_root = configured_ports.as_ref()
        .is_some_and(|ports| path_is_within_os_semantics(&target, ports));
    if !under_configured_root && !external_engine_manifest_matches(record, &target) {
        bail!("A instalação está fora da pasta raiz configurada e não possui um manifesto válido do RunnerAuto. Nenhum arquivo foi removido.");
    }

    fs::remove_dir_all(&target).with_context(|| format!("Não foi possível remover {}", target.display()))?;
    Ok(record.path.clone())
}

fn engine_release_supported_for_gpu(project: HomeProjectCard, gpu: GpuVendor, release: &GithubRelease) -> bool {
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
    if let Err(primary_error) = download_asset(&asset, &target, tx) {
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
    let verified_sha256 = match verify_release_asset_sha256(&asset, &checksum_sources, &target, &folder, auto_sha256, tx) {
        Ok(hash) => hash,
        Err(error) => {
            // Um pacote com hash divergente não deve permanecer como download utilizável.
            let _ = fs::remove_file(&target);
            return Err(error);
        }
    };
    if verified_sha256.is_some() { install_step(tx, InstallStage::Integrity, true); }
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
    fs::write(record.path.join("runnerauto-engine.json"), serde_json::to_vec_pretty(&record)?)?;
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
    let ports_root = root.join("ports");
    fs::create_dir_all(&ports_root)?;
    let mut remaps: Vec<(PathBuf, PathBuf)> = Vec::new();

    // Migra o layout legado Engines/<motor>/<versão>.
    let legacy_engines = root.join("Engines");
    migrate_engine_container_children(&legacy_engines, &ports_root, detected_gpu, &mut remaps)?;

    // Migra o layout anterior ports/<motor>/<versão> para ports/<GPU>/<motor>/<versão>.
    for engine_root in [ports_root.join("MiniXS"), ports_root.join("VODKA"), ports_root.join("Sherex-AMD"), ports_root.join("JAXE"), ports_root.join("Project-Kovak"), ports_root.join("SHADDER")] {
        migrate_one_engine_container(&engine_root, &ports_root, detected_gpu, &mut remaps)?;
    }

    // Organiza downloads CLI antigos que ainda não possuíam a categoria de GPU.
    let old_download_ports = root.join("Download").join("ports");
    if old_download_ports.is_dir() {
        for (slug, project) in [("MiniXS", HomeProjectCard::MiniXs), ("VODKA", HomeProjectCard::Vodka), ("Sherex-AMD", HomeProjectCard::SherexAmd), ("JAXE", HomeProjectCard::Jaxe), ("Project-Kovak", HomeProjectCard::ProjectKovak), ("SHADDER", HomeProjectCard::Shadder)] {
            let old = old_download_ports.join(slug);
            if !old.is_dir() { continue; }
            let gpu = match project {
                HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
                HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => detected_gpu,
                HomeProjectCard::Vodka => GpuVendor::Nvidia,
                HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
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
                HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => Some(GpuVendor::Amd),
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
                HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => Some(GpuVendor::Amd),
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
            HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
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
    } else if slug.eq_ignore_ascii_case("Sherex-AMD") {
        HomeProjectCard::SherexAmd
    } else if slug.eq_ignore_ascii_case("JAXE") {
        HomeProjectCard::Jaxe
    } else { return Ok(()); };
    let gpu = match project {
        HomeProjectCard::MiniXs if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia) => detected_gpu,
        HomeProjectCard::Vodka if matches!(detected_gpu, GpuVendor::Amd | GpuVendor::Nvidia | GpuVendor::Intel) => detected_gpu,
        HomeProjectCard::Vodka => GpuVendor::Nvidia,
        HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe => GpuVendor::Amd,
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
/// Todos os projetos instalados ficam em `ports`; downloads, cache, logs e backups têm pastas próprias.
fn ensure_runnerauto_layout(root: &Path) -> Result<()> {
    for folder in ["logs", "ports", "Download", "Download/ports", "data", "cache", "Backup-Preset"] {
        fs::create_dir_all(root.join(folder))
            .with_context(|| format!("Não foi possível preparar a pasta {}", root.join(folder).display()))?;
    }
    Ok(())
}

/// Remove somente os diretórios vazios que versões anteriores criavam antecipadamente.
/// Nunca remove arquivos, releases, SDKs ou árvores recursivamente.
fn prune_legacy_empty_project_folders(root: &Path) {
    for category in ["ports", "Download/ports"] {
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
    for category in ["ports", "Download/ports", "data", "cache", "logs", "Backup-Preset"] {
        assert_eq!(fs::read_dir(root.join(category)).unwrap().count(), 0);
    }
    let empty = root.join("ports/AMD/MiniXS");
    let installed = root.join("ports/AMD/VODKA/SDK");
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
    ProjectDirs::from("br", "RunnerAuto", "RunnerAuto").map(|p| p.config_dir().join("settings.json"))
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
            let Some(config) = recovered else { return UserConfig::default(); };
            eprintln!("RunnerAuto: configuração recuperada de backup; arquivo principal preservado.");
            return config;
        }
    };
    let previous_count = config.external_engine_installations.len();
    let stale_paths: HashSet<PathBuf> = config.external_engine_installations.iter()
        .filter(|record| record.project == HomeProjectCard::LegacyUnsupported)
        .map(|record| record.path.clone()).collect();
    config.external_engine_installations.retain(|record| record.project != HomeProjectCard::LegacyUnsupported);
    if config.active_engine_path.as_ref().map(|path| stale_paths.contains(path)).unwrap_or(false) {
        config.active_engine_path = None;
    }
    if config.external_engine_installations.len() != previous_count {
        save_config(&config);
    }
    config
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
    let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f");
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
    // Keep only the two most recent backups. Avoid unbounded growth when sliders
    // and other frequently edited controls save settings repeatedly.
    if let Ok(entries) = fs::read_dir(parent) {
        let mut backups: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|candidate| candidate.file_name().and_then(|n| n.to_str())
                .map(|n| n.starts_with("settings.json.bundle-") && n.ends_with(".bak"))
                .unwrap_or(false)).collect();
        backups.sort();
        let remove_count = backups.len().saturating_sub(2);
        for obsolete in backups.into_iter().take(remove_count) {
            if let Err(error) = fs::remove_file(&obsolete) {
                eprintln!("RunnerAuto: não foi possível remover backup antigo {}: {error}", obsolete.display());
            }
        }
    }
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
    let names: Vec<String> = {
        let output = Command::new("sh").args(["-c", "lspci -nn 2>/dev/null | grep -Ei 'VGA|3D|Display'"]).output().ok();
        output.map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned).collect()).unwrap_or_else(|| {
            fs::read_dir("/sys/class/drm").ok().into_iter().flatten().flatten().filter_map(|entry| fs::read_to_string(entry.path().join("device/vendor")).ok()).collect()
        })
    };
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
            Ok((releases, warning)) => {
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

fn release_client() -> Result<Client> {
    Ok(Client::builder().connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(45)).user_agent(USER_AGENT).build()?)
}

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
            html_url: Some(release_url),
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
            html_url: Some(release_url),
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
    if matches!(project, ProjectKind::LarpCity | ProjectKind::LarpNeo) { output.sort_by_key(|o| o.release.prerelease); }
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
            TargetOs::Linux => name.contains("linux") || name.contains("proton"),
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
            html_url: None,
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
    fn console_is_hidden_and_auto_minimize_is_enabled_by_default() {
        let config = UserConfig::default();
        assert!(!config.show_port_cmd_windows);
        assert!(config.minimize_on_game_start);
        assert!(!config.minimize_to_tray);
    }

    #[test]
    fn console_visibility_defaults_off_when_missing_and_preserves_saved_choices() {
        let mut json = serde_json::to_value(UserConfig::default()).unwrap();
        json.as_object_mut().unwrap().remove("show_port_cmd_windows");
        assert!(!serde_json::from_value::<UserConfig>(json.clone()).unwrap().show_port_cmd_windows);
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
        assert_eq!(HomeProjectCard::ALL.len(), 9);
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
            HomeProjectCard::MiniXs, HomeProjectCard::Vodka, HomeProjectCard::Jaxe,
            HomeProjectCard::SherexAmd, HomeProjectCard::ProjectKovak, HomeProjectCard::Shadder,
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
            published_at: None, html_url: None, prerelease: false,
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
        let destination = temp.path().join("ports/AMD/VODKA/v0.7.0-test");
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
        assert_eq!(HomeProjectCard::MiniXs.badge(UiLocale::PtBr), "Motor");
        assert_eq!(HomeProjectCard::MiniXs.badge(UiLocale::En), "Engine");
        assert_eq!(HomeProjectCard::Vodka.badge(UiLocale::Es), "AMD · NVIDIA");
        assert_eq!(HomeProjectCard::Vodka.hardware(UiLocale::PtBr), "AMD / NVIDIA");
        assert_eq!(HomeProjectCard::SherexAmd.hardware(UiLocale::PtBr), "AMD Radeon");
        assert_eq!(HomeProjectCard::LarpAmd.hardware(UiLocale::PtBr), "Somente AMD");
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
        assert_eq!(style::home_columns_for_width(1120.0), 3);
        assert_eq!(style::home_columns_for_width(1119.0), 2);
        assert_eq!(style::home_columns_for_width(900.0), 2);
        assert_eq!(style::home_columns_for_width(700.0), 2);
        assert_eq!(style::home_columns_for_width(699.0), 1);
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
        record.path = PathBuf::from("ports/AMD/MiniXS/legacy");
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
            root.join("ports").join("AMD").join("MiniXS")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::MiniXs, GpuVendor::Nvidia).unwrap(),
            root.join("ports").join("NVIDIA").join("MiniXS")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::Vodka, GpuVendor::Nvidia).unwrap(),
            root.join("ports").join("NVIDIA").join("VODKA")
        );
        assert_eq!(
            external_engine_install_parent(&root, HomeProjectCard::Vodka, GpuVendor::Amd).unwrap(),
            root.join("ports").join("AMD").join("VODKA")
        );
        assert_eq!(external_engine_install_parent(&root, HomeProjectCard::SherexAmd, GpuVendor::Amd).unwrap(), root.join("ports").join("AMD").join("Sherex-AMD"));
        assert!(external_engine_install_parent(&root, HomeProjectCard::SherexAmd, GpuVendor::Nvidia).is_err());
        assert_eq!(external_engine_install_parent(&root, HomeProjectCard::Jaxe, GpuVendor::Amd).unwrap(), root.join("ports").join("AMD").join("JAXE"));
        assert!(external_engine_install_parent(&root, HomeProjectCard::Jaxe, GpuVendor::Nvidia).is_err());
        assert!(external_engine_install_parent(&root, HomeProjectCard::MiniXs, GpuVendor::Intel).is_err());
    }

    #[test]
    fn external_engine_compatibility_requires_supported_os_gpu_and_cpu() {
        assert!(external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Nvidia, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::MiniXs, TargetOs::Linux, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Nvidia, false));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Vodka, TargetOs::Linux, GpuVendor::Nvidia, true));
        assert!(external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::SherexAmd, TargetOs::Linux, GpuVendor::Amd, true));
        assert!(external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Amd, false));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Nvidia, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Windows, GpuVendor::Intel, true));
        assert!(!external_engine_is_compatible(HomeProjectCard::Jaxe, TargetOs::Linux, GpuVendor::Amd, true));
    }

    #[test]
    fn home_layout_breakpoints_keep_every_column_in_the_flow() {
        assert_eq!(style::home_columns_for_width(0.0), 1);
        assert_eq!(style::home_columns_for_width(699.9), 1);
        assert_eq!(style::home_columns_for_width(700.0), 2);
        assert_eq!(style::home_columns_for_width(1119.9), 2);
        assert_eq!(style::home_columns_for_width(1120.0), 3);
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
    if !asset_is_compatible(option.project, &option.release, &option.asset, platform, gpu) {
        bail!("O pacote {} não é compatível com a plataforma/GPU selecionada; a instalação foi bloqueada.", option.asset.name);
    }
    fs::create_dir_all(&install_root).with_context(|| format!("Não foi possível criar {}", install_root.display()))?;
    let folder_name = format!("{}-{}-{}", option.project.slug(), match platform { TargetOs::Windows => "Windows", TargetOs::Linux => "Linux" }, match gpu { GpuVendor::Amd => "AMD", GpuVendor::Nvidia => "NVIDIA", GpuVendor::Intel => "Intel", GpuVendor::Unknown => "GPU" });
    let ports_root = install_root.join("ports");
    fs::create_dir_all(&ports_root)?;
    let gpu_group = project_registry::gpu_group(gpu);
    let install_parent = gpu_group.map(|group| ports_root.join(group)).unwrap_or_else(|| ports_root.clone());
    fs::create_dir_all(&install_parent)?;
    let destination = install_parent.join(&folder_name);
    let is_update_asset = option.asset.name.to_ascii_lowercase().contains("update");
    if is_update_asset && !destination.exists() {
        bail!("O pacote {} é apenas UPDATE e não existe uma instalação para atualizar.", option.asset.name);
    }

    ensure_runnerauto_layout(&install_root)?;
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
    install_step(&tx, InstallStage::PrepareVersion, true);
    install_step(&tx, InstallStage::ActivateVersion, false);
    if destination.exists() {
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
        fs::rename(&new_tree, &destination).with_context(|| "Não foi possível finalizar a instalação.")?;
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

fn download_asset(asset: &GithubAsset, target: &Path, tx: &Sender<WorkerEvent>) -> Result<()> {
    let client = Client::builder().timeout(Duration::from_secs(600)).user_agent(USER_AGENT).build()?;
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
        if length > MAX_ARCHIVE_BYTES { bail!("O pacote excede o limite de download configurado."); }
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
        let mut last_sent = 0u64;
        loop {
            let count = response.read(&mut buffer)?;
            if count == 0 { break; }
            done = done.checked_add(count as u64).context("Tamanho de download inválido.")?;
            if done > MAX_ARCHIVE_BYTES { bail!("O pacote excede o limite de download configurado."); }
            file.write_all(&buffer[..count])?;
            if total > 0 && (done - last_sent).saturating_mul(200) >= total {
                last_sent = done;
                let _ = tx.send(WorkerEvent::Progress(done, total));
            }
        }
        if expected.is_some_and(|length| length != done) || (asset.size != 0 && asset.size != done) || done == 0 {
            bail!("Download incompleto: {} bytes recebidos.", done);
        }
        file.flush()?;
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
    let _ = tx.send(WorkerEvent::Progress(done, total.max(done)));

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
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let relative = entry.enclosed_name().context("O ZIP contém um caminho inválido ou externo.")?;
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
        let relative = entry.enclosed_name().context("Caminho inválido no ZIP.")?.to_path_buf();
        let output = destination.join(&relative);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
            // Refuse pre-existing symlinks/junctions that could redirect writes.
            let resolved = fs::canonicalize(parent)?;
            if !resolved.starts_with(&canonical_destination) {
                bail!("Destino do ZIP redirecionado para fora da pasta permitida.");
            }
        }
        if entry.is_dir() {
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


fn uninstall_installation(record: &Installation, preserve_save: bool) -> Result<(String, String)> {
    let install_root = &record.install_root;
    if !record.path.exists() {
        return Ok((record.id.clone(), String::new()));
    }
    let canonical_root = fs::canonicalize(install_root).unwrap_or_else(|_| install_root.to_path_buf());
    let canonical_target = fs::canonicalize(&record.path).context("Não foi possível validar o diretório da instalação.")?;
    if canonical_target == canonical_root || !canonical_target.starts_with(&canonical_root) {
        bail!("Por segurança, o RunnerAuto só remove subpastas dentro do diretório de instalação configurado.");
    }

    let mut backup_path = String::new();
    let profile_path = record.path.join("data").join(SAVE_PROFILE);
    if preserve_save && profile_path.is_dir() {
        let backups = install_root.join("Backups");
        fs::create_dir_all(&backups)?;
        let backup = backups.join(format!("{}-{}-{}", record.id, ops::safe_filename(&record.version), Local::now().format("%Y%m%d-%H%M%S")));
        fs::create_dir_all(&backup)?;
        ops::copy_tree_merge(&profile_path, &backup.join(SAVE_PROFILE))?;
        backup_path = backup.to_string_lossy().to_string();
    }
    fs::remove_dir_all(&record.path).with_context(|| "Não foi possível remover a pasta. Feche o jogo/launcher e tente novamente.")?;
    Ok((record.id.clone(), backup_path))
}

fn configure_game(record: &Installation, game_dir: &Path) -> Result<String> {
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

    Ok(format!("Pasta do jogo configurada em segundo plano: {}", normalized.display()))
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
    { Command::new("explorer").arg(path).spawn()?; }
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

    const WM_DESTROY: u32 = 0x0002;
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

    fn notify_data(hwnd: Hwnd, icon: Hicon) -> NotifyIconDataW {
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
        for (slot, ch) in data.sz_tip.iter_mut().zip("RunnerAuto · clique para restaurar".encode_utf16()) {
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

    pub fn run(actions: Sender<TrayAction>, stop: Receiver<()>, ctx: egui::Context) {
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
            let mut data = notify_data(hwnd, icon);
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
    fn external_engine_uninstall_removes_only_the_registered_port_leaf() {
        let root = unique_test_root("external-engine-uninstall");
        let path = root.join("ports").join("AMD").join("MiniXS").join("install-1");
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
        let removed = uninstall_external_engine_installation(&record, &root).unwrap();
        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(root.join("ports/AMD/MiniXS").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vodka_uninstall_removes_only_the_registered_version_and_keeps_the_port_root() {
        let root = unique_test_root("vodka-uninstall");
        let path = root.join("ports").join("NVIDIA").join("VODKA").join("0.7.3");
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

        let removed = uninstall_external_engine_installation(&record, &root).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(root.join("ports/NVIDIA/VODKA").is_dir());
        assert!(root.join("ports/NVIDIA").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vodka_amd_legacy_installation_can_be_uninstalled_without_enabling_amd_execution() {
        let root = unique_test_root("vodka-amd-legacy-uninstall");
        let path = root.join("ports").join("AMD").join("VODKA").join("v0.7.0-experimental");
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

        // Radeon RDNA2+ é elegível para o perfil experimental; remover a pasta da versão
        // continua restrito ao caminho gerenciado e não apaga a raiz do port.
        assert!(project_registry::supports_gpu(HomeProjectCard::Vodka, GpuVendor::Amd));
        let removed = uninstall_external_engine_installation(&record, &root).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(root.join("ports/AMD/VODKA").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_engine_uninstall_accepts_managed_installation_after_install_root_changes() {
        let old_root = unique_test_root("external-engine-old-root");
        let new_root = unique_test_root("external-engine-new-root");
        let path = old_root.join("ports").join("NVIDIA").join("VODKA").join("install-1");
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

        let removed = uninstall_external_engine_installation(&record, &new_root).unwrap();

        assert_eq!(removed, path);
        assert!(!removed.exists());
        assert!(old_root.join("ports/NVIDIA/VODKA").is_dir());
        fs::remove_dir_all(old_root).unwrap();
        if new_root.exists() { fs::remove_dir_all(new_root).unwrap(); }
    }

    #[test]
    fn external_engine_uninstall_cleans_registration_when_installation_folder_is_missing() {
        let root = unique_test_root("external-engine-uninstall-stale");
        fs::create_dir_all(root.join("ports")).unwrap();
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
        let result = uninstall_external_engine_installation(&record, &root).unwrap();
        assert_eq!(result, missing);
        assert!(!result.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_prunes_stale_external_engine_records_and_keeps_valid_ports() {
        let root = unique_test_root("external-engine-prune-stale");
        let valid_path = root.join("ports").join("AMD").join("MiniXS").join("valid-install");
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
        let path = root.join("ports").join("AMD").join("MiniXS").join("missing-exe");
        fs::create_dir_all(&path).unwrap();
        let record = ExternalEngineInstallation {
            project: HomeProjectCard::MiniXs,
            gpu: Some(GpuVendor::Amd),
            version: "v2.1.1".to_string(),
            path,
            executable: root.join("ports").join("AMD").join("MiniXS").join("missing-exe").join("MiniXS.exe"),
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
        assert!(uninstall_external_engine_installation(&record, &root).is_err());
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

        let expected = root.join("ports").join("NVIDIA").join("MiniXS").join("0.1.0");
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

        let expected = root.join("ports").join("NVIDIA").join("LarpCity-Windows-NVIDIA");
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
        let amd_path = root.join("ports").join("LarpAMD-Windows-AMD");
        let nvidia_path = root.join("ports").join("LarpCity-Windows-NVIDIA");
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

        let expected_amd = root.join("ports").join("AMD").join("LarpAMD-Windows-AMD");
        let expected_nvidia = root.join("ports").join("NVIDIA").join("LarpCity-Windows-NVIDIA");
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
        let expected = root.join("ports").join("AMD").join("MiniXS").join("0.2.0");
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
        let existing_path = root.join("ports").join("NVIDIA").join("MiniXS").join("same-version");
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
        assert!(rx.try_iter().any(|event| matches!(event, super::WorkerEvent::Status(message) if message.contains("não publica um SHA-256"))));
    }

    #[test]
    fn skips_release_verification_when_preference_is_disabled() {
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
            .expect("disabled preference should skip hash comparison");
        assert_eq!(result, None);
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
        assert!(rx.try_iter().any(|event| matches!(event, super::WorkerEvent::Status(message) if message.contains("nenhum checksum SHA-256 foi encontrado"))));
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
    fn sha256_validation_preference_persists_when_disabled() {
        let mut config = UserConfig::default();
        config.auto_sha256_validation = false;
        let serialized = serde_json::to_string(&config).expect("serialize settings");
        let restored: UserConfig = serde_json::from_str(&serialized).expect("deserialize settings");
        assert!(!restored.auto_sha256_validation);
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
        assert_eq!(icons.len(), 8);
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
    if !windows_tray::acquire_single_instance() {
        return Ok(());
    }
    let options = eframe::NativeOptions {
        // Glow é suficiente para a interface 2D e evita inicializar o backend WGPU por padrão.
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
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
        app.disk = Some((100_000_000_000, 500_000_000_000));
        app.selected_home_project = project;
        app.screen = Screen::Home;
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

    fn fake_release(i: usize, body_lines: usize) -> GithubRelease {
        GithubRelease {
            tag_name: format!("v1.{i}.0-amd"),
            name: Some(format!("LARP AMD 1.{i}.0")),
            body: Some((0..body_lines).map(|n| format!("Linha de notas {n} com texto longo o bastante para quebrar em varias linhas dentro da coluna")).collect::<Vec<_>>().join("\n")),
            published_at: Some("2026-12-01T10:00:00Z".into()),
            html_url: Some("https://example.invalid".into()),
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
        app.disk = Some((100_000_000_000, 500_000_000_000));
        app.gpu.vendor = GpuVendor::Amd;
        app.config.platform = TargetOs::Windows;
        app.selected_project = ProjectKind::LarpAmd;
        app.selected_home_project = HomeProjectCard::LarpAmd;
        app.screen = Screen::Home;
        app.larp_amd_releases = (0..releases).map(|i| fake_release(i, 30)).collect();
        app.catalog_loaded = true;
        app.storage_open = storage_open;
        app.show_release_notes = notes;
        app.disk = Some((100_000_000_000, 500_000_000_000));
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
            published_at: None, html_url: None, prerelease: false,
            assets: vec![GithubAsset {
                name: "kovak-win64.zip".into(),
                browser_download_url: "https://example.invalid/kovak-win64.zip".into(),
                size: 1024, digest: None,
            }],
        };
        let shadder = GithubRelease {
            tag_name: "v10.0".into(), name: None, body: None,
            published_at: None, html_url: None, prerelease: false,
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
        let [w, h] = image.size;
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
        assert_eq!(fade_rgb(true), [10, 15, 20], "tema escuro usa o overlay escuro");
        assert_eq!(fade_rgb(false), [255, 255, 255], "tema claro usa overlay branco");
        assert_eq!(background_base_rgb(true), [10, 15, 20]);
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
