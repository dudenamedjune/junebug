import { useEffect, useRef, useState } from "react";
import type { Effect, Receipt } from "./node.ts";
import { freshEffects, sameEffect } from "./shelf.ts";

export function useScreen<S, A>(options: {
  start: S;
  update: (state: S, action: A) => S;
  request: (state: S) => Effect[];
  perform: (effect: Effect) => Promise<Receipt>;
  toHost: (receipt: Receipt) => A;
}): [S, (action: A) => void] {
  const [state, setState] = useState(options.start);
  const stateRef = useRef(state);
  stateRef.current = state;
  const previous = useRef<Effect[]>([]);
  const optionsRef = useRef(options);
  optionsRef.current = options;

  function send(action: A) {
    setState((current) => optionsRef.current.update(current, action));
  }

  useEffect(() => {
    const current = optionsRef.current;
    const wanted = current.request(stateRef.current);
    const starting = freshEffects(previous.current, wanted);
    previous.current = wanted;
    let cancelled = false;
    for (const effect of starting) {
      current.perform(effect).then((receipt) => {
        if (cancelled) return;
        const still = current.request(stateRef.current).some((item) => sameEffect(item, effect));
        if (!still) return;
        send(current.toHost(receipt));
      });
    }
    return () => {
      cancelled = true;
    };
  }, [state]);

  return [state, send];
}
