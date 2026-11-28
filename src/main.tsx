import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { applyFontSize, applyTheme, loadFontSize, loadTheme } from "./lib/theme";

// Before the first paint, so the window never flashes the wrong theme or size.
applyTheme(loadTheme());
applyFontSize(loadFontSize());

const container = document.getElementById("root");
if (!container) {
  throw new Error("missing #root element");
}

ReactDOM.createRoot(container).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
