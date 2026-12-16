<script lang="ts">
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { onMount, tick, untrack } from "svelte";
  import { api, errorText, type Chapter, type Manga, type Page } from "$lib/api";
  import { engine } from "$lib/engine.svelte";
  import { loadManga, readerHref } from "$lib/reading";
  import { settings } from "$lib/settings.svelte";
  import { ArrowLeft, ChevronLeft, ChevronRight, TriangleAlert, LoaderCircle, ZoomIn, ZoomOut } from "@lucide/svelte";

  const chapterKey = $derived(page.url.searchParams.get("chapter") ?? "");
  const mangaKey = $derived(page.url.searchParams.get("manga") ?? "");
  // Desde el historial se llega con la URL del capítulo (su clave puede ser vieja).
  const chapterUrl = $derived(page.url.searchParams.get("chapterUrl") ?? "");

  let manga = $state<Manga | null>(null);
  let chapters = $state<Chapter[]>([]);
  let pages = $state<Page[]>([]);
  let current = $state(0);
  let error = $state("");
  let showUi = $state(true);
  let strip = $state<HTMLElement>();
  let stage = $state<HTMLElement>();
  let pageImg = $state<HTMLImageElement>();
  let status = $state("");

  // Zoom: 1 = página entera. En modo paginado se mueve con translate (pan);
  // en webtoon el zoom ensancha la tira y se recorre con el scroll.
  const ZOOM = { min: 1, max: 5, step: 1.25 };
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let dragX = $state(0); // desplazamiento mientras se arrastra para pasar página
  let dragging = $state(false);
  let animateZoom = $state(false);

  // Los capítulos vienen del más nuevo al más viejo: el "siguiente" es el de índice menor.
  const index = $derived(chapters.findIndex((c) => c.key === chapterKey));
  const chapter = $derived(index >= 0 ? chapters[index] : null);
  const nextChapter = $derived(index > 0 ? chapters[index - 1] : null);
  const prevChapter = $derived(index >= 0 && index < chapters.length - 1 ? chapters[index + 1] : null);
  const mode = $derived(settings.readerMode);

  // ---------- carga (también al pasar a otro capítulo sin salir del lector) ----------
  let loadedKey = "";
  $effect(() => {
    if (chapterKey || !chapterUrl || engine.status.state !== "ready") return;
    const url = chapterUrl;
    untrack(async () => {
      try {
        const data = await loadManga(mangaKey);
        const c = data.chapters.find((x) => x.url === url);
        if (c) goto(readerHref(mangaKey, c), { replaceState: true });
        else error = "Ese capítulo ya no está en la fuente.";
      } catch (e) { error = errorText(e); }
    });
  });
  $effect(() => {
    const key = chapterKey;
    if (!key) return;
    if (engine.status.state !== "ready" || key === loadedKey) return;
    loadedKey = key;
    untrack(() => loadChapter(key));
  });

  async function loadChapter(key: string) {
    flushSave();
    error = ""; pages = []; current = 0;
    try {
      const [data, p] = await Promise.all([loadManga(mangaKey), api.pages(key)]);
      manga = data.manga; chapters = data.chapters;
      const ch = data.chapters.find((c) => c.key === key);
      // Retoma donde quedaste si el capítulo estaba a medias.
      let start = 0;
      if (ch) {
        const prog = await api.mangaProgress(data.manga.sourceId, data.manga.url);
        const mine = prog.find((x) => x.chapterUrl === ch.url);
        if (mine && !mine.read && mine.lastPage < p.length) start = mine.lastPage;
      }
      pages = p; current = start;
      if (mode === "webtoon" && start > 0) queueMicrotask(() => scrollToPage(start, "instant"));
      if (ch) {
        api.recordHistory({
          sourceId: data.manga.sourceId, mangaUrl: data.manga.url, mangaKey,
          title: data.manga.title, thumbnailUrl: data.manga.thumbnailUrl ?? null,
          chapterKey: ch.key, chapterUrl: ch.url, chapterName: ch.name,
        }).catch(() => {});
      }
    } catch (e) { error = errorText(e); }
  }

  // ---------- guardado del progreso ----------
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let pendingSave: (() => Promise<void>) | null = null;

  function flushSave() {
    clearTimeout(saveTimer);
    pendingSave?.().catch(() => {});
    pendingSave = null;
  }

  $effect(() => {
    const m = manga, ch = chapter, n = pages.length, pageIdx = current;
    if (!m || !ch || n === 0) return;
    const read = pageIdx >= n - 1;
    pendingSave = () => api.saveProgress(m.sourceId, m.url, ch.url, pageIdx, read);
    clearTimeout(saveTimer);
    // Llegar al final se guarda enseguida; pasar páginas, con una pequeña pausa.
    saveTimer = setTimeout(flushSave, read ? 0 : 700);
  });

  // Precarga las siguientes páginas en el modo paginado.
  $effect(() => {
    if (mode === "webtoon") return;
    for (const p of pages.slice(current + 1, current + 4)) new Image().src = p.imageUrl;
  });

  // ---------- navegación ----------
  function goChapter(c: Chapter | null) {
    if (c) goto(readerHref(mangaKey, c), { replaceState: true });
  }
  function next() {
    if (current < pages.length - 1) current += 1;
    else goChapter(nextChapter);
  }
  function prev() {
    if (current > 0) current -= 1;
    else goChapter(prevChapter);
  }
  function close() {
    flushSave();
    goto(`/manga?key=${mangaKey}`);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") return close();
    if ((e.target as HTMLElement).closest("select, input")) return;
    if (e.key === "+" || e.key === "=") { e.preventDefault(); return zoomBy(ZOOM.step); }
    if (e.key === "-") { e.preventDefault(); return zoomBy(1 / ZOOM.step); }
    if (e.key === "0") { e.preventDefault(); return resetZoom(); }
    if (mode === "webtoon") return;
    const forward = mode === "rtl" ? "ArrowLeft" : "ArrowRight";
    const back = mode === "rtl" ? "ArrowRight" : "ArrowLeft";
    if (e.key === forward || e.key === " " || e.key === "PageDown") { e.preventDefault(); next(); }
    if (e.key === back || e.key === "PageUp") { e.preventDefault(); prev(); }
  }

  // ---------- zoom ----------
  const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

  /** Limita el pan para que la página no se salga de la pantalla. */
  function clampPan(x: number, y: number, z = zoom) {
    if (!stage || !pageImg) return { x: 0, y: 0 };
    const maxX = Math.max(0, (pageImg.offsetWidth * z - stage.clientWidth) / 2);
    const maxY = Math.max(0, (pageImg.offsetHeight * z - stage.clientHeight) / 2);
    return { x: clamp(x, -maxX, maxX), y: clamp(y, -maxY, maxY) };
  }

  /** Cambia el zoom dejando quieto el punto (cx, cy) de la pantalla. */
  async function zoomAt(cx: number, cy: number, next: number) {
    next = clamp(next, ZOOM.min, ZOOM.max);
    if (next === zoom) return;
    if (mode === "webtoon") {
      if (!strip) return;
      const r = strip.getBoundingClientRect();
      const ratio = next / zoom;
      const ax = strip.scrollLeft + (cx - r.left), ay = strip.scrollTop + (cy - r.top);
      zoom = next;
      await tick();
      strip.scrollLeft = ax * ratio - (cx - r.left);
      strip.scrollTop = ay * ratio - (cy - r.top);
    } else if (stage) {
      const r = stage.getBoundingClientRect();
      const px = cx - (r.left + r.width / 2), py = cy - (r.top + r.height / 2);
      const k = next / zoom;
      const p = clampPan(px - (px - panX) * k, py - (py - panY) * k, next);
      zoom = next; panX = p.x; panY = p.y;
    }
    status = `Zoom ${Math.round(zoom * 100)} %`;
  }

  function zoomBy(factor: number) {
    const el = mode === "webtoon" ? strip : stage;
    if (!el) return;
    const r = el.getBoundingClientRect();
    animateZoom = true;
    zoomAt(r.left + r.width / 2, r.top + r.height / 2, zoom * factor);
  }

  function resetZoom() {
    animateZoom = true;
    zoom = 1; panX = 0; panY = 0;
    status = "Zoom 100 %";
  }

  // Cada página nueva empieza sin zoom.
  $effect(() => {
    current;
    if (untrack(() => mode) !== "webtoon") untrack(() => { zoom = 1; panX = 0; panY = 0; });
  });
  $effect(() => { mode; untrack(() => { zoom = 1; panX = 0; panY = 0; }); });

  // Rueda: Ctrl + rueda hace zoom donde está el mouse. Sin Ctrl, en modo
  // paginado mueve la página ampliada o, sin zoom, pasa de página.
  let wheelLock = 0;
  function onWheel(e: WheelEvent) {
    if (e.ctrlKey) {
      e.preventDefault();
      animateZoom = false;
      zoomAt(e.clientX, e.clientY, zoom * Math.exp(-e.deltaY * 0.0025));
      return;
    }
    if (mode === "webtoon") return;
    e.preventDefault();
    if (zoom > 1) {
      animateZoom = false;
      const p = clampPan(panX - (e.shiftKey ? e.deltaY : e.deltaX), panY - (e.shiftKey ? 0 : e.deltaY));
      panX = p.x; panY = p.y;
      return;
    }
    const now = performance.now();
    if (now < wheelLock || Math.abs(e.deltaY) < 4) return;
    wheelLock = now + 280;
    e.deltaY > 0 ? next() : prev();
  }
  $effect(() => {
    const el = mode === "webtoon" ? strip : stage;
    if (!el) return;
    // No pasivo: hay que poder cancelar la rueda.
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  });

  // ---------- gestos con el puntero (mouse, lápiz o dedo) ----------
  // Arrastrar sin zoom: pasa de página. Con zoom: mueve la página.
  // Dos dedos: pellizcar para hacer zoom. En webtoon, el mouse arrastra la tira.
  const pointers = new Map<number, { x: number; y: number }>();
  let g: {
    x: number; y: number; panX: number; panY: number; moved: boolean;
    dist?: number; zoom?: number; scrollLeft?: number; scrollTop?: number;
  } | null = null;
  let suppressClick = false;

  const distance = () => {
    const [a, b] = [...pointers.values()];
    return Math.hypot(a.x - b.x, a.y - b.y);
  };
  const midpoint = () => {
    const [a, b] = [...pointers.values()];
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };

  function onPointerDown(e: PointerEvent) {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button, a")) return;
    // En webtoon el dedo usa el scroll nativo; solo el mouse arrastra a mano,
    // y dos dedos hacen zoom.
    if (mode === "webtoon" && e.pointerType !== "mouse" && pointers.size === 0) {
      pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      return;
    }
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      g = { x: 0, y: 0, panX, panY, moved: true, dist: distance(), zoom };
      return;
    }
    g = {
      x: e.clientX, y: e.clientY, panX, panY, moved: false,
      scrollLeft: strip?.scrollLeft, scrollTop: strip?.scrollTop,
    };
  }

  function onPointerMove(e: PointerEvent) {
    if (!pointers.has(e.pointerId)) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (!g) return;
    if (pointers.size === 2 && g.dist && g.zoom) {
      const m = midpoint();
      animateZoom = false;
      zoomAt(m.x, m.y, g.zoom * (distance() / g.dist));
      return;
    }
    const dx = e.clientX - g.x, dy = e.clientY - g.y;
    // Unos píxeles de margen: un clic con temblor no es un arrastre.
    if (!g.moved && Math.hypot(dx, dy) < 6) return;
    g.moved = true;
    dragging = true;
    if (mode === "webtoon") {
      if (strip) { strip.scrollLeft = (g.scrollLeft ?? 0) - dx; strip.scrollTop = (g.scrollTop ?? 0) - dy; }
    } else if (zoom > 1) {
      animateZoom = false;
      const p = clampPan(g.panX + dx, g.panY + dy);
      panX = p.x; panY = p.y;
    } else {
      dragX = dx;
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!pointers.delete(e.pointerId)) return;
    if (pointers.size > 0) { g = null; return; } // se levantó un dedo del pellizco
    const gesture = g;
    g = null;
    dragging = false;
    if (!gesture?.moved) return;
    suppressClick = true;
    if (mode !== "webtoon" && zoom === 1 && stage) {
      // Con arrastrar un 12 % del ancho basta para pasar de página.
      const threshold = stage.clientWidth * 0.12;
      if (Math.abs(dragX) > threshold) {
        // En manga (RTL) la página siguiente está a la izquierda: se arrastra hacia la derecha.
        const forward = mode === "rtl" ? dragX > 0 : dragX < 0;
        forward ? next() : prev();
      }
    }
    dragX = 0;
  }

  // Un clic en los costados pasa de página y en el centro muestra u oculta la
  // interfaz. El doble clic hace zoom, así que el clic simple espera un momento
  // por si llega el segundo.
  let tapTimer: ReturnType<typeof setTimeout> | undefined;
  function onClick(e: MouseEvent) {
    if (suppressClick) { suppressClick = false; return; }
    if (e.detail > 1) return;
    const x = e.clientX / window.innerWidth;
    clearTimeout(tapTimer);
    tapTimer = setTimeout(() => {
      if (x > 0.33 && x < 0.66 || zoom > 1 || mode === "webtoon") { showUi = !showUi; return; }
      const leftSide = x <= 0.33;
      (leftSide === (mode === "rtl")) ? next() : prev();
    }, 220);
  }
  function onDoubleClick(e: MouseEvent) {
    clearTimeout(tapTimer);
    animateZoom = true;
    if (zoom > 1) resetZoom();
    else zoomAt(e.clientX, e.clientY, 2.5);
  }

  // ---------- modo webtoon: la página actual es la que ocupa el centro ----------
  function scrollToPage(i: number, behavior: ScrollBehavior = "smooth") {
    strip?.querySelectorAll("img")[i]?.scrollIntoView({ block: "start", behavior });
  }
  $effect(() => {
    if (mode !== "webtoon" || !strip || pages.length === 0) return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) current = Number((e.target as HTMLElement).dataset.i);
      },
      { root: strip, rootMargin: "-50% 0px -50% 0px" },
    );
    strip.querySelectorAll("img").forEach((img) => io.observe(img));
    return () => io.disconnect();
  });

  function onSlider(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value) - 1;
    if (mode === "webtoon") scrollToPage(v, "instant");
    else current = v;
  }

  onMount(() => {
    window.addEventListener("keydown", onKey);
    return () => { window.removeEventListener("keydown", onKey); flushSave(); clearTimeout(tapTimer); };
  });
