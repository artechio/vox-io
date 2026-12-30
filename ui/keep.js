'use strict';
/* Conversations that stay: what was said in the channel and with each person, one file for each server on this computer, locked by Windows (`chats_save` in main.rs).
   Not kept: who came and went, pictures (only their link) and what the server says by itself. */
const KEEP = { days: 60, lines: 200, talk: 100, people: 40, tabs: 8 };
/** The server we are on: { at, ready, list: 'channel', 'server' or 'u:' + unique id → { name, open, l } }. */
let past = null, pastT = 0, pastQ = Promise.resolve();
const pastKey = (k, uid) => typeof k !== 'number' ? k : (uid ||= chatUid.get(k) ?? peers.get(k)?.uid) ? 'u:' + uid : null;
const pastOf = (k, name = '') => past.list.get(k) || past.list.set(k, { name, open: false, l: [] }).get(k);
function readChats(t) {
  const list = new Map(); let v; try { v = JSON.parse(t); } catch { return list; } const since = Date.now() - KEEP.days * 864e5;
  if (Array.isArray(v)) for (const [k, c] of v) { const l = (c?.l || []).filter(m => m.at > since && typeof m.text === 'string'); if (l.length) list.set(k, { name: String(c.name || ''), open: !!c.open, l }); }
  return list;
}
/** Lines from the file as the chat wants them. Their pictures come with a click, not all at once. */
const revive = l => l.map(o => { const m = { ...o, at: new Date(o.at), no: ++lineNo }; if (!m.mine) known(m); for (const s of shotsIn(m.text)) if (!shots.has(s.key)) shots.set(s.key, {}); return m; });
/** A conversation begins, perhaps with what was said before. */
function begin(k) {
  if (chats.has(k)) return chats.get(k); const key = typeof k === 'number' && past?.ready && pastKey(k), old = key && past.list.get(key);
  const l = old ? revive(old.l) : []; chats.set(k, l); if (old && !old.open) { old.open = true; keepSoon(); } return l;
}
function remember(k, m) {
  if (!past || m.note || m.system || typeof m.text !== 'string') return; const key = pastKey(k, !m.mine && typeof k === 'number' && m.uid); if (!key) return;
  const c = pastOf(key), name = m.real ?? m.name, p = typeof k === 'number' && (peers.get(k)?.real ?? peers.get(k)?.name ?? (m.mine ? '' : name)); if (p) c.name = p; c.open = true;
  c.l.push({ at: +m.at, name, uid: m.uid, text: m.text, kind: m.kind, ...m.mine && { mine: true }, ...m.bot && { bot: true } }); const max = key === 'channel' ? KEEP.lines : KEEP.talk; if (c.l.length > max) c.l.splice(0, c.l.length - max); keepSoon();
}
/** A closed tab stays closed; its conversation is there again when it is opened. */
function shutChat(k) { const key = pastKey(k), c = key && past?.list.get(key); if (c?.open) { c.open = false; keepSoon(); } }
const keepSoon = () => { pastT ||= setTimeout(keepNow, 3000); };
function keepNow() {
  clearTimeout(pastT); if (!pastT || !past?.ready) return pastQ; pastT = 0; const last = c => c.l.at(-1)?.at || 0;
  const { at, list } = past, all = [...list], own = all.filter(([k]) => k.startsWith('u:')).sort((a, b) => last(b[1]) - last(a[1])).slice(0, KEEP.people), text = JSON.stringify([...all.filter(([k]) => !k.startsWith('u:')), ...own]);
  return pastQ = pastQ.then(() => call('chats_save', { address: at, text })).catch(() => {});
}
/** On a server: what was said there last time stands above what is said now. */
async function loadChats() {
  if (!prefs.keepChat || !current) return; const at = placeOf(current.address); if (past?.at === at) return;
  const p = past = { at, ready: false, list: new Map() }, text = await pastQ.then(() => call('chats_load', { address: at })).catch(() => ''); if (past !== p) return;
  const early = p.list, last = c => c.l.at(-1).at; p.list = readChats(text); p.ready = true;
  const above = (k, l) => { const now = chats.get(k) || [], have = new Set(now.map(m => +m.at)); chats.set(k, [...revive(l.filter(m => !have.has(m.at))), ...now].sort((a, b) => a.at - b.at)); };
  let tabs = KEEP.tabs; for (const [k, c] of [...p.list].sort((a, b) => last(b[1]) - last(a[1]))) {
    if (!k.startsWith('u:')) { above(k, c.l); continue; } const uid = k.slice(2), id = [...peers.values()].find(x => x.uid === uid)?.id;
    if (id != null && chats.has(id)) above(id, c.l); else if (c.open && tabs-- > 0) { const n = id ?? --parked; chatUid.set(n, uid); above(n, c.l); }
  }
  for (const [k, c] of early) { const o = p.list.get(k); if (o) { o.l.push(...c.l); o.open ||= c.open; o.name = c.name || o.name; } else p.list.set(k, c); }
  if (early.size) keepSoon(); drawn = null; drawChat();
}
/** Leaving the server: written down, and out of the memory. */
function leaveChats() { keepNow(); clearTimeout(pastT); pastT = 0; past = null; }
/** Everything that was said, also under the bell and in what was collected meanwhile. Fails when a file could not be deleted. */
function forgetChats(seen) {
  clearTimeout(pastT); pastT = 0; if (past) { past.list = new Map(); past.ready = true; } const job = pastQ.then(() => call('chats_forget')); pastQ = job.catch(() => {});
  if (seen) { drafts.clear(); if (typeof tab === 'number') $('#sayIn').value = ''; for (const k of [...chats.keys()]) if (typeof k === 'number') { chats.delete(k); chatUid.delete(k); fresh.delete(k); if (tab === k) tab = 'channel'; } else chats.set(k, chats.get(k).filter(m => k === 'server' && m.note)); endVote(); drawn = null; drawChat();
    for (let i = notices.length; i--;) if (notices[i].k != null) notices.splice(i, 1); drawBell(); happened = []; chatted = []; waiting = null; closeBack(); }
  return job;
}

