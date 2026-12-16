//! Biblioteca local en SQLite. Es nuestra (no de Suwayomi), para poder
//! reutilizarla igual en el celular.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::models::{ChapterProgress, HistoryEntry, Manga};
use crate::repo::ExtensionRepo;

pub type Result<T> = rusqlite::Result<T>;

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE extension_repos (
        index_url TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        short_name TEXT,
        website TEXT,
        signing_key_fingerprint TEXT,
        added_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE library_manga (
        id INTEGER PRIMARY KEY,
        source_id TEXT NOT NULL,
        url TEXT NOT NULL,
        provider_key TEXT NOT NULL,
        title TEXT NOT NULL,
        thumbnail_url TEXT,
        author TEXT,
        artist TEXT,
        description TEXT,
        genres TEXT NOT NULL DEFAULT '[]',
        status TEXT NOT NULL DEFAULT 'UNKNOWN',
        added_at INTEGER NOT NULL DEFAULT (unixepoch()),
        UNIQUE (source_id, url)
    );
    CREATE TABLE chapter_progress (
        source_id TEXT NOT NULL,
        manga_url TEXT NOT NULL,
        chapter_url TEXT NOT NULL,
        read INTEGER NOT NULL DEFAULT 0,
        last_page INTEGER NOT NULL DEFAULT 0,
        updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
        PRIMARY KEY (source_id, chapter_url)
    );
    "#,
    // v2: historial (una fila por manga, con el último capítulo abierto)
    r#"
    CREATE TABLE history (
        source_id TEXT NOT NULL,
        manga_url TEXT NOT NULL,
        manga_key TEXT NOT NULL,
        title TEXT NOT NULL,
        thumbnail_url TEXT,
        chapter_key TEXT NOT NULL,
        chapter_url TEXT NOT NULL,
        chapter_name TEXT NOT NULL,
        read_at INTEGER NOT NULL,
        PRIMARY KEY (source_id, manga_url)
    );
    CREATE INDEX history_read_at ON history (read_at DESC);
    "#,
];

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    // ---- repositorios ----

    pub fn repos(&self) -> Result<Vec<ExtensionRepo>> {
        let mut st = self.conn.prepare(
            "SELECT index_url, name, short_name, website, signing_key_fingerprint
             FROM extension_repos ORDER BY added_at, name",
        )?;
        st.query_map([], |r| {
            Ok(ExtensionRepo {
                index_url: r.get(0)?,
                name: r.get(1)?,
                short_name: r.get(2)?,
                website: r.get(3)?,
                signing_key_fingerprint: r.get(4)?,
            })
        })?
        .collect()
    }

    pub fn add_repo(&self, repo: &ExtensionRepo) -> Result<()> {
        self.conn.execute(
            "INSERT INTO extension_repos (index_url, name, short_name, website, signing_key_fingerprint)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (index_url) DO UPDATE SET
               name = excluded.name, short_name = excluded.short_name,
               website = excluded.website,
               signing_key_fingerprint = excluded.signing_key_fingerprint",
            params![
                repo.index_url,
                repo.name,
                repo.short_name,
                repo.website,
                repo.signing_key_fingerprint
            ],
        )?;
        Ok(())
    }

    pub fn remove_repo(&self, index_url: &str) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM extension_repos WHERE index_url = ?1", [index_url])?
            > 0)
    }

    // ---- biblioteca ----

    pub fn add_to_library(&self, m: &Manga) -> Result<()> {
        self.conn.execute(
            "INSERT INTO library_manga
               (source_id, url, provider_key, title, thumbnail_url, author, artist, description, genres, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (source_id, url) DO UPDATE SET
               provider_key = excluded.provider_key, title = excluded.title,
               thumbnail_url = excluded.thumbnail_url, author = excluded.author,
               artist = excluded.artist, description = excluded.description,
               genres = excluded.genres, status = excluded.status",
            params![
                m.source_id,
                m.url,
                m.key,
                m.title,
                m.thumbnail_url,
                m.author,
                m.artist,
                m.description,
                serde_json::to_string(&m.genres).unwrap_or_else(|_| "[]".into()),
                serde_json::to_value(m.status)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_else(|| "UNKNOWN".into()),
            ],
        )?;
        Ok(())
    }

    /// La clave del motor puede cambiar; se actualiza al encontrarla de nuevo.
    pub fn update_provider_key(&self, source_id: &str, url: &str, key: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE library_manga SET provider_key = ?3 WHERE source_id = ?1 AND url = ?2",
            [source_id, url, key],
        )?;
        Ok(())
    }

    pub fn remove_from_library(&self, source_id: &str, url: &str) -> Result<bool> {
        Ok(self.conn.execute(
            "DELETE FROM library_manga WHERE source_id = ?1 AND url = ?2",
            [source_id, url],
        )? > 0)
    }

    pub fn in_library(&self, source_id: &str, url: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM library_manga WHERE source_id = ?1 AND url = ?2",
                [source_id, url],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    pub fn library(&self) -> Result<Vec<Manga>> {
        let mut st = self.conn.prepare(
            "SELECT provider_key, source_id, url, title, thumbnail_url, author, artist,
                    description, genres, status
             FROM library_manga ORDER BY title COLLATE NOCASE",
        )?;
        st.query_map([], |r| {
            let genres: String = r.get(8)?;
            let status: String = r.get(9)?;
            Ok(Manga {
                key: r.get(0)?,
                source_id: r.get(1)?,
                url: r.get(2)?,
                title: r.get(3)?,
                thumbnail_url: r.get(4)?,
                author: r.get(5)?,
                artist: r.get(6)?,
                description: r.get(7)?,
                genres: serde_json::from_str(&genres).unwrap_or_default(),
                status: serde_json::from_value(serde_json::Value::String(status))
                    .unwrap_or_default(),
            })
        })?
        .collect()
    }
}

