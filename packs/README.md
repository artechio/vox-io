# Icons for channels, groups and servers

Vox I/O loads these packs when somebody who runs a server looks for an icon. They are not inside the app.
`tools/packs.py` draws them; to add a game, add a line there and run it.

| Pack | What |
| --- | --- |
| `games.json` | Logos of games |
| `signs.json` | Signs for rooms and groups: music, sleep, trophies, numbers… |
| `apps.json` | Game stores, music and streaming |
| `games-colour.json`, `signs-colour.json`, `apps-colour.json` | The same, in their own colours |
| `badges.json` | Roles, ranks, levels and letters on coloured tiles |
| `flags.json` | Flags |
| `faces.json`, `nature.json`, `food.json`, `play.json`, `places.json`, `things.json`, `symbols.json` | Emoji |

`index.json` says which packs there are and in which set the app shows them.

The first three have one look: a single colour, so the app can draw an icon in the colour of its theme. Other clients show it white on a dark
tile. All the others keep their colours everywhere.

## Where they come from

- [Arcticons](https://github.com/Arcticons-Team/Arcticons), CC BY-SA 4.0, by the Arcticons team; with thicker lines
- [theSVG](https://github.com/glincker/thesvg), MIT, by its contributors
- [Tabler Icons](https://github.com/tabler/tabler-icons), MIT, Copyright (c) 2020-2026 Paweł Kuna
- [Lucide](https://github.com/lucide-icons/lucide), ISC, Copyright (c) Lucide Icons and Contributors
- [Papirus icon theme](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme), GPL-3.0, by the Papirus Development Team; as it is, or only the shape of the logo in one colour
- [Fluent Emoji](https://github.com/microsoft/fluentui-emoji), MIT, Copyright (c) Microsoft Corporation; the flat ones
- [Circle Flags](https://github.com/HatScripts/circle-flags), MIT, by HatScripts
- Names and groups of the emoji and names of the countries: [CLDR](https://cldr.unicode.org), Unicode License, and
  [unicode-emoji-json](https://github.com/muan/unicode-emoji-json), MIT
- Letters, in a frame or on a tile, are our own, in the font of the app's headings

All were made smaller (32 × 32) and put on one sheet. The packs as a whole are under the GPL, version 3 only, because of the parts from
Arcticons and Papirus. The text is in [COPYING](COPYING). They are not part of the app, which has a licence of its own. The texts of the MIT, ISC and Unicode licences stand in `LICENSES.txt` beside this file.

The names and logos of the games and services belong to their owners. They stand here only to say what a channel is for; none of them has
anything to do with Vox I/O or supports it. If yours should not be here, open an issue and it goes.
