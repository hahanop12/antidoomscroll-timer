//! Settings, stored as JSON in the system's app config folder.
//!
//! Unknown keys and invalid values are dropped when loading and saving; each
//! missing value falls back to its default.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

pub const LANGUAGES: [&str; 5] = ["DE", "EN", "FR", "ZH", "RU"];
pub const THEMES: [&str; 3] = ["light", "dark", "system"];
pub const MAX_MINUTES: u64 = 24 * 60;
pub const MAX_VIDEOS: u64 = 999;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Config {
    pub language: String,
    pub theme: String,
    /// Minutes, at least 1.
    pub time_limit: u32,
    /// Number of videos, 0 = no video limit.
    pub video_limit: u32,
    pub close_browser: bool,
    pub standby: bool,
    /// Start the app at login.
    pub autostart: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: "EN".into(),
            theme: "dark".into(),
            time_limit: 15,
            video_limit: 5,
            close_browser: true,
            standby: false,
            autostart: true,
        }
    }
}

impl Config {
    /// Copies every known, valid value from `data` into `self`.
    pub fn merge(&mut self, data: &Value) {
        let Some(map) = data.as_object() else { return };
        if let Some(v) = map.get("language").and_then(Value::as_str) {
            if LANGUAGES.contains(&v) {
                self.language = v.to_owned();
            }
        }
        if let Some(v) = map.get("theme").and_then(Value::as_str) {
            if THEMES.contains(&v) {
                self.theme = v.to_owned();
            }
        }
        if let Some(v) = map.get("time_limit").and_then(as_count) {
            if (1..=MAX_MINUTES).contains(&v) {
                self.time_limit = v as u32;
            }
        }
        if let Some(v) = map.get("video_limit").and_then(as_count) {
            if v <= MAX_VIDEOS {
                self.video_limit = v as u32;
            }
        }
        for (key, field) in [
            ("close_browser", &mut self.close_browser),
            ("standby", &mut self.standby),
            ("autostart", &mut self.autostart),
        ] {
            if let Some(v) = map.get(key).and_then(Value::as_bool) {
                *field = v;
            }
        }
    }
}

/// A whole number, also written as a string ("15") as the Python app stored it.
fn as_count(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        ConfigStore { path }
    }

    #[cfg(test)]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn load(&self) -> Config {
        let mut config = Config::default();
        match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(data) => config.merge(&data),
                Err(e) => eprintln!("[config] {} is not valid JSON: {e}", self.path.display()),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("[config] cannot read {}: {e}", self.path.display()),
        }
        config
    }

    /// Merges `data` into the stored settings and writes them back.
    pub fn save(&self, data: &Value) -> io::Result<Config> {
        let mut config = self.load();
        config.merge(data);
        self.write(&config)?;
        Ok(config)
    }

    fn write(&self, config: &Config) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Write to a temporary file first so a crash never leaves half a file.
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(config)?)?;
        fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn invalid_and_unknown_values_are_dropped() {
        let mut config = Config::default();
        config.merge(&json!({
            "language": "XX",
            "theme": "blue",
            "time_limit": 0,
            "video_limit": -3,
            "close_browser": "yes",
            "standby": 1,
            "unknown": true
        }));
        assert_eq!(config, Config::default());
    }

    #[test]
    fn valid_values_are_taken() {
        let mut config = Config::default();
        config.merge(&json!({
            "language": "DE",
            "theme": "system",
            "time_limit": "20",
            "video_limit": 0,
            "close_browser": false,
            "standby": true,
            "autostart": false
        }));
        assert_eq!(
            config,
            Config {
                language: "DE".into(),
                theme: "system".into(),
                time_limit: 20,
                video_limit: 0,
                close_browser: false,
                standby: true,
                autostart: false,
            }
        );
    }

    #[test]
    fn store_round_trip_and_broken_file() {
        let dir = std::env::temp_dir().join(format!("adt-config-test-{}", std::process::id()));
        let store = ConfigStore::new(dir.join("config.json"));
        assert_eq!(store.load(), Config::default());

        let saved = store.save(&json!({ "video_limit": 7, "foo": 1 })).unwrap();
        assert_eq!(saved.video_limit, 7);
        assert_eq!(store.load(), saved);
        let on_disk: Value = serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
        assert!(on_disk.get("foo").is_none());

        fs::write(store.path(), b"{ broken").unwrap();
        assert_eq!(store.load(), Config::default());
        fs::remove_dir_all(dir).unwrap();
    }
}
