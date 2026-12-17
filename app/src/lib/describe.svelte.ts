// Human-readable descriptions of rules, and a shared cache of app icons.

import type { Config, Rule } from "./api";
import { api } from "./backend";
import { t } from "./i18n.svelte";
import { isBrowser } from "./util";

/** bundle id → icon data URL, filled from the running apps. */
export const icons = $state<Record<string, string>>({});
let loading: Promise<void> | null = null;

/** Loads (once per call site burst) the icons of the running apps. */
export function loadIcons(): Promise<void> {
  loading ??= api
    .runningApps()
    .then((list) => {
      for (const a of list) if (a.bundle_id && a.icon) icons[a.bundle_id] = a.icon;
    })
    .catch(() => {})
    .finally(() => setTimeout(() => (loading = null), 5000));
  return loading;
}

export function ruleIcon(rule: Rule): string | null {
  for (const b of rule.match.mac_bundle ?? []) if (icons[b]) return icons[b];
  return null;
}

/** What the app receives, e.g. "Texto formatado: negrito, listas e tabelas". */
export function describeFormat(config: Config, profile: string): string {
  const p = config.profiles[profile];
  return p ? t(`format-desc-${p.format}`) : t("format-desc-missing", { profile });
}

/** Where the rule applies, when narrower than "the whole app" (browser tabs, window titles). */
export function describeScope(rule: Rule): string {
  const text = rule.match.title_contains ?? rule.match.title_regex;
  if (!text) return "";
  const bundles = rule.match.mac_bundle ?? [];
  return bundles.length > 0 && bundles.every(isBrowser) ? t("scope-browser-title", { text }) : t("scope-title", { text });
}

export function describeRule(config: Config, rule: Rule): string {
  const scope = describeScope(rule);
  const format = describeFormat(config, rule.profile);
  return scope ? `${scope} · ${format}` : format;
}
