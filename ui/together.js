'use strict';
/* Things for a group: whispering, hearing the last words once more, votes in the chat, and two teams. */

/* ---------- whisper ---------- */
/** `prefs.whisper`: uid → true. Only these people hear you while the key is down, wherever they are; the rule itself is in core/src/audio.rs. */
let whispering = new Set(), toSig = ''; const whisperSaid = new Map();
const confidants = () => (state?.clients || []).filter(c => c.id !== state.me && !isBot(c) && !c.bot && prefs.whisper[c.uid]);
function whisperTo() { if (lost) return; const ids = confidants().map(c => c.id), sig = ids.join(); if (sig === toSig) return; toSig = sig; call('whisper_to', { ids }); }
const whisperPick = () => { const b = keyBtn('whisper'); if (!prefs.keys.whisper) b.textContent = tr('انتخاب کلید'); return b; };
function whisperRow(c) {
  // The switch only chooses who hears it; without the key nothing changes, so the key stands right here.
  const how = el('.how'), draw = () => how.replaceChildren(...(prefs.whisper[c.uid] ? [el('p', {}, tr('این کلید رو نگه دار و حرف بزن. بدونش همه می‌شنون.')), whisperPick()] : []));
  draw(); return [el('label.row', { title: tr('وقتی کلید پچ‌پچ رو نگه داری، فقط کسایی که این رو براشون روشن کردی صدات رو می‌شنون.') }, tr('پچ‌پچ'), el('input.sw', { type: 'checkbox', checked: !!prefs.whisper[c.uid], onchange: e => {
    if (e.target.checked) prefs.whisper[c.uid] = true; else delete prefs.whisper[c.uid]; save(); whisperTo(); draw(); } })), how];
}
function whisperKey() { if (state && !confidants().length) toast(tr('کسی برای پچ‌پچ نیست؛ روی اسمش راست‌کلیک کن و «پچ‌پچ» رو روشن کن')); }
function onWhispers(ids) {
  for (const id of ids) { const c = peers.get(id), k = c?.uid || id; if (!c || whispering.has(id) || Date.now() - (whisperSaid.get(k) ?? 0) < 30000) continue; whisperSaid.set(k, Date.now()); const t = tr('{0} داره باهات پچ‌پچ می‌کنه', iso(c.name)); toast(t); note('channel', t, 'ear'); }
  whispering = new Set(ids); if (state) { drawTiles(false); overlay(); }
}

/* ---------- what did they say? ---------- */
async function sayAgain() { if (!await call('again')) toast(tr('هنوز کسی چیزی نگفته')); }

