'use strict';
/* Templates for a whole server. Ours come from the web (`templates/index.json` of the project), others are given from one person to another as a code; both are read in `core/src/plans.rs`. What is there already is never touched. */
let planList = null, planLang = '';
const planName = x => (planLang || lang) === 'fa' ? x.fa : x.en, fit = (t, n) => [...t].slice(0, n).join('').trim();
/** The sign many put before a name, and the name without it. */
const signOf = t => /^\s*(?:\p{RI}{2}|(?=\D)\p{Extended_Pictographic}\p{EMod}?\uFE0F?(?:\u200D\p{Extended_Pictographic}\p{EMod}?\uFE0F?)*)/u.exec(t)?.[0].trim() || '';
const signless = t => { const s = signOf(t); return s ? t.trim().slice(s.length).replace(/^[\s|｜・•·︱│┃┊╎:._\-–—]+/u, '').trim() || t : t; };
const planSum = (rooms, groups) => [rooms && tr(rooms === 1 ? 'یه کانال' : '{0} کانال', fa(rooms)), groups && tr(groups === 1 ? 'یه گروه' : '{0} گروه', fa(groups))].filter(Boolean).join(tr('، '));
/** The icon of this name in some packs that are here already. */
const exactly = (n, ids) => { for (const k of n ? ids : []) { const i = packs[k]?.icons.findIndex(x => x[0] === n) ?? -1; if (i >= 0) return { k, i }; } return null; };
/** What is drawn across the list instead of being a heading. */
const planLine = t => !/[\p{L}\p{N}\p{Emoji_Presentation}]/u.test(t);
/** Rooms with the headings and lines something stands under; a line belongs to the heading after it. */
const withHeads = (l, f, kind = x => x.r.kind) => l.filter((x, i) => { if (kind(x) === 'voice') return f(x); let n = i + 1; if (kind(x) === 'line') while (l[n] && kind(l[n]) !== 'voice') n++; for (; n < l.length && kind(l[n]) === 'voice'; n++) if (f(l[n])) return true; return false; });
const PLAN_ROOMS = 200, PLAN_GROUPS = 40; // as in `plans.rs`
/** A code from the chat or the field. */
async function planOpen(code) { try { return await call('plan_from', { code }); } catch { return null; } }
const planBad = () => tr('این کد باز نشد؛ شاید کامل کپی نشده.');

async function planPage() {
  const code = el('input', { required: true, dir: 'auto', spellcheck: false, placeholder: tr('کد قالب'), ariaLabel: tr('کد قالب') }), go = el('button.key', {}, tr('بازش کن')), say = el('p.hint', { role: 'status' });
  const form = el('form.line.plink', { onsubmit: async e => {
    e.preventDefault(); if (go.disabled) return; go.disabled = true; say.textContent = ''; const p = await planOpen(code.value); go.disabled = false; if (!page.on() || !form.isConnected) return; if (p) planShow(p); else say.textContent = planBad(); } }, code, go);
  const page = deskPage(tr('قالب سرور')), list = el('.plist', {}, planList ? '' : el('p.empty', {}, tr('یه لحظه…'))); planLang = '';
  page.fill(el('p.hint', {}, tr('کانال‌ها و گروه‌های آماده. چیزهایی که الان توی سرورت داری، دست نمی‌خورن.')), form, say, el('button.text.planOwn', { type: 'button', ic: 'copy', onclick: planShare }, tr('از همین سرور قالب بساز')), list);
  if (!planList) { try { planList = await call('plans'); } catch { } if (!page.on()) return; }
  list.replaceChildren(...(planList ? [el('.plans', {}, planList.map(p => el('button.plan', { type: 'button', 'data-ic': p.ic, onclick: () => planShow(p) }, el('b', {}, planName(p)), el('span', { dir: 'auto' }, planName(p.about)), el('small', {}, planSum(p.rooms.filter(r => r.kind === 'voice').length, p.groups.length)))))]
      : [el('p.empty', {}, tr('قالب‌ها بارگذاری نشدن؛ اینترنتت رو چک کن.')), el('button.text', { type: 'button', onclick: planPage }, tr('دوباره'))]));
  // The logos come a moment later; without them the names are enough.
  if (!planList || !(await getSets())?.length || !page.on()) return; const ids = named(packSets.find(s => s.id === prefs.iconSet && named(s).length) || packSets[0]); await Promise.all(ids.map(getPack)); if (!page.on()) return;
  sheets(page.box); for (const b of page.box.querySelectorAll('.plan')) { const f = exactly(b.dataset.ic, ids); if (f) b.prepend(cut(f.k, f.i)); }
}

