import { Component, type ReactNode, useEffect, useState } from "react";
import { view as viewDetail, start as startDetail, update as updateDetail, request, type DetailAction } from "./detail.ts";
import { view as viewJoin, start as startJoin, update as updateJoin, type JoinAction } from "./join.ts";
import { NodeView, type Emit } from "./NodeView.tsx";
import { view as viewSearch, start as startSearch, update as updateSearch, type SearchAction } from "./search.ts";
import { perform } from "./shelf.ts";
import { useScreen } from "./store.ts";

class CrashBoundary extends Component<{ children: ReactNode }, { message: string | null }> {
  state = { message: null as string | null };

  static getDerivedStateFromError(error: Error & { jb?: string }) {
    return { message: error.jb ?? error.message };
  }

  render() {
    if (this.state.message) return <pre role="alert">{this.state.message}</pre>;
    return this.props.children;
  }
}

function useHash(): string {
  const [hash, setHash] = useState(window.location.hash || "#join");
  useEffect(() => {
    const onHash = () => setHash(window.location.hash || "#join");
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);
  return hash;
}

function JoinScreen() {
  const [state, send] = useScreen<ReturnType<typeof startJoin>, JoinAction>({
    start: startJoin(),
    update: updateJoin,
    request: () => [],
    perform,
    toHost: () => ({ kind: "submitting" }),
  });
  const emit: Emit<JoinAction> = {
    pressing: send,
    typing: (field, value) => send({ kind: "typing", field, value }),
    switching: (field, value) => send({ kind: "switching", field, value }),
  };
  return <NodeView node={viewJoin(state)} emit={emit} />;
}

function SearchScreen() {
  const [state, send] = useScreen<ReturnType<typeof startSearch>, SearchAction>({
    start: startSearch(),
    update: updateSearch,
    request: () => [],
    perform,
    toHost: () => ({ kind: "opening", id: "" }),
  });
  const emit: Emit<SearchAction> = {
    pressing: send,
    typing: (field, value) => send({ kind: "typing", field, value }),
    switching: () => undefined,
  };
  return <NodeView node={viewSearch(state)} emit={emit} />;
}

function DetailScreen() {
  const fail = new URLSearchParams(window.location.search).get("fail") === "1";
  const [state, send] = useScreen<ReturnType<typeof startDetail>, DetailAction>({
    start: startDetail(fail ? "missing" : "river"),
    update: updateDetail,
    request,
    perform,
    toHost: (receipt) => ({ kind: "hearing", receipt }),
  });
  const emit: Emit<DetailAction> = {
    pressing: send,
    typing: () => undefined,
    switching: () => undefined,
  };
  return <NodeView node={viewDetail(state)} emit={emit} />;
}

export function App() {
  const hash = useHash();
  const screen = hash.startsWith("#search") ? "search" : hash.startsWith("#detail") ? "detail" : "join";
  return (
    <>
      <nav>
        <a href="#join">join</a>
        <a href="#search">search</a>
        <a href="#detail">detail</a>
      </nav>
      <CrashBoundary key={screen}>
        {screen === "join" ? <JoinScreen /> : null}
        {screen === "search" ? <SearchScreen /> : null}
        {screen === "detail" ? <DetailScreen /> : null}
      </CrashBoundary>
    </>
  );
}
