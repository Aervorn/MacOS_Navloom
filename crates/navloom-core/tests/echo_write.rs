//! Écriture d'Echo entre deux faux profils : sauvegardes, champs inconnus, icônes, refus.

use std::fs;
use std::path::{Path, PathBuf};

use navloom_core::backups::{self, Category};
use navloom_core::echo::{self, Match, UrlOptions};
use navloom_core::echo_write::{apply, Expected, Request};
use rusqlite::Connection;
use serde_json::{json, Value};

fn url(id: &str, name: &str, address: &str) -> Value {
    json!({"id": id, "name": name, "type": "url", "url": address})
}

fn folder(id: &str, name: &str, children: Vec<Value>) -> Value {
    json!({"id": id, "name": name, "type": "folder", "children": children})
}

fn root(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("navloom-echo-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    for side in ["source", "target", "backups"] {
        fs::create_dir_all(path.join(side)).unwrap();
    }
    path
}

fn bookmarks(directory: &Path, bar: Vec<Value>) {
    let data = json!({"checksum": "abc", "roots": {
        "bookmark_bar": folder("1", "Barre", bar),
        "other": folder("2", "Autres", vec![]),
    }, "version": 1});
    fs::write(directory.join("Bookmarks"), data.to_string()).unwrap();
}

fn icons(directory: &Path, pages: &[&str]) {
    let db = Connection::open(directory.join("Favicons")).unwrap();
    db.execute_batch(
        "CREATE TABLE favicons(id INTEGER PRIMARY KEY, url TEXT, icon_type INTEGER);
         CREATE TABLE favicon_bitmaps(id INTEGER PRIMARY KEY, icon_id INTEGER, image_data BLOB,
             width INTEGER, height INTEGER, last_updated INTEGER);
         CREATE TABLE icon_mapping(id INTEGER PRIMARY KEY, page_url TEXT, icon_id INTEGER, page_url_type INTEGER);",
    )
    .unwrap();
    for page in pages {
        db.execute("INSERT INTO favicons (url, icon_type) VALUES (?1, 1)", [format!("{page}favicon.ico")]).unwrap();
        let id = db.last_insert_rowid();
        db.execute("INSERT INTO favicon_bitmaps (icon_id, image_data, width) VALUES (?1, X'89504E47', 16)", [id]).unwrap();
        db.execute("INSERT INTO icon_mapping (page_url, icon_id) VALUES (?1, ?2)", rusqlite::params![page, id]).unwrap();
    }
}

const A: &str = "https://a.example/";
const B: &str = "https://b.example/";

fn sample(name: &str) -> PathBuf {
    let path = root(name);
    bookmarks(&path.join("source"), vec![folder("3", "Dev", vec![url("4", "A", A)]), url("5", "B", B)]);
    let mut dial = folder("8", "Speed Dial", vec![url("9", "D", "https://dial.example/")]);
    dial["meta_info"] = json!({"Speeddial": "true"});
    let mut kept = url("7", "B", B);
    kept["meta_info"] = json!({"Nickname": "b"});
    bookmarks(&path.join("target"), vec![dial, url("6", "Vieux", "https://old.example/"), kept]);
    icons(&path.join("source"), &[A]);
    icons(&path.join("target"), &[]);
    path
}

fn request(path: &Path, mirror: bool) -> Request {
    let parse = |side: &str| echo::parse(&fs::read(path.join(side).join("Bookmarks")).unwrap()).unwrap();
    let (source, target) = (parse("source"), parse("target"));
    let (mode, options) = (Match::Anywhere, UrlOptions::default());
    let expected = if mirror {
        Expected::Mirror { plan: echo::mirror_plan(&source, &target) }
    } else {
        Expected::Merge { to_add: echo::merge_plan(&source, &target, mode, options).to_add }
    };
    Request { mode, options, expected, copy_icons: true }
}

fn run(path: &Path, request: &Request) -> Result<navloom_core::echo_write::Summary, String> {
    apply(&path.join("source"), &path.join("target"), "vivaldi/Default", request, &path.join("backups"))
}

fn written(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path.join("target/Bookmarks")).unwrap()).unwrap()
}

#[test]
fn merge_adds_and_keeps_everything() {
    let path = sample("merge");
    let summary = run(&path, &request(&path, false)).unwrap();
    assert_eq!((summary.added, summary.removed, summary.icons_copied), (1, 0, 1));
    let file = written(&path);
    let bar = file["roots"]["bookmark_bar"]["children"].as_array().unwrap();
    assert_eq!(bar.len(), 4);
    assert_eq!(bar[3]["name"], "Dev");
    assert_eq!(bar[3]["children"][0]["url"], A);
    assert_eq!(bar[3]["id"], "10");
    assert!(file.get("checksum").is_none());
    let saved = backups::list(&path.join("backups"), "vivaldi/Default");
    assert!(saved.iter().all(|b| b.tool == Some("echo")));
    assert!(saved.iter().any(|b| b.category == Category::Favicons));
}

#[test]
fn full_copy_makes_the_image_but_spares_speed_dial() {
    let path = sample("mirror");
    let summary = run(&path, &request(&path, true)).unwrap();
    assert_eq!((summary.added, summary.removed, summary.icons_copied, summary.icons_missing), (1, 1, 1, 1));
    let file = written(&path);
    let bar = file["roots"]["bookmark_bar"]["children"].as_array().unwrap();
    let names: Vec<&str> = bar.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Speed Dial", "Dev", "B"]);
    assert_eq!(bar[2]["meta_info"]["Nickname"], "b");
    // Recommencer : plus rien à faire.
    assert_eq!(run(&path, &request(&path, true)).unwrap_err(), "nothing");
}

#[test]
fn refuses_a_stale_plan_and_an_empty_source() {
    let path = sample("stale");
    let seen = request(&path, false);
    bookmarks(&path.join("source"), vec![url("3", "C", "https://c.example/")]);
    assert_eq!(run(&path, &seen).unwrap_err(), "changed");
    bookmarks(&path.join("source"), vec![]);
    assert_eq!(run(&path, &request(&path, true)).unwrap_err(), "sourceEmpty");
    assert!(backups::list(&path.join("backups"), "vivaldi/Default").is_empty());
}
