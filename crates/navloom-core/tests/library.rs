//! Un faux profil sur disque : favoris, compte Google, icônes et synchro.

use navloom_core::bookmarks::{account_hidden, parse, Source};
use navloom_core::browsers::{Browser, KNOWN};
use navloom_core::library::{blocked_names, read_directory};
use navloom_core::sync::{detect, SyncStatus};
use rusqlite::Connection;

fn file(urls: &[&str]) -> String {
    let children: Vec<String> = urls
        .iter()
        .enumerate()
        .map(|(i, url)| format!(r#"{{"id":"{i}","name":"n{i}","type":"url","url":"{url}"}}"#))
        .collect();
    format!(
        r#"{{"roots":{{"bookmark_bar":{{"name":"Barre","type":"folder","children":[{{"name":"Dev","type":"folder","children":[{}]}}]}},
        "other":{{"name":"Autres","type":"folder","children":[]}}}},"version":1}}"#,
        children.join(",")
    )
}

#[test]
fn folders_are_kept() {
    let list = parse(file(&["https://a.example/"]).as_bytes(), Source::Local).unwrap();
    assert_eq!(list[0].folder, "Barre / Dev");
    assert!(parse(b"{}", Source::Local).is_err());
}

#[test]
fn diagnosis_of_a_profile() {
    let folder = std::env::temp_dir().join(format!("navloom-lib-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Bookmarks"), file(&["https://a.example/", "https://b.example/", "vivaldi://x"])).unwrap();
    std::fs::write(folder.join("AccountBookmarks"), file(&["https://a.example/"])).unwrap();
    let _ = std::fs::remove_file(folder.join("Favicons"));
    let db = Connection::open(folder.join("Favicons")).unwrap();
    db.execute_batch("CREATE TABLE icon_mapping (page_url TEXT); INSERT INTO icon_mapping VALUES ('https://a.example/');")
        .unwrap();
    drop(db);

    let library = read_directory("vivaldi", &folder).unwrap();
    let icons: Vec<Option<bool>> = library.entries.iter().map(|e| e.has_icon).collect();
    assert_eq!(icons, [Some(true), Some(false), None, Some(true)]);
    assert_eq!(library.entries[0].copies, 2);
    assert_eq!(library.entries[3].source, Source::Account);
    assert_eq!(library.sync, SyncStatus::Unknown);

    // Favoris du compte désactivés dans Chrome : ils ne sont plus montrés.
    std::fs::write(folder.join("Preferences"), r#"{"x":{"sync.bookmarks":false}}"#).unwrap();
    let library = read_directory("chrome", &folder).unwrap();
    assert!(library.account_hidden && library.entries.len() == 3);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn sync_status() {
    let on = br#"{"sync":{"has_setup_completed":true,"bookmarks":true}}"#;
    assert_eq!(detect("vivaldi", on), SyncStatus::Enabled);
    assert_eq!(detect("vivaldi", br#"{"sync":{"bookmarks":true}}"#), SyncStatus::Disabled);
    assert_eq!(detect("chrome", on), SyncStatus::Disabled);
    assert_eq!(detect("chrome", br#"{"google":{"services":{"consented_to_sync":true}}}"#), SyncStatus::Enabled);
    assert_eq!(detect("edge", b"x"), SyncStatus::Unknown);
    assert!(!account_hidden(br#"{}"#));
}

#[test]
fn only_installed_browsers_ask_for_disk_access() {
    let known = |id: &str| -> &'static Browser { KNOWN.iter().find(|b| b.id == id).unwrap() };
    let blocked = [known("chrome"), known("brave")];
    // Un dossier Chrome est resté, mais seul Opera est installé.
    assert!(blocked_names(&blocked, Ok(vec![known("opera")])).is_empty());
    assert_eq!(blocked_names(&blocked, Ok(vec![known("opera"), known("brave")])), ["Brave"]);
    // Dans le doute, l'avertissement reste.
    assert_eq!(blocked_names(&blocked, Err("osascript".into())), ["Chrome", "Brave"]);
}
