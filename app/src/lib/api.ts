// Contract between the Svelte UI and the Rust side (app/src-tauri/src/commands.rs).
// Every command runs on the main thread and is fast; none of them returns clipboard
// contents. Keep this file and commands.rs in sync.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// ----- config (mirrors colai-engine's Config, serialized with serde) -----

export type Language = "auto" | "pt-BR" | "en";
export type Sensitivity = "low" | "medium" | "high";
export type NotifyPolicy = "every" | "first-per-app" | "never";
export type FormatKind = "html" | "whatsapp" | "telegram" | "plain" | "passthrough";

export interface Shortcuts {
  /** Tauri accelerator syntax, e.g. "CmdOrCtrl+Alt+Shift+V". Empty string = disabled. */
  paste_raw: string;
  undo_last: string;
  toggle_pause: string;
}

export interface Match {
  /** Missing in the JSON when empty: always read with `?? []`. */
  mac_bundle?: string[];
  process?: string[];
  title_contains?: string;
  title_regex?: string;
}

export interface Rule {
  name: string;
  enabled: boolean;
  match: Match;
  /** Key into Config.profiles. */
  profile: string;
  always_convert: boolean;
}

export interface HtmlOptions {
  headings?: "native" | "bold";
  tables?: "html" | "monospace";
  nested_lists?: "native" | "flatten";
  code?: "pre" | "inline_styled";
}

export interface WhatsappOptions {
  uppercase_headings?: boolean;
  tables?: "monospace" | "key_value";
  literal_markers?: "lookalike" | "keep";
}

export interface TelegramOptions {
  uppercase_headings?: boolean;
  tables?: "monospace" | "key_value";
  literal_markers?: "lookalike" | "keep";
  /** Also put the HTML version on the clipboard (default true). */
  rich_text?: boolean;
}

export interface Profile {
  format: FormatKind;
  /** HtmlOptions for "html", WhatsappOptions for "whatsapp", TelegramOptions for
   *  "telegram", absent/empty otherwise.
   *  Missing keys take the defaults shown first in each union above. */
  options?: HtmlOptions | WhatsappOptions | TelegramOptions;
  restore_clipboard: boolean;
}

export interface Updates {
  /** Look for a new release at start and every 6 hours (default true). */
  check_automatically: boolean;
  /** Offer pre-releases (betas) too (default false). */
  prereleases: boolean;
}

export interface Config {
  schema: number;
  language: Language;
  sensitivity: Sensitivity;
  notify: NotifyPolicy;
  launch_at_login: boolean;
  shortcuts: Shortcuts;
  updates: Updates;
  rules: Rule[];
  profiles: Record<string, Profile>;
}

// ----- runtime state -----

export interface Status {
  pause: "active" | "paused" | "paused_until";
  /** Epoch ms, only for "paused_until". */
  paused_until_ms: number | null;
  /** Rule matching the app in front right now. */
  rule: string | null;
  /** ⌘V is being intercepted right now. */
  intercepting: boolean;
  accessibility: boolean;
}

/** The app's own updates, from its GitHub releases. */
export type UpdateState =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "up_to_date"; checked_at_ms: number }
  /** notes: the release notes, markdown as written on GitHub. */
  | { state: "available"; version: string; notes: string; url: string; prerelease: boolean }
  /** fraction: 0..1 while downloading, null while verifying and unpacking. */
  | { state: "installing"; version: string; fraction: number | null }
  /** message: already localised, for the user. */
  | { state: "failed"; message: string };

export interface AppState {
  status: Status;
  config: Config;
  config_path: string;
  /** Language actually in use ("auto" resolved from the system). */
  language: "pt-BR" | "en";
  onboarded: boolean;
  version: string;
  update: UpdateState;
  /** The app can replace itself: a release build installed in a writable folder
   *  (false under `pnpm tauri dev` and when run from the disk image). When false,
   *  installUpdate() opens the release page instead. */
  can_self_update: boolean;
}

export interface RunningApp {
  bundle_id: string | null;
  name: string;
  /** data:image/png;base64,… (32×32 pt) */
  icon: string | null;
}

