// One place for everything the UI asks of the backend.
// Inside Tauri it calls Rust commands; in a plain browser (npm run dev)
// it falls back to an in-memory mock so the UI can be built on its own.

export type Mode = "fix" | "improve";

export interface Settings {
  hotkey: string;
  modelId: string;
  mode: Mode;
  autoReplace: boolean;
  /** Minutes without a fix before the model is unloaded from memory; 0 keeps it loaded. */
  unloadMinutes: number;
  /** Ask GitHub now and then whether there is a newer version. */
  checkUpdates: boolean;
}

export interface Language {
  code: string; // "tr"
  name: string; // "Turkish"
  native: string; // "Türkçe"
}

export interface ModelInfo {
  id: string;
  name: string;
  note: string;
  /** How many languages the model was trained on, as its makers state it ("100+ languages"). */
  languageCount: string;
  /** The ones most users look for, by name. The search matches all three fields. */
  languages: Language[];
  size: number;
  /** 1 to 3, a rough guide next to the other models; 0 when not known (a model added by hand). */
  speed: number;
  accuracy: number;
  recommended: boolean;
  downloaded: boolean;
  custom: boolean;
}

export interface Progress {
  id: string;
  downloaded: number;
  total: number | null;
}

export interface Correction {
  original: string;
  corrected: string;
  ms: number;
}

export interface PopupState {
  kind: "working" | "done" | "clean" | "empty" | "error";
  original?: string;
  corrected?: string;
  message?: string;
}

export interface HistoryItem extends Correction {
  id: number;
  at: number;
}

type Unlisten = () => void;

// Flip to true once every Rust command exists; until then the desktop app
// runs settings, models and history on the mock. The parts that are already
// real (the popup, the tray menu, the hotkey) always go to Rust on desktop.
const BACKEND_READY = false;
const desktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const inTauri = BACKEND_READY && desktop;
// Commands and events that already have a Rust side.
const READY = new Set(["list_models", "download_model", "cancel_download", "delete_model", "download-progress", "download-done"]);
const real = (name: string) => inTauri || (desktop && (name.startsWith("popup") || READY.has(name)));

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (real(cmd)) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return mock(cmd, args ?? {}) as Promise<T>;
}

export async function on<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
  if (real(event)) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => handler(e.payload));
  }
  const h = (e: Event) => handler((e as CustomEvent).detail as T);
  window.addEventListener("mock:" + event, h);
  return () => window.removeEventListener("mock:" + event, h);
}

export const api = {
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  listModels: () => call<ModelInfo[]>("list_models"),
  downloadModel: (id: string) => call<void>("download_model", { id }),
  cancelDownload: (id: string) => call<void>("cancel_download", { id }),
  deleteModel: (id: string) => call<void>("delete_model", { id }),
  correctText: (text: string) => call<Correction>("correct_text", { text }),
  getHistory: () => call<HistoryItem[]>("get_history"),
  clearHistory: () => call<void>("clear_history"),
  popupAccept: () => call<void>("popup_accept"),
  popupCopy: () => call<void>("popup_copy"),
  popupDismiss: () => call<void>("popup_dismiss"),
  popupResize: (height: number) => call<void>("popup_resize", { height }),
};

// ---------------------------------------------------------------- tray
// The tray menu is real even while the rest of the backend is mocked, so
// these talk to Tauri directly whenever the UI runs inside the desktop app.

export interface TrayState {
  fixed: string | null;
  raw: string | null;
  models: { id: string; name: string }[];
  modelId: string;
}

