import "./zod-csp";
import { useEffect, useMemo, useRef, useState, type FormEvent, type MouseEvent } from "react";
import { Icon, LogoMark } from "../components/Icon";
import { followAppLink, go } from "../route";
import { useTheme } from "../theme";
import "./docs.css";
import { FALLBACK_ENTRIES } from "./facts";
import { DocIcon, type DocIconName } from "./icons";
import { canonicalHref, canonicalSearch, normalizeQuery, readRequest, readTheme, requestKey, type DocsRequest } from "./intent-url";
import { browserDeps, previewSession, streamQuery, type SessionSnapshot } from "./session";
import type { ClientFallbackReason } from "./wire";
import { WidgetView } from "./widgets";

const READY = "Answer ready. Checked against the Junebug repo.";

const searchOf = (href: string): string => {
  const index = href.indexOf("?");
  if (index < 0) {
    return "";
  }
  return href.slice(index);
};

const viewState = (snap: SessionSnapshot, request: DocsRequest): "idle" | "loading" | "streaming" | "rendered" | "static" | "fallback" => {
  if (snap.phase === "fallback") {
    return "fallback";
  }
  if (snap.phase === "ready" && request.kind === "intent") {
    return "static";
  }
  if (snap.phase === "ready") {
    return "rendered";
  }
  if (snap.phase === "idle") {
    return "idle";
  }
  if (snap.widgets.length === 0) {
    return "loading";
  }
  return "streaming";
};

const reasonToken = (reason: ClientFallbackReason | null): string => {
  if (reason === null) {
    return "";
  }
  if (reason === "rate-limited") {
    return "limit";
  }
  return "offline";
};

const DocsBar = () => {
  const { theme, toggleTheme } = useTheme();
  return (
    <header className="bar">
      <div className="wrap bar-in">
        <a className="logo" href="/" onClick={followAppLink}>
          <LogoMark />
          <span>junebug</span>
        </a>
        <a className="btn btn-text" href="/" onClick={followAppLink}>
          Back
        </a>
        <span className="spacer" />
        <button
          className="icon-btn theme-btn"
          type="button"
          data-theme-toggle
          aria-pressed={theme !== "light"}
          aria-label={theme === "dark" ? "Use light theme" : "Use dark theme"}
          onClick={toggleTheme}
        >
          <Icon name="sun" mark="ic-sun" />
          <Icon name="moon" mark="ic-moon" />
        </button>
      </div>
    </header>
  );
};

const Notice = ({ reason, onRetry }: { readonly reason: ClientFallbackReason; readonly onRetry: () => void }) => {
  if (reason === "rate-limited") {
    return (
      <div className="notice" data-tone="limit">
        <DocIcon name="clock" />
        <div>
          <h2 className="notice-title">Rate limit reached</h2>
          <p>This network has reached the live question limit for now. Showing the offline answer, checked against the repo at build time. Try again later.</p>
        </div>
        <div className="notice-actions">
          <a className="btn btn-outlined" href="#docs-intents">
            <DocIcon name="arrow" />
            <span>See starter questions</span>
          </a>
        </div>
      </div>
    );
  }
  return (
    <div className="notice" data-tone="offline">
      <DocIcon name="wifi" />
      <div>
        <h2 className="notice-title">Could not reach the live checker</h2>
        <p>Showing the offline answer, checked against the repo at build time.</p>
      </div>
      <div className="notice-actions">
        <button className="btn btn-outlined" type="button" onClick={onRetry}>
          <DocIcon name="refresh" />
          <span>Try again</span>
        </button>
      </div>
    </div>
  );
};

const statusIcon = (state: ReturnType<typeof viewState>): DocIconName | null => {
  if (state === "idle" || state === "fallback") {
    return null;
  }
  if (state === "rendered" || state === "static") {
    return "ok";
  }
  return "sync";
};

const IntentList = ({ onIntent }: { readonly onIntent: (event: MouseEvent<HTMLAnchorElement>) => void }) => (
  <section className="docs-intents" id="docs-intents" aria-labelledby="docs-intents-label">
    <p className="docs-intents-label" id="docs-intents-label">
      Start with a question
    </p>
    <ul className="chips">
      {FALLBACK_ENTRIES.slice(0, 5).map((entry) => (
        <li key={entry.id}>
          <a className="chip" href={`/docs?intent=${entry.id}`} data-intent={entry.id} onClick={onIntent}>
            {entry.prompt}
          </a>
        </li>
      ))}
    </ul>
    <details className="docs-more">
      <summary className="chip">
        5 more questions
        <DocIcon name="expand" />
      </summary>
      <ul className="chips">
        {FALLBACK_ENTRIES.slice(5).map((entry) => (
          <li key={entry.id}>
            <a className="chip" href={`/docs?intent=${entry.id}`} data-intent={entry.id} onClick={onIntent}>
              {entry.prompt}
            </a>
          </li>
        ))}
      </ul>
    </details>
  </section>
);

