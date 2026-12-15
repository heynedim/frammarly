// One place for everything the UI asks of the backend.
// Inside Tauri it calls Rust commands; in a plain browser (npm run dev)
// it falls back to an in-memory mock so the UI can be built on its own.

export type Mode = "fix" | "improve";

export interface Settings {
  hotkey: string;
  modelId: string;
  mode: Mode;
  autoReplace: boolean;
}

export interface ModelInfo {
  id: string;
  name: string;
  note: string;
  size: number;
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

// Flip to true once the Rust commands exist; until then the desktop app
// also runs on the mock.
const BACKEND_READY = false;
const inTauri = BACKEND_READY && typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return mock(cmd, args ?? {}) as Promise<T>;
}

export async function on<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
  if (inTauri) {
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

// ---------------------------------------------------------------- mock

const emit = (event: string, detail: unknown) =>
  window.dispatchEvent(new CustomEvent("mock:" + event, { detail }));
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const m = {
  settings: {
    hotkey: "Ctrl+Shift+KeyG",
    modelId: "qwen3.5-0.8b-q4",
    mode: "fix",
    autoReplace: false,
  } as Settings,
  models: [
    { id: "qwen3.5-0.8b-q4", name: "Qwen3.5 0.8B", note: "Smallest and fastest. 100+ languages.", size: 532517120, recommended: true, downloaded: true, custom: false },
    { id: "gemma-3-1b-q4", name: "Gemma 3 1B", note: "A little larger. 140+ languages.", size: 806058240, recommended: false, downloaded: false, custom: false },
    { id: "qwen3.5-0.8b-q8", name: "Qwen3.5 0.8B (Q8)", note: "Same model, less compressed.", size: 811843840, recommended: false, downloaded: false, custom: false },
  ] as ModelInfo[],
  history: [
    { id: 2, at: Date.now() - 4 * 60_000, ms: 640, original: "i dont know weather he have recieved you're email yet", corrected: "I don't know whether he has received your email yet." },
    { id: 1, at: Date.now() - 31 * 60_000, ms: 810, original: "kannst du mir sagen wann der zug ankommt ich habe das ticket vergesen", corrected: "Kannst du mir sagen, wann der Zug ankommt? Ich habe das Ticket vergessen." },
  ] as HistoryItem[],
  cancel: new Set<string>(),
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

async function mock(cmd: string, a: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "get_settings": return { ...m.settings };
    case "save_settings": m.settings = { ...a.settings }; return;
    case "list_models": return m.models.map((x) => ({ ...x }));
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
