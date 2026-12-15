# Frammarly

Select text in any app, press a shortcut, and the fix appears right above it.
A small model runs on your computer; nothing is sent anywhere. Tauri 2 + React.

## Status

- `src/` — the interface. Works today against fake data (the mock in `src/api.ts`).
  - `index.html` is the settings window, `overlay.html` is the popup shown above the selection.
- `src-tauri/` — the Rust side. Started, not wired to the interface yet, does not build.

## Run the interface

```
npm install
npm run dev
```

Settings window: http://localhost:1420 — popup: http://localhost:1420/overlay.html
(`?demo=working`, `?demo=clean`, `?demo=empty` show the other popup states).
