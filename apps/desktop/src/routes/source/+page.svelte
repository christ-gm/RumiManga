<script lang="ts">
  import { page } from "$app/state";
  import { api, errorText, type BrowseKind, type Filter, type Manga } from "$lib/api";
  import FilterSheet, { changes, defaults, type FilterValue } from "$lib/FilterSheet.svelte";
  import { engine } from "$lib/engine.svelte";
  import MangaGrid from "$lib/MangaGrid.svelte";
  import EmptyState from "$lib/EmptyState.svelte";
  import { Flame, Clock, Search, SearchX, TriangleAlert, LoaderCircle, ArrowLeft, SlidersHorizontal } from "@lucide/svelte";

  const id = $derived(page.url.searchParams.get("id") ?? "");
  const name = $derived(page.url.searchParams.get("name") ?? "Fuente");
  const supportsLatest = $derived(page.url.searchParams.get("latest") === "true");

  let kind = $state<BrowseKind>("popular");
  let query = $state("");
  let searched = $state("");
  let mangas = $state<Manga[]>([]);
  let pageNo = $state(1);
  let hasNext = $state(false);
  let loading = $state(false);
  let error = $state("");
  let status = $state("");
  let started = $state(false);

  // Filtros de la fuente (géneros, orden, estado…). Se aplican al buscar.
  let filters = $state<Filter[]>([]);
  let filterValues = $state<FilterValue[]>([]);
  let sheet = $state<HTMLDialogElement>();
  const activeFilters = $derived(changes(filters, filterValues));

  const kindLabel = { popular: "Populares", latest: "Recientes", search: "Búsqueda" };

  async function load(reset: boolean) {
    if (loading) return;
    loading = true; error = "";
    if (reset) { pageNo = 1; mangas = []; }
    status = "Cargando…";
    try {
      const res = kind === "search"
        ? await api.browse(id, kind, pageNo, searched, $state.snapshot(activeFilters))
        : await api.browse(id, kind, pageNo);
      // Algunas fuentes repiten resultados entre páginas.
      const seen = new Set(mangas.map((m) => m.key));
      const fresh = res.mangas.filter((m) => !seen.has(m.key));
      mangas = [...mangas, ...fresh];
      hasNext = res.hasNextPage;
      pageNo += 1;
      status = reset ? `${kindLabel[kind]}: ${mangas.length} resultados.` : `${fresh.length} resultados más.`;
    } catch (e) { error = errorText(e); status = ""; }
    finally { loading = false; }
  }

  $effect(() => {
    if (engine.status.state === "ready" && !started) {
      started = true;
      // Desde la búsqueda global ("Ver todo") llega ?q=: se abre ya buscando.
      const q = page.url.searchParams.get("q")?.trim();
      if (q) { query = q; searched = q; kind = "search"; }
      load(true);
      api.sourceFilters(id).then((f) => { filters = f; filterValues = defaults(f); }).catch(() => {});
    }
  });

  function setKind(k: BrowseKind) { kind = k; load(true); }
  // El texto y los filtros se combinan: se puede buscar solo con filtros.
  function search(e: SubmitEvent) {
    e.preventDefault();
    searched = query.trim();
    if (searched || activeFilters.length) setKind("search");
  }
  function applyFilters() {
    searched = query.trim();
    if (searched || activeFilters.length) setKind("search");
    else setKind("popular");
  }
</script>

<svelte:head><title>{name} · Rumi</title></svelte:head>

<a class="back" href="/browse"><ArrowLeft /> Explorar</a>
<div class="head">
  <h1 tabindex="-1">{name}</h1>
  <search>
    <form onsubmit={search}>
      <label for="src-q" class="visually-hidden">Buscar en {name}</label>
      <Search />
      <input id="src-q" type="search" name="q" bind:value={query} placeholder="Buscar en {name}"
        autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" enterkeyhint="search" />
      <button type="submit" class="primary">Buscar</button>
    </form>
  </search>
</div>

