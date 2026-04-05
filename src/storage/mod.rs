mod load;
mod paths;
mod save;

#[allow(unused_imports)]
pub use self::load::{LoadGameOutcome, load_game};
pub use self::paths::SAVE_PATH;
pub use self::save::{restore_primary_save, save_game};

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::game::new_game;

    #[test]
    fn second_save_creates_backup_file() {
        let dir = unique_test_dir();
        let path = dir.join("savegame.json");

        let mut state = new_game();
        save_game(&path, &state).unwrap();
        assert!(!paths::backup_path(&path).exists());

        state.player.credits += 50;
        save_game(&path, &state).unwrap();
        assert!(paths::backup_path(&path).exists());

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

        let backup = load::load_game_file(&paths::backup_path(&path)).unwrap();
        let primary = load::load_game_file(&path).unwrap();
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