/** What will be made, each with a switch. Nothing happens before the button is pressed. */
async function planShow(p) {
  const at = current, page = deskPage(planName(p), planPage), two = [...p.rooms, ...p.groups].some(x => x.fa !== x.en); if (!planLang) planLang = lang;
  const below = p => state.channels.filter(c => (c.parent ?? '0') === p), haveG = new Set((state.sgroups || []).map(g => g.name.toLowerCase()));
  const rooms = p.rooms.map(r => ({ r, on: true })), groups = p.groups.map(r => ({ r, on: true })), all = [...rooms, ...groups], signs = all.some(x => signOf(x.r.en)); const over = []; for (const x of rooms) { const n = x.r.kind === 'voice' ? x.r.sub || 0 : 0; over.length = n; x.up = over[n - 1] || null; if (x.r.kind === 'voice') over[n] = x; } let look = null, busy = false, turn = 0;
  const looks = () => [...(packSets || []).filter(s => named(s).length), { id: 'none', fa: 'بی‌آیکن', en: 'None' }];
  /** { cut } an element to show, { data } the picture for the server. */
  function iconFor(x) {
    const set = packSets?.find(s => s.id === look); if (!set) return null; const ids = named(set); const f = exactly(x.r.ic, ids) || guess(signless(x.r.en), ids, 1)[0]; return f ? { key: f.k + f.i, show: () => cut(f.k, f.i), data: () => cutOut(f.k, f.i) } : null;
  }
  // As it will stand on the server, which takes 40 letters for a channel and 30 for a group.
  const nameOf = x => { const n = planName(x.r); return fit(look !== 'none' && iconFor(x) ? signless(n) : n, groups.includes(x) ? 30 : 40); };
  /** Two groups cannot have one name, and some differ in their sign alone. */
  const again = x => groups.findIndex(y => nameOf(y).toLowerCase() === nameOf(x).toLowerCase()) < groups.indexOf(x);
  /** The channel that is there already: of this name, and below the same one. */
  const idOf = x => { const p = x.up ? idOf(x.up) : '0', n = nameOf(x).toLowerCase(); return p && below(p).find(c => c.name.toLowerCase() === n)?.id || null; };
  const there = x => groups.includes(x) ? haveG.has(nameOf(x).toLowerCase()) : !!idOf(x), seen = x => !(groups.includes(x) && (again(x) || !nameOf(x))), fits = x => !x.up || !!idOf(x.up) || x.up.on && fits(x.up), will = x => x.on && seen(x) && !there(x) && fits(x);
  const plan = f => withHeads(rooms, f), headAt = x => below('0').findIndex(c => spacer(c.name) && roomTitle(c).toLowerCase() === fit(planName(x.r), 26).toLowerCase());
  /** What is made: a heading only for channels that come right under it, and a line only before a part that is new. */
  const todoOf = () => { const l = plan(x => will(x) && !x.up), fresh = x => { let n = rooms.indexOf(x) + 1; while (rooms[n]?.r.kind === 'line') n++; if (rooms[n]?.r.kind === 'title') return headAt(rooms[n]) < 0; for (; rooms[n]?.r.kind === 'voice'; n++) if (!rooms[n].up && idOf(rooms[n])) return false; return true; }; return rooms.filter(x => x.r.kind === 'voice' ? will(x) : l.includes(x) && (x.r.kind === 'title' || fresh(x))); };
  const go = el('button.go', { type: 'button', disabled: true, onclick: run }, tr('یه لحظه…')), foot = page.box.nextElementSibling, shut = foot.querySelector('.go'); shut.className = 'text'; foot.prepend(go);
  const count = () => [plan(will).filter(x => x.r.kind === 'voice').length, groups.filter(will).length];
  const tell = () => { const [r, g] = count(); go.disabled = !(r + g); go.textContent = r + g ? tr('بساز: {0}', planSum(r, g)) : tr('چیزی انتخاب نشده'); };
  const lines = new Map(), line = x => { const n = nameOf(x), old = there(x), c = iconFor(x), b = el('input.sw', { type: 'checkbox', checked: x.on && !old && fits(x), disabled: old || !fits(x), onchange: e => { x.on = e.target.checked; for (const [y, i] of lines) if (y.up && !there(y)) { i.disabled = !fits(y); i.checked = y.on && fits(y); } tell(); } }); lines.set(x, b); return el('label.row.aim', { style: `--in:${x.r.sub || 0}` }, c ? c.show() : el('i.cut.sign', { ariaHidden: 'true' }), el('span', { dir: 'auto' }, n), el('em', {}, old ? tr('از قبل هست') : x.r.shut ? tr('بسته') : x.r.max ? tr('{0} نفر', fa(x.r.max)) : ''), b); };
  function draw() {
    const at = [...page.box.querySelectorAll('button,input')].indexOf(document.activeElement); sheets(page.box); tell();
    page.fill(planName(p.about) ? el('p.hint', { dir: 'auto' }, planName(p.about)) : '',
      two ? Object.assign(seg(planLang, [['fa', 'فارسی'], ['en', 'English']], v => { planLang = v; draw(); }), { ariaLabel: tr('زبان اسم‌ها') }) : '', setKeys(looks(), look, id => { if (!busy) choose(id, true); }),
      el('.rows', {}, plan(seen).map(x => x.r.kind === 'title' ? el('h3', { dir: 'auto' }, planName(x.r)) : x.r.kind === 'line' ? el('hr') : line(x))),
      groups.length ? el('.rows', {}, el('h3', {}, tr('گروه‌ها')), el('p.hint', {}, tr('این گروه‌ها فعلاً همون دسترسی تازه‌واردها رو دارن. بعداً خودت بیشترش کن.')), groups.filter(seen).map(line)) : '');
    if (at >= 0) page.box.querySelectorAll('button,input')[at]?.focus({ preventScroll: true });
  }
  async function choose(id, by) {
    const me = ++turn; look = id; if (by && id !== 'none') { prefs.iconSet = id; save(); } draw(); const s = packSets?.find(s => s.id === id); if (!s || named(s).every(k => packs[k])) return;
    const l = await Promise.all(named(s).map(getPack)); if (!page.on() || me !== turn || busy) return; if (l.some(x => !x)) toast(tr('آیکن‌ها بارگذاری نشدن؛ اینترنتت رو چک کن.')); draw();
  }
  await getSets(); if (!page.on() || current !== at) return; const l = looks(); // Signs in the names are signs enough.
  choose(signs ? 'none' : l.find(s => s.id === prefs.iconSet)?.id || l[0].id);

  async function run() {
    if (busy) return; busy = true; turn++; go.disabled = true; for (const e of page.box.querySelectorAll('input,button')) e.disabled = true;
    // The icons first: they may still be on their way.
    const set = packSets?.find(s => s.id === look); let bare = false; if (set && !named(set).every(k => packs[k])) { go.textContent = tr('یه لحظه…'); bare = (await Promise.all(named(set).map(getPack))).some(x => !x); if (!page.on() || current !== at) return; }
    const todo = todoOf(), todoG = groups.filter(will), made = [], madeG = [], sum = todo.length + todoG.length, had = new Map(); let n = 0, noIcon = 0, halted = false;
    const ok = () => page.on() && current === at && !lost, rest = () => new Promise(r => setTimeout(r, 350)), step = () => { go.textContent = tr('{0} از {1}…', fa(++n), fa(sum)); };
    /** What was made is known by its name as soon as the server tells everybody. */
    const born = async f => { for (let i = 0; i < 50 && ok(); i++) { const x = f(); if (x) return x; await new Promise(r => setTimeout(r, 100)); } return null; };
    async function dress(of, id, x) {
      const c = noIcon < 3 && iconFor(x); if (!c) return; if (!had.has(c.key)) had.set(c.key, await iconPut(c.data())); const icon = had.get(c.key); if (icon == null) { noIcon = 9; return; } if (!ok()) return;
      if (await desk({ do: 'icon', of, id, icon }, true)) noIcon = 0; else noIcon++; await rest();
    }
    let after = below('0').at(-1)?.id || '0', no = 0;
    for (const x of todo) {
      if (!ok()) { halted = true; break; } step(); const head = x.r.kind !== 'voice', base = head ? fit(planName(x.r), 26) : nameOf(x);
      if (x.r.kind === 'title') { // One that is there already is used: what belongs to it goes to its end.
        const l = below('0'), i = headAt(x); if (i >= 0) { let n = i; while (l[n + 1] && !spacer(l[n + 1].name)) n++; after = l[n].id; continue; }
      }
      if (head) after = below('0').at(-1)?.id || '0';
      // Below the channel it belongs to; if that one was left out, below the next one up.
      let p = '0'; for (let u = x.up; u; u = u.up) { const id = u.id || idOf(u); if (id && state.channels.some(c => c.id === id)) { p = id; break; } }
      const used = new Set(below(p).map(c => c.name.toLowerCase())); let name = base; if (head) { do name = `[${x.r.kind === 'line' ? '*' : 'c'}spacer${++no}]${base}`; while (used.has(name.toLowerCase())); } else for (let i = 2; used.has(name.toLowerCase()); i++) name = `${fit(base, 36)} ${i}`;
      const form = { name, kind: 'perm', ...(head || x.r.shut ? { max: 0 } : x.r.max ? { max: x.r.max } : {}), ...(x.r.music ? { music: true, quality: 10 } : {}) }, old = new Set(state.channels.map(c => c.id));
      if (!await desk({ do: 'make', parent: Number(p), after: Number(p === '0' ? after : below(p).at(-1)?.id || 0), form })) { halted = true; break; } const c = await born(() => state.channels.find(c => c.name === name && !old.has(c.id))); if (!c) { halted = true; break; } made.push(x.id = c.id); if (p === '0') after = c.id; await rest(); if (!head) await dress('channel', Number(c.id), x);
    }
    if (!halted) for (const x of todoG) {
      if (!ok()) { halted = true; break; } step(); const name = nameOf(x), old = new Set(state.sgroups.map(g => g.id));
      // An empty group would take away what everybody may do, so it begins with the rights of a newcomer.
      if (!await desk({ do: 'groupNew', of: 'sgroup', name, ...(state.first?.s ? { like: state.first.s } : {}) })) { halted = true; break; } const g = await born(() => state.sgroups.find(g => g.name === name && !old.has(g.id))); if (!g) { halted = true; break; } madeG.push(g.id); await rest(); await keepGroup('sgroup', g.id); await rest(); await dress('sgroup', g.id, x);
    }
    busy = false; const rooms2 = made.filter(id => { const c = state?.channels.find(c => c.id === id); return c && !spacer(c.name); }).length, what = planSum(rooms2, madeG.length); if (!page.on()) { if (what) toast(tr('ساخته شد: {0}', what)); return; }
    const undo = sure(tr('پاک کردن هرچی ساخته شد'), async b => { b.disabled = true; await planUndo(at, made, madeG); if (!page.on()) return; if (made.length + madeG.length) b.disabled = false; else planPage(); });
    const done = el('.done', { tabIndex: -1 }, el('b', {}, halted ? tr('کار نصفه موند') : tr('سرورت آماده‌ست')), el('p', {}, what ? tr('ساخته شد: {0}', what) : tr('چیزی ساخته نشد.')), bare ? el('p.hint', {}, tr('آیکن‌ها بارگذاری نشدن؛ اینترنتت رو چک کن.')) : noIcon ? el('p.hint', {}, tr('سرور همه‌ی آیکن‌ها رو قبول نکرد.')) : '', made.length + madeG.length ? undo : '');
    go.remove(); shut.className = 'go'; page.fill(done); done.focus();
  }
}
/** The layout of this server as a code: names, order and limits. The code holds everything itself, so nothing is sent anywhere. */
function planShare() {
  const page = deskPage(tr('قالب از این سرور'), planPage), rooms = [], at = new Map(), all = new Set();
  for (const c of state.channels) {
    const up = at.get(c.parent), top = (c.parent ?? '0') === '0'; if (c.kind !== 'perm' || !top && !up) continue; const s = top && spacer(c.name), t = s ? s[2].trim() : c.name;
    // Channels below a heading stand after it here.
    if (s) { at.set(c.id, { sub: -1 }); rooms.push({ kind: planLine(t) ? 'line' : 'title', name: planLine(t) ? [...t][0] || '-' : fit(t, 40), on: true }); continue; }
    const x = { kind: 'voice', name: fit(c.name, 40), max: Math.max(c.max, 0), shut: c.max === 0, music: !!c.music, sub: top ? 0 : up.sub + 1, up: up?.name ? up : null, on: true }; at.set(c.id, x); rooms.push(x);
  }
  const groups = (state.sgroups || []).filter(g => g.id !== state.first?.s && notOwn(g)).map(g => ({ name: fit(g.name, 30), on: true })), will = x => { for (let u = x; u; u = u.up) if (!u.on) return false; return true; };
  // A heading of channels that stay here stays, too.
  const sent = () => withHeads(rooms, will, x => x.kind), many = () => sent().length > PLAN_ROOMS || groups.filter(x => x.on).length > PLAN_GROUPS;
  const name = el('input', { value: fit(state.server || '', 40), maxLength: 40, required: true, dir: 'auto' }), foot = page.box.nextElementSibling, shut = foot.querySelector('.go');
  const go = el('button.go', { type: 'button', onclick: async () => {
    const n = name.value.trim(); if (!n) return name.focus(); const two = t => ({ fa: t, en: t });
    const plan = { id: 'shared', ...two(n), rooms: sent().map(x => ({ ...two(x.name), kind: x.kind, max: x.max || 0, shut: !!x.shut, music: !!x.music, sub: x.sub || 0 })), groups: groups.filter(x => x.on).map(x => two(x.name)) };
    go.disabled = true; let c; try { c = await call('plan_code', { plan }); } catch { } tell(); if (!c) return toast(tr('کد ساخته نشد')); copy(c, tr(c.length > 1000 ? 'کد کپی شد، ولی برای چت این‌جا زیادی طولانیه؛ با یه پیام‌رسان دیگه بفرستش' : 'کد قالب کپی شد؛ برای هر کسی خواستی بفرست'));
  } }, tr('کد رو کپی کن')); shut.className = 'text'; foot.prepend(go);
  const count = el('p.hint', { role: 'status' }), what = () => planSum(rooms.filter(x => x.kind === 'voice' && will(x)).length, groups.filter(x => x.on).length), tell = () => { const w = what(); count.textContent = many() ? tr('تعداد زیاده؛ توی هر کد حداکثر {0} کانال و {1} گروه جا می‌شه', fa(PLAN_ROOMS), fa(PLAN_GROUPS)) : w || tr('چیزی انتخاب نشده'); go.disabled = !w || many(); };
  const line = x => { const b = el('input.sw', { type: 'checkbox', checked: x.on, onchange: e => { x.on = e.target.checked; for (const [y, i] of all) { i.disabled = !!y.up && !will(y.up); i.checked = will(y); } tell(); } }); all.add([x, b]); return el('label.row.aim', { style: `--in:${x.sub || 0}` }, el('span', { dir: 'auto' }, x.name), el('em', {}, x.shut ? tr('بسته') : x.max ? tr('{0} نفر', fa(x.max)) : ''), b); };
  page.fill(el('p.hint', {}, tr('این کد فقط چیدمان رو داره: کانال‌ها، ظرفیتشون و اسم گروه‌ها. آدرس، رمز، افراد و دسترسی‌ها توی کد نیستن.')), el('label.row', {}, tr('اسم'), name), count,
    el('.rows', {}, rooms.map(x => x.kind === 'voice' ? line(x) : x.kind === 'line' ? el('hr') : el('h3', { dir: 'auto' }, x.name))), groups.length ? el('.rows', {}, el('h3', {}, tr('گروه‌ها')), groups.map(line)) : ''); tell();
}
/** Only what was made a moment ago, and no channel that is in use: somebody sits in it, or somebody made one below. What is gone leaves the lists, so the rest can be tried again. */
async function planUndo(at, made, madeG) {
  const here = () => current === at && state, rest = () => new Promise(r => setTimeout(r, 350)); let left = 0;
  for (const id of [...made].reverse()) {
    if (!here()) return; if (state.channels.some(c => c.id === id)) { if (state.clients.some(c => c.channel === id) || state.channels.some(c => c.parent === id)) { left++; continue; } if (!await desk({ do: 'drop', channel: Number(id) })) return; await rest(); }
    made.splice(made.indexOf(id), 1);
  }
  for (const id of [...madeG]) { if (!here()) return; if (state.sgroups.some(g => g.id === id)) { if (!await desk({ do: 'groupDrop', of: 'sgroup', id })) return; await rest(); } madeG.splice(madeG.indexOf(id), 1); }
  toast(left ? tr('{0} کانال پاک نشد، چون خالی نیست', fa(left)) : tr('هرچی ساخته شده بود پاک شد'));
}
