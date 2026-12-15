// The popup that appears right above the selected text when the hotkey is
// pressed. It shows the fix and waits: Enter replaces, C copies, Esc closes.

import { api, on, type PopupState } from "./api";
import { diffWords } from "./diff";
import "./overlay.css";

const root = document.getElementById("popup")!;
let current: PopupState = { kind: "working" };

const esc = (s: string) => s.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]!);

function render(s: PopupState) {
  current = s;
  root.dataset.kind = s.kind;
  if (s.kind === "working") {
    root.innerHTML = `<div class="line"><span class="spin"></span>Fixing…</div>`;
  } else if (s.kind === "empty") {
    root.innerHTML = `<div class="line">Select some text first.</div>`;
  } else if (s.kind === "clean") {
    root.innerHTML = `<div class="line good">No mistakes found.</div>`;
  } else if (s.kind === "error") {
    root.innerHTML = `<div class="line bad">${esc(s.message ?? "Something went wrong.")}</div>`;
  } else {
    const marks = diffWords(s.original ?? "", s.corrected ?? "")
      .map((o) => (o.kind === "same" ? esc(o.text) : `<${o.kind}>${esc(o.text)}</${o.kind}>`))
      .join("");
    root.innerHTML = `
      <p class="text">${marks}</p>
      <div class="bar">
        <button id="accept" class="go">Replace <kbd>Enter</kbd></button>
        <button id="copy">Copy <kbd>C</kbd></button>
        <span class="grow"></span>
        <button id="dismiss">Close <kbd>Esc</kbd></button>
      </div>`;
    document.getElementById("accept")!.onclick = () => api.popupAccept();
    document.getElementById("copy")!.onclick = () => api.popupCopy();
    document.getElementById("dismiss")!.onclick = () => api.popupDismiss();
  }
  // Let the backend size the window to the content.
  requestAnimationFrame(() => api.popupResize(Math.ceil(root.getBoundingClientRect().height)));
}

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") api.popupDismiss();
  else if (current.kind !== "done") return;
  else if (e.key === "Enter") api.popupAccept();
  else if (e.key.toLowerCase() === "c") api.popupCopy();
});

on<PopupState>("popup", render);

// Outside Tauri: show a sample so the popup can be designed in the browser.
if (!("__TAURI_INTERNALS__" in window)) {
  const kind = (new URLSearchParams(location.search).get("demo") ?? "done") as PopupState["kind"];
  document.body.classList.add("demo");
  render({
    kind,
    original: "i dont know weather he have recieved you're email yet, can you checked it for me",
    corrected: "I don't know whether he has received your email yet. Can you check it for me?",
  });
} else {
  render(current);
}
