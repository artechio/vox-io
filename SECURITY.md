# Security policy

## Supported versions
Only the newest release gets fixes. The app updates itself, so please check that you are on it.

## Report a vulnerability
Please **do not open a public issue** for a security problem. Use [Report a vulnerability](https://github.com/artechio/vox-io/security/advisories/new) instead: only the maintainers can read it.

Tell us what an attacker could do, the version of the app, and the steps to see it happen. Leave out addresses and passwords of real servers.

This is a small volunteer project. We try to answer within a week, and we name you in the release notes if you want.

## Good to know
- Passwords and identities are encrypted with your Windows account (DPAPI). Someone who is signed in as you can use them.
- An exported identity file is **not** encrypted. Whoever has it can connect as you.
- Updates come only from this repository's releases and are checked against GitHub's checksum. The installer is not signed yet.
