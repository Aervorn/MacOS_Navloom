//! Echo : écrire dans la cible. Ajouter les manquants, ou en faire l'image de la source.
//!
//! Tout est vérifié avant la moindre écriture : la comparaison est refaite (elle doit être celle que
//! l'utilisateur a vue), le résultat est relu en mémoire, puis les fichiers sont sauvegardés.
//! L'appelant a vérifié que le navigateur cible est fermé et sa synchro inactive.

use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, ErrorKind};
use std::path::Path;

use image::{imageops::FilterType, ImageFormat};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::backups::{self, Category};
use crate::bookmarks::{self, Source};
use crate::echo::{self, Item, Match, MirrorPlan, UrlOptions};
use crate::transfer::is_transferable;
use crate::write::{chromium_now, replace, Code};

const ROOTS: [&str; 3] = ["bookmark_bar", "other", "synced"];

/// Ce que l'utilisateur a vu et confirmé.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Expected {
    #[serde(rename_all = "camelCase")]
    Merge { to_add: Vec<Item> },
    Mirror { plan: MirrorPlan },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub mode: Match,
    pub options: UrlOptions,
    pub expected: Expected,
    pub copy_icons: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub added: usize,
    pub removed: usize,
    pub icons_copied: usize,
    /// Favoris copiés dont la source n'a pas d'icône.
    pub icons_missing: usize,
    /// Pourquoi les icônes n'ont pas été copiées ; les favoris, eux, le sont.
    pub icons_note: Option<&'static str>,
}

fn children_of(node: &mut Value) -> Vec<Value> {
    match node.as_object_mut().and_then(|n| n.get_mut("children")) {
        Some(Value::Array(children)) => std::mem::take(children),
        _ => Vec::new(),
    }
}

/// Plus grand identifiant du fichier : les nouveaux démarrent juste après.
fn max_id(value: &Value) -> u64 {
    match value {
        Value::Object(map) => {
            let own = map.get("id").and_then(Value::as_str).and_then(|id| id.parse().ok()).unwrap_or(0);
            map.values().map(max_id).fold(own, u64::max)
        }
        Value::Array(list) => list.iter().map(max_id).max().unwrap_or(0),
        _ => 0,
    }
}

/// Fabrique des nœuds tels que Chromium les écrit.
struct Nodes {
    next_id: u64,
    stamp: String,
}

impl Nodes {
    fn create(&mut self, kind: &str, name: &str) -> Value {
        let mut node = json!({
            "date_added": self.stamp,
            "guid": uuid::Uuid::new_v4().to_string(),
            "id": self.next_id.to_string(),
            "name": name,
            "type": kind,
        });
        self.next_id += 1;
        if kind == "folder" {
            node["children"] = json!([]);
            node["date_modified"] = json!(self.stamp);
        } else {
            node["date_last_used"] = json!("0");
        }
        node
    }

    fn insert(&mut self, node: &mut Value, path: &[String], item: &Item) {
        let mut children = children_of(node);
        match path.split_first() {
            Some((name, rest)) => {
                // Le premier dossier de ce nom, comme à la lecture (ni Speed Dial ni Corbeille).
                let found = children.iter().position(|c| {
                    c["type"] == "folder" && c["name"] == name.as_str() && !echo::is_browser_managed(c)
                });
                let index = found.unwrap_or_else(|| {
                    children.push(self.create("folder", name));
                    children.len() - 1
                });
                self.insert(&mut children[index], rest, item);
            }
            None => {
                let mut bookmark = self.create("url", &item.name);
                bookmark["url"] = json!(item.url);
                children.push(bookmark);
            }
        }
        node["children"] = Value::Array(children);
        node["date_modified"] = json!(self.stamp);
    }

    /// La liste voulue. Un nœud identique de la cible est gardé (dates, champs du navigateur).
    fn rebuild(&mut self, wanted: &[Value], existing: Vec<Value>) -> Vec<Value> {
        let mut pool = existing;
        wanted
            .iter()
            .map(|item| {
                let folder = item["type"] == "folder";
                let found = pool.iter().position(|c| {
                    c["name"] == item["name"]
                        && c["type"] == item["type"]
                        && (folder || c["url"] == item["url"])
                });
                let mut node = match found {
                    Some(index) => pool.remove(index),
                    None => {
                        let kind = if folder { "folder" } else { "url" };
                        let mut node = self.create(kind, item["name"].as_str().unwrap_or_default());
                        if !folder {
                            node["url"] = item["url"].clone();
                        }
                        node
                    }
                };
                if folder {
                    let inner = item["children"].as_array().map(Vec::as_slice).unwrap_or_default();
                    let previous = children_of(&mut node);
                    node["children"] = Value::Array(self.rebuild(inner, previous));
                }
                node
            })
            .collect()
    }
}

/// Ce que la source donne à copier : favoris web et dossiers ordinaires.
fn copyable(node: &Value) -> Vec<Value> {
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|child| match child["type"].as_str() {
            Some("url") => child["url"].as_str().is_some_and(is_transferable).then(|| child.clone()),
            Some("folder") if !echo::is_browser_managed(child) => {
                let mut folder = child.clone();
                folder["children"] = Value::Array(copyable(child));
                Some(folder)
            }
            _ => None,
        })
        .collect()
}

