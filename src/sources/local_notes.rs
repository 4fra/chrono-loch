use std::fs;
use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalNote {
    pub file_name: String,
    pub path: String,
    pub modified_epoch: u64,
}

pub fn scan_recent_notes(dir: &str, limit: usize) -> Vec<LocalNote> {
    let path = Path::new(dir);
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    let mut notes = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "pdf" | "xopp" | "md") {
            continue;
        }
        let modified_epoch = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        notes.push(LocalNote {
            file_name: name,
            path: p.to_string_lossy().to_string(),
            modified_epoch,
        });
    }

    notes.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch));
    notes.truncate(limit);
    notes
}
