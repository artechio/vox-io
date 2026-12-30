'use strict';
/* How much time was spent with whom. Counted and kept on this computer only, by day, for sixty days. */
/** `prefs.stats`: { on, days: { '2026-01-31': { on: seconds, me: seconds of talking, near: { uid: s }, talk: { uid: s }, games: { name: s } } }, names: { uid: name } } */
const DAYS = 60; let lastTally = 0, tallyT = 0, unsaved = 0, statSpan = 7;
const dayKey = (back = 0) => { const d = new Date(); d.setDate(d.getDate() - back); return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map(n => String(n).padStart(2, '0')).join('-'); };
/** Adds what passed since the last call, by what was true until now; so it is called before anything changes. */
function tally() {
  const now = Date.now(), s = (now - lastTally) / 1000; lastTally = now; if (!state || lost || !prefs.stats.on || !(s > 0) || s > 90) return; // the computer slept
  const here = mine()?.channel, near = state.clients.filter(c => c.channel === here && c.id !== state.me && c.uid && !c.bot && !isBot(c)); if (!near.length) return;
  const S = prefs.stats, d = S.days[dayKey()] ??= { on: 0, me: 0, near: {}, talk: {}, games: {} }, add = (o, k) => { o[k] = (o[k] || 0) + s; };
  d.on += s; if (mic.tx) d.me += s; if (game?.name) add(d.games, game.name); for (const uid of new Set(near.map(c => c.uid))) add(d.near, uid); for (const c of near) { if (c.id in talk) add(d.talk, c.uid); S.names[c.uid] = c.real ?? c.name; }
  unsaved += s; if (unsaved > 60) keepStats();
}
function keepStats() {
  unsaved = 0; const S = prefs.stats, old = dayKey(DAYS); for (const k of Object.keys(S.days)) { if (k < old) { delete S.days[k]; continue; } const d = S.days[k]; for (const f of ['near', 'talk', 'games']) for (const n in d[f]) d[f][n] = Math.round(d[f][n]); }
  const used = new Set(Object.values(S.days).flatMap(d => Object.keys(d.near))); for (const u of Object.keys(S.names)) if (!used.has(u)) delete S.names[u]; save();
}
/** Runs only while on a server. */
function watchStats(on) { if (on && !tallyT) { lastTally = Date.now(); tallyT = setInterval(tally, 20000); } else if (!on && tallyT) { clearInterval(tallyT); tallyT = 0; if (unsaved) keepStats(); } }
const long = s => { const m = Math.round(s / 60); return m < 1 ? tr('کمتر از یه دقیقه') : m < 60 ? tr('{0} دقیقه', fa(m)) : m % 60 && m < 600 ? tr('{0} ساعت و {1} دقیقه', fa(Math.floor(m / 60)), fa(m % 60)) : tr('{0} ساعت', fa(Math.round(m / 60))); };
function sums(n) {
  const out = { on: 0, me: 0, near: {}, talk: {}, games: {}, days: [] };
  for (let i = n - 1; i >= 0; i--) { const k = dayKey(i), d = prefs.stats.days[k]; out.days.push([k, d?.on || 0]); if (!d) continue; out.on += d.on; out.me += d.me; for (const f of ['near', 'talk', 'games']) for (const x in d[f]) out[f][x] = (out[f][x] || 0) + d[f][x]; }
  return out;
}
function showStats() {
  const d = $('#dlg'), S = prefs.stats, box = el('.stats', { tabIndex: 0 }), name = u => u === '' ? tr('خودت') : nameFor(u, S.names[u] || tr('رفته'));
  // One colour: the length says how much, the words say who and how long.
  const list = (t, l, label) => { l = l.filter(([, v]) => v >= 30).sort((a, b) => b[1] - a[1]).slice(0, 6); return l.length ? el('section', {}, el('h3', {}, t), el('ol', {}, l.map(([k, v]) => { const r = el('li', {}, el('b', { dir: 'auto' }, label(k)), el('small', {}, long(v)), el('i', { ariaHidden: 'true' })); r.style.setProperty('--p', v / l[0][1]); return r; }))) : ''; };
  const draw = () => {
    tally(); const s = sums(statSpan), top = Math.max(...s.days.map(x => x[1])), date = k => new Date(k + 'T12:00').toLocaleDateString(lang === 'fa' ? 'fa-IR' : 'en', { weekday: 'long', month: 'long', day: 'numeric' });
    box.replaceChildren(...(s.on < 30 ? [el('p.empty', {}, S.on ? tr('هنوز آماری نداری. وقتی با بقیه توی یه کانال باشی، حساب می‌شه.') : tr('ثبت آمار خاموشه.'))] : [el('p.sum', {}, el('b', {}, long(s.on)), ' ', tr('با دوست‌هات')),
      el('.cols', {}, s.days.map(([k, v]) => { const c = el('span', { title: `${date(k)}: ${v < 30 ? tr('هیچی') : long(v)}`, role: 'img' }, el('i')); c.ariaLabel = c.title; c.firstChild.style.setProperty('--p', v < 30 ? 0 : v / top); return c; })),
      el('.pair', {}, list(tr('با چه کسایی بیشتر بودی'), Object.entries(s.near), name), list(tr('چه کسایی بیشتر حرف زدن'), [['', s.me], ...Object.entries(s.talk)], name), list(tr('چه بازی‌هایی کردی'), Object.entries(s.games), k => k))]));
  };
  d.classList.add('own'); d.replaceChildren(el('h2', {}, tr('آمار')), seg(statSpan, [[7, tr('۷ روز')], [30, tr('۳۰ روز')]], v => { statSpan = v; draw(); }), box, el('label.row', {}, tr('ثبت آمار'), el('input.sw', { type: 'checkbox', checked: S.on, onchange: e => { tally(); S.on = e.target.checked; save(); draw(); } })),
    el('p.hint.after', {}, tr('فقط روی همین کامپیوتر می‌مونه و بعد از ۶۰ روز پاک می‌شه.')), el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن')), sure(tr('پاک کردن آمار'), () => { S.days = {}; S.names = {}; save(); draw(); })));
  d.onclose = () => d.classList.remove('own'); draw(); d.showModal();
}
