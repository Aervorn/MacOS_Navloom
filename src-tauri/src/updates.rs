//! Mises à jour : fichier `latest.json` de la dernière release GitHub, signature vérifiée avec la clé
//! publique de `tauri.conf.json`. Désactivées hors de l'app publiée (développement et app de test),
//! qui sinon se remplaceraient par la release.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::{Error, Update, UpdaterExt};

fn enabled(app: &AppHandle) -> bool {
    !cfg!(debug_assertions) && !app.config().identifier.ends_with(".test")
}

/// Erreur codée (réseau, signature), que l'interface traduit ; les autres gardent leur message.
fn code(e: Error) -> String {
    match e {
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => format!("updateNetwork: {e}"),
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => format!("updateSignature: {e}"),
        Error::Io(e) => format!("io: {e}"),
        e => e.to_string(),
    }
}

async fn available(app: &AppHandle) -> Result<Option<Update>, String> {
    app.updater().map_err(code)?.check().await.map_err(code)
}

#[tauri::command]
pub fn updates_enabled(app: AppHandle) -> bool {
    enabled(&app)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    /// Notes de version, en anglais et en français (sections `<!-- lang:xx -->`) : l'interface
    /// affiche celles de la langue choisie.
    notes: String,
}

/// La version proposée avec ses notes, ou rien si l'app est à jour.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    if !enabled(&app) {
        return Ok(None);
    }
    Ok(available(&app).await?.map(|u| UpdateInfo { version: u.version, notes: u.body.unwrap_or_default() }))
}

/// Télécharge, installe puis relance l'app.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    if !enabled(&app) {
        return Err("disabled".into());
    }
    let update = available(&app).await?.ok_or("no-update")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(code)?;
    app.restart()
}
