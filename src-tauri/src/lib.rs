//! Commandes Tauri : de simples relais vers `navloom-core`.

use navloom_core::tabs::{self, BrowserTabs};
use navloom_core::transfer::{self, Plan, Request, Summary};
use serde::Serialize;
use tauri::ipc::Channel;

#[derive(Serialize)]
struct Target {
    id: &'static str,
    name: &'static str,
}

/// Exécute un travail bloquant (fichiers, `osascript`) hors du fil de l'interface.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ferry_read() -> Result<Vec<BrowserTabs>, String> {
    background(tabs::read_all).await
}

#[tauri::command]
async fn ferry_targets() -> Result<Vec<Target>, String> {
    background(|| Ok(tabs::installed_browsers()?.into_iter().map(|b| Target { id: b.id, name: b.name }).collect())).await
}

/// Aperçu : ne touche à aucun navigateur.
#[tauri::command]
fn ferry_plan(request: Request) -> Plan {
    transfer::plan(&request)
}

#[tauri::command]
async fn ferry_transfer(request: Request, on_progress: Channel<usize>) -> Result<Summary, String> {
    background(move || {
        transfer::run(&request, |done| {
            // Une progression perdue n'empêche pas le transfert.
            let _ = on_progress.send(done);
        })
    })
    .await
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ferry_read, ferry_targets, ferry_plan, ferry_transfer])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Navloom");
}
