<p align="center"><a href="https://github.com/artechio/vox-io/releases/latest"><img src="brand/readme/cover.png" alt="Vox I/O: Hear your team. Not their keyboard. Free, for Windows. Opens the latest release."></a></p>

<h1 align="center">Vox I/O</h1>

<p align="center">
  <a href="https://github.com/artechio/vox-io/releases/latest"><b>Download for Windows</b></a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What’s new</a> &nbsp;·&nbsp;
  <a href="https://github.com/artechio/vox-io/issues/new/choose">Report a bug or suggest an idea</a>
</p>

Vox I/O is a voice client for Windows that connects to TeamSpeak 3 servers. Your friends can stay on the official client, and you still hear each other. No server yet? The start page walks you through setting one up.

It cleans up voices, yours and theirs, and brings a soundboard, a music bot and a game overlay. The installer is about 9 MB, and there is no account to make.

> **Unofficial.** Not made by, affiliated with or endorsed by TeamSpeak Systems GmbH. “TeamSpeak” is their trademark.

![A channel with five people: the one who is talking stands large in the middle, with the chat beside it](brand/readme/app.png)

## What it does

### You sound better
- **One click sets up your sound.** Stay quiet for three seconds, talk for seven, and it picks the settings, the microphone level in Windows included. Compare before and after, or undo it.
- **Noise and echo removal.** Echo removal steps aside once it is sure there is no echo, so that it does not cost you quality.
- **Studio voice** evens out the tone and volume of your voice before others hear it.
- **Only my voice.** Teach it your voice, and it keeps the TV and the person next to you out while you are silent.
- Push to talk, voice commands, and a voice changer: robot, walkie-talkie, cave, underwater, deep, high.

### They sound better, too
- **Clean up others.** Removes noise and echo when somebody’s own client lets them through.
- **Whose fault is it?** When a voice breaks up, it tells you if the line is theirs, yours or the server’s.
- **What did they say?** A key of your choice plays the last ten seconds again.
- Make a dull voice clearer, set a volume for each person, or place each voice in a different spot in your headphones.

### Made for playing together
- **Game overlay:** a small window on top of the game that shows who is talking. You choose its place, size and opacity. Clicks go through it, and nothing is injected into the game. It needs windowed or borderless mode; exclusive fullscreen covers it.
- **Soundboard** with 72 well-known sounds from myinstants.com, 42 of our own, your files, and whatever else you find there: search the site inside the app and put each sound into the group you like. Everything plays at the same loudness, so nothing screams.
- **Music bot** plays files, web streams or the sound of a running program. For listeners on Vox I/O it gets quieter while somebody talks. Your channel can use `!skip`, and `!play` with songs from a folder you choose. YouTube, Spotify and SoundCloud links do not work: play them in their own program and let the bot pass on its sound.
- **Invite links.** One click copies a link to your channel. Your friend opens it and is asked to join; without the app, the page offers the download.
- **While you were away:** back after five minutes, you see who came, who left and who called you.
- **Whisper** to some people in your channel, and as the commander of a team to the other commanders; votes, random teams, and Steam invitations.
- See which game your friends on Vox I/O are playing. You can hide yours.

<table>
  <tr>
    <td width="50%"><img src="brand/readme/soundboard.png" alt="The soundboard with the group Memes open"></td>
    <td width="50%"><img src="brand/readme/music.png" alt="The music bot playing the first of three songs"></td>
  </tr>
</table>

### Everything else you need on a server
- Pictures in the chat, channel files, offline messages, profile pictures, your own names for contacts, and a start page that shows which friends are online.
- For admins: drag channels and people around, groups, channel roles and every permission, icons, the server banner, kicks, bans, complaints and keys. The server decides who may do what.
- Import your identity from the official client (its exported `.ini` file) and keep your groups and permissions.
- A mini player that stays on top, and an icon next to the clock.

To find your way around, open **What’s new → Everything** in the title bar. It lists every feature, and **Show me** takes you to each one step by step.

## Six themes, two languages
From left to right: Artech, LED, Light, Amber, Blueprint and Ink. The app speaks English, with Persian as a second language.

![The same window in six slanted strips, from left to right: Artech, LED, Light, Amber, Blueprint and Ink](brand/readme/themes.png)

