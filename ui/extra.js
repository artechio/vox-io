'use strict';
/* Settings, notifications, invitations, moderation, bug reports. Loaded before app.js, so nothing here runs on its own. */

/* ---------- notifications ---------- */
/** id, name, whether it is important enough to be heard with the sound of others off. */
const NOTES = [['on', 'وصل شدن'], ['off', 'قطع شدن', 1], ['join', 'ورود یه نفر به کانالت'], ['friend', 'آنلاین شدن مخاطب‌ها'], ['leave', 'رفتن یه نفر از کانالت'], ['pm', 'پیام خصوصی', 1], ['poke', 'سیخونک', 1], ['chat', 'پیام کانال'], ['mute', 'قطع و وصل شدن میکروفون و صدا']];
const winNote = (title, text, chat) => call('toast', { title: title.replace(/[\u2066-\u2069]/g, ''), text, chat: chat == null ? null : { k: chat, uid: uidAt(chat), at: current?.address } });
function voices() { const all = window.speechSynthesis?.getVoices() || [], own = all.filter(v => v.lang.toLowerCase().startsWith(lang)); return own.length ? own : all.filter(v => v.lang.startsWith('en')); }
function ring(id, text, body = '', chat = null) {
  const n = prefs.notify, key = ['unmute', 'deaf', 'undeaf'].includes(id) ? 'mute' : id;
  if (n.win && key !== 'mute' && !n.off.includes(key) && !document.hasFocus()) winNote(text, body, chat);
  if (n.mode === 'off' || n.off.includes(key)) return;
  if (deaf && key !== 'mute' && !n.deaf && !NOTES.find(x => x[0] === key)?.[2]) return;
  if (n.mode === 'sound') return call('notify', { name: id, volume: n.volume });
  const v = voices().find(v => v.name === n.voice) || voices()[0]; if (!v) return call('notify', { name: id, volume: n.volume });
  const u = new SpeechSynthesisUtterance(text.replace(/[\u2066-\u2069]/g, '')); u.voice = v; u.lang = v.lang; u.volume = n.volume; u.rate = 1.1; speechSynthesis.cancel(); speechSynthesis.speak(u);
}

/* ---------- logo ---------- */
/** Green like Artech I/O by default; the other themes lend it their own colour. */
const logoInk = () => prefs.theme === 'panel' ? '#00c49a' : THEMES[prefs.theme][2][1];
/** The mark in the window, and the icon in the title bar and the taskbar. */
function paintLogo() {
  root.style.setProperty('--logo', logoInk()); for (const s of document.querySelectorAll('.mark')) if (!s.firstChild) s.append(document.createElementNS('http://www.w3.org/2000/svg', 'path'));
  for (const p of document.querySelectorAll('.mark path')) p.setAttribute('d', LOGO.bars);
  const draw = n => { const c = el('canvas', { width: n, height: n }).getContext('2d'), side = n < 48 ? 446 : 452; c.scale(n / side, n / side); c.fillStyle = prefs.theme === 'panel' ? '#0b0c0e' : THEMES[prefs.theme][2][0]; c.beginPath(); c.roundRect(0, 0, side, side, side * .225); c.fill();
    c.translate(side / 2 - 215.2, side / 2 - 142); c.fillStyle = logoInk(); c.fill(new Path2D(n < 48 ? LOGO.few : LOGO.bars)); return [...c.getImageData(0, 0, n, n).data]; };
  call('set_icon', { small: draw(32), big: draw(64) });
}
const sponsor = () => el('button.sponsor', { type: 'button', onclick: visitSponsor }, tr('با حمایت Artech I/O Studio'), el('b', { dir: 'ltr' }, 'artechio.com'));
/** Start page: who pays for this, how far the goal is, and who helped. */
const money = n => fa(String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, lang === 'fa' ? '٬' : ','));
function drawSupport() {
  const { goal: g, people = [] } = prefs.support || {}, N = 40, part = g ? Math.min(1, g.raised / g.target) : 0, lit = part ? Math.max(1, Math.floor(part * N)) : 0, row = $('#support .fans')?.scrollLeft || 0;
  $('#support').replaceChildren(
    el('.top', {}, el('button.who-pays', { type: 'button', onclick: visitSponsor }, el('span', {}, tr('با حمایت')), el('strong', { dir: 'ltr' }, 'Artech I/O Studio'), el('span', { dir: 'ltr' }, 'artechio.com')), el('button.go', { type: 'button', onclick: () => call('open_link', { url: 'https://reymit.ir/artechio' }) }, tr('حمایت مالی'))),
    ...(g ? [el('.goal', {}, el('b', { dir: 'auto' }, (lang === 'fa' ? g.title_fa || g.title : g.title || g.title_fa) || tr('هدف')), el('span', {}, tr('{0} از {1} تومان', money(g.raised), money(g.target)), ' · ', pct(Math.floor(g.raised / g.target * 100)))),
      el('.lamps', { ariaHidden: 'true' }, Array.from({ length: N }, (_, i) => el('i' + (i < lit ? '.y' : ''))))] : []),
    ...(people.length ? [el('.fans', { role: 'list', tabIndex: 0, ariaLabel: tr('حامیان'), onwheel: e => { if (e.deltaY && e.currentTarget.scrollWidth > e.currentTarget.clientWidth) { e.preventDefault(); e.currentTarget.scrollLeft += (lang === 'fa' ? -1 : 1) * e.deltaY; } } }, people.map(p => el('span', { role: 'listitem' }, el('b', { dir: 'auto' }, p.name), p.amount ? el('small', {}, tr('{0} تومان', money(p.amount))) : '')))] : []));
  if (row) $('#support .fans')?.scrollTo(row, 0);
}
/** What was known last stays when the answer does not come. The settings come back with their keys in another order, so the order does not count.
    When the box would change its size under your eyes, it waits until the start page comes up again. */
