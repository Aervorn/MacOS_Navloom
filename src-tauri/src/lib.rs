//! Commandes Tauri : de simples relais vers `navloom-core`.

mod window_frame;

use tauri::Manager;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use navloom_core::browsers::KNOWN;
use navloom_core::favicons;
use navloom_core::echo::{Match, UrlOptions};
use navloom_core::echo_write::{Request as EchoRequest, Summary as EchoSummary};
use navloom_core::library::{self, Comparison, CountedBackup, Library, Sources, WriteStatus};
use navloom_core::links::{self, Progress, Report};
use navloom_core::icons::{self, Icon, Outcome};
use navloom_core::links::Reason;
use navloom_core::write::Removal;
use navloom_core::tabs::{self, BrowserTabs};
use navloom_core::transfer::{self, Plan, Request, Summary};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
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

#[tauri::command]
async fn browser_icons() -> Result<HashMap<&'static str, String>, String> {
    background(tabs::browser_icons).await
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

/// Lecture seule.
#[tauri::command]
async fn echo_compare(source_id: String, target_id: String, mode: Match, options: UrlOptions) -> Result<Comparison, String> {
    background(move || library::compare(&source_id, &target_id, mode, options)).await
}

/// Écrit dans la cible (sauvegardes d'abord), après comparaison confirmée par l'utilisateur.
#[tauri::command]
async fn echo_apply(source_id: String, target_id: String, request: EchoRequest) -> Result<EchoSummary, String> {
    background(move || library::apply_echo(&source_id, &target_id, &request)).await
}

#[tauri::command]
async fn write_status(profile_id: String) -> Result<WriteStatus, String> {
    background(move || library::write_status(&profile_id)).await
}

/// Supprime des favoris (sauvegarde d'abord) ; retourne le nom de la sauvegarde.
#[tauri::command]
async fn bookmarks_remove(profile_id: String, removals: Vec<Removal>) -> Result<String, String> {
    background(move || library::remove(&profile_id, &removals)).await
}

#[tauri::command]
async fn backups_list(profile_id: String) -> Result<Vec<CountedBackup>, String> {
    background(move || library::list_backups(&profile_id)).await
}

#[tauri::command]
async fn backup_restore(profile_id: String, backup_id: String) -> Result<(), String> {
    background(move || library::restore(&profile_id, &backup_id)).await
}

#[tauri::command]
async fn backup_reveal(profile_id: String, backup_id: String) -> Result<(), String> {
    background(move || {
        let path = library::backup_path(&profile_id, &backup_id)?;
        open(&["-R", &path.to_string_lossy()])
    })
    .await
}

/// Les icônes trouvées restent ici jusqu'à l'écriture : l'interface n'en reçoit que l'aperçu.
#[derive(Default)]
struct IconSearch {
    cancel: Arc<AtomicBool>,
    found: Mutex<(String, HashMap<String, Icon>)>,
}

#[derive(serde::Serialize)]
struct IconResult {
    url: String,
    /// « found », « none » ou « failed ».
    status: &'static str,
    preview: Option<String>,
    reason: Option<Reason>,
}

/// Cherche les icônes manquantes d'un profil. `None` : arrêté en route.
#[tauri::command]
async fn icons_search(
    state: State<'_, IconSearch>,
    profile_id: String,
    on_progress: Channel<Progress>,
) -> Result<Option<Vec<IconResult>>, String> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let id = profile_id.clone();
    let urls = background(move || library::missing_icon_urls(&id)).await?;
    let outcomes = icons::search_all(urls, &cancel, |progress| {
        let _ = on_progress.send(progress);
    })
    .await?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let mut found = HashMap::new();
    let results = outcomes
        .into_iter()
        .map(|(url, outcome)| {
            let (status, preview, reason) = match outcome {
                Outcome::Found(icon) => {
                    let preview = favicons::data_url(&icon.png32);
                    found.insert(url.clone(), icon);
                    ("found", Some(preview), None)
                }
                Outcome::None(reason) => ("none", None, Some(reason)),
                Outcome::Failed(reason, _) => ("failed", None, Some(reason)),
            };
            IconResult { url, status, preview, reason }
        })
        .collect();
    *state.found.lock().map_err(|e| e.to_string())? = (profile_id, found);
    Ok(Some(results))
}

#[tauri::command]
fn icons_cancel(state: State<'_, IconSearch>) {
    state.cancel.store(true, Ordering::Relaxed);
}

/// Écrit les icônes trouvées (sauvegarde d'abord) ; retourne le nombre de pages servies.
#[tauri::command]
async fn icons_write(state: State<'_, IconSearch>, profile_id: String) -> Result<usize, String> {
    let icons: Vec<(String, Icon)> = {
        let found = state.found.lock().map_err(|e| e.to_string())?;
        if found.0 != profile_id {
            return Err("changed".into());
        }
        found.1.iter().map(|(url, icon)| (url.clone(), icon.clone())).collect()
    };
    background(move || library::add_icons(&profile_id, &icons)).await
}

/// Demande d'arrêt de la vérification en cours.
#[derive(Default)]
struct LinkCancel(Arc<AtomicBool>);

/// Vérifie les liens d'un profil. Les adresses viennent du fichier, jamais de l'interface.
#[tauri::command]
async fn links_check(
    cancel: State<'_, LinkCancel>,
    profile_id: String,
    on_progress: Channel<Progress>,
) -> Result<Report, String> {
    let cancel = cancel.0.clone();
    cancel.store(false, Ordering::Relaxed);
    let urls = background(move || library::web_urls(&profile_id)).await?;
    links::check_all(urls, &cancel, |progress| {
        let _ = on_progress.send(progress);
    })
    .await
}

#[tauri::command]
fn links_cancel(cancel: State<'_, LinkCancel>) {
    cancel.0.store(true, Ordering::Relaxed);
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
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window_frame::remember(&window);
            }
            Ok(())
        })
        .manage(LinkCancel::default())
        .manage(IconSearch::default())
        .invoke_handler(tauri::generate_handler![
            ferry_read,
            ferry_targets,
            browser_icons,
            ferry_plan,
            ferry_transfer,
            page_icons,
            ferry_open,
            open_automation_settings,
            save_report,
            library_sources,
            library_read,
            open_disk_access_settings,
            relaunch,
            links_check,
            links_cancel,
            write_status,
            bookmarks_remove,
            backups_list,
            backup_restore,
            backup_reveal,
            icons_search,
            icons_cancel,
            icons_write,
            echo_compare,
            echo_apply
        ])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Navloom");
}
