# Working on this project

Unofficial TS3 client for Windows only. Rust engine (`core`) + Tauri 2 shell (`src-tauri`) + plain HTML/CSS/JS (`ui`, no build step). The owner, Sajjad, is a product designer: write to him in casual Persian, keep code and docs in English.

## His decisions
- English is the main language everywhere: app default, installer, docs. Persian is only a second language inside the app.
- Very light. No frameworks, no idle animation; drawing stops when nothing moves.
- The default theme is `artech` (his choice, since 0.12); whoever already picked one keeps it. `panel` is the LED look, `light` (`ui/light.css`) the same in daylight. `artech` follows his own design system (github.com/artechio/design-system) and artechio.com: black, hairlines, pill switches, white main buttons, green only for what is on or being heard, a voice drawn with the bars of the logo (`reeds` in `app.js`), headings in `ui/display.woff2` (a cut of Mona Sans, renamed as its licence asks). `amber`, `blueprint` and `ink` are in `ui/themes.css`. Futuristic, terminal, modern.
- Rejected: too minimal; a green/rainbow Discord look; 3D voxel emblems in place of avatars. Do not bring these back.
- The repository is public and the licence is GPL-3.0-or-later, so nobody can turn it into a closed product. Everything committed here is visible to the world: no server addresses, no private chat, no secrets. New dependencies must be GPL-compatible.
- Servers stand at the right edge like in Discord, in both languages, and stay until the user removes them. A setting puts them at the left (`data-rail`).
- People: a click writes to them (on yourself: microphone on or off, on the bot: music), the right button opens the menu. Dragging a name moves the person.
- Build only when he wants an installer.
- GitHub only builds the installer. Do not add tests to Actions; run them locally.
- The app is called **Vox I/O** (files: `VoxIO`). It was Hamseda up to 0.7; do not use that name, except where settings and the old install are migrated. "TeamSpeak" must not be in the product name or logo.
- The in-app downloads of the chat block .exe files, so hand over an installer as a zip.

## Checks (local)
- `cargo test -p voxio-core --lib` (54 tests)
- `python3 test/shots.py` runs the interface flows, `python3 test/shots.py themes` takes all themes in both languages. Needs Playwright; writes to /tmp/shots.
- `python3 test/features.py [names]` checks single features (pictures, chat, server rail, channel passwords, moderation, settings).
- `echo_eval` in `core/examples` shows what echo removal does to real speech; compare with PESQ. Others there: gate_eval, cmd_eval, worker_eval, spk_eval need sample recordings; parse feeds odd server messages to the library.

