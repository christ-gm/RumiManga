//! Repositorios de extensiones que agrega el usuario (la app no trae ninguno).
//!
//! Igual que Mihon, se acepta:
//! - la URL del índice: `https://…/index.min.json`
//! - un link de instalación: `tachiyomi://add-repo?url=https://…/index.min.json`
//!   (también `mihon://add-repo?url=…`)

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RepoUrlError {
    #[error("la URL no es válida")]
    Invalid,
    #[error("el repositorio debe usar https")]
    NotHttps,
    #[error("la URL debe terminar en index.min.json")]
    NotIndex,
}

/// Repositorio guardado por el usuario.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionRepo {
    /// URL completa del índice (`…/index.min.json`); es lo que se le pasa al motor.
    pub index_url: String,
    pub name: String,
    pub short_name: Option<String>,
    pub website: Option<String>,
    pub signing_key_fingerprint: Option<String>,
}

impl ExtensionRepo {
    /// Carpeta base del repo (donde están `repo.json`, `apk/` e `icon/`).
    pub fn base_url(&self) -> &str {
        base_url(&self.index_url)
    }
}

/// Contenido de `repo.json` en la raíz del repositorio.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoJson {
    pub meta: RepoMeta,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoMeta {
    pub name: String,
    pub short_name: Option<String>,
    pub website: Option<String>,
    pub signing_key_fingerprint: Option<String>,
}

const INDEX_FILE: &str = "index.min.json";

/// Convierte lo que escribió el usuario en la URL normalizada del índice.
pub fn normalize_repo_input(input: &str) -> Result<String, RepoUrlError> {
    let input = input.trim();
    let parsed = Url::parse(input).map_err(|_| RepoUrlError::Invalid)?;

    let url = match parsed.scheme() {
        "tachiyomi" | "mihon" => {
            if parsed.host_str() != Some("add-repo") {
                return Err(RepoUrlError::Invalid);
            }
            let inner = parsed
                .query_pairs()
                .find(|(k, _)| k == "url")
                .map(|(_, v)| v.into_owned())
                .ok_or(RepoUrlError::Invalid)?;
            Url::parse(inner.trim()).map_err(|_| RepoUrlError::Invalid)?
        }
        _ => parsed,
    };

    if url.scheme() != "https" {
        return Err(RepoUrlError::NotHttps);
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(RepoUrlError::Invalid);
    }
    if !url.path().ends_with(&format!("/{INDEX_FILE}")) {
        return Err(RepoUrlError::NotIndex);
    }
    Ok(url.to_string())
}

pub fn base_url(index_url: &str) -> &str {
    index_url
        .strip_suffix(INDEX_FILE)
        .map(|s| s.trim_end_matches('/'))
        .unwrap_or(index_url)
}

pub fn repo_json_url(index_url: &str) -> String {
    format!("{}/repo.json", base_url(index_url))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDX: &str = "https://example.com/ext/repo/index.min.json";

    #[test]
    fn accepts_plain_index_url() {
        assert_eq!(normalize_repo_input(&format!("  {IDX} ")).unwrap(), IDX);
    }

    #[test]
    fn accepts_add_repo_links() {
        let l = format!("tachiyomi://add-repo?url={IDX}");
        assert_eq!(normalize_repo_input(&l).unwrap(), IDX);
        let l = format!("mihon://add-repo?url={IDX}");
        assert_eq!(normalize_repo_input(&l).unwrap(), IDX);
    }

    #[test]
    fn rejects_bad_urls() {
        assert_eq!(normalize_repo_input("hola"), Err(RepoUrlError::Invalid));
        assert_eq!(
            normalize_repo_input("http://example.com/index.min.json"),
            Err(RepoUrlError::NotHttps)
        );
        assert_eq!(
            normalize_repo_input("https://example.com/repo"),
            Err(RepoUrlError::NotIndex)
        );
        assert_eq!(
            normalize_repo_input("tachiyomi://other?url=x"),
            Err(RepoUrlError::Invalid)
        );
    }

    #[test]
    fn derives_base_and_repo_json() {
        assert_eq!(base_url(IDX), "https://example.com/ext/repo");
        assert_eq!(repo_json_url(IDX), "https://example.com/ext/repo/repo.json");
    }
}
