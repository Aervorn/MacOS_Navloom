//! Echo : comparer les favoris d'une source et d'une cible. Lecture seule ; l'écriture est dans `echo_write`.
//!
//! On compare par clé de racine (« bookmark_bar »…) et non par son nom, qui change d'un navigateur
//! à l'autre. Les dossiers gérés par le navigateur (Speed Dial et Corbeille de Vivaldi) sont ignorés.

use std::collections::{HashMap, HashSet};

use url::{Position, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::transfer::is_transferable;

const ROOTS: [&str; 3] = ["bookmark_bar", "other", "synced"];

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Item {
    pub root: String,
    /// Dossiers traversés sous la racine.
    pub path: Vec<String>,
    pub name: String,
    pub url: String,
}

type Folder = (String, Vec<String>);

/// Un nœud dans l'ordre de l'arbre : sert à savoir si deux profils sont déjà identiques.
#[derive(Debug, PartialEq)]
enum Node {
    Folder(Folder),
    Bookmark(Item),
}

#[derive(Debug, Default)]
pub struct Snapshot {
    pub bookmarks: Vec<Item>,
    folders: HashSet<Folder>,
    /// Favoris non web (vivaldi://, file://…) : jamais copiés.
    pub ignored: usize,
    roots: HashSet<String>,
    layout: Vec<Node>,
}

pub(crate) fn is_browser_managed(node: &Value) -> bool {
    node["type"] == "folder"
        && ["Speeddial", "Trash"]
            .iter()
            .any(|key| node["meta_info"][*key].as_str().is_some_and(|v| v.eq_ignore_ascii_case("true")))
}

fn collect(node: &Value, root: &str, path: &mut Vec<String>, out: &mut Snapshot) {
    for child in node["children"].as_array().into_iter().flatten() {
        let name = child["name"].as_str().unwrap_or_default().to_string();
        match (child["type"].as_str(), child["url"].as_str()) {
            (Some("url"), Some(url)) if is_transferable(url) => {
                let item = Item { root: root.into(), path: path.clone(), name, url: url.into() };
                out.bookmarks.push(item.clone());
                out.layout.push(Node::Bookmark(item));
            }
            (Some("url"), Some(_)) => out.ignored += 1,
            (Some("folder"), _) if !is_browser_managed(child) => {
                path.push(name);
                let folder = (root.to_string(), path.clone());
                out.folders.insert(folder.clone());
                out.layout.push(Node::Folder(folder));
                collect(child, root, path, out);
                path.pop();
            }
            _ => {}
        }
    }
}

pub fn parse(data: &[u8]) -> Result<Snapshot, String> {
    let file: Value = serde_json::from_slice(data).map_err(|_| "format")?;
    let roots = file["roots"].as_object().ok_or("format")?;
    let mut out = Snapshot::default();
    for key in ROOTS {
        let Some(node) = roots.get(key).filter(|n| n.is_object()) else { continue };
        out.roots.insert(key.to_string());
        collect(node, key, &mut Vec::new(), &mut out);
    }
    Ok(out)
}

/// Quand un favori de la source est-il déjà dans la cible ?
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    Anywhere,
    SameFolder,
}

/// Variantes à considérer comme identiques ; le « / » final est toujours ignoré.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlOptions {
    pub ignore_scheme: bool,
    pub ignore_www: bool,
    pub ignore_query: bool,
}

