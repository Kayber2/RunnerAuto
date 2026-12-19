//! Runtime preparation using pinned upstream installers, never a script from an arbitrary ZIP.
use super::*;

pub(crate) fn prepare(project: HomeProjectCard, executable: &Path, gpu: GpuVendor, logs: &Path, root: &Path, progress: Option<&std::sync::mpsc::Sender<crate::WorkerEvent>>) -> Result<()> {
    #[cfg(any(not(windows), test))]
    { let _ = (project, executable, gpu, logs, root, progress); return Ok(()); }
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        let (script, components, repair_only) = match project {
            HomeProjectCard::VodkaRdna => (include_str!("../../scripts/runtime-prep/vodka-0.7.6.ps1"), "D3D12,SDL3,FSR", false),
            HomeProjectCard::Vodka => (include_str!("../../scripts/runtime-prep/vodka-0.7.6.ps1"), recommended(gpu)?, false),
            HomeProjectCard::RadeonCity => (include_str!("../../scripts/runtime-prep/agility-621.ps1"), "D3D12,FSR,SDL3,XeSS", false),
            HomeProjectCard::Clancy => (include_str!("../../scripts/runtime-prep/clancy.ps1"), if gpu == GpuVendor::Nvidia { "D3D12,FSR,DLSS" } else { "D3D12,FSR" }, false),
            HomeProjectCard::ProjectKovak => (include_str!("../../scripts/runtime-prep/kovak-0.8.0.ps1"), recommended(gpu)?, false),
            HomeProjectCard::SherexAmd => (include_str!("../../scripts/runtime-prep/agility-621.ps1"), "D3D12,FSR,SDL3,XeSS", false),
            HomeProjectCard::Jaxe => (include_str!("../../scripts/runtime-prep/agility-621.ps1"), "D3D12", true),
            HomeProjectCard::MiniXs | HomeProjectCard::Shadder => (include_str!("../../scripts/runtime-prep/vodka-0.7.6.ps1"), "D3D12", true),
            _ => return Ok(()),
        };
        let folder = executable.parent().context("Runtime sem pasta-pai")?;
        let runtime_exe = if project == HomeProjectCard::SherexAmd { folder.join("vodka.exe") } else { executable.to_path_buf() };
        let expected = if matches!(project, HomeProjectCard::RadeonCity | HomeProjectCard::SherexAmd | HomeProjectCard::Jaxe) { 621 } else { 620 };
        if repair_only && folder.join("D3D12").join("D3D12Core.dll").is_file() { return Ok(()); }
        let actual = sdk_version(&fs::read(&runtime_exe)?).context("RA-RUNTIME-001: nao foi possivel confirmar D3D12SDKVersion do executavel")?;
        if actual != expected { bail!("RA-RUNTIME-001: SDK {} solicitado; manifesto integrado suporta {}. Atualize o manifesto antes de instalar DLLs.", actual, expected); }
        // Sherex registers a command wrapper; its source documents vodka.exe beside it.
        if project == HomeProjectCard::SherexAmd && !folder.join("vodka.exe").is_file() {
            bail!("RA-RUNTIME-001: vodka.exe do Sherex nao encontrado ao lado do script.");
        }
        fs::create_dir_all(logs)?;
        let temp = tempfile::tempdir()?;
        let installer = temp.path().join("get-runtimes.ps1");
        fs::write(&installer, script)?;
        let log_path = logs.join("runnerauto-runtime-preparation.log");
        let log = OpenOptions::new().create(true).append(true).open(&log_path)?;
        let mut header = log.try_clone()?;
        writeln!(header, "\n{} {:?} {:?}: {}", Local::now(), project, gpu, components)?;
        let system_root = std::env::var_os("SystemRoot").context("SystemRoot ausente")?;
        let powershell = PathBuf::from(system_root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        // PowerShell 5.1 does not consistently accept extended-length DOS paths.
        let destination = folder.to_string_lossy();
        let destination = destination.strip_prefix(r"\\?\").unwrap_or(destination.as_ref());
        let cache = if matches!(project, HomeProjectCard::Vodka | HomeProjectCard::VodkaRdna) {
            Some(crate::sdk_cache::location(root, gpu, project)?)
        } else { None };
        // Serialize cache preparation across RunnerAuto processes; the OS releases the lock on exit.
        let _cache_lock = if let Some(cache) = &cache {
            fs::create_dir_all(cache)?;
            let lock = OpenOptions::new().read(true).write(true).create(true).open(cache.join(".runnerauto-sdk.lock"))?;
            fs2::FileExt::lock_exclusive(&lock)?;
            Some(lock)
        } else { None };
        if project == HomeProjectCard::VodkaRdna {
            let (silent, _rx) = std::sync::mpsc::channel();
            let tx = progress.unwrap_or(&silent);
            crate::install_step(tx, crate::InstallStage::Runtime("VODKA · shader-replace".into()), false);
            crate::rdna::prepare_shaders(folder, cache.as_deref().context("RA-RDNA-SDK")?, tx)?;
            crate::install_step(tx, crate::InstallStage::Runtime("VODKA · shader-replace".into()), true);
        }
        for component in components.split(',') {
        let label = match component {
            "D3D12" => format!("Direct3D 12 Agility SDK ({expected})"),
            "FSR" => "AMD FidelityFX / FSR".to_owned(),
            "XeSS" => "Intel XeSS / XeSS-FG".to_owned(),
            "DLSS" => "NVIDIA DLSS".to_owned(),
            "Streamline" => "NVIDIA Streamline".to_owned(),
            other => other.to_owned(),
        };
        if let Some(tx) = progress { crate::install_step(tx, crate::InstallStage::Runtime(label.clone()), false); }
        let mut command = Command::new(&powershell);
        command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&installer);
        if let Some(cache) = &cache {
            let path = cache.to_string_lossy();
            command.arg("-Destination").arg(path.strip_prefix(r"\\?\").unwrap_or(path.as_ref()))
                .arg("-DeployTo").arg(destination);
        } else { command.arg("-Destination").arg(destination); }
        let status = command.arg("-Components").arg(component)
            .current_dir(folder).stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log.try_clone()?))
            .creation_flags(0x08000000).status()
            .context("Nao foi possivel iniciar o preparador de runtimes")?;
        if !status.success() || !folder.join("D3D12").join("D3D12Core.dll").is_file() {
            bail!("RA-RUNTIME-001: falha na preparacao de dependencias. Consulte {}", log_path.display());
        }
        if let Some(tx) = progress { crate::install_step(tx, crate::InstallStage::Runtime(label), true); }
        }
        Ok(())
    }
}

