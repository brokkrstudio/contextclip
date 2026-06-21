# ContextClip

**Your clipboard, with context.**

A local-first, privacy-respecting smart clipboard manager for Windows 10/11. It
captures your clipboard history with the context of where things came from,
organizes it automatically, and helps you paste the right thing fast — fully
offline by default, no account, no telemetry, no cloud.

> ⚠️ **v0.1 — early, experimental software for experienced users.** Please read
> the [Disclaimer](#disclaimer) before using it.

---

## Table of contents

- [What this is](#what-this-is)
- [What it does](#what-it-does)
- [Install (end users)](#install-end-users)
- [Build from source (developers)](#build-from-source-developers)
- [Browser extension](#browser-extension)
- [Run on startup](#run-on-startup)
- [How to use it](#how-to-use-it)
- [Architecture](#architecture)
- [Privacy & security](#privacy--security)
- [Disclaimer](#disclaimer)
- [License](#license)

---

## What this is

ContextClip is a desktop tray application that sits quietly in the background,
remembers what you copy, and lets you find and re-paste it later — with the
*context* of which app/window/tab it came from. It's built to feel like a
premium developer/productivity tool (think Raycast/Linear), not an "AI gadget".

It is **local-first**: everything is stored on your machine in a local SQLite
database. AI features are entirely optional and, when enabled, run against a
**local** model server (Ollama) — nothing is sent anywhere unless you explicitly
turn it on and grant consent.

Tech stack: **Tauri v2 + Rust** (backend), **React + TypeScript + Vite +
Tailwind** (UI), **SQLite** (storage), optional **Ollama** (AI), optional
**Chrome/Firefox extension** (field context).

---

## What it does

### Capture & storage
- Monitors the clipboard in the background and saves text and images.
- Records rich metadata per item: source app, process, window/tab title, source
  URL (for web copies), timestamps, copy/paste counts, content hash, length.
- **Deduplicates** by content hash — re-copying bumps "last copied" and a counter
  instead of creating duplicates.
- **Retention**: auto-trim by age and/or max item count (pinned items are kept).
- Pause/resume capture (timed or indefinite), from the tray or settings.
- App **include/exclude rules** (capture only/never certain apps by process name).

### Organize
- Automatic, deterministic **categorization**: Links, Code, Commands (shell /
  PowerShell / CMD), Emails, Usernames, People, Phone numbers, Addresses,
  **Colors** (hex/RGB/HSL, shown with a swatch), Numbers & IDs, Images, Files,
  Tables, Sensitive, Text.
- **Custom categories** you define with regex / text-contains / source-app rules.
- Color-coded category icons with tooltips, shown in a left sidebar.
- **Snippets**: your own reusable text (emails, addresses, passwords, etc.), each
  with an optional global shortcut to paste it anywhere. Snippets are never
  auto-deleted.

### Find & paste
- Fast search across content, app, window/tab title, tags, and category.
- **Smart Paste overlay** (default `Ctrl+Shift+V`): a command-palette window that
  ranks your history by recency, frequency, pinned/favorite, the foreground app,
  window-title similarity, and your typed query.
  - Configurable result count (3/5/10/25/**All**) with infinite scroll.
  - Keyboard-first: arrows to move, `Enter` to paste, `1–9` to quick-paste,
    `Ctrl+R` to reveal/hide sensitive items, `Esc` to close.
  - **Field-aware** (with the extension): focusing a password/email/phone/etc.
    field boosts matching clips to the top.
  - **Paste as** a format per entry: **TXT / Markdown / HTML / JSON** (AI-assisted
    when available, deterministic otherwise).
- **Drag and drop**: drag any item (or snippet) straight into an input in another
  app.
- Per-item actions: copy, paste, pin, favorite, delete, "open source tab".

### Sensitive data
- Detects likely secrets (API keys, JWTs, private keys, credit cards via Luhn,
  high-entropy passwords) and, with the extension, **fields that are passwords**.
- The app **labels, it does not police** — you choose the behavior: save normally,
  mark sensitive, hide preview, or don't save.
- Sensitive items are shown as **dots** with a one-click reveal (eye) toggle.
- "**Not sensitive**" button to mark a false positive — its content hash is
  remembered so identical content isn't flagged again.

### Optional AI (Ollama)
- Off by default. Requires enabling Ollama **and** granting "send content"
  consent. Then:
  - **Auto-enhance** new clips (category, sensitivity, summary, tags).
  - **Semantic search** over local embeddings.
  - **Rerank** smart-paste results by meaning.
  - **Paste as JSON/HTML/Markdown** with intelligent restructuring.
- A three-way control for sensitive items: **Never / Local only / Always**.

### Optional encryption
- Encrypt clip content at rest with a passphrase (XChaCha20-Poly1305 + Argon2id,
  pure Rust). Launch lock screen; lock-now; enable/disable with migration.

### Source context
- Each list item shows the **icon of the app** it was copied from.
- For browser copies, the **source URL/tab** is saved and there's an **Open**
  button to jump back to it.

---

## Install (end users)

1. Go to the project's **Releases** page on GitHub.
2. Download the latest **`contextclip.exe`** (or the installer, if provided).
3. Either:
   - **Portable**: put `contextclip.exe` anywhere and double-click it; or
   - **Installer**: run the `*-setup.exe` and follow the prompts.
4. First run launches a short onboarding, then the app lives in the **system
   tray**. Click the tray icon to open it.

**Requirement:** the **Microsoft Edge WebView2 Runtime**. It's already present on
Windows 11 and most Windows 10 installs. If the window appears blank or won't
open, install WebView2 from Microsoft (the installer build bundles it
automatically). SmartScreen may warn about an unsigned binary — this is expected
for an unsigned open-source release; you can choose to run it at your own risk.

Your data is stored at `%APPDATA%\com.contextclip.app\` (database + images),
independent of where the exe lives, so it persists across updates.

---

## Build from source (developers)

**Prerequisites:** Windows 10/11, [Rust](https://rustup.rs) (stable), Node.js 18+,
Microsoft C++ Build Tools (MSVC), and the WebView2 runtime. See
<https://v2.tauri.app/start/prerequisites/>.

```bash
npm install
npm run gen:icons       # generate the icon set (one-time, dependency-free)

npm run tauri:dev       # run in dev mode (hot reload)

npm run tauri:build     # build installer + portable exe
# Installer: src-tauri/target/release/bundle/nsis/ContextClip_<ver>_x64-setup.exe
# Portable : src-tauri/target/release/contextclip.exe
```

Quality commands: `npm run lint`, `npm run format`; in `src-tauri/`:
`cargo test`, `cargo clippy`, `cargo fmt`.

---

## Browser extension

Optional. It lets ContextClip know **what kind of field** you copied from or are
about to paste into (e.g. a password vs. an email field) — the OS clipboard
cannot reveal this on its own. It sends only a **hash** of copied text plus field
metadata to a loopback-only (`127.0.0.1`) receiver in the app. The raw text never
leaves the browser.

Two builds live in `extension/`: `chrome/` (Manifest V3) and `firefox/`
(Manifest V2).

**1) Turn on the bridge in the app:** Settings → Privacy → Browser extension →
**Enable bridge**. Note the **port** and copy the **pairing token**.

**2a) Chrome / Edge / Brave:**
1. Open `chrome://extensions`, enable **Developer mode**.
2. **Load unpacked** → select the `extension/chrome` folder.
3. Open the extension popup, enter the port + token, check **Enabled**, **Save**,
   **Test connection**.

> Chrome "Load unpacked" extensions **persist** across restarts. For a one-click
> install you'd publish (privately/unlisted) to the Chrome Web Store.

**2b) Firefox:**
1. Open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on** →
   pick `extension/firefox/manifest.json`.
2. Configure the popup as above.

> Firefox temporary add-ons are removed on restart. A permanent install requires
> Mozilla **signing** (free, via AMO "unlisted"), or using Firefox Developer/ESR
> with `xpinstall.signatures.required = false`.

See `extension/README.md` for full details.

---

## Run on startup

**Easiest — Startup folder:**
1. Press `Win + R`, type `shell:startup`, press Enter.
2. In that folder, right-click → **New → Shortcut** and point it at your
   `contextclip.exe` (or copy the exe in). Done — it launches at sign-in.

**Alternative — Task Scheduler** (more control, e.g. delayed start):
1. Open **Task Scheduler** → **Create Task**.
2. Trigger: **At log on**. Action: **Start a program** → your `contextclip.exe`.
3. (Optional) add a short delay so it starts after the desktop is ready.

The installer build can also be configured to add a startup entry; the portable
exe uses the methods above.

---

## How to use it

- **Capture**: just copy things. They appear in the library automatically. The
  capture pill in the title bar shows status; click it to pause/resume.
- **Browse**: use the left sidebar (All, Snippets, Pinned, Recent, and each
  category). Click a clip to see full content + metadata on the right.
- **Search**: type in the search box. With AI on, toggle the magnifier for
  **semantic** (meaning-based) search.
- **Smart Paste**: press `Ctrl+Shift+V` anywhere. Pick with the mouse, `Enter`,
  or `1–9`. Type to filter. `Ctrl+R` reveals sensitive items. Use the `⋯` on a row
  to **paste as** TXT/MD/HTML/JSON.
- **Drag & drop**: drag a clip (or snippet, or the detail content) into any text
  field in another app.
- **Snippets**: open **Snippets** in the sidebar (or Settings → Snippets). Add a
  label + content, optionally assign a global shortcut, mark sensitive if needed.
  Pressing the shortcut pastes it into the focused app.
- **Custom categories**: Settings → Categories. Add a rule (regex / contains /
  app); matching clips file under it and it appears in the sidebar.
- **Sensitive items**: shown as dots; click the eye to reveal, or "Not sensitive"
  to stop flagging that content.
- **Open source tab**: for web clips, the detail panel shows the URL with an
  **Open** button.
- **AI**: Settings → Models. Enable Ollama, set the chat + embedding models
  (e.g. `qwen3.5:4b` / `qwen2.5:3b` and `nomic-embed-text`), grant consent, then
  use auto-enhance, semantic search, rerank, and AI "paste as".
- **Encryption**: Settings → Privacy → Encryption. Set a passphrase; you'll be
  asked for it on launch. There is **no passphrase recovery**.
- **Settings**: General, Snippets, Capture, Categories, Exclusions, Privacy
  (encryption + sensitive handling + extension), Storage (retention/clear data),
  Shortcuts (smart-paste key + result count), Models, Advanced.

---

## Architecture

- **Desktop shell**: Tauri v2. A Rust backend exposes commands over IPC to a React
  webview. There are two windows: the main library and a hidden smart-paste
  overlay; plus a system tray.
- **Capture worker** (`src-tauri/src/clipboard.rs`): a background thread polls the
  clipboard on an interval, hashes content for dedup, gathers foreground-window
  metadata (`metadata.rs`, isolated Win32 calls), classifies it
  (`categorization.rs`), applies the sensitive-data policy (`security.rs`) and any
  custom category, then stores it (`db.rs`). It never blocks the UI.
- **Storage** (`db.rs` + `migrations/`): SQLite (WAL). Content/provenance text is
  transparently encrypted via `crypto.rs` when the vault is on.
- **Ranking** (`ranking.rs`): a transparent, weighted score (recency, frequency,
  pinned/favorite, app match, paste affinity, title similarity, query match,
  field-kind/password match). Explainable via debug mode.
- **AI** (`ai.rs` + `providers/ollama.rs`): optional, talks only to local Ollama;
  used for enrichment, embeddings/semantic search, reranking, and formatting.
- **Extension bridge** (`extserver.rs`): a loopback HTTP receiver (off by default,
  token-gated) that takes field context (hash + field kind) from the browser
  extension and matches it to the next captured clip.
- **Frontend** (`src/`): React + Zustand store; feature folders for clips,
  smart-paste, settings, onboarding, security.

Design principles: capture is fast and non-blocking; AI is never on the hot path;
the app labels rather than blocks; and you control every rule.

---

## Privacy & security

- **Local-first**: no account, no telemetry, no analytics, no cloud sync.
- **No hidden network calls.** The only outbound requests possible are to your
  **local** Ollama server (only when AI is enabled and you consent), and the
  app's **own** loopback receiver for the extension (off by default, token-gated).
- The browser extension sends only a **hash** of copied text plus field metadata,
  to `127.0.0.1` — never the clipboard contents.
- **Encryption is optional** and off by default; when off, the database is plain
  SQLite. When on, clip content/provenance text is encrypted; note that image
  files, embedding vectors, and AI summaries are **not** encrypted in v0.1.
- Sensitive detection is heuristic and **not guaranteed** to catch everything.
- You can clear all history, delete individual items, exclude apps, and set
  retention at any time.

---

## Disclaimer

**Read this carefully.**

ContextClip is **version 0.1 — experimental, pre-release software intended for
experienced users.** It is provided **"AS IS", without warranty of any kind**,
express or implied, including but not limited to the warranties of
merchantability, fitness for a particular purpose, and non-infringement. It may
contain bugs, defects, and errors, and may behave unexpectedly.

By downloading, building, installing, or using this software you acknowledge and
agree that:

- You use it **entirely at your own risk.**
- The author(s) and contributors are **not liable** for any claim, damages, data
  loss, security incident, or other liability arising from or in connection with
  the software or its use, to the maximum extent permitted by law.
- A clipboard manager **stores potentially sensitive information** (passwords,
  tokens, personal data). Sensitive-data detection and encryption are
  best-effort and **may fail**. You are responsible for deciding what to capture,
  store, encrypt, exclude, or delete, and for securing your machine.
- The optional AI and browser-extension features change what data is processed
  and where; **review the settings and only enable what you understand.**
- This is **not a security product** and provides no guarantee against malware,
  other users, or attackers with access to your machine or account.
- This project is **not affiliated with, endorsed by, or sponsored by** any
  third party whose name, API, or trademark may be referenced (e.g. Ollama,
  Mozilla, Google, Microsoft, OpenAI, Anthropic). All trademarks belong to their
  respective owners.

If you do not agree, do not use the software.

---

## License

Licensed under the **GNU General Public License v3.0** — see the [LICENSE](LICENSE)
file. The software is distributed in the hope it will be useful, but **WITHOUT ANY
WARRANTY**; see the license text for details.

Contributions and bug reports are welcome via GitHub issues and pull requests.
