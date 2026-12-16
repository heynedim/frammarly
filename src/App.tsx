// The whole settings window: one page. Shortcut on top, model under it,
// two options, then the last few fixes.

import { useEffect, useState } from "react";
import { api, on, tray, type HistoryItem, type Language, type Mode, type ModelInfo, type Progress, type Settings, updates } from "./api";
import { fromEvent } from "./hotkey";
import { Clean, CopyButton, Keys, Meter, formatSize } from "./ui";

const modes: [Mode, string, string][] = [
  ["fix", "Fix only", "Spelling, grammar and punctuation. Your wording stays."],
  ["improve", "Improve", "Also makes sentences read more naturally."],
];

type Tab = "recent" | "model" | "general";
const tabs: [Tab, string][] = [
  ["recent", "Recent"],
  ["model", "Model"],
  ["general", "General"],
];

/** Set once the welcome has been read; it is shown only until then. */
const WELCOMED_KEY = "frammarly.welcomed";
const ON_MAC = navigator.userAgent.includes("Mac");

/** Choices for unloading the model: minutes of no use, and the label. */
const UNLOAD: [number, string][] = [[5, "5 min"], [10, "10 min"], [30, "30 min"], [0, "Never"]];

/** The languages to name under a model: the one being searched for first, then the usual few. */
const langLine = (langs: Language[], q: string) => {
  const hit = q ? langs.filter((l) => l.code === q || l.name.toLowerCase().startsWith(q) || l.native.toLocaleLowerCase().startsWith(q)) : [];
  const rest = langs.filter((l) => !hit.includes(l));
  const shown = [...hit, ...rest].slice(0, 5);
  return shown.map((l) => l.native).join(", ") + (langs.length > shown.length ? "…" : "");
};

