use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::state::PersistedState;

pub struct Storage {
    path: PathBuf,
}

pub struct LoadResult {
    pub state: PersistedState,
    pub issue: Option<String>,
}

impl Storage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn default_path() -> PathBuf {
        directories::BaseDirs::new()
            .map(|base| {
                base.config_dir()
                    .join("Reminder4Health")
                    .join("state.json")
            })
            .unwrap_or_else(|| PathBuf::from("Reminder4Health-state.json"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> LoadResult {
        match fs::read_to_string(&self.path) {
            Ok(raw) => match serde_json::from_str::<PersistedState>(&raw) {
                Ok(mut state) => {
                    state.settings.normalize();
                    LoadResult {
                        state,
                        issue: None,
                    }
                }
                Err(err) => {
                    let backup = self.backup_corrupt();
                    let issue = match &backup {
                        Some(path) => format!(
                            "state.json 解析失败({err})，已备份到 {}，使用默认值",
                            path.display()
                        ),
                        None => format!("state.json 解析失败({err})，备份失败，使用默认值"),
                    };
                    LoadResult {
                        state: PersistedState::default(),
                        issue: Some(issue),
                    }
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => LoadResult {
                state: PersistedState::default(),
                issue: None,
            },
            Err(err) => {
                let backup = self.backup_corrupt();
                let issue = match &backup {
                    Some(path) => format!(
                        "读取存档失败({err})，已备份到 {}，使用默认值",
                        path.display()
                    ),
                    None => format!("读取存档失败({err})，备份失败，使用默认值"),
                };
                LoadResult {
                    state: PersistedState::default(),
                    issue: Some(issue),
                }
            }
        }
    }

    fn backup_corrupt(&self) -> Option<PathBuf> {
        let stamp = chrono::Local::now().format("%Y%m%d%H%M%S");
        let target = self.path.with_extension(format!("json.corrupt-{stamp}"));
        fs::rename(&self.path, &target).ok().map(|_| target)
    }

    pub fn save(&self, state: &PersistedState) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(state)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::state::{DayState, Settings};

    fn temp_storage(name: &str) -> (Storage, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "reminder4health-storage-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        (Storage::new(dir.join("state.json")), dir)
    }

    #[test]
    fn save_and_load_roundtrip() {
        let (storage, dir) = temp_storage("roundtrip");
        let state = PersistedState {
            settings: Settings {
                interval: 45,
                sound: false,
                water_goal: 10,
                ..Settings::default()
            },
            day: DayState {
                day_key: "2026-3-10".into(),
                drinks: 3,
                water_ms: 123_000,
                worked_ms: 456_000,
                full_since: Some(1_000),
                stand_acks: 0,
            },
            ..PersistedState::default()
        };
        storage.save(&state).unwrap();
        let loaded = storage.load();
        assert!(loaded.issue.is_none());
        assert_eq!(loaded.state.settings.interval, 45);
        assert!(!loaded.state.settings.sound);
        assert_eq!(loaded.state.day.drinks, 3);
        assert_eq!(loaded.state.day.water_ms, 123_000);
        assert_eq!(loaded.state.day.full_since, Some(1_000));
        assert!(!dir.join("state.json.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_uses_defaults_without_issue() {
        let (storage, dir) = temp_storage("missing");
        let loaded = storage.load();
        assert!(loaded.issue.is_none());
        assert_eq!(loaded.state.settings.interval, 30);
        assert_eq!(loaded.state.day.drinks, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let (storage, dir) = temp_storage("corrupt");
        fs::create_dir_all(&dir).unwrap();
        fs::write(storage.path(), b"{ not json").unwrap();
        let loaded = storage.load();
        assert!(loaded.issue.is_some());
        assert_eq!(loaded.state.settings.water_goal, 8);
        assert!(!storage.path().exists());
        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains(".json.corrupt-")
            })
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_from_disk_are_normalized() {
        let (storage, dir) = temp_storage("normalize");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            storage.path(),
            br#"{"settings":{"interval":999,"volume":250,"waterGoal":0,"scale":9.0}}"#,
        )
        .unwrap();
        let loaded = storage.load();
        assert_eq!(loaded.state.settings.interval, 180);
        assert_eq!(loaded.state.settings.volume, 100);
        assert_eq!(loaded.state.settings.water_goal, 1);
        assert_eq!(loaded.state.settings.scale, 3.0);
        assert!(loaded.state.settings.sound);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_path_points_to_appdata() {
        let path = Storage::default_path();
        let text = path.to_string_lossy().to_lowercase();
        assert!(text.ends_with("reminder4health\\state.json") || text.ends_with("reminder4health/state.json"));
    }
}