/* ---------- lines of a chat ---------- */
let lineNo = 0;
const clockOf = d => fa(d.toTimeString().slice(0, 5));
function dayName(d) {
  const day = x => new Date(x.getFullYear(), x.getMonth(), x.getDate()), n = Math.round((day(new Date()) - day(d)) / 864e5);
  return n === 0 ? tr('امروز') : n === 1 ? tr('دیروز') : d.toLocaleDateString(lang === 'fa' ? 'fa-IR' : 'en', { weekday: 'long', day: 'numeric', month: 'long' });
}
/** What stands in the list: [key, how to make it]. The same key means that the old element can stay. */
function rowsOf(l, k) {
  const rows = [], day = (m, prev) => { const d = m.at.toDateString(); if (prev ? prev.at.toDateString() !== d : d !== new Date().toDateString()) { const t = dayName(m.at); rows.push(['d' + d + t, () => el('p.day', {}, t)]); } };
  if (k !== 'server') { l.forEach((m, i) => { const p = l[i - 1]; day(m, p); const c = joins(m, p); rows.push(['m' + m.no + c, () => line(m, c)]); }); return rows; }
  let g = null, prev = null, clock = ''; const time = m => { const t = clockOf(m.at); if (t === clock) return ''; clock = t; return t; };
  const put = m => { const e = m.ev, t = time(m), row = g = { m, n: 1, all: [m], what: e.what, why: e.why, by: e.by, end: e.end, who: [e], rooms: e.what === 'moved' ? [e.room] : [], t }; rows.push(row); };
  for (const m of l) {
    const e = m.ev; if (prev && prev.at.toDateString() !== m.at.toDateString()) g = null; day(m, prev);
    if (e && g && !e.by && !g.by && !e.end && !g.end && m.at - g.m.at < 3e5) {
      // One person going round is one line, and so are several who do the same.
      if (e.what === 'moved' && !e.why && !g.why && g.what !== 'left' && g.who.length === 1 && e.uid && g.who[0].uid === e.uid) { g.rooms.push(e.room); g.n++; g.all.push(m); prev = m; continue; }
      if (e.what === g.what && e.why === g.why && g.rooms.length === (e.what === 'moved' ? 1 : 0) && g.rooms[0] === (e.what === 'moved' ? e.room : undefined) && !g.who.some(w => w.uid === e.uid)) { g.who.push(e); g.n++; g.all.push(m); prev = m; continue; }
    }
    if (e) put(m); else { g = null; const c = joins(m, prev), t = m.note || m.system ? time(m) : (clock = '', ''); rows.push(['m' + m.no + c + t, () => m.icon === 'plug' ? el('p.day', {}, m.text, ' ', el('time', {}, clockOf(m.at))) : line(m, c, t)]); }
    prev = m;
  }
  return rows.map(r => Array.isArray(r) ? r : ['g' + r.m.no + '.' + r.n + r.t, () => event(r)]);
}
/** The sentence with something else than text in its gaps. */
const fillIn = (key, ...kids) => tr(key, ...kids.map((_, i) => '\0' + i + '\0')).split('\0').map((t, i) => i % 2 ? kids[+t] : t);
const evFace = who => Object.assign(av(who), { who });
/** Who came, went or walked where. Everything one by one is in the title. */
function event(g) {
  const many = g.who.length > 1, names = g.who.slice(0, 3).flatMap((w, i) => [i ? tr('، ') : '', el('b', { dir: 'auto' }, nameFor(w.uid, w.name))]), rest = g.who.length - 3; if (rest > 0) names.push(' ', tr('و {0} نفر دیگه', fa(rest)));
  const way = g.rooms.slice(-4).flatMap((r, i) => [i ? ' › ' : g.rooms.length > 4 ? '… › ' : '', el('bdi', {}, r)]), who = el('span', {}, names), to = el('span', {}, way);
  const said = g.what === 'joined' ? way.length ? fillIn('{0} وصل شد و رفت به {1}', who, to) : fillIn(many ? '{0} وصل شدن' : '{0} وصل شد', who) : g.why === 'KickChannel' ? [who, ' ', tr('رو از کانال انداختن بیرون')] : g.what === 'moved' ? fillIn(many ? '{0} رفتن به {1}' : '{0} رفت به {1}', who, to)
    : g.why === 'KickServer' ? [who, ' ', tr('رو از سرور انداختن بیرون')] : g.why === 'KickServerBan' ? [who, ' ', tr('رو بن کردن')] : g.why === 'LostConnection' ? [who, ' ', tr(many ? 'اتصالشون قطع شد' : 'اتصالش قطع شد')] : fillIn(many ? '{0} از سرور رفتن' : '{0} از سرور رفت', who);
  return el('.ev' + (g.what === 'left' ? '.gone' : ''), { title: g.all.map(m => [m.at.toLocaleString(lang === 'fa' ? 'fa-IR' : 'en'), nameFor(m.ev.uid, m.ev.name), m.ev.room].filter(Boolean).join(' · ')).join('\n') }, el('.evp' + (many ? '.two' : ''), {}, g.who.slice(0, 2).map(w => evFace({ name: nameFor(w.uid, w.name), uid: w.uid, bot: w.bot }))), el('p', { dir: root.dir }, said, g.by ? [' ', el('small', {}, '(', el('bdi', {}, g.by), ')')] : '', g.end || ''), g.t ? el('time', {}, g.t) : '');
}