async function lookForSupport() {
  const s = await call('support').catch(() => null), sum = v => { const g = v?.goal; return JSON.stringify([g && [g.title, g.title_fa, g.raised, g.target], (v?.people || []).map(p => [p.name, p.amount])]); }, size = v => !!v?.goal + '' + !!v?.people?.length;
  if (!s || sum(s) === sum(prefs.support)) return; const was = prefs.support, same = size(s) === size(was), seen = body.dataset.view === 'hello' && !$('dialog[open]'), box = $('#support'), h = box.offsetHeight; prefs.support = s; save(); if (!same && seen) return; drawSupport();
  // One name more may need another line and push the servers down: then it waits, too.
  if (seen && box.offsetHeight !== h) { prefs.support = was; drawSupport(); prefs.support = s; }
}
function visitSponsor() { call('open_link', { url: 'https://artechio.com' }); }

/* ---------- my voice, disguised, and my entrance ---------- */
const MORPHS = { robot: 'ربات', radio: 'بی‌سیم', cave: 'غار', water: 'زیر آب', deep: 'بم', high: 'زیر' };
/** Off again with every start. The last one stays picked for the key. */
function setMorph(k) { if (k) prefs.morph = k; setAudio({ morph: k }); if (state) drawTiles(false); drawDock(); for (const b of document.querySelectorAll('.morphs button')) b.ariaPressed = String(b.value === k); }
const morphKey = () => { setMorph(prefs.audio.morph ? '' : MORPHS[prefs.morph] ? prefs.morph : 'robot'); toast(prefs.audio.morph ? tr('صدات: {0}', tr(MORPHS[prefs.audio.morph])) : tr('صدای خودت')); };
function morphGroup(test) {
  const g = el('.kinds.morphs', { role: 'group', ariaLabel: tr('تغییر صدا') }, ['', ...Object.keys(MORPHS)].map(k => el('button', { type: 'button', value: k, ariaPressed: String(prefs.audio.morph === k), onclick: () => setMorph(k) }, k ? tr(MORPHS[k]) : tr('صدای خودم'))));
  return group(tr('تغییر صدا'), el('p.hint', {}, tr('بقیه صدات رو همین‌طوری می‌شنون. هر بار که برنامه باز بشه، این تغییر خاموشه.')), g, el('.f', {}, el('span', {}, tr('کلید')), el('div', {}, keyBtn('morph'))), el('div', {}, test));
}
const entrance = () => prefs.pads.find(p => p.id === prefs.enter);
/** A clip that is not here (or no longer) is fetched; on a real arrival only for the next time, so that nothing plays late. */
async function playEnter(p, test) {
  const go = () => call('enter_sound', { path: p.path, volume: p.volume * .8, test }).then(() => true, () => false);
  let ok = await bring(p) && await go(); if (!ok && p.src && p.path) { p.path = ''; ok = await bring(p) && test && await go(); }
  if (!test) { if (ok) pollFx(); } else if (!ok) toast(p.src && !p.path ? tr('«{0}» از سایت دانلود نشد', padName(p)) : tr('«{0}» پخش نشد. شاید فایلش جابه‌جا شده', padName(p)));
}
let enterT = 0; // walking through the list with the keyboard fetches only where it stops
function enterGroup() {
  const hear = el('button.text', { type: 'button', disabled: !entrance(), onclick: () => playEnter(entrance(), true) }, tr('بشنو'));
  return group(tr('صدای ورود'), el('p.hint', {}, tr('وقتی وارد یه کانال می‌شی، دو ثانیه‌ی اول این صدا برای بقیه پخش می‌شه. اگه میکروفون بسته باشه، پخش نمی‌شه.')),
    field(tr('انتخاب صدا'), el('select', { onchange: e => { prefs.enter = e.target.value; hear.disabled = !entrance(); clearTimeout(enterT); enterT = setTimeout(() => { if (entrance()) bring(entrance()); }, 800); save(); } }, el('option', { value: '' }, tr('هیچی')), prefs.pads.map(p => el('option', { value: p.id, selected: p.id === prefs.enter }, padName(p))))), el('div', {}, hear));
}
/** Coming into a channel with people in it. Going back and forth does not play it again and again. */
const came = new Map(); let coming = 0;
function arrive(ch) {
  clearTimeout(coming); const at = current?.address + ' ' + ch, now = Date.now(), p = entrance(); if (!p || !mayHere('b', ch) || now - (came.get(at) ?? -1e9) < 60000 || now - (came.get('') ?? -1e9) < 5000) return;
  const my = coming = setTimeout(async () => {
    if (!await bring(p) || Date.now() - now > 3200 || my !== coming || entrance() !== p || at !== current?.address + ' ' + ch) return;
    const me = mine(); if (!me || me.channel !== ch || muted || !state.clients.some(c => c.channel === ch && c.id !== me.id && !isBot(c))) return;
    if (!me.granted && Number(state.channels.find(c => c.id === ch)?.talkPower || 0) > me.power) return;
    came.set(at, Date.now()); came.set('', Date.now()); playEnter(p, false);
  }, 700);
}

/* ---------- games ---------- */
async function invite(c) {
  const u = await ask(tr('دعوت به {0}', game.name), { dir: 'ltr', placeholder: 'steam://joinlobby/…', ok: tr('بفرست'), hint: tr('اگه لینک لابی استیم داری، این‌جا بذار. اگه خالی بمونه، دعوت فقط بازی رو باز می‌کنه.') }); if (u == null) return;
  const lobby = u.trim(); if (lobby && !/^steam:\/\/joinlobby\/\d+\/\d+\/\d+$/.test(lobby)) return toast(tr('این لینک لابی نیست'));
  const to = c && stillHere(c); if (c && !to) return; net({ op: 'say', target: c ? 'private' : 'channel', id: to?.id || 0, text: tr('بیا {0} بازی کنیم:', game.name) + ' ' + (lobby || 'steam://run/' + game.app) }); if (to) openPerson(to.uid, to.id);
}

