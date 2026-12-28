//! Favoris d'un profil, en lecture seule : le fichier `Bookmarks` (JSON) et, pour Chrome connecté
//! à un compte Google, `AccountBookmarks` (même format).

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Local,
    /// Favoris du compte : toujours en lecture seule, Chrome les remettrait depuis le serveur.
    Account,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub url: String,
    /// Dossiers traversés, ex. « Barre de favoris / Dev ».
    pub folder: String,
    /// Deux fichiers peuvent réutiliser le même identifiant : toujours le lire avec `source`.
    pub node_id: String,
    pub source: Source,
}

fn flatten(node: &Value, parents: &mut Vec<String>, source: Source, out: &mut Vec<Bookmark>) {
    let text = |key: &str| node[key].as_str().unwrap_or_default().to_string();
    if node["type"] == "url" {
        if let Some(url) = node["url"].as_str() {
            out.push(Bookmark {
                name: text("name"),
                url: url.to_string(),
                folder: parents.join(" / "),
                node_id: text("id"),
                source,
            });
        }
    }
    if let Some(children) = node["children"].as_array() {
        parents.push(text("name"));
        for child in children {
            flatten(child, parents, source, out);
        }
        parents.pop();
    }
}

pub fn parse(data: &[u8], source: Source) -> Result<Vec<Bookmark>, String> {
    let file: Value = serde_json::from_slice(data).map_err(|_| "format")?;
    let roots = &file["roots"];
    if !roots["bookmark_bar"].is_object() || !roots["other"].is_object() {
        return Err("format".into());
    }
    let mut out = Vec::new();
    for root in ["bookmark_bar", "other", "synced"] {
        flatten(&roots[root], &mut Vec::new(), source, &mut out);
    }
    Ok(out)
}

fn read(path: &Path, source: Source) -> Result<Vec<Bookmark>, String> {
    parse(&fs::read(path).map_err(|e| format!("io: {e}"))?, source)
}

/// Chrome affiche-t-il les favoris du compte ? Seul un `sync.bookmarks: false` explicite compte
/// comme « désactivé » ; la clé est cherchée à n'importe quel niveau de `Preferences`.
pub fn account_hidden(preferences: &[u8]) -> bool {
    fn collect(node: &Value, values: &mut Vec<bool>) {
        match node {
            Value::Object(map) => {
                for (key, value) in map {
                    match value.as_bool() {
                        Some(flag) if key == "sync.bookmarks" => values.push(flag),
                        _ => collect(value, values),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| collect(i, values)),
            _ => {}
        }
    }
    let mut values = Vec::new();
    if let Ok(root) = serde_json::from_slice(preferences) {
        collect(&root, &mut values);
    }
    !values.is_empty() && !values.contains(&true)
}

/// Les favoris du profil, et « des favoris du compte sont masqués ». Un fichier du compte
/// illisible est ignoré (format non documenté) tant que `Bookmarks` se lit.
pub fn read_profile(directory: &Path) -> Result<(Vec<Bookmark>, bool), String> {
    let local = directory.join("Bookmarks");
    let account = directory.join("AccountBookmarks");
    let mut out = Vec::new();
    let mut found = false;
    let mut hidden = false;
    if local.exists() {
        out = read(&local, Source::Local)?;
        found = true;
    }
    if account.exists() {
        if fs::read(directory.join("Preferences")).is_ok_and(|p| account_hidden(&p)) {
            hidden = true;
        } else if let Ok(more) = read(&account, Source::Account) {
            out.extend(more);
            found = true;
        }
    }
    if !found && !hidden {
        // Rien de lisible : remonte l'erreur de `Bookmarks`.
        read(&local, Source::Local)?;
    }
    Ok((out, hidden))
}
