//! Common catalog and installation service. Legacy records and runtime-specific adapters
//! remain authoritative; this module deliberately does not reinterpret SDKs or executables.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Adapter {
    Native(ProjectKind),
    External(&'static project_registry::ProjectIntegration),
}
#[derive(Clone, Copy)]
pub(super) struct Port {
    pub adapter: Adapter,
    pub repository: &'static str,
    pub repository_url: &'static str,
    pub releases_url: &'static str,
    pub alternative: Option<&'static str>,
    pub mirrors: &'static [&'static str],
    pub mirror_first: bool,
    pub mirror_only: bool,
}

pub(super) fn port(card: HomeProjectCard) -> Option<Port> {
    use HomeProjectCard::*;
    let native: Option<(ProjectKind, &'static str, &'static str, &'static str, Option<&'static str>, &'static [&'static str], bool)> = match card {
        LarpCity => Some((ProjectKind::LarpCity, "larpcity/larp", "https://github.com/larpcity/larp", "https://github.com/larpcity/larp/releases", Some("https://git.larpcity.xyz/larpcity/larp/releases"), &["https://git.larpcity.xyz/api/v1/repos/larpcity/larp/releases?limit=50"], false)),
        LarpNeo => Some((ProjectKind::LarpNeo, "larpcity/larpcity-neo", "https://github.com/larpcity/larpcity-neo", "https://github.com/larpcity/larpcity-neo/releases", Some("https://git.larpcity.xyz/larpcity/larpcity-neo/releases"), &["https://git.larpcity.xyz/api/v1/repos/larpcity/larpcity-neo/releases?limit=50"], false)),
        LarpZero => Some((ProjectKind::LarpZero, "Gatewayzero/larp-zer0-amd", "https://github.com/Gatewayzero/larp-zer0-amd", "https://github.com/Gatewayzero/larp-zer0-amd/releases", None, &[], false)),
        LarpAmd => Some((ProjectKind::LarpAmd, "iceboerg00/larp-amd", "https://git.gtahub.st/github/iceboerg00--larp-amd", "https://git.gtahub.st/github/iceboerg00--larp-amd/releases", None, &["https://git.gtahub.st/api/v1/repos/github/iceboerg00--larp-amd/releases?limit=50"], true)),
        _ => None,
    };
    if let Some((kind, repository, repository_url, releases_url, alternative, mirrors, mirror_only)) = native {
        return Some(Port { adapter: Adapter::Native(kind), repository, repository_url, releases_url, alternative, mirrors, mirror_first: mirror_only, mirror_only });
    }
    let entry = project_registry::get(card)?;
    Some(Port { adapter: Adapter::External(entry), repository: entry.repository,
        repository_url: entry.repository_url, releases_url: entry.releases_url,
        alternative: entry.alternative_releases_url, mirrors: entry.forgejo_sources,
        mirror_first: matches!(card, ProjectKovak | Jaxe | MiniXs | VodkaRdna | VictoryBogdy), mirror_only: matches!(card,Jaxe|VictoryBogdy) })
}

pub(super) fn native_card(kind: ProjectKind) -> HomeProjectCard {
    match kind { ProjectKind::LarpZero => HomeProjectCard::LarpZero, ProjectKind::LarpCity => HomeProjectCard::LarpCity, ProjectKind::LarpNeo => HomeProjectCard::LarpNeo, ProjectKind::LarpAmd => HomeProjectCard::LarpAmd }
}

pub(super) fn mirrors(repository: &str) -> &'static [&'static str] {
    HomeProjectCard::ALL.into_iter().filter_map(port).find(|p| p.repository == repository).map(|p| p.mirrors).unwrap_or(&[])
}

pub(super) fn releases(card: HomeProjectCard, gpu: GpuVendor) -> Result<Vec<GithubRelease>> {
    let p = port(card).context("Unknown project")?;
    let eligible = |r: &GithubRelease| match p.adapter {
        Adapter::Native(ProjectKind::LarpZero) => r.assets.iter().any(|asset|
            larp_zero::matches_package(&r.tag_name.to_ascii_lowercase(), &asset.name.to_ascii_lowercase())),
        Adapter::Native(_) => !r.assets.is_empty(),
        Adapter::External(entry) => engine_release_installable(entry.project, gpu, r),
    };
    let mut entries = fetch_repo_catalog(p.repository, &eligible, p.mirror_first, p.mirror_only)?;
    // Preserve the existing native release semantics, including FULL/UPDATE selection.
    if matches!(p.adapter, Adapter::Native(_)) {
        entries.retain(eligible);
        if entries.is_empty() { bail!("No installable releases for {}", p.repository); }
    }
    Ok(entries)
}

/// Read-only view over existing registration formats. No conversion or write migration.
pub(super) fn preferred_external(config: &UserConfig, project: HomeProjectCard, gpu: GpuVendor) -> Option<&ExternalEngineInstallation> {
    let matches = |record: &&ExternalEngineInstallation| record.project == project
        && external_engine_installation_files_exist(record) && external_engine_record_gpu(record) == Some(gpu);
    config.external_engine_installations.iter()
        .find(|record| config.active_engine_path.as_ref() == Some(&record.path) && matches(record))
        .or_else(|| config.external_engine_installations.iter().rev().find(matches))
}

