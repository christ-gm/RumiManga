<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type ExtensionRepo } from "$lib/api";
  import ConfirmDialog from "$lib/ConfirmDialog.svelte";
  import { fieldValidation } from "$lib/fieldValidation";
  import EmptyState from "$lib/EmptyState.svelte";
  import { FolderGit2, SearchCheck, Plus, Trash2, ShieldCheck, Globe, TriangleAlert, Link, ArrowLeft } from "@lucide/svelte";

  let repos = $state<ExtensionRepo[]>([]);
  let input = $state("");
  let preview = $state<ExtensionRepo | null>(null);
  let error = $state("");
  let status = $state("");
  let busy = $state(false);
  let toRemove = $state<ExtensionRepo | null>(null);
  let confirmDialog: ConfirmDialog;
  let previewHeading = $state<HTMLElement>();
  let form = $state<HTMLFormElement>();

  const load = async () => (repos = await api.listRepos());
  onMount(load);

  async function check(e: SubmitEvent) {
    e.preventDefault();
    error = ""; preview = null; busy = true;
    status = "Comprobando repositorio…";
    try {
      preview = await api.previewRepo(input);
      status = `Repositorio encontrado: ${preview.name}.`;
      queueMicrotask(() => previewHeading?.focus());
    } catch (err) {
      error = errorText(err);
      status = "";
    } finally { busy = false; }
  }

  async function confirmAdd() {
    if (!preview) return;
    busy = true;
    try {
      await api.addRepo(preview);
      status = `Repositorio "${preview.name}" agregado.`;
      preview = null;
      // reset() y no input = "": vaciar el campo por código deja al navegador
      // creyendo que el usuario lo dejó vacío (:user-invalid) y mostraría el error.
      form?.reset();
      input = "";
      await load();
    } catch (err) { error = errorText(err); }
    finally { busy = false; }
  }

  async function remove(r: ExtensionRepo) {
    toRemove = r;
    if (!(await confirmDialog.ask())) return;
    try {
      await api.removeRepo(r.indexUrl);
      status = `Repositorio "${r.name}" quitado.`;
      await load();
    } catch (err) { error = errorText(err); }
  }
</script>

<svelte:head><title>Repositorios · Rumi</title></svelte:head>

<a class="btn ghost back" href="/extensions"><ArrowLeft /> Extensiones</a>
<h1 tabindex="-1">Repositorios de extensiones</h1>
<p class="intro muted">
  La app no trae fuentes. Agrega un repositorio de extensiones compatible con Mihon y después
  instala las extensiones que quieras. Solo agrega repositorios en los que confíes: sus
  extensiones ejecutan código en tu equipo.
</p>

<form bind:this={form} use:fieldValidation onsubmit={check} aria-labelledby="add-title">
  <h2 id="add-title">Agregar repositorio</h2>
  <label for="repo-url">URL del repositorio</label>
  <p id="repo-url-hint" class="hint muted">
    Termina en <code>index.min.json</code>, o un link <code>tachiyomi://add-repo?url=…</code>
  </p>
  <div class="row">
    <input
      id="repo-url"
      name="repo-url"
      type="url"
      required
      bind:value={input}
      aria-describedby="repo-url-hint"
      data-error="repo-url-error"
      autocomplete="off"
      autocorrect="off"
      autocapitalize="none"
      spellcheck="false"
      enterkeyhint="go"
    />
    <button type="submit" disabled={busy}><SearchCheck /> Comprobar</button>
  </div>
  <p id="repo-url-error" class="error-msg">
    <span aria-hidden="true">⚠</span> Error: escribe una URL completa, por ejemplo https://…/index.min.json
  </p>
</form>

