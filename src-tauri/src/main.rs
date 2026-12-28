#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use sitehako_core::Manager;
use std::sync::{Arc, Mutex};

type Shared = Arc<Mutex<Manager>>;

#[tauri::command]
async fn request(
    app: tauri::AppHandle,
    state: tauri::State<'_, Shared>,
    action: String,
    args: Vec<String>,
) -> Result<Vec<String>, String> {
    let shared = state.inner().clone();
    // The UI requests its configuration after mounting in the native webview.
    let probe = action == "config"
        && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--smoke-test"));
    let result = tauri::async_runtime::spawn_blocking(move || {
        shared
            .lock()
            .map_err(|_| "busy".to_string())?
            .request(&action, &args)
    })
    .await
    .map_err(|_| "io".to_string())?;
    if probe {
        match &result {
            Ok(values) if values.get(1).is_some_and(|v| v == "true") => app.exit(42),
            Ok(_) => app.exit(2),
            Err(_) => app.exit(3),
        }
    }
    result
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
