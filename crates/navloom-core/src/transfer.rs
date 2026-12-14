//! Transfert d'onglets : préparer les fenêtres à créer (sans toucher à rien), les ouvrir dans
//! la cible, puis, sur demande seulement, fermer les originaux.

use std::collections::{BTreeMap, HashSet};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::browsers::{Browser, KNOWN};
use crate::tabs::{self, Status, Tab, Window};

/// Les onglets cochés d'une fenêtre : `window.tabs` ne contient qu'eux.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub browser_id: String,
    pub window: Window,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub sources: Vec<Source>,
    pub target_id: String,
    /// Tout regrouper dans une fenêtre (une seconde, privée, si besoin).
    pub single_window: bool,
    /// Une fenêtre par espace de travail (ignoré avec `single_window`).
    pub window_per_workspace: bool,
    pub keep_private: bool,
    pub close_originals: bool,
}

/// Un onglet d'origine.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub browser_id: String,
    pub window_id: String,
    pub tab_id: Option<String>,
    /// L'onglet n'est fermé que s'il affiche encore cette page.
    pub url: String,
    pub can_close: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlannedWindow {
    pub is_private: bool,
    pub tabs: Vec<Origin>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub windows: Vec<PlannedWindow>,
    /// Pages internes (chrome://, vivaldi://…) : propres à chaque navigateur.
    pub skipped_internal: usize,
    pub skipped_same_browser: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CloseSummary {
    pub closed: usize,
    /// L'onglet affiche une autre page qu'à la lecture : laissé ouvert.
    pub changed: usize,
    /// Onglet introuvable ou refusé par le navigateur.
    pub failed: usize,
    /// Copie non retrouvée dans la cible : original gardé.
    pub unconfirmed: usize,
    /// Autre espace d'Opera : le navigateur refuse de fermer.
    pub other_space: usize,
}

#[derive(Debug, Serialize)]
pub struct Failure {
    pub status: Status,
    pub detail: Option<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub browser_name: &'static str,
    pub opened_tabs: usize,
    pub opened_windows: usize,
    pub skipped: usize,
    pub errors: Vec<Failure>,
    pub closing: Option<CloseSummary>,
}

fn browser(id: &str) -> Option<&'static Browser> {
    KNOWN.iter().find(|b| b.id == id)
}

/// Seules les pages web passent d'un navigateur à l'autre.
pub fn is_transferable(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("http://") || url.starts_with("https://")
}

/// Les onglets d'une fenêtre : un seul groupe, ou un par espace (dans l'ordre des espaces).
fn groups<'a>(tabs: Vec<&'a Tab>, window: &Window, split: bool) -> Vec<Vec<&'a Tab>> {
    if !split || window.workspaces.is_empty() {
        return vec![tabs];
    }
    let mut groups: Vec<Vec<&Tab>> = window
        .workspaces
        .iter()
        .map(|s| tabs.iter().copied().filter(|t| t.workspace_id.as_ref() == Some(&s.id)).collect())
        .collect();
    let known: HashSet<&String> = window.workspaces.iter().map(|s| &s.id).collect();
    groups.push(tabs.into_iter().filter(|t| !t.workspace_id.as_ref().is_some_and(|id| known.contains(id))).collect());
    groups.retain(|g| !g.is_empty());
    groups
}

pub fn plan(request: &Request) -> Plan {
    let mut plan = Plan::default();
    for source in &request.sources {
        let all = &source.window.tabs;
        if source.browser_id == request.target_id {
            plan.skipped_same_browser += all.len();
            continue;
        }
        let web: Vec<&Tab> = all.iter().filter(|t| is_transferable(&t.url)).collect();
        plan.skipped_internal += all.len() - web.len();
        if web.is_empty() {
            continue;
        }
        let is_private = request.keep_private && source.window.is_private;
        let split = request.window_per_workspace && !request.single_window;
        for group in groups(web, &source.window, split) {
            let origins: Vec<Origin> = group
                .into_iter()
                .map(|t| Origin {
                    browser_id: source.browser_id.clone(),
                    window_id: source.window.id.clone(),
                    tab_id: t.id.clone(),
                    url: t.url.clone(),
                    can_close: t.can_close,
                })
                .collect();
            let existing = if request.single_window {
                plan.windows.iter_mut().find(|w| w.is_private == is_private)
            } else {
                None
            };
            match existing {
                Some(window) => window.tabs.extend(origins),
                None => plan.windows.push(PlannedWindow { is_private, tabs: origins }),
            }
        }
    }
    plan
}

