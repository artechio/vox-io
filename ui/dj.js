'use strict';
/* The menu of a music bot: what one does with music, nothing that is meant for people. Our own bot is steered directly, that of
   somebody else with the commands it reads in the chat of its channel. */
const nowSong = () => music.cur != null ? music.queue[music.cur] : music.queue?.length ? tr('تموم شد') : tr('آهنگ اضافه کن');
const chatWith = (c, text) => { const now = stillHere(c); if (!now) return false; if (now.channel !== mine()?.channel) { toast(tr('بات دیگه توی کانالت نیست')); return false; } net({ op: 'say', target: 'channel', id: 0, text }); return true; };
/** Silent for the user alone. The loudness from before is kept, so it comes back as it was. */
function hushBot(c, on) {
  const h = prefs.hushed ??= {}; if (on) { h[c.uid] = prefs.volumes[c.uid] || 1; prefs.volumes[c.uid] = 0; } else { prefs.volumes[c.uid] = h[c.uid] || 1; delete h[c.uid]; }
  const now = nowOf(c); if (now && !(isBot(now) && music.live)) net({ op: 'volume', id: now.id, volume: loudOf(now, prefs.volumes[c.uid]) }); save(); drawTiles();
}
function botMenu(c, at) {
  const p = $('#pop'), close = () => p.hidePopover(), own = isBot(c), near = c.channel === mine()?.channel, vol = prefs.volumes[c.uid] ?? 1; let before = vol || prefs.hushed?.[c.uid] || 1;
  const row = (ic, t, go, cls = '') => el('button.text' + cls, { ic, onclick: () => { close(); go(); } }, t), key = (d, t, go, cls = '', extra = {}) => el('button' + cls, { ariaLabel: t, title: t, onclick: go, ...extra }, svg(d));
  const out = el('output', {}, pct(Math.round(vol * 100))), ear = el('input', { type: 'range', min: 0, max: 200, step: 5, value: Math.round(vol * 100), oninput: e => {
    const x = e.target.value / 100; out.textContent = pct(e.target.value); if (c.uid) { prefs.volumes[c.uid] = x; if (x) delete prefs.hushed?.[c.uid]; else (prefs.hushed ??= {})[c.uid] = before; } if (!own || !music.live) net({ op: 'volume', id: c.id, volume: loudOf(c, x) }); hush.replaceChildren(...sign()); save(); }, onchange: e => { before = e.target.value / 100 || before; drawTiles(); } });
  const still = () => (prefs.volumes[c.uid] ?? 1) === 0, sign = () => [svg(still() ? I.spk : I.hush), still() ? tr('وصل کردن صدا برای من') : tr('قطع کردن صدا برای من')];
  const hush = el('button.text.ic', { onclick: () => { hushBot(c, !still()); ear.value = Math.round(prefs.volumes[c.uid] * 100); fill(ear); out.textContent = pct(+ear.value); hush.replaceChildren(...sign()); } }, ...sign());
  // An own bot that plays a program is silent for its owner, who hears the program itself.
  const mineToo = own && music.live ? [] : [ruled.has(c.id + ' ' + c.uid) ? el('p', {}, tr('به خواست مدیر، بات موزیک توی این کانال بسته‌ست')) : '', el('label.row', {}, tr('بلندی صدا برای من'), ear, out), c.uid ? hush : ''];
  const run = own ? [
    el('p.song', { dir: 'auto' }), el('.ctl', {}, key(I.prev, tr('قبلی'), () => bot({ op: 'prev' })), key(I.play, tr('پخش'), () => bot({ op: 'toggle' }), '.main'), key(I.next, tr('بعدی'), () => bot({ op: 'next' }))),
    el('label.row', {}, tr('بلندی صدا برای همه'), el('input', { type: 'range', min: 0, max: 1, step: .02, value: music.volume, oninput: e => { prefs.botVolume = +e.target.value; bot({ op: 'volume', volume: prefs.botVolume }); save(); } })),
    ...mineToo, el('hr'), row('list', tr('صف و آهنگ‌ها'), () => panel('music', true)), near ? '' : row('come', tr('آوردن بات به کانال من'), () => botCome()),
  ] : near ? [
    el('p', {}, tr('با چت همین کانال کنترل می‌شه')), el('.ctl', {}, key(I.prev, tr('قبلی'), () => chatWith(c, '!prev')), key(I.pause, tr('مکث'), () => chatWith(c, '!pause')), key(I.play, tr('پخش'), () => chatWith(c, '!resume')), key(I.next, tr('بعدی'), () => chatWith(c, '!skip'))),
    ...mineToo, el('hr'),
    row('plus', tr('آهنگ اضافه کن…'), async () => { const t = (await ask(tr('چه آهنگی پخش بشه؟'), { ok: tr('اضافه کن'), placeholder: tr('اسم آهنگ یا لینک mp3'), max: 400 }))?.trim(); if (t && chatWith(c, '!play ' + t.replace(/\s+/g, ' '))) openChat('channel'); }),
    row('music', tr('الان چی پخش می‌شه؟'), () => { if (chatWith(c, '!np')) openChat('channel'); }), row('list', tr('آهنگ‌های توی صف'), () => { if (chatWith(c, '!queue')) openChat('channel'); }),
  ] : [el('p', { dir: 'auto' }, tr('توی کانال {0}', iso(roomName(c.channel)))), ...mineToo, el('hr'), row('go', tr('برو به کانال بات'), () => { const now = stillHere(c), r = now && state.channels.find(x => x.id === now.channel); if (r) enter(r); })];
  p.replaceChildren(el('.dj', {}, el('h2', { dir: 'auto' }, c.name), ...run, ...(prefs.people[c.uid] ? personRows(c.uid, c.real ?? c.name, close) : []), row('guard', tr('مدیریت…'), () => { const now = stillHere(c); if (now) moderate(now, at); }), own ? row('go', tr('خاموش کردن بات'), () => call('bot_stop'), '.del') : ''));
  tickMenu(); place(p, at);
}
/** The song and the button follow the bot while its menu is open. */
function tickMenu() {
  const s = $('#pop .dj .song'); if (!s) return; if (music.state !== 'on') return $('#pop').hidePopover();
  s.textContent = nowSong(); const b = $('#pop .dj .main'), t = music.playing ? tr('مکث') : tr('پخش'); if (b.title !== t || !b.dataset.set) { b.dataset.set = 1; b.title = b.ariaLabel = t; b.replaceChildren(svg(music.playing ? I.pause : I.play)); } b.disabled = !music.queue.length;
}
