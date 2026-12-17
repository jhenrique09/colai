// Fluent catalogs shared with Rust: the same locales/<lang>/*.ftl files are loaded here
// (bundled by Vite) and by fluent-templates on the Rust side.

import { FluentBundle, FluentResource, type FluentVariable } from "@fluent/bundle";

const files = import.meta.glob("../../../locales/*/*.ftl", { query: "?raw", import: "default", eager: true }) as Record<
  string,
  string
>;

export type Lang = "pt-BR" | "en";

function bundleFor(lang: Lang): FluentBundle {
  const bundle = new FluentBundle(lang, { useIsolating: false });
  for (const [path, source] of Object.entries(files)) {
    if (path.includes(`/locales/${lang}/`)) {
      const errors = bundle.addResource(new FluentResource(source));
      for (const e of errors) console.error(`fluent (${path}):`, e);
    }
  }
  return bundle;
}

const bundles: Record<Lang, FluentBundle> = { "pt-BR": bundleFor("pt-BR"), en: bundleFor("en") };

let current = $state<Lang>("en");

export function setLanguage(lang: Lang) {
  current = lang;
  document.documentElement.lang = lang;
}

export function language(): Lang {
  return current;
}

/** Translates `id` (falls back to English, then to the id itself). Reactive in Svelte 5. */
export function t(id: string, args?: Record<string, FluentVariable>): string {
  for (const lang of [current, "en"] as Lang[]) {
    const msg = bundles[lang].getMessage(id);
    if (msg?.value) return bundles[lang].formatPattern(msg.value, args);
  }
  return id;
}
