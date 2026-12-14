//! Profils d'un navigateur (`Default`, `Profile N`) et leur libellé, lu dans `Local State`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::browsers::Browser;

pub struct Profile {
    pub name: String,
    pub directory: PathBuf,
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn clean(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// « Nom (compte) », « Nom » seul, ou le nom du dossier en dernier recours.
pub fn label(folder: &str, name: Option<String>, account: Option<String>) -> String {
    let name = name.unwrap_or_else(|| folder.to_string());
    match account {
        Some(account) if account != name => format!("{name} ({account})"),
        _ => name,
    }
}

/// Tous les profils d'un navigateur, avec ou sans favoris. Deux libellés identiques sont
/// distingués par le nom du dossier.
pub fn all(browser: &Browser) -> Vec<Profile> {
    let Some(home) = std::env::var_os("HOME") else { return Vec::new() };
    let root = PathBuf::from(home).join("Library/Application Support").join(browser.support_folder);
    let Ok(entries) = fs::read_dir(&root) else { return Vec::new() };
    let mut folders: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n == "Default" || n.starts_with("Profile "))
        .collect();
    folders.sort();

    let state = json(&root.join("Local State"));
    let labels: Vec<String> = folders
        .iter()
        .map(|folder| {
            let info = state.as_ref().and_then(|s| s["profile"]["info_cache"].get(folder));
            let mut account = clean(info.and_then(|i| i.get("user_name")));
            // Vivaldi range le nom de son compte dans `Preferences`.
            if account.is_none() && browser.id.starts_with("vivaldi") {
                account = json(&root.join(folder).join("Preferences"))
                    .and_then(|p| clean(p["vivaldi"]["vivaldi_account"].get("username")));
            }
            label(folder, clean(info.and_then(|i| i.get("name"))), account)
        })
        .collect();

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for l in &labels {
        *counts.entry(l).or_default() += 1;
    }
    folders
        .iter()
        .zip(&labels)
        .map(|(folder, l)| Profile {
            name: if counts[l.as_str()] > 1 { format!("{l} · {folder}") } else { l.clone() },
            directory: root.join(folder),
        })
        .collect()
}
