<script lang="ts" module>
  import type { Filter, FilterChange, SortSelection, TriState } from "./api";

  /** Valor actual de cada filtro (misma posición que en la lista de la fuente). */
  export type FilterValue = string | boolean | number | TriState | SortSelection | null | FilterValue[];

  export function defaults(filters: Filter[]): FilterValue[] {
    return filters.map((f) => {
      switch (f.type) {
        case "text": case "checkBox": case "triState": case "select": return f.default;
        case "sort": return f.default ? { ...f.default } : null;
        case "group": return defaults(f.filters);
        default: return null;
      }
    });
  }

  /** Solo lo que difiere del valor por defecto, en el formato que espera el motor. */
  export function changes(filters: Filter[], values: FilterValue[]): FilterChange[] {
    const out: FilterChange[] = [];
    filters.forEach((f, position) => {
      const v = values[position];
      switch (f.type) {
        case "text": if (v !== f.default) out.push({ position, textState: v as string }); break;
        case "checkBox": if (v !== f.default) out.push({ position, checkBoxState: v as boolean }); break;
        case "triState": if (v !== f.default) out.push({ position, triState: v as TriState }); break;
        case "select": if (v !== f.default) out.push({ position, selectState: v as number }); break;
        case "sort": {
          const s = v as SortSelection | null;
          if (s && (s.index !== f.default?.index || s.ascending !== f.default?.ascending)) out.push({ position, sortState: s });
          break;
        }
        case "group":
          for (const c of changes(f.filters, v as FilterValue[])) out.push({ position, groupChange: c });
          break;
      }
    });
    return out;
  }
</script>

<script lang="ts">
  import { Check, X, Minus, ArrowUpNarrowWide, ArrowDownWideNarrow, RotateCcw } from "@lucide/svelte";

  let {
    filters,
    values = $bindable(),
    dialog = $bindable(),
    onapply,
  }: {
    filters: Filter[];
    values: FilterValue[];
    dialog?: HTMLDialogElement;
    onapply: () => void;
  } = $props();

  const TRI_NEXT: Record<TriState, TriState> = { IGNORE: "INCLUDE", INCLUDE: "EXCLUDE", EXCLUDE: "IGNORE" };
  const TRI_LABEL: Record<TriState, string> = { IGNORE: "sin filtrar", INCLUDE: "incluido", EXCLUDE: "excluido" };

  function reset() { values = defaults(filters); groupQuery = {}; }

  // Grupos largos (géneros): texto para buscar dentro y etiquetas de lo elegido.
  let groupQuery = $state<Record<string, string>>({});
  const SEARCHABLE = 12;
  const norm = (t: string) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const isOn = (f: Filter, v: FilterValue) =>
    (f.type === "checkBox" || f.type === "triState") && v !== f.default;
  const offValue = (f: Filter): FilterValue =>
    f.type === "checkBox" ? false : f.type === "triState" ? "IGNORE" : null;
  function apply(e: SubmitEvent) {
    e.preventDefault();
    dialog?.close();
    onapply();
  }
  const id = (path: number[]) => `flt-${path.join("-")}`;
</script>

