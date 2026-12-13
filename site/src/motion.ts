import { useEffect, useState } from "react";

const QUERY = "(prefers-reduced-motion: reduce)";

export const prefersReducedMotion = (): boolean => {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia(QUERY).matches;
};

export const useReducedMotion = (): boolean => {
  const [reduced, setReduced] = useState(false);
  useEffect(() => {
    const query = window.matchMedia(QUERY);
    const onChange = () => setReduced(query.matches);
    setReduced(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);
  return reduced;
};

export const pulseComet = (comet: Element | null, delay: number, reduced: boolean): void => {
  if (!(comet instanceof HTMLElement) || reduced) {
    return;
  }
  comet.animate(
    [
      { transform: "translateX(-100%)", opacity: 0 },
      { opacity: 1, offset: 0.25 },
      { opacity: 1, offset: 0.8 },
      { transform: "translateX(100%)", opacity: 0 },
    ],
    { duration: 620, delay, easing: "cubic-bezier(0.4, 0, 0.2, 1)", fill: "none" },
  );
};

export const cascadeComets = (root: ParentNode, reduced: boolean): void => {
  if (reduced) {
    return;
  }
  pulseComet(root.querySelector('[data-trk="core"] .comet'), 0, reduced);
  [...root.querySelectorAll('[data-trk]:not([data-trk="core"]) .comet')].forEach((comet, index) => {
    pulseComet(comet, 420 + index * 90, reduced);
  });
};
