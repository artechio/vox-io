// The relay for reports: a Cloudflare Worker between the app and a private repository, because the key to it must not be inside the app.
// Needs two secrets: TOKEN (a fine-grained GitHub token: this one repository, "Issues" and "Contents": read and write) and REPO ("owner/name").
// It keeps nothing itself, no address of whoever sends either. Whatever arrives may have been made up by anybody: it is text and nothing else.
const MOST = 200_000, SOUND = 1_300_000, SOUNDS = 40, TEXT = 45_000, TALK = 20, HOUR = 3600e3, EACH = 10, ALL = 200;
let since = 0, seen = new Map(), total = 0, sounds = 0; // of this copy of the worker only; a rule of Cloudflare can do it better

const say = (n, t = '') => new Response(t, { status: n });
const cut = (s, n) => [...String(s ?? '').slice(0, n * 2)].slice(0, n).join(''); // never half a sign
const line = (s, n) => cut(String(s ?? '').replace(/[\p{Cc}\p{Cf}\s]+/gu, ' ').trim(), n);
const block = (s, n) => `\`\`\`text\n${cut(String(s ?? '').replace(/\r/g, '').replace(/`{3,}/g, "'".repeat(3)), n)}\n\`\`\``;
/** Is the first version later than all of the others? */
const later = (v, all) => { const n = x => x.split('.').reduce((a, b) => a * 1000 + +b, 0); return all.every(x => n(v) > n(x)); };
const VERSION = /^\d+\.\d+\.\d+$/;
let state = '', asked = 0;

export default {
  async fetch(req, env) {
    const now = Date.now();
    const git = (path, method = 'GET', b, part = 'issues') => fetch(`https://api.github.com/repos/${env.REPO}/${part}${path}`, { method, body: b && JSON.stringify(b), headers: { authorization: `Bearer ${env.TOKEN}`, accept: 'application/vnd.github+json', 'user-agent': 'vox-io-relay', 'x-github-api-version': '2022-11-28' } });
    if (req.method !== 'POST') {
      // Opened in a browser it says whether it is set up; asked of GitHub once a minute at most.
      if (now - asked > 60e3) { asked = now; state = !env.TOKEN || !env.REPO ? 'TOKEN or REPO is missing' : await git('?per_page=1').then(r => r.ok ? 'ready' : r.status === 401 ? 'TOKEN is wrong or has run out' : 'REPO is wrong, or TOKEN may not read its issues', () => 'GitHub does not answer'); }
      return say(200, `Vox I/O: ${state}`);
    }
    // A home has a whole range of long addresses.
    const ip = req.headers.get('cf-connecting-ip') || '?', who = ip.includes(':') ? ip.split(':').slice(0, 4).join(':') : ip; if (now - since > HOUR) { since = now; seen = new Map(); total = 0; sounds = 0; }
    if ((seen.get(who) || 0) >= EACH || total >= ALL) return say(429);
    seen.set(who, (seen.get(who) || 0) + 1);
    if (+req.headers.get('content-length') > SOUND) return say(413);
    const raw = await req.text(); if (raw.length > SOUND) return say(413);
    let r; try { r = JSON.parse(raw); } catch { return say(400); }
    if (!r || typeof r !== 'object' || !['auto', 'mine'].includes(r.kind) || !Array.isArray(r.what) || !r.what.length || typeof r.text !== 'string') return say(400);
    // Only a report by hand has a voice with it: a WAV of a few seconds.
    const voice = r.kind === 'mine' && typeof r.voice === 'string' && /^UklGR[A-Za-z0-9+/]+={0,2}$/.test(r.voice) ? r.voice : ''; if (raw.length - voice.length > MOST) return say(413);
    total++;
    const app = VERSION.test(r.app) ? r.app : 'unknown', what = r.what.slice(0, 5), head = `Version ${app}, Windows ${line(r.windows, 12) || '?'}`;
    // What GitHub will never take is thrown away by the app; everything else it keeps and sends again.
    const no = x => say([400, 422].includes(x.status) ? 400 : 502);
    try {
      if (r.kind === 'auto') {
        const body = [head, block(what.map(w => line(w, 200)).join('\n'), 1200), block(r.text, TEXT)].join('\n\n');
        // The same trouble of several people is one issue with a comment each, and every trouble of a report has its own.
        for (const title of new Set(what.map(w => line(w, 200) || '?'))) {
          const h = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(title))), sig = 'same-' + [...h.slice(0, 5)].map(x => x.toString(16).padStart(2, '0')).join('');
          const l = await git(`?labels=${sig}&state=all&per_page=1`); if (!l.ok) return no(l); const [i] = await l.json(); let x;
          if (!i) { x = await git('', 'POST', { title, body, labels: ['auto', app, sig] }); if (!x.ok) return no(x); continue; }
          const had = i.labels.map(l => l.name).filter(n => VERSION.test(n)), known = i.labels.some(l => l.name === app);
          // Closed as mended, and there again in a later version.
          if (i.state === 'closed' && app !== 'unknown' && later(app, had)) { x = await git(`/${i.number}`, 'PATCH', { state: 'open' }); if (!x.ok) return no(x); }
          if (i.comments < TALK || !known) { x = await git(`/${i.number}/comments`, 'POST', { body }); if (!x.ok) return no(x); }
          if (!known) { x = await git(`/${i.number}/labels`, 'POST', { labels: [app] }); if (!x.ok) return no(x); }
        }
        return say(200);
      }
      let sound = '';
      if (voice) {
        // Without its sample a report is still worth something.
        const name = `/voices/${new Date(now).toISOString().slice(0, 10)}-${crypto.randomUUID().slice(0, 8)}.wav`, a = sounds++ < SOUNDS && await git(name, 'PUT', { message: 'A sample', content: voice }, 'contents');
        sound = a && a.ok ? `\n\n[Voice](https://github.com/${env.REPO}/blob/HEAD${name})${+r.down > 0 ? `, turned down by ${Math.min(99, Math.round(+r.down))} dB` : ''}` : '\n\nThe voice sample could not be stored.';
      }
      const x = await git('', 'POST', { title: line(what[0], 90) || '?', body: [head, block(what[0], 2000), block(r.text, TEXT)].join('\n\n') + sound, labels: ['by hand', app] });
      return x.ok ? say(200) : no(x);
    } catch { return say(502); }
  },
};
