import { useMemo } from "react";
import { diffWords } from "./diff";
import { pretty } from "./hotkey";

export function Keys({ hotkey }: { hotkey: string }) {
  return (
    <span className="keys">
      {pretty(hotkey).map((k, i) => (
        <kbd key={i}>{k}</kbd>
      ))}
    </span>
  );
}

/** The corrected text, marked up like a proofread manuscript. */
export function Markup({ original, corrected }: { original: string; corrected: string }) {
  const ops = useMemo(() => diffWords(original, corrected), [original, corrected]);
  return (
    <p className="marked">
      {ops.map((o, i) =>
        o.kind === "same" ? <span key={i}>{o.text}</span> : o.kind === "del" ? <del key={i}>{o.text}</del> : <ins key={i}>{o.text}</ins>,
      )}
    </p>
  );
}

export const formatSize = (bytes: number) =>
  bytes >= 1e9 ? (bytes / 1e9).toFixed(2) + " GB" : Math.round(bytes / 1e6) + " MB";

export function CopyButton({ text, label = "Copy" }: { text: string; label?: string }) {
  return (
    <button
      className="btn quiet"
      onClick={(e) => {
        navigator.clipboard.writeText(text);
        const el = e.currentTarget;
        el.textContent = "Copied";
        setTimeout(() => (el.textContent = label), 1200);
      }}
    >
      {label}
    </button>
  );
}
