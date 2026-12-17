# Streamwave

Streamwave is a full-stack streaming demo: a junebug guest holds the whole UI state and state machine, a small dependency-free Node backend serves the catalog and a key-value store, and an adapter-owned web UI renders the guest's state and sends actions back. The guest compiles to `web/streamwave.wasm` for `wasm32-unknown-unknown`.

The brand, catalog, and artwork are original to this demo. See [MOBBIN.md](./MOBBIN.md) for the interaction patterns that informed the layout.

## Architecture

```
  browser (web/index.html + app.mjs + styles.css)
     |  imports /vendor/host.mjs, fetches /api/catalog and /api/kv/:key
     |  mount(wasm, null, { bag })  ->  bag.store.snapshot(bytes) -> decodeState(bytes)
     |  UI action  ->  session.sendAction(name, fields)
     v
  hosts/web/host.mjs  (ABI 2.1 adapter)
     |  jb_state / jb_schema / jb_effects imports, events/restore via jb_event / jb_restore
     v
  web/streamwave.wasm  (built from guest/streamwave.jb)
     |  effect requests: load / save on KV keys
     v
  world.load(key) / world.save(key, value)
     |  fetch GET/PUT /api/kv/:key
     v
  server.mjs (Node, no dependencies)
     |  GET /api/health, /api/catalog, /api/kv/:key, PUT /api/kv/:key
     |  static /, /app/streamwave.wasm, /vendor/host.mjs, web assets
     v
  data/catalog.json  +  in-memory KV seeded with streamwave/profile and streamwave/my-list
```

## How junebug is used

- **Guest module** (`guest/streamwave.jb`): a `State` record plus an `Action` enum. It publishes its schema (`jb_schema`) so the host can encode payload actions and decode the wire shapes without hard-coding them.
- **State**: `route` (`home`/`search`/`myList`), `catalog`, `query`, `selected` (`noneSelected` or `{selected:{id}}`), `myList`, `playback` (`idle`, `{playing:{id}}`, `{paused:{id}}`), `progress` (map of id to seconds), `profile`, load/save flags, `loading`, and `error`.
- **Actions**: `catalogLoaded(titles)`, `catalogFailed(detail)`, `openHome`, `openSearch`, `openMyList`, `openDetail(id)`, `closeDetail`, `search(query)`, `play(id)`, `pause`, `resume`, `stop`, `tick(id, seconds)`, `toggleMyList(id)`, `renameProfile(name)`, and the host-delivered `hearing(receipt)`.
- **Effects**: generic `Effect` / `Receipt` requests. On entry the guest loads `streamwave/profile` then `streamwave/my-list` from the backend KV. `renameProfile` and `toggleMyList` set save flags and request saves; when the receipt arrives they clear the flag. The web host performs load/save automatically through `world`.
- **Restore**: snapshot bytes from a prior `jb_state` can be fed to `session.restore(bytes)` to jump back to that state. The host re-runs any effects the restored state requests.

The UI is adapter-owned: `web/app.mjs` mounts the wasm with parent `null`, wraps `bag.store.snapshot` to render from `decodeState`, and calls `session.sendAction` for clicks. junebug never knows about the DOM.

## Run it

From the repo root:

```sh
node demos/streamwave/server.mjs
```

Open <http://127.0.0.1:8787> (set `PORT` to change the port). The server prints `Streamwave demo: http://127.0.0.1:<port>`.

If `web/streamwave.wasm` is missing, the server builds it from `guest/streamwave.jb` with `JB_CODEGEN` when set, otherwise `tools/target/debug/jb-codegen` or `tools/target/release/jb-codegen`. To point at a specific compiler:

```sh
JB_CODEGEN=$PWD/tools/target/debug/jb-codegen node demos/streamwave/server.mjs
```

Programmatic use:

```js
import { startServer } from "./demos/streamwave/server.mjs";
const server = await startServer({ port: 0 }); // options: { port, build, skipBuild }
console.log(server.url); // http://127.0.0.1:<port>
await server.close();
```

## Verify

From the repo root:

```sh
node demos/streamwave/verify.mjs
```

The script starts the real server on port 0, checks the HTTP endpoints and static assets, then mounts `web/streamwave.wasm` in `hosts/web/host.mjs` with a world backed by the live `/api/kv/` endpoints. It drives every action, checks state snapshots, confirms profile and My List saves reach the backend, exercises snapshot restore, and finishes with `streamwave verify: ok`. Set `STREAMWAVE_VERIFY_DEBUG=1` to print a stack trace on failure.

## Demo interactions

- **Home**: hero billboard for the featured title with a scrim, plus horizontal shelves of titles grouped by shelf.
- **Search**: type in the search field to filter the catalog, shown as results.
- **My List**: add or remove titles from the detail overlay; the list persists across page reloads while the server is running.
- **Detail**: open any title for metadata (year, rating, duration, genres, description) and actions: play, add/remove from My List, close.
- **Player**: play, pause, resume, stop, with progress advancing over time for the playing title.
- **Profile**: rename the profile; the new name is saved to the backend.
- **Persistence**: catalog and seed data live in memory; restarting the server resets the profile to `Guest` and My List to `midnight-orbit,paper-lanterns`.

## Limitations

- The catalog is a small original mock (12 titles) with inline SVG/CSS art; no external image assets.
- The KV store is in memory only and resets on restart. There is no auth, multi-user support, or database.
- Playback is simulated (state and timer only); this is not a real streaming service. An optional sample video URL may be used for the player and may require network access.
- Branding, titles, and artwork are original to Streamwave. No third-party streaming service assets or content are included.
