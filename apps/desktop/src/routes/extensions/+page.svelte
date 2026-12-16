<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type Extension } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import ConfirmDialog from "$lib/ConfirmDialog.svelte";
  import EmptyState from "$lib/EmptyState.svelte";
  import { RefreshCw, Download, ArrowUpCircle, Trash2, FolderGit2, Search, TriangleAlert, Puzzle, LoaderCircle } from "@lucide/svelte";

  let exts = $state<Extension[]>([]);
  let hasRepos = $state(true);
  let error = $state("");
  let status = $state("");
  let loading = $state(false);
  let working = $state<Record<string, boolean>>({});
  let filter = $state("");
  let lang = $state("all");
  let showNsfw = $state(false);
  let toUninstall = $state<Extension | null>(null);
  let confirmDialog: ConfirmDialog;

  const langs = $derived([...new Set(exts.map((e) => e.lang))].sort());
  const visible = $derived(
    exts.filter(
      (e) =>
        (showNsfw || !e.isNsfw) &&
        (lang === "all" || e.lang === lang) &&
        e.name.toLowerCase().includes(filter.toLowerCase()),
    ),
  );
  const installed = $derived(visible.filter((e) => e.isInstalled));
  const available = $derived(visible.filter((e) => !e.isInstalled));
  const LIMIT = 300;

  async function load(refresh: boolean) {
    loading = true; error = "";
    status = "Cargando extensiones…";
    try {
      hasRepos = (await api.listRepos()).length > 0;
      exts = await api.listExtensions(refresh);
      status = `${exts.length} extensiones disponibles.`;
    } catch (e) { error = errorText(e); status = ""; }
    finally { loading = false; }
  }

  let loadedOnce = false;
  $effect(() => {
    if (engine.status.state === "ready" && !loadedOnce) { loadedOnce = true; load(true); }
  });
  onMount(async () => (hasRepos = (await api.listRepos()).length > 0));

  async function act(e: Extension, op: "install" | "update" | "uninstall") {
    if (op === "uninstall") {
      toUninstall = e;
      if (!(await confirmDialog.ask())) return;
    }
    working[e.pkgName] = true; error = "";
    const verb = { install: "Instalando", update: "Actualizando", uninstall: "Desinstalando" }[op];
    status = `${verb} ${e.name}…`;
    try {
      if (op === "install") await api.installExtension(e.pkgName);
      if (op === "update") await api.updateExtension(e.pkgName);
      if (op === "uninstall") await api.uninstallExtension(e.pkgName);
      exts = await api.listExtensions(false);
      const done = { install: "instalada", update: "actualizada", uninstall: "desinstalada" }[op];
      status = `${e.name} ${done}.`;
    } catch (err) { error = errorText(err); status = ""; }
    finally { working[e.pkgName] = false; }
  }
</script>

<svelte:head><title>Extensiones · Rumi</title></svelte:head>

<div class="head">
  <h1 tabindex="-1">Extensiones</h1>
  <div class="head-actions">
  <a class="btn" href="/repos"><FolderGit2 /> Repositorios</a>
  <button type="button" class:spinning={loading} onclick={() => load(true)} disabled={loading || engine.status.state !== "ready"}>
    <RefreshCw /> {loading ? "Actualizando…" : "Buscar actualizaciones"}
  </button>
  </div>
</div>

<p class="visually-hidden" role="status">{status}</p>

<ConfirmDialog
  bind:this={confirmDialog}
  title="¿Desinstalar extensión?"
  message={`Se desinstalará "${toUninstall?.name ?? ""}". Puedes volver a instalarla cuando quieras.`}
  confirmLabel="Desinstalar"
  danger
/>

