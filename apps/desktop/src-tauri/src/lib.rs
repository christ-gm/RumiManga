mod commands;
mod sidecar;

use std::sync::{Arc, Mutex};

use manga_core::db::Db;
use provider_suwayomi::SuwayomiProvider;
use serde::Serialize;
use tauri::{Emitter, Manager, RunEvent};
use tokio::sync::RwLock;

use sidecar::{Sidecar, SidecarPaths};

#[derive(Clone, Serialize)]
#[serde(tag = "state", content = "message", rename_all = "camelCase")]
pub enum EngineStatus {
    Starting,
    Ready,
    Failed(String),
}

pub struct AppState {
    pub db: Mutex<Db>,
    pub engine: RwLock<Option<Arc<SuwayomiProvider>>>,
    pub status: RwLock<EngineStatus>,
    pub sidecar: tokio::sync::Mutex<Option<Sidecar>>,
    pub http: reqwest::Client,
}

async fn start_engine(app: tauri::AppHandle) {
    let state = app.state::<AppState>();
    let result = async {
        let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let paths = SidecarPaths::resolve(
            app.path().resource_dir().ok().as_deref(),
            data_dir.join("engine"),
        )
        .map_err(|e| e.to_string())?;
        let sidecar = Sidecar::start(&paths).await.map_err(|e| e.to_string())?;
        let provider = Arc::new(SuwayomiProvider::new(sidecar.base_url.clone()));

        // Los repos son los que agregó el usuario; si no hay, el motor queda vacío.
        let repos: Vec<String> = state
            .db
            .lock()
            .unwrap()
            .repos()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|r| r.index_url)
            .collect();
        manga_core::SourceProvider::set_repos(provider.as_ref(), &repos)
            .await
            .map_err(|e| e.to_string())?;

        *state.sidecar.lock().await = Some(sidecar);
        *state.engine.write().await = Some(provider);
        Ok::<_, String>(())
    }
    .await;

    let status = match result {
        Ok(()) => EngineStatus::Ready,
        Err(e) => EngineStatus::Failed(e),
    };
    *state.status.write().await = status.clone();
    let _ = app.emit("engine-status", status);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Instancia única (tiene que ser el primer plugin): si la app ya está
        // abierta, abrirla de nuevo solo trae la ventana al frente. Dos copias
        // lanzarían dos motores sobre la misma carpeta de datos y su base de
        // datos se desincroniza o se corrompe.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.webview_windows().values().next() {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = Db::open(dir.join("library.db"))?;
            app.manage(AppState {
                db: Mutex::new(db),
                engine: RwLock::new(None),
                status: RwLock::new(EngineStatus::Starting),
                sidecar: tokio::sync::Mutex::new(None),
                http: reqwest::Client::new(),
            });
            tauri::async_runtime::spawn(start_engine(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::engine_status,
            commands::list_repos,
            commands::preview_repo,
            commands::add_repo,
            commands::remove_repo,
            commands::list_extensions,
            commands::install_extension,
            commands::update_extension,
            commands::uninstall_extension,
            commands::list_sources,
            commands::browse,
            commands::source_filters,
            commands::manga_details,
            commands::stored_manga,
            commands::chapters,
            commands::pages,
            commands::library,
            commands::add_to_library,
            commands::remove_from_library,
            commands::in_library,
            commands::manga_progress,
            commands::save_progress,
            commands::set_chapters_read,
            commands::record_history,
            commands::history,
            commands::remove_history,
            commands::clear_history,
        ])
        .build(tauri::generate_context!())
        .expect("error al construir la app");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            tauri::async_runtime::block_on(async {
                if let Some(s) = state.sidecar.lock().await.take() {
                    s.stop().await;
                }
            });
        }
    });
}
