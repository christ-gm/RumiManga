//! `SourceProvider` sobre la API GraphQL de Suwayomi-Server (`/api/graphql`).
//! Suwayomi carga las APKs de las extensiones en la JVM y hace las peticiones
//! a los sitios (con headers, cookies, rate limit y manejo de Cloudflare).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use manga_core::source::Result;
use manga_core::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

mod gql;

pub struct SuwayomiProvider {
    http: reqwest::Client,
    base_url: String,
    /// Cuántos repos se configuraron; sirve para saber si una lista vacía es real.
    repo_count: AtomicUsize,
}

impl SuwayomiProvider {
    /// `base_url` es la raíz del servidor, por ejemplo `http://127.0.0.1:4567`.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .expect("cliente http"),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            repo_count: AtomicUsize::new(0),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    async fn gql<T: DeserializeOwned>(&self, query: &str, variables: Value) -> Result<T> {
        let resp = self
            .http
            .post(format!("{}/api/graphql", self.base_url))
            .json(&json!({ "query": query, "variables": variables }))
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    SourceError::Unavailable(e.to_string())
                } else {
                    SourceError::Network(e.to_string())
                }
            })?;
        let body: GqlResponse = resp
            .json()
            .await
            .map_err(|e| SourceError::Parse(e.to_string()))?;
        if let Some(err) = body.errors.and_then(|e| e.into_iter().next()) {
            return Err(SourceError::Source(clean_error(&err.message)));
        }
        serde_json::from_value(body.data.unwrap_or(Value::Null))
            .map_err(|e| SourceError::Parse(e.to_string()))
    }

    /// Las páginas pueden venir como rutas del propio servidor; se vuelven absolutas.
    fn absolute(&self, url: &str) -> String {
        if url.starts_with("http://") || url.starts_with("https://") {
            url.to_string()
        } else {
            format!("{}/{}", self.base_url, url.trim_start_matches('/'))
        }
    }

    /// Las portadas también las sirve Suwayomi (rutas relativas).
    fn to_manga(&self, m: GManga) -> Manga {
        let mut manga: Manga = m.into();
        manga.thumbnail_url = manga.thumbnail_url.map(|u| self.absolute(&u));
        manga
    }

    async fn source_manga(
        &self,
        source_id: &str,
        kind: &str,
        query: Option<&str>,
        filters: &[FilterChange],
        page: u32,
    ) -> Result<MangaPage> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct D {
            fetch_source_manga: Payload,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Payload {
            has_next_page: bool,
            mangas: Vec<GManga>,
        }
        let d: D = self
            .gql(
                gql::FETCH_SOURCE_MANGA,
                json!({ "input": {
                    "source": source_id, "type": kind, "page": page.max(1), "query": query,
                    "filters": if filters.is_empty() { None } else { Some(filters) },
                }}),
            )
            .await?;
        Ok(MangaPage {
            has_next_page: d.fetch_source_manga.has_next_page,
            mangas: d.fetch_source_manga.mangas.into_iter().map(|m| self.to_manga(m)).collect(),
        })
    }

    async fn patch_extension(&self, pkg: &str, field: &str) -> Result<()> {
        let _: Value = self
            .gql(
                gql::UPDATE_EXTENSION,
                json!({ "input": { "id": pkg, "patch": { field: true } } }),
            )
            .await?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct GqlResponse {
    data: Option<Value>,
    errors: Option<Vec<GqlError>>,
}

/// Suwayomi devuelve la excepción completa con stack trace; nos quedamos con
/// la causa ("java.io.IOException: api.mangadex.org").
fn clean_error(msg: &str) -> String {
    let mut lines = msg.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or(msg);
    lines
        .find(|l| !l.starts_with("at ") && l.contains(':'))
        .unwrap_or(first)
        .to_string()
}

#[derive(Deserialize)]
struct GqlError {
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GExtension {
    pkg_name: String,
    name: String,
    lang: String,
    version_name: String,
    icon_url: String,
    content_warning: String,
    is_installed: bool,
    has_update: bool,
    store_index_url: Option<String>,
}

impl From<GExtension> for Extension {
    fn from(e: GExtension) -> Self {
        Self {
            pkg_name: e.pkg_name,
            name: e.name,
            lang: e.lang,
            version_name: e.version_name,
            icon_url: Some(e.icon_url).filter(|s| !s.is_empty()),
            // "MIXED" son sitios generales con algo de contenido adulto; Mihon los muestra.
            is_nsfw: e.content_warning == "NSFW",
            is_installed: e.is_installed,
            has_update: e.has_update,
            repo: e.store_index_url,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GSource {
    id: String,
    display_name: String,
    lang: String,
    icon_url: String,
    supports_latest: bool,
    content_warning: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GManga {
    id: i64,
    source_id: String,
    url: String,
    title: String,
    thumbnail_url: Option<String>,
    author: Option<String>,
    artist: Option<String>,
    description: Option<String>,
    #[serde(default)]
    genre: Vec<String>,
    status: MangaStatus,
}

impl From<GManga> for Manga {
    fn from(m: GManga) -> Self {
        Self {
            key: m.id.to_string(),
            source_id: m.source_id,
            url: m.url,
            title: m.title,
            thumbnail_url: m.thumbnail_url,
            author: m.author,
            artist: m.artist,
            description: m.description,
            genres: m.genre,
            status: m.status,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GChapter {
    id: i64,
    url: String,
    name: String,
    chapter_number: f64,
    scanlator: Option<String>,
    upload_date: String,
}

/// Más nuevo primero, como en Mihon.
fn to_chapters(list: Vec<GChapter>) -> Vec<Chapter> {
    let mut list: Vec<Chapter> = list
        .into_iter()
        .map(|c| Chapter {
            key: c.id.to_string(),
            url: c.url,
            name: c.name,
            number: c.chapter_number,
            scanlator: c.scanlator,
            date_upload: c.upload_date.parse().unwrap_or(0),
        })
        .collect();
    list.sort_by(|a, b| b.number.total_cmp(&a.number));
    list
}

fn parse_key(key: &str) -> Result<i64> {
    key.parse()
        .map_err(|_| SourceError::Parse(format!("id inválido: {key}")))
}

#[async_trait]
impl SourceProvider for SuwayomiProvider {
    async fn set_repos(&self, index_urls: &[String]) -> Result<()> {
        let _: Value = self
            .gql(
                gql::SET_REPOS,
                json!({ "input": { "settings": { "extensionRepos": index_urls } } }),
            )
            .await?;
        self.repo_count.store(index_urls.len(), Ordering::Relaxed);
        Ok(())
    }

    async fn list_extensions(&self, refresh: bool) -> Result<Vec<Extension>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Fetched {
            fetch_extensions: Option<Exts>,
        }
        #[derive(Deserialize)]
        struct Exts {
            extensions: Vec<GExtension>,
        }
        #[derive(Deserialize)]
        struct Listed {
            extensions: Nodes<GExtension>,
        }
        let list = if refresh {
            // Justo después de agregar un repo, Suwayomi puede responder vacío
            // mientras descarga el índice; se reintenta unas veces.
            let mut attempt = 0;
            loop {
                let d: Fetched = self.gql(gql::FETCH_EXTENSIONS, json!({})).await?;
                let list = d.fetch_extensions.map(|e| e.extensions).unwrap_or_default();
                attempt += 1;
                if !list.is_empty() || self.repo_count.load(Ordering::Relaxed) == 0 || attempt >= 5 {
                    break list;
                }
                tokio::time::sleep(Duration::from_millis(800 * attempt)).await;
            }
        } else {
            let d: Listed = self.gql(gql::LIST_EXTENSIONS, json!({})).await?;
            d.extensions.nodes
        };
        Ok(list
            .into_iter()
            .map(|e| {
                let mut ext: Extension = e.into();
                ext.icon_url = ext.icon_url.map(|u| self.absolute(&u));
                ext
            })
            .collect())
    }

    async fn install_extension(&self, pkg_name: &str) -> Result<()> {
        self.patch_extension(pkg_name, "install").await
    }

    async fn update_extension(&self, pkg_name: &str) -> Result<()> {
        self.patch_extension(pkg_name, "update").await
    }

    async fn uninstall_extension(&self, pkg_name: &str) -> Result<()> {
        self.patch_extension(pkg_name, "uninstall").await
    }

    async fn list_sources(&self) -> Result<Vec<Source>> {
        #[derive(Deserialize)]
        struct D {
            sources: Nodes<GSource>,
        }
        let d: D = self.gql(gql::LIST_SOURCES, json!({})).await?;
        Ok(d.sources
            .nodes
            .into_iter()
            // "0" es la fuente local de Suwayomi (archivos en disco), no una extensión.
            .filter(|s| s.id != "0")
            .map(|s| Source {
                id: s.id,
                name: s.display_name,
                lang: s.lang,
                icon_url: Some(s.icon_url)
                    .filter(|u| !u.is_empty())
                    .map(|u| self.absolute(&u)),
                supports_latest: s.supports_latest,
                is_nsfw: s.content_warning == "NSFW",
            })
            .collect())
    }

    async fn popular(&self, source_id: &str, page: u32) -> Result<MangaPage> {
        self.source_manga(source_id, "POPULAR", None, &[], page).await
    }

    async fn latest(&self, source_id: &str, page: u32) -> Result<MangaPage> {
        self.source_manga(source_id, "LATEST", None, &[], page).await
    }

    async fn filters(&self, source_id: &str) -> Result<Vec<Filter>> {
        #[derive(Deserialize)]
        struct D {
            source: S,
        }
        #[derive(Deserialize)]
        struct S {
            filters: Vec<GFilter>,
        }
        let d: D = self.gql(gql::SOURCE_FILTERS, json!({ "id": source_id })).await?;
        Ok(d.source.filters.into_iter().map(Filter::from).collect())
    }

    async fn search(
        &self,
        source_id: &str,
        query: &str,
        filters: &[FilterChange],
        page: u32,
    ) -> Result<MangaPage> {
        let query = Some(query.trim()).filter(|q| !q.is_empty());
        self.source_manga(source_id, "SEARCH", query, filters, page).await
    }

    async fn locate(&self, refs: &[(String, String)]) -> Result<Vec<Manga>> {
        if refs.is_empty() {
            return Ok(vec![]);
        }
        #[derive(Deserialize)]
        struct D {
            mangas: Nodes<GManga>,
        }
        let mut sources: Vec<&str> = refs.iter().map(|(s, _)| s.as_str()).collect();
        sources.sort_unstable();
        sources.dedup();
        let urls: Vec<&str> = refs.iter().map(|(_, u)| u.as_str()).collect();
        let d: D = self
            .gql(gql::LOCATE_MANGAS, json!({ "sources": sources, "urls": urls }))
            .await?;
        // El filtro cruza fuentes y URLs; se quedan solo los pares pedidos.
        Ok(d.mangas
            .nodes
            .into_iter()
            .filter(|m| refs.iter().any(|(s, u)| *s == m.source_id && *u == m.url))
            .map(|m| self.to_manga(m))
            .collect())
    }

    async fn manga_details(&self, manga_key: &str) -> Result<Manga> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct D {
            fetch_manga: Option<P>,
        }
        #[derive(Deserialize)]
        struct P {
            manga: GManga,
        }
        let d: D = self
            .gql(gql::FETCH_MANGA, json!({ "input": { "id": parse_key(manga_key)? } }))
            .await?;
        d.fetch_manga
            .map(|p| self.to_manga(p.manga))
            .ok_or_else(|| SourceError::Parse("sin manga".into()))
    }

    async fn chapters(&self, manga_key: &str) -> Result<Vec<Chapter>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct D {
            fetch_chapters: Option<P>,
        }
        #[derive(Deserialize)]
        struct P {
            chapters: Vec<GChapter>,
        }
        let d: D = self
            .gql(
                gql::FETCH_CHAPTERS,
                json!({ "input": { "mangaId": parse_key(manga_key)? } }),
            )
            .await?;
        Ok(to_chapters(d.fetch_chapters.map(|p| p.chapters).unwrap_or_default()))
    }

    async fn stored_manga(&self, manga_key: &str) -> Result<Option<(Manga, Vec<Chapter>)>> {
        #[derive(Deserialize)]
        struct D {
            manga: Option<S>,
        }
        #[derive(Deserialize)]
        struct S {
            #[serde(flatten)]
            manga: GManga,
            initialized: bool,
            chapters: Nodes,
        }
        #[derive(Deserialize)]
        struct Nodes {
            nodes: Vec<GChapter>,
        }
        let d: D = self
            .gql(gql::STORED_MANGA, json!({ "id": parse_key(manga_key)? }))
            .await?;
        Ok(d.manga
            .filter(|s| s.initialized)
            .map(|s| (self.to_manga(s.manga), to_chapters(s.chapters.nodes))))
    }

    async fn pages(&self, chapter_key: &str) -> Result<Vec<Page>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct D {
            fetch_chapter_pages: Option<P>,
        }
        #[derive(Deserialize)]
        struct P {
            pages: Vec<String>,
        }
        let d: D = self
            .gql(
                gql::FETCH_PAGES,
                json!({ "input": { "chapterId": parse_key(chapter_key)? } }),
            )
            .await?;
        Ok(d.fetch_chapter_pages
            .map(|p| p.pages)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, u)| Page {
                index: i as u32,
                image_url: self.absolute(u),
            })
            .collect())
    }
}

/// Filtro tal como lo describe la API de Suwayomi.
#[derive(Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
enum GFilter {
    HeaderFilter { name: String },
    SeparatorFilter { name: String },
    TextFilter { name: String, text_default: String },
    CheckBoxFilter { name: String, check_default: bool },
    TriStateFilter { name: String, tri_default: TriState },
    SelectFilter { name: String, values: Vec<String>, select_default: u32 },
    SortFilter { name: String, values: Vec<String>, sort_default: Option<SortSelection> },
    GroupFilter { name: String, filters: Vec<GFilter> },
}

impl From<GFilter> for Filter {
    fn from(f: GFilter) -> Self {
        match f {
            GFilter::HeaderFilter { name } => Filter::Header { name },
            GFilter::SeparatorFilter { name } => Filter::Separator { name },
            GFilter::TextFilter { name, text_default } => Filter::Text { name, default: text_default },
            GFilter::CheckBoxFilter { name, check_default } => Filter::CheckBox { name, default: check_default },
            GFilter::TriStateFilter { name, tri_default } => Filter::TriState { name, default: tri_default },
            GFilter::SelectFilter { name, values, select_default } => {
                Filter::Select { name, values, default: select_default }
            }
            GFilter::SortFilter { name, values, sort_default } => {
                Filter::Sort { name, values, default: sort_default }
            }
            GFilter::GroupFilter { name, filters } => Filter::Group {
                name,
                filters: filters.into_iter().map(Filter::from).collect(),
            },
        }
    }
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_filters() {
        let raw = serde_json::json!([
            { "__typename": "HeaderFilter", "name": "Nota" },
            { "__typename": "SortFilter", "name": "Orden", "values": ["A", "B"],
              "sortDefault": { "index": 1, "ascending": false } },
            { "__typename": "SelectFilter", "name": "Estado", "values": ["Todos", "Fin"], "selectDefault": 0 },
            { "__typename": "GroupFilter", "name": "Géneros", "filters": [
                { "__typename": "CheckBoxFilter", "name": "Acción", "checkDefault": false },
                { "__typename": "TriStateFilter", "name": "Drama", "triDefault": "IGNORE" }
            ] }
        ]);
        let list: Vec<GFilter> = serde_json::from_value(raw).unwrap();
        let list: Vec<Filter> = list.into_iter().map(Filter::from).collect();
        assert_eq!(list.len(), 4);
        assert!(matches!(&list[1], Filter::Sort { default: Some(s), .. } if s.index == 1 && !s.ascending));
        match &list[3] {
            Filter::Group { filters, .. } => {
                assert!(matches!(filters[1], Filter::TriState { default: TriState::Ignore, .. }))
            }
            _ => panic!("se esperaba un grupo"),
        }
        assert_eq!(
            serde_json::to_value(&list[0]).unwrap(),
            serde_json::json!({ "type": "header", "name": "Nota" })
        );
    }

    #[test]
    fn clean_error_keeps_cause() {
        let m = "Exception while fetching data (/x) : host\r\n\r\njava.io.IOException: host\r\n\tat a.b(c)";
        assert_eq!(super::clean_error(m), "java.io.IOException: host");
        assert_eq!(super::clean_error("simple"), "simple");
    }
}
