//! Repris de `FerryTests.swift` : fichier SNSS fabriqué à la main, espaces et fusion.

use navloom_core::merge::{merge, ProfileSession};
use navloom_core::session::{self, parse};
use navloom_core::tabs::{self, Window};
use navloom_core::workspaces::{self, Style, VIVALDI_DEFAULT};

struct Snss(Vec<u8>);

fn le(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn padded(mut data: Vec<u8>) -> Vec<u8> {
    while data.len() % 4 != 0 {
        data.push(0);
    }
    data
}

fn bytes(raw: &[u8]) -> Vec<u8> {
    padded([le(raw.len() as i32), raw.to_vec()].concat())
}

fn string16(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let raw: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
    padded([le(units.len() as i32), raw].concat())
}

impl Snss {
    fn new() -> Self {
        Snss([b"SNSS".to_vec(), le(3)].concat())
    }

    fn record(&mut self, id: u8, payload: Vec<u8>) {
        self.0.extend((payload.len() as u16 + 1).to_le_bytes());
        self.0.push(id);
        self.0.extend(payload);
    }

    fn pickle(&mut self, id: u8, body: Vec<u8>) {
        self.record(id, [le(body.len() as i32), body].concat());
    }

    fn navigation(&mut self, tab: i32, nav: i32, url: &str) {
        self.pickle(6, [le(tab), le(nav), bytes(url.as_bytes()), string16(url)].concat());
    }

    fn tab(&mut self, tab: i32, window: i32, index: i32, url: &str) {
        self.record(0, [le(window), le(tab)].concat());
        self.record(2, [le(tab), le(index)].concat());
        self.navigation(tab, 0, url);
    }

    fn extra(&mut self, id: u8, owner: i32, value: &str) {
        self.pickle(id, [le(owner), bytes(b"workspaces_state"), bytes(value.as_bytes())].concat());
    }

    fn vivaldi(&mut self, tab: i32, json: &str) {
        self.pickle(21, [le(tab), bytes(json.as_bytes())].concat());
    }
}

fn live(urls: &[&str], active: usize) -> Vec<Window> {
    let json = serde_json::json!({
        "ids": [100], "modes": ["normal"], "active": [active],
        "urls": [urls], "titles": [urls], "tabIds": [(1..=urls.len()).collect::<Vec<_>>()]
    });
    tabs::parse(&json.to_string()).unwrap()
}

const OPERA: &str = r#"{"ui":{"workspaces":{"config":{"emoji_icons":{"2":"🧪"},
  "names":{"0":"Home","1":"Network","2":"A étudier"},"order":["1","0","2"]}}}}"#;

fn opera_session() -> Vec<u8> {
    let mut s = Snss::new();
    s.tab(10, 100, 0, "https://a.example/");
    s.tab(11, 100, 1, "https://b.example/");
    s.tab(20, 100, 0, "https://c.example/");
    s.tab(30, 100, 0, "https://d.example/");
    for (tab, space) in [(10, "0"), (11, "0"), (20, "1"), (30, "2")] {
        s.extra(255, tab, space);
    }
    s.extra(254, 100, "1");
    s.record(8, [le(100), le(0)].concat());
    s.0
}

#[test]
fn opera_shows_every_workspace() {
    let session = ProfileSession {
        profile_name: "Default".into(),
        windows: parse(&opera_session()),
        workspaces: workspaces::parse(OPERA.as_bytes()),
    };
    let window = merge(live(&["https://a.example/", "https://b.example/", "https://new.example/"], 1), &[session]).remove(0);
    assert_eq!(window.workspaces.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["1", "0", "2"]);
    assert_eq!(window.active_workspace_id.as_deref(), Some("1"));
    assert_eq!(window.tabs.len(), 5);
    let home: Vec<&str> = window.tabs.iter().filter(|t| t.workspace_id.as_deref() == Some("0")).map(|t| t.url.as_str()).collect();
    assert_eq!(home, ["https://a.example/", "https://b.example/", "https://new.example/"]);
    assert_eq!(window.tabs.iter().find(|t| t.active).unwrap().url, "https://c.example/");
    assert!(!window.tabs.iter().find(|t| t.url == "https://d.example/").unwrap().can_close);
}

#[test]
fn session_replay() {
    let mut s = Snss::new();
    s.tab(1, 9, 0, "https://a.example/");
    s.navigation(1, 1, "https://a.example/2");
    s.record(7, [le(1), le(0)].concat());
    s.tab(2, 9, 1, "https://b.example/");
    s.record(16, [le(2), vec![0; 8]].concat());
    s.0.extend([0x40, 0x00, 6, 1, 2]); // commande tronquée
    let windows = parse(&s.0);
    let urls: Vec<&str> = windows[0].tabs.iter().map(|t| t.url.as_str()).collect();
    assert_eq!(urls, ["https://a.example/"]);
    assert!(parse(b"hello world").is_empty());
    assert_eq!(session::timestamp("Session_13436884803716912"), 13436884803716912);
}

const VIVALDI: &str = r#"{"vivaldi":{"workspaces":{"list":[{"id":1791027980791.0,"name":"Network"},{"name":"sans identifiant"}]}}}"#;

fn vivaldi_session(spaces: &[bool]) -> ProfileSession {
    let mut s = Snss::new();
    for (i, in_space) in spaces.iter().enumerate() {
        let id = i as i32 + 1;
        s.tab(id, 100, i as i32, &format!("https://{i}.example/"));
        if *in_space {
            s.vivaldi(id, r#"{"workspaceId":1.791027980791e+12}"#);
        }
    }
    ProfileSession { profile_name: "P".into(), windows: parse(&s.0), workspaces: workspaces::parse(VIVALDI.as_bytes()) }
}

#[test]
fn vivaldi_places_tabs_in_workspaces() {
    let parsed = workspaces::parse(VIVALDI.as_bytes()).unwrap();
    assert_eq!(parsed.style, Style::Vivaldi);
    assert_eq!(parsed.list.len(), 2);

    // L'URL du 2e onglet a changé depuis l'écriture : l'ordre suffit à le reconnaître.
    let window = merge(live(&["https://0.example/", "https://moved.example/"], 2), &[vivaldi_session(&[false, true])]).remove(0);
    let ids: Vec<&str> = window.tabs.iter().filter_map(|t| t.workspace_id.as_deref()).collect();
    assert_eq!(ids, [VIVALDI_DEFAULT, "1791027980791"]);
    assert_eq!(window.active_workspace_id.as_deref(), Some("1791027980791"));

    // Un onglet tout neuf rejoint l'espace affiché.
    let window = merge(live(&["https://0.example/", "https://1.example/", "https://new.example/"], 2), &[vivaldi_session(&[false, true])]).remove(0);
    assert_eq!(window.tabs[2].workspace_id.as_deref(), Some("1791027980791"));
}

#[test]
fn vivaldi_without_workspaces_has_no_headings() {
    let window = merge(live(&["https://0.example/", "https://1.example/"], 1), &[vivaldi_session(&[false, false])]).remove(0);
    assert!(window.workspaces.is_empty());
}

#[test]
fn profile_name_only_with_several_profiles() {
    let other = || ProfileSession { profile_name: "Q".into(), windows: vec![], workspaces: None };
    let one = merge(live(&["https://0.example/"], 1), &[vivaldi_session(&[false])]).remove(0);
    assert_eq!(one.profile_name, None);
    let two = merge(live(&["https://0.example/"], 1), &[vivaldi_session(&[false]), other()]).remove(0);
    assert_eq!(two.profile_name.as_deref(), Some("P"));
}
