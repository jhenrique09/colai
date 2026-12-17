<script lang="ts">
  // Three ways to pick an app: from the running ones, by capturing the app in front
  // after a 3 s countdown, or typing the bundle id.
  import type { FocusedApp, RunningApp } from "../lib/api";
  import { api } from "../lib/backend";
  import { t } from "../lib/i18n.svelte";
  import { isBrowser, suggestTitle, type PickedApp } from "../lib/util";
  import Dialog from "./Dialog.svelte";

  let { open = $bindable(false), onpick }: { open?: boolean; onpick: (a: PickedApp) => void } = $props();

  type Tab = "running" | "capture" | "manual";
  let tab = $state<Tab>("running");
  let apps = $state<RunningApp[] | null>(null);
  let filter = $state("");

  let countdown = $state(0);
  let captured = $state<FocusedApp | null>(null);
  let captureFailed = $state(false);
  let titleSuggestion = $state("");
  let timer: ReturnType<typeof setInterval> | null = null;

  let manualBundle = $state("");
  let manualName = $state("");

  $effect(() => {
    if (!open) return;
    tab = "running";
    filter = "";
    captured = null;
    captureFailed = false;
    manualBundle = "";
    manualName = "";
    apps = null;
    void api.runningApps().then((a) => (apps = a.filter((x) => x.bundle_id).sort((x, y) => x.name.localeCompare(y.name))));
    return stopCountdown;
  });

  const shown = $derived((apps ?? []).filter((a) => `${a.name} ${a.bundle_id}`.toLowerCase().includes(filter.toLowerCase())));

  function stopCountdown() {
    if (timer) clearInterval(timer);
    timer = null;
    countdown = 0;
  }

  function startCapture() {
    captured = null;
    captureFailed = false;
    countdown = 3;
    timer = setInterval(async () => {
      countdown -= 1;
      if (countdown > 0) return;
      stopCountdown();
      const f = await api.focusedApp();
      if (f?.bundle_id) {
        captured = f;
        titleSuggestion = isBrowser(f.bundle_id) ? suggestTitle(f.title) : "";
      } else captureFailed = true;
    }, 1000);
  }

  function pick(a: PickedApp) {
    open = false;
    onpick(a);
  }

  const tabs: Tab[] = ["running", "capture", "manual"];
  function tabKeys(e: KeyboardEvent) {
    const i = tabs.indexOf(tab);
    if (e.key === "ArrowRight") tab = tabs[(i + 1) % 3];
    else if (e.key === "ArrowLeft") tab = tabs[(i + 2) % 3];
    else return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab="${tab}"]`)?.focus();
  }
</script>

<Dialog bind:open title={t("add-app-title")} width={500} onclose={stopCountdown}>
  <div class="segmented" role="tablist" tabindex="-1" aria-label={t("add-app-title")} onkeydown={tabKeys}>
    {#each tabs as k (k)}
      <button
        type="button"
        role="tab"
        data-tab={k}
        aria-selected={tab === k}
        tabindex={tab === k ? 0 : -1}
        onclick={() => (tab = k)}>{t(`add-app-tab-${k}`)}</button
      >
    {/each}
  </div>

  <div role="tabpanel" class="panel">
    {#if tab === "running"}
      <input type="text" class="filter" placeholder={t("add-app-filter")} aria-label={t("add-app-filter")} bind:value={filter} />
      <div class="group list">
        {#if apps === null}
          <p class="empty">{t("loading")}</p>
        {:else if shown.length === 0}
          <p class="empty">{t("add-app-none")}</p>
        {:else}
          {#each shown as a (a.bundle_id)}
            <button type="button" class="row app" onclick={() => pick({ bundle_id: a.bundle_id!, name: a.name })}>
              {#if a.icon}<img src={a.icon} alt="" width="22" height="22" />{:else}<span class="ph"></span>{/if}
              <span class="grow">{a.name}</span>
              <span class="mono small muted">{a.bundle_id}</span>
            </button>
          {/each}
        {/if}
      </div>
    {:else if tab === "capture"}
      <p class="muted">{t("add-app-capture-help")}</p>
      <div class="capture" aria-live="polite">
        {#if countdown > 0}
          <span class="count">{countdown}</span>
          <button type="button" onclick={stopCountdown}>{t("cancel")}</button>
        {:else if captured}
          <div class="group">
            <div class="row"><span class="label">{captured.name}</span><span class="mono small muted">{captured.bundle_id}</span></div>
            {#if isBrowser(captured.bundle_id)}
              <label class="row">
                <span class="label">{t("rule-title-contains")}<span class="hint">{t("add-app-browser-hint")}</span></span>
                <input type="text" bind:value={titleSuggestion} />
              </label>
            {/if}
          </div>
          <div class="btns">
            <button type="button" onclick={startCapture}>{t("add-app-capture-again")}</button>
            <button
              type="button"
              class="primary"
              onclick={() =>
                pick({
                  bundle_id: captured!.bundle_id!,
                  name: (isBrowser(captured!.bundle_id) && titleSuggestion.trim()) || captured!.name || captured!.bundle_id!,
                  title_contains: isBrowser(captured!.bundle_id) ? titleSuggestion.trim() || undefined : undefined,
                })}>{t("add")}</button
            >
          </div>
        {:else}
          {#if captureFailed}<p class="err" role="alert">{t("add-app-capture-failed")}</p>{/if}
          <button type="button" class="primary" onclick={startCapture}>{t("add-app-capture-start")}</button>
        {/if}
      </div>
    {:else}
      <form
        class="group"
        onsubmit={(e) => {
          e.preventDefault();
          if (manualBundle.trim()) pick({ bundle_id: manualBundle.trim(), name: manualName.trim() || manualBundle.trim() });
        }}
      >
        <label class="row">
          <span class="label">{t("add-app-bundle")}<span class="hint">{t("add-app-bundle-hint")}</span></span>
          <input type="text" class="mono" placeholder="com.example.App" bind:value={manualBundle} />
        </label>
        <label class="row">
          <span class="label">{t("rule-name")}</span>
          <input type="text" bind:value={manualName} />
        </label>
        <div class="row end"><button type="submit" class="primary" disabled={!manualBundle.trim()}>{t("add")}</button></div>
      </form>
    {/if}
  </div>

  {#snippet actions()}
    <button type="button" onclick={() => (open = false)}>{t("cancel")}</button>
  {/snippet}
</Dialog>

<style>
  .segmented { display: flex; border: 1px solid var(--input-border); border-radius: 7px; padding: 2px; gap: 2px; margin-bottom: 12px; }
  .segmented button { flex: 1; border: none; background: none; border-radius: 5px; }
  .segmented button[aria-selected="true"] { background: var(--selected); font-weight: 600; }
  .panel { min-height: 260px; }
  .filter { width: 100%; margin-bottom: 8px; }
  .list { max-height: 300px; overflow: auto; }
  .row.app { width: 100%; border: none; border-radius: 0; background: none; text-align: left; }
  .row.app + .row.app { border-top: 1px solid var(--separator); }
  .row.app:hover, .row.app:focus-visible { background: var(--selected); filter: none; }
  .ph { width: 22px; height: 22px; border-radius: 5px; background: var(--selected); }
  .capture { display: flex; flex-direction: column; align-items: center; gap: 12px; margin-top: 18px; }
  .capture .group { width: 100%; }
  .count { font-size: 48px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .btns { display: flex; gap: 8px; }
  .end { justify-content: flex-end; }
  .err { color: var(--danger); }
</style>
