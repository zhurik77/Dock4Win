import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { logError } from "./config";
import "./styles.css";
import "./center.css";
import "./memory.css";
import "./notifications.css";
import "./plugin-catalog.css";
import "./spaces.css";
import "./nook.css";
import "./ai-panel.css";
import "./nook-modules.css";
import "./spectrum.css";
import "./glass.css";
import "./connections.css";

// Each panel is its own WebView. Keep the settings catalogue and translations
// out of the hot path when opening the notch or the control center.
const root = createRoot(document.getElementById("root")!);
async function openWindow() {
  const View = getCurrentWindow().label === "center"
    ? (await import("./Center")).Center
    : (await import("./App")).App;
  root.render(<StrictMode><View /></StrictMode>);
}

void openWindow().catch(error => {
  logError("loading window")(error);
  const ru = /^ru(?:[-_]|$)/i.test(navigator.language);
  root.render(<button type="button" onClick={() => location.reload()}>
    {ru ? "Не удалось открыть окно. Повторить" : "Could not load this window. Retry"}
  </button>);
});
