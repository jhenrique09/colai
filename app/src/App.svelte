<script lang="ts">
  import SaveBanner from "./components/SaveBanner.svelte";
  import StatusPill from "./components/StatusPill.svelte";
  import { isTauri } from "./lib/backend";
  import { t } from "./lib/i18n.svelte";
  import { app, init, type Screen } from "./lib/store.svelte";
  import Apps from "./screens/Apps.svelte";
  import Diagnostics from "./screens/Diagnostics.svelte";
  import General from "./screens/General.svelte";
  import Onboarding from "./screens/Onboarding.svelte";
  import Permissions from "./screens/Permissions.svelte";
  import Profiles from "./screens/Profiles.svelte";

  const NAV: { id: Screen; icon: string }[] = [
    { id: "apps", icon: "▦" },
    { id: "profiles", icon: "¶" },
    { id: "general", icon: "⚙︎" },
    { id: "permissions", icon: "✋︎" },
    { id: "diagnostics", icon: "≡" },
  ];

  let loadError = $state("");
  init().catch((e) => (loadError = String(e)));

  let main: HTMLElement | undefined = $state();
  $effect(() => {
    void app.screen;
    main?.scrollTo(0, 0);
  });

  function navKeys(e: KeyboardEvent) {
    const i = NAV.findIndex((n) => n.id === app.screen);
    let next = i;
    if (e.key === "ArrowDown") next = Math.min(NAV.length - 1, i + 1);
    else if (e.key === "ArrowUp") next = Math.max(0, i - 1);
    else return;
    e.preventDefault();
    app.screen = NAV[next].id;
    queueMicrotask(() => document.getElementById(`nav-${NAV[next].id}`)?.focus());
  }
</script>

{#if loadError}
  <div class="center"><div class="banner error" role="alert">{loadError}</div></div>
{:else if !app.ready || !app.config}
  <div class="center muted">{t("loading")}</div>
{:else if app.screen === "onboarding"}
  <Onboarding />
{:else}
  <div class="shell">
    <nav aria-label={t("app-name")}>
      <div class="brand">
        <strong>{t("app-name")}</strong>
        <span class="small muted">{t("app-slogan")}</span>
      </div>
      <ul>
        {#each NAV as n (n.id)}
          <li>
            <button
              id="nav-{n.id}"
              type="button"
              class:selected={app.screen === n.id}
              aria-current={app.screen === n.id ? "page" : undefined}
              tabindex={app.screen === n.id ? 0 : -1}
              onclick={() => (app.screen = n.id)}
              onkeydown={navKeys}
            >
              <span class="ico" aria-hidden="true">{n.icon}</span>{t(`nav-${n.id}`)}
              {#if n.id === "permissions" && app.status && !app.status.accessibility}<span class="alert" aria-label={t("perm-missing")}>!</span>{/if}
              {#if n.id === "general" && app.update.state === "available"}<span class="dot" role="img" aria-label={t("updates-available", { version: app.update.version })}></span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if !isTauri}<p class="small muted mock">{t("mock-mode")}</p>{/if}
    </nav>

    <div class="content">
      <header>
        <span class="small muted saving" aria-live="polite">{app.saving ? t("saving") : ""}</span>
        <StatusPill />
      </header>
      <main bind:this={main}>
        <SaveBanner />
        {#if app.screen === "apps"}<Apps />
        {:else if app.screen === "profiles"}<Profiles />
        {:else if app.screen === "general"}<General />
        {:else if app.screen === "permissions"}<Permissions />
        {:else if app.screen === "diagnostics"}<Diagnostics />
        {/if}
      </main>
    </div>
  </div>
{/if}

<style>
  .center { height: 100%; display: grid; place-items: center; padding: 24px; }
  /* Only <main> scrolls: sidebar and header stay put. min-height: 0 lets grid/flex children shrink. */
  .shell { display: grid; grid-template-columns: clamp(170px, 26vw, 210px) minmax(0, 1fr); height: 100vh; overflow: hidden; }
  nav {
    background: var(--sidebar); border-right: 1px solid var(--separator); padding: 14px 10px;
    display: flex; flex-direction: column; min-height: 0; overflow-y: auto;
  }
  .brand { display: flex; flex-direction: column; padding: 4px 8px 14px; }
  .brand strong { font-size: 15px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 1px; }
  ul button {
    width: 100%; display: flex; align-items: center; gap: 8px; border: none; background: none; text-align: left;
    padding: 5px 8px; border-radius: 6px; min-height: 28px;
  }
  ul button:hover:not(.selected) { background: var(--selected); filter: none; }
  ul button.selected { background: var(--accent); color: var(--accent-text); }
  .ico { width: 20px; height: 20px; border-radius: 5px; display: grid; place-items: center; background: color-mix(in srgb, var(--text-2) 25%, transparent); font-size: 12px; }
  .selected .ico { background: rgba(255, 255, 255, 0.25); }
  .alert { margin-left: auto; width: 16px; height: 16px; border-radius: 50%; background: #ff9f0a; color: #fff; font-size: 10px; font-weight: 700; display: grid; place-items: center; }
  .dot { margin-left: auto; width: 8px; height: 8px; border-radius: 50%; background: var(--accent); flex: none; }
  .selected .dot { background: var(--accent-text); }
  .mock { margin-top: auto; padding: 0 8px; }
  .content { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100vh; }
  header { flex: none; display: flex; align-items: center; justify-content: flex-end; gap: 12px; padding: 10px 18px 6px; }
  .saving { margin-right: auto; }
  main { flex: 1 1 auto; min-height: 0; overflow-y: auto; overflow-x: hidden; padding: 4px 24px 28px; }
</style>
