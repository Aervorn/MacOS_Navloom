//! Commandes Tauri : de simples relais vers `navloom-core`.

use navloom_core::tabs::{self, BrowserTabs};

#[tauri::command]
async fn ferry_read() -> Result<Vec<BrowserTabs>, String> {
    tauri::async_runtime::spawn_blocking(tabs::read_all)
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ferry_read])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Navloom");
}
