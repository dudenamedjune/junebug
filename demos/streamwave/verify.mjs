#!/usr/bin/env node
/**
 * Streamwave end-to-end verification (Node 22 ESM, no dependencies).
 *
 * Run from the repo root:
 *   node demos/streamwave/verify.mjs
 *
 * It starts the real Node backend on an ephemeral port (letting the server
 * build the junebug guest wasm when it is missing), checks the HTTP surface,
 * then mounts demos/streamwave/web/streamwave.wasm in the federated web host
 * adapter with a world backed by the live server's KV endpoints. The guest is
 * driven through its actions and checked through its published state
 * snapshots, effects, persistence, and snapshot restore.
 */
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { capabilityBag, decodeState, mount } from "../../hosts/web/host.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const serverPath = join(here, "server.mjs");
const guestPath = join(here, "guest", "streamwave.jb");
const wasmPath = join(here, "web", "streamwave.wasm");
const bindingsPath = join(here, "web", "streamwave.bindings.ts");

const EXPECTED_IDS = [
  "midnight-orbit",
  "paper-lanterns",
  "glass-tide",
  "the-last-arcade",
  "signal-fires",
  "brass-and-ivory",
  "slow-mornings",
  "deep-current",
  "neon-harbor",
  "orchard-of-stars",
  "quiet-engines",
  "salt-and-static",
];

const EXPECTED_ACTIONS = [
  "catalogLoaded",
  "catalogFailed",
  "openHome",
  "openSearch",
  "openMyList",
  "openDetail",
  "closeDetail",
  "search",
  "play",
  "pause",
  "resume",
  "stop",
  "tick",
  "toggleMyList",
  "renameProfile",
  "hearing",
];

const TITLE_FIELDS = [
  "id",
  "title",
  "year",
  "rating",
  "duration",
  "genres",
  "description",
  "shelf",
  "hero",
];

let passed = 0;

function pass(label) {
  passed += 1;
  console.log("PASS " + label);
}

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function eq(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(label + ": expected " + JSON.stringify(expected) + ", got " + JSON.stringify(actual));
  }
}

function deepEq(actual, expected, label) {
  const a = JSON.stringify(actual);
  const b = JSON.stringify(expected);
  if (a !== b) {
    throw new Error(label + ": expected " + b + ", got " + a);
  }
}

