//! Sauvegardes : mêmes dossier et noms de fichiers que la version Swift.
//!
//! `<profil>-Bookmarks-<date locale>[-<outil>][-avant-restauration].json`
//! `<profil>-Favicons-<date locale>[-<outil>][-avant-restauration].sqlite`

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, SecondsFormat};
use serde::Serialize;

const RESTORE_SUFFIX: &str = "-avant-restauration";
/// « cleanup » : un panier qui mélange doublons et liens morts.
const TOOLS: [&str; 5] = ["faviconsync", "twins", "ghosts", "echo", "cleanup"];

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Bookmarks,
    Favicons,
}

impl Category {
    /// Le fichier du profil que la sauvegarde remplace.
    pub fn file(self) -> &'static str {
        match self {
            Category::Bookmarks => "Bookmarks",
            Category::Favicons => "Favicons",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Category::Bookmarks => "json",
            Category::Favicons => "sqlite",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    /// Nom du fichier.
    pub id: String,
    pub label: String,
    pub category: Category,
    pub tool: Option<&'static str>,
    pub before_restore: bool,
    /// Millisecondes depuis 1970.
    pub date: i64,
    pub size: u64,
}

/// Celui choisi dans les Réglages, sinon le dossier par défaut.
pub fn directory() -> Result<PathBuf, String> {
    let chosen = crate::settings::load().backup_directory;
    if chosen.is_empty() {
        default_directory()
    } else {
        Ok(PathBuf::from(chosen))
    }
}

pub fn default_directory() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("dossier personnel introuvable")?;
    Ok(PathBuf::from(home).join("Library/Application Support/Navloom/Backups"))
}

pub fn safe_label(profile_id: &str) -> String {
    profile_id.replace('/', "-")
}

/// « 2026-10-03T18-39-53+02-00 » : heure locale avec son décalage, sans « : ».
pub fn stamp(date: DateTime<Local>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Secs, false).replace(':', "-")
}

/// « …T18-39-53+02-00 » ou l'ancien « …T12-15-00Z ».
fn parse_stamp(stamp: &str) -> Option<i64> {
    let (day, time) = stamp.split_once('T')?;
    let clock = time.get(..8)?.replace('-', ":");
    let zone = time.get(8..)?;
    let zone = match zone.get(..1)? {
        "Z" => "Z".to_string(),
        sign @ ("+" | "-") => format!("{sign}{}", zone.get(1..)?.replace('-', ":")),
        _ => return None,
    };
    DateTime::parse_from_rfc3339(&format!("{day}T{clock}{zone}")).ok().map(|d| d.timestamp_millis())
}

/// Décode un nom de fichier ; `None` : ce n'est pas une sauvegarde.
pub fn parse_name(name: &str) -> Option<Backup> {
    let (base, category) = if let Some(base) = name.strip_suffix(".json") {
        (base, Category::Bookmarks)
    } else {
        (name.strip_suffix(".sqlite")?, Category::Favicons)
    };
    let (base, before_restore) = match base.strip_suffix(RESTORE_SUFFIX) {
        Some(base) => (base, true),
        None => (base, false),
    };
    let tool = TOOLS.iter().find(|t| base.ends_with(&format!("-{t}"))).copied();
    let base = tool.map_or(base, |t| &base[..base.len() - t.len() - 1]);
    let (label, stamp) = base.rsplit_once(&format!("-{}-", category.file()))?;
    if label.is_empty() {
        return None;
    }
    Some(Backup {
        id: name.to_string(),
        label: label.to_string(),
        category,
        // Avant Echo, seul FaviconSync écrivait dans la base d'icônes.
        tool: tool.or((category == Category::Favicons).then_some("faviconsync")),
        before_restore,
        date: parse_stamp(stamp)?,
        size: 0,
    })
}

/// Les sauvegardes d'un profil, les plus récentes d'abord.
pub fn list(directory: &Path, profile_id: &str) -> Vec<Backup> {
    let label = safe_label(profile_id);
    let mut found: Vec<Backup> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let mut backup = parse_name(entry.file_name().to_str()?)?;
            backup.size = entry.metadata().ok()?.len();
            Some(backup)
        })
        .filter(|b| b.label == label)
        .collect();
    found.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
    found
}

