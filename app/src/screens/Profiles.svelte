<script lang="ts">
  import Dialog from "../components/Dialog.svelte";
  import PreviewPane from "../components/PreviewPane.svelte";
  import ProfileOptions from "../components/ProfileOptions.svelte";
  import Toggle from "../components/Toggle.svelte";
  import type { FormatKind } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, profilesInUse, scheduleSave } from "../lib/store.svelte";

  const FORMATS: FormatKind[] = ["html", "whatsapp", "telegram", "plain", "passthrough"];

  const config = $derived(app.config!);
  const names = $derived(Object.keys(config.profiles).sort());
  const inUse = $derived(profilesInUse(config));

  let selected = $state("");
  $effect(() => {
    if (!names.includes(selected)) selected = names[0] ?? "";
  });
  const profile = $derived(config.profiles[selected]);
  const usedBy = $derived(config.rules.filter((r) => r.profile === selected).map((r) => r.name));

  let markdown = $state(t("preview-sample"));

  // Add / rename dialog
  let nameOpen = $state(false);
  let renaming = $state(false);
  let nameDraft = $state("");
  let formatDraft = $state<FormatKind>("html");
  const nameError = $derived(
    !nameDraft.trim()
      ? t("profile-error-name-empty")
      : nameDraft.trim() !== (renaming ? selected : "") && nameDraft.trim() in config.profiles
        ? t("profile-error-name-taken")
        : "",
  );

  let deleteOpen = $state(false);

  function openAdd() {
    renaming = false;
    nameDraft = "";
    formatDraft = "html";
    nameOpen = true;
  }

  function openRename() {
    renaming = true;
    nameDraft = selected;
    nameOpen = true;
  }

  function submitName() {
    if (nameError) return;
    const name = nameDraft.trim();
    if (renaming) {
      if (name !== selected) {
        config.profiles[name] = config.profiles[selected];
        delete config.profiles[selected];
        for (const r of config.rules) if (r.profile === selected) r.profile = name;
      }
    } else {
      config.profiles[name] = { format: formatDraft, restore_clipboard: true };
    }
    selected = name;
    nameOpen = false;
    scheduleSave();
  }

  function setFormat(f: FormatKind) {
    profile.format = f;
    delete profile.options;
    scheduleSave();
  }

  function remove() {
    delete config.profiles[selected];
    deleteOpen = false;
    scheduleSave();
  }

  function listKeys(e: KeyboardEvent) {
    const i = names.indexOf(selected);
    if (e.key === "ArrowDown" && i < names.length - 1) selected = names[i + 1];
    else if (e.key === "ArrowUp" && i > 0) selected = names[i - 1];
    else return;
    e.preventDefault();
    queueMicrotask(() => document.getElementById(`profile-${selected}`)?.focus());
  }
</script>

<h1>{t("nav-profiles")}</h1>
<p class="muted intro">{t("profiles-intro")}</p>

