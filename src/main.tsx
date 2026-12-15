import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n";
import "./styles/tokens.css";
import "aervorn-ui/base.css";
import "./styles/app.css";
import App from "./App";

// Le menu par défaut de la WebView (Reload, Inspect Element…) n'a rien à faire dans l'app.
window.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement | null)?.closest("input, textarea")) e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
