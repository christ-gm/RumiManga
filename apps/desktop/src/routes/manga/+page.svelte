<script lang="ts">
  import { page } from "$app/state";
  import { api, errorText, type Chapter, type ChapterProgress, type Manga } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import { rememberManga, continueTarget, readerHref, refreshedThisSession } from "$lib/reading";
  import {
    ArrowLeft, Play, BookmarkPlus, BookmarkCheck, CircleCheck, Circle, TriangleAlert, ChevronDown, RefreshCw,
    Search, ArrowDownWideNarrow, ArrowUpNarrowWide,
  } from "@lucide/svelte";

  const key = $derived(page.url.searchParams.get("key") ?? "");
  let manga = $state<Manga | null>(null);
  let chapters = $state<Chapter[]>([]);
  let progress = $state<ChapterProgress[]>([]);
  let inLib = $state(false);
  let error = $state("");
  let status = $state("");
  let loadingChapters = $state(true);
  let descOpen = $state(false);
  let refreshing = $state(false);
  /** Error al actualizar desde la fuente cuando ya se muestra lo guardado. */
  let refreshError = $state("");
  let started = false;

  const statusText: Record<string, string> = {
    ONGOING: "En publicación", COMPLETED: "Completado", LICENSED: "Licenciado",
    PUBLISHING_FINISHED: "Publicación terminada", CANCELLED: "Cancelado",
    ON_HIATUS: "En pausa", UNKNOWN: "Estado desconocido",
  };

  const byUrl = $derived(new Map(progress.map((p) => [p.chapterUrl, p])));
  const readCount = $derived(chapters.filter((c) => byUrl.get(c.url)?.read).length);
  const target = $derived(continueTarget(chapters, progress));
  const startLabel = $derived(
    !target ? "Todo leído" : target.resume || readCount > 0 ? "Continuar" : "Empezar a leer",
  );

  // Como en Mihon: primero lo que el motor ya tiene guardado (instantáneo) y
  // después, en segundo plano, lo nuevo de la fuente (red, puede tardar).
  async function load() {
    try {
      const stored = await api.storedManga(key);
      if (stored) {
        manga = stored.manga;
        if (stored.chapters.length) { chapters = stored.chapters; loadingChapters = false; }
        await loadState(stored.manga);
      }
      // Se actualiza una vez por sesión, o siempre si falta algo.
      if (!stored || !stored.chapters.length || !refreshedThisSession.has(key)) await refresh();
      else rememberManga(key, manga!, chapters);
    } catch (e) { error = errorText(e); }
    finally { loadingChapters = false; }
  }

  async function loadState(m: Manga) {
    const [lib, prog] = await Promise.all([
      api.inLibrary(m.sourceId, m.url),
      api.mangaProgress(m.sourceId, m.url),
    ]);
    inLib = lib; progress = prog;
  }

  async function refresh() {
    const hadData = manga !== null;
    refreshing = true; refreshError = "";
    if (hadData) status = "Buscando capítulos nuevos…";
    try {
      const [m, ch] = await Promise.all([api.mangaDetails(key), api.chapters(key)]);
      const before = chapters.length;
      manga = m; chapters = ch;
      if (!hadData) await loadState(m);
      refreshedThisSession.add(key);
      rememberManga(key, m, ch);
      const added = before ? ch.length - before : 0;
      status = added > 0 ? `${added} capítulos nuevos.` : `${ch.length} capítulos.`;
    } catch (e) {
      // Sin datos guardados el error ocupa la pantalla; con datos, solo un aviso.
      if (hadData) { refreshError = errorText(e); status = ""; } else throw e;
    } finally { refreshing = false; }
  }

  $effect(() => {
    if (engine.status.state === "ready" && !started) { started = true; load(); }
  });

  async function toggleLibrary() {
    if (!manga) return;
    try {
      if (inLib) await api.removeFromLibrary(manga.sourceId, manga.url);
      else await api.addToLibrary(manga);
      inLib = !inLib;
      status = inLib ? "Agregado a la biblioteca." : "Quitado de la biblioteca.";
    } catch (e) { error = errorText(e); }
  }

  async function toggleRead(c: Chapter) {
    if (!manga) return;
    const read = !byUrl.get(c.url)?.read;
    try {
      await api.setChaptersRead(manga.sourceId, manga.url, [c.url], read);
      progress = await api.mangaProgress(manga.sourceId, manga.url);
      status = `${c.name}: ${read ? "marcado como leído" : "marcado como no leído"}.`;
    } catch (e) { error = errorText(e); }
  }

  // Barra de la lista: buscar un capítulo (por número o nombre) y elegir el
  // orden. El orden se recuerda entre mangas y sesiones.
  let chapterQuery = $state("");
  let oldestFirst = $state(localStorage.getItem("chapters.oldestFirst") === "1");
  function toggleOrder() {
    oldestFirst = !oldestFirst;
    localStorage.setItem("chapters.oldestFirst", oldestFirst ? "1" : "0");
  }
  const norm = (t: string) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const shownChapters = $derived.by(() => {
    const q = norm(chapterQuery.trim());
    let list = chapters;
    if (q) {
      // Un número solo busca ese capítulo (y sus partes: 12 → 12, 12.5),
      // no cualquiera que lo contenga (112, 120…).
      const n = /^\d+([.,]\d+)?$/.test(q) ? Number(q.replace(",", ".")) : NaN;
      list = list.filter((c) =>
        Number.isNaN(n)
          ? norm(c.name).includes(q)
          : c.number === n || (Number.isInteger(n) && Math.floor(c.number) === n) || new RegExp(`(^|\\D)${q.replace(".", "\\.")}(\\D|$)`).test(c.name),
      );
    }
    return oldestFirst ? [...list].reverse() : list;
  });

  const fmtDate = (ms: number) => (ms ? new Date(ms).toLocaleDateString() : "");
