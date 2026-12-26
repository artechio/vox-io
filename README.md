# Vox I/O

A light, modern voice client for Windows that works with TS3 servers.

> Unofficial. Not made by, affiliated with or endorsed by TeamSpeak Systems GmbH. "TeamSpeak" is their trademark.

- Echo cancelling and noise removal
- Only your own voice passes, once it has learned it
- Voice commands and push-to-talk
- Noise removal for the people you listen to, whatever client they use
- Shows others on Vox I/O which game you are in; can be switched off
- Saved servers as tabs, one click to switch; a server without an icon gets its own sign
- Chat, soundboard and a music bot
- English first, Persian as a second language

It is early software. Voice on real servers is still being tested.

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

## Folders
- `core`: connection, audio, speaker recognition, voice commands, soundboard, music bot
- `src-tauri`: the Windows shell
- `ui`: the interface, plain HTML, CSS and JS with no build step
- `vendor/tsclientlib`: a patched copy of [tsclientlib](https://github.com/ReSpeak/tsclientlib)
- `test`: interface checks against a mock

## Licence
Copyright (C) 2026 Sajjad Taghizade, Artech I/O. GPL-3.0-or-later, see `LICENSE`: you may use, study, change and share it, and anything you distribute that is built on it must be open under the same licence. Third-party parts keep their own licences, listed in `LICENSES.txt`.
