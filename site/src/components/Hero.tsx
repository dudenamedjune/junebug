import type { HostId } from "../data/adapters";
import { BoundaryDiagram } from "./BoundaryDiagram";
import { Icon } from "./Icon";
import { at } from "./style";

export const Hero = ({ selectedHost }: { readonly selectedHost: HostId }) => (
  <section className="hero" aria-labelledby="h1">
    <div className="wrap hero-in">
      <p className="eyebrow rise" style={at(0)}>
        <span className="dot" aria-hidden="true" />
        The Junebug programming language
      </p>
      <h1 className="h-hero rise" style={at(1)} id="h1">
        <span className="l1">for humans and agents</span>{" "}
        <s className="strike">
          <span className="sr-only">struck through: </span>
          <span className="sw">software</span> <span className="sw">engineers</span>
        </s>
      </h1>
      <p className="lede rise" style={at(2)}>
        Plain sentences that check like a strict compiler and build to tiny native binaries and .wasm modules for any host.
      </p>
      <div className="cta-row rise" style={at(3)}>
        <a className="btn btn-filled" data-primary href="#workbench">
          Try the workbench
          <Icon name="arrow" />
        </a>
        <a className="btn btn-outlined" href="https://github.com/dudenamedjune/junebug/blob/main/SPEC.md" rel="noopener">
          Read the spec
        </a>
      </div>
      <div className="hero-art rise" style={at(3)}>
        <div className="art-card">
          <div className="art-head">
            <span className="dots" aria-hidden="true">
              <i />
              <i />
              <i />
            </span>
            <span className="file">one core, every host</span>
          </div>
          <BoundaryDiagram id="bd-hero" variant="hero" selectedHost={selectedHost} />
        </div>
      </div>
    </div>
    <div className="wrap">
      <div className="hero-grid rise" style={at(5)}>
        <ul className="principles" aria-label="Language principles">
          <li>immutable values</li>
          <li>compiler-enforced purity</li>
          <li>one canonical sentence per idea</li>
          <li>effects at the edge</li>
        </ul>
        <div className="platforms" aria-label="Platform status">
          <span className="lab">Verified on runners</span>
          <div className="pl-row">
            <span className="pl ok">
              <Icon name="check" small />
              Linux native
            </span>
            <span className="pl ok">
              <Icon name="check" small />
              WASI (wasmtime)
            </span>
            <span className="pl ok">
              <Icon name="check" small />
              Headless Chrome
            </span>
          </div>
          <span className="lab">Emitted, ABI 1.0</span>
          <div className="pl-row">
            <span className="pl em">
              <Icon name="clock" small />
              swift
            </span>
            <span className="pl em">
              <Icon name="clock" small />
              kt
            </span>
            <span className="pl-note">Not yet run on macOS, Windows, iOS, or Android.</span>
          </div>
        </div>
      </div>
    </div>
  </section>
);