<div class="modes" role="group" aria-label="Listado">
  <button type="button" aria-pressed={kind === "popular"} onclick={() => setKind("popular")}><Flame /> Populares</button>
  {#if supportsLatest}
    <button type="button" aria-pressed={kind === "latest"} onclick={() => setKind("latest")}><Clock /> Recientes</button>
  {/if}
  {#if kind === "search"}
    <button type="button" aria-pressed="true"><Search /> {searched || "Filtrado"}</button>
  {/if}
  {#if filters.length}
    <button type="button" class="filters-btn" onclick={() => sheet?.showModal()}
      aria-label={activeFilters.length ? `Filtros, ${activeFilters.length} activos` : "Filtros"}>
      <SlidersHorizontal /> Filtros
      {#if activeFilters.length}<span class="badge" aria-hidden="true">{activeFilters.length}</span>{/if}
    </button>
  {/if}
</div>

{#if filters.length}
  <FilterSheet {filters} bind:values={filterValues} bind:dialog={sheet} onapply={applyFilters} />
{/if}

<p class="visually-hidden" role="status">{status}</p>
{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}
{#if !loading && !error && mangas.length === 0 && started}
  <EmptyState icon={SearchX} title="Sin resultados">
    <p>Prueba con otras palabras o revisa la lista de populares.</p>
  </EmptyState>
{:else}
  <MangaGrid {mangas} loading={loading || !started} />
{/if}
{#if loading && mangas.length > 0}<p class="loading-more muted" aria-hidden="true"><LoaderCircle class="spin" /> Cargando…</p>{/if}
{#if hasNext && !loading}
  <div class="more"><button type="button" onclick={() => load(false)}>Cargar más</button></div>
{/if}

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 1rem; flex-wrap: wrap; }
  .back { display: inline-flex; align-items: center; gap: 0.35rem; color: var(--muted); text-decoration: none; font-weight: 550; margin-bottom: 0.5rem; }
  .back:hover { color: var(--accent); }
  form { position: relative; display: flex; gap: 0.5rem; align-items: center; }
  form > :global(.lucide-icon) { position: absolute; inset-inline-start: 0.7rem; color: var(--muted); pointer-events: none; }
  search { flex: 1 1 18rem; max-inline-size: 26rem; }
  form input { flex: 1; min-inline-size: 0; padding-inline-start: 2.2rem; }
  .loading-more { display: flex; justify-content: center; align-items: center; gap: 0.5rem; margin: 1.25rem 0; }
  .loading-more :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { rotate: 360deg; } }
  .modes {
    display: flex; gap: 0.25rem; margin-bottom: 1rem; border-block-end: 1px solid var(--surface-2);
    overflow-x: auto; scrollbar-width: none;
  }
  .modes button { flex: none; }
  .modes .filters-btn { margin-inline-start: auto; color: var(--text); }
  .badge {
    display: inline-grid; place-items: center; min-inline-size: 1.25rem; block-size: 1.25rem; padding: 0 0.3rem;
    border-radius: 99px; background: var(--accent); color: var(--on-accent); font-size: 0.72rem; font-weight: 700;
  }
  .modes button {
    position: relative; background: none; border: none; border-radius: 0;
    color: var(--muted); padding: 0.5em 0.9em;
  }
  .modes button:hover:not(:disabled) { color: var(--text); background: none; }
  .modes button[aria-pressed="true"] :global(.lucide-icon) { color: var(--accent); }
  /* Estado activo: color + subrayado (no solo color; el borde se mantiene en alto contraste). */
  .modes button[aria-pressed="true"] { color: var(--text); }
  .modes button[aria-pressed="true"]::after {
    content: ""; position: absolute; inset: auto 0.5em -1px; border-block-end: 3px solid var(--accent);
    border-radius: 3px 3px 0 0; animation: grow 0.25s var(--ease-out) both;
  }
  @keyframes grow { from { scale: 0 1; } }
  @media (forced-colors: active) {
    .modes button[aria-pressed="true"]::after { border-block-end-color: Highlight; }
  }
  .more { display: flex; justify-content: center; margin: 1.25rem 0; }
</style>
