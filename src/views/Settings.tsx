import { useEffect, useState } from "react";
import type { Mode, Settings } from "../api";
import { fromEvent } from "../hotkey";
import { Keys } from "../ui";

const modes: [Mode, string, string][] = [
  ["fix", "Fix only", "Spelling, grammar and punctuation. Your wording stays."],
  ["improve", "Improve", "Fixes mistakes and makes sentences read more naturally."],
];

export default function SettingsView({ settings, update }: { settings: Settings; update: (p: Partial<Settings>) => void }) {
  const [capturing, setCapturing] = useState(false);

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
  }, [capturing]);

  return (
    <section>
      <h1>Settings</h1>

      <div className="setting">
        <div>
          <strong>Shortcut</strong>
          <small>Shows the fix above the selected text.</small>
        </div>
        <button className={capturing ? "capture on" : "capture"} onClick={() => setCapturing(!capturing)}>
          {capturing ? "Press new keys… (Esc to cancel)" : <Keys hotkey={settings.hotkey} />}
        </button>
      </div>

      <div className="setting top">
        <div>
          <strong>Mode</strong>
        </div>
        <div className="choices" role="radiogroup">
          {modes.map(([id, name, desc]) => (
            <label key={id} className={settings.mode === id ? "choice on" : "choice"}>
              <input type="radio" name="mode" checked={settings.mode === id} onChange={() => update({ mode: id })} />
              <span>
                <strong>{name}</strong>
                <small>{desc}</small>
              </span>
            </label>
          ))}
        </div>
      </div>

      <div className="setting">
        <div>
          <strong>Replace without asking</strong>
          <small>Skip the popup and write the fix straight over the selection.</small>
        </div>
        <label className="switch">
          <input type="checkbox" checked={settings.autoReplace} onChange={(e) => update({ autoReplace: e.target.checked })} />
          <i />
        </label>
      </div>
    </section>
  );
}
