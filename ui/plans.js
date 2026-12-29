'use strict';
/* Templates for a whole server. Ours come from the web (`templates/index.json` of the project), those of Discord by their link; both are read in `core/src/plans.rs`. What is there already is never touched. */
let planList = null, planLang = '';
const planName = x => (planLang || lang) === 'fa' ? x.fa : x.en, fit = (t, n) => [...t].slice(0, n).join('').trim();
/** The sign many put before a name on Discord, and the name without it. */
const signOf = t => /^\s*(?:\p{RI}{2}|(?=\D)\p{Extended_Pictographic}\p{EMod}?\uFE0F?(?:\u200D\p{Extended_Pictographic}\p{EMod}?\uFE0F?)*)/u.exec(t)?.[0].trim() || '';
const signless = t => { const s = signOf(t); return s ? t.trim().slice(s.length).replace(/^[\s|｜・•·︱│┃┊╎:._\-–—]+/u, '').trim() || t : t; };
function signDrawn(s) { const c = el('canvas', { width: 32, height: 32 }), x = c.getContext('2d'); x.font = '25px "Segoe UI Emoji","Noto Color Emoji",sans-serif'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#fff'; x.fillText(s, 16, 18); return c.toDataURL('image/png'); }
const planSum = (rooms, groups) => [rooms && tr(rooms === 1 ? 'یه کانال' : '{0} کانال', fa(rooms)), groups && tr(groups === 1 ? 'یه گروه' : '{0} گروه', fa(groups))].filter(Boolean).join(tr('، '));
/** The icon of this name in some packs that are here already. */
const exactly = (n, ids) => { for (const k of n ? ids : []) { const i = packs[k]?.icons.findIndex(x => x[0] === n) ?? -1; if (i >= 0) return { k, i }; } return null; };
const PLAN_NO = { link: 'این لینک قالب دیسکورد نیست.', gone: 'این قالب دیگه توی دیسکورد نیست.' };

async function planPage() {
  const link = el('input', { required: true, dir: 'auto', placeholder: tr('لینک قالب دیسکورد') + ' (discord.new/…)', ariaLabel: tr('لینک قالب دیسکورد') }), go = el('button.key', {}, tr('بیارش')), say = el('p.hint', { role: 'status' });
  const form = el('form.line.plink', { onsubmit: async e => {
    e.preventDefault(); if (go.disabled) return; go.disabled = true; say.textContent = tr('یه لحظه…'); let p, no; try { p = await call('plan_from', { link: link.value }); } catch (e) { no = String(e); } go.disabled = false; if (!page.on() || !form.isConnected) return;
    if (p) return planShow(p); say.textContent = tr(PLAN_NO[no] || 'دیسکورد جواب نداد. اگه فیلتره، با فیلترشکن امتحان کن.'); } }, link, go);
  const page = deskPage(tr('قالب سرور')); planLang = ''; if (!planList) { try { planList = await call('plans'); } catch { } if (!page.on()) return; }
  page.fill(el('p.hint', {}, tr('کانال‌ها و گروه‌های آماده. چیزی که الان داری دست نمی‌خوره.')), form, say,
    ...(planList ? [el('.plans', {}, planList.map(p => el('button.plan', { type: 'button', 'data-ic': p.ic, onclick: () => planShow(p) }, el('b', {}, planName(p)), el('span', { dir: 'auto' }, planName(p.about)), el('small', {}, planSum(p.rooms.filter(r => r.kind === 'voice').length, p.groups.length)))))]
      : [el('p.empty', {}, tr('قالب‌ها نرسیدن؛ اینترنتت رو چک کن.')), el('button.text', { type: 'button', onclick: planPage }, tr('دوباره'))]));
  // The logos come a moment later; without them the names are enough.
  if (!planList || !await getSets() || !page.on()) return; const ids = named(packSets.find(s => s.id === prefs.iconSet && named(s).length) || packSets[0]); await Promise.all(ids.map(getPack)); if (!page.on()) return;
  sheets(page.box); for (const b of page.box.querySelectorAll('.plan')) { const f = exactly(b.dataset.ic, ids); if (f) b.prepend(cut(f.k, f.i)); }
}

/** What will be made, each with a switch. Nothing happens before the button is pressed. */
async function planShow(p) {
  const at = current, page = deskPage(planName(p), planPage), two = [...p.rooms, ...p.groups].some(x => x.fa !== x.en); if (!planLang) planLang = lang;
  const have = new Set(state.channels.filter(c => (c.parent ?? '0') === '0').map(c => roomTitle(c).toLowerCase())), haveG = new Set((state.sgroups || []).map(g => g.name.toLowerCase()));
  const rooms = p.rooms.map(r => ({ r, on: true })), groups = p.groups.map(r => ({ r, on: true })), all = [...rooms, ...groups], signs = all.some(x => signOf(x.r.en)); let texts = false, look = null, busy = false, turn = 0;
  // `own`: the signs in the names of Discord; `none`: no icons at all.
  const looks = () => [...(signs ? [{ id: 'own', fa: 'خود قالب', en: 'As there' }] : []), ...(packSets || []).filter(s => named(s).length), { id: 'none', fa: 'بی‌آیکن', en: 'None' }];
  /** { cut } an element to show, { data } the picture for the server. */
  function iconFor(x) {
    if (look === 'none') return null; const s = signOf(x.r.en); if (look === 'own') return s ? { key: s, show: () => el('i.cut.sign', { ariaHidden: 'true' }, s), data: () => signDrawn(s) } : null;
    const set = packSets?.find(s => s.id === look); if (!set) return null; const ids = named(set); const f = exactly(x.r.ic, ids) || guess(signless(x.r.en), ids, 1)[0]; return f ? { key: f.k + f.i, show: () => cut(f.k, f.i), data: () => cutOut(f.k, f.i) } : null;
  }
  const nameOf = x => { const n = planName(x.r); return look !== 'none' && iconFor(x) ? signless(n) : n; };
  const there = x => (groups.includes(x) ? haveG : have).has(nameOf(x).toLowerCase()), seen = x => x.r.kind !== 'text' || texts, will = x => x.on && seen(x) && !there(x);
  /** Rooms in their order; a heading only if something stands under it. */
  const plan = f => rooms.filter((x, i) => { if (x.r.kind !== 'title') return f(x); for (let n = i + 1; n < rooms.length && rooms[n].r.kind !== 'title'; n++) if (f(rooms[n])) return true; return false; });
  const go = el('button.go', { type: 'button', disabled: true, onclick: run }, tr('یه لحظه…')), foot = page.box.nextElementSibling, shut = foot.querySelector('.go'); shut.className = 'text'; foot.prepend(go);
  const count = () => [plan(will).filter(x => x.r.kind !== 'title').length, groups.filter(will).length];
  const tell = () => { const [r, g] = count(); go.disabled = !(r + g); go.textContent = r + g ? tr('بساز: {0}', planSum(r, g)) : tr('چیزی انتخاب نشده'); };
  const line = x => { const n = nameOf(x), old = there(x), c = iconFor(x); return el('label.row.aim', {}, c ? c.show() : el('i.cut.sign', { ariaHidden: 'true' }), el('span', { dir: 'auto' }, n), el('em', {}, old ? tr('از قبل هست') : x.r.max ? tr('{0} نفر', fa(x.r.max)) : x.r.kind === 'text' ? tr('متنی') : ''), el('input.sw', { type: 'checkbox', checked: x.on && !old, disabled: old, onchange: e => { x.on = e.target.checked; tell(); } })); };
  function draw(focus) {
    sheets(page.box); const n = rooms.filter(x => x.r.kind === 'text').length; tell();
    page.fill(planName(p.about) ? el('p.hint', { dir: 'auto' }, planName(p.about)) : '',
      two ? Object.assign(seg(planLang, [['fa', 'فارسی'], ['en', 'English']], v => { planLang = v; draw(); }), { ariaLabel: tr('زبان اسم‌ها') }) : '', setKeys(looks(), look, id => { if (!busy) choose(id, true); }),
      n ? el('label.row', {}, tr('کانال‌های متنی هم بیان ({0})', fa(n)), el('input.sw', { type: 'checkbox', checked: texts, onchange: e => { texts = e.target.checked; draw(); } })) : '',
      n && !texts ? el('p.hint', {}, tr('این‌جا هر کانال چت خودش رو داره، برای همین معمولاً لازم نیستن.')) : '',
      el('.rows', {}, plan(seen).map(x => x.r.kind === 'title' ? el('h3', { dir: 'auto' }, planName(x.r)) : line(x))),
      groups.length ? el('.rows', {}, el('h3', {}, tr('گروه‌ها')), el('p.hint', {}, tr('دسترسی‌شون مثل تازه‌واردهاست؛ بعداً خودت بیشترش کن.')), groups.map(line)) : '');
    if (focus) page.box.querySelector('.sets [aria-pressed=true]')?.focus({ preventScroll: true });
  }
  async function choose(id, by) {
    const me = ++turn; look = id; if (by && id !== 'own' && id !== 'none') { prefs.iconSet = id; save(); } draw(by); const s = packSets?.find(s => s.id === id); if (!s || named(s).every(k => packs[k])) return;
    const l = await Promise.all(named(s).map(getPack)); if (!page.on() || me !== turn || busy) return; if (l.some(x => !x)) toast(tr('آیکن‌ها نرسیدن؛ اینترنتت رو چک کن.')); draw();
  }
  await getSets(); if (!page.on() || current !== at) return; const l = looks(); choose(signs ? 'own' : l.find(s => s.id === prefs.iconSet)?.id || l[0].id);

  async function run() {
    if (busy) return; busy = true; turn++; const todo = plan(will), todoG = groups.filter(will), made = [], madeG = [], sum = todo.length + todoG.length, had = new Map(); let n = 0, noIcon = 0, halted = false;
    for (const e of page.box.querySelectorAll('input,button')) e.disabled = true; go.disabled = true;
    const ok = () => page.on() && current === at && !lost, rest = () => new Promise(r => setTimeout(r, 350)), step = () => { go.textContent = tr('{0} از {1}…', fa(++n), fa(sum)); };
    /** What was made is known by its name as soon as the server tells everybody. */
    const born = async f => { for (let i = 0; i < 50 && ok(); i++) { const x = f(); if (x) return x; await new Promise(r => setTimeout(r, 100)); } return null; };
    async function dress(of, id, x) {
      const c = noIcon < 3 && iconFor(x); if (!c) return; if (!had.has(c.key)) had.set(c.key, await iconPut(c.data())); const icon = had.get(c.key); if (icon == null) { noIcon = 9; return; } if (!ok()) return;
      if (await desk({ do: 'icon', of, id, icon }, true)) noIcon = 0; else noIcon++; await rest();
    }
    let after = state.channels.filter(c => (c.parent ?? '0') === '0').at(-1)?.id || '0', no = 0; const used = new Set(state.channels.map(c => c.name.toLowerCase()));
    for (const x of todo) {
      if (!ok()) { halted = true; break; } step(); const title = x.r.kind === 'title', base = title ? fit(planName(x.r), 26) : fit(nameOf(x), 40); let name = base;
      if (title) { do name = `[cspacer${++no}]${base}`; while (used.has(name.toLowerCase())); } else for (let i = 2; used.has(name.toLowerCase()); i++) name = `${fit(base, 36)} ${i}`;
      used.add(name.toLowerCase()); const form = { name, kind: 'perm', ...(title ? { max: 0 } : x.r.max ? { max: x.r.max } : {}), ...(x.r.music ? { music: true, quality: 10 } : {}), ...(x.r.topic ? { topic: x.r.topic } : {}) }, old = new Set(state.channels.map(c => c.id));
      if (!await desk({ do: 'make', parent: 0, after: Number(after), form })) { halted = true; break; } const c = await born(() => state.channels.find(c => c.name === name && !old.has(c.id))); if (!c) { halted = true; break; } made.push(c.id); after = c.id; await rest(); if (!title) await dress('channel', Number(c.id), x);
    }
    if (!halted) for (const x of todoG) {
      if (!ok()) { halted = true; break; } step(); const name = fit(nameOf(x), 30), old = new Set(state.sgroups.map(g => g.id)); if (!name) continue;
      // An empty group would take away what everybody may do, so it begins with the rights of a newcomer.
      if (!await desk({ do: 'groupNew', of: 'sgroup', name, ...(state.first?.s ? { like: state.first.s } : {}) })) { halted = true; break; } const g = await born(() => state.sgroups.find(g => g.name === name && !old.has(g.id))); if (!g) { halted = true; break; } madeG.push(g.id); await rest(); await dress('sgroup', g.id, x);
    }
    busy = false; const rooms2 = made.filter(id => { const c = state?.channels.find(c => c.id === id); return c && !spacer(c.name); }).length, what = planSum(rooms2, madeG.length); if (!page.on()) { if (what) toast(tr('ساخته شد: {0}', what)); return; }
    const undo = sure(tr('همه رو بردار'), async b => { b.disabled = true; await planUndo(at, made, madeG); if (page.on()) planPage(); });
    go.remove(); shut.className = 'go'; page.fill(el('.done', {}, el('b', {}, halted ? tr('نصفه موند') : tr('سرورت آماده‌ست')), el('p', {}, what ? tr('ساخته شد: {0}', what) : tr('چیزی ساخته نشد.')), noIcon ? el('p.hint', {}, tr('سرور همه‌ی آیکن‌ها رو قبول نکرد.')) : '', made.length + madeG.length ? undo : ''));
  }
}
/** Only what was made a moment ago, and no channel somebody sits in. */
async function planUndo(at, made, madeG) {
  let left = 0; for (const id of [...made].reverse()) { if (current !== at || !state) return; if (state.clients.some(c => c.channel === id)) { left++; continue; } if (state.channels.some(c => c.id === id) && !await desk({ do: 'drop', channel: Number(id) })) return; await new Promise(r => setTimeout(r, 350)); }
  for (const id of madeG) { if (current !== at || !state) return; if (state.sgroups.some(g => g.id === id) && !await desk({ do: 'groupDrop', of: 'sgroup', id })) return; await new Promise(r => setTimeout(r, 350)); }
  toast(left ? tr('{0} کانال موند، چون یکی توشه', fa(left)) : tr('برداشته شد'));
}
