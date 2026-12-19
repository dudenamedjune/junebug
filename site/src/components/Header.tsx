import type { MouseEvent } from "react";
import { followAppLink } from "../route";
import type { JbTheme } from "../theme";
import { Icon, LogoMark } from "./Icon";

const LINKS = [
  { href: "#workbench", label: "Playground" },
  { href: "#purity", label: "Purity" },
  { href: "#why", label: "Why Junebug" },
  { href: "#adapters", label: "Adapters" },
] as const;

const followDocs = (event: MouseEvent<HTMLAnchorElement>): void => {
  followAppLink(event);
};

export const Header = ({
  theme,
  drawerOpen,
  onToggleTheme,
  onOpenDrawer,
}: {
  readonly theme: JbTheme;
  readonly drawerOpen: boolean;
  readonly onToggleTheme: () => void;
  readonly onOpenDrawer: () => void;
}) => (
  <header className="bar">
    <div className="wrap bar-in">
      <button
        className="icon-btn menu-btn"
        type="button"
        data-drawer-open
        aria-expanded={drawerOpen}
        aria-controls="drawer"
        aria-label="Open navigation"
        onClick={onOpenDrawer}
      >
        <Icon name="menu" />
      </button>
      <a className="logo" href="#main">
        <LogoMark />
        <span>junebug</span>
        <span className="ver">v0.3.0</span>
      </a>
      <nav className="nav" aria-label="Primary">
        {LINKS.map((link) => (
          <a href={link.href} key={link.href}>
            {link.label}
          </a>
        ))}
        <a href="/docs" onClick={followDocs}>
          Docs
        </a>
        <a href="https://github.com/dudenamedjune/junebug" rel="noopener">
          GitHub
          <Icon name="external" small />
        </a>
      </nav>
      <span className="spacer" />
      <button
        className="icon-btn theme-btn"
        type="button"
        data-theme-toggle
        aria-pressed={theme !== "light"}
        aria-label={theme === "dark" ? "Use light theme" : "Use dark theme"}
        onClick={onToggleTheme}
      >
        <Icon name="sun" mark="ic-sun" />
        <Icon name="moon" mark="ic-moon" />
      </button>
    </div>
  </header>
);

export const Drawer = ({ open, onClose }: { readonly open: boolean; readonly onClose: () => void }) => (
  <>
    <div className="drawer-scrim" data-drawer-close onClick={onClose} />
    <nav className="drawer" id="drawer" aria-label="Primary, mobile" inert={open ? undefined : true}>
      <div className="drawer-head">
        <span className="logo">
          <LogoMark />
          <span>junebug</span>
        </span>
        <button className="icon-btn" type="button" data-drawer-close aria-label="Close navigation" onClick={onClose}>
          <Icon name="close" />
        </button>
      </div>
      {LINKS.map((link) => (
        <a href={link.href} key={link.href} onClick={onClose}>
          {link.label}
        </a>
      ))}
      <a
        href="/docs"
        onClick={(event) => {
          onClose();
          followDocs(event);
        }}
      >
        Docs
      </a>
      <a href="https://github.com/dudenamedjune/junebug" rel="noopener" onClick={onClose}>
        GitHub
      </a>
    </nav>
  </>
);