function isPlainObject(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function isNonEmptyText(value) {
  return typeof value === "string" && value.trim().length > 0;
}

function sleep(ms) {
  return new Promise(function (resolve) {
    setTimeout(resolve, ms);
  });
}

async function waitFor(label, predicate, timeoutMs) {
  const limit = timeoutMs === undefined ? 4000 : timeoutMs;
  const deadline = Date.now() + limit;
  let lastError = null;
  for (;;) {
    let value = false;
    try {
      value = await predicate();
    } catch (err) {
      lastError = err;
    }
    if (value) {
      return value;
    }
    if (Date.now() > deadline) {
      let detail = "";
      if (lastError) {
        detail = " (last error: " + String(lastError.message || lastError) + ")";
      }
      throw new Error("timed out after " + limit + "ms waiting for " + label + detail);
    }
    await sleep(25);
  }
}

function kvPath(key) {
  return "/api/kv/" + encodeURIComponent(key);
}

async function main() {
  for (const item of [
    ["server", serverPath],
    ["guest", guestPath],
  ]) {
    if (!existsSync(item[1])) {
      throw new Error(
        "missing " + item[0] + " at " + item[1] +
        " (the Streamwave server/guest worker has not landed yet)",
      );
    }
  }

  const serverModule = await import(pathToFileURL(serverPath).href);
  const startServer = serverModule.startServer;
  if (typeof startServer !== "function") {
    throw new Error("demos/streamwave/server.mjs does not export startServer()");
  }

  let server = null;
  try {
    server = await startServer({ port: 0 });
    assert(server && typeof server === "object", "startServer() did not return a handle");
    assert(typeof server.url === "string" && server.url.length > 0, "server handle is missing url");
    assert(typeof server.close === "function", "server handle is missing close()");
    const base = server.url.replace(/\/+$/, "");

    await checkHttp(base);
    await checkGuest(base);
    checkOptionalBindings();
  } finally {
    if (server && typeof server.close === "function") {
      await server.close();
    }
  }
}

async function checkHttp(base) {
  async function request(path, init) {
    const response = await fetch(base + path, init);
    const text = await response.text();
    return { response: response, text: text };
  }

  let catalogTitles = null;

  await (async function health() {
    const r = await request("/api/health");
    eq(r.response.status, 200, "GET /api/health status");
    let body = null;
    try {
      body = JSON.parse(r.text);
    } catch (err) {
      throw new Error("GET /api/health did not return JSON: " + r.text.slice(0, 120));
    }
    eq(body.ok, true, "GET /api/health ok");
    pass("http GET /api/health -> {ok:true}");
  })();

  await (async function catalog() {
    const r = await request("/api/catalog");
    eq(r.response.status, 200, "GET /api/catalog status");
    let body = null;
    try {
      body = JSON.parse(r.text);
    } catch (err) {
      throw new Error("GET /api/catalog did not return JSON: " + r.text.slice(0, 120));
    }
    assert(Array.isArray(body.titles), "GET /api/catalog titles is not an array");
    eq(body.titles.length, 12, "GET /api/catalog title count");
    const seen = new Set();
    const shelves = new Set();
    const heroes = [];
    for (let i = 0; i < body.titles.length; i++) {
      const title = body.titles[i];
      const where = "catalog[" + i + "]";
      assert(isPlainObject(title), where + " is not an object");
      for (const field of TITLE_FIELDS) {
        assert(Object.prototype.hasOwnProperty.call(title, field), where + " is missing " + field);
      }
      for (const field of ["id", "title", "rating", "duration", "description", "shelf"]) {
        assert(isNonEmptyText(title[field]), where + "." + field + " must be non-empty text");
      }
      assert(
        typeof title.year === "number" && Number.isInteger(title.year) && title.year >= 1900 && title.year <= 2100,
        where + ".year must be an integer year, got " + JSON.stringify(title.year),
      );
      assert(Array.isArray(title.genres) && title.genres.length > 0, where + ".genres must be a non-empty list");
      for (const genre of title.genres) {
        assert(isNonEmptyText(genre), where + ".genres entries must be non-empty text");
      }
      eq(typeof title.hero, "boolean", where + ".hero type");
      assert(!seen.has(title.id), "duplicate catalog id " + title.id);
      seen.add(title.id);
      shelves.add(title.shelf);
      if (title.hero) {
        heroes.push(title.id);
      }
    }
    for (const id of EXPECTED_IDS) {
      assert(seen.has(id), "catalog is missing expected title " + JSON.stringify(id));
    }
    for (const id of seen) {
      assert(EXPECTED_IDS.includes(id), "catalog has unexpected title " + JSON.stringify(id));
    }
    assert(heroes.length >= 1, "catalog has no hero title");
    assert(heroes.includes("midnight-orbit"), "catalog hero titles must include midnight-orbit, got " + JSON.stringify(heroes));
    assert(shelves.size >= 2, "catalog should span at least two shelves, got " + JSON.stringify(Array.from(shelves)));
    catalogTitles = body.titles;
    pass(
      "http GET /api/catalog -> 12 titles, hero=" + heroes.join(",") +
      ", shelves=" + Array.from(shelves).join(" | "),
    );
  })();

  await (async function kv() {
    const profile = await request(kvPath("streamwave/profile"));
    eq(profile.response.status, 200, "GET seeded profile status");
    eq(profile.text, "Guest", "seeded streamwave/profile");

    const myList = await request(kvPath("streamwave/my-list"));
    eq(myList.response.status, 200, "GET seeded my-list status");
    eq(myList.text, "midnight-orbit,paper-lanterns", "seeded streamwave/my-list");

    const probeKey = "streamwave/verify-probe";
    const probeValue = "probe-" + Date.now();
    const put = await request(kvPath(probeKey), {
      method: "PUT",
      headers: { "content-type": "text/plain" },
      body: probeValue,
    });
    assert(put.response.status >= 200 && put.response.status < 300, "PUT test key status " + put.response.status);
    const got = await request(kvPath(probeKey));
    eq(got.response.status, 200, "GET test key status");
    eq(got.text, probeValue, "GET test key round trip");

    const missing = await request(kvPath("streamwave/not-a-real-key"));
    eq(missing.response.status, 404, "GET missing KV key status");

    const unknown = await request("/api/nope");
    eq(unknown.response.status, 404, "GET /api/nope status");
    pass("http KV seeded profile='Guest', my-list='midnight-orbit,paper-lanterns', PUT/GET round trip, 404s");
  })();

  await (async function statics() {
    const index = await request("/");
    eq(index.response.status, 200, "GET / status");
    assert(
      String(index.response.headers.get("content-type") || "").includes("text/html"),
      "GET / content-type is not HTML: " + index.response.headers.get("content-type"),
    );
    assert(index.text.includes("Streamwave"), "GET / HTML does not contain \"Streamwave\"");

    const wasmResponse = await fetch(base + "/app/streamwave.wasm");
    const wasmBody = new Uint8Array(await wasmResponse.arrayBuffer());
    eq(wasmResponse.status, 200, "GET /app/streamwave.wasm status");
    const wasmType = String(wasmResponse.headers.get("content-type") || "");
    assert(wasmType.toLowerCase().includes("wasm"), "wasm content-type is not application/wasm: " + wasmType);
    assert(wasmBody.length > 8, "served wasm is too small (" + wasmBody.length + " bytes)");
    assert(
      wasmBody[0] === 0x00 && wasmBody[1] === 0x61 && wasmBody[2] === 0x73 && wasmBody[3] === 0x6d,
      "served wasm does not start with \\0asm",
    );

    const vendor = await request("/vendor/host.mjs");
    eq(vendor.response.status, 200, "GET /vendor/host.mjs status");
    assert(vendor.text.includes("mount"), "GET /vendor/host.mjs does not look like the web host adapter");

    assert(existsSync(wasmPath), "web/streamwave.wasm was not built at " + wasmPath);
    assert(existsSync(join(here, "web", "index.html")), "web/index.html is missing");
    pass("http GET / HTML contains Streamwave, /app/streamwave.wasm is wasm with \\0asm magic, /vendor/host.mjs 200");
  })();

  assert(catalogTitles !== null, "catalog was not loaded");
}

async function checkGuest(base) {
  const wasmBytes = readFileSync(wasmPath);
  assert(wasmBytes.length > 8, "web/streamwave.wasm is empty or too small");
  assert(
    wasmBytes[0] === 0x00 && wasmBytes[1] === 0x61 && wasmBytes[2] === 0x73 && wasmBytes[3] === 0x6d,
    "web/streamwave.wasm does not start with \\0asm",
  );

  const loadLog = [];
  const saveLog = [];

  const world = {
    load: async function (key) {
      const k = String(key);
      loadLog.push(k);
      const response = await fetch(base + kvPath(k));
      const text = await response.text();
      if (!response.ok) {
        throw new Error("KV load " + k + " failed with " + response.status);
      }
      return text;
    },
    save: async function (key, value) {
      const k = String(key);
      const v = String(value);
      saveLog.push({ key: k, value: v });
      const response = await fetch(base + kvPath(k), {
        method: "PUT",
        headers: { "content-type": "text/plain" },
        body: v,
      });
      if (!response.ok) {
        throw new Error("KV save " + k + " failed with " + response.status);
      }
      return "";
    },
  };

  const bag = capabilityBag(world);
  const snapshots = [];
  const adapterSnapshot = bag.store.snapshot;
  bag.store.snapshot = function (payload) {
    adapterSnapshot.call(bag.store, payload);
    snapshots.push(decodeState(payload));
  };

  const session = mount(new Uint8Array(wasmBytes), null, { bag });
  const latest = function () {
    return snapshots.length > 0 ? snapshots[snapshots.length - 1] : null;
  };

  async function backendText(key) {
    const response = await fetch(base + kvPath(key));
    const text = await response.text();
    assert(response.ok, "GET " + key + " failed with " + response.status);
    return text;
  }

  async function settle(quietMs, timeoutMs) {
    const quiet = quietMs === undefined ? 160 : quietMs;
    const limit = timeoutMs === undefined ? 4000 : timeoutMs;
    const deadline = Date.now() + limit;
    let last = bag.state.receipts.length;
    let quietSince = Date.now();
    while (Date.now() < deadline) {
      await sleep(25);
      const current = bag.state.receipts.length;
      if (current !== last) {
        last = current;
        quietSince = Date.now();
        continue;
      }
      if (Date.now() - quietSince >= quiet) {
        return;
      }
    }
    throw new Error("effects did not settle within " + limit + "ms");
  }

  await (async function entry() {
    eq(session.status, 0, "guest entry status (stderr: " + JSON.stringify(session.stderr) + ")");
    eq(session.stderr, "", "guest stderr after entry");
    assert(Array.isArray(session.states) && session.states.length >= 1, "guest emitted no state snapshot on entry");
    eq(session.states.length, snapshots.length, "captured snapshot count matches session.states");
    assert(session.contract !== null && isPlainObject(session.contract), "guest did not publish a schema contract");
    const names = session.contract.actions.map(function (a) { return a.name; });
    for (const action of EXPECTED_ACTIONS) {
      assert(names.includes(action), "guest schema is missing action " + JSON.stringify(action));
    }
    pass("guest entry status 0, schema published with " + names.length + " actions");
  })();

  await (async function initialState() {
    const initial = snapshots[0];
    assert(isPlainObject(initial), "first state snapshot is not an object");
    eq(initial.loading, true, "initial loading");
    assert(Array.isArray(initial.catalog), "initial catalog is not a list");
    eq(initial.catalog.length, 0, "initial catalog length");
    eq(initial.route, "home", "initial route");
    eq(initial.query, "", "initial query");
    eq(initial.selected, "noneSelected", "initial selected");
    eq(initial.playback, "idle", "initial playback");
    assert(Array.isArray(initial.myList), "initial myList is not a list");
    assert(isPlainObject(initial.progress), "initial progress is not an object");
    eq(typeof initial.profile, "string", "initial profile type");
    assert(initial.profile === "" || initial.profile === "Guest", "initial profile should be empty or Guest, got " + JSON.stringify(initial.profile));
    eq(typeof initial.profileLoaded, "boolean", "initial profileLoaded type");
    eq(typeof initial.myListLoaded, "boolean", "initial myListLoaded type");
    eq(typeof initial.saveProfile, "boolean", "initial saveProfile type");
    eq(typeof initial.saveMyList, "boolean", "initial saveMyList type");
    eq(typeof initial.error, "string", "initial error type");
    pass("guest initial state: loading=true, catalog=[], route=home, playback=idle, selected=noneSelected");
  })();

  await (async function initialLoads() {
    await waitFor("initial KV loads (profileLoaded && myListLoaded)", function () {
      const state = latest();
      return state && state.profileLoaded === true && state.myListLoaded === true;
    });
    const state = latest();
    eq(state.profile, "Guest", "loaded profile");
    assert(Array.isArray(state.myList), "loaded myList is not a list");
    assert(state.myList.includes("midnight-orbit"), "loaded myList is missing midnight-orbit: " + JSON.stringify(state.myList));
    assert(state.myList.includes("paper-lanterns"), "loaded myList is missing paper-lanterns: " + JSON.stringify(state.myList));
    eq(state.myList.length, 2, "loaded myList length");
    assert(loadLog.length >= 2, "expected at least two KV load effects, saw " + JSON.stringify(loadLog));
    eq(loadLog[0], "streamwave/profile", "first KV load key");
    eq(loadLog[1], "streamwave/my-list", "second KV load key");
    pass("guest initial effects loaded streamwave/profile then streamwave/my-list: profile=Guest, myList=[midnight-orbit,paper-lanterns]");
  })();

  await (async function catalog() {
    const response = await fetch(base + "/api/catalog");
    const body = await response.json();
    assert(Array.isArray(body.titles) && body.titles.length === 12, "backend catalog is not 12 titles");
    session.sendAction("catalogLoaded", { titles: body.titles });
    const state = latest();
    eq(state.catalog.length, 12, "catalog length after catalogLoaded");
    eq(state.loading, false, "loading after catalogLoaded");
    eq(state.error, "", "error after catalogLoaded");
    deepEq(
      state.catalog.map(function (t) { return t.id; }),
      body.titles.map(function (t) { return t.id; }),
      "catalog ids match backend order",
    );
    const first = state.catalog[0];
    for (const field of TITLE_FIELDS) {
      assert(Object.prototype.hasOwnProperty.call(first, field), "state catalog title missing " + field);
    }
    pass("guest catalogLoaded payload action -> catalog has 12 titles, loading=false");
  })();

  await (async function search() {
    session.sendAction("openSearch");
    eq(latest().route, "search", "route after openSearch");
    session.sendAction("search", { query: "glass" });
    eq(latest().query, "glass", "query after search payload action");
    eq(latest().route, "search", "route after search");
    session.sendAction("search", { query: "" });
    eq(latest().query, "", "query after clearing search");
    session.sendAction("openHome");
    eq(latest().route, "home", "route after openHome");
    pass("guest openSearch / search{query} / openHome");
  })();

  await (async function myListRouteAndDetail() {
    session.sendAction("openMyList");
    eq(latest().route, "myList", "route after openMyList");
    session.sendAction("openDetail", { id: "glass-tide" });
    deepEq(latest().selected, { selected: { id: "glass-tide" } }, "selected wire shape after openDetail");
    session.sendAction("closeDetail");
    eq(latest().selected, "noneSelected", "selected after closeDetail");
    pass("guest openMyList, openDetail{id} -> {selected:{id:'glass-tide'}}, closeDetail -> noneSelected");
  })();

  await (async function playback() {
    session.sendAction("play", { id: "glass-tide" });
    deepEq(latest().playback, { playing: { id: "glass-tide" } }, "playback after play");
    session.sendAction("pause");
    deepEq(latest().playback, { paused: { id: "glass-tide" } }, "playback after pause");
    session.sendAction("resume");
    deepEq(latest().playback, { playing: { id: "glass-tide" } }, "playback after resume");
    const before = latest().progress["glass-tide"];
    const beforeValue = typeof before === "number" ? before : 0;
    session.sendAction("tick", { id: "glass-tide", seconds: 12 });
    const after = latest().progress["glass-tide"];
    assert(
      typeof after === "number" && Number.isInteger(after) && after === beforeValue + 12,
      "tick{id,seconds:12} should advance progress by 12 (before=" + JSON.stringify(before) + ", after=" + JSON.stringify(after) + ")",
    );
    session.sendAction("stop");
    eq(latest().playback, "idle", "playback after stop");
    pass("guest play -> {playing}, pause -> {paused}, resume -> {playing}, tick +12s progress, stop -> idle");
  })();

  let restoreBytes = null;
  let restoreState = null;

  await (async function snapshotForRestore() {
    await settle(60);
    eq(snapshots.length, session.states.length, "snapshot and state log lengths align before restore snapshot");
    const index = snapshots.length - 1;
    restoreBytes = session.states[index].slice();
    restoreState = JSON.parse(JSON.stringify(snapshots[index]));
    eq(restoreState.profile, "Guest", "restore baseline profile");
    assert(restoreState.myList.includes("midnight-orbit"), "restore baseline myList includes midnight-orbit");
    pass("captured restore baseline snapshot at " + restoreBytes.length + " bytes");
  })();

  await (async function renameProfile() {
    session.sendAction("renameProfile", { name: "June" });
    eq(latest().profile, "June", "profile right after renameProfile");
    eq(latest().saveProfile, true, "saveProfile right after renameProfile");
    await waitFor("profile persisted as June and saveProfile cleared", async function () {
      const state = latest();
      if (state.saveProfile !== false || state.profile !== "June") {
        return false;
      }
      return (await backendText("streamwave/profile")) === "June";
    });
    eq(latest().profile, "June", "profile after save receipt");
    eq(latest().saveProfile, false, "saveProfile after save receipt");
    eq(await backendText("streamwave/profile"), "June", "backend streamwave/profile after rename");
    assert(
      saveLog.some(function (entry) { return entry.key === "streamwave/profile" && entry.value === "June"; }),
      "no save effect wrote streamwave/profile='June'",
    );
    pass("guest renameProfile 'June' -> save effect -> backend KV profile='June', saveProfile=false");
  })();

  await (async function toggleMyList() {
    session.sendAction("toggleMyList", { id: "glass-tide" });
    assert(latest().myList.includes("glass-tide"), "myList should include glass-tide after toggleMyList");
    eq(latest().saveMyList, true, "saveMyList right after adding glass-tide");
    await waitFor("my-list persisted with glass-tide and saveMyList cleared", async function () {
      const state = latest();
      if (state.saveMyList !== false || !state.myList.includes("glass-tide")) {
        return false;
      }
      const ids = (await backendText("streamwave/my-list")).split(",").filter(Boolean);
      return ids.includes("glass-tide");
    });
    eq(latest().saveMyList, false, "saveMyList after add receipt");
    const savedWith = (await backendText("streamwave/my-list")).split(",").filter(Boolean);
    assert(savedWith.includes("glass-tide"), "backend my-list missing glass-tide: " + JSON.stringify(savedWith));

    session.sendAction("toggleMyList", { id: "glass-tide" });
    assert(!latest().myList.includes("glass-tide"), "myList should not include glass-tide after second toggleMyList");
    eq(latest().saveMyList, true, "saveMyList right after removing glass-tide");
    await waitFor("my-list persisted without glass-tide and saveMyList cleared", async function () {
      const state = latest();
      if (state.saveMyList !== false || state.myList.includes("glass-tide")) {
        return false;
      }
      const ids = (await backendText("streamwave/my-list")).split(",").filter(Boolean);
      return !ids.includes("glass-tide") && ids.includes("midnight-orbit") && ids.includes("paper-lanterns");
    });
    eq(latest().saveMyList, false, "saveMyList after remove receipt");
    const savedWithout = (await backendText("streamwave/my-list")).split(",").filter(Boolean);
    assert(!savedWithout.includes("glass-tide"), "backend my-list still has glass-tide: " + JSON.stringify(savedWithout));
    assert(savedWithout.includes("midnight-orbit"), "backend my-list lost midnight-orbit: " + JSON.stringify(savedWithout));
    assert(savedWithout.includes("paper-lanterns"), "backend my-list lost paper-lanterns: " + JSON.stringify(savedWithout));
    pass("guest toggleMyList glass-tide on/off -> save effects -> backend KV my-list updated both ways");
  })();

  await (async function restore() {
    await settle(60);
    const beforeSnapshots = snapshots.length;
    session.restore(restoreBytes);
    assert(snapshots.length > beforeSnapshots, "restore did not emit a new state snapshot");
    const immediate = latest();
    eq(immediate.profile, "Guest", "profile immediately after restore");
    assert(!immediate.myList.includes("glass-tide"), "myList immediately after restore still includes glass-tide");
    assert(immediate.myList.includes("midnight-orbit"), "myList immediately after restore is missing midnight-orbit");
    assert(immediate.myList.includes("paper-lanterns"), "myList immediately after restore is missing paper-lanterns");
    deepEq(immediate.selected, restoreState.selected, "selected after restore");
    deepEq(immediate.playback, restoreState.playback, "playback after restore");
    eq(immediate.route, restoreState.route, "route after restore");
    eq(immediate.query, restoreState.query, "query after restore");
    eq(immediate.catalog.length, 12, "catalog length after restore");
    deepEq(immediate.progress, restoreState.progress, "progress after restore");

    await settle(200);
    const settled = latest();
    eq(settled.profile, "Guest", "profile after restore effects settle");
    eq(settled.saveProfile, false, "saveProfile after restore effects settle");
    assert(!settled.myList.includes("glass-tide"), "myList after restore effects settle still includes glass-tide");
    deepEq(settled.selected, restoreState.selected, "selected after restore effects settle");
    deepEq(settled.playback, restoreState.playback, "playback after restore effects settle");
    eq(settled.error, "", "error after restore effects settle");
    pass("guest restore(earlier snapshot bytes) -> state reverts (profile=Guest, myList without glass-tide) and emits snapshot");
  })();

  await (async function catalogFailure() {
    eq(latest().error, "", "error before catalogFailed");
    session.sendAction("catalogFailed", { detail: "offline" });
    const state = latest();
    eq(state.error, "offline", "error after catalogFailed");
    eq(state.loading, false, "loading after catalogFailed");
    pass("guest catalogFailed{detail:'offline'} -> error='offline', loading=false");
  })();

  await (async function health() {
    await settle(120);
    eq(session.effects.errors.length, 0, "session effect errors: " + session.effects.errors.map(String).join("; "));
    eq(session.stderr, "", "guest stderr at end of run");
    eq(bag.state.stderr, "", "bag stderr at end of run");
    for (let i = 0; i < snapshots.length; i++) {
      assert(isPlainObject(snapshots[i]), "snapshot " + i + " did not decode to an object");
    }
    assert(snapshots.length >= 15, "expected a healthy number of state snapshots, got " + snapshots.length);
    pass("guest session clean at end: " + snapshots.length + " snapshots, " + loadLog.length + " loads, " + saveLog.length + " saves, no effect errors");
  })();
}

function checkOptionalBindings() {
  if (!existsSync(bindingsPath)) {
    console.log("SKIP optional generated bindings (web/streamwave.bindings.ts not present)");
    return;
  }
  const text = readFileSync(bindingsPath, "utf8");
  assert(text.includes("encodeAction"), "web/streamwave.bindings.ts exists but does not contain encodeAction");
  assert(text.includes("interface State"), "web/streamwave.bindings.ts exists but does not contain interface State");
  pass("optional generated bindings web/streamwave.bindings.ts contains encodeAction and interface State");
}

main().then(function () {
  console.log("streamwave verify: ok (" + passed + " checks)");
}, function (err) {
  const detail = err && err.message ? err.message : String(err);
  process.stderr.write("streamwave verify: FAIL\n  " + detail + "\n");
  if (process.env.STREAMWAVE_VERIFY_DEBUG && err && err.stack) {
    process.stderr.write(err.stack + "\n");
  }
  process.exit(1);
});
