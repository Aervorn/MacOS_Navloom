//! La liste des favoris d'un profil avec son diagnostic : icône manquante, doublons, origine.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::bookmarks::{self, Source};
use crate::browsers::{Browser, KNOWN};
use crate::sync::{self, SyncStatus};
use crate::transfer::is_transferable;
use crate::backups::{self, Backup, Category};
use crate::echo::{self, Match, MergePlan, MirrorPlan, UrlOptions};
use crate::echo_write;
use crate::icons::Icon;
use crate::write::{self, Removal};
use crate::{settings, favicons, profiles, tabs};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRef {
    /// « navigateur/dossier », ex. « vivaldi/Default ».
    pub id: String,
    pub browser_id: &'static str,
    pub browser_name: &'static str,
    pub profile_name: String,
}

#[derive(Debug, Serialize)]
pub struct Sources {
    pub profiles: Vec<ProfileRef>,
    /// Navigateurs installés dont macOS interdit le dossier (Accès complet au disque manquant).
    pub blocked: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub folder: String,
    pub node_id: String,
    pub source: Source,
    pub web: bool,
    /// Absent : page non web, ou base d'icônes illisible.
    pub has_icon: Option<bool>,
    /// Nombre de favoris qui pointent exactement sur cette URL (lui compris).
    pub copies: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub entries: Vec<Entry>,
    pub sync: SyncStatus,
    pub account_hidden: bool,
}

fn data_folder(browser: &Browser) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support").join(browser.support_folder))
}

/// Un dossier peut rester après la suppression du navigateur, ou être créé par une autre app :
/// seuls les navigateurs installés demandent l'accès. Liste des installés inconnue : on garde tout.
pub fn blocked_names(blocked: &[&Browser], installed: Result<Vec<&'static Browser>, String>) -> Vec<&'static str> {
    let installed = installed.ok();
    blocked
        .iter()
        .filter(|b| installed.as_ref().is_none_or(|list| list.iter().any(|i| i.id == b.id)))
        .map(|b| b.name)
        .collect()
}

/// Profils qui ont des favoris, et navigateurs bloqués par macOS.
pub fn sources() -> Sources {
    let mut result = Sources { profiles: Vec::new(), blocked: Vec::new() };
    let mut blocked: Vec<&Browser> = Vec::new();
    for browser in KNOWN {
        let Some(root) = data_folder(browser) else { continue };
        if fs::read_dir(&root).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied) {
            blocked.push(browser);
            continue;
        }
        for profile in profiles::all(browser) {
            let has = |file: &str| profile.directory.join(file).exists();
            if !has("Bookmarks") && !has("AccountBookmarks") {
                continue;
            }
            let Some(folder) = profile.directory.file_name().and_then(|f| f.to_str()) else { continue };
            result.profiles.push(ProfileRef {
                id: format!("{}/{folder}", browser.id),
                browser_id: browser.id,
                browser_name: browser.name,
                profile_name: profile.name,
            });
        }
    }
    if !blocked.is_empty() {
        result.blocked = blocked_names(&blocked, tabs::installed_browsers());
    }
    result
}

/// Diagnostic d'un dossier de profil.
pub fn read_directory(browser_id: &str, directory: &Path) -> Result<Library, String> {
    let (all, account_hidden) = bookmarks::read_profile(directory)?;
    let known: Option<HashSet<String>> = favicons::pages_with_icon(&directory.join("Favicons"));
    let mut copies: HashMap<&str, usize> = HashMap::new();
    for bookmark in &all {
        *copies.entry(&bookmark.url).or_default() += 1;
    }
    let entries = all
        .iter()
        .map(|b| {
            let web = is_transferable(&b.url);
            Entry {
                name: b.name.clone(),
                url: b.url.clone(),
                folder: b.folder.clone(),
                node_id: b.node_id.clone(),
                source: b.source,
                web,
                has_icon: known.as_ref().filter(|_| web).map(|pages| pages.contains(&b.url)),
                copies: copies[b.url.as_str()],
            }
        })
        .collect();
    let sync = fs::read(directory.join("Preferences"))
        .map_or(SyncStatus::Unknown, |p| sync::detect(browser_id, &p));
    Ok(Library { entries, sync, account_hidden })
}

