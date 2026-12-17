<script lang="ts">
  // Shows why the last save was rejected (edits stay on screen) or that config.toml on disk is invalid.
  import { t } from "../lib/i18n.svelte";
  import { app, discardEdits, saveNow } from "../lib/store.svelte";
</script>

{#if app.saveErrors.length}
  <div class="banner error" role="alert">
    <div class="grow">
      <strong>{t("save-error-title")}</strong>
      <ul>
        {#each app.saveErrors as problem, i (i)}<li>{problem}</li>{/each}
      </ul>
      <p class="small muted">{t("save-error-hint")}</p>
    </div>
    <button type="button" onclick={() => saveNow()}>{t("save-retry")}</button>
    <button type="button" onclick={() => discardEdits()}>{t("save-discard")}</button>
  </div>
{/if}
{#if app.diskError}
  <div class="banner warn" role="alert">
    <div class="grow">
      <strong>{t("disk-error-title")}</strong>
      <p class="mono small">{app.diskError}</p>
    </div>
  </div>
{/if}
