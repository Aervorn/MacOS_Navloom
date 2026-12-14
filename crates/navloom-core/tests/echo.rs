//! Comparaison de deux faux profils.

use navloom_core::echo::{merge_plan, mirror_plan, normalized, parse, Match, Snapshot, UrlOptions};
use serde_json::{json, Value};

fn url(name: &str, address: &str) -> Value {
    json!({"type": "url", "name": name, "url": address})
}

fn folder(name: &str, children: Vec<Value>) -> Value {
    json!({"type": "folder", "name": name, "children": children})
}

fn profile(bar: Vec<Value>) -> Snapshot {
    let data = json!({"roots": {
        "bookmark_bar": folder("Barre", bar),
        "other": folder("Autres", vec![]),
        "sync_transaction_version": "3"
    }});
    parse(data.to_string().as_bytes()).unwrap()
}

#[test]
fn url_variants() {
    let none = UrlOptions::default();
    let all = UrlOptions { ignore_scheme: true, ignore_www: true, ignore_query: true };
    assert_eq!(normalized("HTTPS://A.example/x/", none), normalized("https://a.example/x", none));
    assert_eq!(normalized("https://a.example", none), normalized("https://a.example/", none));
    assert_ne!(normalized("http://www.a.example/?q=1", none), normalized("https://a.example/", none));
    assert_eq!(normalized("http://www.a.example/?q=1", all), normalized("https://a.example/", all));
}

#[test]
fn adds_what_is_missing_without_duplicates() {
    let mut trash = folder("Corbeille", vec![url("vieux", "https://old.example/")]);
    trash["meta_info"] = json!({"Trash": "true"});
    let source = profile(vec![
        folder("Dev", vec![url("A", "https://a.example/"), url("A bis", "https://a.example")]),
        url("B", "https://b.example/"),
        url("interne", "vivaldi://settings"),
        trash,
    ]);
    let target = profile(vec![url("B ailleurs", "https://b.example")]);
    assert_eq!((source.bookmarks.len(), source.ignored), (3, 1));
    let plan = merge_plan(&source, &target, Match::Anywhere, UrlOptions::default());
    assert_eq!((plan.to_add.len(), plan.already_present, plan.source_duplicates, plan.new_folders), (1, 1, 1, 1));
    assert_eq!(plan.to_add[0].path, ["Dev"]);
    // Même dossier exigé : « B » à la racine est bien là, pas « B » rangé ailleurs.
    let deep = profile(vec![folder("X", vec![url("B", "https://b.example/")])]);
    let plan = merge_plan(&source, &deep, Match::SameFolder, UrlOptions::default());
    assert_eq!((plan.to_add.len(), plan.already_present), (2, 0));
}

#[test]
fn full_copy() {
    let source = profile(vec![folder("Dev", vec![url("A", "https://a.example/")]), url("B", "https://b.example/")]);
    let same = profile(vec![folder("Dev", vec![url("A", "https://a.example/")]), url("B", "https://b.example/")]);
    assert!(mirror_plan(&source, &same).identical);
    let target = profile(vec![url("B renommé", "https://b.example/"), folder("Vieux", vec![]), url("x", "opera://x")]);
    let plan = mirror_plan(&source, &target);
    assert!(!plan.identical);
    assert_eq!((plan.to_add.len(), plan.to_remove.len(), plan.unchanged, plan.non_web_to_remove), (2, 1, 0, 1));
    assert_eq!((plan.folders_to_add, plan.folders_to_remove), (1, 1));
    // Même contenu, autre ordre : pas identique, mais rien à ajouter ni retirer.
    let shuffled = profile(vec![url("B", "https://b.example/"), folder("Dev", vec![url("A", "https://a.example/")])]);
    let plan = mirror_plan(&source, &shuffled);
    assert!(!plan.identical && plan.to_add.is_empty() && plan.to_remove.is_empty());
}
