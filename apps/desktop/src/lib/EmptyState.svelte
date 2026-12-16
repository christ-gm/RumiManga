<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Component } from "svelte";
  let { icon: Icon, title, children }: { icon: Component; title: string; children?: Snippet } = $props();
</script>

<section class="empty">
  <div class="badge"><Icon /></div>
  <h2>{title}</h2>
  {#if children}<div class="body">{@render children()}</div>{/if}
</section>

<style>
  .empty {
    display: grid; justify-items: center; text-align: center; gap: 0.25rem;
    padding: 3rem 1.5rem; margin-block: 1rem;
    border: 1px dashed color-mix(in oklab, var(--text) 18%, transparent); border-radius: 16px;
    animation: fade-in 0.4s var(--ease-out) both;
  }
  .badge {
    display: grid; place-items: center; inline-size: 4rem; block-size: 4rem; border-radius: 50%;
    background: var(--accent-soft); color: var(--accent); font-size: 1.6rem; margin-bottom: 0.5rem;
    animation: float 4s ease-in-out infinite;
  }
  h2 { margin: 0; font-size: 1.1rem; }
  .body { color: var(--muted); max-inline-size: 42ch; text-wrap: pretty; }
  .body :global(p) { margin: 0.25rem 0 0.75rem; }
  @keyframes float { 50% { translate: 0 -5px; } }
</style>
