'use strict';
/* Ready-made icons for whoever runs a server: `packs/*.json` of the project, fetched when this window is opened (`core/src/packs.rs`) and kept until the app is closed. Which packs there are stands in a list that comes from there too, so nothing of it is in the app and a new pack needs no update. */
const packs = {}, packWait = {};
let packSets = null, setWait = null, packTab = '', packSet = '';
const getSets = () => packSets ? Promise.resolve(packSets) : setWait ??= (async () => { try { return packSets = await call('icon_sets'); } catch { return null; } finally { setWait = null; } })();
/** Two at a time, so a slow line brings them one after another and not all of them too late. */
let lanes = 2; const laneWait = [], lane = async f => { if (lanes) lanes--; else await new Promise(r => laneWait.push(r)); try { return await f(); } finally { const n = laneWait.shift(); if (n) n(); else lanes++; } };
/** One sheet with all its icons. What did not come is asked for again the next time. */
const getPack = k => packs[k] ? Promise.resolve(packs[k]) : packWait[k] ??= (async () => { try { const p = await lane(() => call('icon_pack', { name: k })), i = new Image(); i.src = p.sheet; await i.decode(); return packs[k] = { ...p, img: i, ink: packSets.some(s => s.ink && s.packs.some(x => x.id === k)), keys: p.icons.map(([n, w]) => [bare(n), ...w.split(' ').map(x => bare(x.replaceAll('_', ' ')))].filter(x => x.length > 1 || /\d/.test(x))) }; } catch { return null; } finally { delete packWait[k]; } })();
const packIds = s => s.packs.map(p => p.id), named = s => s.packs.filter(p => p.names).map(p => p.id), titleIn = x => lang === 'fa' ? x.fa : x.en;
/** The set that was looked at last. */
const setNow = () => packSets.find(s => s.id === prefs.iconSet) || packSets[0];
/** Only letters and digits, so that `CS:GO`, `cs go`, `CS2`, `CS 2` and the digits of both languages are found alike. */
const bare = t => t.normalize('NFKC').toLowerCase().replace(/[ي]/g, 'ی').replace(/[ك]/g, 'ک').replace(/ؤ/g, 'و').replace(/[أإ]/g, 'ا').replace(/[۰-۹]/g, d => '۰۱۲۳۴۵۶۷۸۹'.indexOf(d)).replace(/['’]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').replace(/(\p{L})(?=\p{N})/gu, '$1 ').trim();
/** Which icons of these packs go with a name, the closest first: whole words only, the more of them the better, and the name of an icon before its other words. */
function guess(name, ids, most = 6) {
  const t = ` ${bare(name)} `, l = []; for (const k of ids) packs[k]?.keys.forEach((w, i) => { const own = bare(packs[k].icons[i][0]), n = Math.max(0, ...w.filter(x => t.includes(` ${x} `)).map(x => x.length + (x === own ? .5 : 0))); if (n) l.push({ k, i, n }); });
  return l.sort((a, b) => b.n - a.n).slice(0, most);
}
function search(q, ids) { const t = bare(q), l = []; for (const k of ids) packs[k]?.keys.forEach((w, i) => { const at = Math.min(...w.map((x, n) => (x === t ? 0 : x.startsWith(t) ? 1 : x.includes(' ' + t) ? 2 : x.includes(t) ? 3 : 9) + (n ? .5 : 0))); if (at < 9) l.push({ k, i, at }); }); return l.sort((a, b) => a.at - b.at); }
/** One icon out of its sheet, as the server gets it: a shape on its tile (see `inkOf`), anything else as it is. */
function cutOut(k, i) {
  const p = packs[k], c = el('canvas', { width: 32, height: 32 }), x = c.getContext('2d'), put = (at, side) => { x.imageSmoothingQuality = 'high'; x.drawImage(p.img, i % p.cols * 32, Math.floor(i / p.cols) * 32, 32, 32, at, at, side, side); return c.toDataURL('image/png'); };
  if (!p.ink) return put(0, 32); x.fillStyle = `rgb(${TILE})`; x.beginPath(); x.roundRect(0, 0, 32, 32, 7); x.fill(); return put(2, 28);
}
const cut = (k, i) => { const p = packs[k], s = el(p.ink ? 'i.cut' : 'i.cut.own', { ariaHidden: 'true' }), as = p.ink ? 'mask' : 'background'; s.style[as + 'Image'] = `var(--pack-${k})`; s.style[as + 'Position'] = `${-(i % p.cols) * 32}px ${-Math.floor(i / p.cols) * 32}px`; return s; };
/** The sheets stand once at the box, not at each of its icons. */
const sheets = box => { for (const k in packs) box.style.setProperty(`--pack-${k}`, `url(${packs[k].sheet})`); };
const packName = (k, i) => packs[k].icons[i][0];

/** Buttons to choose a set with. */
const setKeys = (l, on, pick) => el('.seg.sets', { role: 'group' }, l.map(s => el('button', { type: 'button', 'data-k': s.id, ariaPressed: String(s.id === on), onclick: () => pick(s.id) }, titleIn(s))));
const packFail = again => [el('p.empty', {}, tr('آیکن‌ها بارگذاری نشدن؛ اینترنتت رو چک کن.')), el('button.text', { type: 'button', onclick: again }, tr('دوباره'))];

/** The part of the icon window with the packs. `own`: draws the icons the server has already; `use` gets a picture. */
function packPart(page, of, title, own, use) {
  const find = el('input', { type: 'search', placeholder: tr('دنبال یه بازی یا نشونه بگرد'), ariaLabel: tr('دنبال یه بازی یا نشونه بگرد'), dir: 'auto' }), near = el('.near', { hidden: true }), sets = el('div'), tabs = el('.kinds', { role: 'group' }), grid = el('.packs'); let turn = 0, nearOf = '';
  const cells = l => el('.icons', {}, l.map(({ k, i }) => el('button', { type: 'button', title: packName(k, i), ariaLabel: packName(k, i), onclick: () => use(cutOut(k, i)) }, cut(k, i))));
  const wait = () => grid.replaceChildren(el('p.empty', {}, tr('یه لحظه…'))), stale = me => me !== turn || !page.on();
  const go = id => { packSet = id; packTab = ''; find.value = ''; if (id !== 'own') { prefs.iconSet = id; save(); } draw(); };
  /** Drawn anew, and the key that was pressed keeps the focus. */
  function head(s, tab) {
    const a = document.activeElement, box = [sets, tabs].find(x => x.contains(a)), k = a?.dataset.k, q = bare(find.value); sets.replaceChildren(setKeys([...(packSets || []), { id: 'own', fa: 'همین سرور', en: tr('همین سرور') }], packSet === 'own' && !q ? 'own' : s?.id, go));
    tabs.hidden = !s || s.packs.length < 2; if (s) tabs.replaceChildren(...s.packs.map(p => el('button.text', { type: 'button', 'data-k': p.id, ariaPressed: String(!q && p.id === tab), onclick: () => { packTab = p.id; find.value = ''; draw(); } }, titleIn(p))));
    if (box) box.querySelector(`[data-k="${k}"]`)?.focus({ preventScroll: true });
  }
  async function draw() {
    const me = ++turn, q = bare(find.value), mine = packSet === 'own' && !q;
    // What the server has already can be seen without the packs.
    if (mine) { head(null); near.hidden = true; grid.replaceChildren(...own()); } else if (!packSets) { head(null); wait(); }
    const had = !!packSets; await getSets(); if (stale(me)) return; if (mine) { if (!had && packSets) head(null); return; } if (!packSets) return grid.replaceChildren(...packFail(draw));
    const s = setNow(), ids = packIds(s), tab = ids.includes(packTab) ? packTab : (/group/.test(of) && ids.find(k => /^(badges|signs)$/.test(k))) || ids[0]; head(s, tab); nearby(s);
    if (q) return seek(me, q, ids); if (!packs[tab]) wait(); const p = await getPack(tab); if (stale(me)) return; if (!p) return grid.replaceChildren(...packFail(draw));
    sheets(page.box); grid.replaceChildren(cells(p.icons.map((_, i) => ({ k: tab, i }))));
  }
  /** First in this set. If the word itself is not there, the other sets are asked, too, and what is found is shown as it comes. */
  async function seek(me, q, ids) {
    const all = [ids, packSets.flatMap(packIds).filter(k => !ids.includes(k))]; let from = [], whole = true; const show = () => { const l = search(q, from).slice(0, 96); if (l.length) { sheets(page.box); grid.replaceChildren(cells(l)); } return l; }; let l = [];
    for (const part of all) {
      if (!l.length && part.some(k => !packs[k])) wait(); from = [...from, ...part]; if (part.every(k => packs[k])) l = show();
      else await Promise.all(part.map(async k => { if (packs[k]) return; const p = await getPack(k); if (stale(me)) return; if (p) l = show(); else whole = false; })); if (stale(me)) return;
      if (l.some(x => x.at < 1)) return;
    }
    if (!l.length) grid.replaceChildren(...whole ? [el('p.empty', {}, tr('چیزی پیدا نشد؛ با یه اسم دیگه بگرد.'))] : packFail(draw));
  }
  /** What the name says already is offered first, once all of the set are here. */
  async function nearby(s) {
    if (of !== 'channel' && of !== 'server') return; if (nearOf === s.id) { near.hidden = !near.firstChild; return; } nearOf = s.id; near.hidden = true; near.replaceChildren(); const ids = named(s); if (!ids.length) return;
    const all = await Promise.all(ids.map(getPack)); if (!page.on() || nearOf !== s.id) return; if (all.some(p => !p)) { nearOf = ''; return; } const l = guess(title, ids); if (!l.length) return; sheets(page.box); near.replaceChildren(el('span', {}, tr('پیشنهاد از روی اسم:')), cells(l)); near.hidden = packSet === 'own';
  }
  let T; find.oninput = () => { clearTimeout(T); T = setTimeout(draw, 150); };
  draw(); return [find, near, sets, tabs, grid];
}

/** Every channel without an icon whose name says what it is for. Nothing is done before the user agreed to the list. */
async function iconAll(kept) {
  const at = current, page = deskPage(tr('آیکن برای کانال‌ها')); await getSets(); if (!page.on() || current !== at) return; const sets = (packSets || []).filter(s => named(s).length); if (!sets.length) return page.fill(...packFail(() => iconAll()));
  const s = sets.find(x => x.id === setNow().id) || sets[0], ids = named(s), kinds = sets.length > 1 ? setKeys(sets, s.id, id => { if (busy) return; prefs.iconSet = id; save(); iconAll(true); }) : ''; let busy = false; const fill = (...x) => { page.fill(...x); if (kept === true) page.box.querySelector('.sets [aria-pressed=true]')?.focus({ preventScroll: true }); }; if (ids.some(k => !packs[k])) fill(kinds, el('p.empty', {}, tr('یه لحظه…'))); await Promise.all(ids.map(getPack)); if (!page.on() || current !== at) return;
  if (ids.some(k => !packs[k])) return fill(kinds, ...packFail(() => iconAll()));
  const l = state.channels.filter(c => !c.icon && !(c.depth === 0 && spacer(c.name))).map(c => ({ c, g: guess(c.name, ids, 1)[0], on: true })).filter(x => x.g); if (!l.length) return fill(kinds, el('p.empty', {}, tr('از روی اسم کانال‌های بدون آیکن چیزی پیدا نشد. روی هر کانال راست‌کلیک کن و خودت براش آیکن انتخاب کن.')));
  sheets(page.box); const go = el('button.go', { type: 'button', onclick: run }), tell = () => { const n = l.filter(x => x.on).length; go.textContent = tr('آیکن {0} کانال رو بذار', fa(n)); go.disabled = !n; }; tell();
  fill(kinds, el('p.hint', {}, tr('این آیکن‌ها از روی اسم کانال‌ها انتخاب شدن. هر کدوم رو نمی‌خوای خاموش کن.')), el('.rows', {}, l.map(x => el('label.row.aim', {}, cut(x.g.k, x.g.i), el('span', { dir: 'auto' }, roomTitle(x.c)), el('em', { dir: 'auto' }, packName(x.g.k, x.g.i)), el('input.sw', { type: 'checkbox', checked: true, onchange: e => { x.on = e.target.checked; tell(); } })))), el('.acts', {}, go));
  async function run() {
    const todo = l.filter(x => x.on), had = new Map(); let n = 0, no = 0, row = 0; busy = true; for (const s of page.box.querySelectorAll('.sw,.sets button')) s.disabled = true; go.disabled = true;
    for (const { c, g } of todo) {
      if (!page.on() || current !== at) break; if (!state.channels.some(x => x.id === c.id && !x.icon)) continue; go.textContent = tr('{0} از {1}…', fa(n + no + 1), fa(todo.length));
      const key = g.k + g.i; if (!had.has(key)) had.set(key, await iconPut(cutOut(g.k, g.i))); const icon = had.get(key); if (icon == null || !page.on() || current !== at) break;
      // One channel may be closed to us and the next one open; three in a row say enough.
      if (await desk({ do: 'icon', of: 'channel', id: Number(c.id), icon }, true)) { n++; row = 0; } else { no++; if (++row > 2) break; } await new Promise(r => setTimeout(r, 350));
    }
    if (n) toast(tr('{0} کانال آیکن گرفت', fa(n))); if (no) toast(tr('سرور اجازه نداد آیکن {0} کانال عوض بشه', fa(no))); if (page.on()) $('#dlg').close();
  }
}
