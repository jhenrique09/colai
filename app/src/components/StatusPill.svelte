<script lang="ts">
  // Active/paused indicator with pause menu (15 min, 1 h, until resumed) and resume.
  import { api } from "../lib/backend";
  import { t, language } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";

  let menuOpen = $state(false);
  let menu: HTMLDivElement | undefined = $state();

  const status = $derived(app.status);
  const paused = $derived(status?.pause !== "active");

  const text = $derived.by(() => {
    if (!status) return "";
    if (!status.accessibility) return t("tray-status-no-permission");
    if (status.pause === "paused") return t("tray-status-paused");
    if (status.pause === "paused_until" && status.paused_until_ms) {
      const time = new Date(status.paused_until_ms).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" });
      return t("tray-status-paused-until", { time });
    }
    return t("tray-status-active");
  });

  async function pause(minutes: number | null) {
    menuOpen = false;
    await api.pause(minutes);
  }

  $effect(() => {
    if (!menuOpen) return;
    menu?.querySelector("button")?.focus();
    const close = (e: MouseEvent) => {
      if (!menu?.parentElement?.contains(e.target as Node)) menuOpen = false;
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  });

  function menuKeys(e: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll("button") ?? [])];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") menuOpen = false;
    else if (e.key === "ArrowDown") items[(i + 1) % items.length]?.focus();
    else if (e.key === "ArrowUp") items[(i - 1 + items.length) % items.length]?.focus();
    else return;
    e.preventDefault();
  }
</script>

{#if status}
  <div class="pill-wrap">
    <span class="pill" class:paused class:warn={!status.accessibility} role="status">
      <span class="dot" aria-hidden="true"></span>{text}
    </span>
    {#if paused}
      <button type="button" onclick={() => api.resume()}>{t("tray-resume")}</button>
    {:else}
      <button type="button" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
        {t("status-pause")} ▾
      </button>
      {#if menuOpen}
        <div class="menu" role="menu" tabindex="-1" bind:this={menu} onkeydown={menuKeys}>
          <button role="menuitem" type="button" onclick={() => pause(15)}>{t("tray-pause-15")}</button>
          <button role="menuitem" type="button" onclick={() => pause(60)}>{t("tray-pause-60")}</button>
          <button role="menuitem" type="button" onclick={() => pause(null)}>{t("tray-pause-indefinitely")}</button>
        </div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .pill-wrap { position: relative; display: flex; align-items: center; gap: 8px; }
  .pill {
    display: inline-flex; align-items: center; gap: 6px; padding: 3px 10px; border-radius: 999px;
    background: color-mix(in srgb, var(--ok) 15%, transparent); font-size: 12px; white-space: nowrap;
  }
  .pill .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--ok); }
  .pill.paused { background: color-mix(in srgb, var(--text-2) 18%, transparent); }
  .pill.paused .dot { background: var(--text-2); }
  .pill.warn { background: var(--warn-bg); }
  .pill.warn .dot { background: #ff9f0a; }
  .menu {
    position: absolute; right: 0; top: calc(100% + 4px); z-index: 10; min-width: 190px;
    background: var(--card); border: 1px solid var(--card-border); border-radius: 8px; padding: 4px;
    box-shadow: var(--shadow); display: flex; flex-direction: column;
  }
  .menu button { border: none; background: none; text-align: left; border-radius: 5px; padding: 4px 10px; }
  .menu button:hover, .menu button:focus { background: var(--accent); color: var(--accent-text); outline: none; }
</style>
