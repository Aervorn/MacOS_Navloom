//! Les seules écritures dans un profil : supprimer des favoris, restaurer une sauvegarde.
//!
//! Le fichier `Bookmarks` est modifié en JSON générique : ce qu'on ne comprend pas est réécrit
//! tel quel. Tout est vérifié en mémoire avant la moindre écriture, et une sauvegarde précède
//! chaque remplacement. `AccountBookmarks` n'est jamais touché.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;

use crate::backups::{self, Category};
use crate::bookmarks;
use crate::icons::{Icon, Origin};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    Duplicate,
    Dead,
    /// À vérifier ou redirigé, supprimé à la main.
    Checked,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Removal {
    pub node_id: String,
    pub url: String,
    pub why: Why,
}

/// Erreurs codées : l'interface les traduit.
pub type Code = String;

/// L'outil noté dans le nom de la sauvegarde.
pub fn tool_for(removals: &[Removal]) -> &'static str {
    if removals.iter().all(|r| r.why == Why::Duplicate) {
        "twins"
    } else if removals.iter().all(|r| r.why != Why::Duplicate) {
        "ghosts"
    } else {
        "cleanup"
    }
}

fn prune(node: &mut Value, wanted: &HashMap<&str, &str>, removed: &mut usize) {
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else { return };
    children.retain(|child| {
        let text = |key| child.get(key).and_then(Value::as_str);
        // Seuls les favoris, jamais les dossiers ; l'identifiant ET l'adresse doivent correspondre.
        let found = text("type") == Some("url")
            && text("id").and_then(|id| wanted.get(id)).is_some_and(|url| text("url") == Some(url));
        *removed += usize::from(found);
        !found
    });
    children.iter_mut().for_each(|child| prune(child, wanted, removed));
}

/// Le nouveau contenu du fichier, ou pourquoi on refuse. `account` : les adresses aussi présentes
/// dans le compte Google, qui comptent comme une copie conservée.
pub fn without(data: &[u8], removals: &[Removal], account: &[String]) -> Result<Vec<u8>, Code> {
    if removals.is_empty() {
        return Err("empty".into());
    }
    let wanted: HashMap<&str, &str> = removals.iter().map(|r| (r.node_id.as_str(), r.url.as_str())).collect();
    let before = bookmarks::parse(data, bookmarks::Source::Local).map_err(|_| "format")?;

    // Au moins une copie de chaque adresse reste, sauf si la page est morte.
    let gone = |id: &str| wanted.contains_key(id);
    for removal in removals.iter().filter(|r| r.why == Why::Duplicate) {
        let kept = account.contains(&removal.url)
            || before.iter().any(|b| b.url == removal.url && !gone(&b.node_id));
        let dead = removals.iter().any(|r| r.url == removal.url && r.why != Why::Duplicate);
        if !kept && !dead {
            return Err("lastCopy".into());
        }
    }

    let mut root: Value = serde_json::from_slice(data).map_err(|_| "format")?;
    let mut removed = 0;
    root.get_mut("roots")
        .and_then(Value::as_object_mut)
        .ok_or("format")?
        .values_mut()
        .for_each(|node| prune(node, &wanted, &mut removed));
    if removed != removals.len() {
        return Err("changed".into());
    }
    // Chromium recalcule ce total de contrôle ; un total périmé serait pire qu'une absence.
    root.as_object_mut().ok_or("format")?.shift_remove("checksum");
    let output = serde_json::to_vec_pretty(&root).map_err(|_| "format")?;

    let after = bookmarks::parse(&output, bookmarks::Source::Local).map_err(|_| "verification")?;
    if after.len() + removed != before.len() {
        return Err("verification".into());
    }
    Ok(output)
}

/// Remplace `file` d'un seul coup, avec les mêmes permissions.
pub(crate) fn replace(file: &Path, data: &[u8]) -> Result<(), Code> {
    let temporary = file.with_file_name(".navloom-tmp");
    let result = (|| {
        let _ = fs::remove_file(&temporary);
        let mut output = fs::File::create(&temporary)?;
        if let Ok(metadata) = fs::metadata(file) {
            output.set_permissions(metadata.permissions())?;
        }
        output.write_all(data)?;
        output.sync_all()?;
        fs::rename(&temporary, file)
    })();
    result.map_err(|e: std::io::Error| {
        let _ = fs::remove_file(&temporary);
        format!("io: {e}")
    })
}

