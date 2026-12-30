'use strict';
/* More of the admin's things (`core/src/desk.rs`): everybody who was ever here, the log, passwords that end, what the server does by itself, and where a permission comes from.
   The two lists come in pages and fill themselves, so they get the box of `manage` and look whether it is still theirs. */
/** Part of the window of the server that fills itself. `on`: whether it is still there. */
const ownList = f => { const box = el('.rows'), at = current; f(box, () => box.isConnected && !!state && current === at); return [box]; };
const day = t => t > 0 ? when(t) : tr('هیچ‌وقت');

/* ---------- everybody ---------- */
let crowd = null; // what was read and looked for, for the way back from the permissions of somebody
/** `ban`: puts somebody into the form for bans. */
const everybody = ban => ownList(async (box, on) => {
  const S = crowd?.back && crowd.at === current ? crowd : { at: current, all: [], from: 0, more: true, full: false, shown: 100, q: '', found: null, no: false }; S.back = false; crowd = S; let turn = 0, loading = false;
  const back = () => { S.back = true; deskTab = 'people'; manage(); }, leave = f => { S.top = box.parentElement?.scrollTop; f(); };
  const find = el('input', { type: 'search', dir: 'auto', value: S.q, placeholder: tr('اسم یا شناسه'), ariaLabel: tr('بگرد') }), list = el('.rows');
  const line = p => {
    const c = state.clients.find(c => c.db === p.db), name = nameFor(p.uid, p.name);
    return el('.idn', {}, el('div', {}, el('b', { dir: 'auto' }, name), name !== p.name ? el('small', { dir: 'auto' }, p.name) : '', el('small', {}, [c ? tr('آنلاین') : tr('آخرین بار: {0}', day(p.at)), p.times > 1 && tr('{0} بار اومده', fa(p.times)), p.ip && 'IP: ' + iso(p.ip)].filter(Boolean).join(' · ')), p.text ? el('small', { dir: 'auto' }, p.text) : ''), el('.acts', {},
      el('button.text', { type: 'button', onclick: () => writeTo(p.uid, name) }, tr('پیام آفلاین')), el('button.text', { type: 'button', onclick: () => leave(() => rights('client', p.db, tr('دسترسی‌های {0}', name), back, null, name)) }, tr('دسترسی‌ها')), el('button.text', { type: 'button', onclick: () => ban(p.uid) }, tr('بن…')),
      c ? '' : sure(tr('پاک کردن سابقه'), async b => { b.disabled = true; if (!await desk({ do: 'forget', db: p.db })) { b.disabled = false; return; } if (S.all.some(x => x.db === p.db)) S.from = Math.max(0, S.from - 1); S.all = S.all.filter(x => x.db !== p.db); if (S.found) S.found = S.found.filter(x => x.db !== p.db); if (on()) draw(); })));
  };
  function draw() {
    const l = (S.found || S.all).filter(p => !isServerQuery(p.uid)).sort((a, b) => b.at - a.at), rest = l.length > S.shown;
    list.replaceChildren(...l.slice(0, S.shown).map(line), !l.length && !loading ? el('p.empty', {}, S.no || !S.found ? tr('سرور اجازه نمی‌ده این بخش رو ببینی.') : tr('چیزی پیدا نشد')) : '', loading ? el('p.empty', {}, tr('یه لحظه…')) : rest || !S.found && S.more ? el('button.text', { type: 'button', onclick: () => { S.shown += 100; if (rest) draw(); else load(); } }, tr('بیشتر')) : '');
  }
  /** The server gives the oldest first, so up to ten pages are read before "last seen" can mean anything. A search in between only puts this off. */
  async function load() {
    const me = ++turn; S.full = S.no = false; loading = true; draw();
    for (let n = 0; S.more && n < 10; n++) {
      await slowly(); if (!on() || me !== turn) return; const at = S.from, r = await desk({ do: 'people', from: at }, n > 0); if (!on() || me !== turn) return; if (!r) { S.no = !S.all.length; if (S.no) S.more = false; break; }
      S.from += r.data.length; S.more = r.data.length >= 100; const had = new Set(S.all.map(p => p.db)); S.all.push(...r.data.filter(p => !had.has(p.db)));
    }
    S.full = true; loading = false; draw();
  }
  /** The server knows only the names people gave themselves, so our own names for them are looked for here. */
  async function look(q) {
    const me = ++turn, mine2 = n => n?.toLowerCase().includes(q.toLowerCase()), still = () => on() && me === turn; loading = true; S.found = []; S.no = false; draw(); await slowly(); if (!still()) return;
    const r = await desk({ do: 'people', find: q }); if (!still()) return; const l = r?.data || [], add = x => { for (const p of x) if (!l.some(y => y.db === p.db)) l.push(p); }; add(S.all.filter(p => mine2(nameFor(p.uid, p.name))));
    for (const [u] of Object.entries(prefs.people).filter(([u, p]) => mine2(p.name) && !l.some(x => x.uid === u)).slice(0, 5)) { if (!r) break; await slowly(); if (!still()) return; add((await desk({ do: 'people', find: u }, true))?.data || []); if (!still()) return; }
    S.found = l; S.no = !r; loading = false; draw();
  }
  let wait; find.oninput = () => { clearTimeout(wait); wait = setTimeout(() => { if (!on()) return; S.q = find.value.trim(); S.shown = 100; if (S.q) return look(S.q); S.found = null; if (!S.full) return load(); turn++; loading = S.no = false; draw(); }, 400); };
  box.append(el('p.hint', {}, tr('این‌ها همه‌ی کسایی هستن که حداقل یه بار به این سرور اومدن. اگه سابقه‌ی کسی رو پاک کنی، گروه‌ها و دسترسی‌هاش هم پاک می‌شن.')), find, list); await null; if (!on()) return;
  if (S.q ? !S.found : !S.full) return S.q ? look(S.q) : load(); draw(); if (S.top) box.parentElement.scrollTop = S.top;
});
/** The number of ServerQuery's own guest, who is nobody. */
const isServerQuery = uid => uid === 'U2VydmVyUXVlcnk=' || uid === 'ServerQuery';

