# Contributing

Thanks for wanting to help. Bug reports, ideas and code are all welcome.

## Reporting a problem

[Open an issue](../../issues/new/choose) and say what you did, what you expected
and what happened. `atelier.log` in `%LOCALAPPDATA%\app.atelier.launcher` often
explains it. Read it before you attach it: it can contain folder names.

## Changing code

For anything bigger than a small fix, please open an issue first, so we can agree
on it before you spend your time.

1. Follow [Build it yourself](#build-it-yourself) below.
2. Keep each change small and about one thing.
3. Before you open a pull request, run:

   ```powershell
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   npx tsc --noEmit
   ```

## What matters here

- **Simple first.** If something needs explaining, it can probably be simpler.
- **Light.** No new library without a good reason, nothing that runs all the time,
  and pictures only at the size they're shown.
- **For everyone.** Everything works with a keyboard, contrast meets WCAG AA, and
  color is never the only signal.
- **Safe for players.** Never put code into a game, never touch copy protection or
  anti-cheat, and never change anything in a store's launcher.
- **No borrowed art.** Don't add game covers, screenshots or store logos to the
  project. The games in our pictures are made up.

## Build it yourself

You need [Node.js](https://nodejs.org) 24 or newer, [Rust](https://rustup.rs) (stable), and Visual Studio Build Tools with "Desktop development with C++".

```powershell
npm install
npm run app
```

The first start compiles everything and takes a few minutes.

| Command | What it does |
|---|---|
| `npm run app` | Runs Atelier while you work on it |
| `npm run app:build` | Builds the installer, in `target/release/bundle/nsis` |
| `npm run gallery` | Shows every component in every state, in your browser |
| `npm run measure` | Measures the memory of a running Atelier |
| `cargo test --workspace` | Runs the tests |

<details>
<summary><b>How it's built</b></summary>
<br>

Atelier is two programs:

- **The window** (`src/` and `src-tauri/`): [Tauri 2](https://tauri.app), React and TypeScript, with plain CSS. It uses the WebView2 that comes with Windows, and closes completely while you play.
- **The helper** (`crates/helper/`): a tiny Rust program without a window. It counts playtime, and sleeps until Windows says that a game came to the front. It doesn't put any code into games.

Both share `crates/core/`: the SQLite database, finding games, and reading what stores answer. It has most of the tests.

Set `ATELIER_DATA_DIR` to a folder to run Atelier on separate test data. To test playtime without a real game, build the stand-in with `cargo build --release -p atelier-helper --example stand-in-game`.

If Windows says the app is "not a valid Win32 application" (error 193), the PC probably lost power during a build. Run the same command again: it finds damaged programs and rebuilds them.

</details>

## License and conduct

What you contribute is shared under the [GPL-3.0](LICENSE), like the rest. Be kind
and patient with each other. Comments that aren't will be removed.