## How things work
- Audio: cpal (loudest channel, never a mix) → echo cancel/noise/gain (sonora) → RNNoise → speaker gate (GE2E LSTM in `voiceid.rs`) → Opus. Voice commands: MFCC templates + DTW (`voicecmd.rs`).
- Echo: the canceller ruins the voice when others talk and there is no echo (headset; PESQ 1.1-1.5 instead of about 4), but an echo that gets through is worse. So it is on from the start and `echo.rs` lets the plain path in (8 ms late to match) only after about 6 s in which others talk, the user is silent and nothing comes back; at once if Windows calls the output headphones. An echo found later, or another device, brings the canceller back. The echo is measured against the user's own voice, never against the speaker: a quiet microphone is made louder afterwards. 0.11.0 did it the other way round (canceller only after an echo was found) and a tester with loudspeakers sent everybody's voice back. **The fix is measured in simulated rooms, not confirmed by the tester yet.**
- Echo of somebody else, automatic (`undo_in`, `Back::new(true)`): `back.rs` listens to everybody but mutes only after the same delay stood out for a while (`PROVEN`, `PROOF`, `HEARD`), and stops when it is gone (`OVER`). Simulated with real voices: 3 of 792 pairs without an echo were taken for one for a moment, at most 2 % of the voice lost; a loud echo is found after about 12 s of a normal conversation, a faint one often not. Then the Vox I/O client it comes from is told with a plugin command (`vox-io` / `echo`, only within a channel), which brings its canceller back (`EchoWatch::told`), or says to switch it on. **Not tried on a real server, the plugin command neither.**
- Echo of somebody else (`back.rs`, `NetCmd::Undo`), by hand: finds the delay by comparing the syllables of the sent voice with theirs, and the same for the voices of everybody else, which their loudspeaker plays too; then mutes what is no louder than the expected echo. It needs about 4 s (simulated). Up to the first 0.12.0 build only the user's own voice was found, after 13-39 s, and testers heard no difference. How loud the echo is gets learned only while the echo is what is heard. Weak spot: loud music that comes back while the person talks takes part of their voice with it. When both talk at once, part of their voice goes with it. **Not tried on a real server.**
- The gate keeps up to 160 ms before it opened (not with push-to-talk). Only "only my voice" catches up through `Held`; hurrying roughens the start of a phrase.
- Voice commands: three takes in a row are more alike than the same words later, so the limit has a floor (`FLOOR` in `voicecmd.rs`). The last take is kept to be played back.
- Own ears: `hear_music`, `hear_fx` in the audio settings and `NetCmd::Board` for one person. A client marks its voice as OpusMusic while its soundboard plays; the bot announces itself as `vox-io-bot`. **The switch of codec in the middle of a voice is not tried on a real server.**
- Windows notifications: `src-tauri/src/toast.rs`, only while the window is not in front. **Not tried on Windows yet.**
- Noise of others: `Clean` in `audio.rs`, one RNNoise per speaker. It is cleaned once, where it is made: skipped for OpusMusic and for Vox I/O clients (metadata `vox-io`), unless they switched their own removal off and say so (`vox-io raw`; up to 0.13 that word is unknown and hides their game). The menu of a person has Auto, On and Off for noise and echo (`prefs.clean`, `prefs.undo`: nothing, true, false).
- UI files: `app.js` is the main one, `extra.js` holds settings, notifications, invitations, moderation and the bug report. A new theme needs an entry in `THEMES` (`app.js`) and a block in `themes.css`; light ones get `light.css` through `data-mode=light`.
- Identities: `core/src/ids.rs`, stored encrypted in `identities.json`. The old `identity.json` stays as it was. Import and export use the official client's .ini.
- Moderation: `NetCmd::Kick`, `Ban`, `Group`… The app shows every action to everybody; the server refuses what is not allowed.
- Sound of a program: `core/src/apps.rs` (WASAPI process loopback), queue entry `app:<pid>:<name>`. The bot is then silent for the user, who already hears the program. Spotify is DRM-locked and SoundCloud wants a secret API key, so links cannot be played directly. He tried 0.10.0 and heard nothing; now it listens to the first process of the program instead of the helper, and the music panel says whether sound arrives. **Not confirmed.**
- Soundboard: `PADS` and `KINDS` in `app.js`, seven groups of six; the clips are made in `core/src/board.rs` and `sounds.rs`, all about equally loud. He wants it fun but never annoying: every clip from outside goes through `core/src/even.rs` (one loudness, screams held down).
- Sounds from the web: `core/src/find.rs` reads the pages of myinstants.com (no interface for programs there), the button "Find more" in the soundboard (`FIND`, `drawFound`). A click plays only to the user, "Add" stores it in `sounds/` next to the settings (`pad.src`). Nobody's clips are shipped with the app: they belong to others. If the search finds nothing at all, the site changed: `cargo run -p voxio-core --example find_eval -- <folder> bruh`. Tried against the real site from the cloud, not on Windows yet.
- Soundboard: `pad.kind` is a key of `KINDS` or the name of a group the user made; an empty group is not shown. New built-in clips join old settings once (`padSet`, 3 by now). **The clips were checked by spectrogram and level only; nobody has listened to them.**
- Pictures of people: `core/src/face.rs` and `ui/face.js`, kept by the server as TS3 does it (file `/avatar`, its MD5 in `client_flag_avatar`, fetched as `/avatar_<uid>`), so the official client sees them too. One transfer at a time, asked for once a second at most. `prefs.face` is the user's own (256 px JPEG, may be empty); `prefs.faceGone` holds the sums of those taken away, so each server loses them on the next visit but keeps one set with another client. `av` in `app.js` draws picture or letter. A name has a direction of its own (`dir=auto`), so space beside a picture is given with left and right, not start and end. **Not tried on a real server.**
- Notification sounds: `note` in `sounds.rs`; a mix entry starting with `~` is the app's own sound and also plays when others are off.
- Log: `core/src/report.rs` shortens it while writing and takes private things out before a bug report.
- Steam: number and name come from `appmanifest_*.acf`. `open_link` opens only `steam://run/<n>` and `steam://joinlobby/<n>/<n>/<n>`.
- Game beside the name: `core/src/game.rs` judges the foreground program by its path, `watch_game` in `main.rs` looks every 5 s. It travels in the client metadata (`vox-io app=… game=…`) through `clientupdate`, an attribute added to the vendored declarations. **Not confirmed that a real server passes the change on.**
- Game overlay: `src-tauri/src/overlay.rs` is a second window (`overlay`: click-through, never focused, made only while a game runs or it is set to "always"), `ui/overlay.html` + `overlay.js` its page, `ui/over.js` its settings and what is sent to it. Nothing is injected into the game, so exclusive fullscreen covers it. Show and hide it only through `sys::show_above`; tauri's own `show` may take the focus from the game. **Not tried on Windows yet.**
- Mini player: the same window made small (`src-tauri/src/mini.rs`, `ui/mini.js`, `mini.css`); any `showModal` brings the big one back. Icon next to the clock: `tray.rs`, Windows only, kept in step by `drawTray`. The close button quits unless `prefs.shut` is `tray`. A second start brings the first one forward (single-instance plugin), so two copies cannot run side by side. **Neither tried on Windows yet.**
- Lines in the log about people: `note(tab, text, icon)`; the icon names are keys of `I`.
- Server icons: the server's own icon is fetched after connecting (`icon` event, stored small in the settings); without one `badge` in `app.js` makes a 5×5 lamp sign from the address, the same for everybody.
- Updates: `core/src/update.rs` reads GitHub releases. A release must have the asset `VoxIO-Setup.exe` (exact name) and a tag like `v0.9.0`; the checksum comes from GitHub. The installer gets `/S /UPDATE`, waits for the app to close and opens it again. Pre-releases count.
- By hand: `aboutRow` in the settings. Virus scanners: 0.13.0 was called `Wacatac.B!ml` by Microsoft and one more by Trapmine on VirusTotal (2 of 70, both machine guesses, the file is the one GitHub built). The installer is not signed. What helps: report it to Microsoft as a mistake, sign it (SignPath is free for open source); since then the installer says who made it.
- A cloud session may not create releases; he publishes them himself.
- Text: the Persian string is the key, English is in `ui/en.js`. A new string needs an entry there.
- `ui/artech.css` sits on top of `ui/app.css`.
- Sponsor: Artech I/O Studio, artechio.com. The app must say so (start page, settings, installer, README).
- The logo is Artech green (#00c49a) by default, also with the LED theme; other themes lend it their colour, at run time also in the taskbar (`paintLogo` in `extra.js`, `sys::icon`).
- Logo and icon: `brand/logo.py` holds the equations and writes the SVG files, `brand/icons.py` makes `src-tauri/icons` from them. Icons under 48 px have five bars instead of seven.
- Version is in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `installer/voxio.nsi`.
- `vendor/tsclientlib` is patched: unreadable or missing values become defaults instead of dropping the whole message, and a move into an unknown channel still counts (`utils/ts-bookkeeping`).

## Voice on a real server
Works: a tester's log of 0.10.0 shows voice both ways. The tester's microphone (laptop, built in) sounded dull, scratchy and far away. Fixed since, **not confirmed by the tester yet**: echo removal without an echo, hurried phrase starts, channels mixed together, the microphone thread starved by games (cpal `realtime`, 100 ms buffer), silence put into late sound. If it still sounds bad, `log.txt` (Settings → Error log) now says:
- device, rate and channels of microphone and speaker,
- every 30 s: packets each way, and at the mic: peak, clipped samples, losses. Many clipped samples mean the level or boost in Windows is too high; the strip says so too.

How to read it when voice fails: 0 sent with a loud mic → our gate; sent but unheard, talk power too low → server permission; received but silent → "unplayable" or the speaker; 0 received while others talk → network or server.

A cloud session cannot test this: its network blocks UDP.
