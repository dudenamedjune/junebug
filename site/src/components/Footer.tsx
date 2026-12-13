import { followAppLink } from "../route";

export const Footer = () => (
  <footer className="foot">
    <div className="wrap foot-in">
      <p>Junebug is open source. v0.3.0.</p>
      <nav aria-label="Footer">
        <a href="#workbench">Playground</a>
        <a href="#purity">Purity</a>
        <a href="#why">Why Junebug</a>
        <a href="#adapters">Adapters</a>
        <a href="/docs" onClick={followAppLink}>
          Docs
        </a>
        <a href="https://github.com/dudenamedjune/junebug/blob/main/SPEC.md" rel="noopener">
          Spec
        </a>
        <a href="https://github.com/dudenamedjune/junebug" rel="noopener">
          GitHub
        </a>
      </nav>
    </div>
  </footer>
);
