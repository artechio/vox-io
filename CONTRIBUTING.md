# Contributing to Vox I/O

Thanks for helping. Bug reports, ideas and code are all welcome.

## Report a bug
Open **Settings → Report a bug** in the app. It copies the log, takes out addresses and names, and opens the form here. Please look over the text before you post it: everything on GitHub is public.

## Suggest something
Open an [idea](https://github.com/artechio/vox-io/issues/new?template=idea.yml). Say what you want to do, not only which button you miss.

## Change the code
1. Open an issue first for anything bigger than a small fix, so nobody works in vain.
2. Read [CLAUDE.md](CLAUDE.md): it explains how the parts fit together. `core` is the Rust engine, `src-tauri` the Windows shell, `ui` plain HTML, CSS and JavaScript without a build step.
3. Run the checks on your own computer:
   ```bash
   cargo test -p voxio-core --lib
   python3 test/shots.py
   python3 test/features.py
   ```
4. Open a pull request against `main`.

## What fits the project
- **Light.** No frameworks, no idle animation. Drawing stops when nothing moves.
- **Two languages.** The Persian text is the key; its English goes into `ui/en.js`. Not a Persian speaker? Write the English and leave a note in the pull request.
- **Windows only**, for now.
- **Nothing private in the repository**: no server addresses, no chat, no keys.
- New dependencies need a permissive licence (MIT, Apache-2.0, BSD, ISC, Zlib or MPL-2.0). No GPL, LGPL or AGPL.

## Licence
You may fork the repository on GitHub and change the code to prepare a contribution. Publishing your own version or builds of it needs written permission.

You keep the copyright in your work. By contributing you confirm that it is yours to give, and you allow the project to use, change and publish it under its licence or a later one. The full text is in section 5 of the [licence](LICENSE).
