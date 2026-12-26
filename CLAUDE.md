# Working on this project

Unofficial TS3 client for Windows only. Rust engine (`core`) + Tauri 2 shell (`src-tauri`) + plain HTML/CSS/JS (`ui`, no build step). The owner, Sajjad, is a product designer: write to him in casual Persian, keep code and docs in English.

## His decisions
- English is the main language everywhere: app default, installer, docs. Persian is only a second language inside the app.
- Very light. No frameworks, no idle animation; drawing stops when nothing moves.
- The default theme is `panel` (LED look) for now; he will design the next one with Stitch. `light` (`ui/light.css`) is the LED look in daylight. `artech` comes from his own design system (github.com/artechio/design-system); he asked for it to be redone after a Stitch design, which has not reached this repo yet. `amber`, `blueprint` and `ink` are in `ui/themes.css`. Futuristic, terminal, modern.
- Rejected: too minimal; a green/rainbow Discord look; 3D voxel emblems in place of avatars. Do not bring these back.
- The repository is public and the licence is GPL-3.0-or-later, so nobody can turn it into a closed product. Everything committed here is visible to the world: no server addresses, no private chat, no secrets. New dependencies must be GPL-compatible.
- Servers stand at the right edge like in Discord, in both languages, and stay until the user removes them.
- Build only when he wants an installer.
- GitHub only builds the installer. Do not add tests to Actions; run them locally.
- The app is called **Vox I/O** (files: `VoxIO`). It was Hamseda up to 0.7; do not use that name, except where settings and the old install are migrated. "TeamSpeak" must not be in the product name or logo.
- The in-app downloads of the chat block .exe files, so hand over an installer as a zip.

## Checks (local)
- `cargo test -p voxio-core --lib` (25 tests)
- `python3 test/shots.py` runs the interface flows, `python3 test/shots.py themes` takes all themes in both languages. Needs Playwright; writes to /tmp/shots.
- `python3 test/features.py` checks single features (chat, server rail, channel passwords, moderation, settings).
- Examples in `core/examples`: gate_eval, cmd_eval, worker_eval, spk_eval need sample recordings; parse feeds odd server messages to the library.

## How things work
- Audio: cpal → echo cancel/noise/gain (sonora) → RNNoise → speaker gate (GE2E LSTM in `voiceid.rs`) → Opus. Voice commands: MFCC templates + DTW (`voicecmd.rs`).
- The gate keeps the 160 ms before it opened (not with push-to-talk) and catches up through `Held`.
- Noise of others: `Clean` in `audio.rs`, one RNNoise per speaker. Skipped for OpusMusic and for Vox I/O clients, which announce themselves with the metadata `vox-io`; one person can be switched by hand.
- UI files: `app.js` is the main one, `extra.js` holds settings, notifications, invitations, moderation and the bug report. A new theme needs an entry in `THEMES` (`app.js`) and a block in `themes.css`; light ones get `light.css` through `data-mode=light`.
- Identities: `core/src/ids.rs`, stored encrypted in `identities.json`. The old `identity.json` stays as it was. Import and export use the official client's .ini.
- Moderation: `NetCmd::Kick`, `Ban`, `Group`… The app shows every action to everybody; the server refuses what is not allowed.
- Sound of a program: `core/src/apps.rs` (WASAPI process loopback), queue entry `app:<pid>:<name>`. The bot is then silent for the user, who already hears the program. Spotify is DRM-locked and SoundCloud wants a secret API key, so links cannot be played directly. **Not tried on Windows yet.**
- Notification sounds: `note` in `sounds.rs`; a mix entry starting with `~` is the app's own sound and also plays when others are off.
- Log: `core/src/report.rs` shortens it while writing and takes private things out before a bug report.
- Steam: number and name come from `appmanifest_*.acf`. `open_link` opens only `steam://run/<n>` and `steam://joinlobby/<n>/<n>/<n>`.
- Game beside the name: `core/src/game.rs` judges the foreground program by its path, `watch_game` in `main.rs` looks every 5 s. It travels in the client metadata (`vox-io app=… game=…`) through `clientupdate`, an attribute added to the vendored declarations. **Not confirmed that a real server passes the change on.**
- Server icons: the server's own icon is fetched after connecting (`icon` event, stored small in the settings); without one `badge` in `app.js` makes a 5×5 lamp sign from the address, the same for everybody.
- Updates: `core/src/update.rs` reads GitHub releases. A release must have the asset `VoxIO-Setup.exe` (exact name) and a tag like `v0.9.0`; the checksum comes from GitHub. The installer gets `/S /UPDATE`, waits for the app to close and opens it again. Pre-releases count.
- A cloud session may not create releases; he publishes them himself.
- Text: the Persian string is the key, English is in `ui/en.js`. A new string needs an entry there.
- `ui/artech.css` sits on top of `ui/app.css`.
- Sponsor: Artech I/O Studio, artechio.com. The app must say so (start page, settings, installer, README).
- The logo is Artech green (#00c49a) by default, also with the LED theme; other themes lend it their colour, at run time also in the taskbar (`paintLogo` in `extra.js`, `sys::icon`).
- Logo and icon: `brand/logo.py` holds the equations and writes the SVG files, `brand/icons.py` makes `src-tauri/icons` from them. Icons under 48 px have five bars instead of seven.
- Version is in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `installer/voxio.nsi`.
- `vendor/tsclientlib` is patched: unreadable or missing values become defaults instead of dropping the whole message, and a move into an unknown channel still counts (`utils/ts-bookkeeping`).

## Open problem: voice on a real server
An older version sent and played no voice. It still thought he was in the default channel, which needs talk power, after the server had moved the user. Fixed in the code, **not confirmed on a real server yet; ask how 0.9.0 or later behaves**:
- Vendored library: unreadable values no longer drop a message, so the channel stays current. Incoming voice is judged by our own mute setting, and unencrypted voice is refused only when the server is ForcedOn.
- `core/src/net.rs` sends unless muted or away; talk power is left to the server. A mute pressed while connecting is sent once connected.
- The strip says so when talk power is missing or he is away.
- `log.txt` (Settings → Error log) has: mic/speaker open or why not, talk power and encryption of the current channel, first packet each way, and counts every 30 s while they change.

How to read the log if it still fails: 0 sent with a loud mic → our gate; sent but unheard, talk power too low → server permission; received but silent → "unplayable" or the speaker; 0 received while others talk → network or server.

A cloud session cannot test this: its network blocks UDP.
