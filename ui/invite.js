'use strict';
/* Links that bring a friend into a channel. The link leads to our own page (docs/index.html), which opens the app through voxio://, or offers the download.
   What it says stands behind the #, so no web server gets to see it. A link can come from anybody: it only fills in a question, nothing happens before the user says yes. */
const INVITE = 'https://artechio.github.io/vox-io/', LINK = /^\s*(?:https:\/\/artechio\.github\.io\/vox-io\/?(?:index\.html)?#|voxio:\/{0,2}join\/?\?)([^\s#]+)\s*$/i;
/** The same place, however it is written. */
const placeOf = a => String(a || '').trim().toLowerCase().replace(/:9987$/, '');
/** One line of somebody else's words, without the signs that turn or hide text. The half-space of Persian and the joiner of emoji stay. */
const oneLine = (t, n) => [...(t || '').replace(/(?![\u200c\u200d])[\p{C}\u2028\u2029]/gu, ' ').trim()].slice(0, n).join('');
/** a: address, s: name of the server, c: number of the channel, r: its name, p and k: the passwords of both, w: which of them the link leaves out. */
function readInvite(link) {
  const m = LINK.exec(link || ''); if (!m || m[1].length > 4000) return null; const q = new URLSearchParams(m[1]), g = k => q.get(k) || '', address = g('a').trim(), channel = g('c');
  if (!/^(?=.{1,255}$)[\p{L}\p{N}._:[\]-]+(?: [\p{L}\p{N}._:[\]-]+)*$/u.test(address) || channel && !/^\d{1,19}$/.test(channel)) return null;
  return { address, server: oneLine(g('s'), 80), channel, room: channel && oneLine(g('r'), 80), password: g('p').slice(0, 200), key: channel && g('k').slice(0, 200), wants: g('w') };
}
function writeInvite(s, c, password, key) {
  const q = new URLSearchParams({ a: s.address.trim() }), put = (k, v) => v && q.set(k, v); put('s', s.title); if (c) { q.set('c', c.id); put('r', roomTitle(c)); } put('p', password); put('k', key);
  put('w', (s.password && !password ? 's' : '') + (c?.locked && !key ? 'r' : '')); return INVITE + '#' + q;
}

/* ---------- giving one ---------- */
const hostOf = a => a.trim().replace(/:\d+$/, '').toLowerCase(), ownPc = a => /^(localhost|127\..*|\[?::1\]?|0\.0\.0\.0)$/.test(hostOf(a)), ownNet = a => /^(10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.)/.test(hostOf(a));
/** `c`: the channel it leads to, or nothing for the server alone. Without a password it is copied at once. */
async function share(s, c) {
  if (ownPc(s.address)) return toast(tr('این آدرس فقط روی کامپیوتر خودته؛ با IP اینترنتت وصل شو'));
  const done = t => copy(t, ownNet(s.address) ? tr('لینک کپی شد، ولی فقط توی شبکه‌ی خودت کار می‌کنه') : tr('لینک دعوت کپی شد'));
  if (!readInvite(writeInvite(s, c))) return toast(tr('با این آدرس نمی‌شه لینک ساخت'));
  const lock = c?.locked && (roomPass.get(c.id) || s.rooms?.[c.id]); if (!s.password && !lock) return done(writeInvite(s, c));
  const d = $('#dlg'), box = el('input.sw', { type: 'checkbox' }); d.onclose = null; d.classList.remove('own');
  d.replaceChildren(el('form', { onsubmit: async e => {
    e.preventDefault(); const open = async t => t && box.checked ? await call('reveal', { text: t }) : ''; const [p, k] = [await open(s.password), await open(lock)]; d.close(); done(writeInvite(s, c, p, k));
  } }, el('h2', { dir: 'auto' }, tr('دعوت به {0}', iso(c ? roomTitle(c) : s.title || s.address))), el('label.f.swrow', {}, el('span', {}, tr('گذاشتن رمز توی لینک')), box), el('p.hint.after', {}, tr('اون‌وقت هر کسی لینک رو داشته باشه، بدون رمز وارد می‌شه.')),
  el('.acts', {}, el('button.go', {}, tr('کپی لینک')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))))); d.showModal();
}
/** The channel we are in. */
const shareHere = () => { const c = state?.channels.find(c => c.id === mine()?.channel); if (c && current) share(current, c); };