/// Copie `source` dans les sauvegardes. N'écrase jamais une sauvegarde existante.
pub fn create(
    source: &Path,
    directory: &Path,
    profile_id: &str,
    category: Category,
    tool: Option<&str>,
    before_restore: bool,
) -> Result<PathBuf, String> {
    let failed = |e: io::Error| format!("sauvegarde impossible : {e}");
    fs::create_dir_all(directory).map_err(failed)?;
    let suffix = format!(
        "{}{}",
        tool.map(|t| format!("-{t}")).unwrap_or_default(),
        if before_restore { RESTORE_SUFFIX } else { "" }
    );
    let now = Local::now();
    // Deux écritures dans la même seconde : on avance d'une seconde plutôt que d'écraser.
    for offset in 0..60 {
        let date = now + chrono::Duration::seconds(offset);
        let path = directory.join(format!(
            "{}-{}-{}{suffix}.{}",
            safe_label(profile_id),
            category.file(),
            stamp(date),
            category.extension()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let copied = fs::File::open(source).and_then(|mut from| io::copy(&mut from, &mut file));
                if let Err(e) = copied.and_then(|_| file.sync_all()) {
                    let _ = fs::remove_file(&path);
                    return Err(failed(e));
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(failed(e)),
        }
    }
    Err("sauvegarde impossible : nom déjà pris".into())
}

/// Toutes les sauvegardes d'un dossier, tous profils confondus, les plus récentes d'abord.
pub fn list_all(directory: &Path) -> Vec<Backup> {
    let mut found: Vec<Backup> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| parse_name(entry.file_name().to_str()?))
        .collect();
    found.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
    found
}

/// Ne garde que les plus récentes, comptées séparément par profil, fichier, outil et moment
/// (« avant écriture », « avant restauration ») : Echo ne fait pas disparaître celles de Twins.
/// Au moins une reste dans chaque lot. `profile_id` limite à un profil. Retourne le nombre retiré.
pub fn prune(
    directory: &Path,
    profile_id: Option<&str>,
    keep_before_write: usize,
    keep_before_restore: usize,
    remove: impl Fn(&Path) -> bool,
) -> usize {
    let label = profile_id.map(safe_label);
    let mut seen: HashMap<(String, &str, Option<&str>, bool), usize> = HashMap::new();
    let mut removed = 0;
    for backup in list_all(directory) {
        if label.as_ref().is_some_and(|l| *l != backup.label) {
            continue;
        }
        let keep = if backup.before_restore { keep_before_restore } else { keep_before_write };
        let group = (backup.label.clone(), backup.category.file(), backup.tool, backup.before_restore);
        let count = seen.entry(group).or_default();
        *count += 1;
        if *count > keep.max(1) && remove(&directory.join(&backup.id)) {
            removed += 1;
        }
    }
    removed
}

/// À la corbeille : une sauvegarde retirée reste récupérable.
pub fn trash(path: &Path) -> bool {
    #[allow(unused_mut)]
    let mut context = ::trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use ::trash::macos::{DeleteMethod, TrashContextExtMacos};
        // Sans passer par le Finder, qui demanderait une autorisation d'automatisation.
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context.delete(path).is_ok()
}

/// Déplace les sauvegardes d'un dossier vers un autre, sans rien écraser.
pub fn move_all(from: &Path, to: &Path) -> Result<usize, String> {
    let failed = |e: io::Error| format!("io: {e}");
    fs::create_dir_all(to).map_err(failed)?;
    let mut moved = 0;
    for backup in list_all(from) {
        let (source, target) = (from.join(&backup.id), to.join(&backup.id));
        if target.exists() {
            continue;
        }
        // D'un disque à l'autre, renommer échoue : on copie puis on retire l'original.
        if fs::rename(&source, &target).is_err() {
            if let Err(e) = fs::copy(&source, &target) {
                let _ = fs::remove_file(&target);
                return Err(failed(e));
            }
            fs::remove_file(&source).map_err(failed)?;
        }
        moved += 1;
    }
    Ok(moved)
}
