//! Suppression et restauration sur un faux profil : sauvegarde, champs inconnus, refus.

use std::fs;
use std::path::PathBuf;

use navloom_core::backups::{self, Category};
use navloom_core::library::{check_writable, WriteStatus};
use navloom_core::sync::SyncStatus;
use navloom_core::write::{self, Removal, Why};
use serde_json::{json, Value};

fn sample() -> Vec<u8> {
    let url = |id: &str, address: &str| json!({"id": id, "name": id, "type": "url", "url": address});
    serde_json::to_vec(&json!({
        "checksum": "abc",
        "roots": {
            "bookmark_bar": {"id": "1", "name": "Barre", "type": "folder", "children": [
                {"id": "3", "name": "A", "type": "url", "url": "https://a.example/", "meta_info": {"Nickname": "a"}},
                url("4", "https://a.example/"),
                {"id": "5", "name": "D", "type": "folder", "children": [url("6", "https://b.example/")]}
            ]},
            "other": {"id": "2", "name": "Autres", "type": "folder", "children": []},
            "sync_transaction_version": "7"
        },
        "version": 1
    }))
    .unwrap()
}

fn removal(id: &str, url: &str, why: Why) -> Removal {
    Removal { node_id: id.into(), url: url.into(), why }
}

const A: &str = "https://a.example/";
const B: &str = "https://b.example/";

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("navloom-write-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn removes_only_what_is_asked_and_keeps_the_rest() {
    let output = write::without(&sample(), &[removal("4", A, Why::Duplicate), removal("6", B, Why::Dead)], &[]).unwrap();
    let root: Value = serde_json::from_slice(&output).unwrap();
    let bar = root["roots"]["bookmark_bar"]["children"].as_array().unwrap();
    assert_eq!(bar.len(), 2);
    assert_eq!(bar[0]["meta_info"]["Nickname"], "a");
    assert_eq!(bar[1]["children"].as_array().unwrap().len(), 0);
    assert_eq!(root["roots"]["sync_transaction_version"], "7");
    assert!(root.get("checksum").is_none());
}

#[test]
fn refusals() {
    let run = |list: &[Removal], account: &[String]| write::without(&sample(), list, account).err();
    let both = [removal("3", A, Why::Duplicate), removal("4", A, Why::Duplicate)];
    assert_eq!(run(&both, &[]).as_deref(), Some("lastCopy"));
    // Une copie dans le compte, ou une page morte : toutes les copies locales peuvent partir.
    assert_eq!(run(&both, &[A.into()]), None);
    assert_eq!(run(&[removal("3", A, Why::Dead), removal("4", A, Why::Duplicate)], &[]), None);
    // Fichier changé depuis l'analyse, dossier visé, liste vide, fichier étranger.
    assert_eq!(run(&[removal("6", A, Why::Dead)], &[]).as_deref(), Some("changed"));
    assert_eq!(run(&[removal("5", "", Why::Dead)], &[]).as_deref(), Some("changed"));
    assert_eq!(run(&[], &[]).as_deref(), Some("empty"));
    assert!(write::without(b"{}", &[removal("1", A, Why::Dead)], &[]).is_err());
}

#[test]
fn backup_then_restore() {
    let root = folder("restore");
    let (profile, saved) = (root.join("Default"), root.join("Backups"));
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("Bookmarks"), sample()).unwrap();

    let backup = write::remove(&profile, "vivaldi/Default", &[removal("4", A, Why::Duplicate)], &saved).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), sample());
    let name = backup.file_name().unwrap().to_str().unwrap().to_string();
    assert!(name.starts_with("vivaldi-Default-Bookmarks-") && name.ends_with("-twins.json"), "{name}");
    let after = fs::read(profile.join("Bookmarks")).unwrap();
    assert_ne!(after, sample());

    write::restore(&profile, "vivaldi/Default", &name, &saved).unwrap();
    assert_eq!(fs::read(profile.join("Bookmarks")).unwrap(), sample());
    // L'état d'avant la restauration a été sauvegardé.
    let list = backups::list(&saved, "vivaldi/Default");
    assert_eq!(list.len(), 2);
    let safety = list.iter().find(|b| b.before_restore).unwrap();
    assert_eq!(fs::read(saved.join(&safety.id)).unwrap(), after);
    assert!(write::restore(&profile, "vivaldi/Default", "../Default/Bookmarks", &saved).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn nothing_is_written_when_refused() {
    let root = folder("refused");
    fs::write(root.join("Bookmarks"), sample()).unwrap();
    let saved = root.join("Backups");
    assert!(write::remove(&root, "vivaldi/Default", &[removal("99", A, Why::Dead)], &saved).is_err());
    assert_eq!(fs::read(root.join("Bookmarks")).unwrap(), sample());
    assert!(!saved.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reads_the_names_written_by_the_swift_version() {
    let old = backups::parse_name("vivaldi-Default-Favicons-2026-09-30T12-15-00Z.sqlite").unwrap();
    assert_eq!((old.category, old.tool, old.before_restore), (Category::Favicons, Some("faviconsync"), false));
    let new = backups::parse_name("chrome-Profile 1-Bookmarks-2026-09-30T14-15-00+02-00-ghosts-avant-restauration.json").unwrap();
    assert_eq!((new.label.as_str(), new.tool, new.before_restore), ("chrome-Profile 1", Some("ghosts"), true));
    assert_eq!(new.date, old.date);
    assert!(backups::parse_name("notes.json").is_none());
}

#[test]
fn guards() {
    let status = |running, sync| WriteStatus { running, sync };
    assert!(check_writable(&status(true, SyncStatus::Disabled), true).is_err());
    assert!(check_writable(&status(false, SyncStatus::Enabled), true).is_err());
    assert!(check_writable(&status(false, SyncStatus::Enabled), false).is_ok());
    assert!(check_writable(&status(false, SyncStatus::Unknown), true).is_ok());
}

#[test]
fn prunes_each_group_separately() {
    let directory = folder("prune");
    let name = |day: u32, suffix: &str| format!("vivaldi-Default-Bookmarks-2026-01-{day:02}T10-00-00+01-00{suffix}.json");
    for day in 1..=3 {
        fs::write(directory.join(name(day, "-twins")), "{}").unwrap();
    }
    fs::write(directory.join(name(1, "-echo")), "{}").unwrap();
    fs::write(directory.join(name(1, "-twins-avant-restauration")), "{}").unwrap();
    let remove = |path: &std::path::Path| fs::remove_file(path).is_ok();
    assert_eq!(backups::prune(&directory, Some("opera/Default"), 1, 1, remove), 0);
    // Zéro demandé : une reste quand même.
    assert_eq!(backups::prune(&directory, Some("vivaldi/Default"), 0, 0, remove), 2);
    assert!(directory.join(name(3, "-twins")).exists());
    assert_eq!(backups::list_all(&directory).len(), 3);
    let elsewhere = directory.join("ailleurs");
    assert_eq!(backups::move_all(&directory, &elsewhere).unwrap(), 3);
    assert!(backups::list_all(&directory).is_empty());
}
