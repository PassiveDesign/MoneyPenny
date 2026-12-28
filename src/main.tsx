// Bedrock UI must be imported before App: App brings in App.css, whose rules
// have to come later to win over the kit's where both style the same thing.
import "./kit/bedrockui.css";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ToastProvider } from "./components";
import { followSystemTheme } from "./lib/theme";

followSystemTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ToastProvider>
      <App />
    </ToastProvider>
  </React.StrictMode>,
);
