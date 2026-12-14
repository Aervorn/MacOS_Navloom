//! Lecture (seule) des onglets ouverts, par Apple Events via `osascript` (JavaScript pour
//! l'automatisation). L'appel est un processus à part : il ne bloque pas l'interface.
//! macOS attribue la demande d'autorisation à l'app qui lance `osascript`.

use std::collections::HashMap;
use std::process::Command;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::browsers::{Browser, KNOWN};
use crate::merge::{self, ProfileSession};
use crate::workspaces::Workspace;
use crate::{profiles, session, workspaces};

/// Identifiants (bundle ID) passés en arguments → ceux des applications ouvertes.
/// `running()` ne lance pas l'application et ne demande aucune autorisation.
const RUNNING_SCRIPT: &str = r#"
function run(argv) {
  return JSON.stringify(argv.filter(function (id) {
    try { return Application(id).running(); } catch (e) { return false; }
  }));
}
"#;

const INSTALLED_SCRIPT: &str = r#"
ObjC.import("AppKit");
function run(argv) {
  return JSON.stringify(argv.filter(function (id) {
    return !$.NSWorkspace.sharedWorkspace.URLForApplicationWithBundleIdentifier(id).isNil();
  }));
}
"#;

/// L'icône de chaque application installée, telle que le Finder la montre, en PNG (base64).
const ICON_SCRIPT: &str = r#"
ObjC.import("AppKit");
function run(argv) {
  var workspace = $.NSWorkspace.sharedWorkspace, found = {};
  argv.forEach(function (id) {
    var url = workspace.URLForApplicationWithBundleIdentifier(id);
    if (url.isNil()) return;
    var reps = $.NSBitmapImageRep.imageRepsWithData(workspace.iconForFile(url.path).TIFFRepresentation);
    var best = null;
    for (var i = 0; i < reps.count; i++) {
      var rep = reps.objectAtIndex(i);
      // La plus petite taille suffisante pour un écran Retina.
      if (rep.pixelsWide >= 32 && (best === null || rep.pixelsWide < best.pixelsWide)) best = rep;
    }
    if (best === null) return;
    var png = best.representationUsingTypeProperties(4, $.NSDictionary.dictionary);
    found[id] = ObjC.unwrap(png.base64EncodedStringWithOptions(0));
  });
  return JSON.stringify(found);
}
"#;

/// Une requête par propriété (et non par onglet) : rapide même avec des centaines d'onglets.
const READ_SCRIPT: &str = r#"
function run(argv) {
  var w = Application(argv[0]).windows;
  var modes = [];
  try { modes = w.mode(); } catch (e) {}
  return JSON.stringify({
    ids: w.id(), modes: modes, active: w.activeTabIndex(),
    urls: w.tabs.url(), titles: w.tabs.title(), tabIds: w.tabs.id()
  });
}
"#;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: Option<String>,
    pub title: String,
    pub url: String,
    pub active: bool,
    /// Faux pour un onglet d'un autre espace d'Opera : copiable, mais impossible à fermer.
    pub can_close: bool,
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub id: String,
    pub is_private: bool,
    pub tabs: Vec<Tab>,
    /// Connu seulement quand le navigateur a plusieurs profils.
    pub profile_name: Option<String>,
    pub workspaces: Vec<Workspace>,
    pub active_workspace_id: Option<String>,
}

/// Code renvoyé à l'interface, qui le traduit.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ok,
    PermissionDenied,
    NotRunning,
    Failed,
}

#[derive(Debug, Serialize)]
pub struct BrowserTabs {
    pub id: &'static str,
    pub name: &'static str,
    pub status: Status,
    /// Message d'origine d'`osascript`, pour le diagnostic.
    pub detail: Option<String>,
    /// Durée de la lecture, en millisecondes.
    pub ms: u64,
    pub windows: Vec<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    ids: Vec<Value>,
    #[serde(default)]
    modes: Vec<Value>,
    #[serde(default)]
    active: Vec<Value>,
    urls: Vec<Vec<Value>>,
    titles: Vec<Vec<Value>>,
    tab_ids: Vec<Vec<Value>>,
}

/// Les identifiants arrivent en texte ou en nombre selon le navigateur.
fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Transforme la sortie de `READ_SCRIPT` en fenêtres. Les fenêtres sans onglet sont ignorées.
pub fn parse(json: &str) -> Result<Vec<Window>, serde_json::Error> {
    let raw: Raw = serde_json::from_str(json)?;
    let windows = raw.urls.iter().enumerate().filter_map(|(w, urls)| {
        let active = raw.active.get(w).and_then(Value::as_u64).unwrap_or(0);
        let tabs: Vec<Tab> = urls
            .iter()
            .enumerate()
            .map(|(t, url)| Tab {
                id: text(raw.tab_ids.get(w).and_then(|ids| ids.get(t))),
                title: text(raw.titles.get(w).and_then(|titles| titles.get(t))).unwrap_or_default(),
                url: text(Some(url)).unwrap_or_default(),
                active: active == t as u64 + 1,
                can_close: true,
                workspace_id: None,
            })
            .collect();
        (!tabs.is_empty()).then(|| Window {
            id: text(raw.ids.get(w)).unwrap_or_default(),
            is_private: raw.modes.get(w).and_then(Value::as_str) == Some("incognito"),
            tabs,
            profile_name: None,
            workspaces: Vec::new(),
            active_workspace_id: None,
        })
    });
    Ok(windows.collect())
}