/// Les adresses web d'un profil (pour la vérification des liens).
pub fn web_urls(id: &str) -> Result<Vec<String>, String> {
    Ok(read(id)?.entries.into_iter().filter(|e| e.web).map(|e| e.url).collect())
}

/// `id` vient de l'interface : seul un profil réellement trouvé est lu ou écrit.
fn locate(id: &str) -> Result<(&'static Browser, PathBuf), String> {
    let (browser_id, folder) = id.split_once('/').ok_or("unknownProfile")?;
    let browser = KNOWN.iter().find(|b| b.id == browser_id).ok_or("unknownProfile")?;
    let profile = profiles::all(browser)
        .into_iter()
        .find(|p| p.directory.file_name().is_some_and(|f| f == folder))
        .ok_or("unknownProfile")?;
    Ok((browser, profile.directory))
}

pub fn read(id: &str) -> Result<Library, String> {
    let (browser, directory) = locate(id)?;
    read_directory(browser.id, &directory)
}

/// Ce qui empêche d'écrire dans un profil.
#[derive(Debug, Serialize)]
pub struct WriteStatus {
    pub running: bool,
    pub sync: SyncStatus,
}

fn status(browser: &Browser, directory: &Path) -> Result<WriteStatus, String> {
    let running = tabs::running_browsers()?.iter().any(|b| b.id == browser.id);
    let sync = fs::read(directory.join("Preferences"))
        .map_or(SyncStatus::Unknown, |p| sync::detect(browser.id, &p));
    Ok(WriteStatus { running, sync })
}

pub fn write_status(id: &str) -> Result<WriteStatus, String> {
    let (browser, directory) = locate(id)?;
    status(browser, &directory)
}

/// Navigateur fermé obligatoire ; synchro inactive pour tout ce qui touche aux favoris.
pub fn check_writable(status: &WriteStatus, bookmarks: bool) -> Result<(), String> {
    if status.running {
        Err("running".into())
    } else if bookmarks && status.sync == SyncStatus::Enabled {
        Err("sync".into())
    } else {
        Ok(())
    }
}

