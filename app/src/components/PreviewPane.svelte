<script lang="ts">
  // Live preview of a profile: type Markdown, see what the target app would receive.
  import type { Preview, Profile } from "../lib/api";
  import { api } from "../lib/backend";
  import { t } from "../lib/i18n.svelte";

  let { profile, markdown = $bindable("") }: { profile: Profile; markdown?: string } = $props();

  let result = $state<Preview | null>(null);
  let error = $state("");
  let showSource = $state(false);
  // Telegram receives the text (it formats on send); the HTML copy is secondary.
  const textFirst = $derived(profile.format === "telegram");
  const rendered = $derived(!!result?.html && showSource === textFirst);
  let copied = $state(false);

  $effect(() => {
    const md = markdown;
    const p = $state.snapshot(profile) as Profile;
    const timer = setTimeout(async () => {
      try {
        result = await api.preview(md, p);
        error = "";
      } catch (e) {
        error = String(e);
      }
    }, 200);
    return () => clearTimeout(timer);
  });

  async function copy() {
    if (!result) return;
    try {
      if (result.html && "ClipboardItem" in window) {
        await navigator.clipboard.write([
          new ClipboardItem({
            "text/html": new Blob([result.html], { type: "text/html" }),
            "text/plain": new Blob([result.plain], { type: "text/plain" }),
          }),
        ]);
      } else {
        await navigator.clipboard.writeText(result.plain);
      }
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="preview">
  <label class="sr-only" for="preview-input">{t("preview-input")}</label>
  <textarea id="preview-input" class="mono" rows="9" bind:value={markdown} spellcheck="false"></textarea>

  <div class="out" aria-live="polite">
    <div class="out-head">
      {#if result}
        <span class="small" class:ok={result.is_markdown} class:muted={!result.is_markdown}>
          {result.is_markdown ? t("preview-would-convert") : t("preview-would-not-convert")}
          · {t("preview-score", { score: result.score.toFixed(1) })}
        </span>
      {/if}
      <span class="grow"></span>
      {#if result?.html}
        <button type="button" class="link small" onclick={() => (showSource = !showSource)}>
          {rendered ? t("preview-show-text") : t("preview-show-rendered")}
        </button>
      {/if}
      <button type="button" onclick={copy} disabled={!result}>{copied ? t("preview-copied") : t("preview-copy")}</button>
    </div>
    {#if error}
      <p class="err small" role="alert">{error}</p>
    {:else if result}
      {#if rendered}
        <!-- HTML comes escaped and sanitised from colai-core. -->
        <div class="rendered">{@html result.html}</div>
      {:else}
        <pre class="plain">{result.plain}</pre>
      {/if}
    {/if}
  </div>
</div>

<style>
  .preview { display: flex; flex-direction: column; gap: 8px; }
  textarea { width: 100%; }
  .out { border: 1px solid var(--card-border); border-radius: var(--radius); background: var(--card); padding: 8px 12px 10px; }
  .out-head { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .grow { flex: 1; }
  .ok { color: var(--ok); }
  .err { color: var(--danger); }
  .plain { white-space: pre-wrap; margin: 0; font-family: inherit; user-select: text; -webkit-user-select: text; }
  .rendered { user-select: text; -webkit-user-select: text; max-height: 240px; overflow: auto; }
  .rendered :global(table) { border-collapse: collapse; }
  .rendered :global(th), .rendered :global(td) { border: 1px solid var(--separator); padding: 2px 6px; }
  .rendered :global(pre) { background: var(--code-bg); padding: 6px; border-radius: 6px; }
  .rendered :global(h1), .rendered :global(h2), .rendered :global(h3) { margin: 6px 0; }
  .rendered :global(p) { margin: 4px 0; }
  pre.plain { max-height: 240px; overflow: auto; }
</style>
