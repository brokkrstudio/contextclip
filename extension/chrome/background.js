// Receives copy/focus events from content scripts and forwards them to the local
// ContextClip receiver. For copies it hashes the text (secure context) and sends
// only the hash; for focus it sends just field metadata. Works in Chrome (MV3
// service worker) and Firefox (MV2 background).

async function sha256Hex(str) {
  const data = new TextEncoder().encode(str);
  const buf = await crypto.subtle.digest("SHA-256", data);
  return Array.from(new Uint8Array(buf))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function getConfig() {
  return new Promise((resolve) =>
    chrome.storage.local.get(["enabled", "port", "token"], resolve),
  );
}

async function post(path, body) {
  const cfg = await getConfig();
  if (!cfg.enabled || !cfg.token) return;
  const port = cfg.port || 48923;
  await fetch("http://127.0.0.1:" + port + path, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-CC-Token": cfg.token },
    body: JSON.stringify(body),
  });
}

chrome.runtime.onMessage.addListener((msg) => {
  if (!msg) return;

  if (msg.type === "cc-copy") {
    (async () => {
      try {
        const hash = await sha256Hex(msg.text);
        await post("/context", {
          hash: hash,
          is_password: !!msg.isPassword,
          field_type: msg.fieldType || "unknown",
          field_kind: msg.fieldKind || "unknown",
          url: msg.url || null,
          title: msg.title || null,
        });
        console.debug(
          "[ContextClip] sent context",
          msg.fieldType,
          "password=" + !!msg.isPassword,
        );
      } catch (e) {
        console.debug("[ContextClip] could not reach app:", e && e.message);
      }
    })();
    return;
  }

  if (msg.type === "cc-focus") {
    (async () => {
      try {
        await post("/focus", {
          is_password: !!msg.isPassword,
          field_type: msg.fieldType || "unknown",
          field_kind: msg.fieldKind || "unknown",
          url: msg.url || null,
          title: msg.title || null,
        });
      } catch (e) {
        /* app not running / bridge off */
      }
    })();
    return;
  }
});