export const tray = {
  sync: async (state: TrayState) => {
    if (!desktop) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_tray_state", { state });
  },
  /** Register the global hotkey. Rejects if another app already holds it. */
  /** What the engine needs to know: which model, how to fix, when to unload. */
  setEngine: async (config: { modelId: string; mode: Mode; unloadMinutes: number }) => {
    if (!desktop) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_engine_config", { config });
  },
  /** Whether the app starts with the computer. The system keeps this, not the settings. */
  getAutostart: async (): Promise<boolean> => {
    if (!desktop) return localStorage.getItem("frammarly.mock.autostart") === "1";
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<boolean>("get_autostart");
  },
  setAutostart: async (on: boolean) => {
    if (!desktop) return localStorage.setItem("frammarly.mock.autostart", on ? "1" : "0");
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_autostart", { on });
  },
  /** Let go of the hotkey while a new one is being chosen. */
  pauseHotkey: async () => {
    if (!desktop) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("pause_hotkey");
  },
  setHotkey: async (hotkey: string) => {
    if (!desktop) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_hotkey", { hotkey });
  },
  on: async <T,>(event: "tray-model" | "tray-settings" | "panel-open", handler: (payload: T) => void): Promise<Unlisten> => {
    if (!desktop) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => handler(e.payload));
  },
};

// ---------------------------------------------------------------- updates
// Outside the desktop app, ?update=0.2.0 in the address stands in for a new
// version so the notice can be designed in the browser.

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export const updates = {
  /** The version of this copy of the app. */
  current: async (): Promise<string> => {
    if (!desktop) return "0.0.0";
    const { getVersion } = await import("@tauri-apps/api/app");
    return getVersion();
  },
  /** The version that can be installed, or null when this one is the latest. */
  check: async (): Promise<string | null> => {
    if (!desktop) return new URLSearchParams(location.search).get("update");
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string | null>("check_update");
  },
  /** Download and install it. The app restarts when it is done. */
  install: async (onProgress: (p: UpdateProgress) => void) => {
    if (!desktop) {
      for (let d = 0; d <= 20; d++) {
        onProgress({ downloaded: d, total: 20 });
        await sleep(120);
      }
      throw new Error("This is the browser preview; there is nothing to install.");
    }
    const [{ invoke }, { listen }] = await Promise.all([import("@tauri-apps/api/core"), import("@tauri-apps/api/event")]);
    const un = await listen<UpdateProgress>("update-progress", (e) => onProgress(e.payload));
    try {
      await invoke("install_update");
    } finally {
      un();
    }
  },
};

// ---------------------------------------------------------------- mock

const emit = (event: string, detail: unknown) =>
  window.dispatchEvent(new CustomEvent("mock:" + event, { detail }));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// Settings are kept in the browser store until the backend saves them, so a
// changed shortcut is still there after a restart.
const SETTINGS_KEY = "frammarly.settings";
const savedSettings = (): Partial<Settings> => {
  try {
    const saved = JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}");
    // Settings saved by an earlier version: the old default shortcut moves
    // to the new one, and a setting that no longer exists is dropped.
    if (saved.v !== 2 && saved.hotkey === "Ctrl+KeyG") delete saved.hotkey;
    delete saved.liveCheck;
    delete saved.v;
    return saved;
  } catch {
    return {};
  }
};

const LANGS: Language[] = [
  { code: "en", name: "English", native: "English" },
  { code: "tr", name: "Turkish", native: "Türkçe" },
  { code: "de", name: "German", native: "Deutsch" },
  { code: "es", name: "Spanish", native: "Español" },
  { code: "fr", name: "French", native: "Français" },
];

const m = {
  settings: {
    hotkey: "Ctrl+KeyH",
    modelId: "qwen3.5-0.8b-q4",
    mode: "fix",
    autoReplace: false,
    unloadMinutes: 10,
    checkUpdates: true,
    ...savedSettings(),
  } as Settings,
  models: [
    { id: "qwen3.5-0.8b-q4", name: "Qwen3.5 0.8B", note: "Smallest and fastest.", languageCount: "100+ languages", languages: LANGS, size: 532517120, speed: 3, accuracy: 1, recommended: true, downloaded: true, custom: false },
    { id: "gemma-3-1b-q4", name: "Gemma 3 1B", note: "A little larger.", languageCount: "140+ languages", languages: LANGS, size: 806058240, speed: 3, accuracy: 1, recommended: false, downloaded: false, custom: false },
    { id: "qwen3.5-0.8b-q8", name: "Qwen3.5 0.8B (Q8)", note: "Same model, less compressed.", languageCount: "100+ languages", languages: LANGS, size: 811843840, speed: 3, accuracy: 1, recommended: false, downloaded: false, custom: false },
  ] as ModelInfo[],
  history: [
    { id: 2, at: Date.now() - 4 * 60_000, ms: 640, original: "i dont know weather he have recieved you're email yet", corrected: "I don't know whether he has received your email yet." },
    { id: 1, at: Date.now() - 31 * 60_000, ms: 810, original: "kannst du mir sagen wann der zug ankommt ich habe das ticket vergesen", corrected: "Kannst du mir sagen, wann der Zug ankommt? Ich habe das Ticket vergessen." },
  ] as HistoryItem[],
  cancel: new Set<string>(),
  listed: false,
};

