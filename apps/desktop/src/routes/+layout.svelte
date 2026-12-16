<script lang="ts">
  import "@fontsource/dela-gothic-one/latin-400.css";
  import "@fontsource/dela-gothic-one/latin-ext-400.css";
  import "../app.css";
  import logo from "$lib/assets/rumi.jpg";
  import { page } from "$app/state";
  import { afterNavigate, onNavigate } from "$app/navigation";
  import { onMount } from "svelte";
  import { engine, watchEngine } from "$lib/engine.svelte";
  import { watchSettings } from "$lib/settings.svelte";
  import { LibraryBig, History, Telescope, Blocks, Settings2, TriangleAlert } from "@lucide/svelte";

  let { children } = $props();
  onMount(watchEngine);
  watchSettings();

  // Repositorios no tiene botón propio: se configura una vez y vive dentro
  // de Extensiones (y la marca como página actual).
  const nav = [
    { href: "/", label: "Biblioteca", icon: LibraryBig },
    { href: "/history", label: "Historial", icon: History },
    { href: "/browse", label: "Explorar", icon: Telescope },
    { href: "/extensions", label: "Extensiones", icon: Blocks, also: ["/repos"] },
  ];
  const reading = $derived(page.url.pathname.startsWith("/reader"));
  const isCurrent = (href: string, also: string[] = []) =>
    href === "/" ? page.url.pathname === "/" : [href, ...also].some((h) => page.url.pathname.startsWith(h));

  // Transición entre pantallas con la View Transitions API (mejora progresiva:
  // sin soporte, la navegación ocurre al instante).
  onNavigate((navigation) => {
    if (!document.startViewTransition) return;
    return new Promise((resolve) => {
      document.startViewTransition(async () => {
        resolve();
        await navigation.complete;
      });
    });
  });

  // Las transiciones no mueven el foco: lo llevamos al título de la nueva pantalla.
  afterNavigate(({ from }) => {
    if (!from) return;
    document.querySelector<HTMLElement>("main h1, .reader h1")?.focus({ preventScroll: true });
  });
</script>

