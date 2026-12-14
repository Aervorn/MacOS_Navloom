//! Lecture (seule) d'un fichier de session Chromium (format « SNSS »).
//!
//! Le fichier est un journal : une en-tête (`SNSS` + version), puis des commandes (taille sur
//! 2 octets, identifiant sur 1 octet, données). L'état actuel s'obtient en rejouant tout le
//! fichier. Les fenêtres de navigation privée n'y sont jamais écrites. Les identifiants de
//! fenêtres sont les mêmes qu'en AppleScript : c'est ce qui permet la fusion.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Clé sous laquelle est rangé le bloc JSON de Vivaldi.
pub const VIVALDI_KEY: &str = "vivExtData";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionTab {
    pub id: i32,
    pub window_id: Option<i32>,
    /// Position dans la fenêtre (à partir de 0). Chez Opera, comptée dans chaque espace.
    pub index: i32,
    pub url: String,
    pub title: String,
    /// Données ajoutées par le navigateur, comme `workspaces_state` chez Opera.
    pub extra: HashMap<String, Vec<u8>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionWindow {
    pub id: i32,
    pub selected: Option<i32>,
    pub extra: HashMap<String, Vec<u8>>,
    pub tabs: Vec<SessionTab>,
}

/// Le fichier de session en cours d'un profil : `Sessions/Session_<horodatage>` le plus récent.
pub fn latest_file(profile: &Path) -> Option<PathBuf> {
    let folder = profile.join("Sessions");
    fs::read_dir(&folder)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("Session_"))
        .max_by_key(|n| timestamp(n))
        .map(|n| folder.join(n))
}

pub fn timestamp(name: &str) -> u64 {
    name.strip_prefix("Session_").and_then(|t| t.parse().ok()).unwrap_or(0)
}

/// Valeur texte d'une donnée ajoutée (« 1 » pour `workspaces_state`).
pub fn text(data: Option<&Vec<u8>>) -> Option<String> {
    let text = std::str::from_utf8(data?).ok()?;
    let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c.is_control());
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn int32(bytes: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?))
}

/// `base::Pickle` de Chromium : taille sur 4 octets, puis champs alignés sur 4 octets.
struct Pickle<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Pickle<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Pickle { bytes, position: 4 }
    }

    fn int(&mut self) -> Option<i32> {
        let value = int32(self.bytes, self.position)?;
        self.position += 4;
        Some(value)
    }

    /// Longueur, puis `length * unit` octets.
    fn slice(&mut self, unit: usize) -> Option<&'a [u8]> {
        let length = usize::try_from(self.int()?).ok()?.checked_mul(unit)?;
        let value = self.bytes.get(self.position..self.position.checked_add(length)?)?;
        self.position = (self.position + length + 3) & !3;
        Some(value)
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        self.slice(1)
    }

    fn string(&mut self) -> Option<String> {
        self.bytes().map(|b| String::from_utf8_lossy(b).into_owned())
    }

    fn string16(&mut self) -> Option<String> {
        let units: Vec<u16> = self.slice(2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&units))
    }
}

#[derive(Default)]
struct State {
    tabs: HashMap<i32, SessionTab>,
    windows: BTreeMap<i32, SessionWindow>,
    navigations: HashMap<i32, BTreeMap<i32, (String, String)>>,
    selected_navigation: HashMap<i32, i32>,
    closed_tabs: HashSet<i32>,
    closed_windows: HashSet<i32>,
}

impl State {
    fn tab(&mut self, id: i32) -> &mut SessionTab {
        self.tabs.entry(id).or_insert_with(|| SessionTab { id, ..Default::default() })
    }

    fn window(&mut self, id: i32) -> &mut SessionWindow {
        self.windows.entry(id).or_insert_with(|| SessionWindow { id, ..Default::default() })
    }

    /// Identifiants des commandes : voir `session_service_commands.cc` de Chromium.
    /// Une commande incomplète ou inconnue est ignorée.
    fn apply(&mut self, command: u8, data: &[u8]) -> Option<()> {
        match command {
            0 => {
                let (window, tab) = (int32(data, 0)?, int32(data, 4)?);
                self.tab(tab).window_id = Some(window);
                self.window(window);
            }
            2 => {
                let (tab, index) = (int32(data, 0)?, int32(data, 4)?);
                self.tab(tab).index = index;
            }
            6 => {
                let mut p = Pickle::new(data);
                let (tab, index) = (p.int()?, p.int()?);
                let entry = (p.string()?, p.string16()?);
                self.navigations.entry(tab).or_default().insert(index, entry);
            }
            7 => {
                let (tab, index) = (int32(data, 0)?, int32(data, 4)?);
                self.selected_navigation.insert(tab, index);
            }
            8 => {
                let (window, index) = (int32(data, 0)?, int32(data, 4)?);
                self.window(window).selected = Some(index);
            }
            16 => {
                self.closed_tabs.insert(int32(data, 0)?);
            }
            17 => {
                self.closed_windows.insert(int32(data, 0)?);
            }
            // Vivaldi : numéro d'onglet puis texte JSON. Chromium y met une date : pas de « { ».
            21 => {
                let mut p = Pickle::new(data);
                let tab = p.int()?;
                let json = p.bytes()?;
                if json.first() == Some(&b'{') {
                    self.tab(tab).extra.insert(VIVALDI_KEY.to_string(), json.to_vec());
                }
            }
            // Données ajoutées à une fenêtre (254) ou un onglet (255), chez Opera.
            254 | 255 => {
                let mut p = Pickle::new(data);
                let owner = p.int()?;
                let key = p.string()?;
                let value = p.bytes()?.to_vec();
                if command == 255 {
                    self.tab(owner).extra.insert(key, value);
                } else {
                    self.window(owner).extra.insert(key, value);
                }
            }
            _ => {}
        }
        Some(())
    }
}

/// Fenêtres ouvertes, triées par identifiant, avec leurs onglets triés par position.
pub fn parse(bytes: &[u8]) -> Vec<SessionWindow> {
    if bytes.len() < 8 || &bytes[..4] != b"SNSS" {
        return Vec::new();
    }
    let mut state = State::default();
    let mut position = 8;
    while position + 2 <= bytes.len() {
        let size = u16::from_le_bytes([bytes[position], bytes[position + 1]]) as usize;
        position += 2;
        // Une commande tronquée (fichier en cours d'écriture) arrête la lecture.
        if size == 0 || position + size > bytes.len() {
            break;
        }
        state.apply(bytes[position], &bytes[position + 1..position + size]);
        position += size;
    }

    let State { tabs, mut windows, navigations, selected_navigation, closed_tabs, closed_windows } = state;
    for (id, mut tab) in tabs {
        // Dernière page affichée de chaque onglet.
        if let Some(entries) = navigations.get(&id) {
            let chosen = selected_navigation
                .get(&id)
                .and_then(|i| entries.get(i))
                .or_else(|| entries.values().next_back());
            if let Some((url, title)) = chosen {
                tab.url = url.clone();
                tab.title = title.clone();
            }
        }
        let Some(window) = tab.window_id else { continue };
        if closed_tabs.contains(&id) || tab.url.is_empty() || closed_windows.contains(&window) {
            continue;
        }
        windows.entry(window).or_insert_with(|| SessionWindow { id: window, ..Default::default() }).tabs.push(tab);
    }

    windows
        .into_values()
        .filter(|w| !closed_windows.contains(&w.id) && !w.tabs.is_empty())
        .map(|mut w| {
            w.tabs.sort_by_key(|t| (t.index, t.id));
            w
        })
        .collect()
}
