// Embute o ícone e os metadados no RunnerAuto.exe (ícone do arquivo, atalhos e Explorer).
// A falha aqui nunca derruba a compilação: sem o ícone embutido o app continua funcionando,
// pois o ícone da janela/barra de tarefas é definido em tempo de execução.
fn validate_localization() {
    use std::{collections::BTreeMap, fs, path::PathBuf};
    type Catalog = BTreeMap<String, String>;
    let root = PathBuf::from("assets/i18n");
    println!("cargo:rerun-if-changed=assets/i18n");
    let catalog: BTreeMap<String, Catalog> = serde_json::from_str(&fs::read_to_string(root.join("catalog.json")).expect("read i18n catalog")).expect("parse i18n catalog");
    let manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("locales/manifest.json")).expect("read locale manifest")).expect("parse locale manifest");
    let locales = ["pt-BR", "en-US", "es-ES"];
    assert_eq!(catalog.len(), locales.len(), "unexpected locale count");
    let reference = catalog.get("en-US").expect("missing en-US");
    // Stable semantic UI keys must exist in every supported catalog.
    for source in ["src/notifications.rs", "src/edge_docking.rs", "src/performance_profiles.rs", "src/main.rs", "src/home_panels.rs", "src/external_quick.rs"] {
        println!("cargo:rerun-if-changed={source}");
        let text = fs::read_to_string(source).expect("read localization consumer");
        for key in text.split('"').filter(|value| {
            ["dock.", "profile.", "game_mode.", "tray."].iter().any(|prefix| value.strip_prefix(*prefix).is_some_and(|tail| !tail.is_empty() && tail.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_')))
        }) {
            assert!(reference.contains_key(key), "missing UI localization: {key}");
        }
    }
    let entries = manifest["languages"].as_array().expect("invalid languages manifest");
    assert_eq!(entries.len(), locales.len());
    for code in locales {
        let expected = catalog.get(code).expect("missing supported locale");
        assert!(expected.keys().eq(reference.keys()), "locale keys differ: {code}");
        assert!(expected.values().all(|v| !v.trim().is_empty()), "empty translation: {code}");
        let info = entries.iter().find(|entry| entry["id"].as_str() == Some(code)).expect("missing manifest locale");
        let mut merged = Catalog::new();
        for file in info["files"].as_array().expect("missing modules") {
            let path = root.join("locales").join(code).join(file.as_str().expect("invalid module name"));
            let module: Catalog = serde_json::from_str(&fs::read_to_string(path).expect("read locale module")).expect("parse locale module");
            for (key, value) in module { assert!(merged.insert(key, value).is_none(), "duplicate module key: {code}"); }
        }
        assert!(merged == *expected, "catalog out of sync: {code}; run python scripts/i18n_sync.py");
        let path = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join(format!("i18n-{code}.json"));
        fs::write(path, serde_json::to_vec(&merged).expect("serialize locale")).expect("write locale");
    }
}

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rerun-if-changed=src/monitor/pengvin_layer.c");
        println!("cargo:rerun-if-changed=vendor/vulkan/include");
        println!("cargo:rerun-if-env-changed=CC");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let status = std::process::Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
            .args(["-shared", "-fPIC", "-O2", "-std=gnu11", "-fvisibility=hidden",
                   "-Ivendor/vulkan/include", "-pthread", "-Wl,-z,defs", "src/monitor/pengvin_layer.c", "-o"])
            .arg(out.join("librunnerauto_present.so"))
            .status().expect("Linux C compiler");
        assert!(status.success(), "PengVIn Vulkan layer build failed");
    }
    validate_localization();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/runnerauto.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let result = std::panic::catch_unwind(|| {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/runnerauto.ico");
        res.set("ProductName", "RunnerAuto");
        res.set("FileDescription", "RunnerAuto");
        res.set("InternalName", "RunnerAuto");
        res.set("OriginalFilename", "RunnerAuto.exe");
        res.set("CompanyName", "RunnerAuto");
        res.set("LegalCopyright", "MIT License");
        res.compile()
    });
    match result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => println!("cargo:warning=Não foi possível embutir o ícone no .exe: {error}"),
        Err(_) => println!("cargo:warning=Não foi possível embutir o ícone no .exe (compilador de recursos ausente)"),
    }
}
