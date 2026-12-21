

https://github.com/user-attachments/assets/9f1c566b-4fe5-4ead-bfc1-3248ef86d3b6

<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/media/banner-light.webp">
  <img src="docs/media/banner-dark.webp" alt="Atelier. All your games in one simple place." width="100%">
</picture>

<br><br>

[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-111214?style=flat-square)](LICENSE)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10_and_11-111214?style=flat-square)](#install)
[![Version 0.1.0](https://img.shields.io/badge/version-0.1.0-5aa2ff?style=flat-square)](../../releases/latest)

**[Download](../../releases/latest)** &nbsp;·&nbsp; [Features](#features) &nbsp;·&nbsp; [Privacy](PRIVACY.md) &nbsp;·&nbsp; [Build it yourself](#build-it-yourself) &nbsp;·&nbsp; [Contribute](CONTRIBUTING.md)

</div>

<br>

Your games live in different stores. Atelier puts them on one shelf.

Open it, pick a game, play. No accounts, no ads, and no store trying to sell you something.

<br>

<div align="center">
  <img src="docs/media/trailer.webp" alt="A short film: covers of games from everywhere fly together into one grid, then Atelier appears with all of them in its library." width="100%">
</div>

<br>

## Features

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/media/library-light.webp">
  <img src="docs/media/library-dark.webp" alt="Atelier's library: recently played games on top, and a grid of covers from Steam, Epic Games, GOG and games added by hand." width="100%">
</picture>

<br>

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/media/game.webp" alt="A game's page with its artwork, playtime, achievements, photos and a chart of the last 12 weeks.">
<h3>A page for every game</h3>
Artwork, trailers, photos and reviews, next to your own hours, achievements and screenshots.
</td>
<td width="50%" valign="top">
<img src="docs/media/analytics.webp" alt="The Analytics page: total hours, this week, longest session, the last 12 weeks, days you play and most played games.">
<h3>See how you play</h3>
All your hours added up, week by week and day by day. Counted on your PC, and only there.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/media/setup.webp" alt="The setup, on the page where you choose a dark theme, a light one, or the same as Windows.">
<h3>Set up in a minute</h3>
Five short pages. Pick your look, see what was found, and decide what Atelier may do.
</td>
<td width="50%" valign="top">
<img src="docs/media/game-light.webp" alt="The same game's page in the light theme.">
<h3>Light, dark, or like Windows</h3>
Both themes are made with care, work with only a keyboard, and are readable for everyone.
</td>
</tr>
</table>

**And also:** search and favorites, any `.exe` added by hand with its own cover, playtime for games you start outside Atelier, starting some games without their store, and animations you can turn off.

> [!NOTE]
> The games in these pictures are made up, and their art was drawn for this page. Real covers belong to their makers.

## Install

1. Download `Atelier_x64-setup.exe` from the [latest release](../../releases/latest).
2. Open it and press **Install**.

You need Windows 10 (1803 or newer) or Windows 11.

> [!IMPORTANT]
> Atelier isn't signed yet, so Windows may say "Windows protected your PC". If you downloaded it from this page, choose **More info**, then **Run anyway**. Every release lists a SHA-256 checksum, so you can check that your file is the right one.

## Where your games come from

| | Found by itself | Hours |
|---|:---:|---|
| Steam | Yes | From Steam, plus what Steam didn't see |
| Epic Games | Yes | From Epic, plus what Epic didn't see |
| GOG | Yes | Counted by Atelier |
| Any other game | You add it | Counted by Atelier |
| Microsoft Store and Xbox | Planned | |

Atelier starts games the way their store wants. It never touches copy protection or anti-cheat, and it never changes anything in Steam, Epic or GOG.

## What's next

- [ ] Microsoft Store and Xbox games
- [ ] "Will it run on your PC?"
- [ ] A small performance overlay that works from outside the game
- [ ] Wrapped: your year in games
- [ ] Automatic updates and a signed installer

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

## License

Atelier is free software under the [GNU General Public License, version 3](LICENSE). You can use, study, share and change it. If you share a changed version, share its code under the same license.

It's built with the work of others: see [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). The font is [Inter](https://rsms.me/inter/), and the icons are from [Lucide](https://lucide.dev).

<sub>Atelier isn't made, endorsed or supported by Valve, Epic Games, GOG or Microsoft. Steam, Epic Games, GOG, Xbox and Windows are trademarks of their owners.</sub>
