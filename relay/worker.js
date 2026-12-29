// The relay for reports: a Cloudflare Worker between the app and a private repository, because the key to it must not be inside the app.
// Needs two secrets: TOKEN (a fine-grained GitHub token: this one repository, only "Issues: read and write") and REPO ("owner/name").
// It keeps nothing itself, no address of whoever sends either. Whatever arrives may have been made up by anybody: it is text and nothing else.
const MOST = 200_000, TEXT = 45_000, TALK = 20, HOUR = 3600e3, EACH = 10, ALL = 200;
let since = 0, seen = new Map(), total = 0; // of this copy of the worker only; a rule of Cloudflare can do it better

const say = (n, t = '') => new Response(t, { status: n });
const line = (s, n) => String(s ?? '').replace(/[\p{Cc}\p{Cf}\s]+/gu, ' ').trim().slice(0, n);
const block = s => { const t = String(s ?? '').replace(/\r/g, '').slice(0, TEXT), f = '`'.repeat(Math.max(3, ...[...t.matchAll(/`+/g)].map(m => m[0].length + 1))); return `${f}text\n${t}\n${f}`; };

export default {
  async fetch(req, env) {
    if (req.method !== 'POST') return say(200, 'Vox I/O');
    const now = Date.now(), who = req.headers.get('cf-connecting-ip') || '?'; if (now - since > HOUR) { since = now; seen = new Map(); total = 0; }
    if ((seen.get(who) || 0) >= EACH || total >= ALL) return say(429);
    seen.set(who, (seen.get(who) || 0) + 1); total++;
    if (+req.headers.get('content-length') > MOST) return say(413);
    const raw = await req.text(); if (raw.length > MOST) return say(413);
    let r; try { r = JSON.parse(raw); } catch { return say(400); }
    if (!r || typeof r !== 'object' || !['auto', 'mine'].includes(r.kind) || !Array.isArray(r.what) || !r.what.length || typeof r.text !== 'string') return say(400);
    const app = /^\d+\.\d+\.\d+$/.test(r.app) ? r.app : 'unknown', mine = r.kind === 'mine', what = r.what.slice(0, 5), title = line(what[0], 90) || '?';
    const body = [`Version ${app}, Windows ${line(r.windows, 12) || '?'}`, block(mine ? String(what[0]).slice(0, 2000) : what.map(w => line(w, 200)).join('\n')), block(r.text)].join('\n\n');
    const git = (path, method = 'GET', b) => fetch(`https://api.github.com/repos/${env.REPO}/issues${path}`, { method, body: b && JSON.stringify(b), headers: { authorization: `Bearer ${env.TOKEN}`, accept: 'application/vnd.github+json', 'user-agent': 'vox-io-relay', 'x-github-api-version': '2022-11-28' } });
    try {
      if (!mine) {
        // The same trouble of several people is one issue with a comment each.
        const h = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(title))), sig = 'same-' + [...h.slice(0, 5)].map(x => x.toString(16).padStart(2, '0')).join('');
        const l = await git(`?labels=${sig}&state=all&per_page=1`); if (!l.ok) return say(502); const [i] = await l.json();
        if (!i) return say((await git('', 'POST', { title, body, labels: ['auto', app, sig] })).ok ? 200 : 502);
        const known = i.labels.some(x => x.name === app);
        if (i.comments < TALK || !known) { if (!(await git(`/${i.number}/comments`, 'POST', { body })).ok) return say(502); }
        // Closed as mended, and there again in a version that has not shown it before.
        if (!known) { await git(`/${i.number}/labels`, 'POST', { labels: [app] }); if (i.state === 'closed') await git(`/${i.number}`, 'PATCH', { state: 'open' }); }
        return say(200);
      }
      return say((await git('', 'POST', { title, body, labels: ['by hand', app] })).ok ? 200 : 502);
    } catch { return say(502); }
  },
};