/* ---------- sound of a program, through the bot ---------- */
async function appSound() {
  const d = $('#dlg'), draw = async () => {
    const list = await call('audio_apps');
    d.replaceChildren(el('h2', {}, tr('صدای یه برنامه')), el('p.hint', {}, tr('اسپاتیفای، ساندکلاد یا هر چیز دیگه‌ای رو خودت پخش کن؛ بات همون صدا رو به کانال می‌رسونه.')),
      list.length ? el('.pick', {}, list.map(a => el('button', { type: 'button', dir: 'auto', onclick: () => { d.close(); bot({ op: 'listen', pid: a.pid, name: a.name }); toast(tr('بات برای خودت بی‌صداست، چون صدای اصلی رو می‌شنوی')); } }, a.name, a.on ? el('small', {}, tr('داره پخش می‌کنه')) : ''))) : el('p', {}, tr('الان هیچ برنامه‌ای صدا پخش نمی‌کنه. اول آهنگ رو پخش کن.')),
      el('.acts', {}, el('button.go', { type: 'button', onclick: draw }, tr('دوباره بگرد')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))));
  };
  await draw(); d.onclose = null; if (!d.open) d.showModal();
}
/** You already hear the program itself, so the bot is silent for you alone. */
let botQuiet = '';
function quietBot(clients) { if (lost) return; const b = clients.find(isBot), now = b && music.live ? 'on' + b.id : ''; if (now === botQuiet) return; botQuiet = now; if (b) net({ op: 'volume', id: b.id, volume: music.live ? 0 : prefs.volumes[b.uid] ?? 1 }); }

/* ---------- moderation ---------- */
const BANS = [['۱۰ دقیقه', 600], ['۱ ساعت', 3600], ['۱ روز', 86400], ['۱ هفته', 604800], ['برای همیشه', 0]];
const span = s => { const d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60); return fa(d ? tr('{0} روز و {1} ساعت', d, h) : h ? tr('{0} ساعت و {1} دقیقه', h, m) : tr('{0} دقیقه', m)); };
let infoOf = null;
/** What the server knows about someone, and what an admin can do. Who may do what is up to the server. */
function moderate(c, at) {
  const p = $('#pop'), id = c.id, close = () => p.hidePopover(), b = (ic, t, f, k = '') => el('button.text' + k, { ic, onclick: f }, t), S = state;
  const send = cmd => { const now = stillHere(c); if (now) net({ op: cmd.op, id: now.id, ...cmd }); }; // whoever that is by now
  const why = async (t, ok) => ask(t, { ok, placeholder: tr('دلیل، اگه خواستی') });
  const groups = (title, list, on, f) => { p.replaceChildren(el('h2', { dir: 'auto' }, c.name), el('p', {}, title), el('.groups', {}, list.map(g => el('label.row', {}, el('span', { dir: 'auto' }, g.name), el('input.sw', { type: 'checkbox', checked: on(g), onchange: e => f(g, e.target.checked, e.target) }))))); place(p, at); };
  infoOf = id; net({ op: 'info', id });
  p.replaceChildren(...[el('h2', { dir: 'auto' }, c.name), c.desc && el('p', { dir: 'auto' }, c.desc), el('p', { id: 'cinfo' }, c.country || ''),
    c.begs != null && el('p', { dir: 'auto' }, tr('اجازه‌ی حرف زدن می‌خواد') + (c.begs ? ': ' + c.begs : '')),
    c.channel !== mine()?.channel && b('come', tr('آوردن به کانال من'), () => { close(); send({ op: 'move', channel: Number(mine().channel) }); }),
    b('move', tr('بردن به کانال…'), () => { p.replaceChildren(el('h2', { dir: 'auto' }, tr('{0} رو به کدوم کانال ببریم؟', c.name)), el('.groups', {}, S.channels.filter(x => x.id !== c.channel && !(x.depth === 0 && spacer(x.name))).map(x => b(null, x.name, () => { close(); const now = stillHere(c); if (now) carry(now.id, x); })))); place(p, at); }),
    b('mic', c.granted ? tr('پس گرفتن اجازه‌ی حرف زدن') : tr('اجازه‌ی حرف زدن بده'), () => { close(); send({ op: 'grant', on: !c.granted }); }),
    b('tag', tr('گروه سرور…'), () => groups(tr('گروه سرور'), S.sgroups || [], g => (peers.get(id)?.gids || []).includes(g.id), (g, on) => send({ op: 'group', group: g.id, on }))),
    c.db && !c.bot && b('music', tr('موزیک و ساندبورد…'), () => allowOne(c, at)),
    b('tag', tr('نقش توی کانال…'), () => groups(tr('نقش توی کانال'), S.cgroups || [], g => peers.get(id)?.cg === g.id, (g, on, box) => { for (const x of p.querySelectorAll('.sw')) x.checked = x === box; send({ op: 'channelGroup', group: g.id }); })),
    c.db && b('key', tr('دسترسی‌های شخصی…'), () => { close(); rights('client', c.db, tr('دسترسی‌های {0}', c.name), null, null, c.name); }),
    c.db && b('key', tr('دسترسی‌های شخصی توی این کانال…'), () => { close(); const r = S.channels.find(x => x.id === (peers.get(id) || c).channel); if (r) rights('there', c.db, tr('{0} توی {1}', c.name, roomTitle(r)), null, r.id, c.name); }),
    b('pen', tr('توضیح کنار اسم'), async () => { close(); const t = await ask(tr('توضیح {0}', c.name), { value: c.desc || '', ok: tr('ذخیره') }); if (t != null) send({ op: 'describe', text: t.trim() }); }),
    b('flag', tr('شکایت'), async () => { close(); const t = await ask(tr('شکایت از {0}', c.name), { ok: tr('بفرست'), placeholder: tr('چی شده؟') }); if (t?.trim()) send({ op: 'complain', text: t.trim() }); }),
    b('go', tr('بیرون انداختن از کانال'), async () => { close(); const t = await why(tr('{0} رو از کانال بندازیم بیرون؟', c.name), tr('بنداز بیرون')); if (t != null) send({ op: 'kick', server: false, text: t.trim() }); }, '.del'),
    b('go', tr('بیرون انداختن از سرور'), async () => { close(); const t = await why(tr('{0} رو از سرور بندازیم بیرون؟', c.name), tr('بنداز بیرون')); if (t != null) send({ op: 'kick', server: true, text: t.trim() }); }, '.del'),
    b('ban', tr('بن…'), () => { p.replaceChildren(el('h2', { dir: 'auto' }, tr('بن کردن {0}', c.name)), ...BANS.map(([t, secs]) => b('clock', tr(t), async () => { close(); const r = await why(tr('{0} بن بشه؟', c.name) + ' ' + tr(t), tr('بن کن')); if (r != null) send({ op: 'ban', secs, text: r.trim() }); }, '.del'))); place(p, at); }, '.del')].filter(Boolean));
  place(p, at);
}
/** Somebody else into another channel, by menu or by dragging the name. The server decides whether you may. */
async function carry(id, ch, again) {
  const c = peers.get(id); if (!c || c.channel === ch.id) return; if (id === state.me) return enter(ch);
  let password = ch.locked && !again && current?.rooms?.[ch.id] || ''; trying = password ? { c: ch, carry: id } : null;
  if (ch.locked && !password) { password = await ask(again ? tr('رمز {0} عوض شده', ch.name) : tr('رمز {0}', ch.name), { type: 'password', ok: tr('جابه‌جا کن') }); if (password == null) return; }
  const now = stillHere(c); if (!now) return; net({ op: 'move', id: now.id, channel: Number(ch.id), password });
}
let dragged = null;
/** The list waits with a change while somebody is being dragged out of it. */
function undrag() { dragged = null; if (roomsLate && state) drawRooms(); }
function dropOn(e, ch) {
  const mark = on => e.classList.toggle('drop', on);
  e.ondragover = v => { if (dragged != null) { v.preventDefault(); mark(true); } }; e.ondragleave = () => mark(false);
  e.ondrop = v => { v.preventDefault(); mark(false); const id = dragged; undrag(); if (id != null) carry(id, ch); };
}
function onInfo(i) { const e = $('#cinfo'); if (e && i.id === infoOf) e.textContent = [i.ping != null && tr('پینگ {0}', fa(Math.round(i.ping))), i.time != null && tr('{0} هست که این‌جاست', span(i.time)), i.idle > 60 && tr('{0} هست که ساکته', span(i.idle)), i.ip].filter(Boolean).join(' · '); }

