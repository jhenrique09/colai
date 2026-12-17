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

export const GROUPS = ["chat", "email", "browser", "other"] as const;
export type Group = (typeof GROUPS)[number];

const CHAT = /teams|slack|whatsapp|telegram|discord|signal|messages|messenger|chat|zoom|webex|mattermost|rocket/i;
const MAIL = /mail|outlook|spark|thunderbird|mimestream|e-?mail|em client/i;

/** Display-only grouping of a rule, derived from what it matches and how it converts. */
export function ruleGroup(config: Config, rule: Rule): Group {
  if (rule.match.title_contains || rule.match.title_regex) return "browser";
  const format = config.profiles[rule.profile]?.format;
  if (format === "whatsapp" || format === "telegram") return "chat";
  const hay = `${rule.name} ${rule.profile} ${(rule.match.mac_bundle ?? []).join(" ")}`;
  if (rule.profile === "email" || rule.profile === "outlook" || MAIL.test(hay)) return "email";
  if (CHAT.test(hay)) return "chat";
  return "other";
}

export interface Section {
  group: Group;
  /** Indexes into config.rules, in config order. */
  indexes: number[];
}

export function sections(config: Config): Section[] {
  const out = GROUPS.map((group) => ({ group, indexes: [] as number[] }));
  config.rules.forEach((r, i) => out[GROUPS.indexOf(ruleGroup(config, r))].indexes.push(i));
  return out.filter((s) => s.indexes.length > 0);
}