/* ---------- what the server says ---------- */
/** The reason somebody gave, at the end of a sentence. */
const because = x => x.text ? ': ' + iso(x.text) : '';
const banLength = s => s > 0 ? (BANS.some(b => b[1] === s) ? tr(BANS.find(b => b[1] === s)[0]) : span(Math.max(60, s))) : tr('برای همیشه');
/** Thrown out of a channel: where we landed, so it is not told as a walk of our own. */
let thrown = '';
/** The message of the server for everybody who comes in: a line, a window, or a window and out again. */
function onHost({ mode, text }) {
  if (mode === 1) return onChat({ kind: 'server', system: true, text });
  const at = current, name = at?.title || tr('سرور'); if (mode === 3) { leaving = true; call('disconnect'); }
  const show = () => {
    const open = document.querySelector('dialog[open]'); if (open) return open.addEventListener('close', () => setTimeout(show), { once: true });
    if (mode !== 3 && current !== at) return; const d = $('#dlg'); d.onclose = () => { if (state && (!prefs.toured || showNext)) setTimeout(arrived, 500); };
    d.replaceChildren(el('form', { method: 'dialog' }, el('h2', { dir: 'auto' }, name), el('p.host', { dir: 'auto', tabIndex: 0 }, rich(text)), mode === 3 ? el('p.hint', {}, tr('سرور فعلاً کسی رو راه نمی‌ده.')) : null, el('.acts', {}, el('button.go', { autofocus: true }, tr('باشه'))))); d.showModal();
  };
  show();
}

