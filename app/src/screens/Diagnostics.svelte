<script lang="ts">
  // Two-line list, newest first, grouped by day. Never scrolls horizontally.
  import AppIcon from "../components/AppIcon.svelte";
  import type { Decision } from "../lib/api";
  import { api } from "../lib/backend";
  import { icons, loadIcons } from "../lib/describe.svelte";
  import { language, t } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";

  $effect(() => {
    void loadIcons();
  });

  const days = $derived.by(() => {
    const groups: { key: string; label: string; items: Decision[] }[] = [];
    const today = new Date().toDateString();
    for (const d of [...app.timeline].reverse()) {
      const date = new Date(d.at_ms);
      const key = date.toDateString();
      let g = groups.at(-1);
      if (!g || g.key !== key) {
        const label = key === today ? t("diag-today") : date.toLocaleDateString(language(), { weekday: "long", day: "numeric", month: "long" });
        g = { key, label, items: [] };
        groups.push(g);
      }
      g.items.push(d);
    }
    return groups;
  });

  const oneDecimal = $derived(new Intl.NumberFormat(language(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }));
  const integer = $derived(new Intl.NumberFormat(language()));

  function time(ms: number): string {
    return new Date(ms).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  function appName(d: Decision): string {
    return d.rule ?? d.app ?? t("diag-unknown-app");
  }

  function details(d: Decision): string[] {
    const out: string[] = [];
    if (d.outcome === "passed_through" && d.detail) out.push(t(`reason-${d.detail}`));
    if (d.outcome === "converted" && d.detail) out.push(t("diag-profile", { profile: d.detail }));
    if (d.score !== null) out.push(t("diag-score", { score: oneDecimal.format(d.score) }));
    if (d.input_chars || d.output_bytes)
      out.push(t("diag-size", { chars: integer.format(d.input_chars), bytes: integer.format(d.output_bytes) }));
    out.push(t("diag-ms", { ms: oneDecimal.format(d.total_ms) }));
    if (d.reads) out.push(t("diag-reads", { count: d.reads }));
    if (d.restored !== null) out.push(d.restored ? t("diag-restored-yes") : t("diag-restored-no"));
    return out;
  }
</script>

<div class="head">
  <h1>{t("nav-diagnostics")}</h1>
  <button type="button" onclick={() => api.undoLast()}>{t("tray-undo")}</button>
</div>
<p class="muted intro">{t("diag-intro")}</p>

{#if days.length === 0}
  <div class="group"><p class="empty">{t("diag-empty")}</p></div>
{:else}
  {#each days as day (day.key)}
    <h2>{day.label}</h2>
    <ul class="group list">
      {#each day.items as d (d.id)}
        <li class="item">
          <div class="line1">
            <span class="time mono">{time(d.at_ms)}</span>
            <AppIcon src={d.app ? icons[d.app] : null} name={appName(d)} size={18} />
            <span class="app" title={d.app ?? ""}>{appName(d)}</span>
            <span class="badge {d.outcome}">{t(`outcome-${d.outcome}`)}</span>
          </div>
          <div class="line2 small muted">{details(d).join(" · ")}</div>
        </li>
      {/each}
    </ul>
  {/each}
{/if}
<p class="group-footer note">{t("diag-no-content")}</p>

<h2>{t("diag-logs-title")}</h2>
<div class="group">
  <div class="row">
    <span class="label">{t("diag-logs-hint")}</span>
    <button type="button" onclick={() => api.openLogsFolder()}>{t("diag-open-logs")}</button>
  </div>
</div>

<style>
  .head { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  .intro { margin: -6px 0 6px; }
  h2:first-of-type { margin-top: 10px; }
  .list { list-style: none; margin: 0; padding: 0; }
  .item { padding: 7px 12px; min-width: 0; }
  .item + .item { border-top: 1px solid var(--separator); }
  .line1 { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .time { color: var(--text-2); flex: none; font-variant-numeric: tabular-nums; }
  .app { flex: 1; min-width: 0; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .line2 { margin: 2px 0 0 calc(8ch + 34px); overflow-wrap: anywhere; }
  .badge {
    flex: none; font-size: 11px; font-weight: 500; padding: 1px 8px; border-radius: 999px;
    background: color-mix(in srgb, var(--text-2) 16%, transparent); color: var(--text-2);
  }
  .badge.converted { background: color-mix(in srgb, var(--ok) 16%, transparent); color: var(--ok); }
  .badge.pasted_raw { background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); }
  .badge.undone, .badge.nothing_to_undo { background: color-mix(in srgb, #ff9f0a 18%, transparent); color: #c77700; }
  .note { margin-top: 14px; }
  @media (prefers-color-scheme: dark) {
    .badge.undone, .badge.nothing_to_undo { color: #ffb340; }
  }
  @media (max-width: 720px) {
    .line2 { margin-left: 0; }
  }
</style>
