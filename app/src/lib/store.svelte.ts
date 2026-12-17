// Global UI state. Screens mutate `app.config` in place and call `scheduleSave()`;
// saving is debounced and a rejected save keeps the user's edits on screen.

import type { AppState, Config, Decision, Status, UpdateState } from "./api";
import { api, events } from "./backend";
import { setLanguage } from "./i18n.svelte";

export const SCREENS = ["apps", "profiles", "general", "permissions", "diagnostics", "onboarding"] as const;
export type Screen = (typeof SCREENS)[number];

export function isScreen(s: string): s is Screen {
  return (SCREENS as readonly string[]).includes(s);
}

interface Store {
  ready: boolean;
  state: AppState | null;
  config: Config | null;
  status: Status | null;
  timeline: Decision[];
  /** Problems from the last rejected save (user's edits are kept). */
  saveErrors: string[];
  /** config.toml on disk is invalid (external edit); previous config still in use. */
  diskError: string | null;
  saving: boolean;
  /** Short-lived "saved" indicator. */
  savedAt: number | null;
  screen: Screen;
  update: UpdateState;
}

export const app = $state<Store>({
  ready: false,
  state: null,
  config: null,
  status: null,
  timeline: [],
  saveErrors: [],
  diskError: null,
  saving: false,
  savedAt: null,
  screen: "apps",
  update: { state: "idle" },
});

const SAVE_DELAY_MS = 400;
let saveTimer: ReturnType<typeof setTimeout> | null = null;
let inFlight = false;

/** True while an edit is waiting to be saved; external config updates are ignored then. */
function pending(): boolean {
  return saveTimer !== null || inFlight || app.saveErrors.length > 0;
}

export function scheduleSave() {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    void saveNow();
  }, SAVE_DELAY_MS);
}

export async function saveNow() {
  if (!app.config) return;
  const snapshot = $state.snapshot(app.config) as Config;
  const previousLanguage = app.state?.config.language;
  inFlight = true;
  app.saving = true;
  try {
    await api.saveConfig(snapshot);
    app.saveErrors = [];
    app.savedAt = Date.now();
    if (app.state) app.state.config = snapshot;
    if (snapshot.language !== previousLanguage) await refreshState(false);
  } catch (e) {
    app.saveErrors = toProblems(e);
  } finally {
    inFlight = false;
    app.saving = false;
  }
}

/** Replace the whole config (e.g. "restore defaults") and save right away. */
export async function replaceConfig(config: Config) {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  app.config = config;
  await saveNow();
}

/** Drop unsaved edits and reload what is in use. */
export async function discardEdits() {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  app.saveErrors = [];
  await refreshState(true);
}

function toProblems(e: unknown): string[] {
  if (Array.isArray(e)) return e.map(String);
  if (typeof e === "string") return [e];
  if (e instanceof Error) return [e.message];
  return [JSON.stringify(e)];
}

async function refreshState(replaceConfig: boolean) {
  const s = await api.getState();
  app.state = s;
  app.status = s.status;
  app.update = s.update;
  setLanguage(s.language);
  if (replaceConfig || !app.config) app.config = structuredClone(s.config);
}

function upsertDecision(d: Decision) {
  const i = app.timeline.findIndex((x) => x.id === d.id);
  if (i >= 0) app.timeline[i] = d;
  else {
    app.timeline.push(d);
    if (app.timeline.length > 200) app.timeline.splice(0, app.timeline.length - 200);
  }
}

export function navigate(screen: string) {
  if (isScreen(screen)) app.screen = screen;
}

export async function init() {
  await refreshState(true);
  const fromHash = location.hash.replace(/^#\/?/, "");
  app.screen = isScreen(fromHash) ? fromHash : app.state!.onboarded ? "apps" : "onboarding";
  app.timeline = await api.timeline();

  await Promise.all([
    events.status((s) => (app.status = s)),
    events.decision(upsertDecision),
    events.config((c) => {
      app.diskError = null;
      if (app.state) app.state.config = c;
      if (!pending()) app.config = structuredClone(c);
      // Language may have changed from the file.
      void api.getState().then((s) => {
        if (app.state) app.state.language = s.language;
        setLanguage(s.language);
      });
    }),
    events.configError((msg) => (app.diskError = msg)),
    events.update((u) => (app.update = u)),
    events.navigate(navigate),
  ]);
  window.addEventListener("hashchange", () => navigate(location.hash.replace(/^#\/?/, "")));
  app.ready = true;
}

/** Profiles referenced by at least one rule. */
export function profilesInUse(c: Config): Set<string> {
  return new Set(c.rules.map((r) => r.profile));
}
