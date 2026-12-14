//! Les réglages que le moteur doit connaître : où ranger les sauvegardes et combien en garder.
//! Enregistrés dans `~/Library/Application Support/Navloom/settings.json`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Vide : le dossier par défaut.
    pub backup_directory: String,
    pub auto_prune: bool,
    pub keep_before_write: usize,
    pub keep_before_restore: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { backup_directory: String::new(), auto_prune: false, keep_before_write: 10, keep_before_restore: 5 }
    }
}

fn file() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("dossier personnel introuvable")?;
    Ok(PathBuf::from(home).join("Library/Application Support/Navloom/settings.json"))
}

/// Fichier absent ou illisible : les valeurs par défaut.
pub fn load() -> Settings {
    file().ok().and_then(|f| fs::read(f).ok()).and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let file = file()?;
    let failed = |e: std::io::Error| format!("io: {e}");
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let data = serde_json::to_vec_pretty(settings).map_err(|_| "format")?;
    crate::write::replace(&file, &data)
}
