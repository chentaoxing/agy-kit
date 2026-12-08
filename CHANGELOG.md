# Changelog

All notable changes to agy-kit are documented here.

## [0.1.1] - 2026-12-09

- **Verified against App v2.39.0** (after an in-app auto-update) and refreshed the dictionary
  for it. The update added a first-run consent screen ("One last thing before getting
  started…") plus a few casing/wording drifts; **zh-CN grew to 367 entries (v9)** and every
  locale was realigned to the same 367 keys. New strings: the consent heading + intro, the
  three feature blurbs ("Optimized for you" / "Built to help, not hurt" / "You are in
  control" descriptions), the data-collection consent sentence (incl. its link-split
  fragments and the standalone "and"), the newsletter opt-in, `Search Settings` (capital
  variant) and the reworded terminal-sandbox note.
- **All interface languages brought to full parity with zh-CN**: `zh-TW`, `ja`, `ko` and
  `vi` now carry the **same 367 keys** (previously 48–50), each with its own localized
  rules and prefixes, generated aligned to the zh-CN key order so nothing falls through to
  English. Machine-assisted and not reviewed by native speakers — terminology PRs welcome.
- **Kit-chrome labels localized too**: the in-app language row, the usage meter and the
  projects section now render in all five languages (previously only zh-CN had them;
  every other locale fell back to English).
- **zh-CN dictionary swept screen-by-screen against the live app** (Settings tree, top-bar
  menus, Automations, Plugins/Customizations): added the Appearance items (`Chat Layout`,
  `Conversation width` + `Narrow / Wide / Fill`, `Screen reader mode`,
  `Context and quota indicator`, `Accessibility`), the Models page (`API Keys`,
  `Gemini API Key`, `Enter API key`, `Your plan:`, `Gemini Models`, `Weekly Limit Remaining`),
  the Conversations page header + token-breakdown help, the Customizations chrome
  (`Marketplace`, `Installed`, `Featured`, `Details`, `Search customizations…`), the
  Automations empty-state buttons, the top-bar menu items (`Create Project`,
  `Command Palette`, `Check for Updates`, `Version …` via a prefix), and Google's built-in
  integration-catalog descriptions.
- **Known English left on purpose**: product/brand names, file paths, hex colours, key names,
  units, relative times, and user-installed skill descriptions. Also strings that React splits
  across inline styled spans/links — the `No {noun} yet` empty states and the Google AI Studio
  key help sentence — stay whole-English, because node-level matching cannot compose them
  without producing half-translated text; the marketplace `Add` button is likewise left English
  to avoid colliding with that sentence's leading fragment.

## [0.1.0] - 2026-12-08

First release: the runtime-overlay approach from Copilot-kit / Cline-kit, adapted
for the **Google Antigravity desktop app** on Windows (Electron 44).

Verified against **Antigravity App v2.38.0**.

### Added

- **Electron / CDP core**: launches `Antigravity.exe` with a random loopback
  `--remote-debugging-port`, connects to the hub page (`https://127.0.0.1:<port>`)
  and keeps a resident injector attached. No patched binary.
- **i18n locale packs** (`language`): whole-string replacement only, so model,
  provider and plugin names, code and user content are never mangled. Ships
  **zh-CN** (harvested from the live app, proofread) plus **zh-TW / ja / ko / vi**
  (machine-assisted core, unreviewed).
- **In-app language row** (`language-picker`): an "Interface language" row added to
  Antigravity's own Settings; clicking switches the whole window on the spot and
  the resident injector persists the choice.
- **Always-listed projects** (`sidebar-projects`): reads the project list from the renderer
  store via the React fiber and appends missing project groups, driving Antigravity's own
  project selector. **Verified as a safe no-op on App v2.38.0** — the registered-project list
  lives in the main process (`app_storage.json` → `projectsOrder`) and is not published to the
  renderer store on this build, so there is nothing to list; it activates automatically if a
  future build exposes projects, and never guesses from the plugin/skill/marketplace registries.
- **Context / usage meter** (`context-meter`): a composer-bar readout of the account **credit
  quota** — used% and remaining — read live from Antigravity's own `PlanStatus`
  (`usedPromptCredits` / `availablePromptCredits`, plus Flow). Antigravity does not expose a
  per-turn context-window number, so this is the honest, published "room left" figure; the
  meter hides itself when no plan data is reachable. **Verified live on App v2.38.0.**
- **Ops commands**: `start [--restart]`, `stop`, `status`, `doctor`, `locales`,
  `dict`, `feature enable|disable|list`, `config`, `install`, `uninstall`, `about`.
- **Reversible installer** (`akit install`): repoints your Antigravity shortcut at
  a hidden no-console launcher; `akit uninstall` restores it.
- `tools/collect-strings.js`: harvest the still-English UI labels over CDP to grow
  a dictionary.

### Notes

- Windows only (the launch hook and shortcuts are Windows-specific).
- Feature DOM anchors are React/Zustand + `agy-*` Tailwind classes and are
  intentionally defensive; Antigravity updates can drift them and `akit doctor`
  reports per-feature state.
