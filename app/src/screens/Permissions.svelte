<script lang="ts">
  import { api } from "../lib/backend";
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";

  let { compact = false }: { compact?: boolean } = $props();

  let granted = $state<boolean | null>(app.status?.accessibility ?? null);

  // Poll every second: macOS sends no event when the user flips the switch.
  $effect(() => {
    const check = async () => {
      granted = await api.accessibility();
      if (app.status) app.status.accessibility = granted;
    };
    void check();
    const timer = setInterval(check, 1000);
    return () => clearInterval(timer);
  });
</script>

{#if !compact}<h1>{t("nav-permissions")}</h1>{/if}

<div class="group">
  <div class="row">
    <span class="state" class:ok={granted} aria-hidden="true">{granted ? "✓" : "!"}</span>
    <span class="label">
      <strong>{t("perm-accessibility")}</strong>
      <span class="hint" role="status">{granted === null ? t("loading") : granted ? t("perm-granted") : t("perm-missing")}</span>
    </span>
    {#if granted === false}
      <button type="button" class="primary" onclick={() => api.requestAccessibility()}>{t("perm-request")}</button>
      <button type="button" onclick={() => api.openAccessibilitySettings()}>{t("perm-open-settings")}</button>
    {/if}
  </div>
</div>
<p class="group-footer">{t("perm-why")}</p>
{#if granted === false}<p class="group-footer">{t("perm-steps")}</p>{/if}

{#if !compact}
  <h2>{t("perm-secure-input-title")}</h2>
  <div class="group"><p class="row muted">{t("perm-secure-input")}</p></div>
  <h2>{t("perm-privacy-title")}</h2>
  <div class="group"><p class="row muted">{t("perm-privacy")}</p></div>
{/if}

<style>
  .state {
    width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; flex: none;
    background: #ff9f0a; color: #fff; font-weight: 700; font-size: 12px;
  }
  .state.ok { background: var(--ok); }
</style>
