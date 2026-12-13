import { useLayoutEffect, useState, type CSSProperties, type RefObject } from "react";
import { useReducedMotion } from "../motion";

const STEP: Readonly<Record<string, number>> = { ArrowRight: 1, ArrowLeft: -1 };

export const useTabMotion = (
  listRef: RefObject<HTMLDivElement | null>,
  selected: string,
  attribute: string,
): CSSProperties => {
  const reduced = useReducedMotion();
  const [motion, setMotion] = useState({ x: 0, scale: 0 });
  useLayoutEffect(() => {
    const list = listRef.current;
    if (list === null) {
      return undefined;
    }
    const place = () => {
      const button = list.querySelector<HTMLElement>(`[${attribute}="${CSS.escape(selected)}"]`);
      if (button === null) {
        return;
      }
      setMotion({ x: button.offsetLeft, scale: button.offsetWidth / 100 });
    };
    place();
    const observer = new ResizeObserver(place);
    observer.observe(list);
    return () => observer.disconnect();
  }, [attribute, listRef, selected]);
  return {
    transform: `translateX(${motion.x}px) scaleX(${motion.scale})`,
    transition: reduced ? "none" : undefined,
  };
};

export const moveTab = <T extends string>(ids: readonly T[], current: T, key: string): T | null => {
  const step = STEP[key];
  if (step === undefined) {
    return null;
  }
  const index = ids.indexOf(current);
  const next = ids[(index + step + ids.length) % ids.length];
  return next ?? null;
};
