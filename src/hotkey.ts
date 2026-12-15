// Hotkeys are stored the way Tauri's global-shortcut plugin parses them,
// e.g. "Ctrl+Shift+KeyG". These helpers capture and display them.

const isMac = navigator.platform.toLowerCase().includes("mac");

export function fromEvent(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  if (!e.ctrlKey && !e.altKey && !e.metaKey) return null; // needs a real modifier
  return [...mods, e.code].join("+");
}

export function pretty(hotkey: string): string[] {
  return hotkey.split("+").map((p) => {
    if (p === "Super") return isMac ? "⌘" : "Win";
    if (p === "Ctrl" && isMac) return "⌃";
    if (p === "Alt" && isMac) return "⌥";
    if (p.startsWith("Key")) return p.slice(3);
    if (p.startsWith("Digit")) return p.slice(5);
    return p;
  });
}
