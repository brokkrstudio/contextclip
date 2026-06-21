import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "@/App";
import { SmartPasteOverlay } from "@/features/smart-paste/SmartPasteOverlay";
import "@/index.css";

// One bundle serves both windows; we branch on the Tauri window label.
const label = getCurrentWindow().label;
const Root = label === "overlay" ? SmartPasteOverlay : App;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>,
);
