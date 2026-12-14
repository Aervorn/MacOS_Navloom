//! Fusion de la lecture en direct (AppleScript) et des fichiers de session.
//!
//! - AppleScript est la source principale : à jour, et seul à voir la navigation privée.
//! - La session ajoute le profil de chaque fenêtre et l'espace de chaque onglet. Chez Opera,
//!   AppleScript ne voit qu'un espace : les autres viennent du fichier.

use std::collections::{HashMap, HashSet};

use crate::session::{self, SessionWindow};
use crate::tabs::{Tab, Window};
use crate::workspaces::{self, ProfileWorkspaces, Style, OPERA_KEY, VIVALDI_DEFAULT};

pub struct ProfileSession {
    pub profile_name: String,
    pub windows: Vec<SessionWindow>,
    pub workspaces: Option<ProfileWorkspaces>,
}

pub fn merge(live: Vec<Window>, sessions: &[ProfileSession]) -> Vec<Window> {
    // Le nom du profil n'apporte rien quand le navigateur n'en a qu'un.
    let show_profile = sessions.len() > 1;

    live.into_iter()
        .map(|mut window| {
            let found = sessions.iter().find_map(|s| {
                let w = s.windows.iter().find(|w| w.id.to_string() == window.id)?;
                Some((s, w))
            });
            let Some((profile, session_window)) = found else { return window };
            if show_profile {
                window.profile_name = Some(profile.profile_name.clone());
            }
            let Some(spaces) = &profile.workspaces else { return window };

            match spaces.style {
                Style::Opera => {
                    if session_window.tabs.iter().all(|t| workspaces::of_tab(t, Style::Opera).is_none()) {
                        return window;
                    }
                    window.workspaces = spaces.list.clone();
                    window.active_workspace_id = session::text(session_window.extra.get(OPERA_KEY));
                    window.tabs = opera_tabs(&window, session_window);
                }
                Style::Vivaldi => {
                    let (tabs, active) = vivaldi_tabs(&window, session_window);
                    // Tout dans l'espace par défaut : pas la peine d'afficher des intertitres.
                    if tabs.iter().any(|t| t.workspace_id.as_deref() != Some(VIVALDI_DEFAULT)) {
                        window.workspaces = spaces.list.clone();
                        window.active_workspace_id = active;
                        window.tabs = tabs;
                    }
                }
            }
            window
        })
        .collect()
}

/// Onglets de tous les espaces d'après la session, complétés par ceux qu'AppleScript voit mais
/// que le navigateur n'a pas encore écrits.
fn opera_tabs(live: &Window, session_window: &SessionWindow) -> Vec<Tab> {
    let space = |t: &session::SessionTab| workspaces::of_tab(t, Style::Opera);
    // Les seuls onglets qu'Opera accepte de fermer.
    let live_urls: HashSet<&str> = live.tabs.iter().map(|t| t.url.as_str()).collect();

    let mut tabs: Vec<(i32, Tab)> = session_window
        .tabs
        .iter()
        .map(|t| {
            let workspace_id = space(t);
            let active = workspace_id == live.active_workspace_id && Some(t.index) == session_window.selected;
            let tab = Tab {
                id: Some(t.id.to_string()),
                title: t.title.clone(),
                url: t.url.clone(),
                active,
                can_close: live_urls.contains(t.url.as_str()),
                workspace_id,
            };
            (t.index, tab)
        })
        .collect();

    let mut session_urls: HashMap<&str, Option<String>> = HashMap::new();
    for t in &session_window.tabs {
        session_urls.entry(t.url.as_str()).or_insert_with(|| space(t));
    }
    // L'espace qu'AppleScript lit : celui de la plupart des onglets reconnus.
    let mut seen: HashMap<&String, usize> = HashMap::new();
    for t in &live.tabs {
        if let Some(Some(id)) = session_urls.get(t.url.as_str()) {
            *seen.entry(id).or_default() += 1;
        }
    }
    let live_space = seen.into_iter().max_by_key(|(_, count)| *count).map(|(id, _)| id.clone());
    let next = tabs.iter().filter(|(_, t)| t.workspace_id == live_space).map(|(i, _)| *i).max().unwrap_or(-1) + 1;
    let fresh = live.tabs.iter().filter(|t| !session_urls.contains_key(t.url.as_str()));
    for (position, t) in (next..).zip(fresh) {
        tabs.push((position, Tab { workspace_id: live_space.clone(), active: false, can_close: true, ..t.clone() }));
    }

    tabs.sort_by(|a, b| (&a.1.workspace_id, a.0).cmp(&(&b.1.workspace_id, b.0)));
    tabs.into_iter().map(|(_, t)| t).collect()
}

/// Les onglets d'AppleScript (tous les espaces), chacun rangé dans l'espace que lui donne la
/// session. Retourne aussi l'espace affiché : celui de l'onglet au premier plan.
fn vivaldi_tabs(live: &Window, session_window: &SessionWindow) -> (Vec<Tab>, Option<String>) {
    let spaces: Vec<Option<String>> =
        session_window.tabs.iter().map(|t| workspaces::of_tab(t, Style::Vivaldi)).collect();
    // Même nombre d'onglets : association dans l'ordre (une URL qui vient de changer reste
    // reconnue). Sinon, association par URL.
    let placed: Vec<Option<String>> = if live.tabs.len() == spaces.len() {
        spaces
    } else {
        let mut by_url: HashMap<&str, &Option<String>> = HashMap::new();
        for (t, space) in session_window.tabs.iter().zip(&spaces) {
            by_url.entry(t.url.as_str()).or_insert(space);
        }
        live.tabs.iter().map(|t| by_url.get(t.url.as_str()).and_then(|s| (*s).clone())).collect()
    };

    let active = live.tabs.iter().position(|t| t.active).and_then(|i| placed[i].clone());
    let fallback = active.clone().unwrap_or_else(|| VIVALDI_DEFAULT.to_string());
    let tabs = live
        .tabs
        .iter()
        .zip(placed)
        .map(|(t, space)| Tab { workspace_id: Some(space.unwrap_or_else(|| fallback.clone())), ..t.clone() })
        .collect();
    (tabs, active)
}
