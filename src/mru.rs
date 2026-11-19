//! Lightweight frecency (frequency + recency) store for ranking launcher items.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 500;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MruEntry {
    pub count: u32,
    pub last_used_secs: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MruStore {
    entries: HashMap<String, MruEntry>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl MruStore {
    #[must_use]
    pub fn load_default() -> Self {
        let Some(path) = default_mru_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    #[must_use]
    pub fn load_from(path: &Path) -> Self {
        let mut store = std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default();
        store.path = Some(path.to_path_buf());
        store
    }

    pub fn record(&mut self, id: &str) {
        self.record_at(id, now_secs());
    }

    pub fn record_at(&mut self, id: &str, ts: u64) {
        let entry = self.entries.entry(id.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used_secs = ts;

        if self.entries.len() > MAX_ENTRIES {
            self.prune();
        }
        self.save();
    }

    #[must_use]
    pub fn now_secs() -> u64 {
        now_secs()
    }

    #[must_use]
    pub fn boost_at(&self, id: &str, now: u64) -> i32 {
        let Some(entry) = self.entries.get(id) else {
            return 0;
        };
        let age = now.saturating_sub(entry.last_used_secs);
        let recency = if age < 3_600 {
            100
        } else if age < 86_400 {
            60
        } else if age < 604_800 {
            30
        } else {
            10
        };
        let freq = (entry.count.saturating_mul(8)).min(80) as i32;
        recency + freq
    }

    fn prune(&mut self) {
        let mut pairs: Vec<(String, u64)> = self
            .entries
            .iter()
            .map(|(k, v)| (k.clone(), v.last_used_secs))
            .collect();
        pairs.sort_by_key(|(_, ts)| *ts);
        let remove_count = self.entries.len().saturating_sub(MAX_ENTRIES);
        for (k, _) in pairs.into_iter().take(remove_count) {
            self.entries.remove(&k);
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&self) {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("mru.json");
            let tmp_path = path.with_file_name(format!("{file_name}.tmp.{}", std::process::id()));
            if std::fs::write(&tmp_path, json).is_ok()
                && std::fs::rename(&tmp_path, path).is_err()
            {
                let _ = std::fs::remove_file(&tmp_path);
            }
        }
    }
}

fn default_mru_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("herdr-omni-launcher/mru.json"));
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/herdr-omni-launcher/mru.json"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frecency_ranks_recent_and_frequent_higher() {
        let mut store = MruStore::default();
        let now = 1_700_000_000;
        store.record_at("old", now - 1_000_000);
        store.record_at("recent", now - 60);
        store.record_at("freq", now - 60);
        store.record_at("freq", now - 30);
        store.record_at("freq", now - 10);

        assert!(store.boost_at("recent", now) > store.boost_at("old", now));
        assert!(store.boost_at("freq", now) > store.boost_at("recent", now));
        assert_eq!(store.boost_at("missing", now), 0);
    }

    #[test]
    fn roundtrips_mru_store_to_disk() {
        let tmp = std::env::temp_dir().join("herdr-omni-mru-test.json");
        let _ = std::fs::remove_file(&tmp);
        let mut store = MruStore::load_from(&tmp);
        store.record_at("cmd:cheatsheet", 12345);
        let reloaded = MruStore::load_from(&tmp);
        assert!(reloaded.boost_at("cmd:cheatsheet", 12350) > 100);
        let _ = std::fs::remove_file(&tmp);
    }
}