/// Retire de la cible, à toute profondeur, les dossiers gérés par le navigateur et les rend.
fn take_managed(children: &mut Vec<Value>, managed: &mut Vec<Value>) {
    for mut child in std::mem::take(children) {
        if echo::is_browser_managed(&child) {
            managed.push(child);
            continue;
        }
        if child["type"] == "folder" {
            let mut inner = children_of(&mut child);
            take_managed(&mut inner, managed);
            child["children"] = Value::Array(inner);
        }
        children.push(child);
    }
}

fn open_file(data: &[u8]) -> Result<(Value, Nodes), Code> {
    let file: Value = serde_json::from_slice(data).map_err(|_| "format")?;
    if !file["roots"]["other"].is_object() {
        return Err("format".into());
    }
    let nodes = Nodes { next_id: max_id(&file["roots"]) + 1, stamp: chromium_now().to_string() };
    Ok((file, nodes))
}

fn finish(mut file: Value) -> Result<Vec<u8>, Code> {
    // Chromium recalcule ce total de contrôle ; un total périmé serait pire qu'une absence.
    file.as_object_mut().ok_or("format")?.shift_remove("checksum");
    Ok(serde_json::to_vec_pretty(&file).map_err(|_| "format")?)
}

/// Ajoute chaque favori à la fin de son dossier, créé au besoin.
pub fn merged(target: &[u8], to_add: &[Item]) -> Result<Vec<u8>, Code> {
    let (mut file, mut nodes) = open_file(target)?;
    for item in to_add {
        // Une racine que la cible n'a pas va dans « Autres favoris ».
        let key = if file["roots"][item.root.as_str()].is_object() { item.root.as_str() } else { "other" };
        nodes.insert(&mut file["roots"][key], &item.path, item);
    }
    finish(file)
}

/// Les racines de la cible deviennent l'image de celles de la source.
pub fn mirrored(source: &[u8], target: &[u8]) -> Result<Vec<u8>, Code> {
    let source: Value = serde_json::from_slice(source).map_err(|_| "format")?;
    let (mut file, mut nodes) = open_file(target)?;
    let roots: &mut Map<String, Value> = file["roots"].as_object_mut().ok_or("format")?;
    let mut leftovers = Vec::new();
    for key in ROOTS {
        let wanted = copyable(&source["roots"][key]);
        let Some(root) = roots.get_mut(key).filter(|r| r.is_object()) else {
            leftovers.extend(nodes.rebuild(&wanted, Vec::new()));
            continue;
        };
        let mut current = children_of(root);
        let mut children = Vec::new();
        take_managed(&mut current, &mut children);
        children.extend(nodes.rebuild(&wanted, current));
        root["children"] = Value::Array(children);
        root["date_modified"] = json!(nodes.stamp);
    }
    if !leftovers.is_empty() {
        let other = roots.get_mut("other").ok_or("format")?;
        let mut children = children_of(other);
        children.extend(leftovers);
        other["children"] = Value::Array(children);
    }
    finish(file)
}

/// L'icône d'une page dans la source : son adresse et ses images, en PNG.
struct PageIcon {
    url: String,
    bitmaps: Vec<(i64, Vec<u8>)>,
}

/// Vivaldi écrit du PNG et n'affichait pas les images brutes (.ico, .gif) : elles sont converties.
fn as_png(size: i64, data: Vec<u8>) -> Option<(i64, Vec<u8>)> {
    if size > 0 && data.starts_with(b"\x89PNG") {
        return Some((size, data));
    }
    let size = if size > 0 { size } else { 16 };
    let side = u32::try_from(size).ok()?;
    let image = image::load_from_memory(&data).ok()?.resize_exact(side, side, FilterType::Lanczos3).to_rgba8();
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).ok()?;
    Some((size, out.into_inner()))
}

