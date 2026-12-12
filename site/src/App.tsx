import { useEffect, useState } from "react";
import { HostError, HostRole, HostTheme, type JbTheme } from "./host/host-theme";
import { loadDemoRuns, type DemoRun } from "./host/load-demos";

type DemoState = readonly DemoRun[] | "loading" | "failed";

const nextTheme = {
  light: "dark",
  dark: "light",
} as const satisfies Record<JbTheme, JbTheme>;

const themeLabel = {
  light: "Use dark theme",
  dark: "Use light theme",
} as const satisfies Record<JbTheme, string>;

const renderRuns = (runs: DemoState) => {
  if (runs === "loading") {
    return <HostRole role="body">Loading demos.</HostRole>;
  }
  if (runs === "failed") {
    return <HostError>The demos did not load.</HostError>;
  }
  return (
    <ul>
      {runs.map((run) => (
        <li key={run.id}>
          <HostRole role="body">{run.id}</HostRole>
          <p>status {run.status}</p>
          <pre>{run.stdout}</pre>
          {run.stderr === "" ? null : <HostError>{run.stderr}</HostError>}
        </li>
      ))}
    </ul>
  );
};

export const App = () => {
  const [theme, setTheme] = useState<JbTheme>("light");
  const [runs, setRuns] = useState<DemoState>("loading");
  useEffect(() => {
    const controller = new AbortController();
    loadDemoRuns(controller.signal).then(
      (loaded) => {
        if (controller.signal.aborted) {
          return;
        }
        setRuns(loaded);
      },
      () => {
        if (controller.signal.aborted) {
          return;
        }
        setRuns("failed");
      },
    );
    return () => {
      controller.abort();
    };
  }, []);
  return (
    <HostTheme theme={theme}>
      <header>
        <HostRole role="title">Junebug</HostRole>
        <button type="button" onClick={() => setTheme(nextTheme[theme])}>
          {themeLabel[theme]}
        </button>
      </header>
      {renderRuns(runs)}
    </HostTheme>
  );
};
