'use strict';
/* Messages for people who are not here: the server keeps them. */
let mailSeen = null; // how many unread ones were told of
/** With every state: a new one has come. The first look asks the server itself, since not every one says how many wait. */
async function lookMail(first) {
  if (!first && (state?.mail || 0) <= (mailSeen ?? 0)) { if (mailSeen != null) mailSeen = state?.mail || 0; return; } if (first) mailSeen = state.mail || 0; else mailSeen = state.mail;
  const at = current, l = (await desk({ do: 'inbox' }, true))?.data?.filter(m => !m.seen); if (!l?.length || !state || current !== at) return; drawMail(l.length);
  l.sort((a, b) => b.at - a.at); tell('mail', { name: mailFrom(l[0].uid), uid: '', text: l.length > 1 ? tr('{0} پیام آفلاین', fa(l.length)) : l[0].subject }); ring('pm', tr('یه پیام آفلاین داری'), l[0].subject);
}
const mailText = () => tr('پیام‌های آفلاین') + (mailN ? ` (${fa(mailN)})` : '');
function drawMail(n) { mailN = n; const b = $('#mailBtn span'); if (b) b.textContent = mailText(); }
let mailN = 0; const mailNames = new Map();
const mailFrom = uid => { const c = state?.clients.find(c => c.uid === uid); return c?.name || prefs.people[uid]?.name || prefs.people[uid]?.was || mailNames.get(uid) || ''; };
async function mailName(uid) { if (mailFrom(uid)) return mailFrom(uid); if (mailNames.has(uid)) return ''; await slowly(); if (!state || flooding()) return ''; const db = (await desk({ do: 'number', uid }, true))?.data?.[0]?.db, w = db && await whoIs(db); if (state && !flooding()) mailNames.set(uid, w?.name || ''); return w?.name || ''; }
async function letters() {
  const pen = el('button.key', { type: 'button', onclick: () => writeTo() }, tr('پیام تازه')), page = deskPage(tr('پیام‌های آفلاین'), null, el('.acts.top', {}, pen)), r = await desk({ do: 'inbox' }); if (!page.on()) return; if (!r) return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.')));
  const l = r.data.sort((a, b) => b.at - a.at), names = []; drawMail(l.filter(m => !m.seen).length);
  page.fill(l.map(m => { const who = el('small', { dir: 'auto' }), put = n => { who.textContent = [n ? tr('فرستنده: {0}', iso(n)) : tr('از یه نفر'), when(m.at)].join(' · '); }; put(mailFrom(m.uid)); if (!mailFrom(m.uid)) names.push([m.uid, put]);
    return el('.idn.slim' + (m.seen ? '' : '.hot'), {}, el('button.name', { type: 'button', onclick: () => letter(m) }, el('span', {}, el('b', { dir: 'auto' }, m.subject || tr('بدون موضوع')), who)), el('.acts', {}, sure(tr('حذف'), async b => { b.disabled = true; if (await desk({ do: 'letterDrop', id: m.id })) { if (page.on()) letters(); } else b.disabled = false; }))); }), l.length ? '' : el('p.empty', {}, tr('پیامی نداری. وقتی نیستی، بقیه می‌تونن این‌جا برات بنویسن.')));
  for (const [uid, put] of names.slice(0, 40)) { const n = await mailName(uid); if (!page.on() || flooding()) return; put(n); }
}
async function letter(m) {
  const page = deskPage(m.subject || tr('بدون موضوع'), letters), r = await desk({ do: 'letter', id: m.id }); if (!page.on()) return; const t = r?.data?.[0]; if (!t) return page.fill(el('p.empty', {}, tr('این پیام دیگه نیست.')));
  const name = await mailName(t.uid); if (!page.on()) return;
  page.fill(el('p.hint', { dir: 'auto' }, [name ? tr('فرستنده: {0}', iso(name)) : tr('از یه نفر'), when(t.at)].join(' · ')), el('p.read2', { dir: 'auto' }, rich(t.text)), el('.acts', {}, el('button.key', { type: 'button', onclick: () => writeTo(t.uid, name, /^(re|پاسخ):/i.test(t.subject) ? t.subject : tr('پاسخ: {0}', t.subject)) }, tr('جواب بده'))));
  if (!m.seen && await desk({ do: 'letterSeen', id: m.id, on: true }, true)) { m.seen = true; drawMail(Math.max(0, mailN - 1)); }
}
/** Without a person it asks for one of the contacts. */
function writeTo(uid = '', name = '', subject = '') {
  const d = $('#dlg'), l = Object.entries(prefs.people).map(([u, p]) => [u, p.name || p.was]); if (!uid && !l.length) return toast(tr('اول یکی رو توی مخاطبین ذخیره کن.'));
  const to = uid ? null : pickOf(l, l[0][0], { ariaLabel: tr('به کی؟') }), about = el('input', { value: subject.slice(0, 80), maxLength: 80, required: true, dir: 'auto' }), text = el('textarea', { rows: 6, required: true, dir: 'auto', maxLength: 4000 }), go = el('button.go', {}, tr('بفرست'));
  const form = el('form.wideform', { onsubmit: async e => { e.preventDefault(); if (!text.value.trim() || !about.value.trim()) return; go.disabled = true; const ok = await desk({ do: 'letterNew', uid: uid || to.value, subject: about.value.trim(), text: text.value.trim() }); go.disabled = false; if (!ok || !form.isConnected) return; d.close(); toast(tr('فرستاده شد')); } },
    el('h2', { dir: 'auto' }, uid ? tr('پیام آفلاین به {0}', name || tr('یه نفر')) : tr('پیام آفلاین')), el('p.hint', {}, tr('پیام روی سرور می‌مونه تا طرف بیاد و بخونه.')), to ? el('label.fl', {}, tr('به کی؟'), to) : '', el('label.fl', {}, tr('موضوع پیام'), about), el('label.fl', {}, tr('پیام'), text), el('.acts', {}, go, el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))));
  d.classList.add('own'); d.onclose = () => d.classList.remove('own'); d.replaceChildren(form); if (!d.open) d.showModal(); (uid && subject ? text : about).focus();
}
function leftMail() { mailSeen = null; mailN = 0; mailNames.clear(); }
