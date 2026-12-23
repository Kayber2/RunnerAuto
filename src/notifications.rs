//! Central de notificações do RunnerAuto.
//!
//! Registra operações e ações relevantes para o usuário. A Biblioteca Local também registra
//! alterações de configuração, importação/exportação/compartilhamento, início e conclusão de
//! ações, cancelamentos e erros. Navegação, hover e abertura de menus sem executar uma ação não
//! entram no histórico para evitar ruído.
//!
//! O ledger evita duplicatas: a mesma mensagem do mesmo tipo não é registrada duas vezes dentro
//! da janela de espera (`COOLDOWN`) e nunca aparece duas vezes na lista.

use chrono::Local;
use crate::{HomeProjectCard, performance_profiles::Profile};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Quatro tipos, com cor própria: informação neutra, conclusão, aviso e erro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct AppNotification {
    pub time: String,
    pub message: String,
    pub kind: NotificationKind,
    pub created_at: Instant,
    pub app_update_tag: Option<String>,
    project_update: Option<(String, String)>,
    profile: Option<(Profile, HomeProjectCard, &'static str)>,
}

/// Máximo de eventos guardados; o mais antigo sai quando a lista lota.
const MAX_ENTRIES: usize = 40;
/// Mesmo evento repetido em menos de 20 s é ignorado (evita notificações em série).
const COOLDOWN: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct NotificationLedger {
    entries: Vec<AppNotification>,
    unread: usize,
    last_push: HashMap<(NotificationKind, String), Instant>,
}

impl NotificationLedger {
    fn profile_message(locale: crate::UiLocale, profile: Profile, project: HomeProjectCard, generator: &str) -> String {
        crate::i18n::ui_message(locale, "profile.generator_notice", &[
            ("profile", &profile.label(locale)), ("project", project.label()),
            ("generator", generator), ("projects", &crate::xess::projects())
        ])
    }

    pub(super) fn profile_warning(&mut self, locale: crate::UiLocale, profile: Profile, project: HomeProjectCard, generator: &'static str) {
        let message = Self::profile_message(locale, profile, project, generator);
        self.last_push.remove(&(NotificationKind::Warning, message.clone()));
        if self.push(NotificationKind::Warning, message) {
            self.entries[0].profile = Some((profile, project, generator));
        }
    }

    pub fn push(&mut self, kind: NotificationKind, message: impl AsRef<str>) -> bool {
        let message = message.as_ref().trim().to_string();
        if message.is_empty() {
            return false;
        }
        let key = (kind, message.clone());
        if self.last_push.get(&key).is_some_and(|at| at.elapsed() < COOLDOWN) {
            return false;
        }
        self.last_push.insert(key, Instant::now());
        // Mantém só a ocorrência mais recente da mesma mensagem.
        if let Some(index) = self.entries.iter().position(|entry| entry.kind == kind && entry.message == message) {
            self.entries.remove(index);
        }
        self.entries.insert(0, AppNotification {
            time: Local::now().format("%H:%M:%S").to_string(),
            message,
            kind,
            created_at: Instant::now(),
            app_update_tag: None,
            project_update: None,
            profile: None,
        });
        self.entries.truncate(MAX_ENTRIES);
        self.unread = self.unread.saturating_add(1).min(99);
        true
    }

    fn project_message(locale: crate::i18n::UiLocale, project: &str, version: &str) -> String {
        crate::i18n::ui_message(locale, "{project} · New version available: {version}",
            &[("project", project), ("version", version)])
    }

    pub fn push_project_update(&mut self, locale: crate::i18n::UiLocale, project: &str, tag: &str) {
        let tag = tag.trim();
        if tag.is_empty() || self.entries.iter().any(|e| e.project_update.as_ref()
            .is_some_and(|(name, version)| name == project && version == tag)) {
            return;
        }
        if self.push(NotificationKind::Info, Self::project_message(locale, project, tag)) {
            self.entries[0].project_update = Some((project.to_owned(), tag.to_owned()));
        }
    }

    pub fn push_app_update(&mut self, locale: crate::i18n::UiLocale, tag: &str) {
        let message = crate::i18n::ui_message(locale, "RunnerAuto {version} is available. Click to view the update.", &[("version", tag)]);
        if self.push(NotificationKind::Info, message) {
            self.entries[0].app_update_tag = Some(tag.to_owned());
        }
    }

    pub fn entries(&self) -> &[AppNotification] {
        &self.entries
    }

    /// Estado da bolinha: pior gravidade entre os não lidos e se há atualização.
    pub fn badge(&self) -> Option<(NotificationKind, bool)> {
        let new = &self.entries[..self.unread.min(self.entries.len())];
        let has = |k| new.iter().any(|n| n.kind == k);
        let kind = if has(NotificationKind::Error) { NotificationKind::Error }
            else if has(NotificationKind::Warning) { NotificationKind::Warning }
            else { new.first()?.kind };
        Some((kind, new.iter().any(|n| n.app_update_tag.is_some() || n.project_update.is_some())))
    }

    pub fn unread(&self) -> usize {
        self.unread
    }

    /// Notificação mais recente, usada pela faixa flutuante temporária da interface.
    pub fn latest(&self) -> Option<&AppNotification> {
        self.entries.first()
    }

    /// Abrir a central lê a caixa: nada fica "não lido" depois de visto.
    pub fn mark_read(&mut self) {
        self.unread = 0;
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.unread = 0;
        self.last_push.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Atualiza a notificação de versões disponíveis quando o usuário troca o idioma.
    /// Identifica a mensagem comparando os catálogos completos, dos três idiomas ativos,
    /// e preserva a quantidade de instalações sem depender do idioma de origem.
    pub fn retranslate_update_notice(&mut self, locale: crate::i18n::UiLocale) {
        use crate::i18n::UiLocale as L;
        const LOCALES: [L; 3] = [L::PtBr, L::En, L::Es];
        let pt = "{updates} instalação(ões) têm uma nova versão disponível.";
        let en = "{updates} installation(s) have a new version available.";
        let es = "{updates} instalación(es) tienen una nueva versión disponible.";
        for entry in &mut self.entries {
            if let Some((profile, project, generator)) = entry.profile {
                entry.message = Self::profile_message(locale, profile, project, generator);
                continue;
            }
            if let Some((name, tag)) = &entry.project_update {
                entry.message = Self::project_message(locale, name, tag);
                continue;
            }
            if let Some(tag) = &entry.app_update_tag {
                entry.message = crate::i18n::ui_message(locale, "RunnerAuto {version} is available. Click to view the update.", &[("version", tag.as_str())]);
                continue;
            }
            if entry.kind != NotificationKind::Info { continue; }
            let current_message = entry.message.clone();
            // Procura o número em qualquer posição da frase.
            // Procura sequências numéricas em qualquer posição e confirma pelo template inteiro.
            let counts: Vec<String> = current_message
                .split(|ch: char| !ch.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect();
            let count = LOCALES.iter().find_map(|source_locale| {
                let template = crate::i18n::tr(*source_locale, pt, en, es);
                counts.iter().find(|count| template.replace("{updates}", count) == current_message).cloned()
            });
            let Some(count) = count else { continue; };
            entry.message = crate::i18n::tr(locale, pt, en, es).replace("{updates}", &count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NotificationKind, NotificationLedger};
    use crate::i18n::UiLocale;
    #[test]
    fn app_update_notice_keeps_action_target_when_locale_changes() {
        let mut ledger = NotificationLedger::default();
        ledger.push_app_update(UiLocale::En, "v1.0.1");
        assert_eq!(ledger.unread(), 1);
        assert_eq!(ledger.entries()[0].app_update_tag.as_deref(), Some("v1.0.1"));
        ledger.retranslate_update_notice(UiLocale::PtBr);
        assert_eq!(ledger.entries()[0].message, "RunnerAuto v1.0.1 disponível. Clique para ver a atualização.");
        ledger.retranslate_update_notice(UiLocale::Es);
        assert_eq!(ledger.entries()[0].app_update_tag.as_deref(), Some("v1.0.1"));
        assert_eq!(ledger.entries()[0].message, "RunnerAuto v1.0.1 disponible. Pulsa para ver la actualización.");
    }

    #[test]
    fn update_notice_retranslates_between_three_locales_and_keeps_count() {
        let mut ledger = NotificationLedger::default();
        ledger.push(NotificationKind::Info, "2 installation(s) have a new version available.");
        ledger.retranslate_update_notice(UiLocale::PtBr);
        assert_eq!(ledger.entries()[0].message, "2 instalação(ões) têm uma nova versão disponível.");
        ledger.retranslate_update_notice(UiLocale::Es);
        assert_eq!(ledger.entries()[0].message, "2 instalación(es) tienen una nueva versión disponible.");
        ledger.retranslate_update_notice(UiLocale::En);
        assert_eq!(ledger.entries()[0].message, "2 installation(s) have a new version available.");
    }

    #[test]
    fn distinguishes_project_tags_across_refreshes_and_locales() {
        let mut ledger = NotificationLedger::default();
        for project in ["JAXE", "MiniXS", "JAXE"] {
            ledger.push_project_update(UiLocale::PtBr, project, "v2.1-rc.3");
        }
        assert_eq!(ledger.unread(), 2);
        assert_eq!(ledger.entries()[0].message, "MiniXS · Nova versão disponível: v2.1-rc.3");
        assert_eq!(ledger.entries()[1].message, "JAXE · Nova versão disponível: v2.1-rc.3");
        ledger.retranslate_update_notice(UiLocale::Es);
        assert_eq!(ledger.entries()[1].message, "JAXE · Nueva versión disponible: v2.1-rc.3");
        ledger.push_project_update(UiLocale::Es, "JAXE", "v2.1-rc.3");
        ledger.push_project_update(UiLocale::Es, "JAXE", "v2.1");
        ledger.retranslate_update_notice(UiLocale::En);
        assert_eq!(ledger.unread(), 3);
        assert_eq!(ledger.entries()[0].message, "JAXE · New version available: v2.1");
        assert!(ledger.entries()[0].app_update_tag.is_none());
    }
}

/// Keep OS and backend diagnostics in the dialog. Only show recognized text
/// and a stable error identifier in the notification center.
pub(crate) fn error_summary(locale: crate::UiLocale, message: &str) -> String {
    use crate::i18n;
    let mut lines = message.lines();
    let first = lines.next().unwrap_or_default().trim();
    let code = first.split_whitespace().next().filter(|s| {
        s.starts_with("RA-") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    let detail = if code.is_some() { lines.next().unwrap_or_default().trim() } else { first };
    let summary = i18n::localized_detail(locale, detail)
        .unwrap_or_else(|| i18n::ui_text(locale, "notification.error"));
    match code {
        Some(id) => format!("{id} · {summary}"),
        None => summary,
    }
}

#[test]
fn technical_errors_keep_code_without_repeating_raw_details() {
    use crate::UiLocale::*;
    for (locale, expected) in [(PtBr, "Não foi possível"), (En, "Could not"), (Es, "No se pudo")] {
        let msg = error_summary(locale, "RA-PRESET-FOLDER-001\nCould not open the presets folder.\nos error 6");
        assert!(msg.starts_with("RA-PRESET-FOLDER-001 · ") && msg.contains(expected), "{msg}");
        assert!(!msg.contains("os error"));
        assert!(!error_summary(locale, "raw details").contains("raw details"));
    }
}

#[test]
fn profile_notice_keeps_project_and_generator_across_locales() {
    use crate::UiLocale::*;
    let mut ledger = NotificationLedger::default();
    ledger.profile_warning(PtBr, Profile::RunnerQuality, HomeProjectCard::Jaxe, "XeSS");
    for (locale, label) in [(En, "Runner Quality"), (Es, "Runner Calidad"), (PtBr, "Runner Qualidade")] {
        ledger.retranslate_update_notice(locale);
        let msg = &ledger.latest().unwrap().message;
        assert!(msg.contains(label) && msg.contains("JAXE") && msg.contains("XeSS"));
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger.unread(), 1);
    }
}
