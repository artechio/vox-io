'use strict';
/* Ready-made icons for whoever runs a server: `packs/*.json` of the project, fetched when this window is opened (`core/src/packs.rs`) and kept until the app is closed. */
const PACKS = { games: 'بازی‌ها', signs: 'نشانه‌ها', apps: 'برنامه‌ها' }, packs = {}, packWait = {};
let packTab = '';
/** One sheet with all its icons. What did not come is asked for again the next time. */
const getPack = k => packs[k] ? Promise.resolve(packs[k]) : packWait[k] ??= (async () => { try { const p = await call('icon_pack', { name: k }), i = new Image(); i.src = p.sheet; await i.decode(); return packs[k] = { ...p, img: i, keys: p.icons.map(([n, w]) => [bare(n), ...w.split(' ').map(x => bare(x.replaceAll('_', ' ')))].filter(x => x.length > 1 || /\d/.test(x))) }; } catch { return null; } finally { delete packWait[k]; } })();
/** Only letters and digits, so that `CS:GO`, `cs go`, `CS2`, `CS 2` and the digits of both languages are found alike. */
const bare = t => t.normalize('NFKC').toLowerCase().replace(/[ي]/g, 'ی').replace(/[ك]/g, 'ک').replace(/ؤ/g, 'و').replace(/[أإ]/g, 'ا').replace(/[۰-۹]/g, d => '۰۱۲۳۴۵۶۷۸۹'.indexOf(d)).replace(/['’\u200c]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').replace(/(\p{L})(?=\p{N})/gu, '$1 ').trim();
/** Which icons go with a name, the closest first: whole words only, and the more of them the better. */
function guess(name, most = 6) {
  const t = ` ${bare(name)} `, l = []; for (const k of ['games', 'apps', 'signs']) packs[k]?.keys.forEach((w, i) => { const n = Math.max(0, ...w.filter(x => t.includes(` ${x} `)).map(x => x.length)); if (n) l.push({ k, i, n }); });
  return l.sort((a, b) => b.n - a.n).slice(0, most);
}
function search(q) { const t = bare(q), l = []; for (const k of Object.keys(PACKS)) packs[k]?.keys.forEach((w, i) => { const at = Math.min(...w.map(x => x.startsWith(t) ? 0 : x.includes(' ' + t) ? 1 : x.includes(t) ? 2 : 9)); if (at < 9) l.push({ k, i, at }); }); return l.sort((a, b) => a.at - b.at).slice(0, 96); }
/** One icon out of its sheet, as the server gets it: on its tile (see `inkOf`). */
function cutOut(k, i) {
  const p = packs[k], c = el('canvas', { width: 32, height: 32 }), x = c.getContext('2d'); x.fillStyle = `rgb(${TILE})`; x.beginPath(); x.roundRect(0, 0, 32, 32, 7); x.fill();
  x.imageSmoothingQuality = 'high'; x.drawImage(p.img, i % p.cols * 32, Math.floor(i / p.cols) * 32, 32, 32, 2, 2, 28, 28); return c.toDataURL('image/png');
}
const cut = (k, i) => { const p = packs[k], s = el('i.cut', { ariaHidden: 'true' }); s.style.maskImage = `var(--pack-${k})`; s.style.maskPosition = `${-(i % p.cols) * 32}px ${-Math.floor(i / p.cols) * 32}px`; return s; };
/** The sheets stand once at the box, not at each of its icons. */
const sheets = box => { for (const k in packs) box.style.setProperty(`--pack-${k}`, `url(${packs[k].sheet})`); };
const packName = (k, i) => packs[k].icons[i][0];

/** The part of the icon window with the packs. `own`: draws the icons the server has already; `use` gets a picture. */
function packPart(page, of, title, own, use) {
  const find = el('input', { type: 'search', placeholder: tr('دنبال یه بازی یا نشونه بگرد'), ariaLabel: tr('دنبال یه بازی یا نشونه بگرد'), dir: 'auto' }), grid = el('.packs'); let turn = 0;
  const cells = l => el('.icons', {}, l.map(({ k, i }) => el('button', { type: 'button', title: packName(k, i), ariaLabel: packName(k, i), onclick: () => use(cutOut(k, i)) }, cut(k, i))));
  const tabs = el('.seg.many', { role: 'group' }, [...Object.entries(PACKS), ['own', 'همین سرور']].map(([k, t]) => el('button', { type: 'button', 'data-k': k, onclick: () => { packTab = k; find.value = ''; draw(); } }, tr(t))));
  async function draw() {
    const me = ++turn, q = bare(find.value), tab = packTab || (/group/.test(of) ? 'signs' : 'games'), need = q ? Object.keys(PACKS) : tab === 'own' ? [] : [tab]; for (const b of tabs.children) b.ariaPressed = String(!q && b.dataset.k === tab);
    if (need.some(k => !packs[k])) grid.replaceChildren(el('p.empty', {}, tr('یه لحظه…'))); const got = await Promise.all(need.map(getPack)); if (me !== turn || !page.on()) return; sheets(page.box);
    if (!got.every(Boolean) && !(q && search(q).length)) return grid.replaceChildren(el('p.empty', {}, tr('آیکن‌ها نرسیدن؛ اینترنتت رو چک کن.')), el('button.text', { type: 'button', onclick: draw }, tr('دوباره')));
    if (q) { const l = search(q); return grid.replaceChildren(l.length ? cells(l) : el('p.empty', {}, tr('چیزی پیدا نشد؛ با یه اسم دیگه بگرد.'))); }
    if (tab === 'own') return grid.replaceChildren(...own());
    grid.replaceChildren(cells(packs[tab].icons.map((_, i) => ({ k: tab, i }))));
  }
  let T; find.oninput = () => { clearTimeout(T); T = setTimeout(draw, 150); };
  // What the name says already is offered first, once all of them are here.
  const near = el('.near', { hidden: true }); if (of === 'channel' || of === 'server') Promise.all(Object.keys(PACKS).map(getPack)).then(() => { const l = guess(title); if (!page.on() || !l.length) return; sheets(page.box); near.hidden = false; near.replaceChildren(el('span', {}, tr('به اسمش می‌خوره:')), cells(l)); });
  draw(); return [find, near, tabs, grid];
}

/** Every channel without an icon whose name says what it is for. Nothing is done before the user agreed to the list. */
async function iconAll() {
  const at = current, page = deskPage(tr('آیکن برای کانال‌ها')); await Promise.all(Object.keys(PACKS).map(getPack)); if (!page.on() || current !== at) return;
  if (Object.keys(PACKS).some(k => !packs[k])) return page.fill(el('p.empty', {}, tr('آیکن‌ها نرسیدن؛ اینترنتت رو چک کن.')), el('button.text', { type: 'button', onclick: iconAll }, tr('دوباره')));
  const l = state.channels.filter(c => !c.icon && !(c.depth === 0 && spacer(c.name))).map(c => ({ c, g: guess(c.name, 1)[0], on: true })).filter(x => x.g); if (!l.length) return page.fill(el('p.empty', {}, tr('کانال بی‌آیکنی نیست که از اسمش معلوم باشه مال چیه. با کلیک راست روی هر کانال خودت انتخاب کن.')));
  sheets(page.box); const go = el('button.go', { type: 'button', onclick: run }), tell = () => { const n = l.filter(x => x.on).length; go.textContent = tr('بذار روی {0} کانال', fa(n)); go.disabled = !n; }; tell();
  page.fill(el('p.hint', {}, tr('از روی اسم کانال‌ها. هرکدوم رو نمی‌خوای خاموش کن.')), el('.rows', {}, l.map(x => el('label.row.aim', {}, cut(x.g.k, x.g.i), el('span', { dir: 'auto' }, roomTitle(x.c)), el('em', { dir: 'auto' }, packName(x.g.k, x.g.i)), el('input.sw', { type: 'checkbox', checked: true, onchange: e => { x.on = e.target.checked; tell(); } })))), el('.acts', {}, go));
  async function run() {
    const todo = l.filter(x => x.on), had = new Map(); let n = 0, no = 0, row = 0; for (const s of page.box.querySelectorAll('.sw')) s.disabled = true; go.disabled = true;
    for (const { c, g } of todo) {
      if (!page.on() || current !== at) break; if (!state.channels.some(x => x.id === c.id && !x.icon)) continue; go.textContent = tr('{0} از {1}…', fa(n + no + 1), fa(todo.length));
      const key = g.k + g.i; if (!had.has(key)) had.set(key, await iconPut(cutOut(g.k, g.i))); const icon = had.get(key); if (icon == null || !page.on() || current !== at) break;
      // One channel may be closed to us and the next one open; three in a row say enough.
      if (await desk({ do: 'icon', of: 'channel', id: Number(c.id), icon }, true)) { n++; row = 0; } else { no++; if (++row > 2) break; } await new Promise(r => setTimeout(r, 350));
    }
    if (n) toast(tr('{0} کانال آیکن گرفت', fa(n))); if (no) toast(tr('سرور نذاشت آیکن {0} کانال عوض شه', fa(no))); if (page.on()) $('#dlg').close();
  }
}
