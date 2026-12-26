# Vox I/O

A light, modern voice client for Windows that works with TS3 servers. The name is a working title; the app and its files are still called **Hamseda**.

> Unofficial. Not made by, affiliated with or endorsed by TeamSpeak Systems GmbH. "TeamSpeak" is their trademark.

- Echo cancelling and noise removal
- Only your own voice passes, once it has learned it
- Voice commands and push-to-talk
- Chat, soundboard and a music bot
- English first, Persian as a second language

It is early software. Voice on real servers is still being tested.

## Get an installer
Actions → Build → Run workflow. When it finishes, download `Hamseda-Setup` from that run. It is kept for 7 days.

## Build on Windows
```
winget install Rustlang.Rustup Kitware.CMake Git.Git NSIS.NSIS
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
powershell -ExecutionPolicy Bypass -File build.ps1
```
The result is `dist\Hamseda-Setup.exe`.

## Folders
- `core`: connection, audio, speaker recognition, voice commands, soundboard, music bot
- `src-tauri`: the Windows shell
- `ui`: the interface, plain HTML, CSS and JS with no build step
- `vendor/tsclientlib`: a patched copy of [tsclientlib](https://github.com/ReSpeak/tsclientlib)
- `test`: interface checks against a mock

The code is here to read, but it is not open source. All rights reserved, see `LICENSE.txt`. Third-party licences: `LICENSES.txt`.
