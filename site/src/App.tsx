import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { Adapters } from "./components/Adapters";
import { Footer } from "./components/Footer";
import { Drawer, Header } from "./components/Header";
import { Hero } from "./components/Hero";
import { Purity } from "./components/Purity";
import { Why } from "./components/Why";
import { Workbench } from "./components/Workbench";
import type { HostId } from "./data/adapters";
import { LiveProvider } from "./live";
import { prefersReducedMotion } from "./motion";
import { isDocsPath, usePathname } from "./route";
import { useTheme } from "./theme";

const useDrawer = (open: boolean, close: () => void): void => {
  useEffect(() => {
    document.documentElement.classList.toggle("drawer-open", open);
  }, [open]);
  useEffect(() => {
    if (!open) {
      return undefined;
    }
    document.querySelector<HTMLAnchorElement>(".drawer a")?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      close();
      document.querySelector<HTMLButtonElement>("[data-drawer-open]")?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close, open]);
};

const useHydratedMark = (): void => {
  useEffect(() => {
    document.documentElement.setAttribute("data-hydrated", "true");
  }, []);
};

const useReveal = (): void => {
  useEffect(() => {
    const nodes = [...document.querySelectorAll(".reveal")];
    if (prefersReducedMotion()) {
      nodes.forEach((node) => node.classList.add("in"));
      return undefined;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) {
            return;
          }
          entry.target.classList.add("in");
          observer.unobserve(entry.target);
        });
      },
      { rootMargin: "0px 0px -8% 0px", threshold: 0.12 },
    );
    nodes.forEach((node) => observer.observe(node));
    return () => observer.disconnect();
  }, []);
};

const Page = () => {
  const { theme, toggleTheme } = useTheme();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [selectedHost, setSelectedHost] = useState<HostId>("ts");
  const closeDrawer = useCallback(() => setDrawerOpen(false), []);
  useDrawer(drawerOpen, closeDrawer);
  useReveal();
  useHydratedMark();
  return (
    <>
      <a className="skip" href="#main">
        Skip to content
      </a>
      <Header theme={theme} drawerOpen={drawerOpen} onToggleTheme={toggleTheme} onOpenDrawer={() => setDrawerOpen(true)} />
      <Drawer open={drawerOpen} onClose={closeDrawer} />
      <main id="main">
        <Hero selectedHost={selectedHost} />
        <Workbench />
        <Purity />
        <Why />
        <Adapters selectedHost={selectedHost} onSelectHost={setSelectedHost} />
      </main>
      <Footer />
    </>
  );
};

const DocsRoute = lazy(() => import("./docs/DocsPage").then((mod) => ({ default: mod.DocsPage })));

const DocsFallback = () => (
  <main id="main" className="wrap">
    <h1>Docs</h1>
    <p role="status">Loading the docs.</p>
  </main>
);

const DocsShell = () => (
  <Suspense fallback={<DocsFallback />}>
    <DocsRoute />
  </Suspense>
);

export const App = () => {
  const path = usePathname();
  if (isDocsPath(path)) {
    return <DocsShell />;
  }
  return (
    <LiveProvider>
      <Page />
    </LiveProvider>
  );
};
