//! Commandes Tauri : de simples relais vers `navloom-core`.

use std::collections::HashMap;

use navloom_core::browsers::KNOWN;
use navloom_core::favicons;
use navloom_core::library::{self, Library, Sources};
use navloom_core::tabs::{self, BrowserTabs};
use navloom_core::transfer::{self, Plan, Request, Summary};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct Target {
    id: &'static str,
    name: &'static str,
}

/// Exécute un travail bloquant (fichiers, `osascript`) hors du fil de l'interface.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ferry_read() -> Result<Vec<BrowserTabs>, String> {
    background(tabs::read_all).await
}

#[tauri::command]
async fn ferry_targets() -> Result<Vec<Target>, String> {
    background(|| Ok(tabs::installed_browsers()?.into_iter().map(|b| Target { id: b.id, name: b.name }).collect())).await
}

/// Aperçu : ne touche à aucun navigateur.
#[tauri::command]
fn ferry_plan(request: Request) -> Plan {
    transfer::plan(&request)
}

#[tauri::command]
async fn ferry_transfer(request: Request, on_progress: Channel<usize>) -> Result<Summary, String> {
    background(move || {
        transfer::run(&request, |done| {
            // Une progression perdue n'empêche pas le transfert.
            let _ = on_progress.send(done);
        })
    })
    .await
}

#[tauri::command]
async fn page_icons(browser_id: String, urls: Vec<String>) -> Result<HashMap<String, String>, String> {
    background(move || Ok(favicons::load(&browser_id, &urls))).await
}

/// Ouvre une page web dans le navigateur d'où vient l'onglet (pas forcément celui par défaut).
#[tauri::command]
async fn ferry_open(browser_id: String, url: String) -> Result<(), String> {
    background(move || {
        let browser = KNOWN.iter().find(|b| b.id == browser_id).ok_or("navigateur inconnu")?;
        if !transfer::is_transferable(&url) {
            return Err("adresse non prise en charge".into());
        }
        open(&["-b", browser.bundle_id, &url])
    })
    .await
}

/// Réglages Système › Confidentialité et sécurité › Automatisation.
#[tauri::command]
async fn open_automation_settings() -> Result<(), String> {
    background(|| open(&["x-apple.systempreferences:com.apple.preference.security?Privacy_Automation"])).await
}

fn open(args: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open").args(args).status().map_err(|e| e.to_string())?;
    status.success().then_some(()).ok_or_else(|| "open".to_string())
}

#[tauri::command]
async fn library_sources() -> Result<Sources, String> {
    background(|| Ok(library::sources())).await
}

/// Lecture seule : aucun fichier du navigateur n'est modifié.
#[tauri::command]
async fn library_read(profile_id: String) -> Result<Library, String> {
    background(move || library::read(&profile_id)).await
}

/// Réglages Système › Confidentialité et sécurité › Accès complet au disque.
#[tauri::command]
async fn open_disk_access_settings() -> Result<(), String> {
    background(|| open(&["x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"])).await
}

/// L'autorisation n'est prise en compte qu'au démarrage.
#[tauri::command]
fn relaunch(app: AppHandle) {
    app.restart();
}

/// Demande où enregistrer, puis écrit le texte. Annuler ne fait rien.
#[tauri::command]
async fn save_report(app: AppHandle, name: String, text: String) -> Result<(), String> {
    background(move || {
        let Some(file) = app.dialog().file().add_filter("Text", &["txt"]).set_file_name(name).blocking_save_file()
        else {
            return Ok(());
        };
        std::fs::write(file.into_path().map_err(|e| e.to_string())?, text).map_err(|e| e.to_string())
    })
    .await
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            ferry_read,
            ferry_targets,
            ferry_plan,
            ferry_transfer,
            page_icons,
            ferry_open,
            open_automation_settings,
            save_report,
            library_sources,
            library_read,
            open_disk_access_settings,
            relaunch
        ])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Navloom");
}
