//! Runtime preparation using pinned upstream installers, never a script from an arbitrary ZIP.
use super::*;

#[cfg(any(windows, target_os = "linux", test))]
const SDK620: &str = include_str!("../../scripts/runtime-prep/vodka-0.7.6.ps1");
#[cfg(any(windows, target_os = "linux", test))]
const SDK621: &str = include_str!("../../scripts/runtime-prep/agility-621.ps1");

#[cfg(any(windows, target_os = "linux", test))]
fn manifest(
    project: HomeProjectCard,
    gpu: GpuVendor,
) -> Result<Option<(&'static str, &'static str, u32)>> {
    use HomeProjectCard::*;
    let nv = gpu == GpuVendor::Nvidia;
    Ok(Some(match project {
        PengVIn | LarpMoreBetter | VictoryBogdy => return Ok(None),
        LarpCity => (SDK620, if nv { "D3D12,FSR,DLSS" } else { "D3D12,FSR" }, 620),
        LarpNeo => (
            SDK620,
            if nv {
                "D3D12,SDL3,FSR,DLSS"
            } else {
                "D3D12,SDL3,FSR"
            },
            620,
        ),
        LarpAmd => (
            SDK620,
            if nv {
                "D3D12,SDL3,FSR,DLSS,XeSS"
            } else {
                "D3D12,SDL3,FSR,XeSS"
            },
            620,
        ),
        LarpZero => (
            SDK620,
            if nv {
                "D3D12,FSR,DLSS,XeSS"
            } else {
                "D3D12,FSR,XeSS"
            },
            620,
        ),
        MiniXs => (
            SDK620,
            if nv {
                "D3D12,FSR,DLSS,Streamline"
            } else {
                "D3D12,FSR"
            },
            620,
        ),
        Vodka | Shadder => (SDK620, recommended(gpu)?, 620),
        VodkaRdna => (SDK620, "D3D12,SDL3,FSR,XeSS", 620),
        ProjectKovak => (
            include_str!("../../scripts/runtime-prep/kovak-0.8.0.ps1"),
            recommended(gpu)?,
            620,
        ),
        Jaxe | RadeonCity | SherexAmd => (SDK621, "D3D12,FSR,SDL3,XeSS", 621),
        Clancy => (
            include_str!("../../scripts/runtime-prep/clancy.ps1"),
            if nv {
                "D3D12,FSR,DLSS,XeSS"
            } else {
                "D3D12,FSR,XeSS"
            },
            620,
        ),
        StivenLvdk | LegacyUnsupported => return Ok(None),
    }))
}

// Read only the embedded, reviewed manifests. Match all DLLs rather than
// treating D3D12Core.dll as proof that unrelated components are ready.
#[cfg(any(windows, test))]
fn component_ready(
    folder: &Path,
    spec: &str,
    component: &str,
    project: HomeProjectCard,
) -> Result<bool> {
    let start = format!("    {component} = @{{");
    let mut lines = spec
        .lines()
        .skip_while(|line| *line != start)
        .skip(1)
        .take_while(|line| *line != "    }");
    let mut dir = folder.to_owned();
    let mut count = 0;
    for line in &mut lines {
        let text = line.trim();
        if let Some(sub) = text
            .strip_prefix("Folder = '")
            .and_then(|s| s.strip_suffix('\''))
        {
            dir = folder.join(sub);
            crate::sdk_cache::plain_chain(folder, &dir)?;
        }
        if !text.starts_with("(New-RuntimeFile '") {
            continue;
        }
        let mut fields = text.split('\'');
        let file = fields.nth(1).context("RA-SDK-FILE")?;
        if !file.to_lowercase().ends_with(".dll") {
            continue;
        }
        let expected = fields.nth(1).context("RA-SDK-SHA")?;
        anyhow::ensure!(crate::normalize_sha256(expected).is_some(),"RA-SDK-SHA");
        let path = dir.join(file);
        if !path.try_exists()? {
            return Ok(false);
        }
        anyhow::ensure!(
            fs::symlink_metadata(&path)?.is_file(),
            "RA-SDK-PATH {}",
            path.display()
        );
        let actual = crate::sha256_file(&path)?;
        // Preserve the SDL versions shipped with SHADDER v11.5 and Neo t13.
        let bundled = file == "SDL3.dll"
            && match project {
                HomeProjectCard::Shadder => {
                    actual == "6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1"
                }
                HomeProjectCard::LarpNeo => {
                    actual == "2632e21625861a0dc106f2b1abb649e610d8be88534ba74c76a763abe5aefaa3"
                }
                _ => false,
            };
        if !bundled && !actual.eq_ignore_ascii_case(expected) {
            return Ok(false);
        }
        count += 1;
    }
    anyhow::ensure!(count > 0, "RA-SDK-MANIFEST · {component}");
    Ok(true)
}

