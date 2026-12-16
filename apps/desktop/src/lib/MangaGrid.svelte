<script lang="ts">
  import type { Manga } from "./api";
  import { settings } from "./settings.svelte";
  import { CircleOff, Trash2 } from "@lucide/svelte";
  let { mangas, loading = false, onremove, unread }: {
    mangas: Manga[];
    loading?: boolean;
    /** Capítulos sin leer por clave de manga (solo en la biblioteca). */
    unread?: Record<string, number>;
    /** Para quitar entradas que el motor ya no tiene (sin clave). */
    onremove?: (m: Manga) => void;
  } = $props();

  // Las primeras portadas son lo primero que se ve: carga inmediata, y la
  // primera con prioridad alta. El resto se carga al acercarse con el scroll.
  const EAGER = 12;
  const SKELETONS = 12;

  // Al abrir un manga, su portada "viaja" hasta el detalle (view-transition-name
  // compartido con la portada de /manga). Solo una tarjeta lleva el nombre a la vez.
  function markCover(e: MouseEvent) {
    document.querySelectorAll<HTMLElement>(".card img").forEach((i) => (i.style.viewTransitionName = ""));
    const img = (e.currentTarget as HTMLElement).querySelector("img");
    if (img) img.style.viewTransitionName = "manga-cover";
  }
</script>

