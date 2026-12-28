# Contributing

You can write in English or in French. The code and the documents in `docs/` are in French, the texts of the application are in `langues/`.

## Fix or add a translation

- `langues/<code>/interface.json`: the texts of the window.
- `langues/<code>/moteur.json`: errors, notifications, announcements.
- `langues/<code>/installeur-<code>.nsh`: the installer.

Keep the names between braces (`{nom}`, `{n}`) and the plural forms (`{n, plural, one {…} other {…}}`). A missing sentence appears in English.

To add a language: copy `langues/en`, then add its line in `FICHIERS` and its plural and number rules, in `crates/coeur/src/langue.rs`. The installer needs one more line in `src-tauri/tauri.windows.conf.json`. `docs/LANGUES.md` gives the vocabulary.

## Try without Steam

You need [Node.js](https://nodejs.org) for the interface alone. It runs in a browser, with invented content packs. Open the address that the last command shows, `http://localhost:5173`:

```
cd ui
npm ci
npm run dev
```

The real program does the same with `--demo`: a fake Workshop on the disk, and nothing leaves the PC.

## Build and test

You need [Rust](https://rustup.rs) and Node.js. `docs/APPLICATION.md`, section « Construire », gives the commands for Windows and for Linux.

```
cd ui
npm ci
npm run build
npm run verifier
npm test
cd ..
cargo test
cargo clippy --all-targets
```

On Linux, install these packages first:

```
sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
```

Build the interface first: the application includes it. `npm run test:parcours` plays the interface in Chrome.

Where to start: `docs/CONTRAT.md` describes what the interface and the engine say to each other, `docs/APPLICATION.md` describes the engine, `docs/MCP.md` the assistant.

## Rules

- No test, no example and no screenshot with a real server, a real person or a real Workshop page. Invent them.
- No sentence for the user in the code: it goes in `langues/`, in every language that exists.
- No comments in the code, except the separators between its parts: `// ─── Title ───…`, up to column 100. Explanations go in `docs/`.
- Never change what protects the files of the user without a test that shows why it stays safe.
- Send only code that you wrote yourself. Do not copy code from another tool, even a free one.

## Rights on your contribution

Pushgun is under GPL-3.0, with the terms of [NOTICE.md](NOTICE.md). By sending a contribution, code, text or translation, you confirm that:

- you wrote it, or you have the right to send it;
- you allow Forcica, the author of Pushgun, to use, modify and distribute it with Pushgun, for free, everywhere and without time limit, under the GPL-3.0 and also under another license.

You keep your rights on what you wrote.
