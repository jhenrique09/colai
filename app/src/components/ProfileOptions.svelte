<script lang="ts">
  // Format-specific options of one profile. Missing keys mean the default (first choice).
  import type { HtmlOptions, Profile, TelegramOptions, WhatsappOptions } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import Toggle from "./Toggle.svelte";

  let { profile, onchange }: { profile: Profile; onchange: () => void } = $props();

  type Choice = { key: string; values: string[] };
  const HTML: Choice[] = [
    { key: "headings", values: ["native", "bold"] },
    { key: "tables", values: ["html", "monospace"] },
    { key: "nested_lists", values: ["native", "flatten"] },
    { key: "code", values: ["pre", "inline_styled"] },
  ];
  const WHATSAPP: Choice[] = [
    { key: "tables", values: ["monospace", "key_value"] },
    { key: "literal_markers", values: ["lookalike", "keep"] },
  ];

  // Telegram shares WhatsApp's options (plus rich_text).
  const chat = $derived(profile.format === "whatsapp" || profile.format === "telegram");
  const choices = $derived(profile.format === "html" ? HTML : chat ? WHATSAPP : []);

  function get(key: string, fallback: string): string {
    return ((profile.options as Record<string, unknown> | undefined)?.[key] as string | undefined) ?? fallback;
  }

  function set(key: string, value: unknown) {
    profile.options = { ...(profile.options ?? {}), [key]: value } as HtmlOptions | WhatsappOptions | TelegramOptions;
    onchange();
  }

  const uppercase = $derived(!!(profile.options as WhatsappOptions | undefined)?.uppercase_headings);
  const richText = $derived((profile.options as TelegramOptions | undefined)?.rich_text ?? true);
</script>

{#if profile.format === "telegram"}
  <p class="row muted small">{t("format-telegram-hint")}</p>
{/if}
{#if chat}
  <div class="row">
    <span class="label">{t("opt-uppercase_headings")}<span class="hint">{t("opt-uppercase_headings-hint")}</span></span>
    <Toggle checked={uppercase} label={t("opt-uppercase_headings")} onchange={(v) => set("uppercase_headings", v)} />
  </div>
{/if}
{#each choices as c (c.key)}
  <label class="row">
    <span class="label">{t(`opt-${c.key}`)}<span class="hint">{t(`opt-${c.key}-hint`)}</span></span>
    <select value={get(c.key, c.values[0])} onchange={(e) => set(c.key, e.currentTarget.value)}>
      {#each c.values as v (v)}<option value={v}>{t(`opt-${c.key}-${v}`)}</option>{/each}
    </select>
  </label>
{/each}
{#if profile.format === "telegram"}
  <div class="row">
    <span class="label">{t("opt-rich_text")}<span class="hint">{t("opt-rich_text-hint")}</span></span>
    <Toggle checked={richText} label={t("opt-rich_text")} onchange={(v) => set("rich_text", v)} />
  </div>
{/if}
{#if profile.format === "plain"}
  <p class="row muted small">{t("format-plain-hint")}</p>
{:else if profile.format === "passthrough"}
  <p class="row muted small">{t("format-passthrough-hint")}</p>
{/if}
