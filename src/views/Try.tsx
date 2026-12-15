import { useState } from "react";
import { api, type Correction, type Settings } from "../api";
import { countChanges, diffWords } from "../diff";
import { CopyButton, Markup } from "../ui";

const sample = "i dont know weather he have recieved you're email yet";

export default function Try({ settings, ready, goModels }: { settings: Settings; ready: boolean; goModels: () => void }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Correction | null>(null);
  const [error, setError] = useState("");

  const run = async () => {
    if (!text.trim() || busy) return;
    setBusy(true);
    setError("");
    try {
      setResult(await api.correctText(text));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const changes = result ? countChanges(diffWords(result.original, result.corrected)) : 0;

  return (
    <section className="try">
      <h1>Try it</h1>
      {!ready && (
        <p className="notice">
          Fixing needs a model.{" "}
          <button className="link" onClick={goModels}>
            Download a model
          </button>
        </p>
      )}
      <textarea
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => (e.ctrlKey || e.metaKey) && e.key === "Enter" && run()}
        placeholder="Type or paste text in any language."
        spellCheck={false}
        autoFocus
      />
      <div className="row">
        <button className="btn primary" onClick={run} disabled={busy || !text.trim() || !ready}>
          {busy ? "Fixing…" : settings.mode === "fix" ? "Fix" : "Improve"}
        </button>
        {!text && (
          <button className="btn quiet" onClick={() => setText(sample)}>
            Use a sample
          </button>
        )}
        <span className="grow" />
        {result && !busy && (
          <span className="meta">
            {changes === 0 ? "No mistakes found" : changes === 1 ? "1 fix" : `${changes} fixes`}, {(result.ms / 1000).toFixed(1)} s
          </span>
        )}
      </div>

      {error && <p className="notice bad">{error}</p>}

      {result && (
        <div className="sheet">
          <Markup original={result.original} corrected={result.corrected} />
          <div className="row">
            <CopyButton text={result.corrected} label="Copy fixed text" />
            <span className="grow" />
            <span className="legend">
              <del>removed</del> <ins>added</ins>
            </span>
          </div>
        </div>
      )}
    </section>
  );
}
