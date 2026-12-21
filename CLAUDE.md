# Atelier: Game Launcher for Windows

Claude Code reads this file at the start of every session. It holds the decisions for this project: what we're building, how, and in what order. Follow it unless I say otherwise in chat. When we change a decision, update this file.

## Where we are

Update this at the end of each phase, so a new chat can start from it.

- **Phases 1 to 4 are done.** Next is **Phase 5: Microsoft Store / Xbox games**, when I say so.
- **Also done before the first release:** the setup pages, the Analytics page, animations with a switch, the intro, and small fixes.
- **Prepared for GitHub:** README, PRIVACY, CONTRIBUTING, SECURITY, CHANGELOG, issue forms, and `release.yml`, which turns a `v…` tag into a draft release. Nothing is pushed or published yet.
- **Pictures for GitHub, ads and the trailer** only show made-up games with art drawn in code. Their scripts are in `marketing/src`, which isn't in git. `docs/media` holds what the README shows.
- The code: `crates/core` (database, store detection, reading what stores answer; no Tauri, all unit-tested), `src-tauri` (the window's commands, downloads, pictures, starting games), `crates/helper` (the background helper, which counts playtime), `src` (the interface: `pages`, `components`, `lib/backend.ts` with every command the interface can call). CONTRIBUTING.md lists the commands.
- Not tried by hand yet: the GitHub workflow, a real SteamGridDB key (only tested with made-up answers), GOG games (none on my PC), and the file picker and drag and drop in Add a game. From Phase 4: counting real games, sleeping and restarting during a game, Game Bar screenshots, "Start with Windows", and updating an installed Atelier while its helper runs.

## What we're building

A Windows desktop launcher that puts every installed game in one library:
- Steam, Epic Games, GOG and Microsoft Store/Xbox games, detected automatically.
- Any `.exe` the user adds by hand.

Features: main menu/library, game details page (artwork, trailers, photos, the user's own screenshots, reviews, playtime), a "Will it run on your PC?" check, an optional FPS/performance overlay, and a yearly "Wrapped" recap like Spotify Wrapped.

**What Atelier is about: simplicity.** One cool, calm place for all your games. That's what the README, the website and the app's own words say. Don't sell it on memory numbers, FPS gains or "optimizing" the PC.

**Atelier itself still has to be light.** It runs next to games, so every decision must respect the performance rules below. That's how we build it, not how we advertise it.

## Tech stack

- **Tauri 2** (Rust backend, uses the WebView2 that comes with Windows, no bundled Chromium).
- **Frontend:** React + TypeScript + Vite. Styling with plain CSS and CSS variables (design tokens). No UI kits, no CSS-in-JS runtime, no animation libraries.
- **Background helper:** a separate small Rust binary with no UI. It tracks playtime and runs the performance overlay's measurements.
- **Storage:** a local SQLite database (Rust side) plus an on-disk image cache.
- **Target:** Windows 10 (1803+) and Windows 11, x64. Windows only for now.
- **License:** GPL-3.0 (`GPL-3.0-only`), so Atelier is open source. Only add libraries whose license fits with it, and run `npm run licenses` after changing dependencies: it rewrites `THIRD-PARTY-LICENSES.txt`, which is installed with the app.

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
- New screens are drawn in OpenPencil first. With the app open, `openpencil eval --stdin` runs a script inside the open file, and `openpencil documents save` saves it. Copy the file first.
- If the OpenPencil MCP server is connected, use it to read exact values: colors, spacing, font sizes, radii, components. The OpenPencil CLI (`npx @open-pencil/cli`) also works on the file without the app, for example `openpencil tokens design/AtelierDesktop.fig` for the design variables. Otherwise, use the PNG exports and ask me when a value is unclear.
- Match the design closely. Turn its colors, spacing, type and radii into CSS variables in one tokens file. Dark theme is the default, with light theme as a second set of variables.
- Build the design's components (game card, buttons, tabs, store badges, stat tiles, toggles, list rows) as reusable React components before building screens.
- **Accessibility:** WCAG AA contrast, full keyboard navigation, visible focus states. Never use color as the only signal, especially on the "Will it run?" card.
- **Changes to the design I asked for:** "MB in use" in the sidebar has a switch in Settings (on by default), and there's no blue bar next to the open page. Overlay and Wrapped aren't in the sidebar until they're built: add them back in their phases.
- **Setup pages** (design section "09 Setup", code in `src/setup`): five pages with Wrapped's line and dot. They show until finished or skipped once (`setup_done`), and Settings can open them again. Nothing is downloaded before they're done, so "no" to downloads means none at all.
- **Installer** (design section "11 Installer", code in `src-tauri/installer/pages.nsh`): our own pages on top of Tauri's NSIS script, which still does the installing, updating and removing. The file replaces the page macros Tauri's script inserts, so check it after a Tauri update. An update keeps the folder and the shortcuts. Never test it with the real name: make a copy of `target/release/nsis/x64` with another product name, program, folder and bundle id, and set `ATELIER_DATA_DIR`, so the installed Atelier isn't touched.
- **Analytics page** (design section "10 Analytics"): totals include what Steam and Epic counted; weeks, days and the longest session only know what Atelier saw. Hidden games are left out. The numbers come from `crates/core/src/analytics.rs`.
- **Animations** are plain CSS in the component styles: pages, dialogs, menus, messages, buttons and the chart. "Animations" in Settings turns them all off (`data-motion` on the page, see `src/lib/motion.ts`), and so does Windows' own setting. Covers never scale or tilt. The intro plays only the first time Atelier opens after signing in to Windows.
- **Style order:** `src/styles/index.css` has to be imported before any component. Otherwise the general focus ring wins over the components' own.
- **Mockup assets:** the real game art, screenshots and store logos in the design are for the mockup only. **Never commit them.** The `.fig` file and the screen PNGs contain that art too, so the whole `design/` folder is in `.gitignore`. The real app downloads artwork at runtime. For the UI's store badges, follow each store's brand guidelines.
- **Store logos (checked in Phase 2):** Epic, GOG and Microsoft publish no terms that let another app show their logos, and Microsoft says its logos need a licence. Steam only allows Valve's own logo files, never as a main feature and without implying endorsement. So the badges show store names as text. Only switch to logos with written permission from a store.

## How games are found and launched

- **Steam:** find the Steam path in the registry, read `steamapps/libraryfolders.vdf`, then each `appmanifest_*.acf`. Launch with `steam://rungameid/<appid>`.
- **Epic Games:** there are two launchers. The original one writes `.item` JSON manifests in `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests`. The new one (December 2026) doesn't use that folder: it registers each game under `HKCU\...\Uninstall\EpicGames-<name>` (with the id in `EpicAppId`) and keeps a list in `%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl`. Read all three. Never read that folder's `auth` files. Launch with Epic's `com.epicgames.launcher://apps/...?action=launch` URI.
- **GOG:** read the GOG.com game entries in the registry. Launch the game's exe, never GOG Galaxy: GOG games have no copy protection, and Galaxy would only use memory.
- **Microsoft Store / Xbox:** list installed app packages, identify games (for example by `MicrosoftGame.config` or the XboxGames folder), and launch through `shell:AppsFolder\<PackageFamilyName>!<AppId>`. This is the hardest one and has its own phase.
- **Manual `.exe`:** the user picks the file, then edits its name and artwork.
- **Starting a game:** Atelier asks Windows to open the store's address or the program, then checks once a second, for at most two minutes, whether a program from the game's folder is running. Only then does the window close (or minimize, per the setting). If nothing starts, the window stays open and says so.
- **Steam's own data:** Steam keeps covers, last-played dates and playtime on the PC. Atelier reads them, so Steam games have artwork and hours without any internet.
- **Epic's own data:** the new launcher's `cache\prod\catalog-cache.json` has titles, descriptions and picture links, `last-played.json` the dates, and `cache\prod\account\<id>\playtime-cache.json` the hours (in seconds). Its `longDescription` can be about another version of the game (Fortnite's is about mobile), so use `description`.
- **Not games:** Steam lists apps like OBS Studio as if they were games. Atelier hides entries that only have software genres in Steam's store. Settings lists every hidden game, with a button to show it.
- **Running without the store's launcher** (goal: less memory while playing): the "…" menu on a Steam or Epic game's page has "Start without Steam/Epic Games", off by default. Never remove or trick a game's copy protection or sign-in, so the switch is locked for games with Steam's protection built in, with anti-cheat, or whose program can't be told apart. Games that need their store keep starting through it.
- **Library folders:** folders the user adds in Settings only fill "Found on this PC" in Add a game. Nothing is added by itself.
- **After a game closes,** Atelier doesn't reopen by itself (decided in Phase 4): it could pop up after a crash or a quick restart.
- **Counting playtime:** Windows tells the helper which window comes to the front (an out-of-context `SetWinEventHook`, so no code goes into other programs). If its program is in a game's folder, a session starts, whoever started the game. It ends when the game's programs end or none has a window. While a game runs, the session is saved every minute, because a PC can lose power. Sleep isn't counted. Sessions under a minute aren't kept.
- **Hours are never counted twice:** for Steam and Epic games the total is the store's number plus only the time the store wasn't counting, which the helper checks every minute. The rule and its tests are in `crates/core/src/playtime.rs`.
- **The helper outlives the window.** It runs until sign-out, or until "Count playtime" is turned off. "Start with Windows" (off by default) starts only the helper. `atelier-helper.exe --stop` makes it save and exit; the installer and `npm run build:helper` use that.
- **Screenshots:** Steam's are matched by game number. Game Bar's are matched by the time of a play session, then by file name. Atelier only reads them.
- **The official launchers are left alone.** Atelier never closes Steam, Epic or GOG Galaxy, and never changes their settings. Decided in Phase 4: too much work for what it gives. Don't propose it again.
- Every detector must handle a missing store, moved folders, broken manifests and non-English paths without crashing. Log problems and skip the bad entry.
- Write unit tests for each parser using sample manifest files in `tests/fixtures/`.

## Metadata, reviews and artwork

- **Sources:** the Steam store's public app details, search and reviews, Epic's picture server (`cdn1.epicgames.com`), and SteamGridDB with the user's own key. IGDB was dropped: it needs a secret that can't be shipped, and Steam covers almost everything. `src-tauri/src/net.rs` only allows these servers; a new one needs my OK.
- **How downloads work:** the open page goes first, then the rest of the library, one game every 2.5 seconds (Steam allows about 200 requests in 5 minutes). Reviews are only fetched when a page opens. Answers are asked for again after a week.
- **Matching:** Steam games by their id, all others by exact title in Steam's search. A new name that a store knows replaces everything; when a store has nothing, what was known stays.
- **Turning it off:** "Download artwork and reviews" in Settings stops every request.
- **Checked in December 2026, before Phase 3:**
  - Reviews: the old `store.steampowered.com/appreviews` address was retired. Use `https://api.steampowered.com/IUserReviewsService/GetAppReviews/v1/?input_json=...`, which needs no key.
  - App details (`store.steampowered.com/api/appdetails`) work without a key. Trailers only come as HLS and DASH streams, not video files. WebView2 plays the HLS ones by itself, so no video library is needed.
  - Steam's store reports OBS Studio's type as `game`, so type can't tell non-games apart. Genres can: OBS only has software genres ("Utilities", "Video Production").
  - Steam has no local file here that says which program starts a game (`appinfo.vdf` is missing).
- **Never commit API keys or secrets.** Where a service needs a key (SteamGridDB), the user enters their own in Settings and it's stored locally, encrypted by Windows for that user. Without keys, the app must still work, with less metadata.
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

1. **Groundwork** (done): scaffold the Tauri + React + TypeScript project and the helper binary; design tokens and base components from the design; app shell and navigation; SQLite setup; README; `.gitignore`; a GitHub Actions workflow that builds the Windows installer; first memory baseline.
2. **Library** (done): Steam, Epic and GOG detection; adding a `.exe`; launching games; library grid, recently played, search, filter by store, sort; the launcher window closes when a game starts; empty, loading and "store not found" states.
3. **Game details** (done): metadata, artwork, trailers (click to play), photos, reviews, caching, offline and "no metadata" states; Settings screen for API keys. Also: hide non-games (by their genres in Steam's store), library folders in Settings and the "Found on this PC" list in Add a game, edit and remove for added games, and artwork for Epic and GOG games.
4. **Playtime and screenshots** (done): the helper records play sessions in SQLite; playtime on the details page; screenshot gallery from Steam's and Xbox Game Bar's screenshot folders, matched to each game. The game page also gets "Your screenshots" and the "Last 12 weeks" chart from the design.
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
- **Testing:**
  - The `ATELIER_DATA_DIR` environment variable points Atelier at another data folder (database, covers, log), so tests never touch real data. Development builds use `atelier-dev.db` and release builds `atelier.db`. Problems found while scanning go to `atelier.log` in that folder.
  - `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` lets a script click through the real window and take screenshots.
  - Turn downloads off (`downloads` = `0` in the `settings` table) before opening a library of made-up games, so they never reach Steam's servers.
  - Never start my real games in a test. Use the stand-in: `cargo build --release -p atelier-helper --example stand-in-game`.
  - Measure memory after a clean start: with the debugging port open and screenshots taken, the same window showed 94 MB instead of 78.
  - Atelier isn't signed, so an antivirus may remove a built program. If one disappears or won't start, check the antivirus' reports first.

## Performance log

Measure with `npm run measure`: installed or release build, one copy running, idle on the Library page. Memory is the private working set (Task Manager's "Memory" column). The launcher number includes its WebView2 processes.

| Phase | Launcher window (idle, library) | Background helper | Notes |
|---|---|---|---|
| 1 | 69.6 MB (71.2 MB maximized at 1920x1080), 7 processes, ~0% CPU | 0.3 MB, 0% CPU | Baseline, 2026-12-20. The library is empty, so Phase 2 sets a second baseline once covers are on screen. |
| 2 | 79.3 MB with 2 Steam games and their covers, ~0% CPU. 2,000 test games: 83.8 MB at the top, 122 MB after scrolling through all of them | 0.3 MB, 0% CPU | +14% over Phase 1, explained: the covers on screen (graphics process +3 MB, page process +3.6 MB) and the larger interface. This is the new baseline with covers. WebView2's graphics picture cache is capped at 32 MB (it held 78 MB after a full scroll), and cover files aren't kept in WebView2's memory. |
| 3 | 79.5 MB with 5 games, ~0% CPU. 2,000 test games: 82.7 MB at the top, 125 MB after scrolling through all of them | 0.3 MB, 0% CPU | Same as Phase 2. A game's page: 86 MB. While a trailer plays: 142 MB. After leaving it: about 130 MB, then 114 MB after 50 seconds and still falling. The video itself is gone from the page; what stays is graphics memory that WebView2 gives back slowly. Decoding without the graphics card (`--disable-accelerated-video-decode`) saved nothing. It all goes when a game starts, because the window closes. |
| 4 | 77.5 MB with 3 games, ~0% CPU | 0.7 MB, 0% CPU, also while counting 3 games | Same as Phase 3 for the window. The helper grew by 0.4 MB because it now counts playtime. 2026-12-21. |
| 4, before release | 81.0 MB with 3 games, ~0% CPU | 0.8 MB, 0% CPU | +4.5% over Phase 4: the setup and Analytics pages, animations and the memory number. 2026-12-21. |
