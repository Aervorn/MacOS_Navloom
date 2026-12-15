//! Commandes Tauri : de simples relais vers `navloom-core`.

mod fonts;
mod menu;
mod updates;
mod window_frame;

use tauri::Manager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use navloom_core::browsers::KNOWN;
use navloom_core::favicons;
use navloom_core::backups;
use navloom_core::settings::{self, Settings};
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

/// Familles de polices installées sur le Mac, pour le réglage de la police de l'interface
#[tauri::command]
async fn font_families(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let dirs = fonts::font_dirs(&home);
    // Quelques centaines de fichiers : hors du fil principal
    tauri::async_runtime::spawn_blocking(move || fonts::families(&dirs)).await.map_err(|e| e.to_string())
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

/// Noms des navigateurs pris en charge, tirés de la liste des navigateurs connus.
#[tauri::command]
fn supported_browsers() -> Vec<&'static str> {
    KNOWN.iter().map(|b| b.name).collect()
}

/// Ouvre la page du code source dans le navigateur par défaut (une seule adresse, fixée ici).
#[tauri::command]
async fn open_repository() -> Result<(), String> {
    background(|| open(&["https://github.com/Aervorn/MacOS_Navloom"])).await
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsState {
    settings: Settings,
    /// Le dossier réellement utilisé, « ~ » à la place du dossier personnel.
    folder: String,
}

fn settings_state() -> Result<SettingsState, String> {
    let folder = backups::directory()?.to_string_lossy().into_owned();
    let folder = match std::env::var("HOME") {
        Ok(home) if folder.starts_with(&home) => format!("~{}", &folder[home.len()..]),
        _ => folder,
    };
    Ok(SettingsState { settings: settings::load(), folder })
}

#[tauri::command]
async fn settings_get() -> Result<SettingsState, String> {
    background(settings_state).await
}

/// La purge ; le dossier ne change que par `backup_folder_change`.
#[tauri::command]
async fn settings_set_pruning(auto_prune: bool, keep_before_write: usize, keep_before_restore: usize) -> Result<SettingsState, String> {
    background(move || {
        settings::save(&Settings {
            auto_prune,
            keep_before_write: keep_before_write.clamp(1, 100),
            keep_before_restore: keep_before_restore.clamp(1, 100),
            ..settings::load()
        })?;
        settings_state()
    })
    .await
}

/// L'ancien dossier, tant que l'utilisateur n'a pas dit s'il faut déplacer ses sauvegardes.
#[derive(Default)]
struct PreviousFolder(Mutex<Option<PathBuf>>);

/// Choisit un dossier (ou revient à celui par défaut). Retourne le nombre de sauvegardes restées dans l'ancien.
#[tauri::command]
async fn backup_folder_change(app: AppHandle, previous: State<'_, PreviousFolder>, use_default: bool) -> Result<usize, String> {
    let (old, count) = background(move || {
        let old = backups::directory()?;
        let chosen = if use_default {
            String::new()
        } else {
            match app.dialog().file().set_directory(&old).blocking_pick_folder() {
                Some(folder) => folder.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned(),
                None => return Ok((old, 0)),
            }
        };
        settings::save(&Settings { backup_directory: chosen, ..settings::load() })?;
        let count = if backups::directory()? == old { 0 } else { backups::list_all(&old).len() };
        Ok((old, count))
    })
    .await?;
    *previous.0.lock().map_err(|e| e.to_string())? = (count > 0).then_some(old);
    Ok(count)
}

#[tauri::command]
async fn backup_folder_move(previous: State<'_, PreviousFolder>) -> Result<usize, String> {
    let old = previous.0.lock().map_err(|e| e.to_string())?.take().ok_or("missingBackup")?;
    background(move || backups::move_all(&old, &backups::directory()?)).await
}

#[tauri::command]
async fn backup_folder_open() -> Result<(), String> {
    background(|| {
        let folder = backups::directory()?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        open(&[&folder.to_string_lossy()])
    })
    .await
}

#[tauri::command]
async fn backups_clean() -> Result<usize, String> {
    background(library::clean_backups).await
}

#[tauri::command]
async fn backup_delete(profile_id: String, backup_id: String) -> Result<(), String> {
    background(move || library::delete_backup(&profile_id, &backup_id)).await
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
        .on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // En français en attendant la langue de l'interface (`set_menu_language`)
            menu::install(app.handle(), "fr");
            if let Some(window) = app.get_webview_window("main") {
                window_frame::remember(&window);
            }
            Ok(())
        })
        .manage(LinkCancel::default())
        .manage(PreviousFolder::default())
        .manage(IconSearch::default())
        .invoke_handler(tauri::generate_handler![
            ferry_read,
            ferry_targets,
            browser_icons,
            ferry_plan,
            ferry_transfer,
            page_icons,
            font_families,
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
            echo_apply,
            settings_get,
            settings_set_pruning,
            backup_folder_change,
            backup_folder_move,
            backup_folder_open,
            backups_clean,
            backup_delete,
            supported_browsers,
            open_repository,
            menu::set_menu_language,
            updates::updates_enabled,
            updates::update_check,
            updates::update_install
        ])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Navloom");
}
