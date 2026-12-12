import { useEffect, useState } from "react";
import { useLive } from "../live";

export const CopyButton = ({ text }: { readonly text: string }) => {
  const say = useLive();
  const [done, setDone] = useState(false);
  const [timer, setTimer] = useState<number | null>(null);
  useEffect(() => {
    if (timer === null) {
      return undefined;
    }
    return () => window.clearTimeout(timer);
  }, [timer]);
  const onCopy = () => {
    const clipboard = navigator.clipboard;
    if (clipboard === undefined) {
      setDone(false);
      say("Copy failed");
      return;
    }
    if (timer !== null) {
      window.clearTimeout(timer);
    }
    clipboard.writeText(text).then(
      () => {
        setDone(true);
        say(`Copied ${text}`);
        setTimer(window.setTimeout(() => setDone(false), 1600));
      },
      () => {
        setDone(false);
        setTimer(null);
        say("Copy failed");
      },
    );
  };
  return (
    <button className={done ? "copy done" : "copy"} type="button" aria-label="Copy command" onClick={onCopy}>
      <svg className="c-copy" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M16 1H4c-1.1 0-2 .9-2 2v14h2V3h12V1zm3 4H8c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h11c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2zm0 16H8V7h11v14z" />
      </svg>
      <svg className="c-check" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z" />
      </svg>
    </button>
  );
};
