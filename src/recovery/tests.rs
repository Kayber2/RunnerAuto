use super::*;

fn file(p: &Path, data: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn record(root: &Path, version: &str) -> Installation {
    let path = root.join("Ports/AMD").join(version);
    fs::create_dir_all(&path).unwrap();
    Installation {
        id: "native".into(),
        project: ProjectKind::LarpCity,
        version: version.into(),
        platform: TargetOs::Windows,
        gpu: GpuVendor::Amd,
        path,
        install_root: root.into(),
        installed_at: String::new(),
        game_dir: None,
        applied_profile: None,
        applied_profile_revision: 0,
    }
}
fn interaction(
    r: &Installation,
    root: &Path,
    respond: impl FnOnce(Box<Prompt>),
) -> Result<Transaction> {
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        let worker =
            scope.spawn(move || prepare_in(r, &tx, &HashSet::from([root.to_owned()]), false));
        if let Ok(WorkerEvent::Recovery(p)) = rx.recv_timeout(Duration::from_secs(10)) {
            respond(p)
        } else {
            panic!("expected recovery dialog")
        };
        worker.join().unwrap()
    })
}
fn answer(mut p: Box<Prompt>, save: Choice, cache: Choice) {
    p.save.choice = save;
    p.cache.choice = cache;
    assert!(p.answer.send(Some((p.save, p.cache))).is_ok());
}
fn remove(r: &Installation) -> PathBuf {
    let profile = ops::profile_dir_readonly(r);
    file(&profile.join("saves/user/slot"), b"progress");
    file(&profile.join("storage/slot"), b"storage");
    file(&profile.join("settings.ini"), b"old settings");
    file(&r.path.join("shader_cache/pipeline"), b"shader");
    file(&r.path.join("cache/sub/data"), b"cache");
    let path = remove_library_port(
        r,
        None,
        &r.install_root,
        removal::Options::inspect(r, false),
    )
    .unwrap();
    assert!(!r.path.exists());
    PathBuf::from(path)
}
#[test]
fn native_upgrade_downgrade_same_version_and_drive_change() {
    for project in [
        ProjectKind::LarpCity,
        ProjectKind::LarpNeo,
        ProjectKind::LarpAmd,
    ] {
        for version in ["v1", "v2", "v3"] {
            let old = tempfile::tempdir().unwrap();
            let new = tempfile::tempdir().unwrap();
            let mut r = record(old.path(), "v2");
            r.project = project;
            let source = remove(&r);
            let mut next = record(new.path(), version);
            next.project = project;
            let profile = ops::profile_dir_readonly(&next);
            file(&profile.join("settings.ini"), b"new settings");
            interaction(&next, old.path(), |p| {
                assert_eq!(p.save.list.items.len(), 1);
                assert_eq!(p.cache.list.items.len(), 1);
                assert!(p.save.list.items[0].label(UiLocale::PtBr).contains("v2"));
                answer(p, Choice::Restore(0), Choice::Restore(0))
            })
            .unwrap()
            .commit();
            assert_eq!(
                fs::read(profile.join("settings.ini")).unwrap(),
                b"new settings"
            );
            assert_eq!(
                fs::read(profile.join("saves/user/slot")).unwrap(),
                b"progress"
            );
            assert_eq!(fs::read(profile.join("storage/slot")).unwrap(), b"storage");
            assert_eq!(
                fs::read(next.path.join("cache/sub/data")).unwrap(),
                b"cache"
            );
            assert_eq!(
                fs::read(next.path.join("shader_cache/pipeline")).unwrap(),
                b"shader"
            );
            assert!(source.join(SAVE_PROFILE).join("saves/user/slot").exists());
            assert!(old.path().join(CACHE).exists());
        }
    }
}
#[test]
fn cancel_and_failed_publish_keep_both_live_trees() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    remove(&record(root, "v1"));
    let r = record(root, "v2");
    let live = ops::profile_dir_readonly(&r).join("saves/current");
    file(&live, b"newer");
    let cache = r.path.join("cache/current");
    file(&cache, b"alive");
    assert!(interaction(&r, root, |p| {
        assert!(p.save.choice == Choice::Keep && p.cache.choice == Choice::Keep);
        p.answer.send(None).unwrap()
    })
    .is_err());
    assert!(live.exists() && cache.exists());
    let tx = interaction(&r, root, |p| answer(p, Choice::Restore(0), Choice::Fresh)).unwrap();
    assert!(!live.exists() && !cache.exists());
    drop(tx);
    assert_eq!(fs::read(live).unwrap(), b"newer");
    assert_eq!(fs::read(cache).unwrap(), b"alive");
    assert!(!r.path.join("shader_cache").exists());
}
#[test]
fn changed_source_aborts_and_rolls_back_save() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    remove(&record(root, "v1"));
    let r = record(root, "v2");
    let result = interaction(&r, root, |p| {
        file(
            &p.cache.list.items[0].source[0].1.join("sub/data"),
            b"changed",
        );
        answer(p, Choice::Restore(0), Choice::Restore(0))
    });
    assert!(result.is_err());
    assert!(!ops::has_saves(&r));
    interaction(&r, root, |p| {
        assert!(p.cache.list.invalid && p.cache.list.items.is_empty());
        answer(p, Choice::Restore(0), Choice::Fresh)
    })
    .unwrap()
    .commit();
    assert!(ops::has_saves(&r));
}
#[test]
fn corrupt_save_omitted_and_legacy_copy_available() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let source = remove(&record(root, "v1"));
    file(&source.join(SAVE_PROFILE).join("saves/user/slot"), b"bad");
    let old = source
        .parent()
        .unwrap()
        .join("uninstall-20260201-123456-123456")
        .join(SAVE_PROFILE);
    file(&old.join("saves/user/slot"), b"legacy");
    let mut r = record(root, "v3");
    r.gpu = GpuVendor::Nvidia;
    interaction(&r, root, |p| {
        assert!(p.save.list.invalid);
        assert_eq!(p.save.list.items.len(), 1);
        assert!(p.save.list.items[0]
            .label(UiLocale::PtBr)
            .contains("01/02/2026  12:34:56"));
        assert!(!p.cache.visible());
        answer(p, Choice::Restore(0), Choice::Fresh)
    })
    .unwrap()
    .commit();
    assert_eq!(
        fs::read(ops::profile_dir_readonly(&r).join("saves/user/slot")).unwrap(),
        b"legacy"
    );
}
#[test]
fn fresh_save_and_legacy_cache_are_independent() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let legacy = root.join(CACHE).join("AMD/LarpCity/v0/cache/item");
    file(&legacy, b"pipeline");
    let r = record(root, "v1");
    let live = ops::profile_dir_readonly(&r).join("saves/live");
    file(&live, b"progress");
    interaction(&r, root, |p| answer(p, Choice::Fresh, Choice::Restore(0)))
        .unwrap()
        .commit();
    assert!(!live.exists());
    assert!(legacy.exists());
    assert_eq!(fs::read(r.path.join("cache/item")).unwrap(), b"pipeline");
    interaction(&r, root, |p| answer(p, Choice::Restore(0), Choice::Fresh))
        .unwrap()
        .commit();
    assert_eq!(fs::read(live).unwrap(), b"progress");
    assert!(!r.path.join("cache/item").exists());
    assert!(legacy.exists());
}
#[test]
fn no_prompt_without_candidates_or_for_other_project() {
    let tmp = tempfile::tempdir().unwrap();
    remove(&record(tmp.path(), "v1"));
    let mut r = record(tmp.path(), "v3");
    r.project = ProjectKind::LarpNeo;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    prepare_in(&r, &tx, &HashSet::from([tmp.path().to_owned()]), false)
        .unwrap()
        .commit();
}
#[test]
fn managed_cache_and_external_saves_survive_new_release() {
    for slug in ["JAXE", "MiniXS", "VODKA", "SHADDER"] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut old = record(root, "v1");
        old.id = format!("cli-{}-fixture", slug.to_lowercase());
        let managed = root.join("Cache/AMD").join(slug);
        file(&managed.join("v1/compiled"), b"compiled");
        remove(&old);
        let mut new = record(root, "v2");
        new.id = old.id;
        interaction(&new, root, |p| {
            answer(p, Choice::Restore(0), Choice::Restore(0))
        })
        .unwrap()
        .commit();
        assert_eq!(fs::read(managed.join("v2/compiled")).unwrap(), b"compiled");
        assert!(managed.join("v1/compiled").is_file());
        assert!(root
            .join("Data/AMD")
            .join(slug)
            .join("v2")
            .join(SAVE_PROFILE)
            .join("saves/user/slot")
            .is_file());
    }
}
#[test]
fn modal_renders_in_each_locale_and_escape_cancels() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let ctx = egui::Context::default();
    let mut app = RunnerAutoApp::new_with_config(
        &ctx,
        UserConfig {
            install_root: root.into(),
            ..Default::default()
        },
        false,
    );
    remove(&record(root, "v1"));
    let r = record(root, "v2");
    for (locale, label) in [
        (UiLocale::PtBr, "Começar um novo jogo"),
        (UiLocale::En, "Start a new game"),
        (UiLocale::Es, "Empezar una partida nueva"),
    ] {
        let result = interaction(&r, root, |p| {
            app.recovery = Some(p);
            app.locale = locale;
            let mut seen = false;
            for i in 0..4 {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1024., 768.),
                    )),
                    ..Default::default()
                };
                if i == 3 {
                    input.events.push(egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    });
                }
                let output = ctx.run(input, |ctx| app.draw_recovery(ctx));
                seen |= output
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label));
            }
            assert!(seen, "{label}");
            assert!(app.recovery.is_none());
        });
        assert!(result.is_err());
    }
}
#[cfg(unix)]
#[test]
fn symlink_in_cache_stops_removal() {
    let tmp = tempfile::tempdir().unwrap();
    let r = record(tmp.path(), "v1");
    std::os::unix::fs::symlink(tmp.path(), r.path.join("cache")).unwrap();
    assert!(uninstall_installation(&r, false).is_err());
    assert!(r.path.is_dir());
}