export interface FocusedApp {
  bundle_id: string | null;
  name: string | null;
  /** Window title, for building a title rule. Shown to the user only, never stored by Colaí. */
  title: string | null;
}

export interface Preview {
  /** Text the target app would receive (WhatsApp syntax, plain text, or the HTML's plain alternative). */
  plain: string;
  /** HTML fragment for "html" profiles (already escaped/sanitised by the core). */
  html: string | null;
  score: number;
  /** Would the configured sensitivity convert this text? */
  is_markdown: boolean;
}

export type OutcomeKind = "converted" | "passed_through" | "pasted_raw" | "undone" | "nothing_to_undo";

/** Why the original was pasted (outcome "passed_through"). */
export type PassReason =
  | "paused" | "no_rule" | "secure_input" | "no_text" | "sensitive" | "already_converted"
  | "has_rich_text" | "not_markdown" | "passthrough_profile" | "watchdog" | "converter_panicked";

export interface Decision {
  id: number;
  at_ms: number;
  app: string | null;
  rule: string | null;
  outcome: OutcomeKind;
  /** Profile name for "converted", PassReason for "passed_through", null otherwise. */
  detail: string | null;
  score: number | null;
  input_chars: number;
  output_bytes: number;
  total_ms: number;
  reads: number;
  /** true restored, false skipped (user copied something else), null not applicable. */
  restored: boolean | null;
}

// ----- commands -----

export const api = {
  getState: () => invoke<AppState>("get_state"),
  /** Validates, writes config.toml and applies it. Rejects with a list of problems. */
  saveConfig: (config: Config) => invoke<void>("save_config", { config }),
  defaultConfig: () => invoke<Config>("default_config"),
  runningApps: () => invoke<RunningApp[]>("running_apps"),
  /** The app in front, or null when it is Colaí itself. */
  focusedApp: () => invoke<FocusedApp | null>("focused_app"),
  preview: (markdown: string, profile: Profile) => invoke<Preview>("preview", { markdown, profile }),
  timeline: () => invoke<Decision[]>("timeline"),
  /** null = until resumed. */
  pause: (minutes: number | null) => invoke<void>("pause", { minutes }),
  resume: () => invoke<void>("resume"),
  undoLast: () => invoke<void>("undo_last"),
  accessibility: () => invoke<boolean>("accessibility"),
  requestAccessibility: () => invoke<boolean>("request_accessibility"),
  openAccessibilitySettings: () => invoke<void>("open_accessibility_settings"),
  openConfigFolder: () => invoke<void>("open_config_folder"),
  /** ~/Library/Logs/Colai (content-free logs, one file per day, 7 kept). */
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  finishOnboarding: () => invoke<void>("finish_onboarding"),
  updateState: () => invoke<UpdateState>("update_state"),
  /** Checks now; progress and result arrive through events.update. */
  checkUpdate: () => invoke<void>("check_update"),
  /** Installs the available update and restarts Colaí (or opens the release page). */
  installUpdate: () => invoke<void>("install_update"),
  openReleasePage: () => invoke<void>("open_release_page"),
};

// ----- events -----

export const events = {
  status: (f: (s: Status) => void): Promise<UnlistenFn> => listen<Status>("colai://status", (e) => f(e.payload)),
  /** A new decision was added to the timeline. */
  decision: (f: (d: Decision) => void): Promise<UnlistenFn> => listen<Decision>("colai://decision", (e) => f(e.payload)),
  /** config.toml changed on disk (or was saved) and was applied. */
  config: (f: (c: Config) => void): Promise<UnlistenFn> => listen<Config>("colai://config", (e) => f(e.payload)),
  /** config.toml changed on disk but is invalid; the previous config is still in use. */
  configError: (f: (msg: string) => void): Promise<UnlistenFn> => listen<string>("colai://config-error", (e) => f(e.payload)),
  update: (f: (u: UpdateState) => void): Promise<UnlistenFn> => listen<UpdateState>("colai://update", (e) => f(e.payload)),
  /** The tray asked to show a given screen. */
  navigate: (f: (screen: string) => void): Promise<UnlistenFn> => listen<string>("colai://navigate", (e) => f(e.payload)),
};
