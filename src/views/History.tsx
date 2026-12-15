import { useEffect, useState } from "react";
import { api, on, type HistoryItem } from "../api";
import { CopyButton, Markup } from "../ui";

const ago = (at: number) => {
  const min = Math.round((Date.now() - at) / 60000);
  if (min < 1) return "just now";
  if (min < 60) return `${min} min ago`;
  return `${Math.round(min / 60)} h ago`;
};

export default function History() {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const load = () => api.getHistory().then(setItems);
  useEffect(() => {
    load();
    const un = on("history-updated", load);
    return () => void un.then((f) => f());
  }, []);

  return (
    <section>
      <div className="row head">
        <h1>History</h1>
        <span className="grow" />
        {items.length > 0 && (
          <button className="btn quiet" onClick={() => api.clearHistory().then(load)}>
            Clear history
          </button>
        )}
      </div>
      <p className="lede">Recent fixes. Cleared when the app closes.</p>

      {items.length === 0 ? (
        <p className="empty">No fixes yet. Select some text and press the shortcut; it will show up here.</p>
      ) : (
        <ul className="history">
          {items.map((it) => (
            <li key={it.id}>
              <Markup original={it.original} corrected={it.corrected} />
              <div className="row">
                <span className="meta">{ago(it.at)}</span>
                <span className="grow" />
                <CopyButton text={it.original} label="Copy original" />
                <CopyButton text={it.corrected} label="Copy fixed" />
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
