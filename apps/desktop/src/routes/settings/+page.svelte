<script lang="ts">
  import { settings, system, THEMES, COVER_SIZE, type Scheme, type GridStyle } from "$lib/settings.svelte";
  import { Monitor, Sun, Moon, Check, Palette, LayoutGrid, BookOpenText, Rows3, Grid2x2 } from "@lucide/svelte";

  const schemes: { id: Scheme; label: string; icon: typeof Sun }[] = [
    { id: "system", label: "Sistema", icon: Monitor },
    { id: "light", label: "Claro", icon: Sun },
    { id: "dark", label: "Oscuro", icon: Moon },
  ];
  const gridStyles: { id: GridStyle; label: string; hint: string; icon: typeof Sun }[] = [
    { id: "comfortable", label: "Cómoda", hint: "Título bajo la portada", icon: Rows3 },
    { id: "compact", label: "Compacta", hint: "Título sobre la portada", icon: Grid2x2 },
  ];
  const darkNow = $derived(settings.scheme === "dark" || (settings.scheme === "system" && system.dark));
  const swatch = (hue: number, chroma: number, l: number) => `oklch(${l} ${chroma} ${hue})`;
</script>

<svelte:head><title>Ajustes · Rumi</title></svelte:head>

<h1 tabindex="-1">Ajustes</h1>

