<script lang="ts">
  import { api, errorText, type Manga } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import MangaGrid from "$lib/MangaGrid.svelte";
  import EmptyState from "$lib/EmptyState.svelte";
  import { Library, Search, Compass, TriangleAlert } from "@lucide/svelte";

  type Sort = "title" | "recent" | "unread";
  const SORTS: { value: Sort; label: string }[] = [
    { value: "title", label: "Título (A–Z)" },
    { value: "recent", label: "Leídos recientemente" },
    { value: "unread", label: "Más capítulos sin leer" },
  ];
  const saved = localStorage.getItem("library.sort");
  let sort = $state<Sort>(SORTS.some((o) => o.value === saved) ? (saved as Sort) : "title");
  $effect(() => localStorage.setItem("library.sort", sort));

  /** Capítulos sin leer por clave de manga; se completa de a poco. */
  let unread = $state<Record<string, number>>({});
  /** Última lectura por manga (ms), desde el historial. */
  let lastRead = $state<Record<string, number>>({});

  let mangas = $state<Manga[]>([]);
  let error = $state("");
  let loaded = $state(false);
  let filter = $state("");
  const shown = $derived.by(() => {
    const list = mangas.filter((m) => m.title.toLowerCase().includes(filter.toLowerCase()));
    // La biblioteca ya llega en orden de título: ese es el desempate.
    if (sort === "recent") return [...list].sort((a, b) => (lastRead[b.sourceId + b.url] ?? 0) - (lastRead[a.sourceId + a.url] ?? 0));
    if (sort === "unread") return [...list].sort((a, b) => (unread[b.key] ?? 0) - (unread[a.key] ?? 0));
    return list;
  });

  // Pendientes: con lo que el motor ya tiene guardado (sin red), de a 4
  // mangas a la vez para no frenar el resto de la app.
  let countGen = 0;
  async function countUnread(list: Manga[]) {
    const gen = ++countGen;
    const queue = list.filter((m) => m.key);
    const next = async () => {
      for (let m = queue.shift(); m && gen === countGen; m = queue.shift()) {
        try {
          const stored = await api.storedManga(m.key);
          if (!stored?.chapters.length) continue;
          const prog = await api.mangaProgress(m.sourceId, m.url);
          const read = new Set(prog.filter((p) => p.read).map((p) => p.chapterUrl));
          const n = stored.chapters.filter((c) => !read.has(c.url)).length;
          if (gen === countGen) unread[m.key] = n;
        } catch { /* sin dato: la portada queda sin número */ }
      }
    };
    await Promise.all([next(), next(), next(), next()]);
  }

  async function loadLastRead() {
    try {
      const map: Record<string, number> = {};
      for (const h of await api.history()) {
        const k = h.sourceId + h.mangaUrl;
        if ((map[k] ?? 0) < h.readAt) map[k] = h.readAt;
      }
      lastRead = map;
    } catch { /* el orden por lectura queda como el de título */ }
  }

  async function load() {
    try { mangas = await api.library(); error = ""; } catch (e) { error = errorText(e); }
    finally { loaded = true; }
    if (engine.status.state === "ready" && mangas.length) { loadLastRead(); countUnread(mangas); }
  }

  async function remove(m: Manga) {
    try {
      await api.removeFromLibrary(m.sourceId, m.url);
      mangas = mangas.filter((x) => !(x.sourceId === m.sourceId && x.url === m.url));
    } catch (e) { error = errorText(e); }
  }

  // Se carga al entrar y otra vez cuando el motor queda listo: recién ahí se
  // conoce su dirección, que las portadas necesitan.
  let lastReady: boolean | null = null;
  $effect(() => {
    const ready = engine.status.state === "ready";
    if (ready !== lastReady) { lastReady = ready; load(); }
  });
</script>

<svelte:head><title>Biblioteca · Rumi</title></svelte:head>

<div class="head">
  <h1 tabindex="-1">Biblioteca</h1>
  {#if mangas.length}
    <div class="tools">
      <search class="input-icon">
        <label for="lib-filter" class="visually-hidden">Filtrar biblioteca</label>
        <Search />
        <input id="lib-filter" type="search" bind:value={filter} placeholder="Filtrar" autocomplete="off" spellcheck="false" />
      </search>
      <label class="sort">
        <span class="visually-hidden">Ordenar por</span>
        <select bind:value={sort}>
          {#each SORTS as o}<option value={o.value}>{o.label}</option>{/each}
        </select>
      </label>
    </div>
  {/if}
</div>
{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}
{#if loaded && mangas.length === 0 && !error}
  <EmptyState icon={Library} title="Tu biblioteca está vacía">
    <p>Busca un manga en Explorar y agrégalo para tenerlo siempre a mano.</p>
    <a class="btn primary" href="/browse"><Compass /> Ir a Explorar</a>
  </EmptyState>
{:else}
  <p class="visually-hidden" role="status">{filter ? `${shown.length} resultados` : ""}</p>
  <MangaGrid mangas={shown} loading={!loaded} onremove={remove} {unread} />
  {#if loaded && filter && shown.length === 0}<p class="muted">Nada coincide con “{filter}”.</p>{/if}
{/if}

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 1rem; flex-wrap: wrap; margin-bottom: 0.5rem; }
  .tools { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .input-icon { position: relative; display: flex; align-items: center; }
  .input-icon > :global(.lucide-icon) { position: absolute; inset-inline-start: 0.7rem; color: var(--muted); pointer-events: none; }
  .input-icon input { padding-inline-start: 2.2rem; inline-size: min(16rem, 50vw); }
</style>
