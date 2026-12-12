import { useEffect, useRef } from "react";
import type { HostId } from "../data/adapters";
import { DIAGRAM_HOSTS, DIAGRAM_LABEL } from "../data/diagram";
import { cascadeComets, prefersReducedMotion, pulseComet } from "../motion";
import { cell } from "../host/cell";

const hostClass = (tone: "ok" | "em", selected: boolean): string => {
  const toneClass = tone === "ok" ? "bd-host ok" : "bd-host em";
  const selectedClass = selected ? " sel" : "";
  return `${toneClass}${selectedClass}`;
};

const ConnectorLines = () => (
  <svg className="bd-lines" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
    <line x1="34" y1="50" x2="42" y2="50" />
    <line x1="46" y1="10" x2="54" y2="10" />
    <line x1="46" y1="30" x2="54" y2="30" />
    <line x1="46" y1="50" x2="54" y2="50" />
    <line className="em" x1="46" y1="70" x2="54" y2="70" />
    <line className="em" x1="46" y1="90" x2="54" y2="90" />
  </svg>
);

export const BoundaryDiagram = ({
  id,
  variant,
  selectedHost,
}: {
  readonly id: string;
  readonly variant: "hero" | "adapters";
  readonly selectedHost: HostId;
}) => {
  const ref = useRef<HTMLDivElement>(null);
  const previous = useRef(cell(selectedHost));

  useEffect(() => {
    const node = ref.current;
    if (node === null || variant !== "hero") {
      return undefined;
    }
    const timer = window.setTimeout(() => cascadeComets(node, prefersReducedMotion()), 900);
    return () => window.clearTimeout(timer);
  }, [variant]);

  useEffect(() => {
    const node = ref.current;
    if (node === null || variant !== "adapters") {
      return undefined;
    }
    if (prefersReducedMotion()) {
      return undefined;
    }
    const observer = new IntersectionObserver((entries) => {
      const visible = entries.some((entry) => entry.isIntersecting);
      if (!visible) {
        return;
      }
      cascadeComets(node, prefersReducedMotion());
      observer.disconnect();
    }, { threshold: 0.5 });
    observer.observe(node);
    return () => observer.disconnect();
  }, [variant]);

  useEffect(() => {
    const node = ref.current;
    const prior = previous.current.read();
    previous.current.put(selectedHost);
    if (node === null || variant !== "adapters" || prior === selectedHost) {
      return;
    }
    pulseComet(node.querySelector('[data-trk="core"] .comet'), 0, prefersReducedMotion());
    pulseComet(node.querySelector(`[data-trk="${selectedHost}"] .comet`), 260, prefersReducedMotion());
  }, [selectedHost, variant]);

  return (
    <div className="bd" data-bd={variant} id={id} ref={ref} role="img" aria-label={DIAGRAM_LABEL}>
      <ConnectorLines />
      <div className="bd-core" aria-hidden="true">
        <b>pure core</b>
        <span>main.jb</span>
        <span>types, state, rules</span>
      </div>
      <div className="bd-abi" aria-hidden="true">
        <span>ABI 1.0</span>
      </div>
      {DIAGRAM_HOSTS.map((host) => (
        <div
          className={hostClass(host.tone, selectedHost === host.id)}
          data-bd-host={host.id}
          key={host.id}
          style={{ gridRow: host.row }}
          aria-hidden="true"
        >
          <b>{host.id}</b>
          <small>{host.detail}</small>
        </div>
      ))}
      <span className="bd-trk" data-trk="core" style={{ left: "34%", width: "8%", top: "50%" }} aria-hidden="true">
        <span className="comet" />
      </span>
      {DIAGRAM_HOSTS.map((host) => (
        <span
          className="bd-trk"
          data-trk={host.id}
          key={`${host.id}-track`}
          style={{ left: "46%", width: "8%", top: host.top }}
          aria-hidden="true"
        >
          <span className="comet" />
        </span>
      ))}
    </div>
  );
};
