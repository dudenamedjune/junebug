import { createElement, useState } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { render } from "solid-js/web";
import { createStore } from "solid-js/store";
import { For } from "solid-js";
import h from "solid-js/h";

function makeRows(n) {
  const out = new Array(n);
  for (let i = 0; i < n; i++) out[i] = { id: i, label: "row " + i };
  return out;
}

function marked(root) {
  let count = 0;
  root.querySelectorAll("td").forEach((td) => {
    if (td.textContent.endsWith(" *")) count++;
  });
  return count;
}

function expectMarked(root, n) {
  const want = Math.floor((n - 1) / 10) + 1;
  const got = marked(root);
  if (got !== want) throw new Error(`marked ${got}, wanted ${want}`);
}

function fine(root, n) {
  root.replaceChildren();
  const tbody = document.createElement("tbody");
  const texts = new Array(n);
  const trs = new Array(n);
  const t0 = performance.now();
  for (let i = 0; i < n; i++) {
    const tr = document.createElement("tr");
    const td = document.createElement("td");
    td.textContent = "row " + i;
    tr.appendChild(td);
    tbody.appendChild(tr);
    texts[i] = td;
    trs[i] = tr;
  }
  const table = document.createElement("table");
  table.appendChild(tbody);
  root.appendChild(table);
  const create = performance.now() - t0;

  const u0 = performance.now();
  for (let i = 0; i < n; i += 10) texts[i].textContent = texts[i].textContent + " *";
  const update = performance.now() - u0;
  expectMarked(root, n);

  const other = Math.min(998, n - 1);
  const s0 = performance.now();
  tbody.insertBefore(trs[other], trs[1]);
  const swap = performance.now() - s0;

  const c0 = performance.now();
  tbody.replaceChildren();
  const clear = performance.now() - c0;
  root.replaceChildren();
  return { create, update, swap, clear };
}

function solidOnce(root, n) {
  root.replaceChildren();
  const host = document.createElement("div");
  root.appendChild(host);
  const [state, setState] = createStore({ rows: makeRows(n) });
  let dispose = () => {};
  const t0 = performance.now();
  dispose = render(() => h("table", h("tbody",
    h(For, {
      each: () => state.rows,
      children: (row) => h("tr", h("td", () => row.label)),
    }),
  )), host);
  const create = performance.now() - t0;
  if (host.querySelectorAll("tr").length !== n) throw new Error("solid create row count");

  const u0 = performance.now();
  for (let i = 0; i < n; i += 10) setState("rows", i, "label", state.rows[i].label + " *");
  const update = performance.now() - u0;
  expectMarked(host, n);

  const other = Math.min(998, n - 1);
  const s0 = performance.now();
  const first = state.rows[1];
  const second = state.rows[other];
  setState("rows", 1, second);
  setState("rows", other, first);
  const swap = performance.now() - s0;

  const c0 = performance.now();
  setState("rows", []);
  const clear = performance.now() - c0;
  if (host.querySelectorAll("tr").length !== 0) throw new Error("solid clear left rows");
  dispose();
  root.replaceChildren();
  return { create, update, swap, clear };
}

function Table({ rows }) {
  return createElement("table", null, createElement("tbody", null,
    rows.map((row) => createElement("tr", { key: row.id }, createElement("td", null, row.label)))));
}

function reactOnce(root, n) {
  root.replaceChildren();
  const host = document.createElement("div");
  root.appendChild(host);
  const reactRoot = createRoot(host);
  let setRows = () => {};
  function App() {
    const [rs, set] = useState(() => makeRows(n));
    setRows = set;
    return createElement(Table, { rows: rs });
  }
  const t0 = performance.now();
  flushSync(() => { reactRoot.render(createElement(App)); });
  const create = performance.now() - t0;
  if (host.querySelectorAll("tr").length !== n) throw new Error("react create row count");

  const u0 = performance.now();
  flushSync(() => {
    setRows((rs) => rs.map((row, i) => (i % 10 === 0 ? { ...row, label: row.label + " *" } : row)));
  });
  const update = performance.now() - u0;
  expectMarked(host, n);

  const other = Math.min(998, n - 1);
  const s0 = performance.now();
  flushSync(() => {
    setRows((rs) => {
      const next = rs.slice();
      const hold = next[1];
      next[1] = next[other];
      next[other] = hold;
      return next;
    });
  });
  const swap = performance.now() - s0;

  const c0 = performance.now();
  flushSync(() => { setRows([]); });
  const clear = performance.now() - c0;
  if (host.querySelectorAll("tr").length !== 0) throw new Error("react clear left rows");
  reactRoot.unmount();
  root.replaceChildren();
  return { create, update, swap, clear };
}

const OPS = {
  "junebug-fine": fine,
  solid: solidOnce,
  react: reactOnce,
};

function runSize(root, n, measured) {
  const out = {};
  for (const [name, fn] of Object.entries(OPS)) {
    fn(root, n);
    const samples = { create: [], update: [], swap: [], clear: [] };
    for (let i = 0; i < measured; i++) {
      const row = fn(root, n);
      for (const key of Object.keys(samples)) samples[key].push(row[key]);
    }
    out[name] = samples;
  }
  return out;
}

export function runBench() {
  const root = document.getElementById("root");
  return {
    "1000": runSize(root, 1000, 8),
    "10000": runSize(root, 10000, 8),
  };
}
