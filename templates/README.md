# Server templates

All of them are about games: that is what people run such a server for.

Channels and groups for a whole server, offered in the app under "Server templates" (right button on the empty space of the channel list). The app fetches `index.json` from the `main` branch, so a change here reaches everybody without an update. Every name is ours; nothing is copied from another service.

- `rooms`, from top to bottom. `kind: "title"` is a heading; otherwise a channel with `max` (people, left out for no limit) and `music` (better sound); `sub: 1` stands below the channel before it.
- `groups` get the rights of a newcomer, never more.
- `ic` is the name of an icon in both `packs/signs.json` and `packs/signs-colour.json`, so it is there in whichever set the admin chose.
- Names have at most 40 letters (groups 30) and no name twice in one template.
