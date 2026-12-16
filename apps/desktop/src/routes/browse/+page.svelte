<script lang="ts" module>
  import type { Manga, Source } from "$lib/api";

  /** Resultado de buscar en una fuente. */
  export interface SourceResult {
    source: Source;
    state: "loading" | "done" | "error";
    mangas: Manga[];
    error?: string;
    /** Orden de llegada de la respuesta. */
    at?: number;
  }

  // Vive fuera del componente: al volver de un manga (atrás), la búsqueda sigue
  // ahí, sin repetirla en todas las fuentes.
  const cache = { query: "", lang: "", results: [] as SourceResult[] };
</script>

<script lang="ts">
  import { page } from "$app/state";
  import { replaceState } from "$app/navigation";
  import { api, errorText } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import EmptyState from "$lib/EmptyState.svelte";
  import {
    Blocks, ChevronRight, ChevronLeft, TriangleAlert, Globe, Search, SearchX, LoaderCircle, X,
  } from "@lucide/svelte";

  /** Fuentes que se consultan a la vez: más saturaría al motor. */
  const PARALLEL = 4;

  let sources = $state<Source[]>([]);
  let error = $state("");
  let loaded = $state(false);

  // Al entrar desde el menú (sin ?q=) vuelve la última búsqueda: el menú no
  // debería borrarla. "Ver fuentes" sí la descarta.
  const fromUrl = page.url.searchParams.has("q");
  let query = $state(fromUrl ? page.url.searchParams.get("q")! : cache.query);
  let lang = $state(fromUrl ? (page.url.searchParams.get("lang") ?? "") : cache.lang);
  let searched = $state("");
  let results = $state<SourceResult[]>([]);
  let status = $state("");
  // Cada búsqueda tiene un número: las respuestas de una búsqueda vieja se ignoran.
  let generation = 0;

  const langs = $derived([...new Set(sources.map((s) => s.lang))].sort());
  const scope = $derived(lang ? sources.filter((s) => s.lang === lang) : sources);

  // Filas con resultados, en el orden en que llegan: una fila nueva se agrega
  // abajo y nunca empuja a las que ya estás mirando.
  const withResults = $derived(
    results.filter((r) => r.state === "done" && r.mangas.length > 0)
      .sort((a, b) => (a.at ?? 0) - (b.at ?? 0)),
  );
  const pending = $derived(results.filter((r) => r.state === "loading"));
  const empty = $derived(results.filter((r) => r.state === "done" && r.mangas.length === 0));
  const failed = $derived(results.filter((r) => r.state === "error"));
  const total = $derived(withResults.reduce((n, r) => n + r.mangas.length, 0));

  $effect(() => {
    if (engine.status.state === "ready" && !loaded) {
      api.listSources()
        .then((s) => {
          sources = s;
          if (lang && !s.some((x) => x.lang === lang)) lang = "";
          const q = query.trim();
          if (q && cache.query === q && cache.lang === lang) {
            searched = q; results = cache.results;
            if (!fromUrl) syncUrl();
          } else if (q) {
            run(q);
          }
        })
        .catch((e) => (error = errorText(e)))
        .finally(() => (loaded = true));
    }
  });

  function syncUrl() {
    const url = new URL(page.url);
    url.searchParams.delete("q"); url.searchParams.delete("lang");
    if (searched) url.searchParams.set("q", searched);
    if (lang) url.searchParams.set("lang", lang);
    // Ruta superficial: cambia la URL (para volver atrás) sin navegar.
    replaceState(url, {});
  }

  async function run(q: string) {
    const gen = ++generation;
    searched = q;
    let stamp = 0;
    const list: SourceResult[] = scope.map((source) => ({ source, state: "loading", mangas: [] }));
    results = list;
    cache.query = q; cache.lang = lang; cache.results = results;
    syncUrl();
    status = `Buscando "${q}" en ${list.length} fuentes…`;

    let next = 0;
    const worker = async () => {
      while (next < list.length && gen === generation) {
        const i = next++;
        try {
          const res = await api.browse(list[i].source.id, "search", 1, q);
          if (gen !== generation) return;
          Object.assign(results[i], { state: "done", mangas: res.mangas, at: ++stamp });
        } catch (e) {
          if (gen !== generation) return;
          Object.assign(results[i], { state: "error", error: errorText(e) });
        }
      }
    };
    await Promise.all(Array.from({ length: Math.min(PARALLEL, list.length) }, worker));
    if (gen !== generation) return;
    const found = results.filter((r) => r.mangas.length).length;
    status = found
      ? `Listo: resultados en ${found} de ${list.length} fuentes.`
      : `Ninguna fuente encontró "${q}".`;
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const q = query.trim();
    if (q) run(q);
  }

  function clear() {
    generation++;
    query = ""; searched = ""; results = []; status = "";
    cache.query = ""; cache.results = [];
    syncUrl();
  }

  // Si se borra el texto (con la ✕ del campo o a mano) vuelve la lista de fuentes.
  function onInput() { if (!query.trim() && searched) clear(); }

  function changeLang() {
    const q = query.trim();
    if (searched && q) run(q); else syncUrl();
  }

  const sourceHref = (s: Source, q?: string) =>
    `/source?id=${s.id}&name=${encodeURIComponent(s.name)}&latest=${s.supportsLatest}` +
    (q ? `&q=${encodeURIComponent(q)}` : "");

  // Flechas de cada fila: avanzan hasta la primera portada que no se ve entera.
  function shelfScroll(e: MouseEvent, dir: 1 | -1) {
    const track = (e.currentTarget as HTMLElement).closest("section")!.querySelector<HTMLElement>(".track")!;
    const box = track.getBoundingClientRect();
    const items = [...track.children] as HTMLElement[];
    const target = dir === 1
      ? items.find((it) => it.getBoundingClientRect().right > box.right + 1)
      : items.findLast((it) => it.getBoundingClientRect().left < box.left - 1);
    if (!target) return;
    const r = target.getBoundingClientRect();
    track.scrollBy({ left: dir === 1 ? r.left - box.left : r.right - box.right });
  }
