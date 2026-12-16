//! Núcleo de la app: modelos, abstracción de fuentes, repositorios y biblioteca local.
//! No depende de ninguna plataforma, así se reutiliza en escritorio y en celular.

pub mod db;
pub mod models;
pub mod repo;
pub mod source;

pub use models::*;
pub use source::{SourceError, SourceProvider};