#[cfg(windows)]
fn recommended(gpu: GpuVendor) -> Result<&'static str> {
    match gpu {
        GpuVendor::Nvidia => Ok("D3D12,SDL3,DLSS,Streamline,FSR,XeSS"),
        GpuVendor::Amd | GpuVendor::Intel => Ok("D3D12,SDL3,FSR,XeSS"),
        GpuVendor::Unknown => bail!("RA-RUNTIME-001: GPU nao identificada; selecione o hardware antes de preparar o motor."),
    }
}

// Read the PE32+ data export without loading or executing the engine.
pub(crate) fn sdk_version(bytes: &[u8]) -> Option<u32> {
    fn u16at(b: &[u8], p: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(p..p.checked_add(2)?)?.try_into().ok()?)) }
    fn u32at(b: &[u8], p: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(p..p.checked_add(4)?)?.try_into().ok()?)) }
    if bytes.get(..2)? != b"MZ" { return None; }
    let pe = u32at(bytes, 60)? as usize;
    if bytes.get(pe..pe.checked_add(4)?)? != b"PE\0\0" { return None; }
    let sections = u16at(bytes, pe+6)? as usize;
    let opt = pe+24;
    if u16at(bytes,opt)? != 0x20b { return None; }
    let table = opt + u16at(bytes,pe+20)? as usize;
    let offset = |rva: u32| -> Option<usize> {
        for i in 0..sections {
            let p = table+i*40;
            let va = u32at(bytes,p+12)?;
            let size = u32at(bytes,p+16)?;
            if let Some(delta) = rva.checked_sub(va) {
                if delta < size { return Some(u32at(bytes,p+20)?.checked_add(delta)? as usize); }
            }
        }
        None
    };
    let export = offset(u32at(bytes,opt+112)?)?;
    let count = u32at(bytes,export+24)? as usize;
    let funcs = offset(u32at(bytes,export+28)?)?;
    let names = offset(u32at(bytes,export+32)?)?;
    let ords = offset(u32at(bytes,export+36)?)?;
    for i in 0..count.min(65536) {
        let name = offset(u32at(bytes,names+i*4)?)?;
        if bytes.get(name..name.checked_add(16)?)? == b"D3D12SDKVersion\0" {
            let ordinal = u16at(bytes,ords+i*2)? as usize;
            return u32at(bytes,offset(u32at(bytes,funcs+ordinal*4)?)?);
        }
    }
    None
}
