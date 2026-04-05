use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::game::SAVE_VERSION;
use crate::model::GameState;

pub const SAVE_PATH: &str = "savegame.json";

pub struct LoadGameOutcome {
    pub state: GameState,
    pub recovered_from_backup: bool,
}

pub fn load_game(path: &Path) -> Result<LoadGameOutcome> {
    match load_game_file(path) {
        Ok(state) => Ok(LoadGameOutcome {
            state,
            recovered_from_backup: false,
        }),
        Err(primary_error) => {
            let backup = backup_path(path);
            let backup_state = load_game_file(&backup)
                .with_context(|| format!("主存档与备份均不可用。主存档错误：{primary_error}"))?;

            Ok(LoadGameOutcome {
                state: backup_state,
                recovered_from_backup: true,
            })
        }
    }
}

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

fn load_game_file(path: &Path) -> Result<GameState> {
    let content =
        fs::read_to_string(path).with_context(|| format!("读取存档失败: {}", path.display()))?;
    let state: GameState = serde_json::from_str(&content)
        .with_context(|| format!("解析存档失败: {}", path.display()))?;

    if state.save_version != SAVE_VERSION {
        anyhow::bail!(
            "存档版本不匹配，当前程序版本 {}，存档版本 {}",
            SAVE_VERSION,
            state.save_version
        );
    }

    Ok(state)
}

fn backup_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.bak", path.display()))
}

fn temp_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.tmp", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::new_game;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn second_save_creates_backup_file() {
        let dir = unique_test_dir();
        let path = dir.join("savegame.json");

        let mut state = new_game();
        save_game(&path, &state).unwrap();
        assert!(!backup_path(&path).exists());

        state.player.credits += 50;
        save_game(&path, &state).unwrap();
        assert!(backup_path(&path).exists());

        cleanup_test_dir(&dir);
    }

    #[test]
    fn load_uses_backup_when_primary_is_corrupt() {
        let dir = unique_test_dir();
        let path = dir.join("savegame.json");

        let mut first = new_game();
        first.player.credits = 321;
        save_game(&path, &first).unwrap();

        let mut second = first.clone();
        second.player.credits = 654;
        save_game(&path, &second).unwrap();

        fs::write(&path, "{broken json").unwrap();

        let loaded = load_game(&path).unwrap();
        assert!(loaded.recovered_from_backup);
        assert_eq!(loaded.state.player.credits, 321);

        cleanup_test_dir(&dir);
    }

    #[test]
    fn restore_primary_does_not_replace_backup() {
        let dir = unique_test_dir();
        let path = dir.join("savegame.json");

        let mut first = new_game();
        first.player.credits = 321;
        save_game(&path, &first).unwrap();

        let mut second = first.clone();
        second.player.credits = 654;
        save_game(&path, &second).unwrap();

        restore_primary_save(&path, &first).unwrap();

        let backup = load_game_file(&backup_path(&path)).unwrap();
        let primary = load_game_file(&path).unwrap();
        assert_eq!(backup.player.credits, 321);
        assert_eq!(primary.player.credits, 321);

        cleanup_test_dir(&dir);
    }

    fn unique_test_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mud-space-captain-test-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup_test_dir(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }
}