{#snippet link(n: { href: string; label: string; icon: typeof LibraryBig; also?: string[] })}
  <li>
    <a href={n.href} aria-current={isCurrent(n.href, n.also) ? "page" : undefined}>
      <n.icon /><span class="label">{n.label}</span>
    </a>
  </li>
{/snippet}

{#if reading}
  {@render children()}
{:else}
  <div class="shell">
    <nav aria-label="Principal">
      <a class="brand" href="/" aria-label="Rumi, ir a la biblioteca">
        <img class="logo" src={logo} alt="" width="40" height="40" /><span class="wordmark">Rumi</span>
      </a>
      <ul>
        {#each nav as n}{@render link(n)}{/each}
      </ul>
      <ul class="bottom">
        {@render link({ href: "/settings", label: "Ajustes", icon: Settings2 })}
      </ul>
      <div class="status" role="status" data-state={engine.status.state}>
        <span class="dot" aria-hidden="true"></span>
        <span class="label">
          {#if engine.status.state === "starting"}Iniciando motor…
          {:else if engine.status.state === "ready"}Motor listo
          {:else}Motor detenido{/if}
        </span>
      </div>
    </nav>
    <main>
      {#if engine.status.state === "failed"}
        <div class="banner" role="alert">
          <TriangleAlert />
          <span>No se pudo iniciar el motor de extensiones: {engine.status.message}</span>
        </div>
      {/if}
      {@render children()}
    </main>
  </div>
{/if}

<style>
  .shell { display: grid; grid-template-columns: minmax(12rem, 15rem) 1fr; block-size: 100dvh; }
  nav {
    background: var(--surface);
    border-inline-end: 1px solid color-mix(in oklab, var(--text) 8%, transparent);
    padding: 1.1rem 0.75rem; display: flex; flex-direction: column; gap: 0.25rem;
  }
  /* Marca: Reze como logo y "Rumi" en la gótica de títulos. El anillo toma el
     color del tema, así el logo cambia con el resto de la app. */
  nav a.brand {
    display: flex; align-items: center; gap: 0.7rem; margin: 0 0 1rem; padding: 0.25rem 0.5rem;
    border: 0; background: none; color: var(--text);
  }
  nav a.brand:hover { background: none; }
  .logo {
    inline-size: 2.5rem; block-size: 2.5rem; border-radius: 14px; object-fit: cover; flex: none;
    outline: 2px solid var(--accent); outline-offset: 2px;
  }
  .wordmark { font-family: var(--font-display); font-size: 1.5rem; line-height: 1; letter-spacing: 0.01em; }
  nav ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.2rem; }
  nav ul.bottom { margin-top: auto; padding-top: 0.75rem; }
  nav a {
    display: flex; align-items: center; gap: 0.7rem;
    color: var(--muted); text-decoration: none; font-weight: 550;
    padding: 0.55rem 0.75rem; border-radius: 10px;
    border: 1px solid transparent;
    transition: background-color 0.2s, color 0.2s;
  }
  nav a :global(.lucide-icon) { transition: scale 0.2s var(--ease-out); scale: 1; }
  nav a:hover { color: var(--text); background: color-mix(in oklab, var(--accent) 8%, transparent); }
  nav a:hover :global(.lucide-icon) { scale: 1.12; }
  /* Página actual: fondo, ícono relleno y texto más grueso (no solo color).
     En alto contraste el fondo desaparece, así que ahí se marca con borde completo. */
  nav a[aria-current="page"] { color: var(--text); background: var(--accent-soft); }
  @media (forced-colors: active) { nav a[aria-current="page"] { border-color: Highlight; } }
  /* La página actual además rellena su ícono (forma, no solo color). */
  nav a[aria-current="page"] :global(.lucide-icon) { color: var(--accent); fill: color-mix(in oklab, var(--accent) 28%, transparent); }
  nav a[aria-current="page"] { font-weight: 650; }

  .status {
    font-size: 0.75rem; color: var(--muted); padding: 0.75rem 0.75rem 0;
    display: flex; align-items: center; gap: 0.5rem;
  }
  .dot { position: relative; inline-size: 0.5rem; block-size: 0.5rem; border-radius: 50%; flex-shrink: 0; background: var(--danger); }
  [data-state="starting"] .dot { background: oklch(0.8 0.14 85); }
  [data-state="ready"] .dot { background: var(--success); }
  /* Pulso mientras arranca: un anillo que se expande. */
  [data-state="starting"] .dot::after {
    content: ""; position: absolute; inset: 0; border-radius: 50%;
    background: inherit; animation: pulse 1.4s ease-out infinite;
  }
  @keyframes pulse { to { scale: 2.8; opacity: 0; } }

  main { overflow-y: auto; padding: 1.75rem 2rem; scrollbar-gutter: stable; }
  .banner {
    display: flex; align-items: center; gap: 0.6rem;
    background: color-mix(in oklab, var(--danger) 14%, var(--surface));
    border: 1px solid var(--danger); padding: 0.7rem 1rem; border-radius: var(--radius); margin-bottom: 1.25rem;
  }

  /* ---------- tamaños de ventana ----------
     Ancha: barra lateral completa. Media: riel de íconos con la etiqueta
     debajo. Angosta (celular o ventana chica): barra de pestañas abajo. */
  @media (width < 62rem) {
    .shell { grid-template-columns: 5.5rem 1fr; }
    nav { padding: 0.9rem 0.4rem; align-items: stretch; }
    nav a.brand { justify-content: center; padding: 0.25rem 0; margin-bottom: 0.9rem; }
    .wordmark { position: absolute; inline-size: 1px; block-size: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
    nav a {
      flex-direction: column; gap: 0.25rem; padding: 0.55rem 0.2rem;
      font-size: 0.68rem; text-align: center;
    }
    .status { justify-content: center; padding-inline: 0; }
    .status .label { position: absolute; inline-size: 1px; block-size: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
    main { padding: 1.5rem 1.25rem; }
  }
  @media (width < 40rem) {
    .shell { grid-template-columns: 1fr; grid-template-rows: 1fr auto; }
    main { grid-row: 1; padding: 1rem 0.9rem 1.25rem; }
    nav {
      grid-row: 2; flex-direction: row; align-items: center; gap: 0;
      padding: 0.3rem 0.25rem calc(0.3rem + env(safe-area-inset-bottom));
      border-inline-end: 0; border-block-start: 1px solid color-mix(in oklab, var(--text) 8%, transparent);
    }
    nav a.brand { display: none; }
    nav ul, nav ul.bottom { display: contents; }
    nav li { flex: 1; min-inline-size: 0; }
    nav a { padding: 0.4rem 0.1rem; font-size: 0.62rem; min-block-size: 3rem; justify-content: center; }
    nav a .label { max-inline-size: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    /* Con el motor listo no hace falta mostrarlo; si arranca o falla, aparece arriba. */
    .status { position: fixed; inset-block-start: 0.5rem; inset-inline-end: 0.6rem; z-index: 5; padding: 0.3rem 0.6rem; border-radius: 99px; background: var(--surface); box-shadow: 0 2px 8px -2px var(--shadow); }
    .status[data-state="ready"] { display: none; }
    .status .label { position: static; inline-size: auto; block-size: auto; overflow: visible; clip-path: none; }
  }

  /* Durante la transición solo cambia <main>; la barra lateral queda quieta. */
  nav { view-transition-name: sidebar; }
  main { view-transition-name: content; }
  :global(::view-transition-old(content)) { animation: 120ms ease-out both vt-fade-out; }
  :global(::view-transition-new(content)) { animation: 240ms var(--ease-out) both vt-fade-in; }
  @keyframes -global-vt-fade-out { to { opacity: 0; } }
  @keyframes -global-vt-fade-in { from { opacity: 0; translate: 0 10px; } }
  @media (prefers-reduced-motion: reduce) {
    :global(::view-transition-group(*)),
    :global(::view-transition-old(*)),
    :global(::view-transition-new(*)) { animation: none !important; }
  }
</style>
