use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::model::GameState;

use super::paths::{backup_path, temp_path};

pub fn save_game(path: &Path, state: &GameState) -> Result<()> {
    save_game_impl(path, state, true)
}

pub fn restore_primary_save(path: &Path, state: &GameState) -> Result<()> {
    save_game_impl(path, state, false)
}

fn save_game_impl(path: &Path, state: &GameState, refresh_backup: bool) -> Result<()> {
    let json = serde_json::to_string_pretty(state).context("序列化存档失败")?;
    let tmp = temp_path(path);
    let backup = backup_path(path);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建存档目录失败: {}", parent.display()))?;
    }

    fs::write(&tmp, json).with_context(|| format!("写入临时存档失败: {}", tmp.display()))?;

    if refresh_backup && path.exists() {
        fs::copy(path, &backup).with_context(|| {
            format!(
                "创建存档备份失败: {} -> {}",
                path.display(),
                backup.display()
            )
        })?;
    }

    if path.exists() {
        fs::remove_file(path).with_context(|| format!("替换旧存档失败: {}", path.display()))?;
    }

    fs::rename(&tmp, path)
        .with_context(|| format!("提交新存档失败: {} -> {}", tmp.display(), path.display()))?;

    Ok(())
}