/// Chaîne AppleScript : barres obliques inverses, guillemets et retours à la ligne neutralisés.
pub fn quoted(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r");
    format!("\"{escaped}\"")
}

/// Étape 1 : créer une fenêtre vide et renvoyer son identifiant.
pub fn create_window_script(bundle_id: &str, is_private: bool) -> String {
    let properties = if is_private { " with properties {mode:\"incognito\"}" } else { "" };
    format!(
        "tell application id {}\n    set w to make new window{properties}\n    return (id of w) as text\nend tell",
        quoted(bundle_id)
    )
}

/// Étape 2 : remplir la fenêtre créée, la première URL au premier plan.
pub fn fill_window_script(bundle_id: &str, window_id: i64, urls: &[&str]) -> String {
    let mut lines = vec![format!("tell application id {}", quoted(bundle_id)), format!("    set w to window id {window_id}")];
    if let Some((first, rest)) = urls.split_first() {
        lines.push(format!("    set URL of active tab of w to {}", quoted(first)));
        for url in rest {
            lines.push(format!("    make new tab at end of tabs of w with properties {{URL:{}}}", quoted(url)));
        }
    }
    lines.push("    set active tab index of w to 1".into());
    lines.push("end tell".into());
    lines.join("\n")
}

/// Ferme chaque onglet seulement s'il affiche encore la même page. Renvoie « fermés,changés,échecs ».
pub fn close_script(bundle_id: &str, targets: &[(i64, i64, &str)]) -> String {
    let mut lines = vec![
        format!("tell application id {}", quoted(bundle_id)),
        "    set closedCount to 0".into(),
        "    set changedCount to 0".into(),
        "    set failedCount to 0".into(),
    ];
    for (window_id, tab_id, url) in targets {
        lines.push(format!(
            "    try\n        set t to tab id {tab_id} of window id {window_id}\n        if (URL of t) is {} then\n            close t\n            set closedCount to closedCount + 1\n        else\n            set changedCount to changedCount + 1\n        end if\n    on error\n        set failedCount to failedCount + 1\n    end try",
            quoted(url)
        ));
    }
    lines.push("    return (closedCount as text) & \",\" & (changedCount as text) & \",\" & (failedCount as text)".into());
    lines.push("end tell".into());
    lines.join("\n")
}

pub fn parse_close_result(text: &str) -> Option<(usize, usize, usize)> {
    let parts: Vec<usize> = text.trim().split(',').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match parts[..] {
        [a, b, c] => Some((a, b, c)),
        _ => None,
    }
}

fn apple_script(source: &str) -> Result<String, Failure> {
    let failure = |detail: String| Failure { status: tabs::status_from_error(&detail), detail: Some(detail) };
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", source])
        .output()
        .map_err(|e| failure(e.to_string()))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(failure(String::from_utf8_lossy(&output.stderr).trim().to_string()))
    }
}

/// `open` : lance ou relance une application sans la mettre au premier plan.
fn open(args: &[&str]) -> Result<(), Failure> {
    let failed = |detail: String| Failure { status: Status::Failed, detail: Some(detail) };
    let output = Command::new("/usr/bin/open").arg("-g").args(args).output().map_err(|e| failed(e.to_string()))?;
    output.status.success().then_some(()).ok_or_else(|| failed(String::from_utf8_lossy(&output.stderr).trim().to_string()))
}

fn is_running(target: &Browser) -> bool {
    tabs::running_browsers().is_ok_and(|open| open.iter().any(|b| b.id == target.id))
}

/// Lance le navigateur s'il est fermé et attend qu'il soit prêt (15 secondes environ).
fn launch_if_needed(target: &Browser) -> bool {
    if is_running(target) {
        return true;
    }
    if open(&["-b", target.bundle_id]).is_err() {
        return false;
    }
    for _ in 0..30 {
        sleep(Duration::from_millis(500));
        if is_running(target) {
            // Laisse le navigateur ouvrir sa première fenêtre avant de lui parler.
            sleep(Duration::from_millis(1500));
            return true;
        }
    }
    false
}

