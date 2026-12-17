<script lang="ts">
  import AddAppDialog from "../components/AddAppDialog.svelte";
  import AppIcon from "../components/AppIcon.svelte";
  import Dialog from "../components/Dialog.svelte";
  import RuleDialog from "../components/RuleDialog.svelte";
  import Toggle from "../components/Toggle.svelte";
  import type { Rule } from "../lib/api";
  import { describeRule, loadIcons, ruleIcon, sections } from "../lib/describe.svelte";
  import { t } from "../lib/i18n.svelte";
  import { app, scheduleSave } from "../lib/store.svelte";
  import { guessProfile, uniqueName, type PickedApp } from "../lib/util";

  const config = $derived(app.config!);
  const profiles = $derived(Object.keys(config.profiles).sort());

  $effect(() => {
    void loadIcons();
  });

  let addOpen = $state(false);
  let ruleOpen = $state(false);
  let editing = $state<{ index: number | null; rule: Rule }>({ index: null, rule: emptyRule() });
  let deleteIndex = $state<number | null>(null);
  let deleteOpen = $state(false);

  function emptyRule(): Rule {
    return { name: "", enabled: true, match: {}, profile: "", always_convert: false };
  }

  function edit(i: number) {
    editing = { index: i, rule: $state.snapshot(config.rules[i]) as Rule };
    ruleOpen = true;
  }

  function picked(a: PickedApp) {
    const rule: Rule = {
      name: uniqueName(a.name, config.rules.map((r) => r.name)),
      enabled: true,
      match: { mac_bundle: [a.bundle_id], ...(a.title_contains ? { title_contains: a.title_contains } : {}) },
      profile: guessProfile(a, profiles),
      always_convert: false,
    };
    editing = { index: null, rule };
    ruleOpen = true;
  }

  function saveRule(r: Rule) {
    if (editing.index === null) config.rules.push(r);
    else config.rules[editing.index] = r;
    scheduleSave();
  }

  // Arrows swap a rule with its neighbour in the same section (sections are display-only;
  // the real order in config.rules is what matching uses).
  function move(i: number, to: number) {
    const rules = config.rules;
    [rules[i], rules[to]] = [rules[to], rules[i]];
    scheduleSave();
    queueMicrotask(() => document.getElementById(`rule-${to}`)?.querySelector<HTMLElement>(to < i ? ".up" : ".down")?.focus());
  }

  function askDelete(i: number) {
    deleteIndex = i;
    deleteOpen = true;
  }

  function confirmDelete() {
    if (deleteIndex !== null) config.rules.splice(deleteIndex, 1);
    deleteOpen = false;
    scheduleSave();
  }

  function apps(r: Rule): string {
    return [...(r.match.mac_bundle ?? []), ...(r.match.process ?? [])].join(", ");
  }

  const grouped = $derived(sections(config));
  const takenNames = $derived(config.rules.filter((_, i) => i !== editing.index).map((r) => r.name));
</script>

<h1>{t("nav-apps")}</h1>
<p class="muted intro">{t("apps-intro")}</p>

{#each grouped as section (section.group)}
  <h2>{t(`group-${section.group}`)}</h2>
  <div class="group">
    {#each section.indexes as i, k (i)}
      {@const rule = config.rules[i]}
      <div class="row" id="rule-{i}" class:off={!rule.enabled}>
        <div class="order">
          <button type="button" class="icon up" aria-label={t("apps-move-up", { name: rule.name })} disabled={k === 0} onclick={() => move(i, section.indexes[k - 1])}>▲</button>
          <button type="button" class="icon down" aria-label={t("apps-move-down", { name: rule.name })} disabled={k === section.indexes.length - 1} onclick={() => move(i, section.indexes[k + 1])}>▼</button>
        </div>
        <AppIcon src={ruleIcon(rule)} name={rule.name} />
        <div class="label">
          <span class="name">{rule.name}</span>
          {#if app.status?.rule === rule.name}<span class="badge">{t("apps-in-front")}</span>{/if}
          <span class="hint" title={apps(rule)}>{describeRule(config, rule)}</span>
        </div>
        <select
          aria-label={t("apps-profile-for", { name: rule.name })}
          bind:value={config.rules[i].profile}
          onchange={scheduleSave}
        >
          {#each profiles as p (p)}<option value={p}>{p}</option>{/each}
          {#if !profiles.includes(rule.profile)}<option value={rule.profile}>{rule.profile} ⚠︎</option>{/if}
        </select>
        <Toggle bind:checked={config.rules[i].enabled} label={t("apps-enabled-for", { name: rule.name })} onchange={scheduleSave} />
        <button type="button" class="icon" aria-label={t("apps-edit", { name: rule.name })} onclick={() => edit(i)}>✎</button>
        <button type="button" class="icon" aria-label={t("apps-delete", { name: rule.name })} onclick={() => askDelete(i)}>🗑</button>
      </div>
    {/each}
  </div>
{:else}
  <div class="group"><p class="empty">{t("apps-empty")}</p></div>
{/each}
<p class="group-footer">{t("apps-order-hint")}</p>

<div class="bottom">
  <button type="button" class="primary" onclick={() => (addOpen = true)}>{t("apps-add")}</button>
</div>

<AddAppDialog bind:open={addOpen} onpick={picked} />
<RuleDialog bind:open={ruleOpen} rule={editing.rule} {profiles} {takenNames} isNew={editing.index === null} onsave={saveRule} />

<Dialog bind:open={deleteOpen} title={t("apps-delete-title", { name: deleteIndex !== null ? (config.rules[deleteIndex]?.name ?? "") : "" })}>
  <p>{t("apps-delete-body")}</p>
  {#snippet actions()}
    <button type="button" onclick={() => (deleteOpen = false)}>{t("cancel")}</button>
    <button type="button" class="primary danger-fill" onclick={confirmDelete}>{t("delete")}</button>
  {/snippet}
</Dialog>

<style>
  .intro { margin: -6px 0 14px; }
  .order { display: flex; flex-direction: column; }
  .order button { font-size: 8px; min-height: 14px; padding: 0 4px; }
  .name { font-weight: 500; }
  .label .hint { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .badge {
    margin-left: 6px; font-size: 10px; padding: 1px 6px; border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 18%, transparent); color: var(--accent);
  }
  .off .name, .off :global(img), .off :global(.ph) { opacity: 0.5; }
  select { max-width: 110px; }
  .bottom { display: flex; justify-content: flex-end; margin-top: 12px; }
  :global(.danger-fill) { background: var(--danger) !important; border-color: var(--danger) !important; }
</style>