const NOW_MS: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";

impl Db {
    /// Guarda la página actual de un capítulo. `read` solo puede pasar de no
    /// leído a leído: volver a abrir un capítulo leído no lo desmarca.
    pub fn save_progress(
        &self,
        source_id: &str,
        manga_url: &str,
        chapter_url: &str,
        last_page: u32,
        read: bool,
    ) -> Result<()> {
        self.conn.execute(
            &format!(
                "INSERT INTO chapter_progress (source_id, manga_url, chapter_url, read, last_page, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, {NOW_MS})
                 ON CONFLICT (source_id, chapter_url) DO UPDATE SET
                    last_page = excluded.last_page,
                    read = MAX(read, excluded.read),
                    updated_at = excluded.updated_at"
            ),
            params![source_id, manga_url, chapter_url, read, last_page],
        )?;
        Ok(())
    }

    /// Marca varios capítulos como leídos o no leídos (al desmarcar, la
    /// lectura vuelve a empezar desde la primera página).
    pub fn set_chapters_read(
        &mut self,
        source_id: &str,
        manga_url: &str,
        chapter_urls: &[String],
        read: bool,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare(&format!(
                "INSERT INTO chapter_progress (source_id, manga_url, chapter_url, read, last_page, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 0, {NOW_MS})
                 ON CONFLICT (source_id, chapter_url) DO UPDATE SET
                    read = excluded.read,
                    last_page = CASE WHEN excluded.read THEN last_page ELSE 0 END,
                    updated_at = excluded.updated_at"
            ))?;
            for url in chapter_urls {
                st.execute(params![source_id, manga_url, url, read])?;
            }
        }
        tx.commit()
    }

    pub fn manga_progress(&self, source_id: &str, manga_url: &str) -> Result<Vec<ChapterProgress>> {
        let mut st = self.conn.prepare(
            "SELECT chapter_url, read, last_page, updated_at FROM chapter_progress
             WHERE source_id = ?1 AND manga_url = ?2 ORDER BY updated_at DESC",
        )?;
        st.query_map(params![source_id, manga_url], |r| {
            Ok(ChapterProgress {
                chapter_url: r.get(0)?,
                read: r.get(1)?,
                last_page: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })?
        .collect()
    }
}

impl Db {
    /// Anota que se abrió un capítulo: reemplaza la entrada del manga.
    pub fn record_history(&self, h: &HistoryEntry) -> Result<()> {
        self.conn.execute(
            &format!(
                "INSERT INTO history (source_id, manga_url, manga_key, title, thumbnail_url,
                                      chapter_key, chapter_url, chapter_name, read_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, {NOW_MS})
                 ON CONFLICT (source_id, manga_url) DO UPDATE SET
                    manga_key = excluded.manga_key, title = excluded.title,
                    thumbnail_url = excluded.thumbnail_url, chapter_key = excluded.chapter_key,
                    chapter_url = excluded.chapter_url, chapter_name = excluded.chapter_name,
                    read_at = excluded.read_at"
            ),
            params![
                h.source_id,
                h.manga_url,
                h.manga_key,
                h.title,
                h.thumbnail_url,
                h.chapter_key,
                h.chapter_url,
                h.chapter_name
            ],
        )?;
        Ok(())
    }

    /// Lo más reciente primero, con la página y el estado del capítulo.
    pub fn history(&self, limit: u32) -> Result<Vec<HistoryEntry>> {
        let mut st = self.conn.prepare(
            "SELECT h.source_id, h.manga_url, h.manga_key, h.title, h.thumbnail_url,
                    h.chapter_key, h.chapter_url, h.chapter_name,
                    COALESCE(p.last_page, 0), COALESCE(p.read, 0), h.read_at
             FROM history h
             LEFT JOIN chapter_progress p
               ON p.source_id = h.source_id AND p.chapter_url = h.chapter_url
             ORDER BY h.read_at DESC LIMIT ?1",
        )?;
        st.query_map([limit], |r| {
            Ok(HistoryEntry {
                source_id: r.get(0)?,
                manga_url: r.get(1)?,
                manga_key: r.get(2)?,
                title: r.get(3)?,
                thumbnail_url: r.get(4)?,
                chapter_key: r.get(5)?,
                chapter_url: r.get(6)?,
                chapter_name: r.get(7)?,
                last_page: r.get(8)?,
                read: r.get(9)?,
                read_at: r.get(10)?,
            })
        })?
        .collect()
    }

    pub fn remove_history(&self, source_id: &str, manga_url: &str) -> Result<bool> {
        Ok(self.conn.execute(
            "DELETE FROM history WHERE source_id = ?1 AND manga_url = ?2",
            [source_id, manga_url],
        )? > 0)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.execute("DELETE FROM history", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MangaStatus;

    fn repo(url: &str) -> ExtensionRepo {
        ExtensionRepo {
            index_url: url.into(),
            name: "Repo".into(),
            short_name: None,
            website: None,
            signing_key_fingerprint: Some("abc".into()),
        }
    }

    #[test]
    fn starts_empty_like_mihon() {
        let db = Db::open_in_memory().unwrap();
        assert!(db.repos().unwrap().is_empty());
        assert!(db.library().unwrap().is_empty());
    }

    #[test]
    fn repo_crud() {
        let db = Db::open_in_memory().unwrap();
        db.add_repo(&repo("https://a/index.min.json")).unwrap();
        db.add_repo(&repo("https://a/index.min.json")).unwrap();
        assert_eq!(db.repos().unwrap().len(), 1);
        assert!(db.remove_repo("https://a/index.min.json").unwrap());
        assert!(db.repos().unwrap().is_empty());
    }

    #[test]
    fn library_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        let m = Manga {
            key: "7".into(),
            source_id: "123".into(),
            url: "/manga/x".into(),
            title: "X".into(),
            genres: vec!["Acción".into()],
            status: MangaStatus::Ongoing,
            ..Default::default()
        };
        db.add_to_library(&m).unwrap();
        assert!(db.in_library("123", "/manga/x").unwrap());
        assert_eq!(db.library().unwrap(), vec![m]);
        assert!(db.remove_from_library("123", "/manga/x").unwrap());
    }

    #[test]
    fn reopening_file_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("lib.db");
        Db::open(&p).unwrap().add_repo(&repo("https://b/index.min.json")).unwrap();
        assert_eq!(Db::open(&p).unwrap().repos().unwrap().len(), 1);
    }

    #[test]
    fn progress_tracks_pages_and_read_state() {
        let mut db = Db::open_in_memory().unwrap();
        db.save_progress("1", "/m", "/c1", 4, false).unwrap();
        db.save_progress("1", "/m", "/c1", 9, true).unwrap();
        // Volver a abrir un capítulo leído no lo desmarca.
        db.save_progress("1", "/m", "/c1", 2, false).unwrap();
        db.save_progress("1", "/m", "/c2", 3, false).unwrap();
        db.save_progress("1", "/otro", "/x", 1, false).unwrap();

        let p = db.manga_progress("1", "/m").unwrap();
        assert_eq!(p.len(), 2);
        let c1 = p.iter().find(|c| c.chapter_url == "/c1").unwrap();
        assert!(c1.read);
        assert_eq!(c1.last_page, 2);

        db.set_chapters_read("1", "/m", &["/c1".into(), "/c3".into()], false).unwrap();
        let p = db.manga_progress("1", "/m").unwrap();
        let c1 = p.iter().find(|c| c.chapter_url == "/c1").unwrap();
        assert!(!c1.read);
        assert_eq!(c1.last_page, 0);
        assert_eq!(p.len(), 3);

        db.set_chapters_read("1", "/m", &["/c2".into()], true).unwrap();
        let p = db.manga_progress("1", "/m").unwrap();
        let c2 = p.iter().find(|c| c.chapter_url == "/c2").unwrap();
        assert!(c2.read);
        assert_eq!(c2.last_page, 3);
    }

    #[test]
    fn history_keeps_latest_chapter_per_manga() {
        let db = Db::open_in_memory().unwrap();
        let entry = |manga: &str, ch: &str| HistoryEntry {
            source_id: "1".into(),
            manga_url: manga.into(),
            manga_key: "9".into(),
            title: "T".into(),
            thumbnail_url: None,
            chapter_key: "k".into(),
            chapter_url: ch.into(),
            chapter_name: ch.into(),
            last_page: 0,
            read: false,
            read_at: 0,
        };
        db.record_history(&entry("/a", "/a1")).unwrap();
        db.record_history(&entry("/b", "/b1")).unwrap();
        db.record_history(&entry("/a", "/a2")).unwrap();
        db.save_progress("1", "/a", "/a2", 6, false).unwrap();

        let h = db.history(50).unwrap();
        assert_eq!(h.len(), 2);
        let a = h.iter().find(|e| e.manga_url == "/a").unwrap();
        assert_eq!(a.chapter_url, "/a2");
        assert_eq!(a.last_page, 6);
        assert!(h.windows(2).all(|w| w[0].read_at >= w[1].read_at));

        assert!(db.remove_history("1", "/b").unwrap());
        assert_eq!(db.history(50).unwrap().len(), 1);
        db.clear_history().unwrap();
        assert!(db.history(50).unwrap().is_empty());
    }

    #[test]
    fn filter_changes_match_engine_input() {
        use crate::models::{FilterChange, TriState};
        let c = FilterChange {
            position: 5,
            group_change: Some(Box::new(FilterChange {
                position: 2,
                tri_state: Some(TriState::Exclude),
                ..Default::default()
            })),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"position":5,"groupChange":{"position":2,"triState":"EXCLUDE"}}"#
        );
    }
}
