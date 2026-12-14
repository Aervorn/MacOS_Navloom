//! Icônes des onglets ouverts, lues dans les bases `Favicons` des navigateurs (lecture seule,
//! navigateur ouvert possible). Rien n'est téléchargé.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{Connection, OpenFlags};

use crate::browsers::KNOWN;
use crate::profiles;

/// Chemin → URI SQLite. `immutable=1` permet de lire une base que le navigateur verrouille.
fn uri(path: &Path) -> String {
    let path = path.to_string_lossy().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    format!("file:{path}?immutable=1")
}

fn open(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    Connection::open_with_flags(uri(path), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI).ok()
}

/// « https://github.com/a/b?c » → « https://github.com/ » (port compris : services locaux).
pub fn site_prefix(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    (!host.is_empty()).then(|| format!("{scheme}://{host}/"))
}

/// Neutralise les jokers de `LIKE` présents dans une URL.
fn escaped_for_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// La plus grande image de 64 pixels au plus, sinon la plus petite.
fn best(bitmaps: Vec<(i64, Vec<u8>)>) -> Option<Vec<u8>> {
    let small = bitmaps.iter().filter(|b| b.0 <= 64).max_by_key(|b| b.0);
    small.or_else(|| bitmaps.iter().min_by_key(|b| b.0)).map(|b| b.1.clone())
}

fn query(db: &Connection, filter: &str, value: &str) -> Option<Vec<u8>> {
    let sql = format!(
        "SELECT b.width, b.image_data FROM icon_mapping m
         JOIN favicons f ON f.id = m.icon_id
         JOIN favicon_bitmaps b ON b.icon_id = f.id
         WHERE m.page_url {filter} AND f.icon_type = 1
           AND b.image_data IS NOT NULL AND LENGTH(b.image_data) > 0
         ORDER BY m.icon_id, b.width LIMIT 8"
    );
    let mut statement = db.prepare_cached(&sql).ok()?;
    let rows = statement.query_map([value], |row| Ok((row.get(0)?, row.get(1)?))).ok()?;
    best(rows.filter_map(Result::ok).collect())
}

/// Les pages qui ont une icône (URL exacte). `None` si la base est absente ou illisible.
pub fn pages_with_icon(database: &Path) -> Option<HashSet<String>> {
    let db = open(database)?;
    let mut statement = db.prepare("SELECT page_url FROM icon_mapping").ok()?;
    let rows = statement.query_map([], |row| row.get(0)).ok()?;
    rows.collect::<Result<_, _>>().ok()
}

/// Nombre de pages associées à une icône.
pub fn count(database: &Path) -> Option<usize> {
    pages_with_icon(database).map(|pages| pages.len())
}

/// L'URL exacte d'abord, sinon n'importe quelle page du même site.
pub fn load_from(databases: &[PathBuf], urls: &[String]) -> HashMap<String, Vec<u8>> {
    let connections: Vec<Connection> = databases.iter().filter_map(|p| open(p)).collect();
    let wanted: HashSet<&String> = urls.iter().filter(|u| u.starts_with("http")).collect();
    let mut by_prefix: HashMap<String, Option<Vec<u8>>> = HashMap::new();
    let mut found = HashMap::new();
    for url in wanted {
        let icon = connections.iter().find_map(|db| query(db, "= ?1", url)).or_else(|| {
            let prefix = site_prefix(url)?;
            by_prefix
                .entry(prefix)
                .or_insert_with_key(|prefix| {
                    let pattern = format!("{}%", escaped_for_like(prefix));
                    connections.iter().find_map(|db| query(db, "LIKE ?1 ESCAPE '\\'", &pattern))
                })
                .clone()
        });
        if let Some(icon) = icon {
            found.insert(url.clone(), icon);
        }
    }
    found
}

/// Une image PNG prête à afficher.
pub fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

/// Pour chaque URL dont le navigateur a une icône : une image prête à afficher (`data:`).
pub fn load(browser_id: &str, urls: &[String]) -> HashMap<String, String> {
    let Some(browser) = KNOWN.iter().find(|b| b.id == browser_id) else { return HashMap::new() };
    let databases: Vec<PathBuf> = profiles::all(browser).iter().map(|p| p.directory.join("Favicons")).collect();
    load_from(&databases, urls)
        .into_iter()
        .map(|(url, png)| (url, data_url(&png)))
        .collect()
}