const fixes: [RegExp, string][] = [
  [/\bgelicekmisin\b/g, "gelecek misin"], [/\bgelicem\b/g, "geleceğim"], [/\bherkez\b/g, "herkes"],
  [/\byanlız\b/g, "yalnız"], [/\bbirşey\b/g, "bir şey"], [/\bherşey\b/g, "her şey"],
  [/\bdont\b/g, "don't"], [/\brecieved\b/g, "received"], [/\bweather he\b/g, "whether he"],
  [/\bhe have\b/g, "he has"], [/\byou're email\b/g, "your email"], [/\bi\b/g, "I"],
  [/\bvergesen\b/g, "vergessen"], [/\bnasılsın bugün\b/g, "nasılsın? Bugün"],
];

function fakeCorrect(text: string): string {
  let out = text;
  for (const [re, to] of fixes) out = out.replace(re, to);
  out = out.replace(/(^|[.!?]\s+)(\p{Ll})/gu, (_, a, b) => a + b.toLocaleUpperCase("tr"));
  if (/[\p{L}\p{N}]$/u.test(out)) out += /mi|mı|mu|mü|misin|musun/.test(out.split(" ").pop() ?? "") ? "?" : ".";
  return out;
}

// Fixes made with the real hotkey land in the mocked history.
if (desktop && !inTauri) {
  import("@tauri-apps/api/event").then(({ listen }) =>
    listen<{ original: string; corrected: string }>("fix-made", (e) => {
      m.history.unshift({ ...e.payload, ms: 0, id: Date.now(), at: Date.now() });
      emit("history-updated", null);
    }),
  );
}

async function mock(cmd: string, a: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "get_settings": return { ...m.settings };
    case "save_settings":
      m.settings = { ...a.settings };
      localStorage.setItem(SETTINGS_KEY, JSON.stringify({ ...m.settings, v: 2 }));
      return;
    case "list_models":
      // The real list is read from disk and a catalog; the first read takes a moment.
      if (!m.listed) { m.listed = true; await sleep(600); }
      return m.models.map((x) => ({ ...x }));
    case "download_model": {
      const model = m.models.find((x) => x.id === a.id)!;
      m.cancel.delete(model.id);
      (async () => {
        for (let d = 0; d <= model.size; d += model.size / 60) {
          if (m.cancel.has(model.id)) { emit("download-done", { id: model.id, error: "cancelled" }); return; }
          emit("download-progress", { id: model.id, downloaded: Math.min(d, model.size), total: model.size });
          await sleep(90);
        }
        model.downloaded = true;
        emit("download-done", { id: model.id, error: null });
      })();
      return;
    }
    case "cancel_download": m.cancel.add(a.id); return;
    case "delete_model": m.models.find((x) => x.id === a.id)!.downloaded = false; return;
    case "correct_text": {
      const t0 = performance.now();
      await sleep(550);
      const item = { original: a.text, corrected: fakeCorrect(a.text), ms: Math.round(performance.now() - t0) };
      m.history.unshift({ ...item, id: Date.now(), at: Date.now() });
      emit("history-updated", null);
      return item;
    }
    case "get_history": return m.history.map((x) => ({ ...x }));
    case "clear_history": m.history = []; return;
    case "popup_accept": case "popup_copy": case "popup_dismiss": case "popup_resize": return;
  }
  throw new Error("unknown command " + cmd);
}
