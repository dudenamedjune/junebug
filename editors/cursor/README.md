# Junebug for Cursor

Local language support for `.jb` files. This extension is **not published** to the VS Code Marketplace, Open VSX, or any other registry. Install the `.vsix` that `npm run package` writes in this directory.

The extension registers the `junebug` language, a TextMate grammar used before the language server starts, comment and indentation rules, colors for the four semantic classes (`stem`, `value`, `action`, `unrecognized`), and a client that launches `jb-lsp`.

## Build the language server

From the repository root:

```sh
cargo build --manifest-path tools/Cargo.toml -p jb-lsp
```

The client looks for `tools/target/debug/jb-lsp`, then `tools/target/release/jb-lsp`, then `jb-lsp` on `PATH`. Set `junebug.lspPath` to override that search.

## Install in Cursor

One command, after `npm run package` has produced the `.vsix`:

```sh
cursor --install-extension editors/cursor/junebug-0.3.0.vsix
```

From this directory the same install is:

```sh
cursor --install-extension ./junebug-0.3.0.vsix
```

Reload the window after installing. Opening a `.jb` file formats on save with `jb-fmt` and highlights with `jb-lsp`.

## Package the extension

```sh
cd editors/cursor
npm install
npm run package
```

`npm run package` compiles `src/extension.ts` to `dist/extension.js` and writes `junebug-0.3.0.vsix`. Do not run `vsce publish` or upload that file.
