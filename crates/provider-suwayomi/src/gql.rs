//! Consultas GraphQL de Suwayomi-Server (verificadas contra v2.4.2373).

#[cfg(test)]
const EXT_FIELDS: &str = "pkgName name lang versionName iconUrl contentWarning isInstalled hasUpdate storeIndexUrl";
#[cfg(test)]
const MANGA_FIELDS: &str = "id sourceId url title thumbnailUrl author artist description genre status";

macro_rules! q {
    ($($s:expr),+ $(,)?) => { concat!($($s),+) };
}

pub const SET_REPOS: &str =
    "mutation($input: SetSettingsInput!) { setSettings(input: $input) { settings { extensionRepos } } }";

pub const FETCH_EXTENSIONS: &str = q!(
    "mutation { fetchExtensions(input: {}) { extensions { ",
    "pkgName name lang versionName iconUrl contentWarning isInstalled hasUpdate storeIndexUrl",
    " } } }"
);

pub const LIST_EXTENSIONS: &str = q!(
    "query { extensions { nodes { ",
    "pkgName name lang versionName iconUrl contentWarning isInstalled hasUpdate storeIndexUrl",
    " } } }"
);

pub const UPDATE_EXTENSION: &str =
    "mutation($input: UpdateExtensionInput!) { updateExtension(input: $input) { clientMutationId } }";

pub const LIST_SOURCES: &str =
    "query { sources { nodes { id displayName lang iconUrl supportsLatest contentWarning } } }";

pub const FETCH_SOURCE_MANGA: &str = q!(
    "mutation($input: FetchSourceMangaInput!) { fetchSourceManga(input: $input) { hasNextPage mangas { ",
    "id sourceId url title thumbnailUrl author artist description genre status",
    " } } }"
);

// Los "default" se renombran porque GraphQL no deja pedir el mismo campo con
// tipos distintos (Boolean, TriState, Int…) en fragmentos hermanos.
macro_rules! filter_fields {
    () => {
        concat!(
            "__typename ",
            "... on HeaderFilter { name } ",
            "... on SeparatorFilter { name } ",
            "... on TextFilter { name textDefault: default } ",
            "... on CheckBoxFilter { name checkDefault: default } ",
            "... on TriStateFilter { name triDefault: default } ",
            "... on SelectFilter { name values selectDefault: default } ",
            "... on SortFilter { name values sortDefault: default { index ascending } } "
        )
    };
}

pub const SOURCE_FILTERS: &str = concat!(
    "query($id: LongString!) { source(id: $id) { filters { ",
    filter_fields!(),
    "... on GroupFilter { name filters { ",
    filter_fields!(),
    "} } } } }"
);

pub const LOCATE_MANGAS: &str = q!(
    "query($sources: [LongString!]!, $urls: [String!]!) { ",
    "mangas(filter: { sourceId: { in: $sources }, url: { in: $urls } }) { nodes { ",
    "id sourceId url title thumbnailUrl author artist description genre status",
    " } } }"
);

pub const FETCH_MANGA: &str = q!(
    "mutation($input: FetchMangaInput!) { fetchManga(input: $input) { manga { ",
    "id sourceId url title thumbnailUrl author artist description genre status",
    " } } }"
);

pub const STORED_MANGA: &str = q!(
    "query($id: Int!) { manga(id: $id) { ",
    "id sourceId url title thumbnailUrl author artist description genre status",
    " initialized chapters { nodes { id url name chapterNumber scanlator uploadDate } } } }"
);

pub const FETCH_CHAPTERS: &str = "mutation($input: FetchChaptersInput!) { fetchChapters(input: $input) { chapters { id url name chapterNumber scanlator uploadDate } } }";

pub const FETCH_PAGES: &str =
    "mutation($input: FetchChapterPagesInput!) { fetchChapterPages(input: $input) { pages } }";

#[cfg(test)]
#[test]
fn field_lists_match() {
    assert!(FETCH_EXTENSIONS.contains(EXT_FIELDS));
    assert!(LIST_EXTENSIONS.contains(EXT_FIELDS));
    assert!(FETCH_SOURCE_MANGA.contains(MANGA_FIELDS));
    assert!(FETCH_MANGA.contains(MANGA_FIELDS));
    assert!(STORED_MANGA.contains(MANGA_FIELDS));
    assert!(LOCATE_MANGAS.contains(MANGA_FIELDS));
}
