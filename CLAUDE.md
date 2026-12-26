# Working on this project

Unofficial TS3 client for Windows only. Rust engine (`core`) + Tauri 2 shell (`src-tauri`) + plain HTML/CSS/JS (`ui`, no build step). The owner, Sajjad, is a product designer: write to him in casual Persian, keep code and docs in English.

## His decisions
- English is the main language everywhere: app default, installer, docs. Persian is only a second language inside the app.
- Very light. No frameworks, no idle animation; drawing stops when nothing moves.
- Theme 1 (default) is `artech`, from his own design system (github.com/artechio/design-system). Theme 2 is `panel` (LED look). He likes theme 1 **as it is in this repo**. Futuristic, terminal, modern.
- Rejected: too minimal; a green/rainbow Discord look; 3D voxel emblems in place of avatars. Do not bring these back.
- The repository is public and the licence is GPL-3.0-or-later, so nobody can turn it into a closed product. Everything committed here is visible to the world: no server addresses, no private chat, no secrets. New dependencies must be GPL-compatible.
- Build only when he wants an installer.
- GitHub only builds the installer. Do not add tests to Actions; run them locally.
- The app is called **Vox I/O** (files: `VoxIO`). It was Hamseda up to 0.7; do not use that name, except where settings and the old install are migrated. "TeamSpeak" must not be in the product name or logo.
- The in-app downloads of the chat block .exe files, so hand over an installer as a zip.

## Checks (local)
- `cargo test -p voxio-core --lib` (14 tests)
- `python3 test/shots.py` runs the interface flows, `python3 test/shots.py themes` takes both themes in both languages. Needs Playwright; writes to /tmp/shots.
- Examples in `core/examples`: gate_eval, cmd_eval, worker_eval, spk_eval need sample recordings; parse feeds odd server messages to the library.

## How things work
- Audio: cpal → echo cancel/noise/gain (sonora) → RNNoise → speaker gate (GE2E LSTM in `voiceid.rs`) → Opus. Voice commands: MFCC templates + DTW (`voicecmd.rs`).
- Text: the Persian string is the key, English is in `ui/en.js`. A new string needs an entry there.
- `ui/artech.css` sits on top of `ui/app.css`.
- Version is in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `installer/voxio.nsi`.
- `vendor/tsclientlib` is patched: unreadable or missing values become defaults instead of dropping the whole message, and a move into an unknown channel still counts (`utils/ts-bookkeeping`).

## Open problem: voice on a real server
An older version sent and played no voice. It still thought he was in the default channel, which needs talk power, after the server had moved the user. The library patches above should fix the stale channel. **Not confirmed on a real server yet; ask how 0.7+ behaves.** If it still fails:
1. `core/src/net.rs` drops voice when `con.can_send_audio()` is false. Send unless muted or away and let the server decide.
2. tsclientlib ignores incoming unencrypted voice based on the local copy of the channel (`intern_can_receive_unencrypted_audio`). Only do so when the server is ForcedOn.
3. The strip says "Sending" even when talk power is missing. Show the reason.
4. Log how many voice packets went out and came in, and whether the microphone and speaker opened. The log is `log.txt` in the app config folder (Settings → Error log).