pub(crate) fn prepare(
    project: HomeProjectCard,
    executable: &Path,
    gpu: GpuVendor,
    logs: &Path,
    root: &Path,
    progress: Option<&std::sync::mpsc::Sender<crate::WorkerEvent>>,
) -> Result<()> {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        let _ = (root, logs);
        return linux::prepare(project, executable, gpu, progress);
    }
    #[cfg(any(all(not(windows), not(target_os = "linux")), test))]
    {
        let _ = (project, executable, gpu, logs, root, progress);
        return Ok(());
    }
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        let Some((script, components, expected)) = manifest(project, gpu)? else {
            return Ok(());
        };
        let folder = executable.parent().context("Runtime sem pasta-pai")?;
        let runtime_exe = if project == HomeProjectCard::SherexAmd {
            folder.join("vodka.exe")
        } else {
            executable.to_path_buf()
        };
        let actual = sdk_version(&fs::read(&runtime_exe)?)
            .context("RA-RUNTIME-001: nao foi possivel confirmar D3D12SDKVersion do executavel")?;
        if actual != expected {
            bail!("RA-RUNTIME-001: SDK {} solicitado; manifesto integrado suporta {}. Atualize o manifesto antes de instalar DLLs.", actual, expected);
        }
        // Sherex registers a command wrapper; its source documents vodka.exe beside it.
        if project == HomeProjectCard::SherexAmd && !folder.join("vodka.exe").is_file() {
            bail!("RA-RUNTIME-001: vodka.exe do Sherex nao encontrado ao lado do script.");
        }
        fs::create_dir_all(logs)?;
        let temp = tempfile::tempdir()?;
        let installer = temp.path().join("get-runtimes.ps1");

        let log_path = logs.join("runnerauto-runtime-preparation.log");
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;
        let mut header = log.try_clone()?;
        writeln!(
            header,
            "\n{} {:?} {:?}: {}",
            Local::now(),
            project,
            gpu,
            components
        )?;
        let powershell = crate::ops::windows_system_dir()?.join("WindowsPowerShell/v1.0/powershell.exe");
        // PowerShell 5.1 does not consistently accept extended-length DOS paths.
        let destination = folder.to_string_lossy();
        let destination = destination
            .strip_prefix(r"\\?\")
            .unwrap_or(destination.as_ref());
        let cache = if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) {
            Some(crate::sdk_cache::location(root, gpu, project)?)
        } else {
            None
        };
        // Serialize cache preparation across RunnerAuto processes; the OS releases the lock on exit.
        let _cache_lock = if let Some(cache) = &cache {
            fs::create_dir_all(cache)?;
            let lock = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .open(cache.join(".runnerauto-sdk.lock"))?;
            fs2::FileExt::lock_exclusive(&lock)?;
            Some(lock)
        } else {
            None
        };
        if project == HomeProjectCard::RadeonCity {
            if let Some(tx) = progress {
                let dir = folder.join("shader-replace-amd-wide");
                let count = fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
                    .filter(|e| {
                        matches!(
                            e.path().extension().and_then(|e| e.to_str()),
                            Some("dxil" | "views" | "interface")
                        )
                    })
                    .count();
                let stage = crate::InstallStage::Runtime("Sherex AMD 2.4.28 · shaders".into());
                crate::install_step(tx, stage.clone(), false);
                if count < 158 {
                    crate::new_ports::prepare_city(root, folder, tx)?;
                }
                crate::install_step(tx, stage, true);
            }
        }
        if project == HomeProjectCard::VodkaRdna {
            let (silent, _rx) = std::sync::mpsc::channel();
            let tx = progress.unwrap_or(&silent);
            crate::install_step(
                tx,
                crate::InstallStage::Runtime("VODKA · shader-replace".into()),
                false,
            );
            crate::rdna::prepare_shaders(folder, cache.as_deref().context("RA-RDNA-SDK")?, tx)?;
            crate::install_step(
                tx,
                crate::InstallStage::Runtime("VODKA · shader-replace".into()),
                true,
            );
        }
        for component in components.split(',') {
            let spec = if project == HomeProjectCard::Clancy && component == "XeSS" {
                SDK620
            } else {
                script
            };
            let label = match component {
                "D3D12" => format!("Direct3D 12 Agility SDK ({expected})"),
                "FSR" => "AMD FidelityFX / FSR".to_owned(),
                "XeSS" => "Intel XeSS / XeSS-FG".to_owned(),
                "DLSS" => "NVIDIA DLSS".to_owned(),
                "Streamline" => "NVIDIA Streamline".to_owned(),
                other => other.to_owned(),
            };
            if let Some(tx) = progress {
                crate::install_step(tx, crate::InstallStage::Runtime(label.clone()), false);
            }
            if component_ready(folder, spec, component, project)? {
                writeln!(header, "{component} · SHA-256 OK")?;
                if let Some(tx) = progress {
                    crate::install_step(tx, crate::InstallStage::Runtime(label), true);
                }
                continue;
            }
            fs::write(&installer, spec)?;
            use std::os::windows::fs::OpenOptionsExt;
            use sha2::{Digest, Sha256};
            let _guard=OpenOptions::new().read(true).share_mode(1).open(&installer)?;
            anyhow::ensure!(crate::sha256_file(&installer)?==hex::encode(Sha256::digest(spec.as_bytes())),"RA-SDK-SCRIPT");
            let mut command = Command::new(&powershell);
            command
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(&installer);
            if let Some(cache) = &cache {
                let path = cache.to_string_lossy();
                command
                    .arg("-Destination")
                    .arg(path.strip_prefix(r"\\?\").unwrap_or(path.as_ref()))
                    .arg("-DeployTo")
                    .arg(destination);
            } else {
                command.arg("-Destination").arg(destination);
            }
            let status = command
                .arg("-Components")
                .arg(component)
                .current_dir(folder)
                .stdin(Stdio::null())
                .stdout(Stdio::from(log.try_clone()?))
                .stderr(Stdio::from(log.try_clone()?))
                .creation_flags(0x08000000)
                .status()
                .context("Nao foi possivel iniciar o preparador de runtimes")?;
            if !status.success() || !component_ready(folder, spec, component, project)? {
                bail!(
                    "RA-RUNTIME-001: falha na preparacao de dependencias. Consulte {}",
                    log_path.display()
                );
            }
            if let Some(tx) = progress {
                crate::install_step(tx, crate::InstallStage::Runtime(label), true);
            }
        }
        Ok(())
    }
}

