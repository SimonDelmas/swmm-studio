//! Application settings shared by the CLI and the desktop app
//! (`%APPDATA%\SwmmStudio\settings.json`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::EngineError;

/// A SWMM executable registered by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineConfig {
    pub name: String,
    pub path: PathBuf,
    /// Version detected when the engine was added (informative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A coordinate system the user gave to a model, and how many times.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrsUsage {
    /// `EPSG:2154` or a PROJ string.
    pub id: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub engines: Vec<EngineConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_engine: Option<String>,
    /// Models opened or saved last, newest first (at most [`MAX_RECENT`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_files: Vec<PathBuf>,
    /// Coordinate systems given to models, the last used first, with how many times each
    /// was (at most [`MAX_CRS_USAGE`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crs_usage: Vec<CrsUsage>,
    /// Keys written by other parts of the application, preserved as-is.
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_json::Value>,
}

impl Settings {
    /// `%APPDATA%\SwmmStudio\settings.json` (or the platform equivalent).
    /// `SWMM_STUDIO_SETTINGS` overrides it (tests, portable installs).
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os("SWMM_STUDIO_SETTINGS") {
            return PathBuf::from(p);
        }
        dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("SwmmStudio").join("settings.json")
    }

    /// Loads settings; a missing file gives defaults.
    pub fn load(path: &Path) -> Result<Settings, EngineError> {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| EngineError::Settings(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(EngineError::io(path, e)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), EngineError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| EngineError::io(dir, e))?;
        }
        let json = serde_json::to_string_pretty(self).expect("settings serialize");
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| EngineError::io(&tmp, e))?;
        std::fs::rename(&tmp, path).map_err(|e| EngineError::io(path, e))
    }

    pub fn engine(&self, name: &str) -> Option<&EngineConfig> {
        self.engines.iter().find(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// The settings of this user, or empty ones with the error when the file cannot be read.
    pub fn load_or_default() -> (Settings, Option<EngineError>) {
        match Settings::load(&Settings::default_path()) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(e)),
        }
    }

    /// Engine that runs a model: the one its project names, else the default one.
    pub fn engine_for(&self, project: Option<&str>) -> Option<&EngineConfig> {
        project.and_then(|n| self.engine(n)).or_else(|| self.default_engine())
    }

    /// The default engine, or the only one when there is a single engine (also when the
    /// default named in the file is no longer registered).
    pub fn default_engine(&self) -> Option<&EngineConfig> {
        let named = self.default_engine.as_deref().and_then(|n| self.engine(n));
        named.or_else(|| self.engines.first().filter(|_| self.engines.len() == 1))
    }

    /// Adds or replaces an engine by name. The first engine added becomes the default.
    pub fn add_engine(&mut self, engine: EngineConfig) {
        match self.engines.iter_mut().find(|e| e.name.eq_ignore_ascii_case(&engine.name)) {
            Some(e) => *e = engine,
            None => self.engines.push(engine),
        }
        if self.default_engine.is_none() {
            self.default_engine = self.engines.first().map(|e| e.name.clone());
        }
    }

    pub fn remove_engine(&mut self, name: &str) -> bool {
        let before = self.engines.len();
        self.engines.retain(|e| !e.name.eq_ignore_ascii_case(name));
        if self.default_engine.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(name)) {
            self.default_engine = self.engines.first().map(|e| e.name.clone());
        }
        before != self.engines.len()
    }

    pub fn set_default(&mut self, name: &str) -> Result<(), EngineError> {
        let e = self.engine(name).ok_or_else(|| EngineError::UnknownEngine(name.to_string()))?;
        self.default_engine = Some(e.name.clone());
        Ok(())
    }

    /// Puts a model at the top of the recent files (once, the oldest dropped past [`MAX_RECENT`]).
    pub fn add_recent(&mut self, path: &Path) {
        self.remove_recent(path);
        self.recent_files.insert(0, path.to_path_buf());
        self.recent_files.truncate(MAX_RECENT);
    }

    /// Removes a model from the recent files.
    pub fn remove_recent(&mut self, path: &Path) -> bool {
        let before = self.recent_files.len();
        self.recent_files.retain(|p| !same_file(p, path));
        before != self.recent_files.len()
    }

    /// Counts one more use of a coordinate system; it becomes the last used. The least
    /// used are dropped past [`MAX_CRS_USAGE`].
    pub fn use_crs(&mut self, id: &str) {
        let count = match self.crs_usage.iter().position(|u| u.id == id) {
            Some(i) => self.crs_usage.remove(i).count.saturating_add(1),
            None => 1,
        };
        self.crs_usage.insert(0, CrsUsage { id: id.to_string(), count });
        // The least used goes, the oldest among them; never the one just used.
        while self.crs_usage.len() > MAX_CRS_USAGE {
            let least = (1..self.crs_usage.len()).rev().min_by_key(|&i| self.crs_usage[i].count).unwrap_or(1);
            self.crs_usage.remove(least);
        }
    }

    /// The `n` coordinate systems used most often, the last used first among equals.
    pub fn frequent_crs(&self, n: usize) -> Vec<&str> {
        let mut usage: Vec<&CrsUsage> = self.crs_usage.iter().collect();
        usage.sort_by_key(|u| std::cmp::Reverse(u.count));
        usage.into_iter().take(n).map(|u| u.id.as_str()).collect()
    }
}

