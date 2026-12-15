import { useEffect, useState } from "react";
import { api, on, type ModelInfo, type Settings } from "./api";
import { Keys } from "./ui";
import Try from "./views/Try";
import Models from "./views/Models";
import History from "./views/History";
import SettingsView from "./views/Settings";

type Tab = "try" | "models" | "history" | "settings";
const tabs: [Tab, string][] = [
  ["try", "Try it"],
  ["models", "Models"],
  ["history", "History"],
  ["settings", "Settings"],
];

export default function App() {
  const [tab, setTab] = useState<Tab>("try");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [models, setModels] = useState<ModelInfo[]>([]);

  const reloadModels = () => api.listModels().then(setModels);
  useEffect(() => {
    api.getSettings().then(setSettings);
    reloadModels();
    const un = on("models-changed", reloadModels);
    return () => void un.then((f) => f());
  }, []);

  if (!settings) return null;

  const update = (patch: Partial<Settings>) => {
    const next = { ...settings, ...patch };
    setSettings(next);
    api.saveSettings(next);
  };

  const active = models.find((x) => x.id === settings.modelId && x.downloaded);
  const ready = !!active;
  const modelLabel = active?.name ?? "No model";

  return (
    <div className="shell">
      <nav className="rail">
        <div className="brand">
          Frammarly
        </div>
        <ul>
          {tabs.map(([id, label]) => (
            <li key={id}>
              <button className={tab === id ? "tab on" : "tab"} onClick={() => setTab(id)}>
                {label}
              </button>
            </li>
          ))}
        </ul>
        <button className="status" onClick={() => setTab("models")} title="Change model">
          <span className={ready ? "lamp ok" : "lamp"} />
          <span>
            <strong>{modelLabel}</strong>
            <small>{ready ? "Ready" : "Download a model"}</small>
          </span>
        </button>
      </nav>

      <main className="page">
        {tab === "try" && <Try settings={settings} ready={ready} goModels={() => setTab("models")} />}
        {tab === "models" && <Models settings={settings} models={models} update={update} reload={reloadModels} />}
        {tab === "history" && <History />}
        {tab === "settings" && <SettingsView settings={settings} update={update} />}
      </main>

      {tab !== "settings" && (
        <footer className="hint">
          Select text in any app and press <Keys hotkey={settings.hotkey} />. The fix appears right above it.
        </footer>
      )}
    </div>
  );
}
