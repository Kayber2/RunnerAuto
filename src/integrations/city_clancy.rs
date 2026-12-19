use super::*;
use crate::new_ports;
pub struct Direct(pub HomeProjectCard);
impl PortAdapter for Direct {
    fn project(&self) -> HomeProjectCard {
        self.0
    }
    fn build_launch_plan(&self, c: &LaunchContext<'_>) -> Result<LaunchPlan> {
        let exe = new_ports::layout(self.0, &c.record.path)?;
        anyhow::ensure!(exe == c.record.executable, "RA-PORT · {}", exe.display());
        let dir = exe.parent().context("RA-PORT")?.to_owned();
        let rc = self.0 == HomeProjectCard::RadeonCity;
        let prefix = if rc { "LARP" } else { "CLANCY" };
        let shaders = if rc {
            let path = dir.join("shader-replace-amd-wide");
            anyhow::ensure!(path.is_dir(), "RA-RC · Sherex AMD 2.4.28");
            path
        } else {
            dir.join("shader-replace")
        };
        anyhow::ensure!(
            std::fs::read_dir(&shaders)?.flatten().any(|e| e
                .path()
                .extension()
                .is_some_and(|x| x == "dxil")
                && e.path().is_file()),
            "RA-PORT · {}",
            shaders.display()
        );
        let mut environment = Vec::new();
        for (key, path) in [
            ("GAME_DIR", c.game_dir),
            ("DATA_DIR", c.data_dir),
            ("CACHE_DIR", c.cache_dir),
            ("SHADER_REPLACE", &shaders),
        ] {
            environment.push(env_pair(&format!("{prefix}_{key}"), path));
        }
        for (name, folder) in [
            ("FSR_PATH", "fsr"),
            ("DLSS_PATH", "dlss"),
            ("SDL_PATH", "sdl"),
            ("XESS_PATH", "xess"),
        ] {
            let path = dir.join(folder);
            if path.is_dir() {
                environment.push(env_pair(&format!("{prefix}_{name}"), &path));
            }
        }
        if rc {
            let ini = crate::external_quick::read(
                &c.data_dir.join(crate::SAVE_PROFILE).join("settings.ini"),
            )?;
            let bindings = c.game_dir.join("bindings.ini");
            if bindings.is_file() {
                environment.push(env_pair("LARP_MNK_BINDINGS", &bindings));
            }
            if let Some(mult) = ini.get("frame_generation") {
                let xess = ini.get("frame_generator").as_deref() == Some("xess") && mult == "2x";
                environment.push(("LARP_XESS_FG".into(), if xess { "2" } else { "0" }.into()));
            }
            for e in new_ports::entries(self.0)
                .iter()
                .filter(|s| s.section == "runnerauto")
            {
                if let (Some(name), Some(value)) = (e.environment, ini.get(e.key)) {
                    anyhow::ensure!(e.options.contains(&value.as_str()), "RA-RC · {}", e.key);
                    environment.push((name.into(), value.into()));
                }
            }
        } else {
            environment.push(("CLANCY_DISPLAY_SIZE".into(), "host".into()));
        }
        Ok(LaunchPlan {
            program: exe,
            working_dir: dir,
            args: vec![
                "run".into(),
                c.game_executable.as_os_str().to_owned(),
                "--execute".into(),
                "--console".into(),
                console_name(c.console).into(),
            ],
            environment,
            clear_environment: vec![],
            stdin_text: None,
            log_name: if rc {
                "runnerauto-radeon-city.log"
            } else {
                "runnerauto-clancy.log"
            },
            display_name: self.0.label(),
            create_new_console: true,
        })
    }
}
