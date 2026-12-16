<script lang="ts">
  import { api, errorText, type HistoryEntry } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import ConfirmDialog from "$lib/ConfirmDialog.svelte";
  import EmptyState from "$lib/EmptyState.svelte";
  import { History, Compass, Trash2, BookOpen, Play, TriangleAlert, Search } from "@lucide/svelte";

  let entries = $state<HistoryEntry[]>([]);
  let loaded = $state(false);
  let error = $state("");
  let filter = $state("");
  let status = $state("");
  let confirmClear: ConfirmDialog;

  async function load() {
    try { entries = await api.history(); error = ""; } catch (e) { error = errorText(e); }
    finally { loaded = true; }
  }
  // Como la biblioteca: las portadas necesitan la dirección del motor.
  let lastReady: boolean | null = null;
  $effect(() => {
    const ready = engine.status.state === "ready";
    if (ready !== lastReady) { lastReady = ready; load(); }
  });

  const shown = $derived(entries.filter((e) => e.title.toLowerCase().includes(filter.toLowerCase())));

  // Agrupado por día: Hoy, Ayer, o la fecha.
  const dayFmt = new Intl.DateTimeFormat("es", { weekday: "long", day: "numeric", month: "long" });
  const timeFmt = new Intl.DateTimeFormat("es", { hour: "2-digit", minute: "2-digit" });
  function dayLabel(ms: number) {
    const d = new Date(ms); d.setHours(0, 0, 0, 0);
    const today = new Date(); today.setHours(0, 0, 0, 0);
    const diff = Math.round((today.getTime() - d.getTime()) / 86_400_000);
    if (diff === 0) return "Hoy";
    if (diff === 1) return "Ayer";
    const s = dayFmt.format(d);
    return s[0].toUpperCase() + s.slice(1);
  }
  const groups = $derived.by(() => {
    const out: { label: string; items: HistoryEntry[] }[] = [];
    for (const e of shown) {
      const label = dayLabel(e.readAt);
      if (out.at(-1)?.label !== label) out.push({ label, items: [] });
      out.at(-1)!.items.push(e);
    }
    return out;
  });

  // El capítulo se busca por URL: su clave del motor puede haber cambiado.
  const resumeHref = (e: HistoryEntry) =>
    `/reader?manga=${encodeURIComponent(e.mangaKey)}&chapterUrl=${encodeURIComponent(e.chapterUrl)}`;
  const mangaHref = (e: HistoryEntry) => `/manga?key=${encodeURIComponent(e.mangaKey)}`;

  async function remove(e: HistoryEntry) {
    try {
      await api.removeHistory(e.sourceId, e.mangaUrl);
      entries = entries.filter((x) => !(x.sourceId === e.sourceId && x.mangaUrl === e.mangaUrl));
      status = `Se quitó ${e.title} del historial.`;
    } catch (err) { error = errorText(err); }
  }
  async function clearAll() {
    if (!(await confirmClear.ask())) return;
    try { await api.clearHistory(); entries = []; status = "Historial borrado."; }
    catch (err) { error = errorText(err); }
  }
</script>

<svelte:head><title>Historial · Rumi</title></svelte:head>