pub(super) fn has_installation(config: &UserConfig, card: HomeProjectCard, gpu: GpuVendor, verified: bool) -> bool {
    let Some(p) = port(card) else { return false; };
    let present = |path: &Path| !verified || has_verified_integrity(path);
    match p.adapter {
        Adapter::Native(kind) => config.installations.iter().any(|i| i.project == kind && i.path.is_dir() && present(&i.path)),
        Adapter::External(_) => preferred_external(config, card, gpu).is_some_and(|i| present(&i.path)),
    }
}

/// A single preflight shared by all install paths. The adapter retains responsibility
/// for its package layout, SDK setup, integrity checks, saves, and publication.
fn preflight(root: &Path, bytes: u64, tx: &Sender<WorkerEvent>) -> Result<()> {
    validate_install_destination(root, bytes)?;
    install_step(tx, InstallStage::Destination, true);
    Ok(())
}
fn prepare<T>(root: &Path, bytes: u64, tx: &Sender<WorkerEvent>, install: impl FnOnce() -> Result<T>) -> Result<T> {
    preflight(root, bytes, tx)?;
    install()
}

/// Shared worker entry point. Runtime-specific installers and their events stay typed;
/// none of the adapter-specific dependency preparation or persistence is bypassed.
pub(super) enum InstallJob {
    Native { option: ReleaseOption, root: PathBuf, platform: TargetOs, gpu: GpuVendor, auto_sha256: bool, previous: Option<Installation> },
    External { project: HomeProjectCard, release: GithubRelease, root: PathBuf, gpu: GpuVendor, auto_sha256: bool, previous: Option<ExternalEngineInstallation> },
}
impl InstallJob {
    pub(super) fn spawn(self, tx: Sender<WorkerEvent>) {
        thread::spawn(move || {
            let event = match self {
                Self::Native { option, root, platform, gpu, auto_sha256, previous } => {
                    let bytes = option.asset.size.saturating_mul(2);
                    // Keep the original native diagnostic and adapter behavior.
                    let result = match preflight(&root, bytes, &tx) {
                        Ok(()) => {
                            install_release(option, root, platform, gpu, auto_sha256, previous, tx.clone())
                        }
                        Err(error) => Err(anyhow::anyhow!("RA-DISK-002\nO destino não passou na verificação. Escolha outro disco ou confira o espaço livre e as permissões.\nDetalhes: {:#}", error)),
                    };
                    WorkerEvent::InstallFinished(result.map_err(|error| format!("{error:#}")))
                }
                Self::External { project, release, root, gpu, auto_sha256, previous } => {
                    let bytes = engine_asset(project, &release).map(|a| a.size.saturating_add(match project {
                        HomeProjectCard::LarpMoreBetter => 401_660_591,
                        HomeProjectCard::VictoryBogdy => 269_019_577,
                        _ => a.size,
                    })).unwrap_or(0)
                        .saturating_add(if project==HomeProjectCard::RadeonCity { new_ports::SHEREX_BYTES } else { 0 });
                    let result = prepare(&root, bytes, &tx, || {
                        download_and_install_engine(project, &release, &root, gpu, previous.as_ref(), auto_sha256, &tx)
                    });
                    WorkerEvent::ExternalEngineInstallFinished(result.map_err(|error| format!("{error:#}")))
                }
            };
            let _ = tx.send(event);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_registered_ports_have_unique_sources_and_adapters() {
        let mut ids = HashSet::new();
        for card in HomeProjectCard::ALL {
            let p = port(card).unwrap();
            assert!(ids.insert(p.repository));
            assert!(p.repository_url.starts_with("https://"));
            assert!(p.releases_url.starts_with("https://"));
            match p.adapter {
                Adapter::Native(kind) => assert_eq!(native_card(kind), card),
                Adapter::External(entry) => { assert_eq!(entry.project, card); assert!(integrations::adapter_for(card).is_some()); }
            }
        }
        assert_eq!(ids.len(), HomeProjectCard::ALL.len());
        assert!(port(HomeProjectCard::LegacyUnsupported).is_none());
    }
}

// Only build links under a catalog origin, even for imported installation records.
pub(super) fn notes_url(card: HomeProjectCard, version: &str) -> Option<String> {
    let tag = version.trim();
    if tag.is_empty() || tag.contains(char::is_whitespace) || !tag.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut url = reqwest::Url::parse(card.release_page_url()).ok()?;
    url.path_segments_mut().ok()?.pop_if_empty().push("tag").push(tag);
    Some(url.into())
}

#[test]
fn installed_notes_use_each_registered_origin() {
    for card in HomeProjectCard::ALL {
        assert_eq!(notes_url(card, "v0.8.0").unwrap(), format!("{}/tag/v0.8.0", card.release_page_url()));
        assert!(notes_url(card, "Pacote local").is_none());
        assert!(notes_url(card, "v1/#a").unwrap().ends_with("/tag/v1%2F%23a"));
    }
}
