//! XeSS frame generation only. Upscaling is a separate capability.
use super::*;
use ini::IniFile;

pub(super) fn supported(project: HomeProjectCard) -> bool {
    use HomeProjectCard::*;
    match project {
        LarpAmd | LarpZero | Jaxe | Clancy => true,
        _ => external_quick::fields(project)
            .iter()
            .any(|field| field.key == "frame_generator" && field.values.contains(&"xess")),
    }
}

pub(super) fn projects() -> String {
    HomeProjectCard::ALL
        .into_iter()
        .filter(|&p| supported(p))
        .map(HomeProjectCard::label)
        .collect::<Vec<_>>()
        .join(", ")
}

// These two runtimes have a separate launch switch. Never pass "xess"
// to their native frame_generator enum, which doesn't accept that value.
pub(super) fn switch(
    project: HomeProjectCard,
) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match project {
        HomeProjectCard::Jaxe => Some(("frame_gen", "picture", "xess 2x", "JAXE_XESS_FG")),
        HomeProjectCard::Clancy => Some(("CLANCY_XESS_FG", "runnerauto", "2", "CLANCY_XESS_FG")),
        _ => None,
    }
}

pub(super) fn selected(project: HomeProjectCard, ini: &IniFile) -> bool {
    switch(project).is_some_and(|(key, section, value, _)| {
        ini.get_in_section(key, section).as_deref() == Some(value)
    })
}

pub(super) fn set_switch(project: HomeProjectCard, ini: &mut IniFile, on: bool) {
    if let Some((key, section, value, _)) = switch(project) {
        if on {
            ini.remove("frame_generator");
            ini.remove("frame_generation");
            if project == HomeProjectCard::Jaxe {
                ini.set("frame_generation", "off", "picture");
                if ini.get("taa").as_deref() == Some("0") {
                    ini.remove("taa");
                }
            }
            ini.set(key, value, section);
            if matches!(
                ini.get("upscaler").as_deref(),
                None | Some("off" | "default")
            ) {
                ini.set("upscaler", "fsr", "picture");
                ini.set("upscaler_mode", "quality", "picture");
            }
        } else {
            ini.remove_in_section(key, section);
        }
    }
}

pub(super) fn libraries(folder: &Path) -> bool {
    ["libxess_fg.dll", "libxell.dll"].iter().all(|file| {
        folder
            .join("xess")
            .join(file)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_matrix_and_separate_switches() {
        use HomeProjectCard::*;
        for p in HomeProjectCard::ALL {
            assert_eq!(
                supported(p),
                !matches!(p, LarpCity | LarpNeo | MiniXs | StivenLvdk),
                "{p:?}"
            );
        }
        for p in [Jaxe, Clancy] {
            let mut ini =
                IniFile::parse("[picture]\nframe_generator=fsr\nframe_generation=2x\nother=keep\n");
            set_switch(p, &mut ini, true);
            assert!(selected(p, &ini));
            assert!(ini.get("frame_generator").is_none());
            assert_eq!(ini.get("upscaler").as_deref(), Some("fsr"));
            set_switch(p, &mut ini, false);
            assert!(!selected(p, &ini));
            assert_eq!(ini.get("other").as_deref(), Some("keep"));
        }
    }
}
