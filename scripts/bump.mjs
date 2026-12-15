// Sets the app's version everywhere it is written:  npm run bump 0.2.0
// The three files must agree, and the release workflow reads tauri.conf.json.
import { readFileSync, writeFileSync } from "node:fs";

const next = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(next ?? "")) {
  console.error("Give the new version, like: npm run bump 0.2.0");
  process.exit(1);
}

const edit = (path, change) => writeFileSync(path, change(readFileSync(path, "utf8")));
const json = (path, change) =>
  edit(path, (text) => {
    const data = JSON.parse(text);
    change(data);
    return JSON.stringify(data, null, 2) + (text.endsWith("\n") ? "\n" : "");
  });

const was = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
json("src-tauri/tauri.conf.json", (d) => (d.version = next));
json("package.json", (d) => (d.version = next));
json("package-lock.json", (d) => {
  d.version = next;
  d.packages[""].version = next;
});
// Only the app's own version: the first one in Cargo.toml, and the one under its name in Cargo.lock.
edit("src-tauri/Cargo.toml", (t) => t.replace(/^version = "[^"]+"/m, `version = "${next}"`));
edit("src-tauri/Cargo.lock", (t) => t.replace(/(name = "frammarly"\r?\nversion = ")[^"]+"/, `$1${next}"`));

console.log(`${was} -> ${next}`);
