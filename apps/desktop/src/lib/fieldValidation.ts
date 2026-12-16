// Sincroniza aria-invalid y aria-describedby con el estado visual :user-invalid,
// para que el lector de pantalla anuncie el error en el mismo momento en que se
// ve. Basado en la guía "accessible-error-announcement".
// Uso: <form use:fieldValidation>, y en el campo data-error="id-del-mensaje".

const linkError = (el: HTMLElement, shown: boolean) => {
  const errorId = el.dataset.error;
  if (!errorId) return;
  const ids = (el.getAttribute("aria-describedby") || "")
    .split(/\s+/)
    .filter((id) => id && id !== errorId);
  if (shown) ids.push(errorId);
  if (ids.length) el.setAttribute("aria-describedby", ids.join(" "));
  else el.removeAttribute("aria-describedby");
};

export function fieldValidation(form: HTMLFormElement) {
  const announcer = document.createElement("div");
  announcer.setAttribute("aria-live", "polite");
  announcer.className = "visually-hidden";
  form.after(announcer);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const announced = new WeakSet<Element>();

  const sync = (target: EventTarget | null, announce = false) => {
    const el = target as HTMLInputElement | null;
    if (!el?.matches?.("input, select, textarea")) return;
    const invalid = el.matches(":user-invalid");
    el.setAttribute("aria-invalid", String(invalid));
    linkError(el, invalid);
    if (invalid && announce && !announced.has(el)) {
      announced.add(el);
      const msg = el.dataset.error && document.getElementById(el.dataset.error);
      if (msg) {
        clearTimeout(timer);
        announcer.textContent = "";
        const label = el.labels?.[0]?.textContent?.trim();
        // Un momento después, para no hablar encima del siguiente campo enfocado.
        timer = setTimeout(() => {
          announcer.textContent = `${label ? label + ": " : ""}${msg.textContent?.trim()}`;
        }, 500);
      }
    }
    if (!invalid) {
      announced.delete(el);
      clearTimeout(timer);
      announcer.textContent = "";
    }
  };

  for (const el of form.querySelectorAll("input, select, textarea")) sync(el);
  const onBlur = (e: Event) => sync(e.target, true);
  const onInput = (e: Event) => sync(e.target);
  // Un envío fallido mueve el foco al primer campo inválido, que ya lee su error.
  const onInvalid = (e: Event) => { announced.add(e.target as Element); sync(e.target); };
  form.addEventListener("blur", onBlur, true);
  form.addEventListener("input", onInput);
  form.addEventListener("change", onBlur, true);
  form.addEventListener("invalid", onInvalid, true);
  const onReset = () => setTimeout(() => form.querySelectorAll("input, select, textarea").forEach((el) => sync(el)));
  form.addEventListener("reset", onReset);

  return {
    destroy() {
      clearTimeout(timer);
      announcer.remove();
      form.removeEventListener("blur", onBlur, true);
      form.removeEventListener("input", onInput);
      form.removeEventListener("change", onBlur, true);
      form.removeEventListener("invalid", onInvalid, true);
      form.removeEventListener("reset", onReset);
    },
  };
}
