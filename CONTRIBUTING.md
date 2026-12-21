# Contributing

Thanks for wanting to help. Bug reports, ideas and code are all welcome.

## Reporting a problem

[Open an issue](../../issues/new/choose) and say what you did, what you expected
and what happened. `atelier.log` in `%LOCALAPPDATA%\app.atelier.launcher` often
explains it. Read it before you attach it: it can contain folder names.

## Changing code

For anything bigger than a small fix, please open an issue first, so we can agree
on it before you spend your time.

1. Follow [Build it yourself](README.md#build-it-yourself).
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

## License and conduct

What you contribute is shared under the [GPL-3.0](LICENSE), like the rest. Be kind
and patient with each other. Comments that aren't will be removed.
