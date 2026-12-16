//! Prueba contra un Suwayomi-Server real. Se salta si no se definen:
//!   SUWAYOMI_URL      p. ej. http://127.0.0.1:4567
//!   MANGA_TEST_REPO   URL de un index.min.json (la app no trae ninguno)
//!   MANGA_TEST_EXT    pkgName de una extensión a instalar
//!   MANGA_TEST_QUERY  texto a buscar (opcional, por defecto "one piece")
//!   MANGA_TEST_SOURCE parte del nombre de la fuente a usar (opcional)

use manga_core::SourceProvider;
use provider_suwayomi::SuwayomiProvider;

#[tokio::test]
async fn end_to_end() {
    let (Ok(url), Ok(repo), Ok(ext)) = (
        std::env::var("SUWAYOMI_URL"),
        std::env::var("MANGA_TEST_REPO"),
        std::env::var("MANGA_TEST_EXT"),
    ) else {
        eprintln!("variables no definidas; se omite");
        return;
    };
    let query = std::env::var("MANGA_TEST_QUERY").unwrap_or_else(|_| "one piece".into());
    let p = SuwayomiProvider::new(url);

    p.set_repos(&[repo]).await.unwrap();
    let exts = p.list_extensions(true).await.unwrap();
    eprintln!("extensiones disponibles: {}", exts.len());
    assert!(exts.iter().any(|e| e.pkg_name == ext), "no está {ext}");

    if !exts.iter().any(|e| e.pkg_name == ext && e.is_installed) {
        p.install_extension(&ext).await.unwrap();
    }
    let sources = p.list_sources().await.unwrap();
    let wanted = std::env::var("MANGA_TEST_SOURCE").unwrap_or_default().to_lowercase();
    let src = sources
        .iter()
        .find(|s| s.name.to_lowercase().contains(&wanted))
        .expect("sin fuentes");
    eprintln!("fuente: {} ({})", src.name, src.id);

    let res = p.search(&src.id, &query, &[], 1).await.unwrap();
    eprintln!("resultados: {}", res.mangas.len());
    let manga = res.mangas.first().expect("sin resultados");
    let details = p.manga_details(&manga.key).await.unwrap();
    eprintln!("manga: {} [{:?}]", details.title, details.status);

    let chapters = p.chapters(&manga.key).await.unwrap();
    eprintln!("capítulos: {}", chapters.len());
    let ch = chapters.last().expect("sin capítulos");
    let pages = p.pages(&ch.key).await.unwrap();
    eprintln!("páginas de '{}': {} -> {}", ch.name, pages.len(), pages[0].image_url);
    assert!(!pages.is_empty());

    let img = reqwest::get(&pages[0].image_url).await.unwrap();
    eprintln!("imagen: {} {:?}", img.status(), img.headers().get("content-type"));
    assert!(img.status().is_success());
}