/* ---------- the log ---------- */
/** `2026-12-29 08:05:03.173351|INFO    |VirtualServer |1  |words`; anything else stands as it is, and a line of `=` only parts two starts of the server. */
function logLine(t) { const m = /^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)[^|]*\|\s*(\w+)\s*\|([^|]*)\|([^|]*)\|(.*)$/s.exec(t); return m ? { at: m[1], bad: /ERROR|WARNING|CRITICAL/.test(m[2]), text: m[5].trim() } : /^=+$/.test(t.trim()) || !t.trim() ? null : { at: '', bad: false, text: t.trim() }; }
const serverLog = () => ownList(async (box, on) => {
  let l = [], next = null, busy = false; const find = el('input', { type: 'search', dir: 'auto', placeholder: tr('بگرد: اسم، گروه، کانال…'), ariaLabel: tr('بگرد'), oninput: () => draw() }), list = el('.rows.log');
  function draw() {
    const q = find.value.trim().toLowerCase(), x = l.filter(m => !q || m.text.toLowerCase().includes(q));
    list.replaceChildren(...x.map(m => el('p' + (m.bad ? '.bad' : ''), { dir: 'ltr' }, el('time', {}, m.at), m.text)), !x.length && !busy ? el('p.empty', {}, q ? next ? tr('توی این بخش پیدا نشد. قدیمی‌ترها رو هم بیار.') : tr('چیزی پیدا نشد') : tr('سرور اجازه نمی‌ده این بخش رو ببینی.')) : '', busy ? el('p.empty', {}, tr('یه لحظه…')) : next ? el('button.text', { type: 'button', onclick: load }, tr('قدیمی‌تر')) : '');
  }
  async function load() { if (busy) return; busy = true; draw(); const was = next, r = await desk({ do: 'log', ...(was ? { from: was } : {}) }); busy = false; if (!on()) return; if (r) { l.push(...r.data.lines.map(logLine).filter(Boolean)); next = r.data.next && r.data.next !== was && r.data.lines.length ? r.data.next : null; } draw(); }
  box.append(find, list); await null; load();
});

