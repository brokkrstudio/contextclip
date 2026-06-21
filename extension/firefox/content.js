// Runs in every page/frame. On copy, works out what kind of field the text came
// from and forwards it to the background worker (which hashes it and calls the
// app). The raw text never leaves the browser — only its hash does.
(function () {
  // A field can be a password even when shown as type="text" (e.g. a site's
  // "reveal password" toggle). So we look at several signals, not just the type.
  function looksLikePassword(el) {
    if (!el || el.tagName !== "INPUT") return false;
    const type = (el.type || "").toLowerCase();
    if (type === "password") return true;
    // Only consider text-like inputs for the heuristics below.
    if (type && !["text", "tel", ""].includes(type)) return false;

    const ac = (el.getAttribute("autocomplete") || "").toLowerCase();
    if (ac.includes("password")) return true; // current-password / new-password

    const hint = [
      el.name,
      el.id,
      el.getAttribute("aria-label"),
      el.placeholder,
      el.getAttribute("data-testid"),
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    if (/pass(word|wd|phrase)?|passwd|otp|pin\b|secret/.test(hint)) return true;

    // Any attribute name/value mentioning "password".
    for (const attr of el.attributes || []) {
      if (/password/i.test(attr.name) || /password/i.test(attr.value)) return true;
    }
    return false;
  }

  // Sites like Reddit put the login form inside web components, so
  // document.activeElement returns the custom-element host, not the real input.
  // Walk into open shadow roots to find the actually-focused element.
  function deepActiveElement() {
    let a = document.activeElement;
    while (a && a.shadowRoot && a.shadowRoot.activeElement) {
      a = a.shadowRoot.activeElement;
    }
    return a;
  }

  // Normalized semantic kind of a field: password | email | username | phone |
  // address | url | text (or "" when the element isn't an editable field).
  function fieldKind(el) {
    if (!el) return "";
    const tag = el.tagName;
    if (tag !== "INPUT" && tag !== "TEXTAREA" && !el.isContentEditable) return "";
    const type = (el.type || "").toLowerCase();
    if (type === "password") return "password";
    if (type === "email") return "email";
    if (type === "tel") return "phone";
    if (type === "url") return "url";

    const ac = ((el.getAttribute && el.getAttribute("autocomplete")) || "").toLowerCase();
    if (ac.includes("email")) return "email";
    if (ac.includes("username")) return "username";
    if (ac.includes("tel")) return "phone";
    if (
      ac.includes("street-address") ||
      ac.includes("address-line") ||
      ac.includes("postal-code") ||
      ac.includes("country")
    )
      return "address";

    const hint = [
      el.name,
      el.id,
      el.getAttribute && el.getAttribute("aria-label"),
      el.placeholder,
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    if (/e-?mail/.test(hint)) return "email";
    if (/user(name)?|login|handle|account/.test(hint)) return "username";
    if (/phone|mobile|\btel\b/.test(hint)) return "phone";
    if (/address|street|\bcity\b|\bzip\b|postal/.test(hint)) return "address";
    if (/\burl\b|website|\blink\b/.test(hint)) return "url";
    return "text";
  }

  function describeTarget() {
    const el = deepActiveElement();
    const kind = fieldKind(el);
    let fieldType = "selection";
    if (el && el.tagName === "INPUT") fieldType = "input:" + (el.type || "text");
    else if (el && el.tagName === "TEXTAREA") fieldType = "textarea";
    else if (el && el.isContentEditable) fieldType = "contenteditable";
    return { fieldType, fieldKind: kind, isPassword: looksLikePassword(el), el };
  }

  function copiedText(el) {
    // For <input>/<textarea>, the page Selection API is empty — use the field's
    // own selection range, falling back to the whole value.
    if (
      el &&
      (el.tagName === "INPUT" || el.tagName === "TEXTAREA") &&
      typeof el.selectionStart === "number"
    ) {
      if (el.selectionStart !== el.selectionEnd) {
        return el.value.substring(el.selectionStart, el.selectionEnd);
      }
      return el.value || "";
    }
    const sel = window.getSelection && window.getSelection().toString();
    return sel || "";
  }

  // Report focus changes so the app can recommend passwords when the smart-paste
  // overlay is opened on a password field. Only metadata is sent — never text.
  let lastFocusKey = "";
  document.addEventListener(
    "focusin",
    function () {
      try {
        const { fieldType, fieldKind: kind, isPassword } = describeTarget();
        const key = kind + ":" + isPassword;
        if (key === lastFocusKey) return;
        lastFocusKey = key;
        chrome.runtime.sendMessage({
          type: "cc-focus",
          isPassword: isPassword,
          fieldType: fieldType,
          fieldKind: kind,
          url: location.href,
          title: document.title,
        });
      } catch (e) {
        /* ignore */
      }
    },
    true,
  );

  document.addEventListener(
    "copy",
    function () {
      try {
        const { fieldType, fieldKind: kind, isPassword, el } = describeTarget();
        const text = copiedText(el);
        if (!text) return;
        chrome.runtime.sendMessage({
          type: "cc-copy",
          text: text,
          isPassword: isPassword,
          fieldType: fieldType,
          fieldKind: kind,
          url: location.href,
          title: document.title,
        });
      } catch (e) {
        /* never break the page's own copy */
      }
    },
    true,
  );
})();