#[test]
fn orphan_runtime_cache_excludes_installed_versions() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut r = record(root, "v3");
    r.id = "cli-vodka-id".into();
    file(&root.join("Cache/AMD/VODKA/v1/data"), b"old");
    file(&root.join("Cache/AMD/VODKA/v2/data"), b"other");
    file(&root.join("Ports/AMD/VODKA/v2/vodka.exe"), b"MZ");
    interaction(&r, root, |p| {
        assert_eq!(p.cache.list.items.len(), 1);
        assert!(p.cache.list.items[0].legacy);
        answer(p, Choice::Keep, Choice::Restore(0))
    })
    .unwrap()
    .commit();
    assert_eq!(
        fs::read(root.join("Cache/AMD/VODKA/v3/data")).unwrap(),
        b"old"
    );
    assert_eq!(
        fs::read(root.join("Cache/AMD/VODKA/v2/data")).unwrap(),
        b"other"
    );
}

#[test]
fn missing_manifest_does_not_downgrade_to_unverified() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let backup = remove(&record(root, "v1"));
    fs::remove_file(backup.join(META)).unwrap();
    interaction(&record(root, "v2"), root, |p| {
        assert!(p.save.list.invalid && p.save.list.items.is_empty());
        answer(p, Choice::Fresh, Choice::Fresh)
    })
    .unwrap()
    .commit();
}