</script>

<svelte:head><title>{searched ? `${searched} · Explorar` : "Explorar"} · Rumi</title></svelte:head>

<header class="hero">
  <h1 tabindex="-1">Explorar</h1>
  <search>
    <form onsubmit={submit}>
      <label for="global-q" class="visually-hidden">Buscar en todas tus fuentes</label>
      <div class="field">
        <Search />
        <input
          id="global-q" type="search" name="q" bind:value={query} oninput={onInput}
          placeholder={scope.length === 1 ? `Buscar en ${scope[0].name}` : scope.length ? `Buscar en tus ${scope.length} fuentes` : "Buscar en tus fuentes"}
          disabled={loaded && sources.length === 0}
          autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" enterkeyhint="search"
        />
      </div>
      {#if langs.length > 1}
        <label class="lang">
          <span class="visually-hidden">Idioma de las fuentes</span>
          <select bind:value={lang} onchange={changeLang}>
            <option value="">Todos los idiomas</option>
            {#each langs as l}<option value={l}>{l}</option>{/each}
          </select>
        </label>
      {/if}
      <button type="submit" class="primary" disabled={!query.trim()}>Buscar</button>
    </form>
  </search>
</header>

{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}
<p class="visually-hidden" role="status">{status}</p>

{#if searched}
  <div class="results-head">
    <h2>Resultados de «{searched}»</h2>
    {#if total}<p class="muted count">{total} títulos en {withResults.length} {withResults.length === 1 ? "fuente" : "fuentes"}</p>{/if}
    <button type="button" class="ghost" onclick={clear}><X /> Ver fuentes</button>
  </div>

  {#each withResults as r (r.source.id)}
    <section class="shelf" aria-labelledby={`shelf-${r.source.id}`}>
      <div class="shelf-head">
        <h3 id={`shelf-${r.source.id}`}>
          {#if r.source.iconUrl}<img src={r.source.iconUrl} alt="" width="24" height="24" />{/if}
          {r.source.name} <span class="chip">{r.source.lang}</span>
        </h3>
        <div class="arrows">
          <button type="button" class="ghost icon-only" aria-label={`Anteriores de ${r.source.name}`} title={`Anteriores de ${r.source.name}`} onclick={(e) => shelfScroll(e, -1)}><ChevronLeft /></button>
          <button type="button" class="ghost icon-only" aria-label={`Siguientes de ${r.source.name}`} title={`Siguientes de ${r.source.name}`} onclick={(e) => shelfScroll(e, 1)}><ChevronRight /></button>
        </div>
        <a class="all" href={sourceHref(r.source, searched)}>Ver todo en {r.source.name}</a>
      </div>
      <ul class="track">
        {#each r.mangas as m (m.key)}
          <li>
            <a href={`/manga?key=${encodeURIComponent(m.key)}`}>
              {#if m.thumbnailUrl}<img src={m.thumbnailUrl} alt="" loading="lazy" />{:else}<span class="noimg"></span>{/if}
              <span class="title">{m.title}</span>
            </a>
          </li>
        {/each}
      </ul>
    </section>
  {/each}

  {#if pending.length}
    <p class="pending">
      <LoaderCircle class="spin" />
      Buscando en {pending.map((r) => r.source.name).join(", ")}…
    </p>
  {/if}

  {#if !pending.length && withResults.length === 0}
    <EmptyState icon={SearchX} title="Nada con ese nombre">
      <p>Ninguna de tus fuentes encontró «{searched}». Prueba con el título en inglés o en japonés, o con menos palabras.</p>
    </EmptyState>
  {/if}

  {#if empty.length || failed.length}
    <details class="others">
      <summary>
        {empty.length + failed.length} {empty.length + failed.length === 1 ? "fuente" : "fuentes"} sin resultados
        {#if failed.length}<span class="muted">({failed.length} con error)</span>{/if}
      </summary>
      <ul>
        {#each empty as r (r.source.id)}<li>{r.source.name}: sin resultados</li>{/each}
        {#each failed as r (r.source.id)}<li>{r.source.name}: <span class="err">{r.error}</span></li>{/each}
      </ul>
    </details>
  {/if}
{:else if loaded && sources.length === 0 && !error}
  <EmptyState icon={Blocks} title="No tienes fuentes">
    <p>Las fuentes vienen de las extensiones. Instala alguna y aparecerá aquí.</p>
    <a class="btn primary" href="/extensions"><Blocks /> Ir a Extensiones</a>
  </EmptyState>
{:else if !loaded}
  <ul class="sources skeleton" aria-busy="true" inert aria-hidden="true">
    {#each { length: 5 } as _}<li><a href="/browse"><img alt="" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" width="40" height="40" /><h3>Fuente</h3></a></li>{/each}
  </ul>
{:else}
  <h2 class="list-title">Tus fuentes</h2>
  <ul class="sources">
    {#each scope as s (s.id)}
      <li>
        <a href={sourceHref(s)}>
          {#if s.iconUrl}<img src={s.iconUrl} alt="" width="40" height="40" />{:else}<span class="noicon"><Globe /></span>{/if}
          <span class="name">{s.name}</span>
          <span class="chip">{s.lang}</span>
          <ChevronRight />
        </a>
      </li>
    {/each}
  </ul>
{/if}

<style>
  /* ---------- cabecera: la trama de puntos (screentone) del manga impreso ----------
     Es el único adorno fuerte de la app. Los puntos toman el color del tema y se
     desvanecen hacia abajo con una máscara, como una trama degradada. */
  .hero {
    position: relative; isolation: isolate;
    margin: -1.75rem -2rem 1.5rem; padding: 2.25rem 2rem 1.75rem;
  }
  .hero::before {
    content: ""; position: absolute; inset: 0; z-index: -1;
    background-image: radial-gradient(circle, color-mix(in oklab, var(--accent) 70%, transparent) 1.3px, transparent 1.8px);
    background-size: 9px 9px;
    mask-image: linear-gradient(170deg, #000 10%, transparent 75%);
  }
  .hero h1 { font-size: clamp(2.2rem, 1.6rem + 2.5vw, 3.25rem); margin-bottom: 1rem; }
  search { display: block; max-inline-size: 46rem; }
  form { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .field { position: relative; flex: 1 1 18rem; display: flex; }
  .field > :global(.lucide-icon) { position: absolute; inset-inline-start: 0.95rem; inset-block-start: 50%; translate: 0 -50%; color: var(--muted); pointer-events: none; font-size: 1.1rem; }
  .field input {
    flex: 1; min-inline-size: 0; font-size: 1rem;
    padding: 0.75em 1em 0.75em 2.75rem; border-radius: 14px;
    background: var(--surface); box-shadow: 0 6px 20px -12px var(--shadow);
  }
  .lang select { block-size: 100%; border-radius: 14px; }
  form button[type="submit"] { border-radius: 14px; padding-inline: 1.4em; }

  /* ---------- resultados ---------- */
  .results-head { display: flex; align-items: baseline; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
  .results-head h2 { margin: 0 0 0.5rem; font-size: 1.05rem; }
  .results-head .count { margin: 0 auto 0.5rem 0; }

  .shelf { margin-block: 1rem 1.75rem; animation: rise-in 0.4s var(--ease-out) both; }
  .shelf-head { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.6rem; flex-wrap: wrap; }
  .shelf-head h3 { margin: 0; flex: 1 1 auto; display: flex; align-items: center; gap: 0.5rem; font-size: 0.95rem; }
  .shelf-head h3 img { border-radius: 6px; }
  .arrows { display: flex; gap: 0.15rem; }
  .all { font-weight: 600; font-size: 0.8rem; text-decoration: none; }
  .all:hover { text-decoration: underline; }
  /* Las flechas son para mouse; con el dedo se desliza la fila. */
  @media (pointer: coarse) { .arrows { display: none; } }

  /* Fila de portadas: scroll nativo con snap. overscroll solo en el eje x, para
     no trabar el scroll vertical de la página sobre la fila. */
  .track {
    list-style: none; margin: 0; padding: 0.25rem 0.1rem 0.75rem;
    display: grid; grid-auto-flow: column; grid-auto-columns: clamp(7.5rem, 22vw, 9rem); gap: 0.85rem;
    overflow-x: auto; scroll-snap-type: x proximity; overscroll-behavior-x: contain;
    scroll-padding-inline: 0.1rem; scrollbar-width: thin; touch-action: manipulation;
  }
  @media (prefers-reduced-motion: no-preference) { .track { scroll-behavior: smooth; } }
  .track li { scroll-snap-align: start; min-inline-size: 0; }
  .track a { display: grid; gap: 0.4rem; color: inherit; text-decoration: none; border-radius: var(--radius); }
  .track img, .track .noimg {
    inline-size: 100%; aspect-ratio: 2 / 3; object-fit: cover; display: block;
    border-radius: var(--radius); background: var(--surface-2);
    box-shadow: 0 2px 8px -2px var(--shadow); transition: box-shadow 0.25s var(--ease-out);
  }
  .track a:hover img, .track a:focus-visible img { box-shadow: 0 0 0 2px var(--accent), 0 10px 22px -10px var(--shadow); }
  .track a:hover .title { color: var(--accent); }
  .title {
    font-size: 0.8rem; font-weight: 650; line-height: 1.3; padding-inline: 0.1rem;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }

  .pending { display: flex; align-items: center; gap: 0.5rem; color: var(--muted); margin-block: 1rem; }
  .pending :global(.spin) { animation: spin 1s linear infinite; flex: none; }
  @keyframes spin { to { rotate: 360deg; } }

  .others { margin-block: 1.5rem; color: var(--muted); }
  .others summary { cursor: pointer; font-weight: 600; inline-size: fit-content; }
  .others ul { margin: 0.5rem 0 0; padding-inline-start: 1.25rem; }
  .err { color: var(--danger); }

  /* ---------- lista de fuentes ---------- */
  .list-title { margin-top: 0; }
  .sources { list-style: none; padding: 0; display: grid; gap: 0.5rem; max-inline-size: 46rem; }
  .sources li { animation: rise-in 0.4s var(--ease-out) both; animation-delay: calc(min(var(--i, 0), 10) * 40ms); }
  @supports (animation-delay: calc(sibling-index() * 0.1s)) {
    .sources li { animation-delay: calc(min(sibling-index() - 1, 10) * 40ms); }
  }
  .sources a {
    display: flex; align-items: center; gap: 0.9rem; padding: 0.7rem 0.9rem;
    background: var(--surface); border-radius: var(--radius); color: var(--text); text-decoration: none;
    border: 1px solid transparent; translate: 0;
    transition: border-color 0.2s, translate 0.25s var(--ease-out);
  }
  .sources a:hover { border-color: var(--accent); translate: 4px 0; }
  .sources a > :global(.lucide-icon) { color: var(--muted); }
  .sources a:hover > :global(.lucide-icon) { color: var(--accent); }
  .name { flex: 1; min-inline-size: 0; font-weight: 600; }
  .sources img, .noicon { border-radius: 10px; flex-shrink: 0; inline-size: 40px; block-size: 40px; }
  .noicon { display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); }
  .skeleton h3 { margin: 0; flex: 1; font-size: 0.9rem; max-inline-size: 30%; }

  /* Mismos márgenes negativos que el padding de <main> en cada tamaño. */
  @media (width < 62rem) { .hero { margin: -1.5rem -1.25rem 1.25rem; padding: 1.75rem 1.25rem 1.5rem; } }
  @media (width < 40rem) { .hero { margin: -1rem -0.9rem 1rem; padding: 1.5rem 0.9rem 1.25rem; } }
  @media (forced-colors: active) { .hero::before { display: none; } }
</style>
