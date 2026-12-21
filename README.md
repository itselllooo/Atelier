# Atelier

A game launcher for Windows that puts every installed game in one library:
Steam, Epic Games, GOG, Microsoft Store/Xbox, and any `.exe` you add yourself.

It's made to stay out of the way. Using little memory matters more than anything
else, because it runs next to your games.

**Status: early development.** Atelier finds installed Steam, Epic Games and
GOG games, and you can add any `.exe` or shortcut yourself. Each game has a page
with artwork, trailers, photos and reviews. Playtime counting, screenshots,
Microsoft Store games, "Will it run?", the overlay and Wrapped come later.

## Run it

You need Windows 10 (1803 or newer) or Windows 11, and:

- [Node.js](https://nodejs.org) 24 or newer
- [Rust](https://rustup.rs) (stable)
- Visual Studio Build Tools with "Desktop development with C++"

```powershell
npm install
npm run app
```

The first start compiles everything and takes a few minutes.

If Windows says the app is "not a valid Win32 application" (error 193), the PC
probably lost power during a build. Run `npm run app` again: it finds damaged
programs and rebuilds them.

## Commands

| Command | What it does |
|---|---|
| `npm run app` | Runs the app in development mode |
| `npm run app:build` | Builds the app and its installer, in `target/release/bundle/nsis` |
| `npm run gallery` | Opens every component in every state, in your browser |
| `npm run measure` | Measures the memory of a running Atelier |
| `cargo test --workspace` | Runs the tests |

Set `ATELIER_DATA_DIR` to a folder to run Atelier on separate test data. Problems
found while looking for games are written to `atelier.log` in the data folder.

## How it's built

Atelier is two programs:

- **The launcher window** (`src/` and `src-tauri/`): Tauri 2, React and
  TypeScript. It uses the WebView2 that comes with Windows.
- **The background helper** (`crates/helper/`): Rust only, no window. It sleeps
  until Windows wakes it, so it uses no CPU while idle.

Both share `crates/core/`, which holds the SQLite database. Your data stays on
your PC, in `%LOCALAPPDATA%\app.atelier.launcher`.

## What it downloads

Descriptions, reviews, trailers and artwork come from Steam's store and Epic's
picture server, and are saved on your PC so they also work offline. To find a
game, only its store number or its title is sent. Covers from
[SteamGridDB](https://www.steamgriddb.com) are optional and need your own key.
"Download artwork and reviews" in Settings turns all of this off.

## Credits

- [Inter](https://rsms.me/inter/) by The Inter Project Authors, SIL Open Font
  License ([text](src/assets/fonts/OFL.txt))
- Icons from [Lucide](https://lucide.dev), ISC License
  ([text](src/icons/LUCIDE-LICENSE.txt))