</script>

<svelte:head><title>{chapter?.name ?? "Lector"} · Rumi</title></svelte:head>

<div class="reader" class:ui={showUi}>
  <p class="visually-hidden" role="status">{status}</p>
  <header class="bar top" inert={!showUi}>
    <button type="button" class="ghost icon-only" onclick={close} aria-label="Volver al manga" title="Volver al manga"><ArrowLeft /></button>
    <div class="titles">
      <h1 tabindex="-1">{chapter?.name ?? "Cargando…"}</h1>
      {#if manga}<p>{manga.title}</p>{/if}
    </div>
    <label for="reader-mode" class="visually-hidden">Modo de lectura</label>
    <select id="reader-mode" bind:value={settings.readerMode}>
      <option value="rtl">Derecha a izquierda</option>
      <option value="ltr">Izquierda a derecha</option>
      <option value="webtoon">Vertical (webtoon)</option>
    </select>
  </header>

  {#if error}
    <p class="error center" role="alert"><TriangleAlert /> {error}</p>
  {:else if pages.length === 0}
    <p class="muted center" role="status"><LoaderCircle class="spin" /> Cargando páginas…</p>
  {:else if mode === "webtoon"}
    <div
      class="strip" class:dragging bind:this={strip} style:--zoom={zoom} role="presentation"
      onclick={onClick} ondblclick={onDoubleClick}
      onpointerdown={onPointerDown} onpointermove={onPointerMove}
      onpointerup={onPointerUp} onpointercancel={onPointerUp}
    >
      {#each pages as p (p.index)}
        <img
          src={p.imageUrl}
          alt={`Página ${p.index + 1}`}
          data-i={p.index}
          draggable="false"
          loading={p.index < 2 ? undefined : "lazy"}
          fetchpriority={p.index === 0 ? "high" : undefined}
          onload={(e) => (e.currentTarget as HTMLElement).classList.add("loaded")}
        />
      {/each}
      {#if nextChapter}
        <button type="button" class="primary end" onclick={() => goChapter(nextChapter)}>
          Siguiente: {nextChapter.name} <ChevronRight />
        </button>
      {/if}
    </div>
  {:else}
    <div
      class="paged" class:zoomed={zoom > 1} class:dragging bind:this={stage} role="presentation"
      onclick={onClick} ondblclick={onDoubleClick}
      onpointerdown={onPointerDown} onpointermove={onPointerMove}
      onpointerup={onPointerUp} onpointercancel={onPointerUp}
    >
      <div class="slide" style:translate={`${dragX}px 0`}>
        {#key current}
          <img
            bind:this={pageImg}
            class:animate={animateZoom && !dragging}
            src={pages[current].imageUrl}
            alt={`Página ${current + 1}`}
            fetchpriority="high"
            draggable="false"
            style:translate={`${panX}px ${panY}px`}
            style:scale={zoom}
            ontransitionend={() => (animateZoom = false)}
          />
        {/key}
      </div>
    </div>
  {/if}

  {#if pages.length}
    <footer class="bar bottom" inert={!showUi} dir={mode === "rtl" ? "rtl" : "ltr"}>
      <button type="button" class="ghost icon-only" disabled={!prevChapter} onclick={() => goChapter(prevChapter)}
        aria-label={prevChapter ? `Capítulo anterior: ${prevChapter.name}` : "No hay capítulo anterior"} title={prevChapter ? "Capítulo anterior" : undefined}>
        {#if mode === "rtl"}<ChevronRight />{:else}<ChevronLeft />{/if}
      </button>
      <label for="page-slider" class="visually-hidden">Página</label>
      <input
        id="page-slider"
        type="range"
        min="1"
        max={pages.length}
        value={current + 1}
        oninput={onSlider}
        style:--control-value={current + 1}
        aria-valuetext={`Página ${current + 1} de ${pages.length}`}
      />
      <span class="count" dir="ltr" aria-live="polite">{current + 1} / {pages.length}</span>
      <div class="zoom" dir="ltr" role="group" aria-label="Zoom">
        <button type="button" class="ghost icon-only" onclick={() => zoomBy(1 / ZOOM.step)} disabled={zoom <= ZOOM.min} aria-label="Alejar" title="Alejar"><ZoomOut /></button>
        <button type="button" class="ghost pct" onclick={resetZoom} disabled={zoom === 1} aria-label={`Zoom ${Math.round(zoom * 100)} %, restablecer`}>{Math.round(zoom * 100)}%</button>
        <button type="button" class="ghost icon-only" onclick={() => zoomBy(ZOOM.step)} disabled={zoom >= ZOOM.max} aria-label="Acercar" title="Acercar"><ZoomIn /></button>
      </div>
      <button type="button" class="ghost icon-only" disabled={!nextChapter} onclick={() => goChapter(nextChapter)}
        aria-label={nextChapter ? `Capítulo siguiente: ${nextChapter.name}` : "No hay capítulo siguiente"} title={nextChapter ? "Capítulo siguiente" : undefined}>
        {#if mode === "rtl"}<ChevronLeft />{:else}<ChevronRight />{/if}
      </button>
    </footer>
  {/if}
</div>

<style>
  /* El lector es siempre oscuro, sin importar el tema. */
  .reader {
    color-scheme: dark; color: var(--text); accent-color: var(--accent);
    background: #000; block-size: 100dvh; overflow: hidden; position: relative;
  }
  .bar {
    position: absolute; inset-inline: 0; z-index: 2;
    display: flex; gap: 0.75rem; align-items: center; padding: 0.55rem 0.9rem;
    background: rgb(12 12 16 / 0.78);
    backdrop-filter: blur(14px) saturate(1.4);
    translate: 0; opacity: 1;
    transition: translate 0.3s var(--ease-out), opacity 0.3s var(--ease-out);
  }
  .top { inset-block-start: 0; border-block-end: 1px solid rgb(255 255 255 / 0.08); }
  .bottom { inset-block-end: 0; border-block-start: 1px solid rgb(255 255 255 / 0.08); }
  /* Ocultar la interfaz: se desliza fuera de la pantalla. */
  .reader:not(.ui) .top { translate: 0 -100%; opacity: 0; }
  .reader:not(.ui) .bottom { translate: 0 100%; opacity: 0; }
  @supports not (backdrop-filter: blur(1px)) { .bar { background: rgb(12 12 16 / 0.95); } }

  .titles { flex: 1; min-inline-size: 0; }
  .titles h1 { margin: 0; font-family: inherit; font-size: 0.95rem; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .titles p { margin: 0; font-size: 0.75rem; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  select { background: rgb(255 255 255 / 0.08); border-color: rgb(255 255 255 / 0.2); }

  .center { display: flex; align-items: center; justify-content: center; gap: 0.5rem; block-size: 100dvh; margin: 0; }
  .center :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { rotate: 360deg; } }

  /* touch-action: none — los gestos (arrastrar, pellizcar) los maneja el lector. */
  .paged {
    block-size: 100dvh; overflow: hidden; touch-action: none; cursor: grab;
    -webkit-user-select: none; user-select: none;
  }
  .paged.dragging { cursor: grabbing; }
  .slide {
    block-size: 100%; display: flex; justify-content: center; align-items: center;
    transition: translate 0.25s var(--ease-out);
  }
  .dragging .slide { transition: none; }
  .paged img {
    max-inline-size: 100%; max-block-size: 100dvh; object-fit: contain;
    translate: 0; scale: 1; transform-origin: center;
    animation: fade-in 0.2s ease-out both;
  }
  .paged img.animate { transition: scale 0.25s var(--ease-out), translate 0.25s var(--ease-out); }

  /* "safe center": con zoom la tira es más ancha que la pantalla y, sin
     "safe", el borde izquierdo quedaría fuera de alcance del scroll. */
  .strip {
    block-size: 100dvh; overflow: auto; display: flex; flex-direction: column; align-items: safe center;
    touch-action: pan-x pan-y; cursor: grab; -webkit-user-select: none; user-select: none;
  }
  .strip.dragging { cursor: grabbing; }
  /* flex: none — sin esto las imágenes se encogen para caber en la altura de
     la pantalla y se ven aplastadas. */
  .strip img { flex: none; inline-size: calc(min(100%, 800px) * var(--zoom, 1)); max-inline-size: none; block-size: auto; display: block; }
  /* Mientras carga, la imagen reserva alto para que la carga diferida funcione. */
  .strip img:not(.loaded) { min-block-size: 60dvh; }
  .end { margin: 2rem auto 6rem; flex: none; }
  .zoom { display: flex; align-items: center; gap: 0.1rem; }
  .zoom .pct { min-inline-size: 3.4rem; padding-inline: 0.3rem; font-size: 0.78rem; font-variant-numeric: tabular-nums; }
  @media (width < 40rem) {
    .zoom .pct { display: none; }
    .bar { gap: 0.35rem; padding-inline: 0.5rem; }
    select { max-inline-size: 9.5rem; }
  }

  .count { font-variant-numeric: tabular-nums; font-size: 0.8rem; min-inline-size: 4.5rem; text-align: center; color: var(--muted); }
  /* Deslizador de páginas (nativo, con estilo propio). En modo manga va de
     derecha a izquierda, como las páginas. */
  input[type="range"] {
    --slider-track-size: 0.35rem;
    --slider-thumb-size: 1rem;
    --slider-direction: to right;
    --attr-min: attr(min type(<number>), 0);
    --attr-max: attr(max type(<number>), 100);
    --slider-progress: calc(progress(var(--control-value), var(--attr-min), var(--attr-max)) * 100%);
    appearance: none; flex: 1; block-size: 2.25rem; margin: 0; padding: 0; border: 0; border-radius: 0;
    background: transparent; cursor: pointer;
    &:dir(rtl) { --slider-direction: to left; }
  }
  input[type="range"]::-webkit-slider-runnable-track {
    block-size: var(--slider-track-size); border-radius: 99px;
    background: linear-gradient(var(--slider-direction), var(--accent) var(--slider-progress), rgb(255 255 255 / 0.35) var(--slider-progress));
  }
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none;
    inline-size: var(--slider-thumb-size); block-size: var(--slider-thumb-size);
    margin-block-start: calc((var(--slider-track-size) - var(--slider-thumb-size)) / 2);
    border-radius: 50%; background: var(--accent); border: 0;
  }
  input[type="range"]::-moz-range-track { block-size: var(--slider-track-size); border-radius: 99px; background: rgb(255 255 255 / 0.35); }
  input[type="range"]::-moz-range-progress { block-size: var(--slider-track-size); border-radius: 99px; background: var(--accent); }
  input[type="range"]::-moz-range-thumb { inline-size: var(--slider-thumb-size); block-size: var(--slider-thumb-size); border-radius: 50%; background: var(--accent); border: 0; }
  input[type="range"]:focus-visible { outline: 2px solid var(--focus); outline-offset: 4px; }
</style>
