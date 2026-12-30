'use strict';
/* Contacts: people the user wants to keep, with a name of their own choice. Kept by unique id, so they are found on every server; nobody else learns of it. */
/** `prefs.people`: uid → { name: what the user calls them, or empty, was: their own name when last seen }. */
const nameFor = (uid, name) => uid && prefs.people[uid]?.name || name;
/** Puts the chosen name in place of the real one, which stays in `real`. Your own name is never touched. */
function known(c, uid = c.uid) { if (c.id === state?.me && c.id != null) return c; if (c.name !== c.shown) c.real = c.name; c.shown = c.name = nameFor(uid, c.real); return c; }
const kept = uid => !!uid && !!prefs.people[uid];
/** With every state: the names, and what the contacts call themselves by now. */
function meetPeople(s) {
  let news = false; for (const c of s.clients) { c.groups = c.groups?.filter(n => !OWN_ALL.includes(n)) || []; /* those say it in words (`ownSaid`) */ if (c.id === s.me) continue; known(c); const p = prefs.people[c.uid]; if (p && p.was !== c.real && !s.clients.some(o => o.uid === c.uid && o !== c && (o.real ?? o.name) === p.was)) { p.was = c.real; news = true; } }
  if (Object.values(prefs.people).some(p => p.name)) s.clients.sort((a, b) => { const x = a.name.toLowerCase(), y = b.name.toLowerCase(); return x < y ? -1 : x > y ? 1 : 0; });
  if (news) save();
}
/** A name changed: everywhere at once, also over old messages. */
function renamed() {
  save(); if (state) meetPeople(state); for (const l of chats.values()) for (const m of l) if (m.uid && !m.mine && !m.note) known(m);
  if (state) { drawRooms(); drawTiles(false); drawTabs(); drawn = null; drawChat(); overlay(); drawMini(); } drawPeople();
}
async function keepPerson(uid, real) {
  const was = prefs.people[uid], n = await ask(was ? tr('اسم توی مخاطبین') : tr('ذخیره توی مخاطبین'), { value: was?.name || real, ok: tr('ذخیره'), hint: tr('این اسم رو فقط خودت می‌بینی.') }); if (n == null) return;
  const name = n.trim().slice(0, 60); prefs.people[uid] = { name: name === real ? '' : name, was: real }; renamed(); toast(tr('ذخیره شد'));
}
function dropPerson(uid) { delete prefs.people[uid]; renamed(); toast(tr('از مخاطبین حذف شد')); }
/** The entries of the menu of a person. */
const personRows = (uid, real, close) => !uid ? [] : [
  el('button.text', { ic: kept(uid) ? 'pen' : 'user', onclick: () => { close(); keepPerson(uid, real); } }, kept(uid) ? tr('تغییر اسم توی مخاطبین') : tr('ذخیره توی مخاطبین')),
  kept(uid) ? el('button.text', { ic: 'bin', onclick: () => { close(); dropPerson(uid); } }, tr('حذف از مخاطبین')) : ''];
function peopleMenu(uid, at) {
  const c = state?.clients.find(c => c.uid === uid); if (c) return person(c.id, at);
  const p = $('#pop'), m = prefs.people[uid]; if (!m) return; p.replaceChildren(el('h2', { dir: 'auto' }, m.name || m.was), m.name ? el('p', { dir: 'auto' }, m.was) : '', state ? el('button.text', { ic: 'mail', onclick: () => { p.hidePopover(); writeTo(uid, m.name || m.was); } }, tr('پیام آفلاین')) : '', state ? el('button.text', { ic: 'key', onclick: async () => { p.hidePopover(); const at = current, db = await chosen('u' + uid); if (db && state && current === at && !$('#dlg').open) rights('client', db, tr('دسترسی‌های {0}', m.name || m.was), null, null, m.name || m.was); } }, tr('دسترسی‌های شخصی…')) : '', ...personRows(uid, m.was, () => p.hidePopover())); place(p, at);
}
let peopleSig;
function drawPeople() {
  const box = $('#pPeople'); if (!state) box.replaceChildren(); if (!state || body.dataset.panel !== 'people') { peopleSig = null; return; }
  const list = Object.entries(prefs.people).map(([uid, p]) => ({ uid, c: (l => l.find(c => c.real === p.was) || l[0])(state.clients.filter(c => c.uid === uid && c.id !== state.me)), name: p.name || p.was, real: p.name && p.name !== p.was ? p.was : '' })).sort((a, b) => !!b.c - !!a.c || a.name.localeCompare(b.name));
  const sig = JSON.stringify([lang, list.map(x => [x.uid, x.name, x.real, x.c?.id, x.c?.channel, x.c && roomName(x.c.channel), x.c && faceMark(x.c)])]); if (sig === peopleSig) return; peopleSig = sig;
  const top = box.querySelector('.folk')?.scrollTop || 0, focus = document.activeElement?.closest?.('.pal')?.dataset.uid, second = document.activeElement?.classList.contains('more');
  box.replaceChildren(el('.phead', {}, el('h2', {}, tr('مخاطبین')), el('button.text', { type: 'button', onclick: shareHere }, tr('لینک دعوت')), el('button.text', { type: 'button', onclick: showStats }, tr('آمار'))), el('button.text', { id: 'mailBtn', type: 'button', onclick: letters }, svg(I.mail), el('span', {}, mailText())), list.length ? el('.folk', {}, list.map(x => {
    const menu = e => { e.preventDefault(); e.stopPropagation(); const { clientX: a, clientY: b } = e; peopleMenu(x.uid, a || b ? { getBoundingClientRect: () => ({ right: a + 130, top: b - 28 }) } : e.currentTarget); };
    const row = el('.pal' + (x.c ? '.in' : ''), { oncontextmenu: menu }, el('button', { type: 'button', title: x.c ? tr('پیام خصوصی') : '', onclick: e => { if (x.c) { panel('chat', true); openPerson(x.uid, x.c.id); } else menu(e); } },
      av({ name: x.name, uid: x.uid, face: x.c?.face, bot: x.c?.bot }), el('span', {}, el('b', { dir: 'auto' }, x.name), el('small', { dir: 'auto' }, [x.real, x.c ? roomName(x.c.channel) : tr('توی این سرور نیست')].filter(Boolean).join(tr('، '))))),
      el('button.more', { type: 'button', ariaLabel: tr('گزینه‌های {0}', x.name), title: tr('گزینه‌های {0}', x.name), onclick: menu }, '⋯')); row.dataset.uid = x.uid; return row;
  })) : el('p.empty', {}, tr('هنوز کسی رو ذخیره نکردی. روی اسم یه نفر راست‌کلیک کن.')));
  const f = box.querySelector('.folk'); if (f) f.scrollTop = top; if (focus) [...box.querySelectorAll('.pal')].find(r => r.dataset.uid === focus)?.querySelector(second ? '.more' : 'button').focus();
}
