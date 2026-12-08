# Security

agy-kit works by attaching to the Antigravity desktop app over the Chrome
DevTools Protocol (CDP), the same mechanism Electron itself exposes for debugging.

## What `akit start` does

- Launches `Antigravity.exe` with `--remote-debugging-port=<random>` passed as a
  native Chromium switch. The port is random per session, **loopback-only**
  (127.0.0.1), and never set as a system-wide environment variable.
- Spawns a resident injector that talks to that port and installs a JavaScript
  overlay into the app's own hub page (origin `https://127.0.0.1:<port>`).
- `Antigravity.exe` and `language_server.exe` are never modified: signature,
  install directory and auto-update all stay as shipped.

## Threat model

- While a debug port is open, **any process running as you can drive the
  Antigravity UI through it.** This is inherent to CDP and is the same exposure
  as running the app under DevTools. The port only exists for the lifetime of a
  session started through the kit; `akit stop` ends the injector, and closing
  Antigravity closes the port.
- Code is only ever sent to pages whose host matches `page_origin` (default
  `127.0.0.1`), i.e. pages served by Antigravity's own hub. The `data:` loading
  splash and `plugin://` webviews are not eligible.
- Dictionary files (bundled or a local override under `%APPDATA%\agy-kit`)
  are validated before use: shape, entry/value length caps, and every regex rule
  must be anchored (`^…$`) and free of nested quantifiers, so a malformed or
  adversarial file cannot hang or escape the overlay.
- **A default install makes no network requests.** Remote dictionary auto-update
  is off by default (`auto_update: false`) because no update URL is published yet.

## Not in scope

- The overlay runs inside a page that already has the app's full privileges; it
  is not a sandbox boundary. Treat it as "you driving your own app".
- Native OS menus (the system-tray context menu) are rendered outside the page
  and are out of reach of a CDP overlay; they cannot be localised here.

## Reporting

Report vulnerabilities privately via the repository's security advisory channel.
Do not open a public issue.
