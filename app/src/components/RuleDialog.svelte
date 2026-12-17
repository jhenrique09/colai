<script lang="ts">
  // Edits a copy of a rule; the caller applies it on save.
  import type { Rule } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import Dialog from "./Dialog.svelte";
  import Toggle from "./Toggle.svelte";

  let {
    open = $bindable(false),
    rule,
    profiles,
    takenNames,
    isNew = false,
    onsave,
  }: {
    open?: boolean;
    rule: Rule;
    profiles: string[];
    /** Names of the other rules (must stay unique). */
    takenNames: string[];
    isNew?: boolean;
    onsave: (r: Rule) => void;
  } = $props();

  let name = $state("");
  let enabled = $state(true);
  let profile = $state("");
  let alwaysConvert = $state(false);
  let bundles = $state<string[]>([]);
  let processes = $state("");
  let titleContains = $state("");
  let titleRegex = $state("");
  let newBundle = $state("");

  // Load the draft each time the dialog opens.
  $effect(() => {
    if (!open) return;
    name = rule.name;
    enabled = rule.enabled;
    profile = rule.profile;
    alwaysConvert = rule.always_convert;
    bundles = [...(rule.match.mac_bundle ?? [])];
    processes = (rule.match.process ?? []).join(", ");
    titleContains = rule.match.title_contains ?? "";
    titleRegex = rule.match.title_regex ?? "";
    newBundle = "";
  });

  const nameError = $derived(
    !name.trim() ? t("rule-error-name-empty") : takenNames.includes(name.trim()) ? t("rule-error-name-taken") : "",
  );
  const processList = $derived(processes.split(",").map((p) => p.trim()).filter(Boolean));
  const matchError = $derived(bundles.length === 0 && processList.length === 0 ? t("rule-error-no-app") : "");
  const regexError = $derived.by(() => {
    if (!titleRegex) return "";
    try {
      new RegExp(titleRegex);
      return "";
    } catch {
      return t("rule-error-regex");
    }
  });
  const valid = $derived(!nameError && !matchError && !regexError && profiles.includes(profile));

  function addBundle() {
    const b = newBundle.trim();
    if (b && !bundles.includes(b)) bundles.push(b);
    newBundle = "";
  }

  function save() {
    if (!valid) return;
    const match: Rule["match"] = {};
    if (bundles.length) match.mac_bundle = [...bundles];
    if (processList.length) match.process = processList;
    if (titleContains.trim()) match.title_contains = titleContains.trim();
    if (titleRegex) match.title_regex = titleRegex;
    onsave({ name: name.trim(), enabled, profile, always_convert: alwaysConvert, match });
    open = false;
  }
</script>

<Dialog bind:open title={isNew ? t("rule-dialog-add-title") : t("rule-dialog-edit-title")} width={480}>
  <form id="rule-form" onsubmit={(e) => { e.preventDefault(); save(); }}>
    <div class="group">
      <label class="row">
        <span class="label">{t("rule-name")}</span>
        <input type="text" bind:value={name} class:invalid={!!nameError} aria-invalid={!!nameError} />
      </label>
      {#if nameError}<p class="row err small" role="alert">{nameError}</p>{/if}
      <div class="row">
        <span class="label">{t("rule-enabled")}</span>
        <Toggle bind:checked={enabled} label={t("rule-enabled")} />
      </div>
      <label class="row">
        <span class="label">{t("rule-profile")}</span>
        <select bind:value={profile}>
          {#each profiles as p (p)}<option value={p}>{p}</option>{/each}
        </select>
      </label>
      <div class="row">
        <span class="label">{t("rule-always-convert")}<span class="hint">{t("rule-always-convert-hint")}</span></span>
        <Toggle bind:checked={alwaysConvert} label={t("rule-always-convert")} />
      </div>
    </div>

    <h2>{t("rule-apps")}</h2>
    <div class="group">
      {#each bundles as b, i (b)}
        <div class="row">
          <span class="grow mono">{b}</span>
          <button type="button" class="icon" aria-label={t("rule-remove-bundle", { bundle: b })} onclick={() => bundles.splice(i, 1)}>✕</button>
        </div>
      {/each}
      <div class="row">
        <input
          type="text"
          class="grow mono"
          placeholder="com.example.App"
          aria-label={t("rule-add-bundle")}
          bind:value={newBundle}
          onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); addBundle(); } }}
        />
        <button type="button" onclick={addBundle} disabled={!newBundle.trim()}>{t("rule-add-bundle")}</button>
      </div>
      <label class="row">
        <span class="label">{t("rule-process")}<span class="hint">{t("rule-process-hint")}</span></span>
        <input type="text" class="mono" bind:value={processes} />
      </label>
    </div>
    {#if matchError}<p class="group-footer err" role="alert">{matchError}</p>{/if}

    <h2>{t("rule-title")}</h2>
    <div class="group">
      <label class="row">
        <span class="label">{t("rule-title-contains")}</span>
        <input type="text" bind:value={titleContains} />
      </label>
      <label class="row">
        <span class="label">{t("rule-title-regex")}</span>
        <input type="text" class="mono" bind:value={titleRegex} class:invalid={!!regexError} aria-invalid={!!regexError} />
      </label>
    </div>
    <p class="group-footer" class:err={!!regexError}>{regexError || t("rule-title-hint")}</p>
  </form>

  {#snippet actions()}
    <button type="button" onclick={() => (open = false)}>{t("cancel")}</button>
    <button type="submit" form="rule-form" class="primary" disabled={!valid}>{isNew ? t("add") : t("save")}</button>
  {/snippet}
</Dialog>

<style>
  .err { color: var(--danger); }
  p.row { min-height: 0; padding-top: 0; border-top: none !important; }
  input[type="text"] { width: 220px; }
  .row .grow { width: auto; }
</style>
