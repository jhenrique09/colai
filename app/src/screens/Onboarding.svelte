<script lang="ts">
  // First run: language → permission → which apps → try it → done.
  import AppIcon from "../components/AppIcon.svelte";
  import Toggle from "../components/Toggle.svelte";
  import type { Language } from "../lib/api";
  import { api, isTauri } from "../lib/backend";
  import { describeRule, describeScope, loadIcons, ruleIcon, sections } from "../lib/describe.svelte";
  import { setLanguage, t } from "../lib/i18n.svelte";
  import { app, scheduleSave } from "../lib/store.svelte";
  import Permissions from "./Permissions.svelte";

  const STEPS = ["language", "permission", "apps", "test"] as const;
  let step = $state(0);
  const config = $derived(app.config!);
  $effect(() => {
    void loadIcons();
  });

  // Apps step: sections, running apps (known icon) first; big sections collapse behind one switch.
  const COLLAPSE_OVER = 4;
  const grouped = $derived(
    sections(config).map((sec) => ({
      ...sec,
      indexes: [...sec.indexes].sort((a, b) => Number(!ruleIcon(config.rules[a])) - Number(!ruleIcon(config.rules[b]))),
    })),
  );
  let expanded = $state<Record<string, boolean>>({});

  function setAll(indexes: number[], on: boolean) {
    for (const i of indexes) config.rules[i].enabled = on;
    scheduleSave();
  }

  function chooseLanguage(l: Exclude<Language, "auto">) {
    config.language = l;
    setLanguage(l);
    scheduleSave();
  }

  // Guided test: succeed on the first conversion that happens while this step is shown.
  let testStartId = $state<number | null>(null);
  $effect(() => {
    if (STEPS[step] === "test" && testStartId === null) testStartId = app.timeline.at(-1)?.id ?? 0;
  });
  const success = $derived(
    testStartId !== null ? app.timeline.find((d) => d.id > testStartId! && d.outcome === "converted") : undefined,
  );

  let copied = $state(false);
  async function copySample() {
    await navigator.clipboard.writeText(t("onboarding-test-sample"));
    copied = true;
  }

  async function finish() {
    await api.finishOnboarding();
    if (app.state) app.state.onboarded = true;
    app.screen = "apps";
  }

  let heading: HTMLHeadingElement | undefined = $state();
  $effect(() => {
    void step;
    heading?.focus();
  });
</script>

