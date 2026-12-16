use serde::{Deserialize, Serialize};

/// Extensión disponible o instalada (una APK de un repositorio).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub pkg_name: String,
    pub name: String,
    pub lang: String,
    pub version_name: String,
    pub icon_url: Option<String>,
    pub is_nsfw: bool,
    pub is_installed: bool,
    pub has_update: bool,
    /// URL del índice del repo del que viene, si se conoce.
    pub repo: Option<String>,
}

/// Una fuente concreta (una extensión puede traer varias, por ejemplo una por idioma).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Id de la fuente (en Mihon es un Long de 64 bits; lo guardamos como texto).
    pub id: String,
    pub name: String,
    pub lang: String,
    pub icon_url: Option<String>,
    pub supports_latest: bool,
    pub is_nsfw: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MangaStatus {
    #[default]
    Unknown,
    Ongoing,
    Completed,
    Licensed,
    PublishingFinished,
    Cancelled,
    OnHiatus,
}

/// Manga tal como lo devuelve una fuente.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Manga {
    /// Identificador que entiende el proveedor (id interno de Suwayomi en escritorio).
    pub key: String,
    pub source_id: String,
    /// URL relativa de la fuente; es lo que identifica al manga entre proveedores.
    pub url: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub author: Option<String>,
    pub artist: Option<String>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub status: MangaStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub key: String,
    pub url: String,
    pub name: String,
    pub number: f64,
    pub scanlator: Option<String>,
    /// Milisegundos desde epoch (como en Mihon).
    pub date_upload: i64,
}

/// Progreso de lectura de un capítulo. Se identifica por la URL del capítulo
/// dentro de su fuente (no por claves internas del motor), así sirve igual en
/// el celular.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterProgress {
    pub chapter_url: String,
    pub read: bool,
    /// Índice (desde 0) de la última página vista.
    pub last_page: u32,
    /// Milisegundos desde epoch de la última vez que se leyó o marcó.
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub index: u32,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MangaPage {
    pub mangas: Vec<Manga>,
    pub has_next_page: bool,
}

// ---------- filtros de búsqueda ----------
// Cada fuente declara sus propios filtros (géneros, orden, estado…), como en
// Mihon. La UI los muestra y devuelve solo los cambios respecto al valor por
// defecto, identificados por su posición en la lista.

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TriState {
    #[default]
    Ignore,
    Include,
    Exclude,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SortSelection {
    pub index: u32,
    pub ascending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Filter {
    /// Texto informativo (por ejemplo, "se ignoran si usas el buscador").
    Header { name: String },
    Separator { name: String },
    Text { name: String, default: String },
    CheckBox { name: String, default: bool },
    TriState { name: String, default: TriState },
    Select { name: String, values: Vec<String>, default: u32 },
    Sort { name: String, values: Vec<String>, default: Option<SortSelection> },
    /// Grupo de casillas, típicamente los géneros.
    Group { name: String, filters: Vec<Filter> },
}

/// Un filtro cambiado por el usuario. `group_change` apunta a un elemento
/// dentro de un grupo (su `position` es la posición dentro del grupo).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FilterChange {
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select_state: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_box_state: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tri_state: Option<TriState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_state: Option<SortSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_change: Option<Box<FilterChange>>,
}

// ---------- historial ----------

/// Última lectura de un manga (una entrada por manga, como en Mihon).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub source_id: String,
    pub manga_url: String,
    /// Clave del manga en el motor, para volver a abrirlo.
    pub manga_key: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub chapter_key: String,
    pub chapter_url: String,
    pub chapter_name: String,
    /// Se completan al leer el historial (vienen del progreso del capítulo).
    #[serde(default)]
    pub last_page: u32,
    #[serde(default)]
    pub read: bool,
    /// Milisegundos desde epoch.
    #[serde(default)]
    pub read_at: i64,
}
