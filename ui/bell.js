'use strict';
/* The bell in the title bar: what was said to you or happened while you looked elsewhere, one line for each talk. Only in memory; the talks themselves stay in `keep.js`. */
/** { key, what, k, uid, name, text, room, at, server, t, n: how many are new, calls: how many of them were meant for you }; the newest first. */
const notices = [];
const chatOpen = () => !small && document.hasFocus() && body.dataset.panel === 'chat' && !body.classList.contains('noside') && !!state;
const bellOpen = () => $('#bell').matches(':popover-open');
function tell(what, o = {}) {
  const at = current?.address || '', key = JSON.stringify([o.k === 'channel' ? [o.k, o.room] : typeof o.k === 'string' ? o.k : [what === 'poke' ? 'pm' : what, o.uid || o.name || ''], at]), i = notices.findIndex(x => x.key === key), old = i < 0 ? { n: 0, calls: 0 } : notices.splice(i, 1)[0];
  notices.unshift({ ...o, what, key, at, server: current?.title || at, t: Date.now(), n: old.n + 1, calls: old.calls + (what === 'chat' ? 0 : 1) }); if (notices.length > 60) notices.pop(); drawBell();
}
/** A message from somebody. The talk that is open in front of you needs no notice. */
function tellChat(k, m) {
  if (chatOpen() && tab === k) return; const text = brief(m.text || '').slice(0, 300);
  tell(m.kind === 'poke' ? 'poke' : typeof k === 'number' ? 'pm' : names(text) ? 'call' : 'chat', { k, uid: m.uid, name: m.name, text, room: k === 'channel' ? roomName(mine()?.channel) : '' });
}
/** The talk on screen has been read. */
function readTalk() {
  if (!chatOpen()) return; const uid = typeof tab === 'number' ? peers.get(tab)?.uid || chatUid.get(tab) : null; let some = false;
  for (const x of notices) if (x.n && x.at === current?.address && (typeof tab === 'number' ? typeof x.k === 'number' && (uid ? x.uid === uid : x.k === tab) : x.k === tab)) { x.n = x.calls = 0; some = true; }
  if (some) drawBell();
}
addEventListener('focus', readTalk);
function drawBell() {
  const b = $('#bellBtn'), n = notices.reduce((s, x) => s + x.calls, 0), dot = !n && notices.some(x => x.n), t = tr('اعلان‌ها') + (n ? ` (${fa(n)})` : '');
  if (!b.firstChild) b.append(svg(I.bell), el('em')); b.title = b.ariaLabel = t; b.classList.toggle('dot', dot); b.lastChild.textContent = n ? fa(n > 99 ? '99+' : n) : ''; bellLate = pressing; if (bellOpen() && !pressing) drawNotices();
}
const noticeText = x => x.what === 'friend' ? [tr('آنلاین شد'), x.text].filter(Boolean).join(' · ') : x.what === 'cut' ? tr('اتصال قطع شد') : x.what === 'moved' ? tr('تو رو بردن به {0}', iso(x.text)) : (x.what === 'poke' ? tr('سیخونک: ') : '') + x.text;
const noticeName = x => x.what === 'mail' ? x.name || tr('پیام آفلاین') : x.k === 'channel' ? x.room || tr('کانال') : x.k === 'server' ? tr('سرور') : x.name || '';
function drawNotices() {
  const box = $('#bell'), top = box.scrollTop, day = t => { const d = new Date(t); return d.toDateString() === new Date().toDateString() ? clockOf(d) : dayName(d); };
  const had = document.activeElement?.closest?.('#bell li')?.dataset.key;
  box.replaceChildren(el('header', {}, el('h2', { id: 'bellT' }, tr('اعلان‌ها')), el('small'), notices.length ? el('button.text', { type: 'button', onclick: () => { notices.length = 0; drawBell(); } }, tr('پاک کردن همه')) : ''),
    notices.length ? el('ul', {}, notices.map(x => {
      const here = !!state && x.at === current?.address, mail = here && x.what === 'mail', to = mail || here && canTalk(x), name = noticeName(x);
      const c = [svg(I[{ friend: 'people', cut: 'plug', moved: 'move', mail: 'mail' }[x.what] || 'chat']), el('span', {}, name ? el('b', { dir: 'auto' }, name) : '', here || !x.server ? '' : el('small', { dir: 'auto' }, x.server), el('span.say', { dir: 'auto' }, typeof x.k === 'string' && x.name ? [el('bdi', {}, x.name), ': '] : '', noticeText(x))), el('span.end', {}, el('time', {}, day(x.t)), x.n > 1 ? el('em', {}, fa(x.n)) : '')];
      const li = el('li' + (x.n ? '.hot' : ''), {}, !to ? el('div', {}, c) : el('button', { type: 'button', onclick: () => { box.hidePopover(); if (mail) letters(); else talkWith(x); } }, c)); li.dataset.key = x.key; return li;
    })) : el('p.empty', {}, tr('خبری نیست.')));
  box.scrollTop = top; if (had) [...box.querySelectorAll('li')].find(l => l.dataset.key === had)?.querySelector('button')?.focus();
}
/** Under its button; what is no talk has been read once it was seen. This file is read before `app.js`, so it waits for the page. */
addEventListener('DOMContentLoaded', () => {
  $('#bellBtn').popoverTargetElement = $('#bell');
  $('#bell').addEventListener('beforetoggle', e => { if (e.newState === 'open') drawNotices(); });
  $('#bell').addEventListener('toggle', e => {
    const b = $('#bell'); if (e.newState === 'open') { const r = $('#bellBtn').getBoundingClientRect(), w = b.offsetWidth; b.style.left = Math.max(12, Math.min(innerWidth - w - 12, root.dir === 'rtl' ? r.left : r.right - w)) + 'px'; return; }
    for (const x of notices) if (x.k == null) x.n = x.calls = 0; drawBell();
  });
});