/* ---------- bug report ---------- */
const REPO = 'https://github.com/artechio/vox-io';
const secrets = () => [...prefs.servers.flatMap(s => [s.address, s.address.split(':')[0], s.title, s.nickname]), prefs.nickname, ...[...peers.values()].flatMap(p => [p.name, p.real]), ...Object.values(prefs.people).flatMap(p => [p.name, p.was])].filter(Boolean);
async function report() {
  const text = await call('read_log', { secrets: secrets() }), d = $('#dlg'), version = /Vox I\/O (\d+\.\d+\.\d+)/.exec(text)?.[1] || '';
  const what = el('textarea', { rows: 3, dir: 'auto', placeholder: tr('مثلاً: بعد از وصل شدن صدای کسی نمیاد') }), log = el('textarea.mono', { rows: 4, dir: 'ltr', value: text, spellcheck: false });
  let asked = false; const send = el('button.go', {}, tr('بفرست')), voice = voiceBox(d);
  const full = () => `${what.value.trim()}\n\nVox I/O ${version}\n${navigator.userAgent.match(/Edg\/[\d.]+/)?.[0] || ''}\n\n${log.value.trim()}`;
  d.classList.add('own'); d.replaceChildren(el('form', { onsubmit: async e => {
    // Straight to the maker of the app. Nobody needs an account for that, and nobody else reads it.
    e.preventDefault(); if (send.disabled) return;
    // Asked for once more: nearly every report is about how somebody sounds, and the log cannot say that.
    if (!voice.has() && !asked) { asked = true; voice.beg(); send.textContent = tr('بدون صدا بفرست'); return; }
    send.disabled = true; const go = send; const ok = await call('report_send', { what: what.value.trim() || (voice.has() ? 'No words, only a voice sample' : 'No words, only the log'), text: log.value.trim() + (voice.has() ? `\n\nsample: ${voice.how()}` : ''), voice: voice.has() }).catch(() => false); if (go.isConnected && d.open) d.close(); // it may take a while, and another question may stand there
    toast(tr(ok ? 'فرستاده شد. ممنون!' : 'الان فرستاده نشد. نگهش می‌دارم و بعداً خودم دوباره می‌فرستم'));
  } }, el('h2', {}, tr('گزارش باگ')), voice, el('label.fl', {}, tr('چی شد؟ (اگه خواستی بنویس)'), what), el('label.fl', {}, tr('لاگ برنامه'), log),
    el('p.hint', {}, tr('فقط سازنده‌ی برنامه این گزارش رو می‌بینه. آدرس‌ها و اسم‌ها رو حذف کردیم، ولی خودت هم یه نگاه بنداز.')),
    el('.acts', {}, send, el('button.text', { type: 'button', title: tr('توی گیت‌هاب همه می‌تونن ببیننش'), onclick: () => { what.required = true; const ok = what.reportValidity(); what.required = false; if (ok) public_(); } }, tr('ثبت توی گیت‌هاب')), el('button.text', { type: 'button', onclick: () => copy(full()) }, tr('کپی')), el('button.text', { type: 'button', onclick: () => call('open_log') }, tr('فایل لاگ')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال')))));
  async function public_() {
    await copy(full());
    // Windows cuts very long links, so the log itself travels by clipboard.
    const w = what.value.trim(); let n = w.length, u; do { u = `${REPO}/issues/new?template=bug.yml&title=${encodeURIComponent(w.split('\n')[0].slice(0, Math.min(70, n)))}&version=${version}&what=${encodeURIComponent(w.slice(0, n))}`; n = Math.floor(n * .8); } while (u.length > 1900);
    call('open_link', { url: u }); d.close(); toast(tr('لاگ کپی شد؛ توی گیت‌هاب Ctrl+V بزن'));
  }
  d.onclose = () => { d.classList.remove('own'); call('sample_drop').catch(() => {}); }; d.showModal(); voice.rec.focus();
}
/** What comes and how long each part takes, as wide as its share: it stands there before anything begins, so that nobody is taken by surprise. `at(n)`: this part is on. */
function turns(l) {
  const e = el('.vplan', { role: 'list' }, l.map(([n, t]) => el('span', { role: 'listitem', style: `flex-grow:${n}` }, tr(t, fa(n)))));
  e.at = n => [...e.children].forEach((p, i) => { p.className = i === n ? 'on' : i < n ? 'was' : ''; if (i === n) p.setAttribute('aria-current', 'step'); else p.removeAttribute('aria-current'); }); return e;
}
/** Whoever talks in the silence is told at once and it begins anew; the third time it goes on, for a room in which somebody else never stops. `f(strict)` is false when it was not silent. */
async function inSilence(f, again, here) { for (let i = 0; ; i++) { const r = await f(i < 2); if (r !== false || !here()) return r; again(); await new Promise(r => setTimeout(r, 2200)); if (!here()) return false; } }
/** The first seconds are silent, so that the noise of the room can be heard alone: that is what noise removal has to learn. Teaching it with somebody's voice needs
    their yes, which stands with the sample; without it the sample is for their own trouble only.
    A sample of the own microphone, for "I sound dull". Only by a press of the button, heard before it goes, and never part of a report that goes by itself. */
function voiceBox(d) {
  const SECS = 8, HUSH = 3, N = 40, may = el('input.sw', { type: 'checkbox' }); let has = false, state = 'idle', clock, hush;
  const say = el('span', { role: 'status' }), time = el('time', { ariaHidden: 'true' }), wave = el('.vwave', { ariaHidden: 'true' }, Array.from({ length: N }, () => el('i'))), bars = [...wave.children];
  const plan = turns([[HUSH, '{0} ثانیه سکوت'], [SECS - HUSH, '{0} ثانیه حرف زدن']]), num = el('b'); const part = n => { plan.at(n); box.dataset.part = n; };
  const main = el('button.vbtn', { type: 'button', onclick: () => state === 'done' ? hear() : record() }), text = (t, f) => el('button.text', { type: 'button', onclick: f }, t);
  const again = text(tr('دوباره ضبط کن'), () => record()), drop = text(tr('پاکش کن'), () => { has = false; call('sample_drop'); put('idle'); main.focus(); });
  const go = () => d.querySelector('.go'), clear = () => bars.forEach(b => { b.className = ''; b.style.removeProperty('--v'); });
  /** idle, rec, early (somebody talked in the silence), done or play; the words say the same as the picture. */
  function put(s, t) {
    clearInterval(clock); clearTimeout(hush); state = box.dataset.s = s; const label = tr({ idle: 'ضبط کن', rec: 'داره ضبط می‌کنه', early: 'داره ضبط می‌کنه', done: 'گوش بده', play: 'داره پخش می‌شه' }[s]);
    main.replaceChildren(s === 'rec' ? num : svg(s === 'idle' || s === 'early' ? I.mic : I.play)); main.ariaLabel = main.title = label; main.disabled = s === 'rec' || s === 'early' || s === 'play'; again.hidden = drop.hidden = s !== 'done';
    if (s === 'idle') clear(); part(s === 'rec' ? 0 : -1); time.hidden = s === 'rec' || s === 'early'; time.textContent = tr('{0} ثانیه', fa(SECS)); say.textContent = t || tr({ idle: 'دکمه رو بزن؛ خودش می‌گه کی ساکت باشی و کی حرف بزنی', rec: 'هنوز حرف نزن', early: 'زود حرف زدی؛ از اول می‌شمارم', done: 'ضبط شد؛ همراه گزارش فرستاده می‌شه', play: 'صدات این شکلیه' }[s]);
  }
  /** Every bar in its turn, over the eight seconds; while it records, the button counts down to the next part. */
  const run = f => { const t0 = performance.now(); let done = 0, talk = false; clock = setInterval(() => { const at = (performance.now() - t0) / 1000; if (state === 'rec' && !talk && at >= HUSH) { talk = true; part(1); say.textContent = tr('حالا حرف بزن'); }
      if (state === 'rec') num.textContent = fa(Math.max(1, Math.ceil((talk ? SECS : HUSH) - at))); while (done < N && done <= at / SECS * N) f(bars[done++]); time.textContent = tr('{0} ثانیه', fa(Math.max(1, Math.ceil(SECS - at)))); }, 60); };
  async function record() {
    box.classList.remove('beg'); has = false; const here = () => box.isConnected && d.open;
    const r = await inSilence(async strict => {
      clear(); put('rec'); go().disabled = true; run(b => { b.className = 'on'; b.style.setProperty('--v', lvl(mic.db)); });
      const x = await call('sample', { strict }).catch(() => ({ state: 'none' })); clearInterval(clock); return x.state === 'talked' ? false : x;
    }, () => { clear(); put('early'); }, here);
    if (!here()) { call('sample_drop').catch(() => {}); return; }
    has = r.state === 'ok'; go().disabled = false; put(has ? 'done' : 'idle', !has ? tr('از میکروفون چیزی نیومد') : r.db < -45 ? tr('خیلی آرومه، ولی همین رو هم می‌شه فرستاد') : ''); if (has) go().textContent = tr('بفرست'); main.focus();
  }
  function hear() { call('sample_play'); put('play'); bars.forEach(b => { b.className = ''; }); run(b => { b.className = 'on'; }); hush = setTimeout(() => { if (box.isConnected && state === 'play') { bars.forEach(b => { b.className = 'on'; }); put('done'); main.focus(); } }, SECS * 1000 + 200); }
  const box = el('.voicebox', {}, el('.vhead', {}, el('b', {}, tr('صدات رو برامون بفرست')), el('.acts', {}, again, drop)), el('.vrec', {}, main, el('div', {}, el('.vsay', {}, say, time), wave, plan)), el('p.hint', {}, tr('اگه توی کانالی، بقیه هم می‌شنون چی می‌گی.')),
    el('label.row', {}, el('span', {}, tr('استفاده از این صدا برای بهتر کردن حذف نویز'), el('small', {}, tr('فقط سازنده‌ی برنامه بهش دسترسی داره و جایی منتشر نمی‌شه.'))), may));
  put('idle'); d.addEventListener('close', () => { clearInterval(clock); clearTimeout(hush); }, { once: true }); box.has = () => has; box.rec = main; box.how = () => `${HUSH} s of silence, then ${SECS - HUSH} s of talking; may teach the noise removal: ${may.checked ? 'yes' : 'no'}`;
  box.beg = () => { box.classList.add('beg'); say.textContent = tr('یه نمونه از صدات هم بفرست؛ بدون اون سخت می‌شه فهمید مشکل چیه.'); main.focus(); }; return box;
}

/** Something went wrong in the run before. The first time the user is asked, with the text itself; from then on it goes alone, or never. */
async function lookForTrouble() {
  if (prefs.send === false) return; const t = await call('trouble', { secrets: secrets() }).catch(() => null); if (!t) return;
  if (!prefs.send) {
    while (document.querySelector('dialog[open]')) await new Promise(r => setTimeout(r, 1000));
    const d = $('#dlg'); let say = null; const answer = v => () => { say = v; d.close(); };
    d.replaceChildren(el('form', { onsubmit: e => { e.preventDefault(); answer(true)(); } }, el('h2', {}, tr('دفعه‌ی قبل یه مشکلی پیش اومد')), el('p.askp', {}, tr('گزارش این مشکل رو برای سازنده‌ی برنامه بفرستم تا درستش کنه؟ از این به بعد هم گزارش‌ها خودکار فرستاده می‌شن.')),
      el('p.hint', {}, tr('این گزارش اسم، آدرس سرور و چت نداره. از تنظیمات، بخش هویت و امنیت، می‌تونی خاموشش کنی.')), el('details', {}, el('summary', {}, tr('ببین چی فرستاده می‌شه')), el('textarea.mono', { rows: 9, dir: 'ltr', readOnly: true, value: [...t.what, '', t.text].join('\n') })),
      el('.acts', {}, el('button.go', {}, tr('بفرست')), el('button.text', { type: 'button', onclick: answer(false) }, tr('نه، هیچ‌وقت')))));
    d.showModal(); await new Promise(r => { d.onclose = r; }); if (say == null) return; prefs.send = say; save(); if (!say) { call('trouble_off').catch(() => {}); return; }
  }
  call('trouble_send', { secrets: secrets() }).catch(() => {});
}
// Mistakes of the page itself stand in the log, too: what and where, once each.
{ const seen = new Set(), tell = (m, at) => { const t = `${m} (${at})`; if (seen.size > 20 || seen.has(t) || /ResizeObserver/.test(m)) return; seen.add(t); call('page_error', { text: t }).catch(() => {}); }, where = e => /[\w-]+\.js:\d+:\d+/.exec(e?.stack || '')?.[0] || '?';
  addEventListener('error', e => { if (e.message) tell(e.message, e.error ? where(e.error) : `${(e.filename || '').split('/').pop()}:${e.lineno}`); }); addEventListener('unhandledrejection', e => { if (e.reason instanceof Error) tell(e.reason.message, where(e.reason)); }); }

/* ---------- settings ---------- */
let cfgTab = 'sound';
async function openSettings() {
  const d = $('#cfg'), a = prefs.audio, [dev, vs] = await Promise.all([call('devices'), call('voice_state')]); let testing = false;
  const list = (k, items) => { const known = items.some(i => i.id === a[k]); return el('select', { onchange: e => setAudio({ [k]: e.target.value || null }) }, el('option', { value: '', selected: !known }, tr('پیش‌فرض ویندوز')), items.map(i => el('option', { value: i.id, selected: i.id === a[k] }, i.name))); };
  const sw = k => el('input.sw', { type: 'checkbox', checked: a[k], onchange: e => setAudio({ [k]: e.target.checked }) });
  const own = (o, k, f) => el('input.sw', { type: 'checkbox', checked: o[k], onchange: e => { o[k] = e.target.checked; save(); f?.(o[k]); } });
  const gain = (k, max, f) => { const out = el('output', {}, pct(Math.round(a[k] * 100))); return el('.row', {}, el('input', { type: 'range', min: 0, max, step: .05, value: a[k], oninput: e => { setAudio({ [k]: +e.target.value }); out.textContent = pct(Math.round(e.target.value * 100)); f?.(); } }), out); };
  const btn = (t, f, c = '.text') => el('button' + c, { type: 'button', onclick: f }, t), again = () => { d.close(); openSettings(); };
  const test = btn(tr('صدای خودم رو بشنوم'), () => { testing = !testing; call('monitor', { on: testing }); test.textContent = testing ? tr('توقف') : tr('صدای خودم رو بشنوم'); });
  const TAB_ICONS = { sound: 'mic', voice: 'wave', notify: 'bell', look: 'look', safe: 'guard', over: 'layer', keys: 'keys' };
  const TABS = {
    sound: ['صدا و میکروفون', () => [[checkGroup(() => { const y = page.scrollTop; show(cfgTab); page.scrollTop = y; }, () => { testing = false; test.textContent = tr('صدای خودم رو بشنوم'); }), group(tr('میکروفون'), el('canvas', { id: 'gwave', ariaHidden: 'true' }), field(tr('دستگاه'), list('input', dev.input)), standLine('input'), noMic(), field(tr('بلندی'), gain('mic_gain', 2)), el('.f', {}, el('span', {}, tr('باز شدن میکروفون')), modeSeg()), gateRow(), el('div', {}, test))],
      [group(tr('خروجی صدا'), field(tr('دستگاه'), list('output', dev.output)), standLine('output'), field(tr('بلندی صدای بقیه'), gain('out_gain', 2, drawVol)), field(tr('یکسان کردن بلندی بقیه'), sw('even_in')), field(tr('حذف نویز بقیه'), sw('clean_in')), field(tr('حذف اکوی بقیه'), sw('undo_in')), field(tr('موزیک بات‌ها'), sw('hear_music')), field(tr('ساندبورد بقیه'), sw('hear_fx')), field(tr('کم شدن موزیک موقع حرف زدن'), sw('duck')), field(tr('صدای هر نفر از یه طرف'), sw('place')), el('p.hint', {}, tr('صدای هر نفر رو یه کم از چپ یا راست می‌شنوی. فقط با هدفون معلوم می‌شه.'))),
        group(tr('تمیز کردن صدا'), el('.f', {}, el('span', {}, tr('حذف نویز')), seg(a.noise, [['off', tr('خاموش')], ['normal', tr('معمولی')], ['strong', tr('قوی')]], v => setAudio({ noise: v }))), field(tr('حذف اکو'), sw('echo')), field(tr('یکسان کردن بلندی'), sw('agc')), field(tr('صدای استودیویی'), sw('studio')), el('p.hint', {}, tr('صدات رو شفاف و یکدست می‌کنه. با «صدای خودم رو بشنوم» امتحانش کن.')))]]],
    voice: ['صدای من', () => [[cmdGroup(vs, sw)], [morphGroup(test), enterGroup(), voiceGroup(vs, sw)]]],
    notify: ['اعلان‌ها', () => [[noteList()], [noteMode(), backGroup(own), lookGroup(own), group(tr('اعلان ویندوز'), field(tr('نشون بده'), own(prefs.notify, 'win')), el('p.hint', {}, tr('وقتی توی یه برنامه‌ی دیگه باشی، اعلان با متن پیام گوشه‌ی صفحه میاد.')), el('div', {}, btn(tr('امتحانش کن'), () => winNote('Vox I/O', tr('اعلان‌ها این شکلی میان.'), null))))]]],
    look: ['ظاهر و زبان', () => [[themeGroup()], [group(tr('زبان'), seg(lang, [['en', 'English'], ['fa', 'فارسی']], v => { setLang(v); again(); })), group(tr('جای سرورها'), seg(prefs.rail, [['left', tr('چپ')], ['right', tr('راست')]], v => { prefs.rail = root.dataset.rail = v; save(); drawTiles(false); })), group(tr('بنر سرور'), field(tr('نشون بده'), own(prefs, 'banner', () => { drawBanner(); drawHostBtn(); })), el('p.hint', {}, tr('این عکس رو مدیر سرور گذاشته و از سایت خودش میاد.'))), shutGroup()]]],
    safe: ['هویت و امنیت', () => [[faceGroup(btn), identityGroup(btn)], [secretGroup(own, btn), proxyGroup(own)]]],
    over: ['روی بازی', () => overTab(own)],
    keys: ['کلید و بازی', () => [[group(tr('کلیدها'), ...Object.entries(VK).map(([k, t]) => el('.f', {}, el('span', {}, tr(t)), el('div', {}, keyBtn(k)))), el('p.hint', {}, tr('کلیدها توی بازی هم کار می‌کنن. برای پاک کردن هر کلید، Backspace رو بزن.')))],
      [group(tr('بازی'), field(tr('نشون بده'), own(prefs, 'game', on => call('show_game', { on }))), el('p.hint', {}, tr('اسم بازیت رو کسایی می‌بینن که Vox I/O دارن.')))]]],
  };
  const page = el('.body'), nav = el('.tabs', { role: 'tablist' });
  const show = k => { cfgTab = k; testing = false; test.textContent = tr('صدای خودم رو بشنوم'); overShown = k === 'over'; overlay(); call('monitor', { on: false }); if (onVoice) { onVoice = null; call('voice_job', { kind: 'stop', action: '' }); } page.replaceChildren(...TABS[k][1]().map(c => el('.col', {}, c))); page.dataset.tab = k; page.scrollTop = 0; for (const b of nav.children) b.ariaSelected = String(b.dataset.tab === k); wake(300); };
  nav.append(...Object.entries(TABS).map(([k, [t]]) => { const b = el('button', { ic: TAB_ICONS[k], type: 'button', onclick: () => show(k) }, tr(t)); b.dataset.tab = k; b.setAttribute('role', 'tab'); return b; }));
  d.replaceChildren(el('.phead', {}, el('h2', {}, tr('تنظیمات')), btn(tr('راهنما'), () => { d.close(); showNews('all'); }), btn(tr('گزارش باگ'), report), btn(tr('بستن'), () => d.close(), '.go')), nav, page, el('.foot', {}, aboutRow(), sponsor()));
  show(TABS[cfgTab] ? cfgTab : 'sound');
  d.onclose = () => { checkOn++; overShown = false; overlay(); call('monitor', { on: false }); call('voice_job', { kind: 'stop', action: '' }); onVoice = null; pushKeys(); }; d.tabIndex = -1; d.showModal(); d.focus(); wake(300);
}
function themeGroup() {
  const g = el('.themes', { role: 'group' }, Object.entries(THEMES).map(([k, [name, , [bg, hot, ink]]]) => { const b = el('button.theme', { type: 'button', ariaPressed: String(prefs.theme === k), onclick: () => { setTheme(k); for (const x of g.children) x.ariaPressed = String(x === b); } }, el('i', { ariaHidden: 'true' }, el('u'), el('u'), el('u'), el('u'), el('u'), el('u')), el('span', {}, k === 'light' ? tr(name) : name)); for (const [n, v] of [['--a', bg], ['--b', hot], ['--c', ink]]) b.style.setProperty(n, v); return b; }));
  return group(tr('ظاهر'), g);
}
function noteList() {
  const n = prefs.notify;
  return group(tr('کدوم اعلان‌ها بیاد؟'), ...NOTES.map(([id, t]) => el('.f.note-row', {}, el('span', {}, tr(t)), el('button.text', { type: 'button', ariaLabel: tr('امتحان {0}', tr(t)), onclick: () => { const off = n.off; n.off = []; const m = n.mode; if (m === 'off') n.mode = 'sound'; ring(id, tr(t)); n.off = off; n.mode = m; } }, tr('بشنو')), el('input.sw', { type: 'checkbox', ariaLabel: tr(t), checked: !n.off.includes(id), onchange: e => { n.off = n.off.filter(x => x !== id); if (!e.target.checked) n.off.push(id); save(); } }))));
}
function noteMode() {
  const n = prefs.notify, box = el('fieldset'), draw = () => { const vs = voices(); box.replaceChildren(...[el('h3', {}, tr('چطور خبر بده؟')), seg(n.mode, [['sound', tr('با صدا')], ['voice', tr('با گفتار')], ['off', tr('هیچی')]], v => { n.mode = v; save(); draw(); }),
    n.mode === 'voice' && (vs.length ? field(tr('گوینده'), el('select', { onchange: e => { n.voice = e.target.value; save(); ring('pm', tr('پیام خصوصی')); } }, vs.map(v => el('option', { value: v.name, selected: v.name === n.voice }, v.name.replace(/^Microsoft /, '').replace(/ - .*/, ''))))) : el('p.hint', {}, tr('ویندوزت گوینده نداره؛ به‌جاش صدا پخش می‌شه.'))),
    n.mode !== 'off' && field(tr('بلندی'), el('input', { type: 'range', min: 0, max: 1, step: .05, value: n.volume, oninput: e => { n.volume = +e.target.value; save(); }, onchange: () => ring('pm', tr('پیام خصوصی')) })),
    n.mode !== 'off' && field(tr('وقتی صدای بقیه قطعه'), seg(n.deaf, [[false, tr('فقط مهم‌ها')], [true, tr('همه')]], v => { n.deaf = v; save(); }))].filter(Boolean)); };
  if (window.speechSynthesis) speechSynthesis.onvoiceschanged = () => box.isConnected && draw(); draw(); return box;
}
function identityGroup(btn) {
  const box = el('fieldset'), run = async (act, id = '', name = '') => { try { ids = await call('identity', { act, id, name }) || ids; } catch { toast(tr('تنظیمات ذخیره نشد')); } draw(); };
  const draw = () => box.replaceChildren(el('h3', {}, tr('هویت‌ها')), el('p.hint', {}, tr('سرور تو رو با هویتت می‌شناسه، نه با اسمت. اگه توی تیم‌اسپیک مدیری، هویتت رو از اون‌جا بیار تا دسترسی‌هات هم بیاد.')),
    ...ids.list.map(i => { const def = i.id === ids.default; return el('.idn', {}, el('div', {}, el('b', { dir: 'auto' }, i.name), el('small', { dir: 'ltr' }, i.uid), el('small', {}, tr('سطح امنیت {0}', fa(i.level)) + (def ? ' · ' + tr('پیش‌فرض') : ''))), el('.acts', {},
      def ? '' : btn(tr('پیش‌فرض کن'), () => run('default', i.id)), btn(tr('تغییر اسم'), async () => { const n = await ask(tr('اسم هویت'), { value: i.name }); if (n?.trim()) run('rename', i.id, n.trim()); }),
      btn(tr('خروجی'), async () => { if (await ask(tr('هر کسی این فایل رو داشته باشه، می‌تونه به‌جای تو وصل بشه. فقط پیش خودت نگهش دار.'), { confirm: true, ok: tr('ذخیره') }) && await call('identity_export', { id: i.id }).catch(() => false)) toast(tr('ذخیره شد')); }),
      ids.list.length > 1 ? btn(tr('حذف'), async () => { if (await ask(tr('هویت «{0}» پاک بشه؟ دسترسی‌های این هویت دیگه برنمی‌گرده.', i.name), { confirm: true, ok: tr('پاک کن') })) run('remove', i.id); }, '.text.del') : '')); }),
    el('.acts', {}, btn(tr('آوردن از فایل'), async () => { const n = ids.list.length; try { ids = await call('identity_import') || ids; if (ids.list.length > n) toast(tr('هویت اضافه شد')); } catch (e) { toast(e === 'already here' ? tr('این هویت رو از قبل داری') : tr('این فایل، فایل هویت نیست')); } draw(); }, '.key'), btn(tr('هویت تازه'), async () => { const n = await ask(tr('اسم هویت'), { ok: tr('بساز') }); if (n?.trim()) run('create', '', n.trim()); })),
    el('p.hint', {}, tr('توی تیم‌اسپیک از منوی Tools برو به Identities، روی هویتت راست‌کلیک کن و Export رو بزن.')));
  draw(); return box;
}
const notGone = () => toast(tr('یه فایل پاک نشد. چند لحظه دیگه دوباره امتحان کن'));
/** The web goes through the proxy of Windows, voices never do. What Windows has now is looked up whenever the page opens. */
function proxyGroup(own) {
  const now = el('p.hint', { role: 'status' }); call('proxy_now').then(p => { now.textContent = !p ? tr('الان پراکسی ویندوز خاموشه.') : p === '?' ? tr('این نوع پراکسی ویندوز پشتیبانی نمی‌شه. یه پراکسی HTTP لازمه.') : tr('پراکسی ویندوز: {0}', iso(p)); }, () => {});
  return group(tr('اینترنت'), field(tr('استفاده از پراکسی ویندوز'), own(prefs, 'proxy')), now, el('p.hint', {}, tr('برای آپدیت، پیدا کردن صدا، آیکن‌ها، بنر سرور و فرستادن گزارش. صدای تماس و اتصال به سرور از پراکسی رد نمی‌شه.')));
}
function secretGroup(own, btn) {
  const wipeAll = (q, f) => async () => { if (await ask(q, { confirm: true, ok: tr('پاک کن') })) { for (const s of prefs.servers) f(s); save(); drawSaved(); drawServers(); toast(tr('پاک شد')); } };
  return group(tr('رمزها و سابقه'), field(tr('ذخیره‌ی رمز کانال‌ها'), own(prefs, 'keepRooms', on => { if (!on) { for (const s of prefs.servers) delete s.rooms; save(); } })), field(tr('ذخیره‌ی چت‌ها'), own(prefs, 'keepChat', on => { if (on) { if (state) loadChats(); } else { past = null; forgetChats().catch(notGone); } })), el('p.hint', {}, tr('رمزها و چت‌ها فقط روی همین کامپیوترن و با حساب ویندوزت قفل می‌شن.')),
    field(tr('فرستادن خودکار گزارش مشکل‌ها'), own(prefs, 'send', on => { if (!on) call('trouble_off').catch(() => {}); })), el('p.hint', {}, tr('اگه مشکلی پیش بیاد، دفعه‌ی بعد که برنامه رو باز کنی گزارشش برای سازنده‌ی برنامه فرستاده می‌شه؛ بدون اسم، آدرس و چت.')),
    el('.acts', {}, btn(tr('پاک کردن رمز کانال‌ها'), wipeAll(tr('رمز همه‌ی کانال‌ها پاک بشه؟'), s => { delete s.rooms; })), btn(tr('پاک کردن چت‌ها'), async () => { if (await ask(tr('چت‌های همه‌ی سرورها پاک بشه؟'), { confirm: true, ok: tr('پاک کن') })) await forgetChats(true).then(() => toast(tr('پاک شد')), notGone); }), btn(tr('پاک کردن رمز سرورها'), wipeAll(tr('رمز همه‌ی سرورها پاک بشه؟'), s => { s.password = ''; })), btn(tr('پاک کردن آیکن سرورها'), wipeAll(tr('آیکن همه‌ی سرورها پاک بشه؟'), s => { delete s.icon; }))));
}
