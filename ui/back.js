'use strict';
/* While you were away: what happened since you last touched the computer or spoke (`back` comes from watch_game in main.rs), or since you said "I'm away". Only in memory. */
const AWAY = 5 * 60000, KEPT = 600;
/** { t, what, uid, name, k } — what: poke, pm, call (your name in the chat), chat, come, go, on (a contact), moved, cut. */
let happened = [], chatted = [], spokeAt = 0, heardAt = 0, talked = 0, seenAt = 0, leftAt = 0, backFrom = 0, shownFrom = 0, waiting = null;
/** Plain messages are only counted, so that a busy chat pushes nothing out. */
function mark(what, o = {}) { if (what === 'cut') tell('cut'); if (what === 'moved') tell('moved', { text: o.name }); if (what === 'chat') { chatted.push(Date.now()); if (chatted.length > 5000) chatted.shift(); return; } happened.push({ t: Date.now(), what, ...o }); if (happened.length > KEPT) happened.shift(); }
/** Five seconds of talk, without a minute of silence in between, mean being there. A cough, or "I'm back" after a long silence, does not. */
function spoke() { const n = Date.now(), d = n - heardAt; heardAt = n; if (d < 2000) talked += d; else if (d > 60000) talked = 0; if (talked >= 5000) spokeAt = n; }
/** Is your name in it, as a word of its own? */
function names(text) { const n = (mine()?.name || '').trim(); return n.length > 1 && new RegExp('(?<![\\p{L}\\p{N}_])' + n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '(?![\\p{L}\\p{N}_])', 'iu').test(text); }
function forgetAway() { happened = []; chatted = []; leftAt = 0; waiting = null; closeBack(); }
const closeBack = () => { if (backOpen()) $('#back').hidePopover(); };
const backOpen = () => $('#back').matches(':popover-open');
addEventListener('keydown', e => { if (e.key === 'Escape' && !e.defaultPrevented && backOpen() && !document.querySelector('dialog[open]') && !$('#pop').matches(':popover-open')) closeBack(); });
/** `from`: when the user was last here; `playing`: a game is in front, so nothing pops up over it. */
function cameBack(from, least = AWAY, playing) {
  const now = Date.now(); from = Math.max(from, spokeAt); if (!prefs.notify.back || !state || now - from < least) return;
  // What still stands there unread stays in the list, and is said again only with something new.
  const last = seenAt, open = !!waiting || backOpen(), since = open ? backFrom : Math.max(from, last), fresh = t => t > since; seenAt = now;
  if (open && !happened.some(h => h.t > last) && !chatted.some(t => t > last)) return;
  const rows = sumUp(happened.filter(h => fresh(h.t)), chatted.filter(fresh).length); if (!rows.length) return; backFrom = since; if (!open) shownFrom = from;
  // Beside an open dialog it could be seen, but not used.
  const first = !waiting; waiting = rows; if (first) whenFree(); if (small) toast(tr('وقتی نبودی') + '\n' + short(rows));
  if (!playing && prefs.notify.win && !document.hasFocus()) winNote(tr('وقتی نبودی'), short(rows), null);
}
const short = rows => rows.slice(0, 3).map(r => [r.name, r.text].filter(Boolean).join(': ')).join('\n');
function whenFree() { if (!waiting) return; const d = document.querySelector('dialog[open]'); if (d) return d.addEventListener('close', () => setTimeout(whenFree), { once: true }); const rows = waiting; waiting = null; showBack(rows, shownFrom); }
/** Whoever called first, then who came and went; everybody once. */
function sumUp(l, plain) {
  const by = new Map(), calls = new Map(), rows = [], list = a => a.slice(0, 5).map(x => iso(x)).join(tr('، ')) + (a.length > 5 ? ' ' + tr('و {0} نفر دیگه', fa(a.length - 5)) : '');
  for (const h of l) { const id = h.uid || h.name;
    if (['poke', 'pm', 'call'].includes(h.what)) { const c = calls.get(id) || { n: {} }; Object.assign(c, { name: h.name, uid: h.uid, k: h.what === 'call' ? c.k ?? 'channel' : h.k, t: h.t }); c.n[h.what] = (c.n[h.what] || 0) + 1; calls.set(id, c); }
    if (h.what === 'come' || h.what === 'go') { const p = by.get(id) || { first: h.what }; p.last = h.what; p.name = h.name; by.set(id, p); } }
  const all = [...calls.values()].reverse(), words = n => [n.poke && tr('سیخونک زد'), n.pm && (n.pm === 1 ? tr('پیام داد') : tr('{0} تا پیام داد', fa(n.pm))), n.call && tr('توی چت صدات کرد')].filter(Boolean).join(tr('، '));
  for (const c of all.slice(0, 4)) rows.push({ icon: 'chat', name: c.name, text: words(c.n), t: c.t, uid: c.uid, k: c.k, hot: true }); if (all.length > 4) rows.push({ icon: 'chat', text: tr('{0} نفر دیگه هم صدات کردن', fa(all.length - 4)), hot: true });
  const moved = l.findLast(h => h.what === 'moved'); if (moved) rows.push({ icon: 'move', text: tr('تو رو بردن به {0}', iso(moved.name)) }); const cuts = l.filter(h => h.what === 'cut').length; if (cuts) rows.push({ icon: 'plug', text: cuts === 1 ? tr('اتصالت یه بار قطع شد') : tr('اتصالت {0} بار قطع شد', fa(cuts)) });
  const who = (a, b) => [...by.values()].filter(p => p.first === a && p.last === b).map(p => p.name), row = (icon, t, a) => a.length && rows.push({ icon, text: tr(t, list(a)) });
  row('come', 'اومد: {0}', who('come', 'come')); row('go', 'رفت: {0}', who('go', 'go')); row('move', 'اومد و رفت: {0}', who('come', 'go')); row('move', 'رفت و برگشت: {0}', who('go', 'come'));
  row('people', 'آنلاین شد: {0}', [...new Map(l.filter(h => h.what === 'on' && !by.has(h.uid) && [...peers.values()].some(p => p.uid === h.uid)).map(h => [h.uid, h.name])).values()]);
  const n = plain + l.filter(h => h.what === 'call').length; if (n) rows.push({ icon: 'chat', text: n === 1 ? tr('یه پیام توی کانال') : tr('{0} پیام توی کانال', fa(n)), k: 'channel' });
  return rows;
}
/** Can the talk behind this line be opened? By the unique id also with somebody who has left; without one only while the number is surely theirs. Somebody who only came online needs to be there. */
const canTalk = r => typeof r.k === 'string' || (r.uid ? r.k != null || [...peers.values()].some(p => p.uid === r.uid) || [...chatUid.values()].includes(r.uid) : r.k != null && !lost && peers.has(r.k));
const talkWith = r => { if (typeof r.k === 'string') openChat(r.k); else if (canTalk(r)) openPerson(r.uid, r.k); };
function showBack(rows, from) {
  const b = $('#back'), go = r => {
    closeBack(); if (small) setMini(false); talkWith(r);
  }, clock = t => fa(new Date(t).toTimeString().slice(0, 5));
  b.replaceChildren(el('header', {}, el('h2', { id: 'backT' }, tr('وقتی نبودی')), el('small', {}, tr('از ساعت {0}', clock(from))), el('button.text', { type: 'button', ariaLabel: tr('بستن'), title: tr('بستن'), onclick: closeBack }, '✕')),
    el('ul', {}, rows.map(r => { const c = [svg(I[r.icon]), el('span', { dir: 'auto' }, r.name ? el('b', { dir: 'auto' }, r.name) : '', r.name ? ' ' : '', r.text), r.t ? el('time', {}, clock(r.t)) : '']; return el('li' + (r.hot ? '.hot' : ''), {}, r.k != null ? el('button', { type: 'button', onclick: () => go(r) }, c) : el('div', {}, c)); })));
  if (!backOpen()) b.showPopover();
}
/** With every state: "I'm away" and back again, by hand. */
function awayNow(was, now) { if (was == null && now != null) leftAt = Date.now(); else if (was != null && now == null && leftAt) { const t = leftAt; leftAt = 0; cameBack(t, 60000); } }
const backGroup = own => group(tr('وقتی نبودی'), field(tr('خلاصه‌ی اتفاق‌ها'), own(prefs.notify, 'back')), el('p.hint', {}, tr('اگه پنج دقیقه نباشی، وقتی برگردی می‌گه چه کسایی اومدن، رفتن یا صدات کردن.')));