#[test]
fn choose_older_snapshot_without_merging_or_consuming() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let first = remove(&record(root, "v1"));
    let r = record(root, "v1");
    let profile = ops::profile_dir_readonly(&r);
    file(&profile.join("saves/later"), b"next");
    file(&r.path.join("cache/new"), b"later");
    remove_library_port(&r, None, root, removal::Options::inspect(&r, false)).unwrap();
    let next = record(root, "v2");
    interaction(&next, root, |p| {
        assert_eq!(p.save.list.items.len(), 2);
        assert_eq!(p.cache.list.items.len(), 2);
        answer(p, Choice::Restore(1), Choice::Restore(1))
    })
    .unwrap()
    .commit();
    assert!(first.is_dir());
    assert!(!next.path.join("cache/new").exists());
    assert!(next.path.join("cache/sub/data").exists());
    assert!(ops::profile_dir_readonly(&next)
        .join("saves/user/slot")
        .exists());
    assert!(!ops::profile_dir_readonly(&next)
        .join("saves/later")
        .exists());
}

#[test]
fn changes_while_dialog_open_cannot_overwrite_new_progress() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let r = record(root, "v1");
    let slot = ops::profile_dir_readonly(&r).join("saves/slot");
    file(&slot, b"before");
    assert!(interaction(&r, root, |p| {
        file(&slot, b"after");
        answer(p, Choice::Fresh, Choice::Fresh)
    })
    .is_err());
    assert_eq!(fs::read(slot).unwrap(), b"after");
}

