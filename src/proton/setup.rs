use super::*;

const STAGE: &str = "Proton-GE Latest";

/// Downloads the latest GE-Proton (or keeps it when already current) using a
/// throwaway prefix, so no game prefix is created or changed here.
pub(crate) fn install_latest(tx: &Sender<WorkerEvent>) -> Result<()> {
    let step = InstallStage::Runtime(STAGE.into());
    install_step(tx, step.clone(), false);
    let run = launcher()?;
    let dir = data()?;
    fs::create_dir_all(&dir)?;
    let temp = tempfile::Builder::new().prefix("setup-").tempdir_in(&dir)?;
    let log_path = dir.join("setup-GE-Proton.log");
    let log = fs::File::create(&log_path)?;
    let prefix = temp.path().join("prefix");
    let status = Command::new(run)
        .env_remove("UMU_NO_PROTON")
        .env_remove("STEAM_COMPAT_DATA_PATH")
        // The launcher resolves this token to the newest GE-Proton release.
        .env("PROTONPATH", "GE-Proton")
        .current_dir(temp.path())
        .env("WINEPREFIX", &prefix)
        .env("GAMEID", "umu-default")
        .env("STEAM_COMPAT_INSTALL_PATH", temp.path())
        .env("PROTON_VERB", "waitforexitandrun")
        .args([r"C:\windows\system32\cmd.exe", "/d", "/c", "exit", "0"])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .status()?;
    let ready = [prefix.join("pfx"), prefix].iter().any(|p| {
        p.join("drive_c/windows/system32/cmd.exe").is_file() && p.join("system.reg").is_file()
    });
    anyhow::ensure!(
        status.success() && ready,
        "RA-PROTON-SETUP · {status} · {}",
        log_path.display()
    );
    anyhow::ensure!(
        selection::has_ge(),
        "RA-PROTON-MISSING · {}",
        log_path.display()
    );
    install_step(tx, step, true);
    Ok(())
}

pub(crate) fn check_selection(card: HomeProjectCard) -> Result<()> {
    selection::resolve(card)?;
    Ok(())
}

#[test]
fn installs_only_ge_proton() -> Result<()> {
    if std::env::var_os("RA_TEST_PROTON_SETUP").is_none() {
        let root = tempfile::tempdir()?;
        let run = root.path().join("umu-run");
        fs::write(
            &run,
            r#"#!/bin/sh
set -eu
if test "$1" = --version; then exit 0; fi
test "$PROTONPATH" = GE-Proton
dest="$XDG_DATA_HOME/Steam/compatibilitytools.d/GE-Proton11-19"
/bin/mkdir -p "$dest" "$WINEPREFIX/pfx/drive_c/windows/system32"
: > "$dest/proton"
: > "$WINEPREFIX/pfx/system.reg"
: > "$WINEPREFIX/pfx/drive_c/windows/system32/cmd.exe"
"#,
        )?;
        fs::set_permissions(&run, fs::Permissions::from_mode(0o755))?;
        let status = Command::new(std::env::current_exe()?)
            .args(["--exact", "proton::setup::installs_only_ge_proton"])
            .env("HOME", root.path())
            .env("PATH", root.path())
            .env("XDG_DATA_HOME", root.path().join("data dir"))
            .env("RA_TEST_PROTON_SETUP", "1")
            .env("PROTONPATH", "wrong")
            .status()?;
        assert!(status.success());
        return Ok(());
    }
    let (tx, _rx) = mpsc::channel();
    assert!(!selection::has_ge());
    install_latest(&tx)?;
    assert!(selection::has_ge());
    assert!(!data()?.join("Prefixes").exists());
    Ok(())
}
