//! Le navigateur synchronise-t-il les favoris ? Si oui, une suppression faite navigateur fermé
//! ne tient pas : la synchro remet les favoris au lancement suivant.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SyncStatus {
    Enabled,
    Disabled,
    /// Navloom ne sait pas lire cet état pour ce navigateur.
    Unknown,
}

pub fn detect(browser_id: &str, preferences: &[u8]) -> SyncStatus {
    let Ok(root) = serde_json::from_slice::<Value>(preferences) else { return SyncStatus::Unknown };
    let on = |value: &Value| value.as_bool() == Some(true);
    let enabled = if browser_id.starts_with("chrome") {
        // Chrome : seule la synchro complète, avec consentement, touche au fichier `Bookmarks`.
        on(&root["google"]["services"]["consented_to_sync"])
    } else {
        // Mêmes clés chez Vivaldi, Opera, Brave et Edge. Sans compte configuré, rien n'est
        // synchronisé, même si les cases par type de données sont cochées.
        let sync = &root["sync"];
        on(&sync["has_setup_completed"]) && (on(&sync["keep_everything_synced"]) || on(&sync["bookmarks"]))
    };
    if enabled { SyncStatus::Enabled } else { SyncStatus::Disabled }
}