/// Supprime des favoris ; retourne le nom de la sauvegarde.
pub fn remove(id: &str, removals: &[Removal]) -> Result<String, String> {
    let (browser, directory) = locate(id)?;
    check_writable(&status(browser, &directory)?, true)?;
    let backup = write::remove(&directory, id, removals, &backups::directory()?)?;
    auto_prune(id);
    Ok(backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Les pages web du profil qui n'ont pas d'icône.
pub fn missing_icon_urls(id: &str) -> Result<Vec<String>, String> {
    let library = read(id)?;
    Ok(library.entries.into_iter().filter(|e| e.has_icon == Some(false)).map(|e| e.url).collect())
}

pub fn add_icons(id: &str, icons: &[(String, Icon)]) -> Result<usize, String> {
    let (browser, directory) = locate(id)?;
    check_writable(&status(browser, &directory)?, false)?;
    let added = write::add_icons(&directory, id, icons, &backups::directory()?)?;
    auto_prune(id);
    Ok(added)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub source_count: usize,
    /// Favoris non web de la source, jamais copiés.
    pub ignored: usize,
    pub merge: MergePlan,
    pub mirror: MirrorPlan,
    pub target_sync: SyncStatus,
}

/// Compare deux profils sans rien modifier : les navigateurs peuvent rester ouverts.
pub fn compare(source_id: &str, target_id: &str, mode: Match, options: UrlOptions) -> Result<Comparison, String> {
    if source_id == target_id {
        return Err("sameProfile".into());
    }
    // Seul le fichier local compte : les favoris du compte Google ne sont pas gérés.
    let snapshot = |directory: &Path| {
        let data = fs::read(directory.join("Bookmarks")).map_err(|e| match e.kind() {
            ErrorKind::NotFound => "noLocal".to_string(),
            _ => format!("io: {e}"),
        })?;
        echo::parse(&data)
    };
    let source = snapshot(&locate(source_id)?.1)?;
    let (browser, directory) = locate(target_id)?;
    let target = snapshot(&directory)?;
    Ok(Comparison {
        source_count: source.bookmarks.len(),
        ignored: source.ignored,
        merge: echo::merge_plan(&source, &target, mode, options),
        mirror: echo::mirror_plan(&source, &target),
        target_sync: fs::read(directory.join("Preferences"))
            .map_or(SyncStatus::Unknown, |p| sync::detect(browser.id, &p)),
    })
}

/// Copie les favoris vers la cible, qui doit être fermée et sans synchro. La source est seulement lue.
pub fn apply_echo(source_id: &str, target_id: &str, request: &echo_write::Request) -> Result<echo_write::Summary, String> {
    if source_id == target_id {
        return Err("sameProfile".into());
    }
    let source = locate(source_id)?.1;
    let (browser, target) = locate(target_id)?;
    check_writable(&status(browser, &target)?, true)?;
    let summary = echo_write::apply(&source, &target, target_id, request, &backups::directory()?)?;
    auto_prune(target_id);
    Ok(summary)
}

pub fn restore(id: &str, backup_id: &str) -> Result<(), String> {
    let (browser, directory) = locate(id)?;
    let category = backups::parse_name(backup_id).ok_or("missingBackup")?.category;
    check_writable(&status(browser, &directory)?, category == Category::Bookmarks)?;
    write::restore(&directory, id, backup_id, &backups::directory()?)?;
    auto_prune(id);
    Ok(())
}

/// Les anciennes sauvegardes du profil partent à la corbeille, si le réglage le demande.
fn auto_prune(id: &str) {
    let settings = settings::load();
    if let (true, Ok(directory)) = (settings.auto_prune, backups::directory()) {
        backups::prune(&directory, Some(id), settings.keep_before_write, settings.keep_before_restore, backups::trash);
    }
}

/// « Nettoyer maintenant » : tous les profils.
pub fn clean_backups() -> Result<usize, String> {
    let settings = settings::load();
    let directory = backups::directory()?;
    Ok(backups::prune(&directory, None, settings.keep_before_write, settings.keep_before_restore, backups::trash))
}

pub fn delete_backup(id: &str, backup_id: &str) -> Result<(), String> {
    let path = backup_path(id, backup_id)?;
    backups::trash(&path).then_some(()).ok_or_else(|| "trash".into())
}

#[derive(Debug, Serialize)]
pub struct CountedBackup {
    #[serde(flatten)]
    pub backup: Backup,
    /// Favoris ou pages avec icône ; absent : fichier illisible.
    pub count: Option<usize>,
}

pub fn list_backups(id: &str) -> Result<Vec<CountedBackup>, String> {
    locate(id)?;
    let directory = backups::directory()?;
    Ok(backups::list(&directory, id)
        .into_iter()
        .map(|backup| {
            let path = directory.join(&backup.id);
            let count = match backup.category {
                Category::Bookmarks => {
                    fs::read(path).ok().and_then(|d| bookmarks::parse(&d, Source::Local).ok()).map(|l| l.len())
                }
                Category::Favicons => favicons::count(&path),
            };
            CountedBackup { backup, count }
        })
        .collect())
}

/// Le chemin d'une sauvegarde listée, pour la montrer dans le Finder.
pub fn backup_path(id: &str, backup_id: &str) -> Result<PathBuf, String> {
    let directory = backups::directory()?;
    let found = backups::list(&directory, id).into_iter().find(|b| b.id == backup_id);
    Ok(directory.join(found.ok_or("missingBackup")?.id))
}
