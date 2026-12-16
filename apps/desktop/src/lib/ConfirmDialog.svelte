<script lang="ts">
  // Confirmación con <dialog> nativo abierto con showModal(): el navegador da
  // foco contenido, Esc, ::backdrop y devuelve el foco al botón que la abrió.
  let { title, message, confirmLabel = "Aceptar", danger = false }: {
    title: string; message: string; confirmLabel?: string; danger?: boolean;
  } = $props();

  let dialog: HTMLDialogElement;
  let resolver: ((ok: boolean) => void) | null = null;

  export function ask(): Promise<boolean> {
    dialog.returnValue = "";
    dialog.showModal();
    return new Promise((resolve) => (resolver = resolve));
  }

  function onClose() {
    // Esc deja returnValue vacío: cuenta como "cancelar".
    resolver?.(dialog.returnValue === "confirm");
    resolver = null;
    dialog.returnValue = "";
  }
</script>

<dialog bind:this={dialog} aria-labelledby="confirm-title" closedby="any" onclose={onClose}>
  <h1 id="confirm-title">{title}</h1>
  <p>{message}</p>
  <form method="dialog">
    <!-- En una confirmación destructiva el foco inicial va a la acción segura. -->
    <!-- svelte-ignore a11y_autofocus -->
    <button value="cancel" autofocus>Cancelar</button>
    <button value="confirm" class={danger ? "danger" : "primary"}>{confirmLabel}</button>
  </form>
</dialog>

<style>
  dialog {
    background: var(--surface); color: var(--text);
    border: 1px solid var(--control-border); border-radius: 16px;
    padding: 1.4rem 1.5rem; max-inline-size: min(28rem, 90vw);
    box-shadow: 0 24px 60px -20px var(--shadow);
  }
  /* Al abrirse: aparece y se acerca un poco. */
  dialog[open] { animation: dialog-in 0.25s var(--ease-out) both; }
  dialog[open]::backdrop { animation: fade-in 0.25s ease-out both; }
  @keyframes dialog-in { from { opacity: 0; scale: 0.95; translate: 0 8px; } }
  dialog:modal { overscroll-behavior: contain; }
  dialog::backdrop { background: rgb(0 0 0 / 0.55); backdrop-filter: blur(3px); overflow: hidden; overscroll-behavior: contain; }
  h1 { font-size: 1.05rem; margin: 0 0 0.5rem; }
  p { margin: 0 0 1.1rem; color: var(--muted); text-wrap: pretty; }
  form { display: flex; justify-content: flex-end; gap: 0.5rem; }
</style>