/* ---------- passwords that end ---------- */
const PASS_FOR = [['۱ ساعت', 3600], ['۱ روز', 86400], ['۱ هفته', 604800], ['۱ ماه', 2592000]];
function passTab(l, row, drop, show) {
  const pass = el('input', { required: true, dir: 'auto', placeholder: tr('رمز'), autocomplete: 'off', maxLength: 60 }), who = el('input', { dir: 'auto', placeholder: tr('برای چه کسی؟'), maxLength: 80 }), time = pickOf(PASS_FOR.map(([t, s]) => [String(s), tr(t)]), '86400', { ariaLabel: tr('این رمز چه مدت کار کنه؟') });
  const key = el('input', { type: 'password', placeholder: tr('رمز کانال'), autocomplete: 'new-password', hidden: true }), room = pickOf([['0', tr('کانال پیش‌فرض')], ...state.channels.filter(c => !(c.depth === 0 && spacer(c.name))).map(c => [c.id, c.name])], '0', { ariaLabel: tr('مهمون وارد کدوم کانال بشه؟'), onchange: () => { key.hidden = !state.channels.find(c => c.id === room.value)?.locked; key.value = ''; key.required = !key.hidden && !passOf(room.value); key.placeholder = key.hidden || key.required ? tr('رمز کانال') : tr('بدون تغییر'); } });
  return [el('p.hint', {}, tr('برای مهمون‌ها: با این رمز وارد سرور می‌شن و رمز بعد از مدتی خودش باطل می‌شه. این‌جوری لازم نیست رمز اصلی سرور رو به کسی بدی.')), el('form.line', { onsubmit: async e => { e.preventDefault(); const p = pass.value.trim(); if (p && await desk({ do: 'passNew', password: p, text: who.value.trim(), secs: +time.value, channel: Number(room.value), room: key.hidden ? '' : key.value || passOf(room.value) })) { copy(p); show(); } } }, pass, who, time, room, key, el('button.key', {}, tr('رمز بساز'))),
    ...l.map(p => row(p.password, [p.text && [p.text], [p.channel !== '0' && tr('ورود به {0}', iso(roomName(p.channel) || '؟')), tr('{0} مونده', span(Math.max(0, p.end - Date.now() / 1000))), p.by && tr('از طرف {0}', iso(p.by))].filter(Boolean).join(' · ')], el('button.text', { type: 'button', onclick: () => copy(p.password) }, tr('کپی')), drop(tr('پاک کن'), { do: 'passDrop', password: p.password })))];
}

