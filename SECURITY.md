# Security policy

## Supported versions
Only the newest release gets fixes. The app updates itself, so please check that you are on it.

## Report a vulnerability
Please **do not open a public issue** for a security problem. Use [Report a vulnerability](https://github.com/artechio/vox-io/security/advisories/new) instead: only the maintainers can read it.

Tell us what an attacker could do, the version of the app, and the steps to see it happen. Leave out addresses and passwords of real servers.

This is a small volunteer project. We try to answer within a week, and we name you in the release notes if you want.

## Good to know
- Passwords and identities, the one of the music bot too, are encrypted with your Windows account (DPAPI). Someone who is signed in as you can use them. If Windows refuses to encrypt an identity, it is kept readable so you do not lose it, `log.txt` says so, and the next start tries again.
- Earlier versions left the identity of the music bot, and the first identity of those who started before 0.10, readable in `%APPDATA%\com.artechio.voxio` or `com.artechio.hamseda`. The app now encrypts or removes these files when it starts. It cannot reach copies in a backup.
- Uninstalling keeps your settings, chats and identities in `%APPDATA%\com.artechio.voxio`. Delete that folder if you give the computer away.
- Do not start Vox I/O as administrator: it is installed in your own folder, where every program you run can change it. It does not update itself while it runs that way.
- An exported identity file is **not** encrypted. Whoever has it can connect as you.
- Updates come only from this repository's releases and are checked against GitHub's checksum. The installer is not signed yet.