#[cfg(any(windows, target_os = "linux", test))]
fn recommended(gpu: GpuVendor) -> Result<&'static str> {
    match gpu {
        GpuVendor::Nvidia => Ok("D3D12,SDL3,DLSS,Streamline,FSR,XeSS"),
        GpuVendor::Amd | GpuVendor::Intel => Ok("D3D12,SDL3,FSR,XeSS"),
        GpuVendor::Unknown => bail!(
            "RA-RUNTIME-001: GPU nao identificada; selecione o hardware antes de preparar o motor."
        ),
    }
}

/// Native installer for the Proton ports. Same pinned URLs and SHA-256 values as
/// the Windows scripts, which cannot run here (no PowerShell).
#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::io::Read;

    #[derive(Debug, Default)]
    pub(super) struct Component {
        pub folder: String,
        pub archive: Option<(String, String)>,
        pub base: String,
        /// (name, sha256, source)
        pub files: Vec<(String, String, String)>,
    }

    pub(super) fn parse(spec: &str, component: &str) -> Result<Component> {
        let spec = spec.replace('\r', "");
        let start = format!("    {component} = @{{");
        let mut vars = Vec::new();
        for line in spec.lines().filter(|l| l.starts_with('$')) {
            if let Some((name, value)) = line.split_once(" = '") {
                vars.push((name.to_owned(), value.trim_end_matches('\'').to_owned()));
            }
        }
        let quoted = |s: &str| s.split('\'').nth(1).unwrap_or_default().to_owned();
        let mut out = Component::default();
        let (mut url, mut sha) = (None, None);
        for line in spec.lines().skip_while(|l| *l != start).skip(1).take_while(|l| *l != "    }") {
            let line = line.trim();
            if line.starts_with("Folder = ") {
                out.folder = quoted(line);
            } else if line.starts_with("Archive = ") {
                url = Some(quoted(line));
            } else if line.starts_with("ArchiveSha256 = ") {
                sha = Some(quoted(line));
            } else if let Some(value) = line.strip_prefix("Base = ") {
                out.base = value.trim_matches(|c| c == '\'' || c == '"').to_owned();
                for (name, v) in &vars {
                    out.base = out.base.replace(name.as_str(), v);
                }
            } else if line.starts_with("(New-RuntimeFile ") {
                let f: Vec<&str> = line.split('\'').collect();
                anyhow::ensure!(f.len() >= 4, "RA-SDK-FILE");
                let source = f.get(5).copied().unwrap_or(f[1]);
                out.files.push((f[1].into(), f[3].into(), source.into()));
            }
        }
        out.archive = url.zip(sha);
        anyhow::ensure!(!out.files.is_empty(), "RA-SDK-MANIFEST · {component}");
        Ok(out)
    }

    fn matches(path: &Path, sha: &str) -> bool {
        path.is_file() && crate::sha256_file(path).is_ok_and(|a| a.eq_ignore_ascii_case(sha))
    }

    fn download(client: &reqwest::blocking::Client, url: &str, into: &Path) -> Result<()> {
        let mut file = fs::File::create(into)?;
        client.get(url).send()?.error_for_status()?.copy_to(&mut file)?;
        Ok(())
    }

    pub(super) fn install(folder: &Path, component: &Component) -> Result<()> {
        let dir = folder.join(&component.folder);
        crate::sdk_cache::plain_chain(folder, &dir)?;
        let missing: Vec<_> = component
            .files
            .iter()
            .filter(|(name, sha, _)| !matches(&dir.join(name), sha))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let client = reqwest::blocking::Client::builder()
            .user_agent("RunnerAuto")
            .timeout(std::time::Duration::from_secs(600))
            .build()?;
        fs::create_dir_all(&dir)?;
        let stage = tempfile::tempdir_in(&dir)?;
        let mut zip = match &component.archive {
            Some((url, sha)) => {
                let path = stage.path().join("archive.part");
                download(&client, url, &path).with_context(|| url.clone())?;
                anyhow::ensure!(matches(&path, sha), "RA-SDK-SHA · {url}");
                Some(zip::ZipArchive::new(fs::File::open(path)?)?)
            }
            None => None,
        };
        for (name, sha, source) in missing {
            let part = stage.path().join("file.part");
            match zip.as_mut() {
                Some(zip) => {
                    let mut bytes = Vec::new();
                    zip.by_name(source)?.read_to_end(&mut bytes)?;
                    fs::write(&part, bytes)?;
                }
                None => {
                    let url = format!("{}/{source}", component.base);
                    download(&client, &url, &part).with_context(|| url.clone())?;
                }
            }
            anyhow::ensure!(matches(&part, sha), "RA-SDK-SHA · {name}");
            let target = dir.join(name);
            fs::create_dir_all(target.parent().context("RA-SDK-PATH")?)?;
            fs::rename(&part, target)?;
        }
        Ok(())
    }

    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn prepare(
        project: HomeProjectCard,
        executable: &Path,
        gpu: GpuVendor,
        progress: Option<&std::sync::mpsc::Sender<crate::WorkerEvent>>,
    ) -> Result<()> {
        if !crate::PROTON_PORTS.contains(&project) {
            return Ok(());
        }
        let Some((script, components, _)) = manifest(project, gpu)? else {
            return Ok(());
        };
        let folder = executable.parent().context("RA-SDK-PATH")?;
        for name in components.split(',') {
            let spec = if project == HomeProjectCard::Clancy && name == "XeSS" {
                SDK620
            } else {
                script
            };
            let stage = crate::InstallStage::Runtime(name.to_owned());
            if let Some(tx) = progress {
                crate::install_step(tx, stage.clone(), false);
            }
            parse(spec, name)
                .and_then(|c| install(folder, &c))
                .with_context(|| format!("RA-RUNTIME-001 · {name}"))?;
            if let Some(tx) = progress {
                crate::install_step(tx, stage, true);
            }
        }
        Ok(())
    }

    #[test]
    fn every_linux_manifest_parses() -> Result<()> {
        for project in crate::PROTON_PORTS {
            let Some((script, components, _)) = manifest(project, GpuVendor::Amd)? else { continue; };
            for name in components.split(',') {
                let spec = if project == HomeProjectCard::Clancy && name == "XeSS" { SDK620 } else { script };
                let c = parse(spec, name)?;
                assert!(c.archive.is_some() || c.base.starts_with("https://"), "{project:?} {name} {c:?}");
                assert!(c.files.iter().all(|f| f.1.len() == 64), "{project:?} {name}");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "downloads from the publishers"]
    fn downloads_and_verifies() -> Result<()> {
        let root = tempfile::tempdir()?;
        for name in ["FSR", "XeSS", "SDL3"] {
            let c = parse(SDK620, name)?;
            install(root.path(), &c)?;
            install(root.path(), &c)?;
            assert!(component_ready(root.path(), SDK620, name, HomeProjectCard::Vodka)?);
        }
        Ok(())
    }
}

// Read the PE32+ data export without loading or executing the engine.
pub(crate) fn sdk_version(bytes: &[u8]) -> Option<u32> {
    fn u16at(b: &[u8], p: usize) -> Option<u16> {
        Some(u16::from_le_bytes(
            b.get(p..p.checked_add(2)?)?.try_into().ok()?,
        ))
    }
    fn u32at(b: &[u8], p: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            b.get(p..p.checked_add(4)?)?.try_into().ok()?,
        ))
    }
    if bytes.get(..2)? != b"MZ" {
        return None;
    }
    let pe = u32at(bytes, 60)? as usize;
    if bytes.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let sections = u16at(bytes, pe + 6)? as usize;
    let opt = pe + 24;
    if u16at(bytes, opt)? != 0x20b {
        return None;
    }
    let table = opt + u16at(bytes, pe + 20)? as usize;
    let offset = |rva: u32| -> Option<usize> {
        for i in 0..sections {
            let p = table + i * 40;
            let va = u32at(bytes, p + 12)?;
            let size = u32at(bytes, p + 16)?;
            if let Some(delta) = rva.checked_sub(va) {
                if delta < size {
                    return Some(u32at(bytes, p + 20)?.checked_add(delta)? as usize);
                }
            }
        }
        None
    };
    let export = offset(u32at(bytes, opt + 112)?)?;
    let count = u32at(bytes, export + 24)? as usize;
    let funcs = offset(u32at(bytes, export + 28)?)?;
    let names = offset(u32at(bytes, export + 32)?)?;
    let ords = offset(u32at(bytes, export + 36)?)?;
    for i in 0..count.min(65536) {
        let name = offset(u32at(bytes, names + i * 4)?)?;
        if bytes.get(name..name.checked_add(16)?)? == b"D3D12SDKVersion\0" {
            let ordinal = u16at(bytes, ords + i * 2)? as usize;
            return u32at(bytes, offset(u32at(bytes, funcs + ordinal * 4)?)?);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use HomeProjectCard::*;

    #[test]
    fn manifests_cover_every_generator_and_gpu() -> Result<()> {
        let root = tempfile::tempdir()?;
        for project in HomeProjectCard::ALL {
            for gpu in [GpuVendor::Amd, GpuVendor::Nvidia] {
                if matches!(project, StivenLvdk | LarpMoreBetter | VictoryBogdy) {
                    assert!(manifest(project,gpu)?.is_none());
                    continue;
                }
                let (script, components, _) = manifest(project, gpu)?.unwrap();
                assert_eq!(
                    components.split(',').any(|n| n == "XeSS"),
                    crate::xess::supported(project)
                );
                for name in components.split(',') {
                    let spec = if project == Clancy && name == "XeSS" {
                        SDK620
                    } else {
                        script
                    };
                    assert!(!component_ready(root.path(), spec, name, project)?);
                }
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "Requires official archives listed in docs/SDK-1.3.3.md"]
    fn windows_release_layouts() -> Result<()> {
        let files =
            PathBuf::from(std::env::var_os("RUNNERAUTO_FIXTURES").context("RUNNERAUTO_FIXTURES")?);
        let (tx, _rx) = std::sync::mpsc::channel();
        for (project, name, tag) in [
            (MiniXs, "MiniXS.exe", "v2.2.1"),
            (Vodka, "v0.8.1/vodka-win64.zip", "v0.8.1"),
            (VodkaRdna, "v1.4.2/vodka-rdna-win64.zip", "v1.4.2"),
            (SherexAmd, "Sherex-AMD-2.5.28-win64.zip", "2.5.28"),
            (Jaxe, "jaxe-v2026.12.18.16.zip", "v2026.12.18.16"),
            (ProjectKovak, "kovak-win64.zip", "v0.8.0"),
            (Shadder, "SHADDER-v11.5-Windows.zip", "v11.5"),
        ] {
            let tmp = tempfile::tempdir()?;
            let r = crate::install_external_engine_package(
                project,
                &files.join(name),
                tmp.path(),
                GpuVendor::Amd,
                Some(tag),
                &tx,
            )
            .context(name.to_owned())?;
            assert!(
                crate::external_engine_installation_files_exist(&r),
                "{project:?}"
            );
            let folder = r.executable.parent().unwrap();
            let exe = if project == SherexAmd {
                folder.join("vodka.exe")
            } else {
                r.executable.clone()
            };
            let (spec, _, expected) = manifest(project, GpuVendor::Amd)?.unwrap();
            assert_eq!(sdk_version(&fs::read(exe)?), Some(expected), "{project:?}");
            if matches!(project, Jaxe | Shadder | SherexAmd) {
                for component in ["D3D12", "FSR", "SDL3"] {
                    assert!(
                        component_ready(folder, spec, component, project)?,
                        "{project:?} {component}"
                    );
                }
                assert_eq!(
                    component_ready(folder, spec, "XeSS", project)?,
                    project != Jaxe
                );
            }
        }
        Ok(())
    }
}
