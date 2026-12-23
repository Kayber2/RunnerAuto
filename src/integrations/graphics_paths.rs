//! Supply only the runtime paths understood by each direct CLI. Script launchers
//! and MiniXS play retain their own discovery rules.
use super::*;

const FSR: [&str; 3] = [
    "amd_fidelityfx_loader_dx12.dll",
    "amd_fidelityfx_upscaler_dx12.dll",
    "amd_fidelityfx_framegeneration_dx12.dll",
];

fn present(file: &Path) -> bool {
    file.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub(super) fn configure(
    project: HomeProjectCard,
    executable: &Path,
    environment: &mut Vec<(OsString, OsString)>,
    mut log: impl Write,
) -> Result<()> {
    use HomeProjectCard::*;
    let prefix = match project {
        ProjectKovak => "KOVAK",
        Jaxe => "JAXE",
        Vodka | VodkaRdna | Shadder | MiniXs | LarpMoreBetter => "LARP",
        VictoryBogdy => "BOGDY",
        _ => return Ok(()),
    };
    let program = std::path::absolute(executable)?;
    let bin = program.parent().context("Missing executable directory")?;
    for (suffix, folder, library) in [
        ("FSR_PATH", "fsr", FSR[0]),
        ("XESS_PATH", "xess", "libxess.dll"),
        ("DLSS_PATH", "dlss", "nvngx_dlss.dll"),
        ("STREAMLINE_DIR", "streamline", "sl.interposer.dll"),
    ] {
        if project == Jaxe && suffix == "STREAMLINE_DIR" {
            continue;
        }
        let key = format!("{prefix}_{suffix}");
        let dir = bin.join(folder);
        if folder == "fsr" {
            for file in FSR {
                let path = dir.join(file);
                if !present(&path) {
                    writeln!(
                        log,
                        "[RunnerAuto] Missing or empty local runtime: {}",
                        path.display()
                    )?;
                }
            }
        }
        // Leave inherited overrides alone when the local runtime is absent.
        if present(&dir.join(library)) {
            environment.push(env_pair(&key, &dir));
            writeln!(log, "[RunnerAuto] {key}={}", dir.display())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use HomeProjectCard::*;

    #[test]
    fn runtime_paths_follow_nested_executable_and_cli_namespace() {
        let root = tempfile::tempdir().unwrap();
        // Build the expected path from native path components on every OS.
        let bin = root.path().join("Versão 1").join("bin");
        for name in FSR.map(|name| format!("fsr/{name}")).into_iter().chain(
            [
                "dlss/nvngx_dlss.dll",
                "streamline/sl.interposer.dll",
                "xess/libxess.dll",
            ]
            .map(String::from),
        ) {
            let path = bin.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"fixture").unwrap();
        }
        for project in HomeProjectCard::ALL {
            let mut env = vec![];
            let mut log = vec![];
            configure(project, &bin.join("engine.exe"), &mut env, &mut log).unwrap();
            let name = match project {
                ProjectKovak => "KOVAK_FSR_PATH",
                Vodka | VodkaRdna | Shadder | MiniXs | LarpMoreBetter => "LARP_FSR_PATH",
                VictoryBogdy => "BOGDY_FSR_PATH",
                Jaxe => "JAXE_FSR_PATH",
                _ => {
                    assert!(env.is_empty());
                    continue;
                }
            };
            assert_eq!(env.len(), if project == Jaxe { 3 } else { 4 });
            let expected = std::path::absolute(bin.join("fsr")).unwrap();
            assert!(env.contains(&env_pair(name, &expected)), "{project:?}: {env:?}");
            assert!(!String::from_utf8(log).unwrap().contains("Missing"));
        }
    }

    #[test]
    fn missing_or_empty_loader_does_not_override_a_custom_path() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("fsr");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(FSR[0]), b"").unwrap();
        let mut env = vec![];
        let mut log = vec![];
        configure(
            ProjectKovak,
            &root.path().join("kovak.exe"),
            &mut env,
            &mut log,
        )
        .unwrap();
        assert!(env.is_empty());
        let text = String::from_utf8(log).unwrap();
        for file in FSR {
            assert!(text.contains(file));
        }
    }
}