/// Number of coordinate systems whose uses are counted.
pub const MAX_CRS_USAGE: usize = 30;

/// Number of models kept in the recent files.
pub const MAX_RECENT: usize = 10;

/// Two paths name the same file (ignoring case on Windows).
pub fn same_file(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(name: &str) -> EngineConfig {
        EngineConfig { name: name.into(), path: format!("C:\\{name}.exe").into(), version: None }
    }

    #[test]
    fn registry() {
        let mut s = Settings::default();
        assert!(s.default_engine().is_none());
        s.add_engine(engine("epa"));
        s.add_engine(engine("tss"));
        assert_eq!(s.default_engine().unwrap().name, "epa");
        s.set_default("TSS").unwrap();
        assert_eq!(s.default_engine().unwrap().name, "tss");
        assert!(s.set_default("nope").is_err());
        assert!(s.remove_engine("tss"));
        assert_eq!(s.default_engine().unwrap().name, "epa");
    }

    #[test]
    fn save_load_keeps_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub").join("settings.json");
        assert_eq!(Settings::load(&p).unwrap(), Settings::default());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, r#"{"engines":[{"name":"a","path":"a.exe"}],"language":"fr"}"#).unwrap();
        let mut s = Settings::load(&p).unwrap();
        assert_eq!(s.other["language"], "fr");
        s.add_engine(engine("b"));
        s.save(&p).unwrap();
        let again = Settings::load(&p).unwrap();
        assert_eq!(again, s);
    }

    #[test]
    fn recent_files() {
        let mut s = Settings::default();
        for i in 0..12 {
            s.add_recent(Path::new(&format!("m{i}.inp")));
        }
        assert_eq!(s.recent_files.len(), MAX_RECENT);
        assert_eq!(s.recent_files[0], Path::new("m11.inp"));
        s.add_recent(Path::new("m5.inp"));
        assert_eq!(s.recent_files[0], Path::new("m5.inp"));
        assert_eq!(s.recent_files.len(), MAX_RECENT);
        assert!(s.remove_recent(Path::new("m5.inp")));
        assert!(!s.recent_files.iter().any(|p| p == Path::new("m5.inp")));
        // Saved only when there are some, read back as written.
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!json.contains("recent_files"));
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn crs_usage() {
        let mut s = Settings::default();
        assert!(s.frequent_crs(5).is_empty());
        for id in ["EPSG:2154", "EPSG:3944", "EPSG:2154", "EPSG:4326", "EPSG:3944", "EPSG:2154"] {
            s.use_crs(id);
        }
        assert_eq!(s.frequent_crs(5), ["EPSG:2154", "EPSG:3944", "EPSG:4326"]);
        assert_eq!(s.frequent_crs(1), ["EPSG:2154"]);
        // Among equals, the last used first.
        s.use_crs("EPSG:4326");
        s.use_crs("EPSG:4326");
        assert_eq!(s.frequent_crs(5), ["EPSG:4326", "EPSG:2154", "EPSG:3944"]);
        // Past the limit, the least used go, the oldest first.
        for i in 0..MAX_CRS_USAGE {
            s.use_crs(&format!("EPSG:{}", 32600 + i));
        }
        assert_eq!(s.crs_usage.len(), MAX_CRS_USAGE);
        assert!(s.crs_usage.iter().any(|u| u.id == "EPSG:2154"));
        assert!(!s.crs_usage.iter().any(|u| u.id == "EPSG:32600"));
        assert_eq!(s.crs_usage[0].id, format!("EPSG:{}", 32600 + MAX_CRS_USAGE - 1));
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert!(!serde_json::to_string(&Settings::default()).unwrap().contains("crs_usage"));
    }
}
