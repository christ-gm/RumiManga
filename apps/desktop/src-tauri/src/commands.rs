use std::sync::Arc;

use manga_core::repo::{self, ExtensionRepo, RepoJson};
use manga_core::*;
use provider_suwayomi::SuwayomiProvider;
use tauri::State;

use crate::{AppState, EngineStatus};

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn engine(state: &AppState) -> Res<Arc<SuwayomiProvider>> {
    state.engine.read().await.clone().ok_or_else(|| {
        "El motor de extensiones todavía no está listo".to_string()
    })
}

async fn sync_repos(state: &AppState) -> Res<()> {
    let urls: Vec<String> = {
        let db = state.db.lock().unwrap();
        db.repos().map_err(err)?.into_iter().map(|r| r.index_url).collect()
    };
    if let Some(e) = state.engine.read().await.clone() {
        e.set_repos(&urls).await.map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn engine_status(state: State<'_, AppState>) -> Res<EngineStatus> {
    Ok(state.status.read().await.clone())
}

// ---------- repositorios ----------

#[tauri::command]
pub fn list_repos(state: State<'_, AppState>) -> Res<Vec<ExtensionRepo>> {
    state.db.lock().unwrap().repos().map_err(err)
}

/// Valida lo que pegó el usuario y lee el `repo.json` del repositorio, para
/// mostrarle el nombre y la huella de la firma antes de confirmar.
#[tauri::command]
pub async fn preview_repo(state: State<'_, AppState>, input: String) -> Res<ExtensionRepo> {
    let index_url = repo::normalize_repo_input(&input).map_err(err)?;
    let meta = state
        .http
        .get(repo::repo_json_url(&index_url))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("No se pudo leer repo.json: {e}"))?
        .json::<RepoJson>()
        .await
        .map_err(|e| format!("repo.json no es válido: {e}"))?
        .meta;
    Ok(ExtensionRepo {
        index_url,
        name: meta.name,
        short_name: meta.short_name,
        website: meta.website,
        signing_key_fingerprint: meta.signing_key_fingerprint,
    })
}

#[tauri::command]
pub async fn add_repo(state: State<'_, AppState>, repo: ExtensionRepo) -> Res<()> {
    // Se vuelve a validar: lo que llega de la UI no se da por bueno.
    let normalized = repo::normalize_repo_input(&repo.index_url).map_err(err)?;
    let repo = ExtensionRepo { index_url: normalized, ..repo };
    state.db.lock().unwrap().add_repo(&repo).map_err(err)?;
    sync_repos(&state).await
}

#[tauri::command]
pub async fn remove_repo(state: State<'_, AppState>, index_url: String) -> Res<()> {
    state.db.lock().unwrap().remove_repo(&index_url).map_err(err)?;
    sync_repos(&state).await
}

// ---------- extensiones y fuentes ----------

#[tauri::command]
pub async fn list_extensions(state: State<'_, AppState>, refresh: bool) -> Res<Vec<Extension>> {
    engine(&state).await?.list_extensions(refresh).await.map_err(err)
}

#[tauri::command]
pub async fn install_extension(state: State<'_, AppState>, pkg_name: String) -> Res<()> {
    engine(&state).await?.install_extension(&pkg_name).await.map_err(err)
}

#[tauri::command]
pub async fn update_extension(state: State<'_, AppState>, pkg_name: String) -> Res<()> {
    engine(&state).await?.update_extension(&pkg_name).await.map_err(err)
}

#[tauri::command]
pub async fn uninstall_extension(state: State<'_, AppState>, pkg_name: String) -> Res<()> {
    engine(&state).await?.uninstall_extension(&pkg_name).await.map_err(err)
}

#[tauri::command]
pub async fn list_sources(state: State<'_, AppState>) -> Res<Vec<Source>> {
    engine(&state).await?.list_sources().await.map_err(err)
}

#[tauri::command]
pub async fn browse(
    state: State<'_, AppState>,
    source_id: String,
    kind: String,
    query: Option<String>,
    filters: Option<Vec<FilterChange>>,
    page: u32,
) -> Res<MangaPage> {
    let e = engine(&state).await?;
    let filters = filters.unwrap_or_default();
    match kind.as_str() {
        "popular" => e.popular(&source_id, page).await,
        "latest" => e.latest(&source_id, page).await,
        "search" => e.search(&source_id, query.as_deref().unwrap_or(""), &filters, page).await,
        other => return Err(format!("tipo desconocido: {other}")),
    }
    .map_err(err)
}

#[tauri::command]
pub async fn source_filters(state: State<'_, AppState>, source_id: String) -> Res<Vec<Filter>> {
    engine(&state).await?.filters(&source_id).await.map_err(err)
}

#[tauri::command]
pub async fn manga_details(state: State<'_, AppState>, key: String) -> Res<Manga> {
    engine(&state).await?.manga_details(&key).await.map_err(err)
}

/// Lo guardado en el motor, sin ir a la fuente. Ver `SourceProvider::stored_manga`.
#[derive(serde::Serialize)]
pub struct StoredManga {
    manga: Manga,
    chapters: Vec<Chapter>,
}

#[tauri::command]
pub async fn stored_manga(state: State<'_, AppState>, key: String) -> Res<Option<StoredManga>> {
    let stored = engine(&state).await?.stored_manga(&key).await.map_err(err)?;
    Ok(stored.map(|(manga, chapters)| StoredManga { manga, chapters }))
}

#[tauri::command]
pub async fn chapters(state: State<'_, AppState>, key: String) -> Res<Vec<Chapter>> {
    engine(&state).await?.chapters(&key).await.map_err(err)
}

#[tauri::command]
pub async fn pages(state: State<'_, AppState>, chapter_key: String) -> Res<Vec<Page>> {
    engine(&state).await?.pages(&chapter_key).await.map_err(err)
}

// ---------- biblioteca ----------

// Las portadas que sirve el motor local llevan su puerto, que cambia en cada
// arranque. En la base se guardan como ruta relativa ("/api/v1/...") y al
// leerlas se les antepone la dirección actual del motor.

const LOCAL_ENGINE: &str = "http://127.0.0.1:";

/// `http://127.0.0.1:54401/api/v1/manga/4/thumbnail` → `/api/v1/manga/4/thumbnail`.
/// Las URLs de otros sitios no se tocan.
fn engine_relative(url: &str) -> &str {
    url.strip_prefix(LOCAL_ENGINE)
        .and_then(|rest| rest.find('/').map(|i| &rest[i..]))
        .unwrap_or(url)
}

/// `None` si la portada es del motor y este todavía no arrancó: una ruta
/// relativa iría a la propia app y daría 404.
fn with_engine_base(url: &str, base: Option<&str>) -> Option<String> {
    let rel = engine_relative(url);
    match base {
        Some(b) if rel.starts_with('/') => Some(format!("{b}{rel}")),
        None if rel.starts_with('/') => None,
        _ => Some(rel.to_string()),
    }
}

/// Mangas que el motor conoce hoy, por (fuente, URL). `None` si el motor no
/// está listo todavía: en ese caso no se puede saber cuáles faltan.
async fn locate_now(state: &AppState, refs: Vec<(String, String)>) -> Option<Vec<Manga>> {
    let engine = state.engine.read().await.clone()?;
    engine.locate(&refs).await.ok()
}

/// La biblioteca se identifica por fuente + URL. La clave y la portada se
/// toman del motor al leer, porque cambian si este rehace su base de datos.
/// Un manga que el motor ya no tiene (por ejemplo, porque se desinstaló su
/// extensión) queda con clave vacía: la UI lo muestra como no disponible.
#[tauri::command]
pub async fn library(state: State<'_, AppState>) -> Res<Vec<Manga>> {
    let base = state.engine.read().await.as_ref().map(|e| e.base_url().to_string());
    let mut mangas = state.db.lock().unwrap().library().map_err(err)?;
    let refs = mangas.iter().map(|m| (m.source_id.clone(), m.url.clone())).collect();
    match locate_now(&state, refs).await {
        Some(found) => {
            let db = state.db.lock().unwrap();
            for m in &mut mangas {
                match found.iter().find(|f| f.source_id == m.source_id && f.url == m.url) {
                    Some(f) => {
                        if f.key != m.key {
                            let _ = db.update_provider_key(&m.source_id, &m.url, &f.key);
                        }
                        m.key = f.key.clone();
                        m.thumbnail_url = f.thumbnail_url.clone().or(m.thumbnail_url.take());
                    }
                    None => {
                        m.key.clear();
                        m.thumbnail_url = None;
                    }
                }
            }
        }
        None => {
            for m in &mut mangas {
                m.thumbnail_url = m.thumbnail_url.take().and_then(|t| with_engine_base(&t, base.as_deref()));
            }
        }
    }
    Ok(mangas)
}

#[tauri::command]
pub fn add_to_library(state: State<'_, AppState>, mut manga: Manga) -> Res<()> {
    if let Some(t) = &manga.thumbnail_url {
        manga.thumbnail_url = Some(engine_relative(t).to_string());
    }
    state.db.lock().unwrap().add_to_library(&manga).map_err(err)
}

#[tauri::command]
pub fn remove_from_library(state: State<'_, AppState>, source_id: String, url: String) -> Res<bool> {
    state.db.lock().unwrap().remove_from_library(&source_id, &url).map_err(err)
}

#[tauri::command]
pub fn in_library(state: State<'_, AppState>, source_id: String, url: String) -> Res<bool> {
    state.db.lock().unwrap().in_library(&source_id, &url).map_err(err)
}

// ---------- progreso de lectura ----------

#[tauri::command]
pub fn manga_progress(
    state: State<'_, AppState>,
    source_id: String,
    manga_url: String,
) -> Res<Vec<ChapterProgress>> {
    state.db.lock().unwrap().manga_progress(&source_id, &manga_url).map_err(err)
}

#[tauri::command]
pub fn save_progress(
    state: State<'_, AppState>,
    source_id: String,
    manga_url: String,
    chapter_url: String,
    last_page: u32,
    read: bool,
) -> Res<()> {
    state
        .db
        .lock()
        .unwrap()
        .save_progress(&source_id, &manga_url, &chapter_url, last_page, read)
        .map_err(err)
}

#[tauri::command]
pub fn set_chapters_read(
    state: State<'_, AppState>,
    source_id: String,
    manga_url: String,
    chapter_urls: Vec<String>,
    read: bool,
) -> Res<()> {
    state
        .db
        .lock()
        .unwrap()
        .set_chapters_read(&source_id, &manga_url, &chapter_urls, read)
        .map_err(err)
}

// ---------- historial ----------

#[tauri::command]
pub fn record_history(state: State<'_, AppState>, mut entry: HistoryEntry) -> Res<()> {
    if let Some(t) = &entry.thumbnail_url {
        entry.thumbnail_url = Some(engine_relative(t).to_string());
    }
    state.db.lock().unwrap().record_history(&entry).map_err(err)
}

/// Igual que la biblioteca: la clave del manga se resuelve por fuente + URL.
/// La del capítulo también puede estar vieja, así que el lector busca el
/// capítulo por su URL (ver `/reader?chapterUrl=`).
#[tauri::command]
pub async fn history(state: State<'_, AppState>) -> Res<Vec<HistoryEntry>> {
    let base = state.engine.read().await.as_ref().map(|e| e.base_url().to_string());
    let mut list = state.db.lock().unwrap().history(500).map_err(err)?;
    let refs = list.iter().map(|h| (h.source_id.clone(), h.manga_url.clone())).collect();
    let found = locate_now(&state, refs).await;
    for h in &mut list {
        match &found {
            Some(found) => match found.iter().find(|f| f.source_id == h.source_id && f.url == h.manga_url) {
                Some(f) => {
                    h.manga_key = f.key.clone();
                    h.thumbnail_url = f.thumbnail_url.clone();
                }
                None => {
                    h.manga_key.clear();
                    h.thumbnail_url = None;
                }
            },
            None => {
                h.thumbnail_url = h.thumbnail_url.take().and_then(|t| with_engine_base(&t, base.as_deref()));
            }
        }
    }
    Ok(list)
}

#[tauri::command]
pub fn remove_history(state: State<'_, AppState>, source_id: String, manga_url: String) -> Res<bool> {
    state.db.lock().unwrap().remove_history(&source_id, &manga_url).map_err(err)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Res<()> {
    state.db.lock().unwrap().clear_history().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::{engine_relative, with_engine_base};

    #[test]
    fn thumbnails_survive_engine_port_changes() {
        let old = "http://127.0.0.1:54401/api/v1/manga/4/thumbnail";
        assert_eq!(engine_relative(old), "/api/v1/manga/4/thumbnail");
        assert_eq!(
            with_engine_base(old, Some("http://127.0.0.1:59410")).as_deref(),
            Some("http://127.0.0.1:59410/api/v1/manga/4/thumbnail")
        );
        // Sin motor no hay a dónde apuntar: mejor sin portada que un 404.
        assert_eq!(with_engine_base(old, None), None);
        let site = "https://cdn.example.com/cover.jpg";
        assert_eq!(engine_relative(site), site);
        assert_eq!(with_engine_base(site, Some("http://127.0.0.1:1")).as_deref(), Some(site));
        assert_eq!(with_engine_base(site, None).as_deref(), Some(site));
    }
}
