# The relay for reports
The app is open, so no key can be inside it. This Cloudflare Worker stands between: it takes a report from the app and writes it as an issue into a private repository. It stores nothing itself and does not pass on the address of the sender.

- The same trouble of several people is one issue with comments, at most 20. A closed one opens again when a newer version shows it.
- Labels: `auto` or `by hand`, and the version.
- Limits: ten reports an hour from one address, 200 KB each, and up to 1.3 MB with a sample of a voice (`voices/`; delete those that are no longer needed). They are counted in memory, so a rate limiting rule in Cloudflare is worth adding if somebody plays with it.

## Setting it up
1. A **private** repository for the reports, with Issues switched on.
2. A fine-grained token on GitHub: only this repository, *Issues: read and write* and *Contents: read and write* (for samples of voices). It runs out after the time you choose; then make a new one and replace `TOKEN`.
3. Cloudflare, *Workers & Pages*, *Create*, *Worker*, name `vox-logs`: replace the code with `worker.js`.
4. *Settings*, *Variables and Secrets*, both as *Secret*: `TOKEN`, and `REPO` as `owner/name`.
5. The free address is enough: `vox-logs.<name of the account>.workers.dev`. Cloudflare asks for that name once; it is public, so take one like `voxio`. Put the address into `RELAY` in `core/src/troubles.rs`: while that is empty, the app neither asks nor sends.
6. Open the address in a browser: it must say `Vox I/O: ready`. Look again whenever the token was replaced.

`node relay/test.mjs` tries it against a made-up GitHub.
