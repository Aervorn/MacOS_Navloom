//! Espaces de travail d'Opera (`ui.workspaces.config`) et de Vivaldi (`vivaldi.workspaces.list`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::{self, SessionTab, VIVALDI_KEY};

/// Données ajoutées par Opera aux onglets et fenêtres du fichier de session.
pub const OPERA_KEY: &str = "workspaces_state";
/// Espace des onglets Vivaldi sans `workspaceId` ; l'interface traduit son nom.
pub const VIVALDI_DEFAULT: &str = "vivaldi-default";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    /// AppleScript ne voit que les onglets d'un seul espace.
    Opera,
    /// AppleScript voit les onglets de tous les espaces.
    Vivaldi,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Workspace {
    pub id: String,
    /// Absent : l'interface écrit « Espace {position} ».
    pub name: Option<String>,
    pub emoji: Option<String>,
    pub position: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileWorkspaces {
    pub style: Style,
    pub list: Vec<Workspace>,
}

fn non_empty(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Identifiant numérique (« 1791027980791 » ou « 1.791027980791e+12 ») → texte entier.
pub fn key(value: Option<&Value>) -> Option<String> {
    let number = match value? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.parse().ok()?,
        _ => return None,
    };
    number.is_finite().then(|| (number.round() as i64).to_string())
}

fn opera(root: &Value) -> Vec<Workspace> {
    let config = &root["ui"]["workspaces"]["config"];
    let Some(names) = config["names"].as_object() else { return Vec::new() };
    // Ordre explicite, puis les espaces qu'il aurait oubliés.
    let mut ids: Vec<&str> = config["order"]
        .as_array()
        .map(|o| o.iter().filter_map(Value::as_str).filter(|id| names.contains_key(*id)).collect())
        .unwrap_or_default();
    let mut remaining: Vec<&str> = names.keys().map(String::as_str).filter(|id| !ids.contains(id)).collect();
    remaining.sort_by_key(|id| (id.parse::<i64>().unwrap_or(i64::MAX), id.to_string()));
    ids.extend(remaining);

    ids.into_iter()
        .map(|id| Workspace {
            id: id.to_string(),
            name: non_empty(names.get(id)),
            emoji: non_empty(config["emoji_icons"].get(id)),
            position: id.parse::<usize>().unwrap_or(0) + 1,
        })
        .collect()
}

fn vivaldi(root: &Value) -> Vec<Workspace> {
    let Some(list) = root["vivaldi"]["workspaces"]["list"].as_array() else { return Vec::new() };
    let spaces: Vec<Workspace> = list
        .iter()
        .enumerate()
        .filter_map(|(offset, item)| {
            Some(Workspace {
                id: key(item.get("id"))?,
                name: non_empty(item.get("name")).or_else(|| non_empty(item.get("title"))),
                emoji: non_empty(item.get("emoji")),
                position: offset + 1,
            })
        })
        .collect();
    if spaces.is_empty() {
        return spaces;
    }
    let default = Workspace { id: VIVALDI_DEFAULT.to_string(), name: None, emoji: None, position: 0 };
    std::iter::once(default).chain(spaces).collect()
}

/// Espaces trouvés dans `Preferences`, quel que soit le navigateur.
pub fn parse(preferences: &[u8]) -> Option<ProfileWorkspaces> {
    let root: Value = serde_json::from_slice(preferences).ok()?;
    let list = opera(&root);
    if !list.is_empty() {
        return Some(ProfileWorkspaces { style: Style::Opera, list });
    }
    let list = vivaldi(&root);
    (!list.is_empty()).then_some(ProfileWorkspaces { style: Style::Vivaldi, list })
}

pub fn load(profile: &Path) -> Option<ProfileWorkspaces> {
    parse(&fs::read(profile.join("Preferences")).ok()?)
}

/// Espace d'un onglet du fichier de session.
pub fn of_tab(tab: &SessionTab, style: Style) -> Option<String> {
    match style {
        Style::Opera => session::text(tab.extra.get(OPERA_KEY)),
        Style::Vivaldi => tab
            .extra
            .get(VIVALDI_KEY)
            .and_then(|data| serde_json::from_slice::<Value>(data).ok())
            .and_then(|json| key(json.get("workspaceId")))
            .or_else(|| Some(VIVALDI_DEFAULT.to_string())),
    }
}
