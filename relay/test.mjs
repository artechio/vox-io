// node relay/test.mjs: the relay against a made-up GitHub.
import assert from 'node:assert'; import w from './worker.js';
const issues = [], env = { REPO: 'a/b', TOKEN: 'secret' }; let down = false, n = 0;
globalThis.fetch = async (u, o) => {
  assert(u.startsWith('https://api.github.com/repos/a/b/issues') && o.headers.authorization === 'Bearer secret'); if (down) return new Response('', { status: 500 });
  const p = u.split('/issues')[1], b = o.body && JSON.parse(o.body), i = issues[+p.split('/')[1] - 1];
  if (o.method === 'GET') return Response.json(issues.filter(x => x.labels.some(l => l.name === /labels=([^&]+)/.exec(p)[1])));
  if (p === '') issues.push({ number: issues.length + 1, ...b, labels: b.labels.map(name => ({ name })), state: 'open', comments: 0, said: [] });
  else if (p.endsWith('/comments')) { i.comments++; i.said.push(b.body); } else if (p.endsWith('/labels')) i.labels.push(...b.labels.map(name => ({ name }))); else i.state = b.state;
  return Response.json({});
};
const send = async (b, ip = 'ip' + n++) => (await w.fetch(new Request('https://x/', { method: 'POST', body: typeof b === 'string' ? b : JSON.stringify(b), headers: { 'cf-connecting-ip': ip } }), env)).status;
const r = { app: '0.26.0', kind: 'auto', what: ['mic: device # is gone', 'page: x'], text: 'a\n```\n@nora b', windows: '22631' };
assert.equal((await w.fetch(new Request('https://x/'), env)).status, 200);
for (const b of ['{', 'null', '[]', '{}', { ...r, kind: 'x' }, { ...r, what: [] }, { ...r, text: 5 }]) assert.equal(await send(b), 400); assert.equal(await send('x'.repeat(200_001)), 413); assert.equal(issues.length, 0);
assert.equal(await send(r), 200); assert.equal(await send(r), 200); assert(issues.length === 1 && issues[0].comments === 1 && issues[0].title === r.what[0] && issues[0].body.includes('````text\na\n```'));
issues[0].state = 'closed'; await send(r); assert.equal(issues[0].state, 'closed'); await send({ ...r, app: '0.27.0' }); assert.equal(issues[0].state, 'open');
issues[0].comments = 20; const c = issues[0].said.length; assert.equal(await send(r), 200); assert.equal(issues[0].said.length, c);
assert.equal(await send({ ...r, kind: 'mine', app: '<b>', what: ['It is quiet\nsince today'] }), 200); assert(issues[1].title === 'It is quiet since today' && issues[1].labels[1].name === 'unknown');
down = true; assert.equal(await send(r), 502); down = false;
for (let i = 0; i < 10; i++) await send(r, 'one'); assert.equal(await send(r, 'one'), 429); assert.equal(await send(r, 'two'), 200);
console.log('relay: ok');
