/** Preferencias de apariencia. Se guardan en localStorage y se aplican al <html>. */

export type Scheme = "system" | "light" | "dark";
export type ReaderMode = "rtl" | "ltr" | "webtoon";
/** Como en Mihon: "cómoda" pone el título bajo la portada; "compacta", encima. */
export type GridStyle = "comfortable" | "compact";

/** Los colores salen de un tono (hue) en app.css: aquí solo nombre y muestra. */
export const THEMES = [
  { id: "indigo", name: "Índigo", hue: 270, chroma: 0.15 },
  { id: "menta", name: "Menta", hue: 165, chroma: 0.12 },
  { id: "lavanda", name: "Lavanda", hue: 305, chroma: 0.14 },
  { id: "crepusculo", name: "Crepúsculo", hue: 340, chroma: 0.15 },
  { id: "fresa", name: "Fresa", hue: 15, chroma: 0.17 },
  { id: "ambar", name: "Ámbar", hue: 65, chroma: 0.14 },
  { id: "bosque", name: "Bosque", hue: 140, chroma: 0.1 },
  { id: "turquesa", name: "Turquesa", hue: 200, chroma: 0.12 },
  { id: "oceano", name: "Océano", hue: 240, chroma: 0.15 },
  { id: "grafito", name: "Grafito", hue: 270, chroma: 0 },
] as const;
export type ThemeId = (typeof THEMES)[number]["id"];

export const COVER_SIZE = { min: 7.5, max: 13, default: 9.5 };

interface Prefs {
  theme: ThemeId;
  amoled: boolean;
  coverSize: number;
  gridStyle: GridStyle;
}

function read<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}

function readerModeStored(): ReaderMode {
  try {
    const v = localStorage.getItem("reader.mode");
    return v === "ltr" || v === "webtoon" ? v : "rtl";
  } catch {
    return "rtl";
  }
}

const stored = read<Partial<Prefs>>("prefs", {});
const storedScheme = (() => {
  try { return localStorage.getItem("color-scheme"); } catch { return null; }
})();

export const settings = $state({
  scheme: (storedScheme === "light" || storedScheme === "dark" ? storedScheme : "system") as Scheme,
  theme: (stored.theme ?? "indigo") as ThemeId,
  amoled: stored.amoled ?? false,
  coverSize: stored.coverSize ?? COVER_SIZE.default,
  gridStyle: (stored.gridStyle === "compact" ? "compact" : "comfortable") as GridStyle,
  readerMode: readerModeStored(),
});

/** Esquema que el sistema prefiere ahora (para mostrar "Sistema (oscuro)"). */
export const system = $state({ dark: matchMedia("(prefers-color-scheme: dark)").matches });
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => (system.dark = e.matches));

function apply() {
  const root = document.documentElement;
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (meta) meta.content = settings.scheme === "system" ? "light dark" : settings.scheme;
  root.dataset.theme = settings.theme;
  root.toggleAttribute("data-amoled", settings.amoled);
  root.style.setProperty("--cover-min", `${settings.coverSize}rem`);
}

function save() {
  try {
    // "Sistema" no se guarda: así la app sigue al sistema si este cambia.
    if (settings.scheme === "system") localStorage.removeItem("color-scheme");
    else localStorage.setItem("color-scheme", settings.scheme);
    const prefs: Prefs = {
      theme: settings.theme, amoled: settings.amoled,
      coverSize: settings.coverSize, gridStyle: settings.gridStyle,
    };
    localStorage.setItem("prefs", JSON.stringify(prefs));
    localStorage.setItem("reader.mode", settings.readerMode);
  } catch {
    // Sin almacenamiento el tema igual se aplica; solo no se recuerda.
  }
}

/** Llamar una vez desde el layout: aplica y guarda cada cambio. */
export function watchSettings() {
  $effect(() => {
    apply();
    save();
  });
}
