import { StrictMode } from "react";
import { createRoot, hydrateRoot } from "react-dom/client";
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/direction-b.css";
import { App } from "./App";
import { cell } from "./host/cell";
import { isDocsPath } from "./route";

const hydrationErrors = cell(0);

const publishHydrationErrors = (count: number): void => {
  document.documentElement.setAttribute("data-hydration-errors", String(count));
};

const noteHydrationError = (): void => {
  publishHydrationErrors(hydrationErrors.put(hydrationErrors.read() + 1));
};

const root = document.getElementById("root");
if (root !== null && isDocsPath(window.location.pathname)) {
  root.replaceChildren();
  publishHydrationErrors(0);
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  document.documentElement.setAttribute("data-hydrated", "true");
}
if (root !== null && !isDocsPath(window.location.pathname)) {
  publishHydrationErrors(0);
  hydrateRoot(
    root,
    <StrictMode>
      <App />
    </StrictMode>,
    { onRecoverableError: noteHydrationError },
  );
}