</script>

<svelte:head><title>{manga?.title ?? "Manga"} · Rumi</title></svelte:head>

<button type="button" class="ghost back" onclick={() => history.back()}><ArrowLeft /> Volver</button>
<p class="visually-hidden" role="status">{status}</p>
{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}

{#if manga}
  <article class="hero">
    {#if manga.thumbnailUrl}
      <!-- Fondo: la misma portada, desenfocada. Decorativa. -->
      <img class="backdrop" src={manga.thumbnailUrl} alt="" aria-hidden="true" />
      <img class="cover" src={manga.thumbnailUrl} alt="" fetchpriority="high" />
    {/if}
    <div class="meta">
      <h1 tabindex="-1">{manga.title}</h1>
      {#if manga.author}
        <p class="byline">{manga.author}{manga.artist && manga.artist !== manga.author ? ` · ${manga.artist}` : ""}</p>
      {/if}
      <p class="tags">
        <span class="chip">{statusText[manga.status] ?? manga.status}</span>
        {#if chapters.length}<span class="chip">{readCount} de {chapters.length} leídos</span>{/if}
      </p>
      <div class="actions">
        {#if target}
          <a class="btn primary" href={readerHref(key, target.chapter)}>
            <Play />{startLabel}<span class="visually-hidden">: {target.chapter.name}</span>
          </a>
        {:else if chapters.length}
          <span class="chip done"><CircleCheck /> Todo leído</span>
        {/if}
        <button type="button" aria-pressed={inLib} onclick={toggleLibrary}>
          {#if inLib}<BookmarkCheck /> En la biblioteca{:else}<BookmarkPlus /> Agregar a la biblioteca{/if}
        </button>
      </div>
      {#if manga.genres.length}
        <ul class="genres" aria-label="Géneros">{#each manga.genres as g}<li class="chip">{g}</li>{/each}</ul>
      {/if}
      {#if manga.description}
        <p class="desc" class:open={descOpen} id="desc">{manga.description}</p>
        <button type="button" class="ghost more" aria-expanded={descOpen} aria-controls="desc" onclick={() => (descOpen = !descOpen)}>
          {descOpen ? "Ver menos" : "Ver más"} <ChevronDown />
        </button>
      {/if}
    </div>
  </article>

  <section aria-labelledby="chapters-title">
    <div class="chapters-head">
      <h2 id="chapters-title">{loadingChapters ? "Capítulos" : `${chapters.length} capítulos`}</h2>
      <button type="button" class="ghost" onclick={() => refresh()} disabled={refreshing}>
        <RefreshCw class={refreshing ? "spin" : ""} /> {refreshing ? "Actualizando…" : "Actualizar"}
      </button>
    </div>
    {#if refreshError}
      <p class="refresh-error"><TriangleAlert /> No se pudo actualizar desde la fuente: {refreshError}. Se muestra lo guardado.</p>
    {/if}
    {#if !loadingChapters && chapters.length > 1}
      <div class="chapter-tools">
        <search class="input-icon">
          <label for="chapter-q" class="visually-hidden">Buscar capítulo</label>
          <Search />
          <input id="chapter-q" type="search" bind:value={chapterQuery} placeholder="Ir al capítulo…" inputmode="search" autocomplete="off" spellcheck="false" />
        </search>
        <button type="button" class="ghost" onclick={toggleOrder} aria-label={oldestFirst ? "Orden: más antiguos primero. Cambiar a más nuevos primero" : "Orden: más nuevos primero. Cambiar a más antiguos primero"}>
          {#if oldestFirst}<ArrowUpNarrowWide /> Más antiguos primero{:else}<ArrowDownWideNarrow /> Más nuevos primero{/if}
        </button>
      </div>
      <p class="visually-hidden" role="status">{chapterQuery.trim() ? `${shownChapters.length} capítulos encontrados` : ""}</p>
    {/if}
    {#if loadingChapters}
      <ul class="chapters skeleton" aria-busy="true" inert aria-hidden="true">
        {#each { length: 8 } as _}<li><div class="row"><h3>Capítulo</h3></div></li>{/each}
      </ul>
    {:else}
      <ul class="chapters">
        {#each shownChapters as c, i (c.key)}
          {@const p = byUrl.get(c.url)}
          <li class:deferred={i >= 20} class:read={p?.read}>
            <a class="row" href={readerHref(key, c)}>
              <span class="name">{c.name}</span>
              <span class="info muted">
                {#if p && !p.read && p.lastPage > 0}<span class="page">Página {p.lastPage + 1}</span>{/if}
                {[c.scanlator, fmtDate(c.dateUpload)].filter(Boolean).join(" · ")}
              </span>
            </a>
            <button
              type="button"
              class="ghost icon-only"
              aria-pressed={p?.read ?? false}
              aria-label={`Leído: ${c.name}`}
              title={p?.read ? "Marcar como no leído" : "Marcar como leído"}
              onclick={() => toggleRead(c)}
            >
              {#if p?.read}<CircleCheck />{:else}<Circle />{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if chapterQuery.trim() && shownChapters.length === 0}
        <p class="muted no-match">Ningún capítulo coincide con “{chapterQuery.trim()}”.</p>
      {/if}
    {/if}
  </section>
{:else if !error}
  <div class="hero skeleton" aria-busy="true" inert aria-hidden="true">
    <img class="cover" alt="" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" />
    <div class="meta"><h3>Título del manga</h3><p>Autor</p><p>Estado</p></div>
  </div>
  <p class="visually-hidden" role="status">Cargando…</p>
{/if}

<style>
  .chapters-head { display: flex; align-items: center; justify-content: space-between; gap: 1rem; margin-block: 1.5rem 0.6rem; }
  .chapters-head h2 { margin: 0; }
  .chapters-head :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { rotate: 360deg; } }
  .refresh-error { display: flex; align-items: center; gap: 0.4em; color: var(--muted); margin: 0 0 0.75rem; }
  .refresh-error :global(.lucide-icon) { color: var(--danger); }
  .back { margin: -0.5rem 0 0.75rem -0.6rem; }
  .hero {
    position: relative; isolation: isolate; overflow: hidden;
    display: flex; gap: 1.75rem; flex-wrap: wrap;
    padding: 1.5rem; margin-bottom: 1.5rem; border-radius: 20px;
    background: var(--surface);
  }
  .backdrop {
    position: absolute; inset: -20%; inline-size: 140%; block-size: 140%; z-index: -1;
    object-fit: cover; filter: blur(48px) saturate(1.3); opacity: 0.35;
    animation: fade-in 0.8s ease-out both;
  }
  .hero::before {
    /* Velo para que el texto mantenga contraste sobre la portada desenfocada. */
    content: ""; position: absolute; inset: 0; z-index: -1;
    background: linear-gradient(to right, color-mix(in oklab, var(--surface) 55%, transparent), var(--surface) 75%);
  }
  .cover {
    inline-size: 13rem; aspect-ratio: 2/3; object-fit: cover; border-radius: var(--radius); flex-shrink: 0;
    /* Arriba y con su tamaño: si no, el flex la estira a la altura del texto
       (al abrir "Ver más") y deja de ser 2:3. */
    align-self: flex-start; block-size: auto;
    box-shadow: 0 18px 40px -16px var(--shadow), 0 0 0 1px color-mix(in oklab, var(--text) 10%, transparent);
    view-transition-name: manga-cover;
  }
  .meta { display: flex; flex-direction: column; gap: 0.45rem; min-inline-size: 0; flex: 1 1 22rem; }
  .meta h1 { margin-bottom: 0; font-size: 1.9rem; }
  .meta p { margin: 0; }
  .byline { color: var(--muted); font-weight: 550; }
  .tags { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .chip.done { color: var(--success); }
  .actions { display: flex; gap: 0.6rem; margin: 0.6rem 0; flex-wrap: wrap; }
  .actions .btn.primary { padding-inline: 1.3em; box-shadow: 0 8px 20px -8px color-mix(in oklab, var(--accent) 80%, transparent); }
  .genres { list-style: none; padding: 0; margin: 0; display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .genres .chip { background: color-mix(in oklab, var(--text) 8%, transparent); font-weight: 550; }
  .desc {
    white-space: pre-line; max-inline-size: 70ch; text-wrap: pretty; margin-top: 0.4rem !important;
    display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden;
  }
  .desc.open { display: block; }
  .more { align-self: start; margin-inline-start: -0.6rem; color: var(--accent); }
  .more :global(.lucide-icon) { transition: rotate 0.25s var(--ease-out); rotate: 0deg; }
  .more[aria-expanded="true"] :global(.lucide-icon) { rotate: 180deg; }

  .chapter-tools { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; flex-wrap: wrap; margin-bottom: 0.6rem; }
  .input-icon { position: relative; display: flex; align-items: center; flex: 0 1 18rem; }
  .input-icon > :global(.lucide-icon) { position: absolute; inset-inline-start: 0.7rem; color: var(--muted); pointer-events: none; }
  .input-icon input { padding-inline-start: 2.2rem; inline-size: 100%; }
  .no-match { margin: 0.75rem 0; }

  /* Una sola superficie con líneas divisorias: cientos de capítulos se leen
     como una lista, no como cientos de tarjetas sueltas. */
  .chapters {
    list-style: none; padding: 0; margin: 0;
    background: var(--surface); border-radius: var(--radius); overflow: hidden;
    border: 1px solid color-mix(in oklab, var(--text) 7%, transparent);
  }
  .chapters li {
    display: flex; align-items: center; gap: 0.25rem; padding-inline-end: 0.35rem;
    transition: background-color 0.2s;
  }
  .chapters li + li { border-block-start: 1px solid color-mix(in oklab, var(--text) 7%, transparent); }
  .chapters li:hover { background: var(--surface-2); }
  .chapters li.deferred { content-visibility: auto; contain-intrinsic-size: auto 3rem; }
  .row {
    flex: 1; min-inline-size: 0; display: flex; justify-content: space-between; align-items: center; gap: 0.75rem;
    padding: 0.7rem 0.9rem; color: var(--text); text-decoration: none;
  }
  .row:focus-visible { outline-offset: -2px; }
  .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-inline-size: 0; font-weight: 550; }
  .info { font-size: 0.75rem; flex-shrink: 0; display: flex; gap: 0.5rem; align-items: center; }
  .page { color: var(--accent); font-weight: 650; }
  /* Leído: atenuado y con ícono de check (no solo el color). */
  li.read .name { color: var(--muted); font-weight: 450; }
  li.read button { color: var(--success); }
  li button { color: var(--muted); }
  .chapters h3 { margin: 0; font-size: 0.9rem; inline-size: 40%; }
  .chapters.skeleton li { padding-block: 0.7rem; padding-inline: 0.9rem; }

  .hero.skeleton { min-block-size: 20rem; }
  .hero.skeleton .meta h3 { font-size: 1.9rem; inline-size: 70%; }
  .hero.skeleton .meta p { inline-size: 40%; }

  /* El encabezado se adapta a su propio ancho: en ventanas angostas la
     portada se achica y todo se centra. */
  .hero { container-type: inline-size; }
  @container (width < 34rem) {
    .cover { inline-size: 9.5rem; margin-inline: auto; }
    .meta { flex-basis: 100%; align-items: center; text-align: center; }
    .meta h1 { font-size: 1.45rem; }
    .tags, .actions, .genres { justify-content: center; }
    .more { align-self: center; margin-inline-start: 0; }
  }
  @media (width < 40rem) {
    .hero { padding: 1rem; gap: 1.1rem; border-radius: 16px; }
    .back { margin-inline-start: 0; }
    .row { padding: 0.6rem 0.7rem; }
  }

  @media (forced-colors: active) {
    li.read button { color: Highlight; }
    .hero::before, .backdrop { display: none; }
  }
</style>
