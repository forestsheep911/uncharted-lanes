use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::game::SAVE_VERSION;
use crate::model::GameState;

use super::paths::backup_path;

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

pub(crate) fn load_game_file(path: &Path) -> Result<GameState> {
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
