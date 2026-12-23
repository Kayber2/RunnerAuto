//! Linux user-space bootstrap. No package manager, root, or shell command strings.
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;
const SHA: &str = "eb590691841f7fad3fc3ad8fd5db4ccb87849fe7948e62b28ece7a4ee48cc851";
const URL:&str="https://github.com/Open-Wine-Components/umu-launcher/releases/download/1.4.4/umu-launcher-1.4.4-zipapp.tar";
fn data() -> Result<PathBuf> {
    Ok(directories::BaseDirs::new()
        .context("RA-PROTON-HOME")?
        .data_local_dir()
        .join("RunnerAuto/Proton"))
}
pub(crate) fn prefix(card: HomeProjectCard) -> Result<PathBuf> {
    anyhow::ensure!(PROTON_PORTS.contains(&card), "RA-PROTON-PORT");
    Ok(data()?
        .join("Prefixes")
        .join(card.engine_slug().context("RA-PROTON-PORT")?))
}
fn works(path: &Path) -> bool {
    path.is_file()
        && Command::new(path)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}
fn launcher() -> Result<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(run) = std::env::split_paths(&paths)
            .filter(|d| d.is_absolute())
            .map(|d| d.join("umu-run"))
            .find(|p| works(p))
        {
            return Ok(run);
        }
    }
    let dir = data()?.join("umu-1.4.4");
    fs::create_dir_all(&dir)?;
    let archive = dir.join("umu.tar");
    let run = dir.join("umu-run");
    if !archive.is_file() || sha256_file(&archive)? != SHA {
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        Client::builder()
            .timeout(Duration::from_secs(240))
            .build()?
            .get(URL)
            .send()?
            .error_for_status()?
            .copy_to(tmp.as_file_mut())?;
        anyhow::ensure!(sha256_file(tmp.path())? == SHA, "RA-PROTON-SHA256");
        tmp.persist(&archive)?;
    }
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    let status = Command::new("tar")
        .arg("-xOf")
        .arg(&archive)
        .arg("umu/umu-run")
        .stdout(tmp.as_file().try_clone()?)
        .status()?;
    anyhow::ensure!(status.success(), "RA-PROTON-TAR");
    tmp.as_file_mut()
        .set_permissions(fs::Permissions::from_mode(0o755))?;
    tmp.persist(&run)?;
    anyhow::ensure!(works(&run), "RA-PROTON-UMU · python3 / umu-run --version");
    Ok(run)
}
mod selection;
pub(crate) fn capture_label(card:HomeProjectCard)->Option<String>{
 let (runtime,_)=selection::resolve(card).ok()?;
 let label=selection::display(Path::new(&runtime));
 (!label.is_empty()).then_some(label)
}
pub(crate) mod setup;
pub(crate) use selection::{configure, record, row};

fn base(card: HomeProjectCard) -> Result<Command> {
    let mut cmd = Command::new(
        launcher()
            .context("RA-PROTON-UMU · https://github.com/Open-Wine-Components/umu-launcher")?,
    );
    let (runtime, explicit) = selection::resolve(card)?;
    let prefix = explicit.unwrap_or(prefix(card)?);
    fs::create_dir_all(prefix.parent().unwrap())?;
    cmd.env("WINEPREFIX", prefix)
        .env("GAMEID", "umu-default")
        .env("PROTONPATH", runtime)
        .stdin(Stdio::null());
    Ok(cmd)
}
pub(crate) fn prepare(card: HomeProjectCard, tx: &Sender<WorkerEvent>) -> Result<()> {
    let mut cmd = base(card)?;
    let value = |key: &str| cmd.get_envs().find(|(k,_)| *k == key).and_then(|(_,v)| v).map(PathBuf::from);
    let root = value("WINEPREFIX").context("RA-PROTON-PREFIX")?;
    let runtime = value("PROTONPATH").context("RA-PROTON-PATH")?;
    let stage = InstallStage::Runtime(format!("UMU · {} · Steam Runtime", selection::display(&runtime)));
    install_step(tx, stage.clone(), false);
    let path = data()?.join(format!("{}.log", card.engine_slug().unwrap()));
    let log = fs::File::create(&path)?;
    let status = cmd
        // UMU 1.4.4 maps createprefix to an empty EXE. Proton 11 then
        // calls ShellExecuteEx with no target. Run a real Wine builtin.
        .env("PROTON_VERB", "waitforexitandrun")
        .env("STEAM_COMPAT_INSTALL_PATH", path.parent().unwrap())
        .current_dir(path.parent().unwrap())
        .args([r"C:\windows\system32\cmd.exe", "/d", "/c", "exit", "0"])
        .stdout(log.try_clone()?)
        .stderr(log)
        .status()?;
    let ready = [root.join("pfx"), root].iter().any(|p| {
        p.join("drive_c/windows/system32/cmd.exe").is_file() && p.join("system.reg").is_file()
    });
    anyhow::ensure!(
        status.success() && ready,
        "RA-PROTON-SETUP · {status} · cmd.exe / system.reg = {ready} · {}",
        path.display()
    );
    install_step(tx, stage, true);
    Ok(())
}
pub(crate) fn wine_path(value: &std::ffi::OsStr) -> Result<std::ffi::OsString> {
    if !Path::new(value).is_absolute() {
        return Ok(value.to_owned());
    }
    let s = value.to_str().context("RA-PROTON-UTF8")?;
    Ok(format!("Z:{}", s.replace('/', "\\")).into())
}
pub(crate) fn command(card: HomeProjectCard, exe: &Path) -> Result<Command> {
    let mut cmd = base(card)?;
    cmd.arg(exe);
    Ok(cmd)
}
#[test]
fn paths() {
    assert_eq!(
        wine_path("/mnt/Meu Jogo/a.exe".as_ref()).unwrap(),
        r"Z:\mnt\Meu Jogo\a.exe"
    );
    assert_eq!(wine_path("--execute".as_ref()).unwrap(), "--execute");
    assert_eq!(
        PROTON_PORTS
            .map(|p| prefix(p).unwrap())
            .into_iter()
            .collect::<HashSet<_>>()
            .len(),
        7
    );
}