/* ---------- what the server does by itself ---------- */
/** A length of time in one word and number, as long as it comes out even. */
const about = s => { for (const [n, t] of [[604800, '{0} هفته'], [86400, '{0} روز'], [3600, '{0} ساعت'], [60, '{0} دقیقه']]) if (s >= n && s % n === 0) return tr(t, fa(s / n)); return s < 60 ? tr('{0} ثانیه', fa(Math.round(s))) : span(s); };
function guardTab(g, show) {
  if (!g) return [el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.'))];
  const fl = (t, i, hint) => el('label.fl', {}, t, i, hint ? el('small', {}, hint) : ''), num = (v, min, max) => el('input', { type: 'number', dir: 'ltr', required: true, value: v, min, max }), many = 4294967295;
  const of = (l, v) => pickOf([...(l || []).map(x => [String(x.id), x.name]), ...(l || []).some(x => x.id === v) ? [] : [[String(v), tr('گروه {0}', fa(v))]]], String(v)), mins = s => String(+(s / 60).toFixed(2)), long = s => Math.max(71582788, +mins(s));
  const f = { level: num(g.level, 0, 255), sgroup: of(state.sgroups, g.sgroup), cgroup: of(state.cgroups, g.cgroup), maker: of(state.cgroups, g.maker), strikes: num(g.strikes, 0, many), out: num(mins(g.out), 0, long(g.out)), forget: num(mins(g.forget), 0, long(g.forget)), calm: num(g.calm, 0, many), block: num(g.block, 0, many), shut: num(g.shut, 0, many) }, was = Object.fromEntries(Object.entries(f).map(([k, i]) => [k, i.value]));
  for (const k of ['out', 'forget']) f[k].step = 'any';
  const go = el('button.go', {}, tr('ذخیره')), sync = [];
  /** Words for some numbers: a choice writes them into the fields below, and what fits none of them is shown as it is. `l`: [words, { field: number }]. */
  const words = (l, own) => { const keys = Object.keys(l[0][1]), s = el('select', { onchange: () => { const v = l[+s.value]?.[1]; if (v) for (const k of keys) f[k].value = String(v[k]); } }), at = () => l.findIndex(([, v]) => keys.every(k => Math.abs(+f[k].value - v[k]) < .005)); sync.push(() => { const i = at(); s.replaceChildren(...pickOf([...l.map(([t], n) => [String(n), t]), ...(i < 0 ? [['x', tr('دستی: {0}', own())]] : [])], i < 0 ? 'x' : String(i)).children); s.value = i < 0 ? 'x' : String(i); }); return s; };
  const NEVER = 1e6, times = (k, l) => words(l.map(m => [about(m * 60), { [k]: m }]), () => about(+f[k].value * 60)); if (+f.strikes.value > NEVER) f.strikes.value = was.strikes = String(NEVER);
  const level = words([[tr('آزاد'), { level: 0 }], [tr('معمولی'), { level: 8 }], [tr('سخت'), { level: 22 }], [tr('خیلی سخت'), { level: 26 }]], () => fa(f.level.value)), strikes = words([...[3, 5, 10].map(n => [tr('بعد از {0} شکایت', fa(n)), { strikes: n }]), [tr('هیچ‌وقت، فقط دستی'), { strikes: NEVER }]], () => tr('بعد از {0} شکایت', fa(f.strikes.value)));
  // Connecting costs points, too: with less than 250 the server shut out whoever came twice in a few seconds (measured), so no choice goes below what a new server has.
  const flood = words([[tr('سخت‌گیر'), { calm: 5, block: 100, shut: 250 }], [tr('معمولی'), { calm: 5, block: 150, shut: 250 }], [tr('راحت‌گیر'), { calm: 10, block: 300, shut: 500 }], [tr('خیلی راحت‌گیر'), { calm: 25, block: 1000, shut: 2000 }]], () => [f.calm, f.block, f.shut].map(i => fa(i.value)).join(' / '));
  const out = times('out', [5, 20, 60, 1440, 10080]), forget = times('forget', [60, 1440, 10080, 43200]);
  const all = () => sync.forEach(x => x()); all(); for (const i of Object.values(f)) i.addEventListener('change', all);
  return [el('form', { onsubmit: async e => { e.preventDefault(); const form = {}; for (const [k, i] of Object.entries(f)) if (i.value !== was[k]) form[k] = k === 'out' || k === 'forget' ? Math.min(many, Math.round(+i.value * 60)) : Math.trunc(+i.value); if (!Object.keys(form).length) return; go.disabled = true; const ok = await desk({ do: 'guard', form }); go.disabled = false; if (ok) { toast(tr('ذخیره شد')); show(); } } },
    el('h3', {}, tr('تازه‌واردها')), fl(tr('تازه‌واردها عضو کدوم گروه بشن؟'), f.sgroup), fl(tr('سازنده‌ی کانال چه نقشی بگیره؟'), f.maker), fl(tr('ورود با هویت تازه چقدر سخت باشه؟'), level, tr('هرچی سخت‌تر باشه، کسی که بن شده سخت‌تر می‌تونه با یه هویت تازه برگرده. ولی شاید بقیه هم بار اول مجبور بشن کمی صبر کنن.')),
    el('h3', {}, tr('شکایت‌ها')), fl(tr('چه موقع خودکار بن بشه؟'), strikes, tr('وقتی چند نفر از یه نفر شکایت کنن، سرور خودش اون رو بن می‌کنه.')), el('.two', {}, fl(tr('چه مدت بن بمونه؟'), out), fl(tr('شکایت بعد از چه مدت پاک بشه؟'), forget)),
    el('h3', {}, tr('اسپم')), fl(tr('سخت‌گیری با کسی که پشت سر هم پیام می‌ده یا کانال عوض می‌کنه'), flood, tr('سرور اول جلوی کارهای اون فرد رو می‌گیره، بعد یه مدت به سرور راهش نمی‌ده.')),
    el('details', { ontoggle: e => { if (!e.target.open && e.target.querySelector(':invalid')) e.target.open = true; } }, el('summary', {}, tr('عددهای دقیق')), fl(tr('سطح امنیتی لازم'), f.level, tr('با هر شماره بالاتر، ورود دو برابر سخت‌تر می‌شه. معمولاً روی ۸ می‌ذارن.')), fl(tr('بعد از چند شکایت، خودکار بن بشه؟'), f.strikes), el('.two', {}, fl(tr('چند دقیقه بن بمونه؟'), f.out), fl(tr('هر شکایت بعد از چند دقیقه پاک بشه؟'), f.forget)), el('p.hint', {}, tr('هر کاری توی سرور چند امتیاز منفی داره و امتیازها کم‌کم پاک می‌شن. اگه کسی پشت سر هم و تند کار کنه، امتیازش بالا می‌ره و سرور جلوش رو می‌گیره.')), fl(tr('هر بار چند امتیاز پاک بشه؟'), f.calm), el('.two', {}, fl(tr('از چند امتیاز به بعد، کارهاش رد بشه؟'), f.block), fl(tr('از چند امتیاز به بعد، IP بسته بشه؟'), f.shut)), fl(tr('نقش پیش‌فرض همه توی کانال‌ها'), f.cgroup)), el('.acts', {}, go))];
}

/* ---------- where a permission comes from ---------- */
/** Which of these counts, as tried on a real server: among the groups the highest, or the lowest of those marked so; then the person, the channel, the role, the person in the channel, each over the one before.
    A "skip" on what counts by then keeps channel and role from changing it. */
function counts(l) {
  const at = k => l.find(x => x.of === k), g = l.filter(x => x.of === 'sgroup'), low = g.filter(x => x.neg);
  let v = at('client') || (low.length ? low.reduce((a, b) => b.value < a.value ? b : a) : g.reduce((a, b) => !a || b.value > a.value ? b : a, null)); if (!v?.skip) v = at('cgroup') || at('channel') || v; return at('there') || v;
}
async function whence(db, name, room, back) {
  const c = state.channels.find(c => c.id === String(room)), find = el('input', { type: 'search', dir: 'auto', placeholder: tr('بگرد: بن، کانال، فایل…'), ariaLabel: tr('بگرد'), oninput: () => draw() }); if (!c) return;
  let per = null; const page = deskPage(tr('دسترسی‌های {0} از کجا میاد؟', name), back, el('p.hint', {}, tr('دسترسی‌ها توی کانال {0}. اگه چند تا عدد می‌بینی، عدد پررنگ حساب می‌شه.', iso(roomTitle(c)))), find);
  const all = await permList(true), r = all && await desk({ do: 'whence', db, channel: Number(c.id) }); if (!page.on()) return; if (!r) return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.')));
  const byId = new Map(all.map(p => [p.id, p])); per = new Map(); for (const x of r.data) { const n = byId.get(x.id)?.name; if (n && !permHidden(n)) (per.get(n) || per.set(n, []).get(n)).push(x); }
  const from = x => x.of === 'sgroup' ? tr('گروه {0}', iso(state.sgroups?.find(g => g.id === x.a)?.name || fa(x.a))) : x.of === 'cgroup' ? tr('نقش {0}', iso(state.cgroups?.find(g => g.id === x.b)?.name || fa(x.b))) : x.of === 'channel' ? tr('خود کانال') : x.of === 'client' ? tr('فقط همین یه نفر') : tr('همین یه نفر، توی این کانال');
  function draw() {
    if (!per) return; const q = find.value.trim().toLowerCase(), l = [...per].filter(([n]) => !q || [n, PERM_NAME[n] ? tr(PERM_NAME[n]) : ''].some(t => t.toLowerCase().includes(q))), heads = Object.keys(PERMS);
    page.fill(heads.flatMap(h => { const x = l.filter(([n]) => permHead(n) === h); return x.length ? [el('h3', {}, tr(h)), ...x.map(([n, s]) => { const v = counts(s), say = x => n[0] === 'b' ? x.value ? tr('بله') : tr('نه') : fa(x.value); return el('.perm.has.why', {}, el('div', {}, el('b', { dir: 'auto' }, PERM_NAME[n] ? tr(PERM_NAME[n]) : n), ...s.map(x => el('small' + (x === v && s.length > 1 ? '.on' : ''), {}, from(x) + (s.length > 1 ? ': ' + say(x) : '')))), el('output', {}, say(v))); })] : []; }), l.length ? '' : el('p.empty', {}, q ? tr('چیزی پیدا نشد') : tr('هنوز چیزی تنظیم نشده.')));
  }
  draw();
}
