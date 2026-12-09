# JCP-0001 spike

three screens, two hosts, and two non-gui skeletons. the proposal is `changes/JCP-0001.md`. the approved spec is not changed here.

screens, in junebug:

- `screens/join.jb` — a form. errors appear after submit. a valid name and email while submit has already happened is the confirmation. check the news toggle before the fields, or the form is gone.
- `screens/search.jb` — a query, a count, a list. one book reports `1 book`.
- `screens/detail.jb` — loading, failure, retry. line 63 is `the title, as the title`. the crash line is that line.
- `screens/ui.jb`, `screens/effects.jb` — the proposed library types.

```sh
python3 spikes/jcp-0001/check_screens.py
python3 spikes/jcp-0001/test_logic.py
python3 spikes/jcp-0001/viewlang.py --expand spikes/jcp-0001/screens/search.jb
```

browser host (`web/`):

```sh
cd spikes/jcp-0001/web
npm ci
npm test
npm run typecheck
npx playwright install chromium
npx playwright test
```

`npm run dev` serves the three screens at `#join`, `#search`, `#detail`. `/?fail=1#detail` starts on a missing book. `/?crash=1#detail` throws with `screens/detail.jb:63`. `shelf:` urls are answered from memory.

compose desktop host (`compose/`):

```sh
cd spikes/jcp-0001/compose
./gradlew test
```

three offscreen tests. no window is opened. an image node is drawn as its description. kotlin 2.4.20, compose 1.13.0, jdk 21.

text hosts, not guis:

```sh
clang -O2 -s -o /tmp/jb-render spikes/jcp-0001/native/render.c
/tmp/jb-render --crash   # exit 70, stderr screens/detail.jb:63

clang --target=wasm32 -nostdlib -Wl,--no-entry -Wl,--export-all \
  -o /tmp/jb-render.wasm spikes/jcp-0001/native/render_wasm.c
```

the wasm module is freestanding. it is not wasi.

token twins of the three screens, not the running hosts, are in `tokens/` (JSX, SwiftUI, Compose, and the node-tree spelling) and `web/twins/` (TypeScript and Redux Toolkit). regenerate with `python3 experiments/tokens.py --views`. that command does not rewrite `experiments/RESULTS.md`.

what ran, and what did not, is `evidence/measured.json`. react native, ios, android, maestro, flutter, cranelift, wasi, embedded and server rendering did not run.
