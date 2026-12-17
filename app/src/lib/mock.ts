// In-memory stand-in for the Rust side, used when the UI runs in a normal browser
// (`pnpm dev` without Tauri). Mirrors the shapes in api.ts; behaviour is approximate.

import type {
  AppState, Config, Decision, FocusedApp, Preview, Profile, RunningApp, Status, TelegramOptions, UpdateState,
} from "./api";

type Listener<T> = (payload: T) => void;
const listeners = new Map<string, Set<Listener<unknown>>>();

function emit<T>(name: string, payload: T) {
  for (const l of listeners.get(name) ?? []) (l as Listener<T>)(payload);
}

function listen<T>(name: string, f: Listener<T>): Promise<() => void> {
  const set = listeners.get(name) ?? new Set();
  set.add(f as Listener<unknown>);
  listeners.set(name, set);
  return Promise.resolve(() => set.delete(f as Listener<unknown>));
}

const BROWSERS = [
  "com.google.Chrome", "com.apple.Safari", "com.microsoft.edgemac",
  "company.thebrowser.Browser", "com.brave.Browser", "org.mozilla.firefox",
];

/** Mirrors crates/colai-engine/src/default_config.toml (schema 2). */
export function defaultConfig(): Config {
  const rule = (name: string, profile: string, match: Config["rules"][number]["match"], enabled = true) => ({
    name, enabled, match, profile, always_convert: false,
  });
  return {
    schema: 2,
    language: "auto",
    sensitivity: "medium",
    notify: "every",
    launch_at_login: true,
    shortcuts: { paste_raw: "CmdOrCtrl+Alt+Shift+V", undo_last: "CmdOrCtrl+Alt+Z", toggle_pause: "CmdOrCtrl+Alt+P" },
    updates: { check_automatically: true, prereleases: false },
    rules: [
      rule("Teams", "teams", { mac_bundle: ["com.microsoft.teams2"] }),
      rule("WhatsApp", "whatsapp", { mac_bundle: ["net.whatsapp.WhatsApp"] }),
      rule("WhatsApp Web", "whatsapp", { mac_bundle: [...BROWSERS], title_contains: "WhatsApp" }),
      rule("Teams Web", "teams", { mac_bundle: [...BROWSERS], title_contains: "Microsoft Teams" }),
      rule("Telegram", "telegram", { mac_bundle: ["ru.keepcoder.Telegram", "com.tdesktop.Telegram"], process: ["Telegram"] }),
      rule("Telegram Web", "telegram", { mac_bundle: [...BROWSERS], title_contains: "Telegram" }),
      rule("Apple Mail", "email", { mac_bundle: ["com.apple.mail"] }),
      rule("Outlook", "outlook", { mac_bundle: ["com.microsoft.Outlook"] }),
      rule("Spark", "email", {
        mac_bundle: ["com.readdle.SparkDesktop", "com.readdle.SparkDesktop.appstore", "com.readdle.smartemail-Mac"],
        process: ["Spark", "Spark Desktop", "Spark Mail"],
      }),
      rule("eM Client", "email", { mac_bundle: ["com.emclient.mail.client"], process: ["eM Client"] }),
      rule("Thunderbird", "email", { mac_bundle: ["org.mozilla.thunderbird"] }),
      rule("Airmail", "email", { mac_bundle: ["it.bloop.airmail2"], process: ["Airmail", "Airmail 5"] }),
      rule("Mimestream", "email", { mac_bundle: ["com.mimestream.Mimestream"] }),
      rule("Canary Mail", "email", { mac_bundle: ["io.canarymail.mac"], process: ["Canary Mail"] }),
      rule("Gmail (web)", "email", { mac_bundle: [...BROWSERS], title_contains: "Gmail" }),
      rule("Outlook (web)", "outlook", { mac_bundle: [...BROWSERS], title_contains: "Outlook" }),
      rule("Slack", "slack", { mac_bundle: ["com.tinyspeck.slackmacgap"] }, false),
    ],
    profiles: {
      email: { format: "html", restore_clipboard: true },
      outlook: { format: "html", restore_clipboard: true },
      slack: { format: "html", options: { headings: "bold", tables: "monospace" }, restore_clipboard: true },
      teams: { format: "html", options: { headings: "bold" }, restore_clipboard: true },
      telegram: { format: "telegram", restore_clipboard: true },
      whatsapp: { format: "whatsapp", restore_clipboard: true },
    },
  };
}