<div class="wrap">
  <ol class="dots" aria-label={t("onboarding-progress", { step: step + 1, total: STEPS.length })}>
    {#each STEPS as s, i (s)}<li class:done={i < step} class:current={i === step} aria-current={i === step ? "step" : undefined}><span class="sr-only">{t(`onboarding-step-${s}`)}</span></li>{/each}
  </ol>

  <section>
    {#if STEPS[step] === "language"}
      <h1 tabindex="-1" bind:this={heading}>{t("onboarding-welcome")}</h1>
      <p class="muted lead">{t("onboarding-welcome-body")}</p>
      <fieldset class="group">
        <legend class="sr-only">{t("general-language")}</legend>
        {#each ["pt-BR", "en"] as const as l (l)}
          <label class="row choice">
            <input type="radio" name="lang" value={l} checked={(config.language === "auto" ? app.state?.language : config.language) === l} onchange={() => chooseLanguage(l)} />
            <span class="label">{t(`lang-${l}`)}</span>
          </label>
        {/each}
      </fieldset>
    {:else if STEPS[step] === "permission"}
      <h1 tabindex="-1" bind:this={heading}>{t("onboarding-permission-title")}</h1>
      <p class="muted lead">{t("onboarding-permission-body")}</p>
      <Permissions compact />
    {:else if STEPS[step] === "apps"}
      <h1 tabindex="-1" bind:this={heading}>{t("onboarding-apps-title")}</h1>
      <p class="muted lead">{t("onboarding-apps-body")}</p>
      {#each grouped as sec (sec.group)}
        {@const on = sec.indexes.filter((i) => config.rules[i].enabled).length}
        {@const collapsible = sec.indexes.length > COLLAPSE_OVER}
        <h2>{t(`group-${sec.group}`)}</h2>
        <div class="group">
          {#if collapsible}
            <div class="row">
              <span class="label">{t(`group-${sec.group}-all`)}
                <span class="hint">{t("onboarding-apps-enabled-count", { on, total: sec.indexes.length })}</span></span>
              <button type="button" class="link small" aria-expanded={!!expanded[sec.group]} onclick={() => (expanded[sec.group] = !expanded[sec.group])}>
                {expanded[sec.group] ? t("onboarding-apps-hide") : t("onboarding-apps-choose")}
              </button>
              <Toggle checked={on === sec.indexes.length} label={t(`group-${sec.group}-all`)} onchange={(v) => setAll(sec.indexes, v)} />
            </div>
          {/if}
          {#if !collapsible || expanded[sec.group]}
            {#each sec.indexes as i (i)}
              {@const rule = config.rules[i]}
              <div class="row" class:off={!rule.enabled} class:nested={collapsible}>
                <AppIcon src={ruleIcon(rule)} name={rule.name} />
                <span class="label">{rule.name}<span class="hint">{describeScope(rule) || describeRule(config, rule)}</span></span>
                <Toggle bind:checked={config.rules[i].enabled} label={rule.name} onchange={scheduleSave} />
              </div>
            {/each}
          {/if}
        </div>
      {/each}
      <p class="group-footer">{t("onboarding-apps-later")}</p>
    {:else}
      <h1 tabindex="-1" bind:this={heading}>{t("onboarding-test-title")}</h1>
      <ol class="steps">
        <li>
          {t("onboarding-test-step1")}
          <button type="button" onclick={copySample}>{copied ? t("preview-copied") : t("onboarding-test-copy")}</button>
        </li>
        <li>{t("onboarding-test-step2")}</li>
        <li>{t("onboarding-test-step3")}</li>
      </ol>
      <pre class="sample mono">{t("onboarding-test-sample")}</pre>
      <div class="result" role="status" aria-live="polite">
        {#if success}
          <span class="ok">✓ {t("onboarding-test-success", { rule: success.rule ?? "" })}</span>
        {:else}
          <span class="muted">{t("onboarding-test-waiting")}</span>
          {#if !isTauri}
            <button type="button" class="link small" onclick={() => (window as unknown as { __colaiMockPaste: () => void }).__colaiMockPaste()}>{t("onboarding-test-simulate")}</button>
          {/if}
        {/if}
      </div>
    {/if}
  </section>

  <div class="nav">
    {#if step > 0}<button type="button" onclick={() => step--}>{t("back")}</button>{/if}
    <span class="grow"></span>
    {#if step < STEPS.length - 1}
      <button type="button" class="primary" onclick={() => step++}>{t("next")}</button>
    {:else}
      <button type="button" class:primary={!!success} onclick={finish}>{success ? t("onboarding-finish") : t("onboarding-skip-test")}</button>
    {/if}
  </div>
</div>

<style>
  .wrap { max-width: 540px; margin: 0 auto; height: 100vh; display: flex; flex-direction: column; padding: 24px 24px 18px; }
  section { flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: 0 2px 8px; }
  .dots, .nav { flex: none; }
  .nested { padding-left: 28px; }
  .off :global(img), .off :global(.ph), .off .label { opacity: 0.55; }
  h1 { font-size: 22px; outline: none; }
  .lead { margin: -4px 0 18px; }
  .dots { display: flex; gap: 6px; list-style: none; padding: 0; margin: 0 0 22px; justify-content: center; }
  .dots li { width: 7px; height: 7px; border-radius: 50%; background: var(--separator); }
  .dots li.done { background: color-mix(in srgb, var(--accent) 50%, transparent); }
  .dots li.current { background: var(--accent); }
  fieldset { margin: 0; padding: 0; }
  .choice input { margin: 0; }
  .steps { padding-left: 20px; display: flex; flex-direction: column; gap: 8px; }
  .steps button { margin-left: 6px; }
  .sample { background: var(--card); border: 1px solid var(--card-border); border-radius: var(--radius); padding: 10px 12px; white-space: pre-wrap; user-select: text; -webkit-user-select: text; }
  .result { display: flex; gap: 10px; align-items: center; min-height: 24px; }
  .ok { color: var(--ok); font-weight: 600; }
  .nav { display: flex; gap: 8px; padding-top: 14px; }
  .grow { flex: 1; }
</style>
