# agy-kit

Enhancements for the **Google Antigravity desktop app** on Windows, delivered as a
runtime overlay — no patched binaries, no fork.

[中文说明](README.zh-CN.md)

*The product name is **agy-kit**; the crate/on-disk folder and the
`%APPDATA%` state directory are lowercase `agy-kit`. The CLI is `akit`.*

agy-kit is the Antigravity adaptation of the same runtime-overlay approach
proven in [Copilot-kit](https://github.com/chentaoxing/Copilot-kit) and
[Cline-kit](https://github.com/chentaoxing/Cline-kit). The important difference is
the host: Cline and Copilot are **WebView2/Tauri** apps (debug port carried by an
environment variable), whereas Antigravity is a **VS Code-lineage Electron 44** app
that serves its UI from a local hub at `https://127.0.0.1:<dynamic-port>/`. So this
kit launches the app with the native Chromium `--remote-debugging-port` switch and
attaches to that page over the Chrome DevTools Protocol — the same overlay idea, a
different launch channel, DOM and framework internals.

Antigravity ships an **English-only interface** with no language setting, and its
sidebar can hide projects you have registered but not opened. agy-kit fixes
both, plus adds a context/usage meter.

## Features

`akit feature list` shows the live toggles (all on by default).

- **i18n locale packs** — whole-string replacement only, so model, provider and
  plugin names, code and user content are never mangled. Bundled:
  **zh-CN** (reference, collected from the running app and proofread),
  **zh-TW**, **ja**, **ko**, **vi** (machine-assisted core, *not* reviewed by
  native speakers — a terminology PR is genuinely welcome).
- **`language-picker`** — an **Interface language** row added to Antigravity's own
  Settings page. Clicking switches the whole window on the spot (no restart); the
  resident injector persists the choice across launches.
- **`sidebar-projects`** — keeps the sidebar's project groups present (the Cline-kit
  flagship, ported to Antigravity's project model): projects read from the app's own
  store, listed with the app's styling, and clicking drives Antigravity's own project
  selector. It is a deliberate **no-op** until a project list is confidently found,
  and it never mistakes the plugin / skill / marketplace registries for projects.
  *Status on App v2.38.0:* verified as a safe no-op — the registered-project list is
  held by the main process (`%APPDATA%\Antigravity\app_storage.json` → `projectsOrder`)
  and is not exposed in the renderer store on this build, so the feature finds nothing
  to list and stays silent rather than guessing. A future build that publishes projects
  to the store will light it up automatically.
- **`context-meter`** — a composer-bar **credit-quota** readout (`▓▓░░░ 12% 🎯 440 left`).
  Antigravity does not surface a per-turn context-window number; what it publishes live
  is the account's credit quota, which is the meaningful "room left" figure for this app.
  The meter reads Google's own `PlanStatus` (`usedPromptCredits` / `availablePromptCredits`,
  plus Flow) straight from the renderer and shows used% and remaining. When no plan data is
  reachable it hides itself — no fabricated numbers.

## Requirements

- Windows 10/11 (macOS/Linux not supported yet — see [Limitations](#limitations)).
- The Antigravity desktop app installed (verified against **App v2.38.0 and v2.39.0**).
- To build from source: Rust 1.75+. Prebuilt binaries need nothing.

## Install

**1. Release zip — nothing to install, no terminal needed (recommended)**

Download `agy-kit-vX.Y.Z-win-x64.zip` from
[Releases](https://github.com/chentaoxing/agy-kit/releases), unzip it into a folder
that will **stay put** (the shortcut points at it), and **double-click `install.cmd`**.
That repoints your Antigravity shortcut at the overlay and launches Antigravity with it
now. From then on you open Antigravity exactly as before — just in your chosen language.
`akit.cmd` and `uninstall.cmd` live in the same folder.

The binary is fully self-contained (the engine, features and dictionaries are compiled
in), so there is no Node or runtime to install — unlike the Cline/Copilot Node hosts.

**2. From source**

```
git clone https://github.com/chentaoxing/agy-kit.git
cd agy-kit
cargo build --release        # -> target/release/akit.exe
```

Then either run `akit install` + `akit start`, or use the `install.cmd` wrapper (it calls
`akit.exe` in the same folder).

## Usage

```
akit start                  # launch Antigravity with a debug port + attach the overlay
akit start --restart        # relaunch a running Antigravity so it gets a debug port
akit stop                   # stop the background injector (Antigravity keeps running)
akit status                 # detected path, debug port, injector, eligible pages
akit doctor                 # ask the live window what overlay is really running
akit locales                # list interface languages + which is active
akit locales zh-CN          # switch (applies within ~4s, no restart)
akit locales none           # leave Antigravity's own text alone
akit dict                   # active dictionary stats (entries / rules / prefixes / version)
akit feature list           # show feature toggles
akit feature disable context-meter     # turn one feature off (applies ~4s, no restart)
akit config --antigravity-path="C:\path\Antigravity.exe"   # pin the exe if auto-detect fails
akit config --context-limit=262144     # give the meter a window size to compute a %
akit install                # repoint your Antigravity shortcut to launch with the overlay (no console)
akit uninstall              # restore the original shortcut(s)
akit about                  # version + support links
```

`akit start` auto-detects `Antigravity.exe` from the running process, the uninstall
registry key, then common install paths (`%LOCALAPPDATA%\Programs\antigravity\...`).
If Antigravity is already open **without** a debug port, use `akit start --restart` —
a second plain launch just focuses the existing window (Electron single-instance).

### Choosing a language

Open Antigravity's **Settings** and use the **Interface language** row agy-kit
adds there (each language shown in its own script, plus `English` to opt out).
Clicking applies immediately and persists. The terminal is equivalent:
`akit locales <code>` (e.g. `zh-CN`, or `none`). `none` runs the overlay but replaces
no text, so the app reads exactly as Google shipped it. If the injector is not
running, the click still changes the open window, but the row notes it will not persist.

## How it works

```
akit start
  ├── launches Antigravity.exe  --remote-debugging-port=<random>   (native Chromium switch, not an env var)
  ├── connects to the DevTools endpoint on 127.0.0.1
  └── a resident injector installs engine.js + enabled features (+ dictionary data)
        └── a MutationObserver keeps the project groups present and, with a locale active,
            replaces English text nodes and placeholder/aria-label/title attributes
```

`Antigravity.exe` is never modified: signature, install directory and auto-update all
stay as shipped. Feature code and locale data are independent — run the kit for the
locale only, for the sidebar only, or both.

## Extending the dictionary

`assets/dictionaries/zh-CN.json` is
`{ version, language, entries: {en: text}, prefixes: [{from,to}], rules: [{pattern,out}] }`.
Matching is whole-string after whitespace normalisation: exact `entries` first, then
anchored `rules` (with `$1..$9` capture), then `prefixes`. Do **not** add proper nouns
or dynamic content as translation targets.

To find strings still in English, launch with the kit, then:

```
akit status                                  # note the debug port
PORT=<port> node tools/collect-strings.js    # -> JSON array of original English UI labels
```

Pick the real labels, translate them, add to the dictionary, bump `version`, open a PR.

## Limitations

- **Windows only.** The launch hook and shortcut installer are Windows-specific;
  macOS/Linux need a different channel.
- **Verified against App v2.38.0 and v2.39.0.** The i18n engine, the in-app language row and the
  credit-quota meter were checked live on the running app (translation persists across
  React re-renders; the meter reads `PlanStatus` correctly). The three features anchor to
  Antigravity's React + Zustand DOM (`agy-*` / Tailwind classes). Anchors are written
  defensively and degrade to a safe no-op on drift, but a future Antigravity restructure
  can stop a feature from appearing — `akit doctor` reports each feature's live state.
- **`context-meter` shows the account credit quota, not a context-window percentage**,
  because that is the live figure Antigravity exposes (`PlanStatus`). A per-turn context
  readout would need a field this build does not publish.
- **`sidebar-projects` is a no-op on App v2.38.0** — the registered-project list lives in
  the main process (`app_storage.json` → `projectsOrder`) and is not in the renderer store,
  so there is nothing for the overlay to list. It activates automatically if a future build
  publishes projects to the store; it never guesses from the plugin/skill/marketplace lists.
- **Native menus are out of reach.** The system-tray menu is rendered outside the page;
  a CDP overlay cannot localise it, so it stays English.
- **Launch through the kit.** Opening `Antigravity.exe` directly (or via a shortcut that
  was never repointed) has no debug port to attach to, so you get plain Antigravity.
- **Proper nouns are never translated**: Antigravity, model / provider / plugin names,
  paths.

## Security

`akit start` opens a DevTools port on `127.0.0.1` for as long as Antigravity runs; any
process running as you can drive the Antigravity UI through it. The port is random per
session, loopback-only, and never set as a system-wide environment variable. Code is only
ever sent to pages served by Antigravity's own hub origin. Dictionary files are validated
(shape, size, anchored regexes, nested-quantifier rejection) before they run. A default
install makes no network requests. Details in [SECURITY.md](SECURITY.md).

## Uninstall

```
akit stop
akit uninstall                    # restores your original Antigravity shortcut
del /q "%APPDATA%\agy-kit"   # optional: remove config, cache, logs
```

## Relationship to other projects

- [chentaoxing/Copilot-kit](https://github.com/chentaoxing/Copilot-kit) — the direct
  design parent (Rust runtime overlay for the GitHub Copilot desktop app).
- [chentaoxing/Cline-kit](https://github.com/chentaoxing/Cline-kit) — the design parent
  of the runtime-overlay idea, source of the always-listed-project sidebar and the
  context-meter approach.
- [kdczyz/antigravity-chinese](https://github.com/kdczyz/antigravity-chinese) and similar
  cover the language half; agy-kit overlaps them only on locales — its reason to
  exist is the project/sidebar behaviour, the packaging (reversible installer, path
  auto-detect, random port, feature toggles, `akit doctor`) and the Electron launch channel.

Design credit and provenance are recorded in [NOTICE](NOTICE).

## License

MIT — see [LICENSE](LICENSE). [NOTICE](NOTICE) records provenance. Unofficial project; no
proprietary code or assets shipped; English dictionary keys are the app's own UI labels,
translated values are original. Not affiliated with, endorsed by, or part of Google.
