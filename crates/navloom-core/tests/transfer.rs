//! Préparation d'un transfert et scripts, sans toucher à aucun navigateur.

use navloom_core::transfer::{self, Request};
use serde_json::{json, Value};

fn tab(url: &str, space: Option<&str>, can_close: bool) -> Value {
    json!({"id": "1", "title": url, "url": url, "active": false, "canClose": can_close, "workspaceId": space})
}

fn source(browser: &str, private: bool, tabs: Vec<Value>, spaces: &[&str]) -> Value {
    let spaces: Vec<Value> = spaces.iter().map(|id| json!({"id": id, "name": id, "emoji": null, "position": 1})).collect();
    json!({"browserId": browser, "window": {"id": "7", "isPrivate": private, "tabs": tabs,
        "profileName": null, "workspaces": spaces, "activeWorkspaceId": null}})
}

fn request(sources: Vec<Value>, single: bool, per_space: bool, keep_private: bool) -> Request {
    serde_json::from_value(json!({"sources": sources, "targetId": "vivaldi", "singleWindow": single,
        "windowPerWorkspace": per_space, "keepPrivate": keep_private, "closeOriginals": false}))
    .unwrap()
}

fn urls(plan: &transfer::Plan) -> Vec<Vec<&str>> {
    plan.windows.iter().map(|w| w.tabs.iter().map(|t| t.url.as_str()).collect()).collect()
}

#[test]
fn skips_internal_pages_and_the_target_browser() {
    let plan = transfer::plan(&request(
        vec![
            source("opera", false, vec![tab("https://a.example", None, true), tab("chrome://settings", None, true)], &[]),
            source("vivaldi", false, vec![tab("https://b.example", None, true)], &[]),
        ],
        false,
        false,
        true,
    ));
    assert_eq!(urls(&plan), [["https://a.example"]]);
    assert_eq!((plan.skipped_internal, plan.skipped_same_browser), (1, 1));
}

#[test]
fn one_window_per_workspace_or_a_single_one() {
    let sources = || {
        vec![
            source("opera", false, vec![tab("https://b.example", Some("1"), false), tab("https://a.example", Some("0"), true)], &["0", "1"]),
            source("opera", true, vec![tab("https://p.example", None, true)], &[]),
        ]
    };
    let split = transfer::plan(&request(sources(), false, true, true));
    assert_eq!(urls(&split), [vec!["https://a.example"], vec!["https://b.example"], vec!["https://p.example"]]);
    assert!(split.windows[2].is_private && !split.windows[1].tabs[0].can_close);
    // Une seule fenêtre : les onglets privés gardent la leur, sauf si on abandonne le mode privé.
    assert_eq!(transfer::plan(&request(sources(), true, true, true)).windows.len(), 2);
    assert_eq!(transfer::plan(&request(sources(), true, true, false)).windows.len(), 1);
}

#[test]
fn scripts_neutralise_quotes() {
    assert_eq!(transfer::quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    let fill = transfer::fill_window_script("com.example.B", 12, &["https://a.example", "https://x.example/\"q"]);
    assert!(fill.contains("set URL of active tab of w to \"https://a.example\""));
    assert!(fill.contains(r#"with properties {URL:"https://x.example/\"q"}"#));
    assert!(transfer::create_window_script("x", true).contains("incognito"));
    assert!(transfer::close_script("x", &[(3, 4, "https://a.example")]).contains("tab id 4 of window id 3"));
    assert_eq!(transfer::parse_close_result("2,1,0\n"), Some((2, 1, 0)));
    assert_eq!(transfer::parse_close_result("x"), None);
}
