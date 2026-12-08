# WhatsTauri

WhatsApp for **Hyprland + Noctalia**, built with Rust, Tauri 2 and WebKitGTK. No Chromium.

It runs the official WhatsApp Web, unchanged, so everything works the way it does in the
browser (sync, status, channels, calls) and the account is never at risk. Around it, it
adds what makes it feel like a native app.

## Install (Fedora)

```sh
sudo dnf copr enable omarmaarouf18/whatstauri
sudo dnf install whatstauri
```

Updates come with `sudo dnf upgrade` (and `hd update`). Only commits that passed CI are
packaged.

Then add the lines from `/usr/share/whatstauri/whatstauri.lua` to `~/.config/hypr/user.lua`
(start at login, `Super+W`), or add the shortcut in **HyprSettings → Keyboard Shortcuts**.

## What it does

**Feels native**

| | |
|---|---|
| Start | Opens straight into WhatsApp's own dark or light loading screen; no white flash |
| Window | Remembers its size; closing hides it and messages keep coming; **Quit** in the tray quits |
| Notifications | Shown by Noctalia; one per chat, updated instead of piling up; none for the chat you're looking at; clicking opens that chat |
| Attention | A new message marks the window urgent, so Hyprland highlights its workspace |
| Tray | Icon in Noctalia's bar with an unread dot; Show or Hide, Reload, Quit |
| Files | Drag files from the file manager into a chat; downloads go to `~/Downloads` |
| Typing | Spell checking in your system language, English and Arabic |
| Right-click | Copy, paste, spelling and link actions only; no browser items |
| Links | Open in your browser |
| Graphics | Uses whatever GPU mode is active; it never forces one |

**Fits any tile size**

| Window width | Layout |
|---|---|
| under 720px | One pane, like the phone: the chat list, then the chat full width with a back arrow (`Alt+←`) |
| under 480px | The icon rail on the left is hidden too |
| 720 to 1400px | Two panes, sidebar about 30% |
| over 1400px | Messages keep a readable width in the middle |

`Ctrl +`, `Ctrl -` and `Ctrl 0` zoom; the zoom is remembered. WhatsApp's own minimum width is
removed, so it never scrolls sideways. WhatsApp's look is not changed.

## Commands

| Command | |
|---|---|
| `whatstauri` | Open, or bring the running one to the front |
| `whatstauri --toggle` | Show it, or hide it if it's already in front (for `Super+W`) |
| `whatstauri --hidden` | Start in the background (for login) |

## Security

The page gets no access to the app: no Tauri IPC, no capabilities. Notifications and the
unread count are handled in Rust from WebKit's own signals. Mic, camera, screen sharing
and notifications are allowed only for WhatsApp's own pages; any other site opens in your
browser.

## How it stores settings

- `~/.local/share/io.github.omarmaarouf18.WhatsTauri/`: the WhatsApp session (log in once)
  and the window size.
- `~/.config/whatstauri/user.css`: yours, for any tweak. Never written by the app or the
  package; loads last and applies live.

## Develop

```sh
sudo dnf install rust cargo webkit2gtk4.1-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free
cargo run
cargo test
./install.sh   # optional: a local build in ~/.local, without the package
```

Dev builds have right-click → **Inspect**, and `Ctrl+Shift+F12` saves
`~/Downloads/whatstauri-inspect.json`: the page layout (tags, ids, roles, sizes) and
WhatsApp's CSS variables, to fix a layout selector after WhatsApp changes its page. It never
includes message text, names, numbers or labels.

| File | |
|---|---|
| `src/main.rs` | Window, tray, notifications, permissions, WebKit settings |
| `inject/base.css` | The responsive layout and the back arrow |
| `inject/layout.js` | Finds WhatsApp's columns from stable ids and switches layouts by width |
| `inject/inspect.js` | Dev builds only: the inspect dump |
| `data/` | Desktop entry, AppStream metainfo, Hyprland snippet |
| `whatstauri.spec`, `.copr/Makefile` | The Fedora package (COPR builds it from `stable`) |
| `tools/publish.sh` | One-time setup of GitHub, CI and COPR |

## Publishing (once)

`./tools/publish.sh` does everything: installs `gh` and `copr-cli`, logs in to GitHub and
COPR, creates the COPR project and package, creates the GitHub repo and pushes, waits for CI,
runs the first COPR build, saves the COPR token as a CI secret, and installs the package.
Safe to run again.

## Releasing

Push to `main`. CI tests and builds on Fedora; if it passes, `stable` moves forward and COPR
builds a new package from it. Every commit gets a higher release number, so `dnf upgrade`
picks it up. Bump `version` in `Cargo.toml` (and the metainfo release list) for a new
version.

## Troubleshooting

| What happened | What to do |
|---|---|
| Black or flickering window | `WEBKIT_DISABLE_DMABUF_RENDERER=1 whatstauri` |
| "Browser not supported" | Update the Safari version in `USER_AGENT` in `src/main.rs` |
| Clicking the tray icon does nothing | Expected on Linux (AppIndicator); use its menu or `--toggle` |
| No video in chats | `sudo dnf install gstreamer1-plugin-libav` (RPM Fusion) |

Not affiliated with WhatsApp or Meta.
