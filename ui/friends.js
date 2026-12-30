'use strict';
/* Contacts who come online: on the server you are on, and, as long as you are on none, on every server you saved.
   The second one asks the servers themselves (core/src/query.rs); many do not answer, and then nothing is shown. */
const EACH = 60000, SOON = 5 * 60000, QUIET = 30 * 60000, GAP = 1500;
/** address → { list: who is there, or null, had: the last answer, again: when to ask next } */
const online = new Map(); let looking = false;
function friendCame(uid, name, where) { if (!uid || !kept(uid) || prefs.notify.off.includes('friend')) return; const t = tr('{0} آنلاین شد', nameFor(uid, name)); tell('friend', { uid, name: nameFor(uid, name), text: where }); ring('friend', t, where); toast(where ? `${t} · ${where}` : t); }
async function lookAround() {
  if (looking || !prefs.look || body.dataset.view !== 'hello' || $('#goBtn').disabled) return; looking = true; let before; const host = a => a.replace(/:\d+$/, '').toLowerCase();
  for (const address of new Set(prefs.servers.map(s => s.address.trim()))) {
    const was = online.get(address); if (was && was.again > Date.now()) continue;
    // Several servers on one machine: slowly, too many questions at once get you banned there.
    if (before === host(address)) await new Promise(r => setTimeout(r, GAP)); before = host(address);
    let why; const list = await call('who_is_on', { address }).catch(e => { why = e; return null; }), had = was?.had; if (body.dataset.view !== 'hello' || !prefs.look) break;
    online.set(address, { list, had: list || had, again: Date.now() + (list ? EACH - 5000 : why === 'no' ? QUIET : SOON) }); if (JSON.stringify(list) !== JSON.stringify(was?.list ?? null)) sayOnline();
    // The first answer says who is there, not who came.
    if (list && had) for (const p of list) if (!had.some(o => o.uid === p.uid)) friendCame(p.uid, p.name, prefs.servers.find(s => s.address.trim() === address)?.title || address);
  }
  looking = false;
}
/** What stands under the name of a saved server: who is there, contacts first, or your own name while that is not known. */
function onlineText(s) {
  const l = online.get(s.address.trim())?.list; if (!l) return [s.nickname, '']; if (!l.length) return [tr('الان خالیه'), ''];
  const all = [...l].sort((a, b) => kept(b.uid) - kept(a.uid)).map(p => ({ name: nameFor(p.uid, p.name), channel: p.channel }));
  return [tr('{0} نفر: {1}', fa(l.length), all.map(p => iso(p.name)).join(tr('، '))), all.map(p => p.channel ? `${p.name} · ${spacer(p.channel)?.[2].trim() || p.channel}` : p.name).join('\n')];
}
/** Only the words change, so nothing moves. */
function sayOnline() { [...document.querySelectorAll('#saved .srv')].forEach((e, i) => { const s = prefs.servers[i], [t, more] = onlineText(s), x = e.querySelector('small'); x.textContent = t; x.title = more; }); }
const lookGroup = own => group(tr('دوست‌های آنلاین'), field(tr('نمایش توی صفحه‌ی اول'), own(prefs, 'look', on => { online.clear(); sayOnline(); if (on) lookAround(); })), el('p.hint', {}, tr('تا وقتی وصل نیستی، برنامه هر دقیقه از سرورهات می‌پرسه چه کسایی آنلاینن. بعضی سرورها جواب نمی‌دن.')));
