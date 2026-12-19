use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Install,
    Update,
    Reinstall,
    Version,
    Uninstall,
    Unlink,
    Restore,
    Repair,
}
impl Operation {
    pub(super) fn removal(linked: bool) -> Self {
        if linked {
            Self::Unlink
        } else {
            Self::Uninstall
        }
    }
    pub(super) fn destination(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Installation destination",
                Self::Update => "Update destination",
                Self::Reinstall => "Reinstallation destination",
                Self::Version => "Version destination",
                Self::Uninstall => "Confirm uninstall",
                Self::Unlink => "Confirm unlink",
                Self::Repair => "Repair dependencies",
                Self::Restore => "Version history",
            },
        )
    }
    pub(super) fn verb(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Install",
                Self::Update => "Update",
                Self::Reinstall => "Reinstall",
                Self::Version => "Install version",
                Self::Uninstall => "Uninstall",
                Self::Unlink => "Unlink",
                Self::Repair => "Repair dependencies",
                Self::Restore => "Restore version",
            },
        )
    }
    pub(super) fn processing(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Install processing",
                Self::Update => "Update processing",
                Self::Reinstall => "Reinstallation in progress",
                Self::Version => "Version installation",
                Self::Uninstall => "Uninstall in progress",
                Self::Unlink => "Unlink in progress",
                Self::Repair => "Dependency repair",
                Self::Restore => "Version restoration",
            },
        )
    }
    pub(super) fn ongoing(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Installing",
                Self::Update => "Updating",
                Self::Reinstall => "Reinstalling",
                Self::Version => "Installing version",
                Self::Uninstall => "Uninstalling",
                Self::Unlink => "Unlinking",
                Self::Repair => "Checking and repairing",
                Self::Restore => "Restoring",
            },
        )
    }
    pub(super) fn finished(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Installation finished",
                Self::Update => "Update finished",
                Self::Reinstall => "Reinstallation finished",
                Self::Version => "Version installed",
                Self::Uninstall => "Uninstall finished",
                Self::Unlink => "Project unlinked",
                Self::Repair => "Dependencies verified",
                Self::Restore => "Version restored.",
            },
        )
    }
    pub(super) fn failed(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Installation did not finish.",
                Self::Update => "Update failed.",
                Self::Reinstall => "Reinstallation failed.",
                Self::Version => "Version installation failed.",
                Self::Uninstall => "Uninstall failed.",
                Self::Unlink => "Unlink failed.",
                Self::Repair => "Dependency repair failed.",
                Self::Restore => "Version restoration failed.",
            },
        )
    }
    pub(super) fn cancelled(self, locale: UiLocale) -> &'static str {
        i18n::installation_text(
            locale,
            match self {
                Self::Install => "Installation canceled.",
                Self::Update => "Update canceled.",
                Self::Reinstall => "Reinstallation canceled.",
                Self::Version => "Version installation canceled.",
                Self::Uninstall => "Uninstall canceled.",
                Self::Unlink => "Unlink canceled.",
                Self::Repair => "Dependency repair canceled.",
                Self::Restore => "Restoration canceled.",
            },
        )
    }
    pub(super) fn stage(self, locale: UiLocale, label: &InstallStage, status: bool) -> String {
        let key = match (self, label) {
            (Self::Update, InstallStage::Destination) => "Checking update destination",
            (Self::Reinstall, InstallStage::Destination) => "Checking reinstallation destination",
            (Self::Update, InstallStage::Finalize) => "Finalizing update",
            (Self::Reinstall, InstallStage::Finalize) => "Finalizing reinstallation",
            _ => {
                return if status {
                    install_stage_status(locale, label)
                } else {
                    label.format_label(locale, false)
                }
            }
        };
        let text = i18n::installation_text(locale, key);
        if status {
            i18n::installation_text(locale, "Current step: {step}").replace("{step}", text)
        } else {
            text.into()
        }
    }
}