/* ---------- a vote ---------- */
/** A vote is a plain message, so everybody can take part: those with another client write the number. Every Vox I/O counts for itself. */
const VOTE = '\u{1F4CA} ', VOTE_TIME = 5 * 60000; let vote = null;
function readVote(t) {
  const [q, ...l] = t.split('\n').map(x => x.trim()); if (!q.startsWith(VOTE)) return null; const opts = [];
  for (const x of l) { const m = /^(\d)\) (.+)$/.exec(x); if (m && +m[1] === opts.length + 1) opts.push(m[2]); } return opts.length > 1 && opts.length < 7 ? { q: q.slice(VOTE.length).trim(), opts } : null;
}
function endVote() { if (!vote || vote.over) return; clearTimeout(vote.timer); vote.over = true; drawVote(vote); }
/** It ends by itself when nobody has voted for a while. */
function keepVote() { clearTimeout(vote.timer); vote.timer = setTimeout(endVote, VOTE_TIME); }
/** Looks at every line of the channel. True: it was a number for the vote, and need not be shown. */
function voteSay(m) {
  if (m.system) return false; const who = m.uid || m.name, p = readVote(m.text);
  // One at a time: a second one by somebody else is only a message.
  if (p && !(vote && !vote.over && vote.by !== who)) { endVote(); vote = m.vote = { ...p, by: who, mine: m.mine, votes: new Map(), over: false, box: null }; keepVote(); return false; }
  if (!vote || vote.over) return false; if (who === vote.by && m.text.startsWith(VOTE)) { endVote(); return false; }
  const d = /^\s*([1-6۱-۶])\s*$/.exec(m.text), n = d && ('۰۱۲۳۴۵۶'.indexOf(d[1]) + 1 ? '۰۱۲۳۴۵۶'.indexOf(d[1]) : +d[1]); if (!n || n > vote.opts.length) return false;
  keepVote(); vote.votes.set(who, { n, name: m.name, mine: m.mine }); drawVote(vote); return true;
}
function voteCard(v) { v.box = el('.vote'); drawVote(v); return v.box; }
function drawVote(v) {
  if (!v.box) return; const all = [...v.votes.values()], had = v.box.contains(document.activeElement) ? [...v.box.querySelectorAll('button')].indexOf(document.activeElement) : -1;
  v.box.replaceChildren(el('b', { dir: 'auto' }, v.q), ...v.opts.map((o, i) => {
    const l = all.filter(x => x.n === i + 1), b = el('button', { type: 'button', disabled: v.over, ariaPressed: String(l.some(x => x.mine)), title: l.map(x => x.name).join(tr('، ')), onclick: () => net({ op: 'say', target: 'channel', id: 0, text: String(i + 1) }) }, el('span', { dir: 'auto' }, o), el('em', {}, fa(l.length)));
    b.style.setProperty('--p', all.length ? l.length / all.length : 0); return b; }),
    v.over ? el('small', {}, tr('رأی‌گیری تموم شد')) : v.mine ? el('button.text', { type: 'button', onclick: () => net({ op: 'say', target: 'channel', id: 0, text: VOTE + v.q + '\n' + v.opts.map((o, i) => `${o}: ${all.filter(x => x.n === i + 1).length}`).join(' · ') }) }, tr('تمومش کن')) : el('small', {}, tr('یکی رو بزن')));
  if (had >= 0) v.box.querySelectorAll('button')[had]?.focus();
}
function startVote() {
  if (vote && !vote.over && !vote.mine) return toast(tr('یه رأی‌گیری بازه؛ بذار تموم شه'));
  const d = $('#dlg'), f = (p, must) => el('input', { maxLength: 40, dir: 'auto', placeholder: p, ariaLabel: p, required: must }), opts = el('.votes', {}, f(tr('گزینه‌ی {0}', fa(1)), true), f(tr('گزینه‌ی {0}', fa(2)), true));
  const q = el('input', { maxLength: 80, dir: 'auto', required: true, placeholder: tr('مثلاً چی بازی کنیم؟'), ariaLabel: tr('سؤال') }), more = el('button.text', { type: 'button', onclick: () => { const n = opts.children.length + 1; opts.append(f(tr('گزینه‌ی {0}', fa(n)), false)); opts.lastChild.focus(); more.hidden = n >= 6; } }, tr('یه گزینه‌ی دیگه'));
  d.replaceChildren(el('form', { onsubmit: e => { e.preventDefault(); const l = [...opts.children].map(i => i.value.trim()).filter(Boolean), s = q.value.trim(); if (!s || l.length < 2) return; d.close(); net({ op: 'say', target: 'channel', id: 0, text: [VOTE + s, ...l.map((o, i) => `${i + 1}) ${o}`)].join('\n') }); tab = 'channel'; panel('chat', true); } },
    el('h2', {}, tr('رأی‌گیری')), el('p.hint', {}, tr('بقیه یکی رو می‌زنن، یا شماره‌ش رو توی چت می‌نویسن.')), el('label.fl', {}, tr('سؤال'), q), opts, more, el('.acts', {}, el('button.go', {}, tr('بفرست')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال')))));
  d.onclose = null; d.showModal(); q.focus();
}

/* ---------- two teams ---------- */
/** The move that runs: { no: how many were refused, pass: channel → password }. And where everybody was before: { at, channel, rooms, uids }. */
let moving = null, home = null;
const mix = l => { for (let i = l.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [l[i], l[j]] = [l[j], l[i]]; } return l; };
/** One after the other, yourself last. Two refusals in a row: the server does not let you, so the rest is not asked for; your own move needs no permission. */
async function moveAll(list, pass) { // [person, channel]: who that is by now is found here, since the numbers may be new after a question
  if (lost || !state) return false; list = list.map(([c, ch]) => [nowOf(c)?.id, ch]).filter(([id]) => id != null);
  const me = moving = { no: 0, pass, told: false }, wait = () => new Promise(r => setTimeout(r, 350));
  for (const [id, channel] of [...list].sort((a, b) => (a[0] === state?.me) - (b[0] === state?.me))) {
    if (moving !== me || !state) return; const c = peers.get(id), own = id === state.me; if (!c || c.channel === channel || !state.channels.some(x => x.id === channel) || me.no > 1 && !own) continue;
    const no = me.no; net(own ? { op: 'join', channel: Number(channel), password: pass[channel] || '' } : { op: 'move', id, channel: Number(channel), password: pass[channel] || '' }); await wait(); if (me.no === no) me.no = 0;
  }
  if (moving !== me) return false; moving = null; return true;
}
/** What the server said to it: once is enough for the user. */
function moveError(e) {
  if (e.code === 'ChannelInvalidPassword') { for (const ch of Object.keys(moving.pass)) delete current?.rooms?.[ch]; save(); moving = null; return false; }
  if (!/perm/i.test(e.code)) return false; moving.no++; const told = moving.told; moving.told = true; return told;
}
/** The passwords of the rooms people go to, asked for before anybody moves. Null: the user did not want to. */
async function passes(list) {
  const out = {}; for (const ch of new Set(list.filter(([c, ch]) => nowOf(c)?.channel !== ch).map(l => l[1]))) {
    const c = state?.channels.find(x => x.id === ch); if (!c?.locked) continue; const p = current?.rooms?.[ch] || await ask(tr('رمز {0}', c.name), { type: 'password' }); if (p == null) return null; out[ch] = p; }
  return out;
}
function teams() {
  const d = $('#dlg'), here = mine()?.channel, rooms = state.channels.filter(c => !(c.depth === 0 && spacer(c.name))), at = rooms.findIndex(c => c.id === here), free = [...rooms.slice(at + 1), ...rooms.slice(0, Math.max(0, at))];
  const names = [tr('تیم ۱'), tr('تیم ۲'), tr('بازی نمی‌کنه')], sets = [[], [], []], to = [here, (free.find(c => !c.locked && !state.clients.some(p => p.channel === c.id)) || free.find(c => !c.locked) || free[0])?.id];
  const deal = () => { const l = mix([...sets[0], ...sets[1]]), n = Math.ceil(l.length / 2); sets[0] = l.slice(0, n); sets[1] = l.slice(n); draw(); }, cols = el('.teams'), go = el('button.go', { type: 'button', onclick: start }, tr('ببرشون'));
  for (const c of state.clients) if (c.channel === here && !isBot(c) && !c.bot) sets[c.away != null ? 2 : 0].push(c);
  function draw() {
    cols.replaceChildren(...sets.map((l, k) => el('section', {}, el('h3', {}, names[k]), k < 2 ? el('select', { ariaLabel: tr('کانال {0}', names[k]), onchange: e => { to[k] = e.target.value; ready(); } }, rooms.map(c => el('option', { value: c.id, selected: c.id === to[k] }, spacer(c.name)?.[2].trim() || c.name))) : '',
      ...l.map(c => el('button', { type: 'button', title: tr('بزن تا بره توی تیم بعدی'), 'data-id': c.id, onclick: () => { sets[k] = l.filter(x => x !== c); sets[(k + 1) % 3].push(c); draw(); cols.querySelector(`[data-id="${c.id}"]`)?.focus(); } }, av(c), el('span', { dir: 'auto' }, c.name))))));
    ready();
  }
  function ready() { go.disabled = !sets[0].length || !sets[1].length || !to[1] || to[0] === to[1]; }
  // The next question uses the same window, so this one has to be gone first.
  const shut = () => new Promise(r => { d.onclose = () => { d.classList.remove('own'); r(); }; d.close(); });
  async function start() {
    await shut(); const pass = await passes([0, 1].flatMap(k => sets[k].map(c => [c, to[k]]))); if (!pass) return; if (lost || !state) return toast(tr('اتصال قطع شد؛ داره دوباره وصل می‌شه…')); if (mine()?.channel !== here) return;
    // The question may have stood there for long: some have left, and after a lost line everybody has another number.
    const now = [0, 1].map(k => sets[k].map(nowOf).filter(Boolean)), list = [0, 1].flatMap(k => now[k].map(c => [c, to[k]])), uids = now.flat().map(c => c.uid); if (!now[0].length || !now[1].length) return toast(tr('یکی از تیم‌ها خالی شد؛ دوباره بچین'));
    const real = c => c.real ?? c.name;
    // A second draw in one of the two rooms: everybody still comes back to where it began.
    const on = home && home.at === current?.address && home.rooms.includes(here); home = { at: current?.address, channel: on ? home.channel : here, rooms: to, uids: [...new Set([...(on ? home.uids : []), ...uids])] };
    // The names they gave themselves: yours for them are nobody's business.
    net({ op: 'say', target: 'channel', id: 0, text: '\u{1F3B2} ' + [0, 1].map(k => `${names[k]}: ${now[k].map(real).join(tr('، '))}`).join('\n') }); moveAll(list, pass);
  }
  async function back() { await shut(); if (!state || !home) return; const l = state.clients.filter(c => home.uids.includes(c.uid)).map(c => [c, home.channel]), pass = await passes(l); if (!pass) return; if (await moveAll(l, pass) && !lost && state && l.every(([c, ch]) => [undefined, ch].includes(nowOf(c)?.channel))) home = null; }
  const can = home && home.at === current?.address && state.clients.some(c => home.uids.includes(c.uid) && c.channel !== home.channel);
  d.classList.add('own'); d.replaceChildren(el('h2', {}, tr('تیم‌کشی')), el('p.hint', {}, tr('اسم هرکی رو بزن تا جابه‌جا شه. برای بردن بقیه، سرور باید اجازه‌ش رو بهت داده باشه.')), cols, el('.acts', {}, go, el('button.text', { type: 'button', onclick: deal }, tr('قاطی کن')),
    can ? el('button.text', { type: 'button', onclick: back }, tr('همه رو برگردون')) : '', el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))));
  deal(); d.onclose = () => d.classList.remove('own'); d.showModal();
}
function moreMenu(at) { const p = $('#pop'), b = (t, f) => el('button.text', { onclick: () => { p.hidePopover(); f(); } }, t); p.replaceChildren(b(tr('عکس'), pickShot), b(tr('رأی‌گیری'), startVote), b(tr('تیم‌کشی'), teams), b(tr('چی گفت؟'), sayAgain)); place(p, at); }
