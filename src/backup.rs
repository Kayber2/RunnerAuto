//! Backup dos .ini originais antes de presets, e restauração ao voltar para Normal/Padrão.
use crate::{ops, Installation};
use anyhow::{Context, Result};
use std::{fs, path::{Path, PathBuf}};

pub fn dir_for(r: &Installation) -> PathBuf {
    let name = format!("{}-{}", match r.project { crate::ProjectKind::LarpZero => "larp-zer0-amd", crate::ProjectKind::LarpAmd => "larp-amd", crate::ProjectKind::LarpCity => "larpcity", crate::ProjectKind::LarpNeo => "larpcity-neo" }, r.version.trim_start_matches('v'));
    { let target = crate::storage_layout::release_dir(&r.install_root, crate::storage_layout::PRESET_BACKUPS, r.gpu, r.project.slug(), &r.version);
    let legacy = r.install_root.join(crate::storage_layout::PRESET_BACKUPS).join(ops::safe_filename(&name));
    if !target.exists() {
        let previous = crate::storage_layout::release_dir(&r.install_root, "Backup-Preset", r.gpu, r.project.slug(), &r.version);
        for path in [previous, legacy, r.install_root.join("Backup-Preset").join(ops::safe_filename(&name))] {
            if crate::is_plain_layout_directory(&path) { return path; }
        }
    }
    target }
}

fn files(r: &Installation) -> Vec<(&'static str, PathBuf)> {
    vec![("settings.ini", ops::settings_ini_path(r)), ("options.ini", r.path.join("options.ini"))]
}

/// Grava o original uma única vez; nunca sobrescreve um backup existente.
pub fn snapshot(r: &Installation) -> Result<()> {
    let dir = dir_for(r);
    fs::create_dir_all(&dir).with_context(|| format!("Não foi possível criar {}", dir.display()))?;
    for (name, source) in files(r) {
        let copy = dir.join(name);
        let missing = dir.join(format!("{name}.ausente"));
        if copy.exists() || missing.exists() { continue; }
        if source.is_file() { fs::copy(&source, &copy)?; } else { fs::write(&missing, "")?; }
    }
    Ok(())
}

pub fn mark_preset(r: &Installation) -> Result<()> {
    snapshot(r)?;
    fs::write(dir_for(r).join("preset-ativo"), "")?;
    Ok(())
}

/// Só restaura se um preset foi aplicado, para não apagar ajustes feitos no modo Normal.
pub fn restore(r: &Installation) -> Result<bool> {
    let dir = dir_for(r);
    let flag = dir.join("preset-ativo");
    if !flag.exists() { return Ok(false); }
    for (name, target) in files(r) {
        let copy = dir.join(name);
        if target.is_file() { fs::copy(&target, target.with_extension("ini.bak"))?; }
        if copy.is_file() {
            if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
            fs::copy(&copy, &target)?;
        } else if dir.join(format!("{name}.ausente")).exists() && target.is_file() {
            fs::remove_file(&target)?;
        }
    }
    fs::remove_file(flag)?;
    Ok(true)
}

/// Leva o original para a versão nova após uma atualização.
pub fn carry_over(old: &Installation, new: &Installation) {
    let (from, to): (PathBuf, PathBuf) = (dir_for(old), dir_for(new));
    if from.is_dir() && !Path::new(&to).exists() { let _ = ops::copy_tree_merge(&from, &to); }
}

/// Devolve settings.ini/options.ini ao estado de quando a instalação foi feita (backup original).
/// Não depende de um preset ativo. `Ok(false)` quando não há nada a restaurar.
pub fn reset_to_install_defaults(r: &Installation) -> Result<bool> {
    let dir = dir_for(r);
    if !dir.is_dir() { return Ok(false); }
    let mut changed = false;
    for (name, target) in files(r) {
        let copy = dir.join(name);
        if copy.is_file() {
            if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
            fs::copy(&copy, &target)?;
            changed = true;
        } else if dir.join(format!("{name}.ausente")).exists() && target.is_file() {
            fs::remove_file(&target)?;
            changed = true;
        }
    }
    let _ = fs::remove_file(dir.join("preset-ativo"));
    Ok(changed)
}