## Install
1. Download `VoxIO-Setup.zip` from the [latest release](https://github.com/artechio/vox-io/releases/latest) and unpack it.
2. Run the setup. It needs no administrator rights.
3. Enter the address of your server and your name, and connect.

You need Windows 10 or 11. If Microsoft WebView2 is missing, the setup opens its download page. Letting the music bot play the sound of a program needs Windows 10 version 2004 or newer.

**Windows warns you?** The installer is not signed yet, so SmartScreen may stop it: choose **More info → Run anyway**. A virus scanner may also flag it by mistake. GitHub builds the installer from this source with [this workflow](.github/workflows/build.yml). If you would rather not trust it, [build it yourself](#build-it-yourself).

The app looks for a new release when it starts and every six hours. It installs one only when you say so.

## Where it stands
This is early software, and a small volunteer project.

| Status | Features |
|---|---|
| **Used on a real server** | Voice both ways, noise removal, studio voice |
| **Built, but hardly tried outside our own tests** | One-click sound setup, removing the echo of others, “Whose fault is it?”, voices from different spots, voice changer, overlay, mini player, soundboard sounds from the web, music commands, the sound of a program, whisper, pictures in the chat, profile pictures, game names, friends online, invite links, “While you were away”, channel files, offline messages, admin tools |
| **Not there yet** | Several servers at once, recording, plugins |

If something does not work, **Settings → Report a bug** sends the log straight to us, without addresses and names. You see the text before it goes. You can also post it on GitHub, where everybody can read it.

## What it connects to
Nothing is counted or tracked. Besides your server, the app talks to:

- **GitHub**, for updates and the list of supporters
- **our own small relay at Cloudflare**, for reports. When something went wrong, the app asks once whether it may send a report; without your yes nothing goes. A report holds the log, the version of the app and of Windows, no names, server addresses or chats. When you report a bug by hand, you can add a short recording of your own microphone; it is never recorded without your click. All of it ends up in a private place on GitHub that only we read
- **myinstants.com**, when you open the built-in group of the soundboard, use a sound that is not on your computer yet, or search
- **your saved servers**, once a minute while the start page is open, to show who is online. You can switch this off
- **web streams**, when you play one, or when others do and you have allowed links in the bot’s chat commands
- **artechio.github.io**, only in the browser of whoever opens an invite link. The address of your server stands behind the `#` of the link, and browsers do not send that part. The page asks GitHub for the newest version, the number of downloads and the list of supporters
- **named.myteamspeak.com**, only when a server address has no dot in it, to look it up as a server nickname

Settings, contacts and stats stay on your computer.

## Build it yourself
```powershell
winget install Rustlang.Rustup Kitware.CMake Git.Git NSIS.NSIS
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
# open a new PowerShell window, so that it finds the tools
git clone https://github.com/artechio/vox-io
cd vox-io
powershell -ExecutionPolicy Bypass -File build.ps1
```
You get `dist\VoxIO-Setup.exe`.

| Folder | What is in it |
|---|---|
| `core` | The engine in Rust: connection, audio, speaker recognition, soundboard, music bot |
| `src-tauri` | The Windows shell, with Tauri 2 |
| `ui` | The interface: plain HTML, CSS and JavaScript, no framework, no build step |
| `docs` | The page behind an invite link |
| `vendor/tsclientlib` | A patched copy of [tsclientlib](https://github.com/ReSpeak/tsclientlib) |
| `vendor/symphonia-*` | Patched copies of parts of [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0) |
| `test` | Interface checks against a stand-in server |
| `tools` | Scripts for releases. After a change of `Cargo.lock`, `python3 tools/licences.py` writes [LICENSES.txt](LICENSES.txt) anew |
| `brand` | The logo as equations, and the pictures on this page |

Want to help? Start with [CONTRIBUTING](CONTRIBUTING.md). Found a security problem? See [SECURITY](SECURITY.md).

## Support
Vox I/O is sponsored by [Artech I/O Studio](https://artechio.com). You can support the project, too, on [Reymit](https://reymit.ir/artechio), an Iranian service in toman.

## Licence
Copyright (C) 2026-2027 Sajjad Taghizade, Artech I/O. The source is open to read, not free to take: use the app, study the code and help to improve it, but ask first before you publish it, or anything made from it. The terms are in the [Vox I/O Source License](LICENSE). Versions up to 0.28.1 came out under GPL-3.0-or-later and stay under it. Third-party parts keep their own licences, listed in [LICENSES.txt](LICENSES.txt); the icon packs have [theirs](packs/README.md).
