<script lang="ts">
  import Dialog from "../components/Dialog.svelte";
  import ShortcutRecorder from "../components/ShortcutRecorder.svelte";
  import Toggle from "../components/Toggle.svelte";
  import type { Language, Sensitivity, Shortcuts } from "../lib/api";
  import { api } from "../lib/backend";
  import { t } from "../lib/i18n.svelte";
  import { app, replaceConfig, scheduleSave } from "../lib/store.svelte";

  const config = $derived(app.config!);
  const LANGS: Language[] = ["auto", "pt-BR", "en"];
  const SENS: Sensitivity[] = ["low", "medium", "high"];
  const SHORTCUTS: (keyof Shortcuts)[] = ["paste_raw", "undo_last", "toggle_pause"];

  let resetOpen = $state(false);

  function setNotify(on: boolean) {
    // "every" is the default; "first-per-app" is the sub-option below.
    config.notify = on ? "every" : "never";
    scheduleSave();
  }

  function setShortcut(k: keyof Shortcuts, v: string) {
    config.shortcuts[k] = v;
    scheduleSave();
  }

  async function restoreDefaults() {
    resetOpen = false;
    await replaceConfig(await api.defaultConfig());
  }
</script>

<h1>{t("nav-general")}</h1>

<div class="group">
  <label class="row">
    <span class="label">{t("general-language")}</span>
    <select bind:value={config.language} onchange={scheduleSave}>
      {#each LANGS as l (l)}<option value={l}>{t(`lang-${l}`)}</option>{/each}
    </select>
  </label>
  <div class="row">
    <span class="label">{t("general-launch-at-login")}</span>
    <Toggle bind:checked={config.launch_at_login} label={t("general-launch-at-login")} onchange={scheduleSave} />
  </div>
  <div class="row">
    <span class="label">{t("general-notify-converted")}<span class="hint">{t("general-notify-converted-hint")}</span></span>
    <Toggle checked={config.notify !== "never"} label={t("general-notify-converted")} onchange={setNotify} />
  </div>
  {#if config.notify !== "never"}
    <label class="row sub">
      <input
        type="checkbox"
        checked={config.notify === "first-per-app"}
        onchange={(e) => {
          config.notify = e.currentTarget.checked ? "first-per-app" : "every";
          scheduleSave();
        }}
      />
      <span class="label">{t("general-notify-first-only")}<span class="hint">{t("general-notify-first-only-hint")}</span></span>
    </label>
  {/if}
  <label class="row">
    <span class="label">{t("general-sensitivity")}<span class="hint">{t(`sensitivity-${config.sensitivity}-hint`)}</span></span>
    <select bind:value={config.sensitivity} onchange={scheduleSave}>
      {#each SENS as s (s)}<option value={s}>{t(`sensitivity-${s}`)}</option>{/each}
    </select>
  </label>
</div>

<h2>{t("general-shortcuts")}</h2>
<div class="group">
  {#each SHORTCUTS as k (k)}
    <div class="row">
      <span class="label">{t(`shortcut-${k}`)}<span class="hint">{t(`shortcut-${k}-hint`)}</span></span>
      <ShortcutRecorder value={config.shortcuts[k]} label={t(`shortcut-${k}`)} onchange={(v) => setShortcut(k, v)} />
    </div>
  {/each}
</div>
<p class="group-footer">{t("general-shortcuts-hint")}</p>

<h2>{t("general-config-file")}</h2>
<div class="group">
  <div class="row">
    <span class="grow mono small path" title={app.state?.config_path}>{app.state?.config_path}</span>
    <button type="button" onclick={() => api.openConfigFolder()}>{t("general-open-folder")}</button>
  </div>
  <div class="row">
    <span class="label">{t("general-restore-defaults")}<span class="hint">{t("general-restore-defaults-hint")}</span></span>
    <button type="button" class="danger" onclick={() => (resetOpen = true)}>{t("general-restore-defaults")}…</button>
  </div>
</div>
<p class="group-footer">{t("general-version", { version: app.state?.version ?? "" })}</p>

<Dialog bind:open={resetOpen} title={t("general-restore-title")} width={400}>
  <p>{t("general-restore-body")}</p>
  {#snippet actions()}
    <button type="button" onclick={() => (resetOpen = false)}>{t("cancel")}</button>
    <button type="button" class="primary danger-fill" onclick={restoreDefaults}>{t("general-restore-defaults")}</button>
  {/snippet}
</Dialog>

<style>
  .sub { padding-left: 24px; }
  .sub input { margin: 0; }
  .path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; -webkit-user-select: text; }
</style>