/// Traduit les codes d'erreur Apple Events présents à la fin du message d'`osascript`.
pub fn status_from_error(stderr: &str) -> Status {
    let has = |code: &str| stderr.contains(&format!("({code})"));
    if has("-1743") || has("-1744") {
        Status::PermissionDenied
    } else if has("-600") || has("-609") {
        Status::NotRunning
    } else {
        Status::Failed
    }
}

fn osascript(script: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", script])
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Navigateurs connus actuellement ouverts, dans l'ordre de `KNOWN`.
pub fn running_browsers() -> Result<Vec<&'static Browser>, String> {
    let ids: Vec<&str> = KNOWN.iter().map(|b| b.bundle_id).collect();
    let open: Vec<String> =
        serde_json::from_str(&osascript(RUNNING_SCRIPT, &ids)?).map_err(|e| e.to_string())?;
    Ok(KNOWN.iter().filter(|b| open.iter().any(|id| id == b.bundle_id)).collect())
}

/// Ce qu'AppleScript voit maintenant, sans les fichiers de session.
pub fn read_live(browser: &Browser) -> Result<Vec<Window>, String> {
    parse(&osascript(READ_SCRIPT, &[browser.bundle_id])?).map_err(|e| e.to_string())
}

/// Navigateurs installés : les cibles possibles d'un transfert (lancées au besoin).
pub fn installed_browsers() -> Result<Vec<&'static Browser>, String> {
    let ids: Vec<&str> = KNOWN.iter().map(|b| b.bundle_id).collect();
    let found: Vec<String> =
        serde_json::from_str(&osascript(INSTALLED_SCRIPT, &ids)?).map_err(|e| e.to_string())?;
    Ok(KNOWN.iter().filter(|b| found.iter().any(|id| id == b.bundle_id)).collect())
}

/// Identifiant du navigateur → image `data:`.
pub fn browser_icons() -> Result<HashMap<&'static str, String>, String> {
    let ids: Vec<&str> = KNOWN.iter().map(|b| b.bundle_id).collect();
    let found: HashMap<String, String> =
        serde_json::from_str(&osascript(ICON_SCRIPT, &ids)?).map_err(|e| e.to_string())?;
    Ok(KNOWN
        .iter()
        .filter_map(|b| Some((b.id, format!("data:image/png;base64,{}", found.get(b.bundle_id)?))))
        .collect())
}

fn read(browser: &'static Browser) -> BrowserTabs {
    let start = Instant::now();
    let (status, detail, windows) = match osascript(READ_SCRIPT, &[browser.bundle_id]) {
        Ok(json) => match parse(&json) {
            Ok(windows) => (Status::Ok, None, merge::merge(windows, &sessions(browser))),
            Err(e) => (Status::Failed, Some(e.to_string()), Vec::new()),
        },
        Err(e) => (status_from_error(&e), Some(e), Vec::new()),
    };
    BrowserTabs {
        id: browser.id,
        name: browser.name,
        status,
        detail,
        ms: start.elapsed().as_millis() as u64,
        windows,
    }
}

/// Fichier de session et espaces de chaque profil. Un fichier illisible est simplement ignoré.
fn sessions(browser: &Browser) -> Vec<ProfileSession> {
    profiles::all(browser)
        .into_iter()
        .filter_map(|profile| {
            let data = std::fs::read(session::latest_file(&profile.directory)?).ok()?;
            Some(ProfileSession {
                windows: session::parse(&data),
                workspaces: workspaces::load(&profile.directory),
                profile_name: profile.name,
            })
        })
        .collect()
}

/// Lit tous les navigateurs ouverts, en parallèle.
pub fn read_all() -> Result<Vec<BrowserTabs>, String> {
    let browsers = running_browsers()?;
    std::thread::scope(|scope| {
        let handles: Vec<_> = browsers.into_iter().map(|b| scope.spawn(move || read(b))).collect();
        handles.into_iter().map(|h| h.join().map_err(|_| "thread".to_string())).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"ids":[1662000001,"42"],"modes":["normal","incognito"],"active":[2,1],
        "urls":[["https://a.example","https://b.example"],["https://c.example"]],
        "titles":[["A",null],["C"]],"tabIds":[[7,8],["9"]]}"#;

    #[test]
    fn reads_windows_and_tabs() {
        let windows = parse(SAMPLE).unwrap();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].id, "1662000001");
        assert!(!windows[0].is_private && windows[1].is_private);
        assert_eq!(windows[0].tabs[1].title, "");
        assert!(windows[0].tabs[1].active && !windows[0].tabs[0].active);
        assert_eq!(windows[1].tabs[0].id.as_deref(), Some("9"));
    }

    #[test]
    fn works_without_modes_and_skips_empty_windows() {
        let json = r#"{"ids":[1,2],"urls":[[],["https://a.example"]],"titles":[[],["A"]],"tabIds":[[],[1]]}"#;
        let windows = parse(json).unwrap();
        assert_eq!(windows.len(), 1);
        assert!(!windows[0].is_private);
    }

    #[test]
    fn classifies_errors() {
        assert_eq!(status_from_error("execution error: Error: Not authorized (-1743)"), Status::PermissionDenied);
        assert_eq!(status_from_error("execution error: Error: (-600)"), Status::NotRunning);
        assert_eq!(status_from_error("execution error: Error: (-10000)"), Status::Failed);
    }
}