<div class="head">
  <h1 tabindex="-1">Historial</h1>
  {#if entries.length}
    <div class="tools">
      <search class="input-icon">
        <label for="hist-filter" class="visually-hidden">Filtrar historial</label>
        <Search />
        <input id="hist-filter" type="search" bind:value={filter} placeholder="Filtrar" autocomplete="off" spellcheck="false" />
      </search>
      <button type="button" class="ghost" onclick={clearAll}><Trash2 /> Borrar todo</button>
    </div>
  {/if}
</div>

<p class="visually-hidden" role="status">{status}</p>
{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}

{#if !loaded}
  <ul class="list skeleton" aria-busy="true" inert aria-hidden="true">
    {#each { length: 6 }, i}
      <li style:--sibling-index={i + 1}><div class="row"><span class="thumb"></span><span class="info"><h3>Cargando título</h3><p>Capítulo</p></span></div></li>
    {/each}
  </ul>
{:else if entries.length === 0 && !error}
  <EmptyState icon={History} title="Todavía no has leído nada">
    <p>Los capítulos que abras aparecerán aquí, para retomarlos donde quedaste.</p>
    <a class="btn primary" href="/browse"><Compass /> Ir a Explorar</a>
  </EmptyState>
{:else}
  {#each groups as group (group.label)}
    <section aria-labelledby={`day-${group.label}`}>
      <h2 id={`day-${group.label}`}>{group.label}</h2>
      <ul class="list">
        {#each group.items as e, i (e.sourceId + e.mangaUrl)}
          <li style:--sibling-index={i + 1}>
            <article class="row">
              {#if e.mangaKey}
                <a class="thumb" href={mangaHref(e)} tabindex="-1" aria-hidden="true">
                  {#if e.thumbnailUrl}<img src={e.thumbnailUrl} alt="" loading="lazy" />{/if}
                </a>
              {:else}
                <span class="thumb"></span>
              {/if}
              <div class="info">
                <h3>{#if e.mangaKey}<a href={mangaHref(e)}>{e.title}</a>{:else}{e.title}{/if}</h3>
                <p>
                  {e.chapterName}
                  {#if e.read}<span class="chip">Leído</span>
                  {:else if e.lastPage > 0}<span class="muted">· página {e.lastPage + 1}</span>{/if}
                </p>
                <p class="muted time"><time datetime={new Date(e.readAt).toISOString()}>{timeFmt.format(e.readAt)}</time></p>
              </div>
              <div class="actions">
                {#if !e.mangaKey}
                  <span class="muted small">No disponible</span>
                {:else}
                <a class="btn primary" href={resumeHref(e)} aria-label={`Seguir leyendo ${e.title}, ${e.chapterName}`}>
                  <Play /><span class="txt">Seguir</span>
                </a>
                <a class="btn ghost icon-only" href={mangaHref(e)} aria-label={`Ver ${e.title}`} title={`Ver ${e.title}`}><BookOpen /></a>
                {/if}
                <button type="button" class="ghost icon-only" onclick={() => remove(e)} aria-label={`Quitar ${e.title} del historial`} title="Quitar del historial"><Trash2 /></button>
              </div>
            </article>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if filter && shown.length === 0}<p class="muted">Nada coincide con “{filter}”.</p>{/if}
{/if}

<ConfirmDialog
  bind:this={confirmClear}
  title="¿Borrar todo el historial?"
  message="Se quita la lista de lecturas recientes. Tu progreso en cada capítulo se mantiene."
  confirmLabel="Borrar"
  danger
/>

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 1rem; flex-wrap: wrap; margin-bottom: 0.5rem; }
  .tools { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .input-icon { position: relative; display: flex; align-items: center; }
  .input-icon > :global(.lucide-icon) { position: absolute; inset-inline-start: 0.7rem; color: var(--muted); pointer-events: none; }
  .input-icon input { padding-inline-start: 2.2rem; inline-size: min(16rem, 50vw); }

  h2 { font-size: 0.95rem; color: var(--muted); margin: 1.4rem 0 0.6rem; }
  .list { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.5rem; }
  /* Contenedor con nombre: la fila se reacomoda según su propio ancho
     (una consulta de contenedor no puede cambiar al propio contenedor, por eso va en el <li>). */
  li {
    container: hist-row / inline-size;
    animation: rise-in 0.4s var(--ease-out) both;
    animation-delay: calc(min(var(--sibling-index), 10) * 30ms);
  }
  @supports (animation-delay: calc(sibling-index() * 0.1s)) {
    li { animation-delay: calc(min(sibling-index(), 10) * 30ms); }
  }

  .row {
    display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 0.9rem;
    padding: 0.6rem; border-radius: var(--radius); background: var(--surface);
    box-shadow: 0 1px 3px var(--shadow);
    translate: 0; transition: translate 0.25s var(--ease-out), box-shadow 0.25s var(--ease-out);
  }
  .row:hover { translate: 0 -2px; box-shadow: 0 10px 22px -12px var(--shadow); }
  .thumb {
    display: block; inline-size: 3.6rem; aspect-ratio: 2 / 3; border-radius: 8px; overflow: hidden;
    background: var(--surface-2);
  }
  .thumb img { inline-size: 100%; block-size: 100%; object-fit: cover; display: block; }
  .info { min-inline-size: 0; }
  h3 { margin: 0 0 0.2rem; font-size: 0.95rem; line-height: 1.3; }
  h3 a { color: inherit; text-decoration: none; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  h3 a:hover { color: var(--accent); }
  .info p { margin: 0; font-size: 0.85rem; display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
  .time { font-size: 0.75rem !important; margin-top: 0.15rem !important; }
  .actions { display: flex; gap: 0.25rem; align-items: center; }
  .small { font-size: 0.8rem; }

  /* Filas angostas: las acciones bajan a su propia línea y "Seguir" queda solo con ícono. */
  @container hist-row (width < 26rem) {
    .actions { grid-column: 1 / -1; justify-content: flex-end; }
    .row { grid-template-columns: auto 1fr; }
  }
  @container hist-row (width < 20rem) {
    .actions .txt { position: absolute; inline-size: 1px; block-size: 1px; overflow: hidden; clip-path: inset(50%); }
  }

  .skeleton .row { grid-template-columns: auto 1fr; }
  .skeleton .thumb { inline-size: 3.6rem; background-color: var(--skeleton-tone); }
  .skeleton h3, .skeleton p { --skeleton-tone: color-mix(in oklab, var(--text) 18%, var(--surface)); }

  @media (forced-colors: active) { .row { border: 1px solid CanvasText; } }
</style>