fn page_icons(database: &Path, items: &[Item]) -> rusqlite::Result<HashMap<String, PageIcon>> {
    let path = database.to_string_lossy().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    // `immutable=1` : lisible même si le navigateur source la verrouille.
    let db = Connection::open_with_flags(
        format!("file:{path}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    let mut icon = db.prepare(
        "SELECT f.id, f.url FROM icon_mapping m JOIN favicons f ON f.id = m.icon_id
         WHERE m.page_url = ?1 AND f.icon_type = 1 ORDER BY f.id LIMIT 1",
    )?;
    let mut images = db.prepare(
        "SELECT width, image_data FROM favicon_bitmaps
         WHERE icon_id = ?1 AND LENGTH(image_data) > 0 ORDER BY width",
    )?;
    let mut found = HashMap::new();
    for item in items {
        let row = icon
            .query_row([&item.url], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .optional()?;
        let Some((id, url)) = row else { continue };
        let bitmaps: Vec<(i64, Vec<u8>)> = images
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter_map(|(size, data)| as_png(size, data))
            .collect();
        if !bitmaps.is_empty() {
            found.insert(item.url.clone(), PageIcon { url, bitmaps });
        }
    }
    Ok(found)
}

/// Une seule transaction : tout ou rien. Une page qui a déjà une icône n'est pas touchée.
fn write_icons(database: &Path, items: &[Item], icons: &HashMap<String, PageIcon>) -> rusqlite::Result<(usize, usize)> {
    let mut db = Connection::open(database)?;
    let transaction = db.transaction()?;
    let (mut copied, mut missing) = (0, 0);
    let now = chromium_now();
    for item in items {
        let mapped: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM icon_mapping WHERE page_url = ?1)",
            [&item.url],
            |r| r.get(0),
        )?;
        if mapped {
            continue;
        }
        let Some(icon) = icons.get(&item.url) else {
            missing += 1;
            continue;
        };
        let known: Option<i64> = transaction
            .query_row("SELECT id FROM favicons WHERE url = ?1 AND icon_type = 1 LIMIT 1", [&icon.url], |r| r.get(0))
            .optional()?;
        let id = match known {
            Some(id) => id,
            None => {
                transaction.execute("INSERT INTO favicons (url, icon_type) VALUES (?1, 1)", [&icon.url])?;
                let id = transaction.last_insert_rowid();
                for (size, png) in &icon.bitmaps {
                    transaction.execute(
                        "INSERT INTO favicon_bitmaps (icon_id, image_data, width, height, last_updated) \
                         VALUES (?1, ?2, ?3, ?3, ?4)",
                        rusqlite::params![id, png, size, now],
                    )?;
                }
                id
            }
        };
        transaction.execute(
            "INSERT INTO icon_mapping (page_url, icon_id, page_url_type) VALUES (?1, ?2, 0)",
            rusqlite::params![item.url, id],
        )?;
        copied += 1;
    }
    transaction.commit()?;
    Ok((copied, missing))
}

fn read(directory: &Path) -> Result<Vec<u8>, Code> {
    fs::read(directory.join("Bookmarks")).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "noLocal".to_string(),
        _ => format!("io: {e}"),
    })
}

pub fn apply(
    source: &Path,
    target: &Path,
    target_id: &str,
    request: &Request,
    backup_directory: &Path,
) -> Result<Summary, Code> {
    let source_data = read(source)?;
    let original = read(target)?;
    let from = echo::parse(&source_data)?;
    let before = echo::parse(&original)?;
    let mut summary = Summary::default();

    // La comparaison est refaite, puis le résultat relu en mémoire.
    let (output, copied) = match &request.expected {
        Expected::Merge { to_add } => {
            let current = echo::merge_plan(&from, &before, request.mode, request.options).to_add;
            if current != *to_add {
                return Err("changed".into());
            }
            if current.is_empty() {
                return Err("nothing".into());
            }
            let output = merged(&original, &current)?;
            let after = echo::parse(&output)?;
            let still = echo::merge_plan(&from, &after, Match::Anywhere, request.options).to_add;
            if after.bookmarks.len() != before.bookmarks.len() + current.len() || !still.is_empty() {
                return Err("verification".into());
            }
            summary.added = current.len();
            (output, current)
        }
        Expected::Mirror { plan } => {
            if from.bookmarks.is_empty() {
                return Err("sourceEmpty".into());
            }
            let current = echo::mirror_plan(&from, &before);
            if current != *plan {
                return Err("changed".into());
            }
            if current.identical {
                return Err("nothing".into());
            }
            let output = mirrored(&source_data, &original)?;
            if !echo::is_image_of(&from, &echo::parse(&output)?) {
                return Err("verification".into());
            }
            summary.added = current.to_add.len();
            summary.removed = current.to_remove.len() + current.non_web_to_remove;
            (output, from.bookmarks.clone())
        }
    };
    bookmarks::parse(&output, Source::Local).map_err(|_| "verification")?;

    let target_icons = target.join("Favicons");
    let mut icons = None;
    if request.copy_icons {
        if !source.join("Favicons").is_file() || !target_icons.is_file() {
            summary.icons_note = Some("noDatabase");
        } else {
            match page_icons(&source.join("Favicons"), &copied) {
                Ok(found) => icons = Some(found),
                Err(_) => summary.icons_note = Some("sourceUnreadable"),
            }
        }
    }

    // Sauvegardes avant toute écriture.
    let file = target.join("Bookmarks");
    backups::create(&file, backup_directory, target_id, Category::Bookmarks, Some("echo"), false)?;
    if let Some(found) = icons {
        if !found.is_empty() {
            backups::create(&target_icons, backup_directory, target_id, Category::Favicons, Some("echo"), false)?;
        }
        // Les icônes d'abord : si elles échouent, les favoris sont copiés quand même.
        match write_icons(&target_icons, &copied, &found) {
            Ok((done, missing)) => (summary.icons_copied, summary.icons_missing) = (done, missing),
            Err(_) => summary.icons_note = Some("writeFailed"),
        }
    }

    if read(target)? != original {
        return Err("changed".into());
    }
    replace(&file, &output)?;
    Ok(summary)
}