// Isolate AppData and configuration from the developer's account, even with
// the full suite running in parallel. Exercise the actual publication hook.
#[cfg(target_os = "linux")]
#[test]
fn all_external_adapters_publish_after_confirmation() {
    if std::env::var_os("RUNNERAUTO_ISOLATED_RECOVERY").is_none() {
        let home = tempfile::tempdir().unwrap();
        let result = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "recovery::tests::all_external_adapters_publish_after_confirmation",
                "--nocapture",
            ])
            .env("RUNNERAUTO_ISOLATED_RECOVERY", "1")
            .env("HOME", home.path())
            .env("LOCALAPPDATA", home.path())
            .env("XDG_CONFIG_HOME", home.path().join("config"))
            .env("XDG_DATA_HOME", home.path().join("local"))
            .env("KOVAK_DATA_DIR", home.path().join("kovak"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    for port in project_registry::EXTERNAL_PROJECTS {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let parent = external_engine_install_parent(root, port.project, GpuVendor::Amd).unwrap();
        let stage = |version: &str| {
            let path = parent.join(".runnerauto-stage-test");
            let executable = path.join(port.executable);
            file(&executable, b"MZ");
            ExternalEngineInstallation {
                project: port.project,
                gpu: Some(GpuVendor::Amd),
                version: version.into(),
                path,
                executable,
                installed_at: "2026".into(),
                game_dir: None,
                game_executable: None,
                linked: false,
            }
        };
        let old = engine_replace::publish_with_recovery(stage("v1"), None, None).unwrap();
        let r = external_engine_as_installation(&old, root);
        let profile = ops::profile_dir_readonly(&r);
        file(&profile.join("saves/slot"), b"saved");
        file(&r.path.join("shader_cache/pipeline"), b"compiled");
        remove_library_port(&r, Some(&old), root, removal::Options::inspect(&r, false)).unwrap();
        let new = stage("v2");
        let (tx, rx) = mpsc::channel();
        let worker =
            thread::spawn(move || engine_replace::publish_with_recovery(new, None, Some(&tx)));
        let WorkerEvent::Recovery(prompt) = rx.recv_timeout(Duration::from_secs(15)).unwrap()
        else {
            panic!()
        };
        assert!(!parent.join("v2").exists());
        assert!(!prompt.cache.shared && !prompt.save.shared);
        answer(prompt, Choice::Restore(0), Choice::Restore(0));
        let current = worker.join().unwrap().unwrap();
        let install = external_engine_as_installation(&current, root);
        assert_eq!(
            fs::read(ops::profile_dir_readonly(&install).join("saves/slot")).unwrap(),
            b"saved"
        );
        assert_eq!(
            fs::read(current.path.join("shader_cache/pipeline")).unwrap(),
            b"compiled"
        );
        assert!(current.executable.is_file());
    }
}