/// Par AppleScript si le navigateur sait créer une fenêtre, sinon en ligne de commande (Opera
/// répond -10000 à `make new window`). Une fois la fenêtre créée, pas de second essai : on ne
/// veut pas de fenêtre en double.
fn open_window(window: &PlannedWindow, target: &Browser, can_script: &mut bool) -> Result<(), Failure> {
    let urls: Vec<&str> = window.tabs.iter().map(|t| t.url.as_str()).collect();
    if *can_script {
        match apple_script(&create_window_script(target.bundle_id, window.is_private)) {
            Ok(id) => {
                let id = id.parse().map_err(|_| Failure { status: Status::Failed, detail: Some(id.clone()) })?;
                return apple_script(&fill_window_script(target.bundle_id, id, &urls)).map(|_| ());
            }
            Err(e) if e.status == Status::PermissionDenied => return Err(e),
            Err(_) => *can_script = false,
        }
    }
    // `-n` : sans lui, macOS active l'instance ouverte et les arguments sont perdus.
    let switch = if window.is_private { "--incognito" } else { "--new-window" };
    let mut args = vec!["-n", "-b", target.bundle_id, "--args", switch];
    args.extend(&urls);
    open(&args)?;
    // Laisse l'instance de passage transmettre les URL à la fenêtre principale.
    sleep(Duration::from_secs(1));
    Ok(())
}

/// Ferme les originaux dont la copie est vraiment ouverte dans la cible (vérifié en la relisant).
fn close_originals(origins: Vec<Origin>, target: &Browser) -> CloseSummary {
    let mut summary = CloseSummary::default();
    sleep(Duration::from_secs(1));
    let target_urls: HashSet<String> = tabs::read_live(target)
        .map(|windows| windows.into_iter().flat_map(|w| w.tabs).map(|t| t.url).collect())
        .unwrap_or_default();

    let mut by_browser: BTreeMap<String, Vec<Origin>> = BTreeMap::new();
    for origin in origins {
        if !origin.can_close {
            summary.other_space += 1;
        } else if !target_urls.contains(&origin.url) {
            summary.unconfirmed += 1;
        } else {
            by_browser.entry(origin.browser_id.clone()).or_default().push(origin);
        }
    }

    for (id, group) in by_browser {
        // Des nombres seulement : rien d'autre n'entre dans le script.
        let targets: Vec<(i64, i64, &str)> = group
            .iter()
            .filter_map(|o| Some((o.window_id.parse().ok()?, o.tab_id.as_ref()?.parse().ok()?, o.url.as_str())))
            .collect();
        summary.failed += group.len() - targets.len();
        if targets.is_empty() {
            continue;
        }
        let result = browser(&id)
            .and_then(|b| apple_script(&close_script(b.bundle_id, &targets)).ok())
            .and_then(|out| parse_close_result(&out));
        match result {
            Some((closed, changed, failed)) => {
                summary.closed += closed;
                summary.changed += changed;
                summary.failed += failed;
            }
            None => summary.failed += targets.len(),
        }
    }
    summary
}

/// Ouvre les fenêtres prévues ; `progress` reçoit le nombre de fenêtres traitées.
pub fn run(request: &Request, progress: impl Fn(usize)) -> Result<Summary, String> {
    let target = browser(&request.target_id).ok_or("navigateur inconnu")?;
    let plan = plan(request);
    let mut summary = Summary {
        browser_name: target.name,
        skipped: plan.skipped_internal + plan.skipped_same_browser,
        ..Default::default()
    };
    // Onglets d'origine des fenêtres ouvertes avec succès : les seuls qu'on peut fermer.
    let mut transferred = Vec::new();

    if !launch_if_needed(target) {
        summary.errors.push(Failure { status: Status::NotRunning, detail: None });
        return Ok(summary);
    }
    let mut can_script = true;
    for (done, window) in plan.windows.into_iter().enumerate() {
        match open_window(&window, target, &mut can_script) {
            Ok(()) => {
                summary.opened_windows += 1;
                summary.opened_tabs += window.tabs.len();
                transferred.extend(window.tabs);
            }
            Err(e) => {
                let denied = e.status == Status::PermissionDenied;
                summary.errors.push(e);
                if denied {
                    break;
                }
            }
        }
        progress(done + 1);
    }
    if request.close_originals && !transferred.is_empty() {
        summary.closing = Some(close_originals(transferred, target));
    }
    Ok(summary)
}
