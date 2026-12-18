<p align="center"><img src="assets/readme_logo.png" width="128" alt="Frammarly logo"></p>

# Frammarly

A grammar fixer that sits in the Windows tray or the Mac menu bar and runs entirely on your own computer.

Select some text in any app, press **Ctrl+H**, and a small popup shows the corrected version with the changed words in green. Press **Enter** and it replaces what you selected.

There is no account and no subscription, and your text is not sent anywhere. The model is a file on your disk.

![A sentence selected in a document, with the corrected version in a popup over it](assets/shot-hero.png)

## Install

| Your computer | Download |
|---|---|
| Windows 10 or 11, Intel or AMD (most PCs) | [Frammarly_windows_x64-setup.exe](https://github.com/heynedim/frammarly/releases/latest/download/Frammarly_windows_x64-setup.exe) |
| Windows 11 on Snapdragon | [Frammarly_windows_arm64-setup.exe](https://github.com/heynedim/frammarly/releases/latest/download/Frammarly_windows_arm64-setup.exe) |
| Mac with Apple silicon (M1 and later) | [Frammarly_darwin_aarch64.dmg](https://github.com/heynedim/frammarly/releases/latest/download/Frammarly_darwin_aarch64.dmg) |

These links always give the latest version. Older ones are on the [Releases](https://github.com/heynedim/frammarly/releases) page.

On a Mac you can also install it from the Terminal, with [Homebrew](https://brew.sh):

```sh
brew install --cask heynedim/tap/frammarly
```

or without it (`wget -qO-` works in place of `curl -fsSL`):

```sh
curl -fsSL https://raw.githubusercontent.com/heynedim/Frammarly/master/install.sh | sh
```

Both skip the "not notarized" step below. Running the script again updates the app; with Homebrew, `brew upgrade --cask frammarly` does.

**Windows 10 and 11**: run the `setup.exe`. There is one for ordinary PCs (x64) and one for Snapdragon PCs (arm64). Windows may warn that it does not know the publisher; the installer is not signed.

**Mac with Apple silicon** (M1 and later, macOS 11 or newer): open the `.dmg` and drag Frammarly to Applications. Two things happen the first time:

1. The app is not notarized by Apple, so macOS refuses to open it. Open *System Settings → Privacy & Security*, scroll down and press *Open Anyway*. If macOS says the app is damaged instead, run `xattr -cr /Applications/Frammarly.app` in Terminal once.
2. The first time you press the shortcut, macOS asks for the **Accessibility** permission. Frammarly needs it to copy your selection and paste the fix back; without it nothing happens. Allow it and press the shortcut again.

Intel Macs are not supported: llama.cpp no longer publishes a build for them.

## Why I made it

I only ever wanted one thing from a writing assistant: "fix this sentence". I did not want a browser extension reading every page for that, or a monthly bill. Small open models have become good enough at spelling, grammar and punctuation that a 500 MB one on a laptop CPU does the job in about half a second per sentence. So this is that one feature and nothing else.

## How it works

![Select the text, press Ctrl+H, press Enter](assets/shot-steps.png)

1. Click the icon in the tray (Windows) or the menu bar (Mac), open the **Model** tab and download a model. The first one you download becomes the one in use.
2. Select text anywhere: a mail, a chat box, a document.
3. Press **Ctrl+H**. The popup appears next to your mouse pointer.
4. **Enter** replaces the selection, **C** copies the fix, **Tab** shows the original while you hold it, **Esc** closes.

The replacement is a single paste, so one Ctrl+Z in your app undoes it.

Right-clicking the tray icon gives you the last fix, the sentence before it, and a quick switch between the models you have downloaded.

## Models

The catalog has 15 models, from about 400 MB to 4.4 GB. You can search it by name or by language ("turkish", "türkçe" and "tr" all work).

| Model | Size | Good for |
|---|---|---|
| Qwen3.5 0.8B | 533 MB | The default. Fast, many languages. |
| Gemma 3 1B | 806 MB | Small, many languages. |
| Qwen3.5 2B | 1.3 GB | Better fixes, still quick. |
| Gemma 3 4B | 2.5 GB | Noticeably better, wants more RAM. |
| Phi-4 mini | 2.5 GB | Mid-size, by Microsoft. |
| Mistral 7B | 4.4 GB | Large, mostly English. |

The rest are in the app. Every download is checked against its SHA-256 before it is used, and an interrupted download continues where it stopped. You can also drop your own `.gguf` file into the models folder and it shows up in the list.

Models are run by [llama.cpp](https://github.com/ggml-org/llama.cpp), which the app downloads once (26 MB) the first time it needs it.

## Settings

- **Shortcut**: any combination with Ctrl, Alt or Win.
- **Start at login**: off by default. Turn it on and Frammarly is waiting in the tray after every restart.
- **Mode**: *Fix only* keeps your wording. *Improve* is allowed to rephrase.
- **Unload model**: free the model's memory after 5, 10 or 30 minutes without use, or never.
- **Check for updates**: on by default. The app asks GitHub which version is the latest, when it starts and every six hours, and offers it in the panel; it installs nothing until you press Update. An update is only accepted if it is signed with this project's key. Switch it off and the app makes no request you did not start.

## What it is not good at

I would rather say this here than have you find out.

- Small models make mistakes. The 0.8B one sometimes misses a capital letter or gets a tense wrong, more often outside English. If that bothers you, pick a bigger model.
- A small model handed a question tends to answer it instead of correcting it. The app checks for that and shows an error rather than offering the answer as a "fix", but it means some texts need a second try or a bigger model.
- It reads and replaces your selection through the clipboard (a simulated Ctrl+C and Ctrl+V). Your clipboard text is put back afterwards; a copied image or file is not.
- The Mac version is new and has had far less use than the Windows one. If something is off there, please open an issue.
- No Linux build yet. Nothing rules it out; nobody has done it.

## Build from source

You need [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and, on Windows, the Visual Studio Build Tools with the "Desktop development with C++" workload.

```
npm install
npm run tauri dev
```

`npm run tauri build` makes the installer. On a Mac you also need the Xcode command line tools (`xcode-select --install`).

### Branches

- `develop` is where work happens. Every push to it and every pull request gets a quick check: types, lint and tests ([ci.yml](.github/workflows/ci.yml)).
- `master` only ever holds releases, and only `develop` is merged into it. A pull request into `master` from any other branch fails its check.
- Anything new starts as a branch off `develop` (`feature/...`, `fix/...`) and comes back as a pull request into `develop`.

### Releasing

1. On `develop`: `npm run bump 0.2.0`, commit, push.
2. Open a pull request from `develop` into `master`. Its check says if the version was already released, before anything is merged.
3. Merge it. [release.yml](.github/workflows/release.yml) builds the installers into a draft release, and [sync.yml](.github/workflows/sync.yml) brings `develop` level with `master` again.
4. Read the draft and publish it. [homebrew.yml](.github/workflows/homebrew.yml) then points the cask in [heynedim/homebrew-tap](https://github.com/heynedim/homebrew-tap) at the new version. It needs the secret `HOMEBREW_TAP_TOKEN`: a fine-grained token with *Contents: read and write* on that repository only. The cask itself is [packaging/homebrew/frammarly.rb](packaging/homebrew/frammarly.rb).

## Adding a model

The model list is one file, [`src-tauri/catalog.json`](src-tauri/catalog.json). Adding a model means adding one entry to it; no code changes.

```json
{
  "id": "gemma-3-4b-q4",
  "name": "Gemma 3 4B",
  "note_en": "Strong in many languages.",
  "language_count": "140+ languages",
  "languages": ["en", "tr", "de", "es", "fr"],
  "filename": "gemma-3-4b-it-Q4_K_M.gguf",
  "url": "https://huggingface.co/ggml-org/gemma-3-4b-it-GGUF/resolve/main/gemma-3-4b-it-Q4_K_M.gguf",
  "sha256": "882e8d2db44dc554fb0ea5077cb7e4bc49e7342a1f0da57901c0802ea21a0863",
  "size": 2489757856,
  "speed": 1,
  "accuracy": 3,
  "recommended": false
}
```

- `id`: lowercase, unique, ends with the quantization (`-q4`). It is saved in people's settings, so it never changes afterwards.
- `note_en`: one short line, shown under the name. Say what it is good for, not how it was trained.
- `language_count`: what the model's makers claim, as text. `languages` are codes from the `languages` table at the top of the file; add a language there if yours is missing.
- `url`: a direct link to the file (`/resolve/main/` on Hugging Face), not to the model's page.
- `sha256` and `size`: on Hugging Face, open the file's page and copy them from there. `size` is in bytes.
- `speed` and `accuracy`: 1 to 3, shown as bars in the list. They are a rough guide next to the other models, not a measurement. Speed follows the file size: 3 under 1 GB, 2 up to about 2 GB, 1 above. Accuracy follows the model's size: 1 up to 1B parameters, 2 up to 2B, 3 from 3B. If your tests say otherwise, set what you saw and say so in the pull request.
- `recommended`: leave it `false`.

What I will merge:

- A GGUF file of an instruct or chat model. Base models do not follow the instruction.
- Q4_K_M, unless there is a reason for another quantization.
- From the model's own makers or a well-known converter (unsloth, bartowski, ggml-org). No files from an account with nothing else on it.
- Not gated: the download must work without logging in.
- Under about 5 GB. This runs on laptops.

Keep the list sorted by size, with the recommended model first.

### The pull request

One model per pull request, into `develop`, titled `Add <model name>`. In the description:

1. A link to the model's page and its license.
2. That you downloaded it through the app and it loaded.
3. Three or four sentences you tried, with what came back. Include one that is not English if the entry claims other languages, and one question (`what is the capital of france`), because a model that answers questions instead of correcting them is not usable here.
4. Roughly how long a sentence takes, and on what machine.

To get numbers instead of an impression, score it on the 50 sentences in [`src-tauri/eval/cases.json`](src-tauri/eval/cases.json). This prints how many it got right, how many fixes were not offered, and the time a sentence takes:

```
cargo test --manifest-path src-tauri/Cargo.toml scores_the_model -- --ignored --nocapture
```

It scores the first model in the app's models folder, or the file named in `FRAMMARLY_EVAL_MODEL`.

If the model did badly on some of them, say so. A model that is slow but good, or weak outside English, can still go in with an honest `note_en`.

## Contributing

Fixes and improvements are welcome. A few rules keep this small and trustworthy:

1. **Nothing leaves the computer.** No telemetry, no analytics, no "anonymous" usage counts, no calls to a hosted model. The only network requests are the downloads the user asks for and the update check, which sends nothing about the user and can be switched off. A pull request that adds any other request will not be merged, whatever it is for.
2. **Branch off `develop`, open the pull request into `develop`.** `master` is for releases only; a pull request into it will be asked to retarget.
3. **One thing per pull request.** A fix and a refactor are two pull requests. Small ones get reviewed the same day; large ones wait.
4. **Talk first for anything big.** If it is more than a few lines or changes how the app behaves, open an issue and wait for an answer before writing it. It saves you building something that will not go in.
5. **It has to build and pass.** Run `npm run build` and `cargo test --manifest-path src-tauri/Cargo.toml` before you push. CI runs the same on Windows and macOS.
6. **Say what you tested, and on what.** "Tried on Windows 11, Notepad and Chrome" is enough. If you could not test on one of the systems, say so; that is fine, hiding it is not.
7. **No new dependency without a reason.** Say in the pull request what it is for and why the standard library or what is already here will not do.
8. **Comments say why, not what.** The code already says what.
9. **Be decent.** Disagree about the code as much as you like; leave the person out of it.

When you report a bug, include your system, the model you were using, and the exact text that went wrong if you can share it. "It fixed it wrong" cannot be acted on; the sentence and what came back can.
## License

MIT. See [LICENSE](LICENSE).

The models have their own licenses, set by whoever made them. Check the model's page before using one for anything commercial.