<p class="visually-hidden" role="status">{status}</p>
{#if error}<p class="error" role="alert"><TriangleAlert /> {error}</p>{/if}

{#if preview}
  <section class="preview" aria-labelledby="preview-title">
    <h2 id="preview-title" tabindex="-1" bind:this={previewHeading}><FolderGit2 /> {preview.name}</h2>
    <dl>
      <dt><Link /> Índice</dt><dd>{preview.indexUrl}</dd>
      {#if preview.website}<dt><Globe /> Sitio</dt><dd>{preview.website}</dd>{/if}
      {#if preview.signingKeyFingerprint}
        <dt><ShieldCheck /> Huella de firma</dt><dd><code>{preview.signingKeyFingerprint}</code></dd>
      {/if}
    </dl>
    <div class="actions">
      <button type="button" class="primary" onclick={confirmAdd} disabled={busy}><Plus /> Agregar repositorio</button>
      <button type="button" onclick={() => (preview = null)}>Cancelar</button>
    </div>
  </section>
{/if}

<ConfirmDialog
  bind:this={confirmDialog}
  title="¿Quitar repositorio?"
  message={`Se quitará "${toRemove?.name ?? ""}". Las extensiones ya instaladas se mantienen.`}
  confirmLabel="Quitar"
  danger
/>

<h2>Agregados</h2>
{#if repos.length === 0}
  <EmptyState icon={FolderGit2} title="Todavía no agregaste repositorios">
    <p>La app no trae fuentes: pega arriba la URL de un repositorio compatible con Mihon.</p>
  </EmptyState>
{:else}
  <ul>
    {#each repos as r (r.indexUrl)}
      <li>
        <span class="ricon" aria-hidden="true"><FolderGit2 /></span>
        <div class="info">
          <strong>{r.name}</strong>
          <span class="muted small">{r.indexUrl}</span>
        </div>
        <button type="button" class="ghost" onclick={() => remove(r)}>
          <Trash2 /> Quitar<span class="visually-hidden"> {r.name}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .back { margin: -0.5rem 0 0.75rem -0.6rem; }
  .intro { max-inline-size: 70ch; text-wrap: pretty; }
  form { max-inline-size: 45rem; margin: 1.25rem 0; }
  form h2 { margin-top: 0; }
  label { display: block; font-weight: 600; }
  .hint { margin: 0.15rem 0 0.4rem; font-size: 0.8rem; }
  .row { display: flex; gap: 0.5rem; }
  .row input { flex: 1; min-inline-size: 0; }
  /* El mensaje no es hermano del campo (el botón va al lado), así que se muestra con :has(). */
  form:has(#repo-url:user-invalid) #repo-url-error { display: block; }
  .preview {
    background: var(--surface); border: 1px solid var(--accent); border-radius: var(--radius);
    padding: 0.9rem 1rem; max-inline-size: 45rem;
  }
  .preview h2 { margin: 0 0 0.6rem; display: flex; align-items: center; gap: 0.5rem; }
  .preview h2 :global(.lucide-icon) { color: var(--accent); }
  .preview { animation: rise-in 0.35s var(--ease-out) both; box-shadow: 0 10px 30px -16px var(--shadow); }
  dt { display: flex; align-items: center; gap: 0.35rem; }
  .ricon { display: grid; place-items: center; inline-size: 2.5rem; block-size: 2.5rem; border-radius: 10px; background: var(--accent-soft); color: var(--accent); flex-shrink: 0; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; margin: 0; font-size: 0.8rem; }
  dt { color: var(--muted); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .actions { display: flex; gap: 0.5rem; margin-top: 0.8rem; }
  ul { list-style: none; padding: 0; max-inline-size: 45rem; }
  li {
    display: flex; justify-content: space-between; align-items: center; gap: 0.75rem;
    background: var(--surface); padding: 0.6rem 0.9rem; border-radius: var(--radius); margin-bottom: 0.5rem;
  }
  .info { display: flex; flex-direction: column; min-inline-size: 0; flex: 1; }
  .small { font-size: 0.75rem; overflow-wrap: anywhere; }
</style>