#[test]
fn isolated_prefix_setup() -> Result<()> {
    if std::env::var_os("RA_MOCK_UMU_CHILD").is_some() {
        let (tx, _rx) = mpsc::channel();
        for card in PROTON_PORTS {
            prepare(card, &tx)?;
            prepare(card, &tx)?;
            let bad = prefix(card)?.join("broken");
            fs::write(&bad, "")?;
            assert!(prepare(card, &tx).is_err());
            fs::write(&bad, "fail")?;
            assert!(prepare(card, &tx).is_err());
        }
        let tools = directories::BaseDirs::new().unwrap().data_dir().join("Steam/compatibilitytools.d");
        let card = HomeProjectCard::Vodka;
        let mut previous = prefix(card)?;
        for name in ["GE-Proton11-17", "Proton Experimental"] {
            let tool = tools.join(name);
            fs::create_dir_all(&tool)?;
            fs::write(tool.join("proton"), "")?;
            selection::save(card, Some(&tool))?;
            prepare(card, &tx)?;
            let cmd = command(card, Path::new("vodka.exe"))?;
            let env: std::collections::HashMap<_,_> = cmd.get_envs().collect();
            use std::ffi::OsStr;
            assert_eq!(env[OsStr::new("PROTONPATH")], Some(tool.as_os_str()));
            let dir = PathBuf::from(env[OsStr::new("WINEPREFIX")].unwrap());
            assert_ne!(dir, previous);
            assert!(dir.join("pfx/system.reg").exists());
            previous = dir;
            assert!(selection::resolve(HomeProjectCard::Clancy)?.1.is_none());
            fs::remove_file(tool.join("proton"))?;
            assert!(selection::resolve(card).is_err());
        }
        let larp = HomeProjectCard::LarpCity;
        let tool = tools.join("GE-Proton11-17");
        fs::write(tool.join("proton"), "")?;
        selection::save(larp, Some(&tool))?;
        let mut cmd = Command::new("bash");
        let log = tempfile::tempfile()?;
        configure(&mut cmd, larp, &log)?;
        assert!(cmd.get_envs().any(|(k,v)| k=="PROTONPATH" && v==Some(tool.as_os_str())));
        assert!(cmd.get_envs().any(|(k,v)| k=="WINEPREFIX" && Path::new(v.unwrap()).is_dir()));
        selection::save(card, None)?;
        assert!(selection::resolve(card)?.1.is_none());
        return Ok(());
    }
    let root = tempfile::tempdir()?;
    let run = root.path().join("umu-run");
    fs::write(
        &run,
        r#"#!/bin/sh
case "$1" in
  --version) exit 0 ;;
  'C:\windows\system32\cmd.exe')
    set -eu
    test "$GAMEID" = umu-default
    test "$PROTON_VERB" = waitforexitandrun
    test "$2 $3 $4 $5" = "/d /c exit 0"
    dir="$WINEPREFIX/pfx/drive_c/windows/system32"
    /bin/mkdir -p "$dir"
    if test -s "$WINEPREFIX/broken"; then : > "$dir/cmd.exe"; exit 1; fi
    if test -e "$WINEPREFIX/broken"; then /bin/rm -f "$dir/cmd.exe"; exit 0; fi
    : > "$dir/cmd.exe"
    : > "$WINEPREFIX/pfx/system.reg" ;;
  *) exit 1 ;;
esac
"#,
    )?;
    fs::set_permissions(run, fs::Permissions::from_mode(0o755))?;
    let status = Command::new(std::env::current_exe()?)
        .args(["--exact", "proton::isolated_prefix_setup"])
        .env("RA_MOCK_UMU_CHILD", "1")
        .env("XDG_DATA_HOME", root.path().join("test data"))
        .env("PATH", root.path())
        .status()?;
    assert!(status.success());
    assert_eq!(
        fs::read_dir(root.path().join("test data/RunnerAuto/Proton/Prefixes"))?.count(),
        PROTON_PORTS.len()
    );
    Ok(())
}
