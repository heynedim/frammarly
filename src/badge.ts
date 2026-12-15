// The green tick that appears next to the caret when the sentence being
// typed can be improved. The backend (watch.rs) places and shows the window
// and watches the pointer; this page only draws the tick and its entrance.

import "./badge.css";

const tick = document.getElementById("tick")!;

function bounce() {
  tick.classList.remove("in");
  void tick.getBoundingClientRect(); // let go of the finished run so it can start again
  tick.classList.add("in");
}

if ("__TAURI_INTERNALS__" in window) {
  import("@tauri-apps/api/event").then(({ listen }) => listen("badge-show", bounce));
} else {
  // Outside Tauri: show it on a page so it can be designed in the browser.
  document.body.classList.add("demo");
  document.body.onclick = bounce;
}
bounce();
