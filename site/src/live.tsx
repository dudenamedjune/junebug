import { createContext, useCallback, useContext, useState, type ReactNode } from "react";

const LiveContext = createContext<(text: string) => void>(() => undefined);

export const LiveProvider = ({ children }: { readonly children: ReactNode }) => {
  const [text, setText] = useState("");
  const say = useCallback((next: string) => {
    setText("");
    window.requestAnimationFrame(() => setText(next));
  }, []);
  return (
    <LiveContext.Provider value={say}>
      {children}
      <p id="live" className="sr-only" role="status" aria-live="polite">
        {text}
      </p>
    </LiveContext.Provider>
  );
};

export const useLive = (): ((text: string) => void) => useContext(LiveContext);
