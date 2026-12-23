//! Replacement shaders are a separate download from the original VODKA project.
//! Pin a reviewed release. Never launch scripts or copy executables from this ZIP.
use super::*;

const URL: &str = "https://github.com/skuza-oss/vodka/releases/download/v0.7.7/vodka-win64.zip";
const SHADER_FILES: usize = 182; // Flat entries in the pinned package, excluding nvidia-od/.
const HASH: &str = "33adef9bf127396137a40876e6ff0eae59da65ca95745c61224234db10961971";

pub(super) fn prepare_shaders(folder: &Path, cache: &Path, tx: &Sender<WorkerEvent>) -> Result<()> {
    let dest = folder.join("shader-replace");
    sdk_cache::plain_chain(folder, &dest)?;
    if dest.try_exists()?
        && dest.join(".runnerauto-shaders").is_file()
        && fs::read_to_string(dest.join(".runnerauto-shaders"))? == HASH
        && fs::read_dir(&dest)?
            .flatten()
            .filter(|e| e.path().extension().is_some() && e.file_type().is_ok_and(|t| t.is_file()))
            .count()
            >= SHADER_FILES
    {
        return Ok(());
    }
    let zip = cache.join("vodka-0.7.7-shaders.zip");
    if !zip.try_exists()? || sha256_file(&zip)? != HASH {
        let tmp = tempfile::tempdir_in(cache)?;
        let file = tmp.path().join("vodka-win64.zip");
        let asset = GithubAsset {
            name: "vodka-win64.zip".into(),
            browser_download_url: URL.into(),
            size: 0,
            digest: Some(HASH.into()),
        };
        download_asset(&asset, &file, tx)?;
        anyhow::ensure!(sha256_file(&file)? == HASH, "RA-RDNA-SHADER-SHA256");
        fs::rename(file, &zip)?;
    }
    let tmp = tempfile::tempdir_in(folder)?;
    let mut archive = ZipArchive::new(File::open(zip)?)?;
    anyhow::ensure!(archive.len() <= MAX_ARCHIVE_ENTRIES, "RA-RDNA-ZIP");
    let mut total = 0u64;
    let mut count = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(name) = entry.name().strip_prefix("shader-replace/") else {
            continue;
        };
        if entry.is_dir() || name.contains('/') {
            continue;
        }
        anyhow::ensure!(
            name.bytes()
                .all(|c| c.is_ascii_hexdigit() || c.is_ascii_lowercase() || c == b'.')
                && !name.starts_with('.')
                && !name.ends_with('.')
                && !name.contains("..")
                && entry.size() <= 32 * 1024 * 1024,
            "RA-RDNA-SHADER-PATH"
        );
        total += entry.size();
        anyhow::ensure!(total <= 512 * 1024 * 1024, "RA-RDNA-SHADER-SIZE");
        if name.ends_with(".dxil") && entry.size() > 0 {
            count += 1
        }
        let mut out = File::create_new(tmp.path().join(name))?;
        let size = entry.size();
        anyhow::ensure!(
            io::copy(&mut entry, &mut out)? == size,
            "RA-RDNA-SHADER-EOF"
        );
    }
    anyhow::ensure!(count > 0, "RA-RDNA-SHADER-EMPTY");
    if dest.try_exists()? {
        // Preserve user overrides and repair missing files only.
        for e in fs::read_dir(tmp.path())? {
            let e = e?;
            let target = dest.join(e.file_name());
            if !target.try_exists()? {
                fs::rename(e.path(), target)?;
            }
        }
    } else {
        fs::rename(tmp.path(), &dest)?;
    }
    let marker = dest.join(".runnerauto-shaders");
    if !marker.try_exists()? {
        File::create_new(marker)?.write_all(HASH.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rdna_catalog_and_gpu_are_independent() {
        let p = HomeProjectCard::VodkaRdna;
        assert_eq!(
            p.repository_url(),
            "https://git.gtahub.st/github/VGLALALA--vodka-rdna"
        );
        assert_eq!(
            p.releases_url(),
            "https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases"
        );
        let port = port_manager::port(p).expect("registered VODKA RDNA source");
        assert!(port.mirror_first);
        assert!(port.mirrors.iter().any(|url| url.contains("VGLALALA--vodka-rdna/releases")));
        assert!(HomeProjectCard::filtered(1).contains(&p));
        assert!(!HomeProjectCard::filtered(2).contains(&p));
        assert!(!project_registry::supports_gpu(p, GpuVendor::Intel));
        assert!(!external_engine_is_compatible(
            p,
            TargetOs::Windows,
            GpuVendor::Amd,
            false
        ));
        assert!(!external_engine_is_compatible(
            p,
            TargetOs::Linux,
            GpuVendor::Amd,
            true
        ));
        assert!(external_engine_hardware_compatible(
            p,
            TargetOs::Windows,
            GpuVendor::Amd,
            true,
            &["RX 9060 XT".into()]
        ));
        assert_eq!(integrations::adapter_for(p).unwrap().project(), p);
        for bad in [
            "vodka-win64.zip",
            "vodka-nr-win64.zip",
            "vodka-rdna-win64.zip.sha256",
            "vodka-launcher.exe",
        ] {
            assert!(!project_registry::package_name_matches(p, bad));
        }
        assert!(project_registry::package_name_matches(
            p,
            "vodka-rdna-win64.zip"
        ));
        let opt = vodka_catalog::options(true, false);
        assert!(!opt
            .iter()
            .any(|(k, _, v)| k.starts_with("neural_") || v.contains(&"dlss")));
        for f in external_quick::fields(p) {
            assert!(
                opt.iter().any(|(k, _, v)| *k == f.key && *v == f.values),
                "{}",
                f.key
            );
        }
        assert_eq!(
            benchmarks::find(p.label())
                .unwrap()
                .unwrap()
                .avg_fps
                .display(),
            "41.6"
        );
    }

    #[test]
    fn sdk_removal_respects_project_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let gpu = GpuVendor::Amd;
        let p = HomeProjectCard::VodkaRdna;
        let sdk = sdk_cache::location(root, gpu, p).unwrap();
        let other = sdk_cache::location(root, gpu, HomeProjectCard::Vodka).unwrap();
        for path in [&sdk, &other] {
            fs::create_dir_all(path).unwrap();
        }
        let target = external_engine_install_parent(root, p, gpu)
            .unwrap()
            .join("v1");
        fs::create_dir_all(&target).unwrap();
        sdk_cache::prepare_removal(&target, gpu, true).unwrap();
        assert!(!sdk.exists() && other.is_dir());
    }

    #[test]
    #[ignore = "requires official RDNA and shader ZIPs in RUNNERAUTO_FIXTURES"]
    fn real_packages() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let files = PathBuf::from(std::env::var_os("RUNNERAUTO_FIXTURES").unwrap());
        let (tx, _rx) = std::sync::mpsc::channel();
        let root = dir.path();
        let p = HomeProjectCard::VodkaRdna;
        let gpu = GpuVendor::Amd;
        let cache = sdk_cache::location(root, gpu, p)?;
        fs::create_dir_all(&cache)?;
        fs::copy(
            files.join("vodka-win64.zip"),
            cache.join("vodka-0.7.7-shaders.zip"),
        )?;
        let record = install_external_engine_package(
            p,
            &files.join("vodka-rdna-win64.zip"),
            root,
            gpu,
            Some("v1.4.1"),
            &tx,
        )?;
        assert!(record.executable.ends_with("vodka.exe"));
        let install = external_engine_as_installation(&record, root);
        assert_eq!(ops::managed_data_project(&install), Some("VODKA-RDNA"));
        assert!(ops::settings_ini_path(&install).starts_with(root.join("Data/AMD/VODKA-RDNA")));
        assert_eq!(
            integrations::runtimes::sdk_version(&fs::read(&record.executable)?),
            Some(620)
        );
        assert!(record.path.starts_with(root.join("Ports/AMD/VODKA-RDNA")));
        prepare_shaders(&record.path, &cache, &tx)?;
        fs::remove_file(
            record
                .path
                .join("shader-replace/002e93a6cc2aa355.compute.dxil"),
        )?;
        prepare_shaders(&record.path, &cache, &tx)?;
        assert!(!record.path.join("shader-replace/vodka.exe").exists());
        assert!(record
            .path
            .join("shader-replace/002e93a6cc2aa355.compute.dxil")
            .is_file());
        Ok(())
    }
}
