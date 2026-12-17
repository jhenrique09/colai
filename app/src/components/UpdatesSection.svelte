<script lang="ts">
  // "Updates" group in General, driven by UpdateState (events.update keeps it live).
  import { api } from "../lib/backend";
  import { language, t } from "../lib/i18n.svelte";
  import { app, scheduleSave } from "../lib/store.svelte";
  import Toggle from "./Toggle.svelte";

  const config = $derived(app.config!);
  const u = $derived(app.update);
  const canSelf = $derived(app.state?.can_self_update ?? false);

  function hhmm(ms: number): string {
    return new Date(ms).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" });
  }

  const percent = $derived(
    u.state === "installing" && u.fraction !== null
      ? new Intl.NumberFormat(language(), { style: "percent", maximumFractionDigits: 0 }).format(u.fraction)
      : "",
  );
</script>

<h2>{t("updates-title")}</h2>
<div class="group">
  <div class="row">
    <span class="label"><strong>{t("general-version", { version: app.state?.version ?? "" })}</strong></span>
  </div>

  <div class="row status" aria-live="polite">
    {#if u.state === "idle" || u.state === "up_to_date"}
      <span class="label">
        {t("updates-latest")}
        {#if u.state === "up_to_date"}<span class="hint">{t("updates-checked-at", { time: hhmm(u.checked_at_ms) })}</span>{/if}
      </span>
      <button type="button" onclick={() => api.checkUpdate()}>{t("updates-check-now")}</button>
    {:else if u.state === "checking"}
      <span class="label muted"><span class="spinner" aria-hidden="true"></span>{t("updates-checking")}</span>
    {:else if u.state === "available"}
      <div class="grow">
        <div class="avail">
          <strong>{t("updates-available", { version: u.version })}</strong>
          {#if u.prerelease}<span class="beta">{t("updates-beta")}</span>{/if}
        </div>
        {#if u.notes.trim()}
          <textarea class="notes" readonly rows="8" aria-label={t("updates-notes")} value={u.notes.trim()}></textarea>
        {/if}
        <div class="actions">
          <button type="button" onclick={() => api.openReleasePage()}>{t("updates-whats-new")}</button>
          <button type="button" class="primary" onclick={() => api.installUpdate()}>
            {canSelf ? t("updates-install") : t("updates-download")}
          </button>
        </div>
        {#if !canSelf}<p class="small muted">{t("updates-manual-hint")}</p>{/if}
      </div>
    {:else if u.state === "installing"}
      <div class="grow">
        <p>{u.fraction === null ? t("updates-verifying") : t("updates-downloading", { version: u.version })}</p>
        <div class="progress-row">
          <progress max="1" value={u.fraction ?? undefined} aria-label={t("updates-progress")}></progress>
          <span class="small muted mono pct">{percent}</span>
        </div>
      </div>
    {:else if u.state === "failed"}
      <span class="label err" role="alert">{u.message}</span>
      <button type="button" onclick={() => api.checkUpdate()}>{t("save-retry")}</button>
    {/if}
  </div>

  <div class="row">
    <span class="label">{t("updates-auto")}<span class="hint">{t("updates-auto-hint")}</span></span>
    <Toggle bind:checked={config.updates.check_automatically} label={t("updates-auto")} onchange={scheduleSave} />
  </div>
  <label class="row">
    <input type="checkbox" bind:checked={config.updates.prereleases} onchange={scheduleSave} />
    <span class="label">{t("updates-prereleases")}<span class="hint">{t("updates-prereleases-hint")}</span></span>
  </label>
</div>

<style>
  .status { align-items: flex-start; }
  .grow { flex: 1; min-width: 0; }
  .avail { display: flex; align-items: center; gap: 8px; }
  .beta {
    font-size: 10px; font-weight: 600; text-transform: uppercase; padding: 1px 6px; border-radius: 999px;
    background: color-mix(in srgb, #ff9f0a 20%, transparent); color: #c77700;
  }
  /* Read-only textarea: plain pre-wrapped text, scrollable with mouse and keyboard. */
  .notes {
    display: block; width: 100%; margin: 8px 0; padding: 8px 10px; resize: none; border: none; font: inherit;
    white-space: pre-wrap; overflow-wrap: anywhere; overflow-y: auto; field-sizing: content;
    min-height: 3lh; max-height: calc(8lh + 16px); background: var(--code-bg); border-radius: 6px;
  }
  .actions { display: flex; gap: 8px; justify-content: flex-end; margin-top: 8px; }
  .progress-row { display: flex; align-items: center; gap: 8px; margin-top: 6px; }
  progress { flex: 1; height: 6px; accent-color: var(--accent); }
  .pct { min-width: 4ch; text-align: right; }
  .err { color: var(--danger); }
  .spinner {
    display: inline-block; width: 11px; height: 11px; margin-right: 6px; vertical-align: -1px; border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--text-2) 35%, transparent); border-top-color: var(--text-2);
    animation: spin 0.8s linear infinite;
  }
  input[type="checkbox"] { margin: 0; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-color-scheme: dark) { .beta { color: #ffb340; } }
  @media (prefers-reduced-motion: reduce) { .spinner { animation: none; } }
</style>