const DocsView = ({
  draft,
  request,
  snap,
  onDraft,
  onSearch,
  onIntent,
  onRetry,
}: {
  readonly draft: string;
  readonly request: DocsRequest;
  readonly snap: SessionSnapshot;
  readonly onDraft: (value: string) => void;
  readonly onSearch: (event: FormEvent<HTMLFormElement>) => void;
  readonly onIntent: (event: MouseEvent<HTMLAnchorElement>) => void;
  readonly onRetry: () => void;
}) => {
  const state = viewState(snap, request);
  const icon = statusIcon(state);
  return (
    <div className="docs">
      <a className="skip" href="#main">
        Skip to content
      </a>
      <DocsBar />
      <main id="main" className="wrap docs-wrap docs-main">
        <div className="docs-head">
          <h1 className="docs-h1" id="docs-h1">
            Junebug docs
          </h1>
        </div>
        <form className="docs-ask" role="search" action="/docs" method="get" onSubmit={onSearch}>
          <div className="docs-ask-row">
            <div className="tf">
              <input
                className="tf-input"
                id="docs-q"
                name="q"
                type="text"
                maxLength={200}
                autoComplete="off"
                placeholder=" "
                aria-describedby="docs-q-help"
                value={draft}
                onChange={(event) => onDraft(event.target.value)}
              />
              <label className="tf-label" htmlFor="docs-q">
                Ask about Junebug
              </label>
            </div>
            <button className="btn btn-filled" type="submit">
              <span>Ask</span>
              <DocIcon name="arrow" />
            </button>
            <p className="tf-help docs-ask-help" id="docs-q-help">
              Questions are public in the page URL. Do not include personal information.
            </p>
          </div>
        </form>
        <div className="docs-stage">
          <section
            className="docs-answer"
            aria-labelledby="docs-h1"
            data-state={state}
            data-attempt={snap.attempt === 2 ? "2" : undefined}
            data-reason={reasonToken(snap.reason) || undefined}
          >
            <p id="docs-status" className="docs-status" role="status" aria-live="polite" aria-atomic="true" tabIndex={-1} data-docs-status>
              {icon === null ? null : <DocIcon name={icon} />}
              <span>{snap.live}</span>
            </p>
            <div className="docs-progress" aria-hidden="true" />
            {snap.reason === null ? null : <Notice reason={snap.reason} onRetry={onRetry} />}
            <div className="docs-widgets" aria-busy={state === "loading" || state === "streaming"}>
              {state === "loading" ? (
                <div className="widget card skel-card" aria-hidden="true">
                  <div className="skel w-30" />
                  <div className="skel w-90" />
                  <div className="skel w-70" />
                  <div className="skel w-55" />
                </div>
              ) : null}
              {snap.widgets.map((widget) => (
                <WidgetView key={`${widget.kind}-${widget.id}`} widget={widget} />
              ))}
            </div>
            {snap.live === READY ? <p className="docs-grounded">Checked against the Junebug repo.</p> : null}
          </section>
          <IntentList onIntent={onIntent} />
        </div>
      </main>
    </div>
  );
};

const initialDraft = (request: DocsRequest): string => {
  if (request.kind === "query") {
    return request.text;
  }
  return "";
};

export const DocsPage = () => {
  const [search, setSearch] = useState(() => window.location.search);
  const request = useMemo(() => readRequest(search), [search]);
  const [snap, setSnap] = useState<SessionSnapshot>(() => previewSession(request));
  const [draft, setDraft] = useState(() => initialDraft(request));
  const [nonce, setNonce] = useState(0);
  const focusStatus = useRef(false);
  const scrollY = useRef(0);
  useEffect(() => {
    const onScroll = (): void => {
      scrollY.current = window.scrollY;
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);
  useEffect(() => {
    const sync = (): void => {
      setSearch(window.location.search);
    };
    window.addEventListener("popstate", sync);
    return () => window.removeEventListener("popstate", sync);
  }, []);
  useEffect(() => {
    const href = canonicalHref(search);
    if (`${window.location.pathname}${window.location.search}` === href) {
      return;
    }
    window.history.replaceState(null, "", href);
    setSearch(searchOf(href));
  }, [search]);
  useEffect(() => {
    if (request.kind === "query") {
      setDraft(request.text);
    }
  }, [request]);
  useEffect(() => {
    if (request.kind !== "query") {
      return undefined;
    }
    const controller = new AbortController();
    void streamQuery(request.text, browserDeps(controller.signal), setSnap);
    return () => controller.abort();
  }, [request, nonce]);
  useEffect(() => {
    if (!focusStatus.current) {
      return;
    }
    focusStatus.current = false;
    document.getElementById("docs-status")?.focus();
  }, [request]);
  const shown = snap.key === requestKey(request) ? snap : previewSession(request);
  useEffect(() => {
    if (shown.attempt !== 2 || shown.widgets.length !== 0 || shown.phase !== "streaming") {
      return;
    }
    window.scrollTo(0, scrollY.current);
  }, [shown.attempt, shown.widgets.length, shown.phase]);
  const onSearch = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    const text = normalizeQuery(draft);
    const theme = readTheme(window.location.search);
    const next = text === null ? { kind: "none" as const } : { kind: "query" as const, text };
    go(`/docs${canonicalSearch(next, theme)}`);
  };
  const onIntent = (event: MouseEvent<HTMLAnchorElement>): void => {
    focusStatus.current = true;
    followAppLink(event);
  };
  return (
    <DocsView
      draft={draft}
      request={request}
      snap={shown}
      onDraft={setDraft}
      onSearch={onSearch}
      onIntent={onIntent}
      onRetry={() => setNonce((value) => value + 1)}
    />
  );
};
