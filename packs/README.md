# Icons for channels, groups and servers

Vox I/O loads these packs when somebody who runs a server looks for an icon. They are not inside the app.
`tools/packs.py` draws them; to add a game, add a line there and run it.

| Pack | What |
| --- | --- |
| `games.json` | Logos of games |
| `signs.json` | Signs for rooms and groups: music, sleep, trophies, numbers… |
| `apps.json` | Game stores, music and streaming |

One look for all: a single colour, so the app can draw an icon in the colour of its theme. Other clients show it white on a dark tile.

## Where they come from

- [Arcticons](https://github.com/Arcticons-Team/Arcticons), CC BY-SA 4.0, by the Arcticons team; with thicker lines
- [theSVG](https://github.com/glincker/thesvg), MIT, by its contributors
- [Tabler Icons](https://github.com/tabler/tabler-icons), MIT, Copyright (c) 2020-2026 Paweł Kuna
- [Lucide](https://github.com/lucide-icons/lucide), ISC, Copyright (c) Lucide Icons and Contributors
- [Papirus icon theme](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme), GPL-3.0, by the Papirus Development Team; only the shape of the logo, in one colour
- Letters in a frame are our own, in the font of the app's headings

All were made smaller (32 × 32) and put on one sheet. The packs as a whole are under the GPL, version 3 only, because of the parts from
Arcticons and Papirus. The app itself stays GPL-3.0-or-later. The texts of the MIT and ISC licences stand in `LICENSES.txt` beside this file.

The names and logos of the games and services belong to their owners. They stand here only to say what a channel is for; none of them has
anything to do with Vox I/O or supports it. If yours should not be here, open an issue and it goes.