{#if !hasRepos}
  <EmptyState icon={FolderGit2} title="No hay repositorios de extensiones">
    <p>Para leer manga, primero agrega un repositorio y después instala aquí las extensiones que quieras.</p>
    <a class="btn primary" href="/repos"><FolderGit2 /> Agregar un repositorio</a>
  </EmptyState>
{:else}
  <!-- Filtran en vivo, sin enviar nada: por eso no hay botón de envío. -->
  <search class="filters">
    <div class="field">
      <label for="ext-filter">Buscar</label>
      <span class="input-icon"><Search /><input id="ext-filter" type="search" bind:value={filter} autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" /></span>
    </div>
    <div class="field">
      <label for="ext-lang">Idioma</label>
      <select id="ext-lang" bind:value={lang}>
        <option value="all">Todos</option>
        {#each langs as l}<option value={l}>{l}</option>{/each}
      </select>
    </div>
    <div class="check">
      <input id="ext-nsfw" type="checkbox" bind:checked={showNsfw} />
      <label for="ext-nsfw">Mostrar +18</label>
    </div>
  </search>

  {#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}
  {#if engine.status.state !== "ready" || (loading && exts.length === 0)}
    <p class="muted wait"><LoaderCircle class="spin" /> {engine.status.state !== "ready" ? "Esperando al motor…" : "Cargando extensiones…"}</p>
  {/if}

  {#snippet row(e: Extension)}
    <li>
      {#if e.iconUrl}
        <img src={e.iconUrl} alt="" loading="lazy" width="36" height="36" />
      {:else}
        <div class="icon" aria-hidden="true"><Puzzle /></div>
      {/if}
      <div class="info">
        <span class="name">{e.name}</span>
        <span class="muted small">{e.lang} · v{e.versionName}{e.isNsfw ? " · +18" : ""}</span>
      </div>
      {#if e.isInstalled}
        {#if e.hasUpdate}
          <button type="button" class="primary" disabled={working[e.pkgName]} onclick={() => act(e, "update")}>
            <ArrowUpCircle /> Actualizar<span class="visually-hidden"> {e.name}</span>
          </button>
        {/if}
        <button type="button" class="ghost" disabled={working[e.pkgName]} onclick={() => act(e, "uninstall")}>
          <Trash2 /> Desinstalar<span class="visually-hidden"> {e.name}</span>
        </button>
      {:else}
        <button type="button" class:spinning={working[e.pkgName]} disabled={working[e.pkgName]} onclick={() => act(e, "install")}>
          {#if working[e.pkgName]}<LoaderCircle /> Instalando…{:else}<Download /> Instalar{/if}<span class="visually-hidden"> {e.name}</span>
        </button>
      {/if}
    </li>
  {/snippet}

  <div aria-busy={loading}>
    {#if installed.length}
      <h2>Instaladas ({installed.length})</h2>
      <ul>{#each installed as e (e.pkgName)}{@render row(e)}{/each}</ul>
    {/if}
    <h2>Disponibles ({available.length})</h2>
    <ul>{#each available.slice(0, LIMIT) as e (e.pkgName)}{@render row(e)}{/each}</ul>
    {#if available.length > LIMIT}
      <p class="muted">Mostrando {LIMIT} de {available.length}. Usa el buscador para encontrar más.</p>
    {/if}
  </div>
{/if}

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem 1rem; flex-wrap: wrap; }
  .head-actions { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .filters { display: flex; flex-wrap: wrap; gap: 0.75rem 1rem; align-items: end; margin-bottom: 0.5rem; }
  .field { display: grid; gap: 0.2rem; }
  .field label { font-weight: 600; font-size: 0.8rem; }
  .field input { inline-size: min(18rem, 100%); }
  .check { display: flex; align-items: center; gap: 0.4rem; min-block-size: 2.25rem; }
  .input-icon { position: relative; display: flex; align-items: center; }
  .input-icon :global(.lucide-icon) { position: absolute; inset-inline-start: 0.7rem; color: var(--muted); pointer-events: none; }
  .input-icon input { padding-inline-start: 2.2rem; }
  .wait { display: flex; align-items: center; gap: 0.5rem; }
  .wait :global(.spin), .spinning :global(.lucide-icon) { animation: spin 1s linear infinite; }
  @keyframes spin { to { rotate: 360deg; } }
  h2 { color: var(--muted); }
  ul { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.4rem; }
  /* Filas fuera de la primera pantalla: no se dibujan hasta acercarse. */
  li:nth-child(n + 15) { content-visibility: auto; contain-intrinsic-size: auto 3.25rem; }
  li {
    display: flex; align-items: center; gap: 0.85rem; background: var(--surface);
    padding: 0.6rem 0.85rem; border-radius: var(--radius); border: 1px solid transparent;
    transition: border-color 0.2s;
  }
  li:hover { border-color: color-mix(in oklab, var(--accent) 40%, transparent); }
  img, .icon { inline-size: 40px; block-size: 40px; border-radius: 10px; background: var(--surface-2); flex-shrink: 0; }
  .icon { display: grid; place-items: center; color: var(--muted); }
  .info { flex: 1; display: flex; flex-direction: column; min-inline-size: 0; }
  .name { font-weight: 600; }
  .small { font-size: 0.75rem; }
  /* Ventanas angostas: los botones bajan a su propia línea. */
  @media (width < 40rem) {
    li { flex-wrap: wrap; gap: 0.6rem; }
    .info { flex-basis: calc(100% - 40px - 0.6rem); }
    li > :last-child { margin-inline-start: auto; }
  }
</style>
