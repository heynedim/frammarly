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

/** A rating out of three, as bars: "Speed" with two of three lit. */
export function Meter({ name, value }: { name: string; value: number }) {
  return (
    <span className="meter" role="img" aria-label={`${name}: ${value} of 3`}>
      {name}
      {[1, 2, 3].map((n) => (
        <i key={n} className={n <= value ? "on" : ""} />
      ))}
    </span>
  );
}

/** The corrected text only, with the changed words marked. */
export function Clean({ original, corrected }: { original: string; corrected: string }) {
  const ops = useMemo(() => diffWords(original, corrected), [original, corrected]);
  return (
    <p className="clean" title={corrected}>
      {ops.map((o, i) => (o.kind === "same" ? <span key={i}>{o.text}</span> : o.kind === "ins" ? <ins key={i}>{o.text}</ins> : null))}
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
