import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";

// Block the browser context menu / reload shortcuts: this is a desktop app.
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea")) e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