<div class="layout">
  <div class="side">
    <div class="group list" role="listbox" tabindex="-1" aria-label={t("nav-profiles")} onkeydown={listKeys}>
      {#each names as n (n)}
        <div
          id="profile-{n}"
          role="option"
          tabindex={n === selected ? 0 : -1}
          aria-selected={n === selected}
          class="item"
          class:selected={n === selected}
          onclick={() => (selected = n)}
          onkeydown={(e) => e.key === "Enter" && (selected = n)}
        >
          <span>{n}</span>
          <span class="small muted">{t(`format-${config.profiles[n].format}`)}</span>
        </div>
      {/each}
    </div>
    <div class="tools">
      <button type="button" class="icon" aria-label={t("profiles-add")} title={t("profiles-add")} onclick={openAdd}>＋</button>
      <button
        type="button"
        class="icon"
        aria-label={t("profiles-delete")}
        title={inUse.has(selected) ? t("profiles-delete-blocked", { rules: usedBy.join(", ") }) : t("profiles-delete")}
        disabled={!profile || inUse.has(selected)}
        onclick={() => (deleteOpen = true)}>－</button
      >
    </div>
  </div>

  <div class="main">
    {#if profile}
      <div class="group">
        <div class="row">
          <span class="label"><strong>{selected}</strong>
            <span class="hint">{usedBy.length ? t("profiles-used-by", { rules: usedBy.join(", ") }) : t("profiles-unused")}</span>
          </span>
          <button type="button" onclick={openRename}>{t("profiles-rename")}</button>
        </div>
        <label class="row">
          <span class="label">{t("profile-format")}</span>
          <select value={profile.format} onchange={(e) => setFormat(e.currentTarget.value as FormatKind)}>
            {#each FORMATS as f (f)}<option value={f}>{t(`format-${f}`)}</option>{/each}
          </select>
        </label>
        <ProfileOptions {profile} onchange={scheduleSave} />
        <div class="row">
          <span class="label">{t("profile-restore")}<span class="hint">{t("profile-restore-hint")}</span></span>
          <Toggle bind:checked={profile.restore_clipboard} label={t("profile-restore")} onchange={scheduleSave} />
        </div>
      </div>

      <h2>{t("preview-title")}</h2>
      <PreviewPane {profile} bind:markdown />
    {:else}
      <p class="empty">{t("profiles-empty")}</p>
    {/if}
  </div>
</div>

<Dialog bind:open={nameOpen} title={renaming ? t("profiles-rename") : t("profiles-add")} width={380}>
  <form id="profile-name-form" class="group" onsubmit={(e) => { e.preventDefault(); submitName(); }}>
    <label class="row">
      <span class="label">{t("profile-name")}</span>
      <input type="text" bind:value={nameDraft} class:invalid={!!nameError && !!nameDraft} aria-invalid={!!nameError} />
    </label>
    {#if !renaming}
      <label class="row">
        <span class="label">{t("profile-format")}</span>
        <select bind:value={formatDraft}>
          {#each FORMATS as f (f)}<option value={f}>{t(`format-${f}`)}</option>{/each}
        </select>
      </label>
    {/if}
  </form>
  {#if nameError && nameDraft}<p class="group-footer err" role="alert">{nameError}</p>{/if}
  {#if renaming && usedBy.length}<p class="group-footer">{t("profiles-rename-hint")}</p>{/if}
  {#snippet actions()}
    <button type="button" onclick={() => (nameOpen = false)}>{t("cancel")}</button>
    <button type="submit" form="profile-name-form" class="primary" disabled={!!nameError}>{renaming ? t("save") : t("add")}</button>
  {/snippet}
</Dialog>

<Dialog bind:open={deleteOpen} title={t("profiles-delete-title", { name: selected })} width={380}>
  <p>{t("profiles-delete-body")}</p>
  {#snippet actions()}
    <button type="button" onclick={() => (deleteOpen = false)}>{t("cancel")}</button>
    <button type="button" class="primary danger-fill" onclick={remove}>{t("delete")}</button>
  {/snippet}
</Dialog>

<style>
  .intro { margin: -6px 0 14px; }
  .layout { display: grid; grid-template-columns: 150px 1fr; gap: 14px; align-items: start; }
  .list { padding: 4px; }
  .item { display: flex; flex-direction: column; padding: 5px 8px; border-radius: 6px; outline-offset: -2px; }
  .item.selected { background: var(--accent); color: var(--accent-text); }
  .item.selected .muted { color: inherit; opacity: 0.8; }
  .tools { display: flex; gap: 2px; margin-top: 4px; }
  .tools button { font-size: 14px; }
  .main { min-width: 0; }
  .main :global(select) { max-width: 170px; }
  .err { color: var(--danger); }
  input[type="text"] { width: 170px; }
  /* Narrow window: profile list becomes a wrapping row above the editor. */
  @media (max-width: 760px) {
    .layout { grid-template-columns: minmax(0, 1fr); }
    .side { display: flex; align-items: flex-start; gap: 6px; }
    .list { flex: 1; display: flex; flex-wrap: wrap; gap: 2px; }
    .item { flex-direction: row; gap: 6px; align-items: baseline; }
    .tools { margin-top: 2px; }
  }
</style>
