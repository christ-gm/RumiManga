import { invoke } from "@tauri-apps/api/core";

export type EngineStatus =
  | { state: "starting" }
  | { state: "ready" }
  | { state: "failed"; message: string };

export interface ExtensionRepo {
  indexUrl: string;
  name: string;
  shortName?: string | null;
  website?: string | null;
  signingKeyFingerprint?: string | null;
}

export interface Extension {
  pkgName: string;
  name: string;
  lang: string;
  versionName: string;
  iconUrl?: string | null;
  isNsfw: boolean;
  isInstalled: boolean;
  hasUpdate: boolean;
  repo?: string | null;
}

export interface Source {
  id: string;
  name: string;
  lang: string;
  iconUrl?: string | null;
  supportsLatest: boolean;
  isNsfw: boolean;
}

export type MangaStatus =
  | "UNKNOWN" | "ONGOING" | "COMPLETED" | "LICENSED"
  | "PUBLISHING_FINISHED" | "CANCELLED" | "ON_HIATUS";

export interface Manga {
  key: string;
  sourceId: string;
  url: string;
  title: string;
  thumbnailUrl?: string | null;
  author?: string | null;
  artist?: string | null;
  description?: string | null;
  genres: string[];
  status: MangaStatus;
}

export interface Chapter {
  key: string;
  url: string;
  name: string;
  number: number;
  scanlator?: string | null;
  dateUpload: number;
}

export interface Page { index: number; imageUrl: string }
export interface ChapterProgress {
  chapterUrl: string;
  read: boolean;
  /** Índice (desde 0) de la última página vista. */
  lastPage: number;
  /** Milisegundos desde epoch. */
  updatedAt: number;
}
export interface MangaPage { mangas: Manga[]; hasNextPage: boolean }
export type BrowseKind = "popular" | "latest" | "search";

export type TriState = "IGNORE" | "INCLUDE" | "EXCLUDE";
export interface SortSelection { index: number; ascending: boolean }
/** Filtro que declara una fuente (géneros, orden, estado…). */
export type Filter =
  | { type: "header"; name: string }
  | { type: "separator"; name: string }
  | { type: "text"; name: string; default: string }
  | { type: "checkBox"; name: string; default: boolean }
  | { type: "triState"; name: string; default: TriState }
  | { type: "select"; name: string; values: string[]; default: number }
  | { type: "sort"; name: string; values: string[]; default: SortSelection | null }
  | { type: "group"; name: string; filters: Filter[] };
/** Cambio respecto al valor por defecto, por posición (igual que la API del motor). */
export interface FilterChange {
  position: number;
  selectState?: number;
  checkBoxState?: boolean;
  triState?: TriState;
  textState?: string;
  sortState?: SortSelection;
  groupChange?: FilterChange;
}

export interface HistoryEntry {
  sourceId: string;
  mangaUrl: string;
  mangaKey: string;
  title: string;
  thumbnailUrl?: string | null;
  chapterKey: string;
  chapterUrl: string;
  chapterName: string;
  lastPage: number;
  read: boolean;
  /** Milisegundos desde epoch. */
  readAt: number;
}

export const api = {
  engineStatus: () => invoke<EngineStatus>("engine_status"),

  listRepos: () => invoke<ExtensionRepo[]>("list_repos"),
  previewRepo: (input: string) => invoke<ExtensionRepo>("preview_repo", { input }),
  addRepo: (repo: ExtensionRepo) => invoke<void>("add_repo", { repo }),
  removeRepo: (indexUrl: string) => invoke<void>("remove_repo", { indexUrl }),

  listExtensions: (refresh: boolean) => invoke<Extension[]>("list_extensions", { refresh }),
  installExtension: (pkgName: string) => invoke<void>("install_extension", { pkgName }),
  updateExtension: (pkgName: string) => invoke<void>("update_extension", { pkgName }),
  uninstallExtension: (pkgName: string) => invoke<void>("uninstall_extension", { pkgName }),

  listSources: () => invoke<Source[]>("list_sources"),
  browse: (sourceId: string, kind: BrowseKind, page: number, query?: string, filters?: FilterChange[]) =>
    invoke<MangaPage>("browse", { sourceId, kind, page, query, filters }),
  sourceFilters: (sourceId: string) => invoke<Filter[]>("source_filters", { sourceId }),
  /** Lo que el motor ya tiene guardado (instantáneo); null si nunca se cargó. */
  storedManga: (key: string) => invoke<{ manga: Manga; chapters: Chapter[] } | null>("stored_manga", { key }),
  mangaDetails: (key: string) => invoke<Manga>("manga_details", { key }),
  chapters: (key: string) => invoke<Chapter[]>("chapters", { key }),
  pages: (chapterKey: string) => invoke<Page[]>("pages", { chapterKey }),

  library: () => invoke<Manga[]>("library"),
  addToLibrary: (manga: Manga) => invoke<void>("add_to_library", { manga }),
  removeFromLibrary: (sourceId: string, url: string) =>
    invoke<boolean>("remove_from_library", { sourceId, url }),
  inLibrary: (sourceId: string, url: string) =>
    invoke<boolean>("in_library", { sourceId, url }),

  mangaProgress: (sourceId: string, mangaUrl: string) =>
    invoke<ChapterProgress[]>("manga_progress", { sourceId, mangaUrl }),
  saveProgress: (sourceId: string, mangaUrl: string, chapterUrl: string, lastPage: number, read: boolean) =>
    invoke<void>("save_progress", { sourceId, mangaUrl, chapterUrl, lastPage, read }),
  setChaptersRead: (sourceId: string, mangaUrl: string, chapterUrls: string[], read: boolean) =>
    invoke<void>("set_chapters_read", { sourceId, mangaUrl, chapterUrls, read }),

  recordHistory: (entry: Omit<HistoryEntry, "lastPage" | "read" | "readAt">) =>
    invoke<void>("record_history", { entry }),
  history: () => invoke<HistoryEntry[]>("history"),
  removeHistory: (sourceId: string, mangaUrl: string) =>
    invoke<boolean>("remove_history", { sourceId, mangaUrl }),
  clearHistory: () => invoke<void>("clear_history"),
};

/** Muestra errores de Rust (que llegan como string) de forma legible. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