/* ---------- people with another program ---------- */
/** No Vox I/O, not a bot of ours, not ourselves. A very old Vox I/O looks the same. */
const foreign = c => !!c && !c.vox && !c.bot && !isBot(c) && c.id !== state?.me;
const asked3 = new Set();
/** The way to us with this place in it, as long as it fits into a message. */
function invitation(c) {
  const room = state.channels.find(r => r.id === c.channel), plain = { address: current.address }, links = [[current, room], [plain, room && { ...room, name: '' }], [plain]].map(a => writeInvite(...a)).filter(l => readInvite(l)); links.push(INVITE);
  const text = l => tr('من با Vox I/O میام این‌جا؛ رایگانه و همین سرور رو باز می‌کنه:') + ` [URL]${l}[/URL]`; return links.map(text).find(t => pieces(t).length === 1) || text(INVITE);
}
async function recruit(c) {
  if (ownPc(current.address)) return toast(tr('این آدرس فقط روی کامپیوتر خودته؛ با IP اینترنتت وصل شو'));
  const at = c.uid; if (!await ask(tr('{0} رو به Vox I/O دعوت کنیم؟', iso(c.name)), { confirm: true, ok: tr('بفرست'), hint: tr('یه پیام خصوصی با لینک همین کانال می‌گیره.') + (ownNet(current.address) ? ' ' + tr('این لینک فقط توی شبکه‌ی خودت کار می‌کنه.') : '') })) return;
  const now = state?.clients.find(x => x.uid === at); if (!now) return toast(tr('این فرد از سرور رفته')); asked3.add(at); net({ op: 'say', target: 'private', id: now.id, text: invitation(now) }); openPerson(now.uid, now.id);
}
const bringRow = (c, close) => foreign(c) ? el('button.text', { ic: 'web', onclick: () => { close(); recruit(c); } }, asked3.has(c.uid) ? tr('دعوت دوباره به Vox I/O') : tr('دعوت به Vox I/O')) : '';

/* ---------- a talk key that does nothing ---------- */
let muteSaid = 0;
/** The microphone is switched off: the key cannot change that, but it can say so. */
function talkKey() { if (!muted || !state || Date.now() - muteSaid < 8000) return; muteSaid = Date.now(); ring('mute', tr('میکروفونت بسته‌ست')); toast(tr('میکروفونت بسته‌ست؛ اول بازش کن')); }
function onNoKeys({ name }) {
  keysHidden = Date.now();
  if (!Object.values(prefs.keys).some(Boolean) && !prefs.pads.some(p => p.key)) return;
  const t = name ? tr('{0} با دسترسی مدیر ویندوز بازه و کلیدهات توی این برنامه کار نمی‌کنن. اگه می‌شه بدون Run as administrator بازش کن، یا میکروفون رو بذار روی «وقتی حرف می‌زنم»', iso(name)) : tr('این برنامه با دسترسی مدیر ویندوز بازه و کلیدهات این‌جا کار نمی‌کنن. اگه می‌شه بدون Run as administrator بازش کن، یا میکروفون رو بذار روی «وقتی حرف می‌زنم»');
  toast(t); if (state) note('channel', t, 'mic'); if (prefs.notify.win) winNote(tr('کلیدهات این‌جا کار نمی‌کنن'), t);
}