function icon(color: string, letter: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect rx="14" width="64" height="64" fill="${color}"/><text x="32" y="43" font-size="30" font-family="-apple-system,sans-serif" fill="white" text-anchor="middle">${letter}</text></svg>`;
  return `data:image/svg+xml;base64,${btoa(svg)}`;
}

const APPS: RunningApp[] = [
  { bundle_id: "com.microsoft.teams2", name: "Microsoft Teams", icon: icon("#5b5fc7", "T") },
  { bundle_id: "net.whatsapp.WhatsApp", name: "WhatsApp", icon: icon("#25d366", "W") },
  { bundle_id: "com.google.Chrome", name: "Google Chrome", icon: icon("#db4437", "C") },
  { bundle_id: "com.tinyspeck.slackmacgap", name: "Slack", icon: icon("#4a154b", "S") },
  { bundle_id: "ru.keepcoder.Telegram", name: "Telegram", icon: icon("#2aabee", "T") },
  { bundle_id: "com.apple.mail", name: "Mail", icon: icon("#1e90ff", "M") },
  { bundle_id: "com.apple.Notes", name: "Notas", icon: icon("#f7c600", "N") },
  { bundle_id: "dev.zed.Zed", name: "Zed", icon: icon("#084ccf", "Z") },
];

let config: Config = defaultConfig();
let onboarded = new URLSearchParams(location.search).has("onboarded");
let accessibility = false;
let status: Status = { pause: "active", paused_until_ms: null, rule: null, intercepting: false, accessibility };
let nextId = 1;
const timeline: Decision[] = [];

function decision(partial: Partial<Decision>): Decision {
  return {
    id: nextId++, at_ms: Date.now(), app: "com.microsoft.teams2", rule: "Teams", outcome: "converted",
    detail: "teams", score: 8, input_chars: 120, output_bytes: 410, total_ms: 1.7, reads: 2, restored: true,
    ...partial,
  };
}

timeline.push(
  decision({ at_ms: Date.now() - 120_000 }),
  decision({ at_ms: Date.now() - 90_000, outcome: "passed_through", detail: "not_markdown", score: 0.5, output_bytes: 0, reads: 0, restored: null }),
  decision({ at_ms: Date.now() - 30_000, app: "net.whatsapp.WhatsApp", rule: "WhatsApp", detail: "whatsapp", reads: 1 }),
);

function setStatus(patch: Partial<Status>) {
  status = { ...status, ...patch, accessibility };
  emit("colai://status", status);
}

function clone<T>(v: T): T {
  return JSON.parse(JSON.stringify(v));
}

function validate(c: Config): string[] {
  const problems: string[] = [];
  for (const r of c.rules) {
    if (!c.profiles[r.profile]) problems.push(`rule "${r.name}": profile "${r.profile}" does not exist`);
    if (!(r.match.mac_bundle?.length) && !(r.match.process?.length)) problems.push(`rule "${r.name}": match needs mac_bundle or process`);
    if (r.match.title_regex) {
      try { new RegExp(r.match.title_regex); } catch (e) { problems.push(`rule "${r.name}": invalid title_regex: ${e}`); }
    }
  }
  return problems;
}

function escapeHtml(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

function inline(s: string, wa: boolean): string {
  if (wa) return s.replace(/\*\*(.+?)\*\*/g, "*$1*").replace(/(^|\s)\*(.+?)\*/g, "$1_$2_");
  return escapeHtml(s)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\*(.+?)\*/g, "<em>$1</em>")
    .replace(/`(.+?)`/g, "<code>$1</code>");
}

function telegramText(md: string): string {
  return md
    .split("\n")
    .map((l) => {
      const h = l.match(/^#{1,6} (.*)/);
      if (h) return `**${h[1].replace(/\*\*/g, "")}**`;
      const li = l.match(/^(\s*)[-*+] (?:\[( |x)\] )?(.*)/);
      const line = li ? `${li[1]}${li[2] === "x" ? "☑" : li[2] === " " ? "☐" : "•"} ${li[3]}` : l;
      return line.replace(/(^|[^*])\*([^*\s][^*]*)\*(?!\*)/g, "$1__$2__").replace(/(^|\s)_([^_]+)_/g, "$1__$2__");
    })
    .join("\n");
}

function crudePreview(md: string, profile: Profile): Preview {
  if (profile.format === "telegram") {
    const rich = (profile.options as TelegramOptions | undefined)?.rich_text ?? true;
    const html = rich ? crudePreview(md, { format: "html", restore_clipboard: true }).html : null;
    const score = crudePreview(md, { format: "plain", restore_clipboard: true }).score;
    return { plain: telegramText(md), html, score, is_markdown: score >= 3 };
  }
  const lines = md.split("\n");
  const wa = profile.format === "whatsapp";
  const score = (md.match(/^#{1,6} |\*\*|^[-*] |^\d+\. |```|\|/gm) ?? []).length * 1.5;
  const plain = lines
    .map((l) => {
      const h = l.match(/^#{1,6} (.*)/);
      if (h) return wa ? `*${h[1]}*` : h[1];
      return wa ? inline(l, true) : l.replace(/\*\*|`/g, "");
    })
    .join("\n");
  let html: string | null = null;
  if (profile.format === "html") {
    const out: string[] = [];
    let inList = false;
    for (const l of lines) {
      const li = l.match(/^[-*] (.*)/);
      if (li) { if (!inList) out.push("<ul>"); inList = true; out.push(`<li>${inline(li[1], false)}</li>`); continue; }
      if (inList) { out.push("</ul>"); inList = false; }
      const h = l.match(/^(#{1,6}) (.*)/);
      const bold = (profile.options as { headings?: string } | undefined)?.headings === "bold";
      if (h) out.push(bold ? `<p><strong>${inline(h[2], false)}</strong></p>` : `<h${h[1].length}>${inline(h[2], false)}</h${h[1].length}>`);
      else if (l.trim()) out.push(`<p>${inline(l, false)}</p>`);
    }
    if (inList) out.push("</ul>");
    html = out.join("");
  }
  return { plain, html, score, is_markdown: score >= 3 };
}

/** Dev helper: `window.__colaiMockPaste()` simulates a conversion in the browser. */
(window as unknown as Record<string, unknown>).__colaiMockPaste = () => {
  const d = decision({});
  timeline.push(d);
  emit("colai://decision", d);
};

// ----- updates -----
const canSelfUpdate = !new URLSearchParams(location.search).has("noself");
let update: UpdateState = { state: "idle" };
let mockRelease: Extract<UpdateState, { state: "available" }> | null = null;
function setUpdate(u: UpdateState) {
  update = u;
  emit("colai://update", u);
}

/** Dev helper: `window.__colaiMockUpdate(prerelease?)` makes 0.2.0 available. */
(window as unknown as Record<string, unknown>).__colaiMockUpdate = (prerelease = false) => {
  mockRelease = {
    state: "available",
    version: prerelease ? "0.2.0-beta.1" : "0.2.0",
    prerelease,
    url: "https://github.com/example/colai/releases/tag/v0.2.0",
    notes: "## Novidades\n\n- Suporte ao Telegram\n- Mais apps de e-mail\n- Atualizações automáticas\n\n## Correções\n\n- Listas com tarefas no Teams\n- Tabelas largas no WhatsApp\n- Restauração da área de transferência mais rápida\n- Textos em inglês revisados\n- Ícones nítidos em telas Retina",
  };
  setUpdate(mockRelease);
};
const updateParam = new URLSearchParams(location.search).get("update");
if (updateParam !== null) (window as unknown as { __colaiMockUpdate: (b: boolean) => void }).__colaiMockUpdate(updateParam === "beta");

const delay = (ms = 60) => new Promise((r) => setTimeout(r, ms));

export const mockApi = {
  getState: async (): Promise<AppState> => {
    await delay();
    const lang = config.language === "auto" ? (navigator.language.startsWith("pt") ? "pt-BR" : "en") : config.language;
    return {
      status: { ...status, accessibility }, config: clone(config), config_path: "~/Library/Application Support/Colai/config.toml",
      language: lang, onboarded, version: "0.1.0", update: clone(update), can_self_update: canSelfUpdate,
    };
  },
  saveConfig: async (c: Config): Promise<void> => {
    await delay();
    const problems = validate(c);
    if (problems.length) throw problems;
    config = clone(c);
    emit("colai://config", clone(config));
  },
  defaultConfig: async (): Promise<Config> => defaultConfig(),
  runningApps: async (): Promise<RunningApp[]> => { await delay(200); return clone(APPS); },
  focusedApp: async (): Promise<FocusedApp | null> => ({ bundle_id: "com.google.Chrome", name: "Google Chrome", title: "(3) WhatsApp - Google Chrome" }),
  preview: async (markdown: string, profile: Profile): Promise<Preview> => crudePreview(markdown, profile),
  timeline: async (): Promise<Decision[]> => clone(timeline),
  pause: async (minutes: number | null) => {
    setStatus(minutes == null ? { pause: "paused", paused_until_ms: null, intercepting: false } : { pause: "paused_until", paused_until_ms: Date.now() + minutes * 60_000, intercepting: false });
  },
  resume: async () => setStatus({ pause: "active", paused_until_ms: null }),
  undoLast: async () => {
    const d = decision({ outcome: "undone", detail: null, score: null, input_chars: 0, output_bytes: 0, reads: 0, restored: null });
    timeline.push(d);
    emit("colai://decision", d);
  },
  accessibility: async () => accessibility,
  requestAccessibility: async () => {
    setTimeout(() => { accessibility = true; setStatus({}); }, 1500);
    return accessibility;
  },
  openAccessibilitySettings: async () => {},
  openConfigFolder: async () => {},
  openLogsFolder: async () => {},
  updateState: async (): Promise<UpdateState> => clone(update),
  checkUpdate: async () => {
    setUpdate({ state: "checking" });
    await delay(1200);
    setUpdate(mockRelease ?? { state: "up_to_date", checked_at_ms: Date.now() });
  },
  installUpdate: async () => {
    if (!mockRelease) return;
    if (!canSelfUpdate) return;
    const version = mockRelease.version;
    for (let f = 0; f <= 1; f += 0.1) {
      setUpdate({ state: "installing", version, fraction: Math.min(1, f) });
      await delay(250);
    }
    setUpdate({ state: "installing", version, fraction: null });
    await delay(1500);
    setUpdate({ state: "failed", message: "Simulação: no app de verdade o Colaí reiniciaria agora." });
  },
  openReleasePage: async () => {},
  finishOnboarding: async () => { onboarded = true; },
};

export const mockEvents = {
  status: (f: (s: Status) => void) => listen("colai://status", f),
  decision: (f: (d: Decision) => void) => listen("colai://decision", f),
  config: (f: (c: Config) => void) => listen("colai://config", f),
  configError: (f: (msg: string) => void) => listen("colai://config-error", f),
  update: (f: (u: UpdateState) => void) => listen("colai://update", f),
  navigate: (f: (screen: string) => void) => listen("colai://navigate", f),
};
