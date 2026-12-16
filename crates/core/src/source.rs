use async_trait::async_trait;

use crate::models::*;

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("el motor de fuentes no está disponible: {0}")]
    Unavailable(String),
    #[error("error de red: {0}")]
    Network(String),
    #[error("la fuente respondió con un error: {0}")]
    Source(String),
    #[error("respuesta inesperada: {0}")]
    Parse(String),
}

pub type Result<T> = std::result::Result<T, SourceError>;

/// Motor que ejecuta las extensiones. En escritorio lo implementa el sidecar de
/// Suwayomi; en Android lo implementará un plugin Kotlin que cargue las APKs.
///
/// La app no trae fuentes propias: todo lo que se lee viene de extensiones que
/// el usuario instala desde los repositorios que él mismo agregó.
#[async_trait]
pub trait SourceProvider: Send + Sync {
    /// Reemplaza la lista de repositorios del motor por la del usuario.
    async fn set_repos(&self, index_urls: &[String]) -> Result<()>;

    async fn list_extensions(&self, refresh: bool) -> Result<Vec<Extension>>;
    async fn install_extension(&self, pkg_name: &str) -> Result<()>;
    async fn update_extension(&self, pkg_name: &str) -> Result<()>;
    async fn uninstall_extension(&self, pkg_name: &str) -> Result<()>;

    async fn list_sources(&self) -> Result<Vec<Source>>;
    async fn popular(&self, source_id: &str, page: u32) -> Result<MangaPage>;
    async fn latest(&self, source_id: &str, page: u32) -> Result<MangaPage>;
    /// Filtros que ofrece la fuente (géneros, orden, estado…).
    async fn filters(&self, source_id: &str) -> Result<Vec<Filter>>;
    /// Búsqueda por texto y/o filtros (el texto puede ir vacío).
    async fn search(
        &self,
        source_id: &str,
        query: &str,
        filters: &[FilterChange],
        page: u32,
    ) -> Result<MangaPage>;

    /// Busca en el motor mangas ya conocidos por fuente + URL, que es lo que
    /// los identifica de verdad. Devuelve los que encuentra, con su clave actual
    /// (las claves del motor cambian si su base de datos se rehace).
    async fn locate(&self, refs: &[(String, String)]) -> Result<Vec<Manga>>;

    /// Lo que el motor ya tiene guardado del manga (datos y capítulos), sin
    /// consultar la fuente: es instantáneo. `None` si nunca se cargó. La lista
    /// de capítulos puede venir vacía si todavía no se pidieron.
    async fn stored_manga(&self, _manga_key: &str) -> Result<Option<(Manga, Vec<Chapter>)>> {
        Ok(None)
    }
    /// Pide los datos a la fuente (red) y los guarda en el motor.
    async fn manga_details(&self, manga_key: &str) -> Result<Manga>;
    /// Pide los capítulos a la fuente (red) y los guarda en el motor.
    async fn chapters(&self, manga_key: &str) -> Result<Vec<Chapter>>;
    async fn pages(&self, chapter_key: &str) -> Result<Vec<Page>>;
}
