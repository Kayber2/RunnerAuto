//! Upstream Stiven0101/StivenLVDK v3.9, bin/launch.ps1. Use the packaged cores and SDKs.
use super::*;
use crate::{project_registry, HomeProjectCard::StivenLvdk};
pub struct Adapter;
pub(crate) fn core(dir: &Path, gpu: GpuVendor) -> PathBuf {
    dir.join(if gpu == GpuVendor::Amd {
        "bin/larp-amd/larp.exe"
    } else {
        "bin/vodka.exe"
    })
}
pub(crate) fn extract(source: &Path, dir: &Path, gpu: GpuVendor) -> Result<PathBuf> {
    use std::io::Read;
    anyhow::ensure!(
        source
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| project_registry::package_name_matches(StivenLvdk, s)),
        "RA-STIVEN-PACKAGE · StivenLVDK-vX.Y.zip"
    );
    crate::extract_zip_safe(source, dir)?;
    let wrapper = dir.join("StivenLVDK");
    if wrapper.is_dir() {
        for file in fs::read_dir(&wrapper)? {
            let file = file?;
            let dest = dir.join(file.file_name());
            anyhow::ensure!(!dest.exists(), "RA-STIVEN-PACKAGE · {}", dest.display());
            fs::rename(file.path(), dest)?;
        }
        fs::remove_dir(wrapper)?;
    }
    let exe = core(dir, gpu);
    let mut sig = [0; 2];
    File::open(&exe)?.read_exact(&mut sig)?;
    anyhow::ensure!(
        &sig == b"MZ"
            && exe
                .parent()
                .context("RA-STIVEN")?
                .join("D3D12/D3D12Core.dll")
                .is_file()
            && dir.join("data/7952987A/settings.ini").is_file(),
        "RA-STIVEN · PE / D3D12 / settings.ini"
    );
    Ok(exe)
}
impl PortAdapter for Adapter {
    fn project(&self) -> HomeProjectCard {
        StivenLvdk
    }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        let exe = core(&c.record.path, c.gpu);
        anyhow::ensure!(
            exe == c.record.executable && exe.is_file(),
            "RA-STIVEN · {}",
            exe.display()
        );
        let dir = exe.parent().context("RA-STIVEN")?.to_owned();
        let bin = c.record.path.join("bin");
        let ini = crate::external_quick::read(
            &c.data_dir.join(crate::SAVE_PROFILE).join("settings.ini"),
        )?;
        let mut environment = vec![
            env_pair("LARP_CACHE_DIR", c.cache_dir),
            env_pair("LARP_DATA_DIR", c.data_dir),
            env_pair("LARP_FSR_PATH", &bin.join("fsr")),
        ];
        if c.gpu == GpuVendor::Nvidia {
            environment.push(env_pair("LARP_DLSS_PATH", &bin.join("dlss")));
            if ini.get("frame_generator").as_deref() == Some("dlss") {
                environment.push(env_pair("LARP_STREAMLINE_DIR", &bin.join("streamline")));
            }
            if let Some(res) = ini.get("resolution").filter(|s| {
                s.split_once('x')
                    .is_some_and(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok())
            }) {
                environment.push(("STIVENLVDK_RESOLUTION".into(), res.into()));
            }
        } else if ini.get("frame_generator").as_deref() == Some("dlss") {
            environment.push(("LARP_FRAME_GENERATOR".into(), "mvfg".into()));
        }
        let mut args = vec![
            "run".into(),
            c.game_executable.as_os_str().to_owned(),
            "--execute".into(),
        ];
        if c.console == EngineConsoleMode::SeriesS {
            args.extend(["--console".into(), "series-s".into()]);
        }
        args.push("--".into());
        Ok(LaunchPlan {
            program: exe,
            working_dir: dir,
            args,

            clear_environment: std::env::vars_os()
                .map(|(k, _)| k)
                .filter(|k| {
                    (k.to_string_lossy().starts_with("LARP_") || k == "STIVENLVDK_RESOLUTION")
                        && !environment.iter().any(|(key, _)| key == k)
                })
                .collect(),
            environment,
            stdin_text: None,
            log_name: "runnerauto-stivenlvdk.log",
            display_name: StivenLvdk.label(),
            create_new_console: true,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages() {
        for (s, ok) in [
            ("StivenLVDK-v3.9.zip", true),
            ("StivenLVDK-update-v3.9.zip", false),
            ("main.zip", false),
            ("StivenLVDK-v.zip", false),
        ] {
            assert_eq!(project_registry::package_name_matches(StivenLvdk, s), ok);
        }
        assert!(!project_registry::supports_gpu(
            StivenLvdk,
            GpuVendor::Intel
        ));
    }
    #[test]
    #[ignore = "Requires the official StivenLVDK v3.9 asset"]
    fn official() -> Result<()> {
        let zip = PathBuf::from(std::env::var_os("RUNNERAUTO_FIXTURES").context("fixtures")?)
            .join("StivenLVDK-v3.9.zip");
        let tmp = tempfile::tempdir()?;
        let (tx, _rx) = std::sync::mpsc::channel();
        for gpu in [GpuVendor::Amd, GpuVendor::Nvidia] {
            let root = tmp.path();
            let r = crate::install_external_engine_package(
                StivenLvdk,
                &zip,
                root,
                gpu,
                Some("v3.9"),
                &tx,
            )?;
            assert!(crate::external_engine_installation_files_exist(&r));
            let data = crate::storage_layout::engine_data(root, &r, gpu);
            let game = root.join("game_scarlett_master.exe");
            let c = LaunchContext {
                record: &r,
                game_executable: &game,
                game_dir: root,
                data_dir: &data,
                cache_dir: root,
                logs_dir: root,
                console: EngineConsoleMode::SeriesS,
                fps_limit: 60,
                upscaler: Default::default(),
                frame_generation: Default::default(),
                window_mode: Default::default(),
                gpu,
            };
            let plan = Adapter.build_launch_plan(&c)?;
            assert_eq!(plan.program, core(&r.path, gpu));
            let v = crate::new_ports::capture(root, &r, c.console)?;
            assert_eq!(v["values"]["upscaler_mode"], "balanced");
            let caps = crate::gpu_caps::GpuCaps::detect(gpu, &["NVIDIA GeForce RTX 5090".into()]);
            crate::new_ports::decode(StivenLvdk, v.clone())?.validate_gpu(StivenLvdk, caps)?;
            assert_eq!(crate::new_ports::apply(root, &r, v.clone())?, c.console);
            assert_eq!(crate::new_ports::capture(root, &r, c.console)?, v);
        }
        Ok(())
    }
}
