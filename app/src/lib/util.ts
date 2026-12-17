// Small pure helpers shared by screens.

// ----- shortcuts (Tauri accelerator syntax; the Rust side accepts one letter/digit key) -----

export interface ParsedAccelerator {
  cmd: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  key: string;
}

export function parseAccelerator(s: string): ParsedAccelerator | null {
  if (!s.trim()) return null;
  const parts = s.split("+").map((p) => p.trim());
  const key = parts.pop() ?? "";
  const acc: ParsedAccelerator = { cmd: false, ctrl: false, alt: false, shift: false, key: key.toUpperCase() };
  for (const m of parts) {
    switch (m.toLowerCase()) {
      case "cmd": case "command": case "super": case "meta": case "cmdorctrl": case "commandorcontrol":
        acc.cmd = true; break;
      case "ctrl": case "control": acc.ctrl = true; break;
      case "alt": case "option": case "opt": acc.alt = true; break;
      case "shift": acc.shift = true; break;
      default: return null;
    }
  }
  if (!/^[A-Z0-9]$/.test(acc.key)) return null;
  return acc;
}

/** "CmdOrCtrl+Alt+Shift+V" → "⌥⇧⌘V" (macOS order ⌃⌥⇧⌘). */
export function displayAccelerator(s: string): string {
  const a = parseAccelerator(s);
  if (!a) return s;
  return `${a.ctrl ? "⌃" : ""}${a.alt ? "⌥" : ""}${a.shift ? "⇧" : ""}${a.cmd ? "⌘" : ""}${a.key}`;
}

export type RecordResult =
  | { kind: "ok"; accelerator: string }
  | { kind: "cancel" }
  | { kind: "pending"; display: string }
  | { kind: "needs_modifier" }
  | { kind: "unsupported_key" };

/** Interprets a keydown while recording a shortcut. Uses `e.code` because ⌥ changes `e.key` on macOS. */
export function recordKey(e: KeyboardEvent): RecordResult {
  if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) return { kind: "cancel" };
  const mods = `${e.ctrlKey ? "⌃" : ""}${e.altKey ? "⌥" : ""}${e.shiftKey ? "⇧" : ""}${e.metaKey ? "⌘" : ""}`;
  if (["Meta", "Control", "Alt", "Shift", "CapsLock", "Fn"].includes(e.key)) return { kind: "pending", display: mods };
  const m = e.code.match(/^(?:Key([A-Z])|Digit([0-9]))$/);
  if (!m) return { kind: "unsupported_key" };
  if (!(e.metaKey || e.ctrlKey || e.altKey)) return { kind: "needs_modifier" };
  const parts: string[] = [];
  if (e.metaKey) parts.push("CmdOrCtrl");
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(m[1] ?? m[2]);
  return { kind: "ok", accelerator: parts.join("+") };
}

// ----- rules -----

export interface PickedApp {
  bundle_id: string;
  name: string;
  /** Suggested title_contains (browsers only). */
  title_contains?: string;
}

/** Best preset for a newly added app. */
export function guessProfile(app: PickedApp, profiles: string[]): string {
  const hay = `${app.bundle_id} ${app.name} ${app.title_contains ?? ""}`.toLowerCase();
  for (const p of profiles) if (hay.includes(p.toLowerCase())) return p;
  return profiles.includes("teams") ? "teams" : (profiles[0] ?? "");
}

export const BROWSER_BUNDLES = [
  "com.google.Chrome", "com.apple.Safari", "com.microsoft.edgemac", "company.thebrowser.Browser",
  "com.brave.Browser", "org.mozilla.firefox", "com.operasoftware.Opera", "com.vivaldi.Vivaldi",
];

export function isBrowser(bundle: string | null | undefined): boolean {
  return !!bundle && BROWSER_BUNDLES.includes(bundle);
}

const BROWSER_SUFFIX = /\s[-—–]\s(Google Chrome|Safari|Microsoft Edge|Arc|Brave|Mozilla Firefox|Firefox|Opera|Vivaldi)$/i;

/**
 * Suggests a `title_contains` value from a browser window title, e.g.
 * "(3) WhatsApp - Google Chrome" → "WhatsApp", "Chat | Microsoft Teams" → "Microsoft Teams".
 */
export function suggestTitle(title: string | null | undefined): string {
  if (!title) return "";
  let t = title.replace(/[‎‏‪-‮⁦-⁩]/g, "").trim();
  t = t.replace(/^\(\d+\+?\)\s*/, "");
  t = t.replace(BROWSER_SUFFIX, "");
  const segments = t.split(/\s(?:\||-|—|–|·)\s/).map((s) => s.trim()).filter(Boolean);
  return segments.at(-1) ?? t;
}

/** A rule name not used yet: "WhatsApp", "WhatsApp 2", … */
export function uniqueName(base: string, taken: Iterable<string>): string {
  const set = new Set(taken);
  if (!set.has(base)) return base;
  for (let i = 2; ; i++) if (!set.has(`${base} ${i}`)) return `${base} ${i}`;
}

export function moveItem<T>(list: T[], from: number, to: number) {
  if (to < 0 || to >= list.length) return;
  const [item] = list.splice(from, 1);
  list.splice(to, 0, item);
}
