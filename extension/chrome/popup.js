const $ = (id) => document.getElementById(id);

function setStatus(s) {
  $("status").textContent = s;
}

function load() {
  chrome.storage.local.get(["enabled", "port", "token"], (cfg) => {
    $("enabled").checked = !!cfg.enabled;
    $("port").value = cfg.port || 48923;
    $("token").value = cfg.token || "";
  });
}

function save() {
  chrome.storage.local.set(
    {
      enabled: $("enabled").checked,
      port: parseInt($("port").value, 10) || 48923,
      token: $("token").value.trim(),
    },
    () => setStatus("Saved."),
  );
}

async function test() {
  const port = parseInt($("port").value, 10) || 48923;
  setStatus("Testing…");
  try {
    const r = await fetch("http://127.0.0.1:" + port + "/ping");
    setStatus(r.ok ? "Connected to ContextClip ✓" : "No response from app");
  } catch (e) {
    setStatus("Could not reach ContextClip. Is the bridge enabled in the app?");
  }
}

document.addEventListener("DOMContentLoaded", () => {
  load();
  $("save").addEventListener("click", save);
  $("test").addEventListener("click", test);
});
