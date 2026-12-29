// node relay/test.mjs: the relay against a made-up GitHub.
import assert from 'node:assert'; import w from './worker.js';
const issues = [], env = { REPO: 'a/b', TOKEN: 'secret' }; const files = []; let noFiles = false, code = 0, down = false, n = 0;
globalThis.fetch = async (u, o) => {
  if (u.includes('/contents/voices/')) { assert(o.method === 'PUT' && JSON.parse(o.body).content.startsWith('UklGR')); files.push(u); return new Response('{}', { status: noFiles ? 403 : 201 }); }
  assert(u.startsWith('https://api.github.com/repos/a/b/issues') && o.headers.authorization === 'Bearer secret'); if (down) return new Response('', { status: 500 });
  const p = u.split('/issues')[1], b = o.body && JSON.parse(o.body), i = issues[+p.split('/')[1] - 1];
  if (o.method === 'GET') return Response.json(issues.filter(x => x.labels.some(l => l.name === /labels=([^&]+)/.exec(p)[1])));
  if (p === '' && code) return new Response('', { status: code });
  if (p === '') issues.push({ number: issues.length + 1, ...b, labels: b.labels.map(name => ({ name })), state: 'open', comments: 0, said: [] });
  else if (p.endsWith('/comments')) { i.comments++; i.said.push(b.body); } else if (p.endsWith('/labels')) i.labels.push(...b.labels.map(name => ({ name }))); else i.state = b.state;
  return Response.json({});
};
const send = async (b, ip = 'ip' + n++) => (await w.fetch(new Request('https://x/', { method: 'POST', body: typeof b === 'string' ? b : JSON.stringify(b), headers: { 'cf-connecting-ip': ip } }), env)).status;
const r = { app: '0.26.0', kind: 'auto', what: ['mic: device # is gone'], text: 'a\n```\n@nora b', windows: '22631' };
assert.equal(await (await w.fetch(new Request('https://x/'), env)).text(), 'Vox I/O: ready');
for (const b of ['{', 'null', '[]', '{}', { ...r, kind: 'x' }, { ...r, what: [] }, { ...r, text: 5 }]) assert.equal(await send(b), 400); assert.equal(await send('x'.repeat(1_300_001)), 413); assert.equal(issues.length, 0);
assert.equal(await send(r), 200); assert.equal(await send(r), 200); assert(issues.length === 1 && issues[0].comments === 1 && issues[0].title === r.what[0] && issues[0].body.includes("```text\na\n'''\n@nora b"));
issues[0].state = 'closed'; await send(r); assert.equal(issues[0].state, 'closed'); await send({ ...r, app: '0.9.0' }); await send({ ...r, app: '' }); assert.equal(issues[0].state, 'closed'); await send({ ...r, app: '0.27.0' }); assert.equal(issues[0].state, 'open');
issues[0].comments = 20; const c = issues[0].said.length; assert.equal(await send(r), 200); assert.equal(issues[0].said.length, c);
assert.equal(await send({ ...r, kind: 'mine', app: '<b>', what: ['It is quiet\nsince today'] }), 200); assert(issues[1].title === 'It is quiet since today' && issues[1].labels[1].name === 'unknown');
const v = { ...r, kind: 'mine', voice: 'UklGR' + 'A'.repeat(1_100_000), down: 6 }; assert.equal(await send(v), 200); assert(files.length === 1 && issues[2].body.includes('.wav), turned down by 6 dB') && issues[2].body.length < 5000);
noFiles = true; await send(v); assert(issues[3].body.includes('could not be stored')); await send({ ...v, voice: 'AAAA' }); await send({ ...r, voice: v.voice.slice(0, 1000) }); assert(files.length === 2 && issues[4].body.endsWith('`')); assert.equal(await send({ ...r, text: 'x'.repeat(300_000) }), 413);
down = true; assert.equal(await send(r), 502); down = false;
for (let i = 0; i < 10; i++) await send(r, 'one'); assert.equal(await send(r, 'one'), 429); assert.equal(await send(r, 'two'), 200);
for (let i = 0; i < 250; i++) await send('{}', `2001:db8:0:1::${i}`); assert.equal(await send(r, '2001:db8:0:1::ffff'), 429); assert.equal(await send(r, 'three'), 200);
const before = issues.length; await send({ ...r, what: ['mic: device # is gone', 'page: y', 'page: z'] }); assert.equal(issues.length, before + 2);
code = 422; assert.equal(await send({ ...r, what: ['new'] }), 400);
console.log('relay: ok');