const ago = (at: number) => {
  const min = Math.round((Date.now() - at) / 60000);
  if (min < 1) return "just now";
  if (min < 60) return `${min} min ago`;
  return `${Math.round(min / 60)} h ago`;
};

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  // null until the first list arrives; the Model tab shows a spinner meanwhile.
  const [loaded, setModels] = useState<ModelInfo[] | null>(null);
  const models = loaded ?? [];
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [capturing, setCapturing] = useState(false);
  const [query, setQuery] = useState("");
  const [hotkeyError, setHotkeyError] = useState("");
  const [tab, setTab] = useState<Tab>("recent");
  // null until the system has said whether the app starts with the computer.
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [autostartError, setAutostartError] = useState("");
  // A newer version, once GitHub has been asked and has one.
  const [newer, setNewer] = useState<string | null>(null);
  // null when nothing is being installed, otherwise how far the download is (0 to 1).
  const [installing, setInstalling] = useState<number | null>(null);
  const [updateError, setUpdateError] = useState("");
  const [version, setVersion] = useState("");
  // What the "Check now" button last found.
  const [checked, setChecked] = useState<"" | "checking" | "latest" | "offline" | "nothing">("");
  const [welcomed, setWelcomed] = useState(() => localStorage.getItem(WELCOMED_KEY) !== null);

  const reloadModels = () => api.listModels().then(setModels);
  const reloadHistory = () => api.getHistory().then(setHistory);

  useEffect(() => {
    api.getSettings().then(setSettings);
    reloadModels();
    reloadHistory();
    const subs = [
      on("models-changed", reloadModels),
      on("history-updated", reloadHistory),
      on<Progress>("download-progress", (p) => setProgress((s) => ({ ...s, [p.id]: p }))),
      on<{ id: string; error: string | null }>("download-done", ({ id, error }) => {
        setProgress((s) => {
          const { [id]: _, ...rest } = s;
          return rest;
        });
        if (error && error !== "cancelled") setErrors((s) => ({ ...s, [id]: error }));
        reloadModels();
      }),
    ];
    return () => subs.forEach((u) => u.then((f) => f()));
  }, []);

  const update = (patch: Partial<Settings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    setSettings(next);
    api.saveSettings(next);
  };

  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") return setCapturing(false);
      const hk = fromEvent(e);
      if (hk) {
        update({ hotkey: hk });
        setCapturing(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing, settings]);

  // The first model to finish downloading becomes the one in use.
  useEffect(() => {
    if (!settings || !loaded) return;
    const usable = loaded.filter((x) => x.downloaded);
    if (usable.length > 0 && !usable.some((x) => x.id === settings.modelId)) update({ modelId: usable[0].id });
  }, [settings, loaded]);

  // Keep the tray menu showing the last fix and the downloaded models.
  useEffect(() => {
    if (!settings) return;
    tray.sync({
      fixed: history[0]?.corrected ?? null,
      raw: history[0]?.original ?? null,
      models: models.filter((x) => x.downloaded).map(({ id, name }) => ({ id, name })),
      modelId: settings.modelId,
    });
  }, [settings, models, history]);

  // The global hotkey follows the setting.
  const hotkey = settings?.hotkey;
  // It is let go while a new one is being chosen, so pressing the current
  // one in the field is read as a choice instead of firing it.
  useEffect(() => {
    if (!hotkey) return;
    if (capturing) {
      tray.pauseHotkey();
      return;
    }
    setHotkeyError("");
    tray.setHotkey(hotkey).catch(() => setHotkeyError("Another app is using this shortcut. Pick a different one."));
  }, [hotkey, capturing]);

  const { modelId, mode, unloadMinutes } = settings ?? {};
  useEffect(() => {
    if (modelId !== undefined && mode && unloadMinutes !== undefined) tray.setEngine({ modelId, mode, unloadMinutes });
  }, [modelId, mode, unloadMinutes]);

  useEffect(() => {
    tray.getAutostart().then(setAutostart, () => setAutostart(false));
  }, []);
  // The switch moves at once and goes back if the system refuses.
  const toggleAutostart = (on: boolean) => {
    setAutostartError("");
    setAutostart(on);
    tray.setAutostart(on).catch(() => {
      setAutostart(!on);
      setAutostartError("The system did not allow this.");
    });
  };

  // Ask for a newer version when the app starts and every six hours after.
  const checkUpdates = settings?.checkUpdates;
  useEffect(() => {
    if (!checkUpdates) return setNewer(null);
    const ask = () => updates.check().then(setNewer, () => {});
    ask();
    const timer = setInterval(ask, 6 * 60 * 60 * 1000);
    return () => clearInterval(timer);
  }, [checkUpdates]);

  useEffect(() => {
    updates.current().then(setVersion, () => {});
  }, []);

  const checkNow = () => {
    setChecked("checking");
    updates.check().then(
      (v) => {
        setNewer(v);
        setChecked(v ? "" : "latest");
      },
      // The answer is a file each release carries. Without a connection it
      // cannot be asked for; with one, a failure means the release has none.
      () => setChecked(navigator.onLine ? "nothing" : "offline"),
    );
  };

  const install = () => {
    setUpdateError("");
    setInstalling(0);
    updates
      .install((p) => setInstalling(p.total ? p.downloaded / p.total : 0))
      .catch((e) => setUpdateError(String(e instanceof Error ? e.message : e)))
      .finally(() => setInstalling(null));
  };

  // The opening animation plays every time the panel is shown.
  useEffect(() => {
    const root = document.getElementById("root")!;
    const play = () => {
      root.classList.remove("opening");
      void root.offsetWidth; // let go of the finished run so it can start again
      root.classList.add("opening");
    };
    play();
    const un = tray.on("panel-open", play);
    return () => void un.then((f) => f());
  }, []);

  // Picks made in the tray menu.
  useEffect(() => {
    const subs = [tray.on<string>("tray-model", (id) => update({ modelId: id })), tray.on("tray-settings", () => setTab("general"))];
    return () => subs.forEach((u) => u.then((f) => f()));
  }, [settings]);

  if (!settings) return null;

  const active = models.find((x) => x.id === settings.modelId && x.downloaded);
  // The one model shown up front: the one in use, otherwise the recommended one.
  const main = active ?? models.find((x) => x.recommended) ?? models[0];
  const q = query.trim().toLowerCase();
  // Matches the model's name and note, and a language by its English name,
  // its own name or its code: "turkish", "türkçe" and "tr" all find Turkish.
  const matches = (x: ModelInfo) =>
    (x.name + " " + x.note).toLowerCase().includes(q) ||
    x.languages.some((l) => l.code === q || l.name.toLowerCase().startsWith(q) || l.native.toLocaleLowerCase().startsWith(q));
  const found = q ? models.filter(matches) : models;
  // Downloaded: the one in use first. Available: the recommended one first.
  const downloaded = found.filter((x) => x.downloaded).sort((a, b) => Number(b === active) - Number(a === active));
  const available = found.filter((x) => !x.downloaded).sort((a, b) => Number(b.recommended) - Number(a.recommended));

  const start = (id: string) => {
    setErrors((s) => ({ ...s, [id]: "" }));
    setProgress((s) => ({ ...s, [id]: { id, downloaded: 0, total: null } }));
    api.downloadModel(id);
  };

  const modelRow = (mdl: ModelInfo) => {
    const p = progress[mdl.id];
    const inUse = mdl.downloaded && settings.modelId === mdl.id;
    const pct = p && p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
    return (
      <div className="row" key={mdl.id}>
        <div className="label">
          <strong>{mdl.name}</strong>
          {errors[mdl.id] ? (
            <small className="bad">Download failed: {errors[mdl.id]}</small>
          ) : (
            <>
              <small>
                {formatSize(mdl.size)} · {mdl.custom ? "Added by hand" : mdl.note}
              </small>
              {mdl.speed > 0 && (
                <small className="meters">
                  <Meter name="Speed" value={mdl.speed} />
                  <Meter name="Accuracy" value={mdl.accuracy} />
                </small>
              )}
              {mdl.languages.length > 0 && (
                <small className="langs" title={mdl.languageCount}>
                  <b>{mdl.languageCount}</b> {langLine(mdl.languages, q)}
                </small>
              )}
            </>
          )}
        </div>
        <div className="act">
          {p ? (
            <>
              <div className="bar" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
                <i style={{ width: pct + "%" }} />
              </div>
              <span className="pct">{pct}%</span>
              <button className="btn quiet" onClick={() => api.cancelDownload(mdl.id)}>
                Stop
              </button>
            </>
          ) : !mdl.downloaded ? (
            <button className={mdl === main ? "btn primary" : "btn"} onClick={() => start(mdl.id)}>
              Download
            </button>
          ) : inUse ? (
            <>
              <button className="btn quiet" onClick={() => api.deleteModel(mdl.id).finally(reloadModels)}>
                Delete
              </button>
              <span className="using">In use</span>
            </>
          ) : (
            <>
              <button className="btn quiet" onClick={() => api.deleteModel(mdl.id).finally(reloadModels)}>
                Delete
              </button>
              <button className="btn" onClick={() => update({ modelId: mdl.id })}>
                Use
              </button>
            </>
          )}
        </div>
      </div>
    );
  };

  // The first time the app is opened: how it works, before anything else.
  if (!welcomed) {
    const hasModel = models.some((x) => x.downloaded);
    const start = () => {
      localStorage.setItem(WELCOMED_KEY, "1");
      setWelcomed(true);
      setTab(hasModel ? "recent" : "model");
    };
    return (
      <main className="app hello">
        <div className="hero">
          {/* The mark from the logo, drawn here so it takes the theme's colours. */}
          <svg className="mark" viewBox="0 0 512 512" aria-hidden="true">
            <path className="f" d="M375 85H200L140 425M175 242h153" />
            <path className="tick" d="M268 372l52 50 114-114" />
          </svg>
          <h1>Frammarly</h1>
          <p>Fixes your writing in any app. Nothing leaves this computer.</p>
        </div>
        <ol className="steps">
          <li>
            <span className="n">1</span>
            <div>
              <strong>Download a model</strong>
              <small>Once. It runs here, without the internet.</small>
            </div>
          </li>
          <li>
            <span className="n">2</span>
            <div>
              <strong>Select text and press</strong>
              <small>{ON_MAC ? "macOS asks for Accessibility access once." : "In any app. The fix shows up by your pointer."}</small>
            </div>
            <Keys hotkey={settings.hotkey} />
          </li>
          <li>
            <span className="n">3</span>
            <div>
              <strong>Replace it</strong>
              <small>Or Esc to leave your text as it was.</small>
            </div>
            <span className="keys">
              <kbd>Enter</kbd>
            </span>
          </li>
        </ol>
        <div className="hello-foot">
          <button className="btn primary" onClick={start}>
            {hasModel ? "Get started" : "Choose a model"}
          </button>
          <small>Frammarly lives in the {ON_MAC ? "menu bar" : "tray"}. Click its icon to come back here.</small>
        </div>
      </main>
    );
  }

  return (
    <main className="app">
      <header className="top">
        <h1>Frammarly</h1>
        <nav className="seg tabs" role="tablist">
          {tabs.map(([id, name]) => (
            <button key={id} role="tab" aria-selected={tab === id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}>
              {name}
            </button>
          ))}
        </nav>
      </header>

      {newer && (
        <div className="update" role="status">
          <div className="label">
            <strong>{installing === null ? `Version ${newer} is out` : `Installing ${newer}… ${Math.round(installing * 100)}%`}</strong>
            {updateError ? <small className="bad">{updateError}</small> : <small>{installing === null ? "Frammarly restarts to finish." : "Frammarly restarts when it is done."}</small>}
          </div>
          <button className="btn primary" onClick={install} disabled={installing !== null}>
            {updateError ? "Try again" : "Update"}
          </button>
        </div>
      )}

      {tab === "recent" &&
        (history.length === 0 ? (
          <p className="empty">
            No fixes yet. Select text in any app and press <Keys hotkey={settings.hotkey} />.
          </p>
        ) : (
          <>
            <section className="card">
              {history.map((it) => (
                <div className="entry" key={it.id}>
                  <div className="line">
                    <span className="tag">Fixed</span>
                    <Clean original={it.original} corrected={it.corrected} />
                    <CopyButton text={it.corrected} />
                  </div>
                  <div className="line was">
                    <span className="tag">Previous</span>
                    <p className="clean" title={it.original}>
                      {it.original}
                    </p>
                    <CopyButton text={it.original} />
                  </div>
                  <span className="when">{ago(it.at)}</span>
                </div>
              ))}
            </section>
            <div className="foot">
              <span className="note">Cleared when the app closes.</span>
              <button className="btn quiet" onClick={() => api.clearHistory().then(reloadHistory)}>
                Clear
              </button>
            </div>
          </>
        ))}

      {tab === "model" && (
        <>
          <input className="search" type="search" placeholder="Search by name or language" value={query} onChange={(e) => setQuery(e.target.value)} spellCheck={false} />
          {!loaded ? (
            <p className="loading" role="status">
              <span className="spinner" />
              Loading models…
            </p>
          ) : found.length === 0 ? (
            <p className="empty">No model matches "{query.trim()}".</p>
          ) : (
            <>
              <h2>Downloaded</h2>
              {downloaded.length > 0 ? <section className="card">{downloaded.map(modelRow)}</section> : <p className="note">{q ? "None match." : "None yet. Download one below."}</p>}
              {available.length > 0 && (
                <>
                  <h2>Available</h2>
                  <section className="card">{available.map(modelRow)}</section>
                </>
              )}
              <p className="note">Runs on this computer. Your text is not sent anywhere.</p>
            </>
          )}
        </>
      )}

      {tab === "general" && (
        <>
          <section className="card">
            <div className="row">
              <div className="label">
                <strong>Shortcut</strong>
                {hotkeyError ? <small className="bad">{hotkeyError}</small> : <small>Select text in any app, then press it.</small>}
              </div>
              <button className={capturing ? "capture on" : "capture"} onClick={() => setCapturing(!capturing)}>
                {capturing ? (
                  "Press new keys… Esc cancels"
                ) : (
                  <>
                    <Keys hotkey={settings.hotkey} />
                    <span className="edit">Change</span>
                  </>
                )}
              </button>
            </div>
            <label className="row">
              <div className="label">
                <strong>Start at login</strong>
                {autostartError ? <small className="bad">{autostartError}</small> : <small>{ON_MAC ? "Waits in the menu bar after you log in." : "Waits in the tray after you sign in."}</small>}
              </div>
              <span className="switch">
                <input type="checkbox" checked={autostart ?? false} disabled={autostart === null} onChange={(e) => toggleAutostart(e.target.checked)} />
                <i />
              </span>
            </label>
            <div className="row">
              <div className="label">
                <strong>Mode</strong>
                <small>{modes.find(([id]) => id === settings.mode)![2]}</small>
              </div>
              <div className="seg" role="radiogroup" aria-label="Mode">
                {modes.map(([id, name]) => (
                  <button key={id} role="radio" aria-checked={settings.mode === id} className={settings.mode === id ? "on" : ""} onClick={() => update({ mode: id })}>
                    {name}
                  </button>
                ))}
              </div>
            </div>
            <div className="row">
              <div className="label">
                <strong>Unload model</strong>
                <small>{settings.unloadMinutes ? "Frees memory when idle." : "Stays in memory."}</small>
              </div>
              <div className="seg" role="radiogroup" aria-label="Unload model">
                {UNLOAD.map(([minutes, name]) => (
                  <button key={minutes} role="radio" aria-checked={settings.unloadMinutes === minutes} className={settings.unloadMinutes === minutes ? "on" : ""} onClick={() => update({ unloadMinutes: minutes })}>
                    {name}
                  </button>
                ))}
              </div>
            </div>
            <label className="row">
              <div className="label">
                <strong>Replace without asking</strong>
                <small>Skip the popup and write the fix over the selection.</small>
              </div>
              <span className="switch">
                <input type="checkbox" checked={settings.autoReplace} onChange={(e) => update({ autoReplace: e.target.checked })} />
                <i />
              </span>
            </label>
            <label className="row">
              <div className="label">
                <strong>Check for updates</strong>
                <small>Asks GitHub for the latest version. Nothing else is sent.</small>
              </div>
              <span className="switch">
                <input type="checkbox" checked={settings.checkUpdates} onChange={(e) => update({ checkUpdates: e.target.checked })} />
                <i />
              </span>
            </label>
          </section>
          <div className="foot">
            <span className={checked === "offline" || checked === "nothing" ? "note bad" : "note"}>
              Version {version}
              {newer ? ` · ${newer} is out` : checked === "checking" ? " · Checking…" : checked === "latest" ? " · Up to date" : checked === "offline" ? " · No internet connection" : checked === "nothing" ? " · No update file published yet" : ""}
            </span>
            <button className="btn quiet" disabled={checked === "checking"} onClick={checkNow}>
              Check now
            </button>
          </div>
        </>
      )}
    </main>
  );
}