/// Sauvegarde puis supprime. Retourne l'emplacement de la sauvegarde.
/// L'appelant a vérifié que le navigateur est fermé et la synchro inactive.
pub fn remove(profile: &Path, profile_id: &str, removals: &[Removal], backup_directory: &Path) -> Result<PathBuf, Code> {
    let file = profile.join("Bookmarks");
    let original = fs::read(&file).map_err(|e| format!("io: {e}"))?;
    // Une copie du compte, visible dans le navigateur, protège son adresse.
    let account: Vec<String> = bookmarks::read_profile(profile)?
        .0
        .into_iter()
        .filter(|b| b.source == bookmarks::Source::Account)
        .map(|b| b.url)
        .collect();
    let output = without(&original, removals, &account)?;
    let backup = backups::create(&file, backup_directory, profile_id, Category::Bookmarks, Some(tool_for(removals)), false)?;
    replace(&file, &output)?;
    Ok(backup)
}

/// Microsecondes depuis le 1er janvier 1601, le format de date de Chromium.
pub(crate) fn chromium_now() -> i64 {
    chrono::Utc::now().timestamp_micros() + 11_644_473_600_000_000
}

/// Ajoute les icônes aux pages qui n'en ont pas, en une seule transaction après sauvegarde.
/// Retourne le nombre de pages servies. L'appelant a vérifié que le navigateur est fermé.
pub fn add_icons(
    profile: &Path,
    profile_id: &str,
    icons: &[(String, Icon)],
    backup_directory: &Path,
) -> Result<usize, Code> {
    if icons.is_empty() {
        return Err("empty".into());
    }
    let file = profile.join("Favicons");
    if !file.exists() {
        return Err("format".into());
    }
    backups::create(&file, backup_directory, profile_id, Category::Favicons, Some("faviconsync"), false)?;

    let failed = |e: rusqlite::Error| format!("io: {e}");
    let mut database = Connection::open(&file).map_err(failed)?;
    let transaction = database.transaction().map_err(failed)?;
    // Une icône par site : www.x.fr et x.fr la partagent, deux services locaux jamais.
    let mut known: HashMap<String, i64> = HashMap::new();
    let mut added = 0;
    let now = chromium_now();
    for (page, icon) in icons {
        let Some(origin) = Origin::from(page) else { continue };
        let mapped: bool = transaction
            .query_row("SELECT EXISTS(SELECT 1 FROM icon_mapping WHERE page_url = ?1)", [page], |r| r.get(0))
            .map_err(failed)?;
        if mapped {
            continue;
        }
        let source = origin.icon_source();
        let id = match known.get(&source) {
            Some(id) => *id,
            None => {
                transaction
                    .execute("INSERT INTO favicons (url, icon_type) VALUES (?1, 1)", [&source])
                    .map_err(failed)?;
                let id = transaction.last_insert_rowid();
                for (size, png) in [(16, &icon.png16), (32, &icon.png32)] {
                    transaction
                        .execute(
                            "INSERT INTO favicon_bitmaps (icon_id, image_data, width, height, last_updated) \
                             VALUES (?1, ?2, ?3, ?3, ?4)",
                            rusqlite::params![id, png, size, now],
                        )
                        .map_err(failed)?;
                }
                known.insert(source, id);
                id
            }
        };
        transaction
            .execute("INSERT INTO icon_mapping (page_url, icon_id, page_url_type) VALUES (?1, ?2, 0)", rusqlite::params![page, id])
            .map_err(failed)?;
        added += 1;
    }
    transaction.commit().map_err(failed)?;
    Ok(added)
}

/// Remet une sauvegarde à la place du fichier du profil, après avoir sauvegardé l'état actuel.
pub fn restore(profile: &Path, profile_id: &str, backup_id: &str, backup_directory: &Path) -> Result<(), Code> {
    // `backup_id` vient de l'interface : seulement un fichier listé pour ce profil.
    let backup = backups::list(backup_directory, profile_id)
        .into_iter()
        .find(|b| b.id == backup_id)
        .ok_or("missingBackup")?;
    let data = fs::read(backup_directory.join(&backup.id)).map_err(|e| format!("io: {e}"))?;
    let readable = match backup.category {
        Category::Bookmarks => bookmarks::parse(&data, bookmarks::Source::Local).is_ok(),
        Category::Favicons => data.starts_with(b"SQLite format 3\0"),
    };
    if !readable {
        return Err("unreadable".into());
    }
    let file = profile.join(backup.category.file());
    if file.exists() {
        backups::create(&file, backup_directory, profile_id, backup.category, backup.tool, true)?;
    }
    replace(&file, &data)?;
    if backup.category == Category::Favicons {
        // Les annexes SQLite de l'ancienne base ne correspondent plus à la nouvelle.
        for suffix in ["-journal", "-wal", "-shm"] {
            let _ = fs::remove_file(profile.join(format!("Favicons{suffix}")));
        }
    }
    Ok(())
}
