import { api, type Chapter, type ChapterProgress, type Manga } from "./api";

/**
 * El detalle del manga deja aquí el manga y sus capítulos para que el lector
 * no tenga que volver a pedirlos al motor (pedir capítulos consulta la fuente
 * y puede tardar). Si no están (por ejemplo, tras recargar), el lector los pide.
 */
let cache: { key: string; manga: Manga; chapters: Chapter[] } | null = null;

export function rememberManga(key: string, manga: Manga, chapters: Chapter[]) {
  cache = { key, manga, chapters };
}

/** Mangas ya actualizados desde la fuente en esta sesión (no se repite al reabrirlos). */
export const refreshedThisSession = new Set<string>();

export async function loadManga(key: string): Promise<{ manga: Manga; chapters: Chapter[] }> {
  if (cache?.key === key) return cache;
  // Lo guardado en el motor alcanza para leer; solo si falta se pide a la fuente.
  const stored = await api.storedManga(key);
  if (stored?.chapters.length) {
    rememberManga(key, stored.manga, stored.chapters);
    return stored;
  }
  const [manga, chapters] = await Promise.all([api.mangaDetails(key), api.chapters(key)]);
  refreshedThisSession.add(key);
  rememberManga(key, manga, chapters);
  return { manga, chapters };
}

/** Qué abrir con "Continuar". Los capítulos vienen del más nuevo al más viejo. */
export function continueTarget(
  chapters: Chapter[],
  progress: ChapterProgress[],
): { chapter: Chapter; resume: boolean } | null {
  if (chapters.length === 0) return null;
  const byUrl = new Map(progress.map((p) => [p.chapterUrl, p]));
  // El último capítulo que tocaste (el progreso viene ordenado por fecha).
  const last = progress.find((p) => chapters.some((c) => c.url === p.chapterUrl));
  if (last && !last.read) {
    const chapter = chapters.find((c) => c.url === last.chapterUrl)!;
    return { chapter, resume: last.lastPage > 0 };
  }
  if (last) {
    // Ya lo terminaste: el siguiente sin leer, más nuevo que ese.
    const i = chapters.findIndex((c) => c.url === last.chapterUrl);
    for (let j = i - 1; j >= 0; j--) {
      if (!byUrl.get(chapters[j].url)?.read) return { chapter: chapters[j], resume: false };
    }
  }
  // Sin historial: el primer capítulo sin leer, empezando por el más viejo.
  for (let j = chapters.length - 1; j >= 0; j--) {
    if (!byUrl.get(chapters[j].url)?.read) return { chapter: chapters[j], resume: false };
  }
  return null;
}

export const readerHref = (mangaKey: string, c: Chapter) =>
  `/reader?chapter=${c.key}&manga=${mangaKey}`;