<!-- Modal (bloquea la página) y se cierra con Esc o tocando fuera (closedby="any"). -->
<dialog bind:this={dialog} class="sheet" closedby="any" aria-labelledby="filters-title">
  <form onsubmit={apply}>
    <header>
      <h1 id="filters-title">Filtros</h1>
      <button type="button" class="ghost icon-only" onclick={() => dialog?.close()} aria-label="Cerrar filtros" title="Cerrar"><X /></button>
    </header>

    <div class="body">
      {#snippet field(f: Filter, path: number[], vals: FilterValue[], i: number)}
        {#if f.type === "header"}
          <p class="note">{f.name}</p>
        {:else if f.type === "separator"}
          <hr />
        {:else if f.type === "text"}
          <div class="field">
            <label for={id(path)}>{f.name}</label>
            <input id={id(path)} type="text" bind:value={vals[i]} autocomplete="off" spellcheck="false" />
          </div>
        {:else if f.type === "checkBox"}
          <label class="chip-toggle">
            <input type="checkbox" bind:checked={vals[i] as boolean} />
            <span class="mark" aria-hidden="true"><Check /></span>
            {f.name}
          </label>
        {:else if f.type === "triState"}
          {@const state = vals[i] as TriState}
          <!-- Tres estados: sin filtrar → incluir → excluir. El estado va en el nombre. -->
          <button
            type="button" class="tri" data-state={state}
            aria-label={`${f.name}: ${TRI_LABEL[state]}`}
            onclick={() => (vals[i] = TRI_NEXT[state])}
          >
            <span class="mark" aria-hidden="true">
              {#if state === "INCLUDE"}<Check />{:else if state === "EXCLUDE"}<Minus />{/if}
            </span>
            {f.name}
          </button>
        {:else if f.type === "select"}
          <div class="field">
            <label for={id(path)}>{f.name}</label>
            <select id={id(path)} bind:value={vals[i]} aria-describedby={f.values.length > SEARCHABLE ? `${id(path)}-hint` : undefined}>
              {#each f.values as v, j}<option value={j}>{v}</option>{/each}
            </select>
            {#if f.values.length > SEARCHABLE}
              <!-- La lista la define la extensión: si es de una opción, el sitio
                   solo busca por una a la vez y no se puede mandar más. -->
              <p class="hint" id={`${id(path)}-hint`}>Esta fuente busca por una sola opción a la vez.</p>
            {/if}
          </div>
        {:else if f.type === "sort"}
          {@const s = vals[i] as SortSelection | null}
          <div class="field">
            <label for={id(path)}>{f.name}</label>
            <div class="sort">
              <select
                id={id(path)}
                value={s?.index ?? -1}
                onchange={(e) => {
                  const index = Number(e.currentTarget.value);
                  vals[i] = index < 0 ? null : { index, ascending: s?.ascending ?? false };
                }}
              >
                {#if !f.default}<option value={-1}>Por defecto</option>{/if}
                {#each f.values as v, j}<option value={j}>{v}</option>{/each}
              </select>
              <button
                type="button" class="ghost order" disabled={!s} aria-pressed={s?.ascending ?? false}
                onclick={() => s && (vals[i] = { ...s, ascending: !s.ascending })}
              >
                {#if s?.ascending}<ArrowUpNarrowWide /> Ascendente{:else}<ArrowDownWideNarrow /> Descendente{/if}
              </button>
            </div>
          </div>
        {:else if f.type === "group"}
          {@const sub = vals[i] as FilterValue[]}
          {@const key = id(path)}
          {@const chosen = f.filters.map((c, j) => ({ c, j })).filter(({ c, j }) => isOn(c, sub[j]))}
          {@const q = norm(groupQuery[key] ?? "")}
          {@const tagged = f.filters.length > SEARCHABLE}
          <fieldset>
            <legend>{f.name}{#if chosen.length}<span class="count">{` (${chosen.length})`}</span>{/if}</legend>
            {#if tagged && !chosen.length}
              <p class="tags empty">Ninguno elegido</p>
            {:else if chosen.length}
              <!-- Lo elegido queda arriba como etiquetas, cada una con su ✕. La
                   fila tiene alto fijo (una línea que se desliza de lado): si
                   creciera, empujaría la lista y el siguiente toque caería en
                   otro género. -->
              <ul class="tags" aria-label={`${f.name} elegidos`}>
                {#each chosen as { c, j } (j)}
                  {@const excluded = sub[j] === "EXCLUDE"}
                  <li class="tag" class:excluded>
                    <span>{#if excluded}<span class="visually-hidden">Sin </span>{/if}{c.name}</span>
                    <button type="button" class="ghost" aria-label={`Quitar ${c.name}`} onclick={() => (sub[j] = offValue(c))}><X /></button>
                  </li>
                {/each}
              </ul>
            {/if}
            {#if f.filters.length > SEARCHABLE}
              <input
                class="group-search" type="search" placeholder={`Buscar en ${f.name.toLowerCase()}`}
                aria-label={`Buscar en ${f.name}`} bind:value={groupQuery[key]}
                autocomplete="off" spellcheck="false"
              />
            {/if}
            {#if f.filters.some((c) => c.type === "triState")}
              <p class="hint">Toca una vez para incluir y otra para excluir.</p>
            {/if}
            <div class="chips">
              {#each f.filters as c, j}
                {#if !q || norm(c.name).includes(q)}
                  {@render field(c, [...path, j], sub, j)}
                {/if}
              {/each}
            </div>
          </fieldset>
        {/if}
      {/snippet}

      {#each filters as f, i}
        {@render field(f, [i], values, i)}
      {/each}
    </div>

    <footer>
      <button type="button" class="ghost" onclick={reset}><RotateCcw /> Restablecer</button>
      <button type="submit" class="primary">Filtrar</button>
    </footer>
  </form>
</dialog>

<style>
  /* Panel lateral a la derecha; en pantallas angostas sube desde abajo. */
  .sheet {
    margin: 0 0 0 auto; inset-block: 0; block-size: 100dvh; max-block-size: 100dvh;
    inline-size: min(26rem, 100dvw); max-inline-size: 100dvw;
    padding: 0; border: 0; border-radius: 18px 0 0 18px;
    background: var(--surface); color: var(--text);
    box-shadow: -12px 0 40px -12px var(--shadow);
  }
  .sheet:modal { overscroll-behavior: contain; }
  .sheet::backdrop {
    background: rgb(0 0 0 / 0.45); backdrop-filter: blur(3px);
    overflow: hidden; overscroll-behavior: contain;
  }
  @media (prefers-reduced-motion: no-preference) {
    .sheet[open] { animation: slide-in 0.3s var(--ease-out); }
    .sheet[open]::backdrop { animation: fade-in 0.3s ease-out; }
  }
  @keyframes slide-in { from { translate: 100% 0; } }
  @keyframes slide-up { from { translate: 0 100%; } }
  @media (width < 40rem) {
    .sheet {
      margin: auto 0 0; inline-size: 100dvw; block-size: auto; max-block-size: 88dvh;
      border-radius: 18px 18px 0 0;
    }
  }
  @media (width < 40rem) and (prefers-reduced-motion: no-preference) {
    .sheet[open] { animation: slide-up 0.3s var(--ease-out); }
  }

  form { display: grid; grid-template-rows: auto 1fr auto; block-size: 100%; max-block-size: inherit; }
  header, footer { display: flex; align-items: center; gap: 0.5rem; padding: 0.9rem 1.1rem; }
  header { justify-content: space-between; border-block-end: 1px solid var(--surface-2); }
  header h1 { margin: 0; font-size: 1.15rem; }
  footer { justify-content: space-between; border-block-start: 1px solid var(--surface-2); }
  .body { overflow-y: auto; padding: 1rem 1.1rem; display: grid; gap: 1rem; align-content: start; }

  .note { margin: 0; font-size: 0.8rem; color: var(--muted); background: var(--surface-2); padding: 0.55rem 0.7rem; border-radius: 10px; }
  hr { inline-size: 100%; border: 0; border-block-start: 1px solid var(--surface-2); margin: 0; }
  .field { display: grid; gap: 0.3rem; }
  .field label { font-weight: 650; font-size: 0.88rem; }
  .sort { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .sort select { flex: 1; min-inline-size: 10rem; }
  .order[aria-pressed="true"] { color: var(--accent); }
  fieldset { border: 0; margin: 0; padding: 0; min-inline-size: 0; }
  legend { font-weight: 650; font-size: 0.88rem; padding: 0; margin-block-end: 0.5rem; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .count { color: var(--muted); font-weight: 550; }
  .hint { margin: 0.1rem 0 0.4rem; font-size: 0.78rem; color: var(--muted); }
  .group-search { inline-size: 100%; box-sizing: border-box; margin-block-end: 0.5rem; }

  /* Etiquetas de lo elegido: rellenas (incluido) o tachadas en rojo (excluido). */
  .tags {
    list-style: none; margin: 0 0 0.6rem; padding: 0 0 0.2rem; display: flex; gap: 0.35rem;
    block-size: 2.15rem; box-sizing: content-box; align-items: center;
    overflow-x: auto; overscroll-behavior-x: contain; scrollbar-width: thin;
  }
  .tags.empty { color: var(--muted); font-size: 0.8rem; }
  .tag { flex: none; }
  .tag {
    display: inline-flex; align-items: center; gap: 0.1rem;
    padding-inline-start: 0.7rem; border-radius: 99px;
    background: var(--accent); color: var(--on-accent); font-size: 0.8rem; font-weight: 650;
    animation: tag-in 0.18s var(--ease-out);
  }
  .tag.excluded { background: var(--danger); text-decoration: line-through; }
  .tag button {
    min-block-size: 0; inline-size: 1.9rem; block-size: 1.9rem; padding: 0;
    border-radius: 50%; color: inherit;
  }
  .tag button:hover:not(:disabled) { background: rgb(0 0 0 / 0.15); color: inherit; }
  .tag button :global(.lucide-icon) { inline-size: 0.9rem; block-size: 0.9rem; }
  @keyframes tag-in { from { scale: 0.6; opacity: 0; } }

  /* Casillas y tri-estados con forma de chip. La casilla real queda dentro de
     la etiqueta (y por encima, transparente), así que sigue siendo accesible. */
  .chip-toggle, .tri {
    position: relative; display: inline-flex; align-items: center; gap: 0.35rem;
    min-block-size: 2.25rem; padding: 0.3rem 0.75rem 0.3rem 0.45rem;
    border-radius: 99px; border: 1px solid var(--control-border);
    background: var(--surface-2); color: var(--text); font: inherit; font-size: 0.82rem; font-weight: 550;
    cursor: pointer; transition: background-color 0.15s, border-color 0.15s;
  }
  .chip-toggle input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer; }
  .chip-toggle:has(input:focus-visible) { outline: 2px solid var(--focus); outline-offset: 2px; }
  .mark {
    display: grid; place-items: center; inline-size: 1.15rem; block-size: 1.15rem;
    border-radius: 50%; border: 1.5px solid var(--control-border);
  }
  .mark :global(.lucide-icon) { inline-size: 0.8rem; block-size: 0.8rem; scale: 0; transition: scale 0.15s var(--ease-out); }
  .chip-toggle:has(input:checked), .tri[data-state="INCLUDE"] {
    background: var(--accent-soft); border-color: var(--accent);
  }
  .chip-toggle:has(input:checked) .mark, .tri[data-state="INCLUDE"] .mark { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  .tri[data-state="EXCLUDE"] { border-color: var(--danger); background: color-mix(in oklab, var(--danger) 14%, var(--surface-2)); text-decoration: line-through; }
  .tri[data-state="EXCLUDE"] .mark { background: var(--danger); border-color: var(--danger); color: #fff; }
  .chip-toggle:has(input:checked) .mark :global(.lucide-icon),
  .tri:not([data-state="IGNORE"]) .mark :global(.lucide-icon) { scale: 1; }

  @media (forced-colors: active) {
    .tag { border: 1px solid CanvasText; }
    .chip-toggle:has(input:checked), .tri:not([data-state="IGNORE"]) { border: 2px solid Highlight; }
  }
</style>
