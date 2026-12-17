<script lang="ts">
  // Click, press the shortcut. Stores Tauri accelerator syntax, shows ⌃⌥⇧⌘ symbols.
  import { t } from "../lib/i18n.svelte";
  import { displayAccelerator, recordKey } from "../lib/util";

  let { value, label, onchange }: { value: string; label: string; onchange: (v: string) => void } = $props();

  let recording = $state(false);
  let hint = $state("");
  let partial = $state("");
  const hintId = `sc-${Math.random().toString(36).slice(2)}`;

  function start() {
    recording = true;
    hint = "";
    partial = "";
  }

  function stop() {
    recording = false;
    partial = "";
  }

  function onkeydown(e: KeyboardEvent) {
    if (!recording) {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        start();
      }
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    const r = recordKey(e);
    switch (r.kind) {
      case "cancel": stop(); break;
      case "pending": partial = r.display; break;
      case "needs_modifier": hint = t("shortcut-needs-modifier"); break;
      case "unsupported_key": hint = t("shortcut-unsupported-key"); break;
      case "ok":
        hint = "";
        stop();
        onchange(r.accelerator);
        break;
    }
  }

  function onkeyup(e: KeyboardEvent) {
    if (recording) partial = recordKey(e).kind === "pending" ? "" : partial;
  }
</script>

<div class="wrap">
  <button
    type="button"
    class="recorder"
    class:recording
    aria-label="{label}: {value ? displayAccelerator(value) : t('shortcut-none')}"
    aria-describedby={hint ? hintId : undefined}
    onclick={() => (recording ? stop() : start())}
    {onkeydown}
    {onkeyup}
    onblur={stop}
  >
    {#if recording}
      <span class="muted">{partial || t("shortcut-recording")}</span>
    {:else if value}
      <span class="keys">{displayAccelerator(value)}</span>
    {:else}
      <span class="muted">{t("shortcut-none")}</span>
    {/if}
  </button>
  {#if value && !recording}
    <button type="button" class="icon" aria-label={t("shortcut-clear", { name: label })} onclick={() => onchange("")}>✕</button>
  {/if}
</div>
{#if hint}<p class="small hint" id={hintId} role="status">{hint}</p>{/if}

<style>
  .wrap { display: flex; align-items: center; gap: 2px; }
  .recorder { min-width: 110px; text-align: center; }
  .recorder.recording { border-color: var(--accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 35%, transparent); }
  .hint { color: var(--danger); text-align: right; }
</style>