pub fn normalized(address: &str, options: UrlOptions) -> String {
    let Ok(mut url) = Url::parse(address) else { return address.to_string() };
    if options.ignore_scheme && url.scheme() == "http" {
        let _ = url.set_scheme("https");
    }
    if options.ignore_www {
        if let Some(bare) = url.host_str().and_then(|h| h.strip_prefix("www.")).map(str::to_string) {
            let _ = url.set_host(Some(&bare));
        }
    }
    if options.ignore_query {
        url.set_query(None);
    }
    format!("{}{}{}", &url[..Position::BeforePath], url.path().trim_end_matches('/'), &url[Position::AfterPath..])
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergePlan {
    pub to_add: Vec<Item>,
    pub already_present: usize,
    /// Favoris de la source qui en répètent un autre : une seule copie est ajoutée.
    pub source_duplicates: usize,
    pub new_folders: usize,
}

pub fn merge_plan(source: &Snapshot, target: &Snapshot, mode: Match, options: UrlOptions) -> MergePlan {
    let key = |b: &Item| {
        let folder = matches!(mode, Match::SameFolder).then(|| (b.root.clone(), b.path.clone()));
        (folder, normalized(&b.url, options))
    };
    let present: HashSet<_> = target.bookmarks.iter().map(key).collect();
    let mut added = HashSet::new();
    let mut plan = MergePlan { to_add: Vec::new(), already_present: 0, source_duplicates: 0, new_folders: 0 };
    for bookmark in &source.bookmarks {
        let k = key(bookmark);
        if present.contains(&k) {
            plan.already_present += 1;
        } else if !added.insert(k) {
            plan.source_duplicates += 1;
        } else {
            plan.to_add.push(bookmark.clone());
        }
    }
    let missing: HashSet<Folder> = plan
        .to_add
        .iter()
        .flat_map(|b| (1..=b.path.len()).map(|n| (b.root.clone(), b.path[..n].to_vec())))
        .filter(|folder| !target.folders.contains(folder))
        .collect();
    plan.new_folders = missing.len();
    plan
}

/// Ce qu'une copie complète changerait : ici tout est comparé exactement.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorPlan {
    pub to_add: Vec<Item>,
    pub to_remove: Vec<Item>,
    /// Favoris non web de la cible : supprimés aussi.
    pub non_web_to_remove: usize,
    pub unchanged: usize,
    pub folders_to_add: usize,
    pub folders_to_remove: usize,
    pub identical: bool,
}

/// Ce qui reste de `items` une fois retirés, un pour un, ceux de `others`.
fn difference(items: &[Item], others: &[Item]) -> Vec<Item> {
    let mut left: HashMap<&Item, usize> = HashMap::new();
    for item in others {
        *left.entry(item).or_default() += 1;
    }
    items
        .iter()
        .filter(|item| match left.get_mut(*item) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect()
}

pub fn mirror_plan(source: &Snapshot, target: &Snapshot) -> MirrorPlan {
    // Une racine que la cible n'a pas (« Favoris mobiles ») va dans « Autres favoris ».
    let moved = |root: &str| if target.roots.contains(root) { root.to_string() } else { "other".to_string() };
    let expected: Vec<Item> = source.bookmarks.iter().map(|b| Item { root: moved(&b.root), ..b.clone() }).collect();
    let folders: HashSet<Folder> = source.folders.iter().map(|(root, path)| (moved(root), path.clone())).collect();
    let to_add = difference(&expected, &target.bookmarks);
    let same_roots = source.bookmarks.iter().map(|b| &b.root).chain(source.folders.iter().map(|f| &f.0))
        .all(|root| target.roots.contains(root));
    MirrorPlan {
        unchanged: expected.len() - to_add.len(),
        to_remove: difference(&target.bookmarks, &expected),
        to_add,
        non_web_to_remove: target.ignored,
        folders_to_add: folders.difference(&target.folders).count(),
        folders_to_remove: target.folders.difference(&folders).count(),
        identical: same_roots && source.layout == target.layout && target.ignored == 0,
    }
}

/// La cible relue après une copie complète est-elle bien l'image de la source ?
pub(crate) fn is_image_of(source: &Snapshot, after: &Snapshot) -> bool {
    let plan = mirror_plan(source, after);
    // Mêmes racines : même arbre, dans le même ordre. Sinon : mêmes favoris et mêmes dossiers.
    let same_roots = source.bookmarks.iter().map(|b| &b.root).chain(source.folders.iter().map(|f| &f.0))
        .all(|root| after.roots.contains(root));
    after.ignored == 0
        && plan.to_add.is_empty()
        && plan.to_remove.is_empty()
        && plan.folders_to_add == 0
        && plan.folders_to_remove == 0
        && (!same_roots || source.layout == after.layout)
}
