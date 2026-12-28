#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use sitehako_core::Manager;
use std::sync::{Arc, Mutex};

type Shared = Arc<Mutex<Manager>>;

#[tauri::command]
async fn request(
    state: tauri::State<'_, Shared>,
    action: String,
    args: Vec<String>,
) -> Result<Vec<String>, String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        shared
            .lock()
            .map_err(|_| "busy".to_string())?
            .request(&action, &args)
    })
    .await
    .map_err(|_| "io".to_string())?
}

fn main() {
    let app: Shared = Arc::default();
    let on_exit = app.clone();
    tauri::Builder::default()
        .manage(app)
        .invoke_handler(tauri::generate_handler![request])
        .build(tauri::generate_context!())
        .expect("Could not initialize SiteHako")
        .run(move |_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(mut state) = on_exit.lock() {
                    let _ = state.request("stop", &[]);
                }
            }
        });
}