/* ---------- getting one ---------- */
/** Where to go once we are on the server: { at, channel, key, old, password, link }. */
let going = null;
/** `again`: the server turned us away; { code, name, password, key } of that attempt, so that only what was wrong is asked for. */
function openInvite(link, again) {
  const v = readInvite(link); if (!v) return toast(tr('این لینک دعوت درست نیست'));
  // The first steps come first, everything else makes room.
  const busy = document.querySelector('dialog[open]'); if (busy) { busy.addEventListener('close', () => openInvite(link, again), { once: true }); if (busy.id !== 'guide') busy.close(); return; }
  endWalk(); $('#pop').hidePopover?.(); const at = placeOf(v.address), here = !!state && placeOf(current?.address) === at, old = here ? current : prefs.servers.find(s => placeOf(s.address) === at), room = here && state.channels.find(c => c.id === v.channel);
  if (here && (!v.channel || mine()?.channel === v.channel)) return toast(tr('همین الان اون‌جایی')); if (here && !room) return toast(tr('اون کانال دیگه نیست'));
  // The server knows better what its channel is called than the link does.
  if (room) { v.room = roomTitle(room); if (!room.locked) v.wants = ''; else if (!v.key) v.wants += 'r'; }
  const d = $('#dlg'), retry = again?.code === 'ServerInvalidPassword', taken = again?.code === 'ClientNicknameInuse', f = (name, t, p) => el('label.fl', {}, t, el('input', { name, ...p })), title = v.room || v.server || old?.title || v.address, known = v.channel && (again?.key || here && roomPass.get(v.channel) || old?.rooms?.[v.channel]);
  d.classList.remove('own'); d.onclose = null; d.replaceChildren(el('form', { onsubmit: async e => {
    e.preventDefault(); const q = Object.fromEntries(new FormData(e.target)), shut = async t => t ? await call('protect', { text: t }) || t : ''; const closed = new Promise(r => d.addEventListener('close', r, { once: true })); d.close();
    // The next question uses the same dialog, so this one has to be gone. After a refusal what was tried last counts, not the password of the link.
    await closed; const key = v.key || q.key || again?.key || '', typed = q.password || (again ? '' : v.password) || '';
    const name = q.nickname?.trim(), password = await shut(typed) || !retry && again?.password || ''; if (name) prefs.nickname = name;
    // While the question stood there, we may have come or gone.
    const here = !!state && placeOf(current?.address) === at, old = here ? current : prefs.servers.find(s => placeOf(s.address) === at);
    if (here) return v.channel && void walkIn(v.channel, key);
    // A new password replaces the saved one only after it has worked.
    if (!old) join({ address: v.address, nickname: name, password }); else { if (name) { old.nickname = name; save(); } join(password ? { ...old, password } : old); }
    going = { at, channel: v.channel, key, old: old && password ? old : null, password, link };
  } }, el('h2', { dir: 'auto' }, tr('بریم به {0}؟', iso(title))), el('p.hint.where', {}, v.room && (v.server || old?.title) ? el('span', { dir: 'auto' }, v.server || old.title) : '', el('span', { dir: 'ltr' }, v.address)),
  again ? el('p.why', { role: 'alert' }, whyText(again, { title: old?.title, password: again.password || old?.password })) : '',
  old && !taken ? '' : f('nickname', tr('اسمت'), { required: true, minLength: 3, maxLength: 30, value: again?.name || prefs.nickname, placeholder: tr('بقیه این رو می‌بینن'), spellcheck: false }),
  !here && (retry || v.wants.includes('s') && !old?.password && !again?.password) ? f('password', tr('رمز سرور'), { type: 'password' }) : '', v.wants.includes('r') && !known ? f('key', tr('رمز {0}', v.room || tr('یه کانال دیگه')), { type: 'password' }) : '',
  !here && state ? el('p.hint', {}, tr('از {0} میای بیرون.', iso(state.server))) : '', el('.acts', {}, el('button.go', {}, tr('وارد شو')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال')))));
  d.showModal(); const at0 = (retry && d.querySelector('[name=password]')) || d.querySelector('input') || d.querySelector('.go'); at0.focus(); if (taken) at0.select();
}
/** Into the channel, with what the link or the user said about its password. */
async function walkIn(id, key) {
  key ||= roomPass.get(id);
  const c = state?.channels.find(c => c.id === id); if (!c) return toast(tr('اون کانال دیگه نیست')); if (!c.locked || !key) return enter(c);
  trying = { c, key, set: prefs.keepRooms ? await call('protect', { text: key }) : '' }; net({ op: 'join', channel: Number(id), password: key });
}
/** The server has let us in: only now the new password is kept. */
function landed() { if (!going?.old || placeOf(current?.address) !== going.at) return; const { old, password } = going; going.old = null; if (old.gone) current.gone = true; else { old.password = password; current = old; } }
/** With the first state: on to the channel. True while there is still a way to go. */
function onward() { const g = going; going = null; if (!g?.channel || placeOf(current?.address) !== g.at || mine()?.channel === g.channel) return false; void walkIn(g.channel, g.key); return state.channels.some(c => c.id === g.channel); }
/** The server turned us away: what another try can change brings the question back, so nothing has to be typed again. */
function turnedAway(code) { const g = going; going = null; if (g?.link && /^(ServerInvalidPassword|ClientNicknameInuse|ServerMaxclientsReached|Timeout|Silent|Closed|WrongPort|HalfWay|NoNetwork|NoInternet|NoDns|NoUdp|NotFound|Filtered|SilentHome|NoNick)$/.test(code || '')) openInvite(g.link, { code, name: current?.nickname, password: g.password, key: g.key }); }
/** A link the app was opened with, or got while it was running. */
async function takeInvite() { const l = await call('take_invite').catch(() => ''); if (l) openInvite(l); return !!l; }
/** Links in the chat: ours never leave the app. */
const openUrl = url => LINK.test(url) ? openInvite(url) : call('open_link', { url });
/** What stands for one of our links in the chat. */
const inviteText = l => { const v = readInvite(l); return v ? tr('دعوت به {0}', iso(v.room || v.server || v.address)) : l; };
/** Somebody pastes the link where the address belongs. */
addEventListener('input', e => { const i = e.target; if (i.name === 'address' && LINK.test(i.value)) { const l = i.value; i.value = ''; openInvite(l); } });
