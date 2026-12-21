# Atelier: Game Launcher for Windows

Claude Code reads this file at the start of every session. It holds the decisions for this project: what we're building, how, and in what order. Follow it unless I say otherwise in chat. When we change a decision, update this file.

## What we're building

A Windows desktop launcher that puts every installed game in one library:
- Steam, Epic Games, GOG and Microsoft Store/Xbox games, detected automatically.
- Any `.exe` the user adds by hand.

Features: main menu/library, game details page (artwork, trailers, photos, the user's own screenshots, reviews, playtime), a "Will it run on your PC?" check, an optional FPS/performance overlay, and a yearly "Wrapped" recap like Spotify Wrapped.

**The top priority is a low memory footprint.** Users run this next to games, so every decision must respect the performance rules below.

## Tech stack

- **Tauri 2** (Rust backend, uses the WebView2 that comes with Windows, no bundled Chromium).
- **Frontend:** React + TypeScript + Vite. Styling with plain CSS and CSS variables (design tokens). No UI kits, no CSS-in-JS runtime, no animation libraries.
- **Background helper:** a separate small Rust binary with no UI. It tracks playtime and runs the performance overlay's measurements.
- **Storage:** a local SQLite database (Rust side) plus an on-disk image cache.
- **Target:** Windows 10 (1803+) and Windows 11, x64. Windows only for now.
- **License:** undecided. It may be MIT, or the app may not be open source at all. Until I decide, don't add a LICENSE file and don't call the project open source in the README or the UI.

Ask me before adding any dependency. For each one, say what it does, roughly how much it adds, and why we can't do without it.

## Performance rules (non-negotiable)

1. **Two processes:**
   - **Launcher window:** menus, artwork, videos. When a game starts, it **closes completely** (not minimized) by default, so it frees its memory. A setting can change this to "minimize".
   - **Background helper:** tiny, no UI, Rust only. Target: under ~15 MB RAM and ~0% CPU when idle. Prefer Windows process-start/stop events over polling. If polling is unavoidable, poll every few seconds at most.
2. **Images:** resize and cache artwork at the size it's displayed. Never load full-size originals into the grid. Lazy-load images as they scroll into view.
3. **Video:** trailers never autoplay. Show a thumbnail with a play button. Load the video only on click, and fully unload it when the user leaves the page.
4. **Lists:** virtualize the library grid, so only visible games exist in the DOM.
5. **Data:** keep game data in SQLite and query what the screen needs. Don't hold the whole library in memory on the JS side.
6. **Detection:** scan stores on startup and when the user presses Refresh. No constant background scanning.
7. **Visual effects:** no full-screen backdrop blur, no animated backgrounds, no stacked translucent layers. Keep transitions short and use only CSS `transform`/`opacity`.
8. **Measure:** in Phase 1, record a memory baseline for the launcher window (idle on the library screen) and for the helper. Write the numbers into "Performance log" below. At the end of every phase, say how to measure memory again. If a phase raises memory by more than ~10% over the last entry, explain why or fix it before moving on.

## Design

- The design was made in **OpenPencil**: `design/AtelierDesktop.fig`. Page "Improved" has the real design; page "Mockup assets" only holds sample images.
- PNG exports of every screen are in `design/screens/`, one folder per section (`01-design-system` to `08-light-mode`). Each section folder has a `notes.png` with the design intent, layout, motion and memory notes for those screens: read it before building that section.
- If the OpenPencil MCP server is connected, use it to read exact values: colors, spacing, font sizes, radii, components. The OpenPencil CLI (`npx @open-pencil/cli`) also works on the file without the app, for example `openpencil tokens design/AtelierDesktop.fig` for the design variables. Otherwise, use the PNG exports and ask me when a value is unclear.
- Match the design closely. Turn its colors, spacing, type and radii into CSS variables in one tokens file. Dark theme is the default, with light theme as a second set of variables.
- Build the design's components (game card, buttons, tabs, store badges, stat tiles, toggles, list rows) as reusable React components before building screens.
- **Accessibility:** WCAG AA contrast, full keyboard navigation, visible focus states. Never use color as the only signal, especially on the "Will it run?" card.
- **Mockup assets:** the real game art, screenshots and store logos in the design are for the mockup only. **Never commit them.** The `.fig` file and the screen PNGs contain that art too, so the whole `design/` folder is in `.gitignore`. The real app downloads artwork at runtime. For the UI's store badges, follow each store's brand guidelines.
- **Store logos (checked in Phase 2):** Epic, GOG and Microsoft publish no terms that let another app show their logos, and Microsoft says its logos need a licence. Steam only allows Valve's own logo files, never as a main feature and without implying endorsement. So the badges show store names as text. Only switch to logos with written permission from a store.

## How games are found and launched

- **Steam:** find the Steam path in the registry, read `steamapps/libraryfolders.vdf`, then each `appmanifest_*.acf`. Launch with `steam://rungameid/<appid>`.
- **Epic Games:** there are two launchers. The original one writes `.item` JSON manifests in `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests`. The new one (December 2026) doesn't use that folder: it registers each game under `HKCU\...\Uninstall\EpicGames-<name>` (with the id in `EpicAppId`) and keeps a list in `%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl`. Read all three. Never read that folder's `auth` files. Launch with Epic's `com.epicgames.launcher://apps/...?action=launch` URI.
- **GOG:** read the GOG.com game entries in the registry. Launch the game's exe, never GOG Galaxy: GOG games have no copy protection, and Galaxy would only use memory.
- **Microsoft Store / Xbox:** list installed app packages, identify games (for example by `MicrosoftGame.config` or the XboxGames folder), and launch through `shell:AppsFolder\<PackageFamilyName>!<AppId>`. This is the hardest one and has its own phase.
- **Manual `.exe`:** the user picks the file, then edits its name and artwork.
- **Starting a game:** Atelier asks Windows to open the store's address or the program, then checks once a second, for at most two minutes, whether a program from the game's folder is running. Only then does the window close (or minimize, per the setting). If nothing starts, the window stays open and says so.
- **Steam's own data:** Steam keeps covers, last-played dates and playtime on the PC. Atelier reads them, so Steam games have artwork and hours without any internet. Other stores' games show when they were last started from Atelier until Phase 4 counts playtime.
- **Not games:** Steam lists apps like OBS Studio as if they were games. Atelier only hides Steam's own tools for now; Phase 3 asks Steam's store for each entry's genres and hides those with only software genres.
- **Running without the store's launcher** (goal: less memory while playing): start games directly when they don't need their store. Never remove or trick a game's copy protection or sign-in. Games that need their store keep starting through it.
- **After a game closes,** Atelier doesn't reopen by itself. Revisit in Phase 4, when the helper knows when a game ends.
- Every detector must handle a missing store, moved folders, broken manifests and non-English paths without crashing. Log problems and skip the bad entry.
- Write unit tests for each parser using sample manifest files in `tests/fixtures/`.

## Metadata, reviews and artwork

- **Sources:** the Steam store's public app details and reviews endpoints, IGDB, and SteamGridDB.
- **Checked in December 2026, before Phase 3:**
  - Reviews: the old `store.steampowered.com/appreviews` address was retired. Use `https://api.steampowered.com/IUserReviewsService/GetAppReviews/v1/?input_json=...`, which needs no key.
  - App details (`store.steampowered.com/api/appdetails`) work without a key. Trailers only come as HLS and DASH streams, not video files. WebView2 plays the HLS ones by itself, so no video library is needed.
  - Steam's store reports OBS Studio's type as `game`, so type can't tell non-games apart. Genres can: OBS only has software genres ("Utilities", "Video Production").
  - Steam has no local file here that says which program starts a game (`appinfo.vdf` is missing).
- **Never commit API keys or secrets.** Where a service needs a key (IGDB, SteamGridDB), the user enters their own in Settings and it's stored locally. Without keys, the app must still work, with less metadata.
- **Offline-first:** cache metadata and images on disk. If there's no internet, show cached data and clean fallbacks (no broken images).

## Performance overlay (FPS viewer)

- **Never inject code into game processes and never hook DirectX/Vulkan.** Anti-cheat systems can ban players for that.
- Measure FPS with Intel's open-source **PresentMon**, which works from outside the game, run by the background helper.
- Show it in a small transparent, always-on-top, click-through window. Tell users in the UI that it doesn't appear over exclusive-fullscreen games (borderless windowed works).
- CPU, GPU and RAM usage come from Windows APIs or small Rust crates. No .NET runtime dependency.

## Privacy

All data stays on the user's PC by default. No accounts. Network requests only go to the metadata sources above.

**Opt-in telemetry (planned, not built):** I want to offer anonymous crash reports and app/game performance stats to users who agree to it.
- Off by default. Nothing is sent before the user turns it on, and turning it off stops it immediately.
- It needs a server to receive the data, which we don't have yet. Until there is one, don't show the toggle: a switch that does nothing would mislead people.
- Before building it, agree with me on exactly what is collected, where it goes and how long it's kept. Never include game names, file paths or anything that identifies a person.

## Phases

Work on **one phase at a time**. Don't start the next phase until I say so.

1. **Groundwork:** scaffold the Tauri + React + TypeScript project and the helper binary; design tokens and base components from the design; app shell and navigation; SQLite setup; README; `.gitignore`; a GitHub Actions workflow that builds the Windows installer; first memory baseline.
2. **Library:** Steam, Epic and GOG detection; adding a `.exe`; launching games; library grid, recently played, search, filter by store, sort; the launcher window closes when a game starts; empty, loading and "store not found" states.
3. **Game details:** metadata, artwork, trailers (click to play), photos, reviews, caching, offline and "no metadata" states; Settings screen for API keys. Also: hide non-games (by their genres in Steam's store), library folders in Settings and the "Found on this PC" list in Add a game, edit and remove for added games, and artwork for Epic and GOG games.
4. **Playtime and screenshots:** the helper records play sessions in SQLite; playtime on the details page; screenshot gallery from Steam's and Xbox Game Bar's screenshot folders, matched to each game. Also: **close the store after a game starts** (about 10 seconds later), so Steam, Epic or GOG Galaxy doesn't use memory while playing. Only close a store that wasn't already open, always by asking it to exit normally, never by killing it. First test on real games what happens to a running game when its store closes: games with the store's protection or online play may stop. Where they do, close the store when the game ends instead.
5. **Microsoft Store / Xbox games.**
6. **"Will it run on your PC?":** read the user's hardware, compare it with the game's requirements, and show green/yellow/red with a short explanation. Make clear it's an estimate.
7. **Performance overlay:** PresentMon in the helper, the overlay window (compact and expanded), and its settings (position, size, which stats).
8. **Wrapped:** the yearly recap slides from the stored play sessions, plus a shareable summary image.
9. **Release:** signed installer, Tauri auto-updater, startup option, final accessibility and performance pass, and GitHub Releases.

## How to work

- At the start of a phase, read the relevant screens in the design, then send me a short plan (files, approach, any dependency you want to add) and wait for my OK.
- Make small, focused commits with clear messages.
- At the end of a phase, stop and give me:
  1. What was built.
  2. How to test it on my PC, step by step.
  3. Memory numbers, or how to measure them in Task Manager.
  4. Known issues and what's left for later.
- I test on my real Windows PC. When I report a bug, I'll send a screenshot or an error. Fix the cause, not just the symptom.
- If something in this file turns out to be wrong or impossible, tell me and suggest a change. Don't work around it silently.
- **Testing:** the `ATELIER_DATA_DIR` environment variable points Atelier at another data folder (database, covers, log), so tests never touch real data. Problems found while scanning go to `atelier.log` in that folder.

## Performance log

Measure with `npm run measure`: installed or release build, one copy running, idle on the Library page. Memory is the private working set (Task Manager's "Memory" column). The launcher number includes its WebView2 processes.

| Phase | Launcher window (idle, library) | Background helper | Notes |
|---|---|---|---|
| 1 | 69.6 MB (71.2 MB maximized at 1920x1080), 7 processes, ~0% CPU | 0.3 MB, 0% CPU | Baseline, 2026-12-20. The library is empty, so Phase 2 sets a second baseline once covers are on screen. |
| 2 | 79.3 MB with 2 Steam games and their covers, ~0% CPU. 2,000 test games: 83.8 MB at the top, 122 MB after scrolling through all of them | 0.3 MB, 0% CPU | +14% over Phase 1, explained: the covers on screen (graphics process +3 MB, page process +3.6 MB) and the larger interface. This is the new baseline with covers. WebView2's graphics picture cache is capped at 32 MB (it held 78 MB after a full scroll), and cover files aren't kept in WebView2's memory. |
