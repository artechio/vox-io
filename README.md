<img src="brand/voxio-logo-artech.svg" width="160" alt="Vox I/O">

# Vox I/O

A light, modern voice client for Windows that works with TS3 servers.

> Unofficial. Not made by, affiliated with or endorsed by TeamSpeak Systems GmbH. "TeamSpeak" is their trademark.

- Noise removal, and echo cancelling that steps aside once it is sure there is no echo; an echo from somebody else is noticed and removed on your side, too
- Only your own voice passes, once it has learned it
- Voice commands and push-to-talk
- Voice changer: robot, walkie-talkie, cave, underwater, deep, high
- Your own entrance sound, and music that steps back while somebody talks
- Noise removal for the people you listen to, when their own client did not do it
- Shows others on Vox I/O which game you are in; can be switched off
- Mini player: a small window that stays on top, with who is talking, microphone, volume and music
- Can keep running next to the clock when you close it
- Game overlay: who is talking, on top of the game. Pick the place, size, opacity and what it shows; clicks go through it, and nothing is put into the game
- Every server you have been on stays at the edge, right or left, one click to switch; a server without an icon gets its own sign
- Chat, a soundboard with 72 well-known sounds from myinstants.com in groups and 42 clips of its own (add your own files and groups, or search myinstants.com from inside; everything is brought to the same loudness, so nothing screams), and a music bot. The bot plays files, web streams, or the sound of a running program such as Spotify or a browser with SoundCloud (Windows 10 2004 or newer)
- Switch off music bots and soundboards for yourself, all of them or one person's
- A picture for yourself. The server keeps it, so everybody there sees it, also with the official client
- Invite people to a Steam game
- For admins: kick, ban, move, groups, talk permission, admin keys. The server decides who may do what
- Several identities; import yours from the official client and your rights come along
- Notifications as sounds, spoken, or from Windows
- Six themes: Artech, LED, Light, Amber, Blueprint, Ink
- English first, Persian as a second language

It is early software. Voice works on a real server; many other parts have not been tried widely yet.

Sponsored by [Artech I/O Studio](https://artechio.com). You can [support the project](https://reymit.ir/artechio), too.

## Get an installer
Download the zip from [Releases](https://github.com/artechio/vox-io/releases) and run the setup inside it.

The app asks GitHub for a newer release when it starts and every six hours, and installs it only when you say so.

For a build of the latest code: Actions → Build → Run workflow. When it finishes, download `VoxIO-Setup` from that run. It is kept for 7 days.

## Build on Windows
```
winget install Rustlang.Rustup Kitware.CMake Git.Git NSIS.NSIS
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
powershell -ExecutionPolicy Bypass -File build.ps1
```
The result is `dist\VoxIO-Setup.exe`.

## Something wrong?
Settings → Report a bug opens an issue with the log, without addresses and names. See [CONTRIBUTING](CONTRIBUTING.md) and [SECURITY](SECURITY.md).

## Folders
- `core`: connection, audio, speaker recognition, voice commands, soundboard, music bot
- `src-tauri`: the Windows shell
- `ui`: the interface, plain HTML, CSS and JS with no build step
- `vendor/tsclientlib`: a patched copy of [tsclientlib](https://github.com/ReSpeak/tsclientlib)
- `test`: interface checks against a mock

## Licence
Copyright (C) 2026 Sajjad Taghizade, Artech I/O. GPL-3.0-or-later, see `LICENSE`: you may use, study, change and share it, and anything you distribute that is built on it must be open under the same licence. Third-party parts keep their own licences, listed in `LICENSES.txt`.