<section aria-labelledby="look">
  <h2 id="look"><Palette /> Apariencia</h2>

  <fieldset>
    <legend>Modo</legend>
    <div class="choices schemes">
      {#each schemes as s}
        <label class="choice">
          <input type="radio" name="scheme" value={s.id} bind:group={settings.scheme} />
          <s.icon />
          <span>
            {s.label}
            {#if s.id === "system"}<small class="muted">(ahora {system.dark ? "oscuro" : "claro"})</small>{/if}
          </span>
        </label>
      {/each}
    </div>
  </fieldset>

  <div class="check">
    <input id="amoled" type="checkbox" bind:checked={settings.amoled} aria-describedby="amoled-hint" />
    <label for="amoled">Fondo negro puro</label>
  </div>
  <p id="amoled-hint" class="hint muted">
    Para pantallas OLED: en modo oscuro el fondo pasa a negro total.
    {#if !darkNow}<br />Ahora estás en modo claro, así que no se nota.{/if}
  </p>

  <fieldset>
    <legend>Tema de color</legend>
    <div class="choices themes">
      {#each THEMES as t}
        <label class="choice theme" style:--sw-hue={t.hue} style:--sw-chroma={t.chroma}>
          <input type="radio" name="theme" value={t.id} bind:group={settings.theme} />
          <!-- Muestra del tema: una mini pantalla con sus colores. -->
          <span class="preview" aria-hidden="true">
            <span class="bar" style:background={`linear-gradient(135deg, ${swatch(t.hue, t.chroma, darkNow ? 0.78 : 0.5)}, ${swatch(t.hue + 45, t.chroma, darkNow ? 0.74 : 0.52)})`}></span>
            <span class="line"></span>
            <span class="line short"></span>
            <span class="dot" style:background={swatch(t.hue, t.chroma, darkNow ? 0.78 : 0.5)}></span>
          </span>
          <span class="name"><Check class="tick" />{t.name}</span>
        </label>
      {/each}
    </div>
  </fieldset>
</section>

<section aria-labelledby="lib">
  <h2 id="lib"><LayoutGrid /> Biblioteca y explorar</h2>
  <fieldset>
    <legend>Cuadrícula</legend>
    <div class="choices schemes">
      {#each gridStyles as g}
        <label class="choice">
          <input type="radio" name="grid" value={g.id} bind:group={settings.gridStyle} />
          <g.icon />
          <span>{g.label}<small class="muted">{g.hint}</small></span>
        </label>
      {/each}
    </div>
  </fieldset>
  <div class="slider">
    <label for="cover-size">Tamaño de las portadas</label>
    <div class="row">
      <input
        id="cover-size"
        type="range"
        min={COVER_SIZE.min}
        max={COVER_SIZE.max}
        step="0.5"
        bind:value={settings.coverSize}
        style:--control-value={settings.coverSize}
        aria-valuetext={`${Math.round((settings.coverSize / COVER_SIZE.default) * 100)} %`}
      />
      <output for="cover-size">{Math.round((settings.coverSize / COVER_SIZE.default) * 100)} %</output>
    </div>
  </div>
</section>

<section aria-labelledby="reader">
  <h2 id="reader"><BookOpenText /> Lector</h2>
  <div class="field">
    <label for="reader-default">Modo de lectura</label>
    <select id="reader-default" bind:value={settings.readerMode}>
      <option value="rtl">Paginado, de derecha a izquierda (manga)</option>
      <option value="ltr">Paginado, de izquierda a derecha</option>
      <option value="webtoon">Vertical continuo (webtoon)</option>
    </select>
  </div>
</section>

<style>
  section {
    background: var(--surface); border-radius: 16px; padding: 1.1rem clamp(0.9rem, 3vw, 1.4rem) 1.4rem;
    margin-bottom: 1.25rem; max-inline-size: 52rem;
    box-shadow: 0 1px 3px var(--shadow);
    animation: rise-in 0.4s var(--ease-out) both;
  }
  section:nth-of-type(2) { animation-delay: 60ms; }
  section:nth-of-type(3) { animation-delay: 120ms; }
  h2 { display: flex; align-items: center; gap: 0.5rem; margin-top: 0.2rem; font-size: 1.05rem; }
  h2 :global(.lucide-icon) { color: var(--accent); }
  fieldset { border: 0; padding: 0; margin: 0 0 1.25rem; }
  legend { font-weight: 650; margin-bottom: 0.5rem; padding: 0; }
  .hint { margin: 0.25rem 0 1.25rem 1.6rem; font-size: 0.8rem; }
  .check { display: flex; align-items: center; gap: 0.5rem; }

  /* Tarjetas de opción: el radio real queda dentro de la etiqueta (accesible
     y usable con teclado); la tarjeta marca su estado con borde y ✓. */
  .choices { display: grid; gap: 0.6rem; }
  .schemes { grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr)); }
  .themes { grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); }
  .choice {
    position: relative; display: flex; align-items: center; gap: 0.6rem;
    padding: 0.75rem 0.9rem; border-radius: var(--radius); cursor: pointer;
    background: var(--surface-2); border: 2px solid transparent;
    translate: 0; transition: border-color 0.2s, translate 0.25s var(--ease-out), background-color 0.2s;
  }
  .choice:hover { translate: 0 -2px; border-color: color-mix(in oklab, var(--accent) 45%, transparent); }
  .choice:has(input:checked) { border-color: var(--accent); background: var(--accent-soft); }
  .choice:has(input:focus-visible) { outline: 2px solid var(--focus); outline-offset: 2px; }
  .choice input { position: absolute; opacity: 0; inset: 0; margin: 0; cursor: pointer; }
  .choice small { display: block; font-size: 0.75rem; }

  .theme { flex-direction: column; align-items: stretch; padding: 0.6rem; gap: 0.5rem; }
  .preview {
    position: relative; display: grid; gap: 0.3rem; padding: 0.55rem;
    border-radius: 8px; background: var(--bg); block-size: 3.6rem; align-content: start;
  }
  .preview .bar { block-size: 0.7rem; border-radius: 99px; inline-size: 70%; }
  .preview .line { block-size: 0.35rem; border-radius: 99px; background: color-mix(in oklab, var(--text) 20%, transparent); }
  .preview .line.short { inline-size: 55%; }
  .preview .dot { position: absolute; inset: auto 0.55rem 0.55rem auto; inline-size: 1.1rem; block-size: 1.1rem; border-radius: 50%; }
  .name { display: flex; align-items: center; gap: 0.35rem; font-weight: 600; }
  .name :global(.tick) { display: none; color: var(--accent); }
  .theme:has(input:checked) .name :global(.tick) { display: block; }

  .field { display: grid; gap: 0.3rem; max-inline-size: 26rem; }
  .field label, .slider label { font-weight: 650; }
  .slider { max-inline-size: 30rem; }
  .row { display: flex; align-items: center; gap: 1rem; }
  output { min-inline-size: 3.5rem; text-align: end; font-variant-numeric: tabular-nums; color: var(--muted); }

  /* Deslizador nativo con estilo propio: pista, relleno y pulgar. */
  input[type="range"] {
    --slider-track-size: 0.45rem;
    --slider-thumb-size: 1.2rem;
    --attr-min: attr(min type(<number>), 0);
    --attr-max: attr(max type(<number>), 100);
    --slider-progress: calc(progress(var(--control-value), var(--attr-min), var(--attr-max)) * 100%);
    appearance: none; flex: 1; block-size: 2.5rem; margin: 0; padding: 0; border: 0; border-radius: 0;
    background: transparent; cursor: pointer;
  }
  input[type="range"]::-webkit-slider-runnable-track {
    block-size: var(--slider-track-size); border-radius: 99px;
    background: linear-gradient(to right, var(--accent) var(--slider-progress), var(--control-border) var(--slider-progress));
  }
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none;
    inline-size: var(--slider-thumb-size); block-size: var(--slider-thumb-size);
    margin-block-start: calc((var(--slider-track-size) - var(--slider-thumb-size)) / 2);
    border-radius: 50%; background: var(--accent); border: 3px solid var(--surface);
    box-shadow: 0 1px 4px var(--shadow);
    transition: scale 0.15s var(--ease-out); scale: 1;
  }
  input[type="range"]:active::-webkit-slider-thumb { scale: 1.15; }
  input[type="range"]::-moz-range-track { block-size: var(--slider-track-size); border-radius: 99px; background: var(--control-border); }
  input[type="range"]::-moz-range-progress { block-size: var(--slider-track-size); border-radius: 99px; background: var(--accent); }
  input[type="range"]::-moz-range-thumb { inline-size: var(--slider-thumb-size); block-size: var(--slider-thumb-size); border-radius: 50%; background: var(--accent); border: 3px solid var(--surface); }
  input[type="range"]:focus-visible { outline: 2px solid var(--focus); outline-offset: 4px; }

  @media (forced-colors: active) {
    .choice:has(input:checked) { border-color: Highlight; }
  }
</style>
