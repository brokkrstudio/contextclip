# ContextClip Bridge (browser extension)

The OS clipboard doesn't reveal **what field** text was copied from — so a copied
password is indistinguishable from any other string. This optional extension
fixes that: on every copy it works out whether the source was a password input
(or other field), hashes the copied text, and sends **only the hash + field
metadata** to the ContextClip desktop app over loopback (`127.0.0.1`). The app
matches the next captured clip by hash and marks it sensitive ("Copied from a
password field"), attaching the page URL too.

**The raw copied text never leaves the browser** — only its SHA-256 hash is sent.

There are two builds with identical behavior:

- `chrome/` — Manifest V3 (Chrome, Edge, Brave, and other Chromium browsers)
- `firefox/` — Manifest V2 (Firefox)

## Enable the app side first

1. In ContextClip: **Settings → Privacy → Browser extension → Enable bridge**.
2. Note the **port** (default `48923`) and copy the **pairing token**.

## Install — Chrome / Edge

1. Open `chrome://extensions` (or `edge://extensions`).
2. Turn on **Developer mode**.
3. **Load unpacked** → select the `extension/chrome` folder.
4. Click the extension's icon → enter the **port** and **token** → check
   **Enabled** → **Save** → **Test connection** (should say "Connected ✓").

## Install — Firefox

1. Open `about:debugging#/runtime/this-firefox`.
2. **Load Temporary Add-on** → select `extension/firefox/manifest.json`.
3. Open the popup, enter **port** + **token**, **Save**, **Test connection**.

(Temporary add-ons are removed when Firefox restarts. For a permanent install,
the extension needs to be signed/packaged — out of scope for this MVP.)

## How it works

- `content.js` — listens for `copy` events in every page/frame, determines the
  active field type (`input:password`, `textarea`, `contenteditable`, …), and
  passes the text + metadata to the background worker.
- `background.js` — hashes the text with `crypto.subtle` (a secure context, so it
  works even on `http://` pages) and `POST`s `{hash, is_password, field_type,
  url, title}` to `http://127.0.0.1:<port>/context` with the `X-CC-Token` header.
- `popup.html` / `popup.js` — stores the port/token/enabled flag and can ping the
  app's `/ping` endpoint.

## Privacy & security

- Loopback only; the app binds `127.0.0.1` and is **off by default**.
- Every request must carry the pairing **token**; regenerate it anytime in the
  app (this revokes the old one).
- Only a hash is transmitted, never the clipboard contents.
- If the app isn't running or the bridge is off, the extension silently does
  nothing.