{#if loading && mangas.length === 0}
  <!-- Esqueleto: las mismas tarjetas, vacías, mientras llegan los resultados. -->
  <ul class="grid skeleton" data-style={settings.gridStyle} aria-busy="true" inert aria-hidden="true">
    {#each { length: SKELETONS }, i}
      <li style:--sibling-index={i + 1}>
        <article class="card"><div class="cover"><img alt="" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" /></div><h2>Cargando título</h2></article>
      </li>
    {/each}
  </ul>
{:else}
  <ul class="grid" data-style={settings.gridStyle}>
    {#each mangas as m, i (m.sourceId + m.url)}
      <li class:deferred={i >= EAGER} style:--sibling-index={i + 1}>
        {#if !m.key}
          <!-- El motor ya no tiene este manga (su extensión no está instalada o
               el motor rehízo su base de datos): no se puede abrir. -->
          <article class="card unavailable">
            <div class="cover"><div class="noimg"><CircleOff /></div></div>
            <h2 title={m.title}>{m.title}</h2>
            <p class="why">No disponible: instala de nuevo su fuente.</p>
            {#if onremove}
              <button type="button" class="ghost" onclick={() => onremove(m)} aria-label={`Quitar ${m.title} de la biblioteca`}><Trash2 /> Quitar</button>
            {/if}
          </article>
        {:else}
        <a href={`/manga?key=${encodeURIComponent(m.key)}`} onclick={markCover}>
          <article class="card">
            <div class="cover">
              {#if m.thumbnailUrl}
                <img
                  src={m.thumbnailUrl}
                  alt=""
                  loading={i < EAGER ? undefined : "lazy"}
                  fetchpriority={i === 0 ? "high" : undefined}
                />
              {:else}
                <div class="noimg"></div>
              {/if}
              {#if unread?.[m.key]}
                <span class="badge" title={`${unread[m.key]} sin leer`}>{unread[m.key]}<span class="visually-hidden"> capítulos sin leer</span></span>
              {/if}
            </div>
            <h2 title={m.title}>{m.title}</h2>
          </article>
        </a>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .grid {
    list-style: none; margin: 0; padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, var(--cover-min)), 1fr));
    gap: 1.1rem;
  }
  /* Entrada escalonada: cada tarjeta aparece un poco después de la anterior
     (tope de 12 pasos para que las últimas no esperen demasiado). */
  li {
    --stagger: 35ms;
    animation: rise-in 0.45s var(--ease-out) both;
    animation-delay: calc(min(var(--sibling-index), 12) * var(--stagger));
  }
  @supports (animation-delay: calc(sibling-index() * 0.1s)) {
    li { animation-delay: calc(min(sibling-index(), 12) * var(--stagger)); }
  }
  /* Tarjetas fuera de la primera pantalla: el navegador omite su render hasta
     que se acercan. contain-intrinsic-size evita saltos del scroll. */
  li.deferred { content-visibility: auto; contain-intrinsic-size: auto 15rem; }

  a { color: inherit; text-decoration: none; display: block; border-radius: var(--radius); }
  .card { display: grid; gap: 0.45rem; translate: 0; transition: translate 0.3s var(--ease-out); }
  .cover {
    position: relative; border-radius: var(--radius); overflow: hidden; background: var(--surface-2);
    box-shadow: 0 2px 8px -2px var(--shadow);
    transition: box-shadow 0.3s var(--ease-out);
  }
  img, .noimg {
    inline-size: 100%; aspect-ratio: 2 / 3; object-fit: cover; display: block;
    /* Identidad: el zoom del hover no cambia el contexto de apilamiento. */
    scale: 1; transition: scale 0.5s var(--ease-out);
  }
  .noimg { background: linear-gradient(135deg, var(--accent-soft), var(--surface-2)); display: grid; place-items: center; color: var(--muted); }
  /* Pendientes: arriba a la izquierda, sobre la portada (como en Mihon). */
  .badge {
    position: absolute; z-index: 1; inset-block-start: 0.45rem; inset-inline-start: 0.45rem;
    min-inline-size: 1.6rem; padding: 0.1rem 0.45rem; border-radius: 99px; box-sizing: border-box;
    background: var(--accent); color: var(--on-accent);
    font-size: 0.75rem; font-weight: 700; text-align: center; font-variant-numeric: tabular-nums;
    box-shadow: 0 2px 6px -1px rgb(0 0 0 / 0.45);
  }
  .unavailable .cover { opacity: 0.6; }
  .unavailable h2 { color: var(--muted); }
  .why { margin: 0; padding: 0 0.15rem; font-size: 0.72rem; color: var(--muted); }
  .unavailable button { justify-self: start; font-size: 0.78rem; padding: 0.3em 0.6em; }
  [data-style="compact"] .unavailable > :is(.why, button) { grid-area: auto; }
  h2 {
    margin: 0; padding: 0 0.15rem;
    font-size: 0.82rem; font-weight: 650; line-height: 1.3;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }

  /* Compacta (como en Mihon): el título va sobre la portada, con un degradado.
     z-index hace falta: la imagen escalada se pinta por encima del flujo normal. */
  [data-style="compact"] .card { gap: 0; }
  [data-style="compact"] .card > * { grid-area: 1 / 1; }
  [data-style="compact"] h2 {
    position: relative; z-index: 1; align-self: end;
    padding: 2.25rem 0.65rem 0.6rem; border-radius: 0 0 var(--radius) var(--radius);
    background: linear-gradient(transparent, rgb(0 0 0 / 0.88)); color: #fff;
    -webkit-line-clamp: 3; line-clamp: 3; pointer-events: none;
  }

  a:hover .card, a:focus-visible .card { translate: 0 -4px; }
  a:hover .cover, a:focus-visible .cover { box-shadow: 0 14px 28px -10px var(--shadow), 0 0 0 2px var(--accent); }
  a:hover h2 { color: var(--accent); }
  [data-style="compact"] a:hover h2 { color: #fff; }
  a:hover img { scale: 1.06; }
  a:focus-visible { outline-offset: 4px; }

  /* En el esqueleto el título es una barra (background-image y no background:
     el relleno de la barra, background-color, viene de app.css). */
  .skeleton h2 { --skeleton-tone: color-mix(in oklab, var(--text) 24%, var(--surface)); background-image: none; margin: 0 0.15rem; padding: 0; }
  [data-style="compact"].skeleton h2 { margin: 0 0.65rem 0.8rem; }

  @media (forced-colors: active) {
    [data-style="compact"] h2 { background: Canvas; color: CanvasText; }
    a:hover .cover, a:focus-visible .cover { outline: 2px solid Highlight; }
    .badge { background: Highlight; color: HighlightText; }
  }
</style>
