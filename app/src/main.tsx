import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles/tokens.css";
import "./styles/globals.css";

// Synchronous pre-render color-scheme init (CSP-safe replacement for inline <script>)
try {
  const q = new URLSearchParams(window.location.search).get("theme");
  const stored = window.localStorage.getItem("agentsense-color-scheme");
  const initial =
    q === "light" || q === "dark"
      ? q
      : stored === "light" || stored === "dark"
        ? stored
        : null;
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (initial) {
    document.documentElement.dataset.theme = initial;
    if (meta) meta.content = initial;
  }
} catch {
  // Ignore storage restrictions
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
