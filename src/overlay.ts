// The popup that appears right above the selected text when the hotkey is
// pressed. It shows the fixed text with the changed words marked and waits:
// Enter replaces, C copies, Esc closes, holding Tab shows the original.

import { api, on, type PopupState } from "./api";
import { diffWords } from "./diff";
import "./overlay.css";

const root = document.getElementById("popup")!;
let current: PopupState = { kind: "working" };
let peeking = false;
let closeTimer = 0;
let leaving = false;

/** How long the popup takes to fade. Matches the transition in overlay.css. */
const FADE_MS = 140;

/** Fade the popup out, then do what closes it. */
function leave(then: () => void) {
  if (leaving) return;
  leaving = true;
  clearTimeout(closeTimer);
  root.classList.remove("in");
  setTimeout(then, FADE_MS);
}

const esc = (s: string) => s.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]!);

const fixed = (s: PopupState) =>
  diffWords(s.original ?? "", s.corrected ?? "")
    .map((o) => (o.kind === "same" ? esc(o.text) : o.kind === "ins" ? `<ins>${esc(o.text)}</ins>` : ""))
    .join("");

function render(s: PopupState) {
  current = s;
  peeking = false;
  // A popup already on screen (the spinner turning into the fix) changes in
  // place; only a new one starts hidden and fades in.
  if (leaving) root.classList.remove("in");
  leaving = false;
  clearTimeout(closeTimer);
  root.dataset.kind = s.kind;
  if (s.kind === "working") {
    root.innerHTML = `<div class="line"><span class="spin"></span>Fixing…</div>`;
  } else if (s.kind === "empty") {
    root.innerHTML = `<div class="line">Select some text first.</div>`;
    closeTimer = window.setTimeout(() => leave(api.popupDismiss), 1500);
  } else if (s.kind === "clean") {
    root.innerHTML = `<div class="line good">✓ No mistakes</div>`;
    closeTimer = window.setTimeout(() => leave(api.popupDismiss), 1000);
  } else if (s.kind === "error") {
    root.innerHTML = `<div class="line bad">${esc(s.message ?? "Something went wrong.")}</div>`;
    closeTimer = window.setTimeout(() => leave(api.popupDismiss), 3000 + 50 * (s.message?.length ?? 0));
  } else {
    root.innerHTML = `
      <p class="text" id="text">${fixed(s)}</p>
      <div class="bar">
        <button id="accept" class="go">Replace${s.live ? "" : " <kbd>Enter</kbd>"}</button>
        <span class="grow"></span>
        ${s.live ? "" : `<span class="hints"><kbd>Tab</kbd> original <kbd>C</kbd> copy <kbd>Esc</kbd> close</span>`}
      </div>`;
    document.getElementById("accept")!.onclick = () => leave(api.popupAccept);
  }
  // Let the backend size the window to the content and show it. Measured
  // right away: the window is hidden until this call, and a hidden page
  // gets no animation frames. Once it is on screen, fade the content in.
  api.popupResize(Math.ceil(root.getBoundingClientRect().height)).then(() => setTimeout(() => !leaving && current === s && root.classList.add("in"), 20));
}

// While Tab is held the popup shows what was there before.
function peek(show: boolean) {
  if (current.kind !== "done" || show === peeking) return;
  peeking = show;
  const text = document.getElementById("text")!;
  text.classList.toggle("was", show);
  if (show) text.textContent = current.original ?? "";
  else text.innerHTML = fixed(current);
}

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") leave(api.popupDismiss);
  else if (current.kind !== "done") return;
  else if (e.key === "Tab") { e.preventDefault(); peek(true); }
  else if (e.key === "Enter") leave(api.popupAccept);
  else if (e.key.toLowerCase() === "c") leave(api.popupCopy);
});
window.addEventListener("keyup", (e) => e.key === "Tab" && peek(false));
window.addEventListener("blur", () => peek(false));

on<PopupState>("popup", render);
// The backend asks for the fade when the user clicks somewhere else.
on("popup-closing", () => leave(api.popupDismiss));

// Outside Tauri: show a sample so the popup can be designed in the browser.
if (!("__TAURI_INTERNALS__" in window)) {
  const kind = (new URLSearchParams(location.search).get("demo") ?? "done") as PopupState["kind"];
  document.body.classList.add("demo");
  render({
    kind,
    original: "i dont know weather he have recieved you're email yet, can you checked it for me",
    corrected: "I don't know whether he has received your email yet. Can you check it for me?",
  });
}
