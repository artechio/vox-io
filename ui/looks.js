'use strict';
/* What a server looks like: icons of channels and groups (`core/src/icons.rs`), its banner, and moving channels with the mouse. */
const icons = new Map(); // number → data URL, or null when it cannot be had
let iconT = 0; const iconWait = new Map(); let iconNo = 0;
/** An icon beside a name. Without one, or before it is there, nothing. */
const ico = (id, title = '') => id && icons.get(id) ? picOf(id, '.ico', title) : '';
const picOf = (id, cls = '', title = '') => inks.has(id) ? inked(inks.get(id), cls, title) : el('img' + cls, { src: icons.get(id), alt: title, title, draggable: false });
/** An icon of our packs has one colour: the shape, white on a tile of just this black. Here it loses the tile and takes the colour of the text around it, so it belongs to every theme; other clients see the tile. */
const TILE = [14, 20, 18], inks = new Map(); // number → the shape alone
const inked = (url, cls = '', title = '') => { const s = el('i.ink' + cls, title ? { title, role: 'img', ariaLabel: title } : { ariaHidden: 'true' }); s.style.maskImage = `url(${url})`; return s; };
/** The shape of such an icon, or nothing for any other picture. */
function inkOf(i) {
  if (i.width !== 32 || i.height !== 32) return ''; const c = el('canvas', { width: 32, height: 32 }), x = c.getContext('2d'); x.drawImage(i, 0, 0); const m = x.getImageData(0, 0, 32, 32), p = m.data;
  for (const [a, b] of [[16, 1], [16, 30], [1, 16], [30, 16]]) { const k = (b * 32 + a) * 4; if (p[k + 3] < 255 || TILE.some((v, n) => Math.abs(p[k + n] - v) > 1)) return ''; }
  for (let k = 0; k < p.length; k += 4) { const t = (p[k] - TILE[0]) / (255 - TILE[0]); if (p[k + 3] > 200 && TILE.some((v, n) => Math.abs(p[k + n] - v - t * (255 - v)) > 6)) return ''; p[k + 3] = p[k + 3] > 200 ? Math.max(0, t) * 255 : 0; p[k] = p[k + 1] = p[k + 2] = 255; }
  x.putImageData(m, 0, 0); const o = el('canvas', { width: 26, height: 26 }); o.getContext('2d').drawImage(c, -3, -3); return o.toDataURL('image/png');
}
/** Asks for those that were not asked for yet. */
function askIcons() { const l = [...state.channels, ...(state.sgroups || []), ...(state.cgroups || [])].map(x => x.icon).filter(i => i && !icons.has(i)), ids = [...new Set(l)]; if (!ids.length) return; for (const i of ids) icons.set(i, undefined); net({ op: 'icons', ids }); }
async function onIcons({ id, data }) {
  icons.set(id, data); const w = onServer.get(id); onServer.delete(id); for (const r of w || []) r(data); if (data) try { const i = new Image(); i.src = data; await i.decode(); const k = inkOf(i); if (k) inks.set(id, k); } catch { /* drawn as it is, if at all */ }
  for (const i of document.querySelectorAll(`[data-ico="${id}"]`)) { if (data) i.replaceChildren(picOf(id)); else i.remove(); }
  clearTimeout(iconT); iconT = setTimeout(() => { if (state) drawRooms(); }, 120); // several come at once
}
function onIconPut({ no, ok, id, code }) { const w = iconWait.get(no); if (!w) return; iconWait.delete(no); clearTimeout(w.t); if (!ok && w.quiet && !/^(kind|port|late|timeout|lost)$/.test(code)) return w.r(false); if (!ok) toast(code === 'kind' ? tr('این فایل عکس نیست') : code === 'port' ? tr('پورت فایل سرور بسته‌ست') : code === 'late' || code === 'timeout' ? tr('سرور جواب نداد') : code === 'lost' ? tr('اتصال قطع شد') : errText({ code })); w.r(ok ? id : null); }
/** `quiet`: false when the server does not want this one, so that a smaller one can be tried. */
const iconPut = (data, quiet) => new Promise(r => { const no = ++iconNo; iconWait.set(no, { r, quiet, t: setTimeout(() => onIconPut({ no, code: 'late' }), 40000) }); net({ op: 'iconPut', no, data }); });
/** The icons of groups somebody wears. */
const badges = c => [(state.cgroups || []).find(g => g.id === c.cg), ...(state.sgroups || []).filter(g => c.gids?.includes(g.id))].filter(g => g && icons.get(g.icon)).slice(0, 3).map(g => ico(g.icon, g.name));

/** Small enough for every server (8 KB is the usual limit) and sharp on a fine screen. */
async function iconOf(file) {
  const url = await new Promise((r, no) => { const f = new FileReader(); f.onload = () => r(f.result); f.onerror = no; f.readAsDataURL(file); }), i = new Image(); i.src = url; await i.decode();
  const c = el('canvas', { width: 32, height: 32 }), k = Math.min(32 / i.width, 32 / i.height), w = Math.max(1, i.width * k), h = Math.max(1, i.height * k), x = c.getContext('2d'); x.imageSmoothingQuality = 'high'; x.drawImage(i, (32 - w) / 2, (32 - h) / 2, w, h); return c.toDataURL('image/png');
}
/** `of`: channel, sgroup, cgroup or server. */
async function pickIcon(of, id, had, title, back) {
  const done = async icon => { if (icon == null || !state) return; if (await desk({ do: 'icon', of, id: Number(id), icon })) { toast(icon ? tr('آیکن عوض شد') : tr('آیکن برداشته شد')); if (page.on()) { if (back) back(); else $('#dlg').close(); } } };
  const file = el('input', { type: 'file', hidden: true, accept: 'image/png,image/jpeg,image/gif,image/webp', onchange: async () => { const f = file.files[0]; file.value = ''; if (!f) return; let data; try { data = await iconOf(f); } catch { return toast(tr('این فایل عکس نیست')); } up.disabled = true; await done(await iconPut(data)); up.disabled = false; } }), up = el('button.key', { type: 'button', onclick: () => file.click() }, tr('یه عکس از کامپیوتر'));
  const page = deskPage(tr('آیکن {0}', title), back, el('.acts.top', {}, up, file, of === 'channel' ? el('button.text', { type: 'button', onclick: iconAll }, tr('همه‌ی کانال‌ها…')) : '', had ? el('button.text.del', { type: 'button', onclick: () => done(0) }, tr('حذف کن')) : ''));
  let busy = false; const use = async data => { if (busy) return; busy = true; page.box.classList.add('busy'); try { await done(await iconPut(data)); } finally { busy = false; page.box.classList.remove('busy'); } };
  const own = el('.packs', {}, el('p.empty', {}, tr('یه لحظه…'))); page.fill(...packPart(page, of, title, () => { for (const b of own.querySelectorAll('[data-ico]')) { const n = +b.dataset.ico; if (icons.get(n) === null) b.remove(); else if (icons.get(n) && !b.firstChild) b.append(picOf(n)); } return [own]; }, use));
  const r = await desk({ do: 'files', channel: 0, path: '/icons/' }, true); if (!page.on()) return;
  const l = [...new Set((r?.data || []).map(f => +/^icon_(\d+)$/.exec(f.name)?.[1]).filter(n => n >= 1000))].slice(0, 200); if (!l.length) return own.replaceChildren(el('p.empty', {}, tr('این سرور هنوز آیکنی نداره.')));
  own.replaceChildren(el('.icons', {}, l.filter(n => icons.get(n) !== null && ![state.banner?.gfx, state.button?.gfx].includes('voxio:icon:' + n)).map(n => { const b = el('button', { type: 'button', ariaPressed: String(n === had), ariaLabel: tr('آیکن {0}', fa(n)), onclick: () => done(n) }, icons.get(n) ? picOf(n) : ''); b.dataset.ico = n; return b; }))); const more = l.filter(n => !icons.has(n)); for (const n of more) icons.set(n, undefined); if (more.length) net({ op: 'icons', ids: more });
}

/* ---------- the banner ---------- */
/** A picture the admin sent from their computer lies on the server itself, as an icon is, and the field for the address says which: only Vox I/O knows this. */
const OURS = /^voxio:icon:(\d{4,10})$/, onServer = new Map(), srvHead = document.getElementById('srvHead');
/** The picture behind an address: from the server, or from the web. */
function gfxData(key) {
  const id = +(OURS.exec(key)?.[1] || 0); if (!id) return call('banner', { url: key }); if (icons.get(id)) return Promise.resolve(icons.get(id));
  return new Promise(r => { onServer.set(id, [...(onServer.get(id) || []), r]); net({ op: 'icons', ids: [id] }); });
}
/** Sends a picture and gives its address, or null. Servers take 8 KB from everybody, admins too: this admin allows themselves more for a moment. Where that is refused, it is made small enough. */
async function gfxSend(file, W, H) {
  const url = await new Promise((r, no) => { const f = new FileReader(); f.onload = () => r(f.result); f.onerror = no; f.readAsDataURL(file); }), i = new Image(); i.src = url; await i.decode();
  // No taller than the place it gets: what is too much is cut off above and below.
  const draw = (w, q) => { const k = Math.min(w, i.width) / i.width, h = Math.min(i.height, i.width * H / W), c = el('canvas', { width: Math.max(1, Math.round(i.width * k)), height: Math.max(1, Math.round(h * k)) }), x = c.getContext('2d'); x.fillStyle = '#000'; x.fillRect(0, 0, c.width, c.height); x.imageSmoothingQuality = 'high'; x.drawImage(i, 0, (i.height - h) / 2, i.width, h, 0, 0, c.width, c.height); return c.toDataURL('image/jpeg', q); }, bytes = d => (d.length - d.indexOf(',')) * .75;
  let d = draw(W, .86), id = false; if (bytes(d) > 120000) d = draw(W, .6); const small2 = () => { for (const w of [W, W * .75, W * .55, W * .4]) for (const q of [.7, .5, .35]) { const d = draw(w, q); if (bytes(d) < 8000) return d; } return draw(120, .3); };
  if (bytes(d) > 8000) {
    const db = mine()?.db, had = db && (await permList(true)) && await desk({ do: 'perms', of: 'client', id: db }, true), n = 'i_max_icon_filesize', num2 = permAll?.find(p => p.name === n)?.id, old = had && had.data.find(v => !v.grant && (v.name === n || v.id === num2));
    const more = had && !old && await desk({ do: 'permSet', of: 'client', id: db, perm: n, value: 200000, skip: false, neg: false }, true);
    try { id = await iconPut(d, true); } finally { if (more) await desk({ do: 'permDrop', of: 'client', id: db, perm: n }, true); }
    if (id === false) { d = small2(); id = await iconPut(d); }
  } else id = await iconPut(d); return id ? { gfx: 'voxio:icon:' + id, data: d } : null;
}
/** Whoever runs the server chose the picture, and its place in the web sees the address of whoever loads it. So it can be switched off (`prefs.banner`), and then nothing is asked for. */
let bannerKey = '', bannerT = 0, bannerImg = null;
function drawBanner() {
  const b = state && prefs.banner !== false ? state.banner : null, key = b ? b.gfx : ''; if (key !== bannerKey) { bannerKey = key; bannerImg = null; clearTimeout(bannerT); if (key) getBanner(); }
  const box = $('#banner'), link = b && /^https?:\/\//i.test(b.link) ? b.link : ''; box.hidden = !bannerImg; if (box.hidden) return box.replaceChildren(); box.disabled = !link; box.title = link; box.ariaLabel = link ? tr('بنر سرور؛ {0} رو باز می‌کنه', link) : tr('بنر سرور'); box.onclick = () => link && call('open_link', { url: link });
}
async function getBanner() {
  const key = bannerKey, every = state?.banner?.every || 0; let i = null; try { i = new Image(); i.src = await gfxData(key); await i.decode(); } catch { i = null; } if (key !== bannerKey) return;
  // Drawn once: a moving picture stands still here, like everything that nobody touches.
  if (i) { const h = Math.min(i.height, i.width * 9 / 16), k = Math.min(1, 640 / i.width), c = el('canvas', { width: Math.max(1, Math.round(i.width * k)), height: Math.max(1, Math.round(h * k)), ariaHidden: 'true' }); c.getContext('2d').drawImage(i, 0, (i.height - h) / 2, i.width, h, 0, 0, c.width, c.height); bannerImg = c; $('#banner').replaceChildren(c); }
  drawBanner(); clearTimeout(bannerT); if (every > 0) bannerT = setTimeout(function again() { if (document.hidden || small) bannerT = setTimeout(again, 30000); else getBanner(); }, Math.min(86400, Math.max(60, every)) * 1000);
}

/* ---------- the button of the server ---------- */
/** A link the admin chose, under the banner, above the channels. Its picture is fetched like the banner, or not at all; without one there is a sign. */
let hostGfx = '', hostImg = null;
function drawHostBtn() {
  const h = state?.button, b = $('#hostBtn'), ok = !!h && /^https?:\/\//i.test(h.link), gfx = ok && prefs.banner !== false ? h.gfx : ''; if (gfx !== hostGfx) { hostGfx = gfx; hostImg = null; if (gfx) getHostImg(); }
  b.hidden = !ok; if (!ok) return b.replaceChildren(); const t = h.text.trim() || h.link.replace(/^https?:\/\/(www\.)?/i, '').split('/')[0];
  b.replaceChildren(hostImg || svg(I.web), el('span', { dir: 'auto' }, t)); b.title = t === h.link ? t : t + '\n' + h.link; b.ariaLabel = tr('{0}؛ {1} رو باز می‌کنه', t, h.link); b.onclick = () => call('open_link', { url: h.link });
}
async function getHostImg() {
  const key = hostGfx; let i = null; try { i = new Image(); i.src = await gfxData(key); await i.decode(); } catch { i = null; } if (key !== hostGfx || !i?.width) return;
  // Drawn once, like the banner; twice as large as it is shown.
  const k = Math.min(1, 32 / i.height, 160 / i.width), c = el('canvas', { width: Math.max(1, Math.round(i.width * k)), height: Math.max(1, Math.round(i.height * k)), ariaHidden: 'true' }); c.getContext('2d').drawImage(i, 0, 0, c.width, c.height); hostImg = c; drawHostBtn();
}

/* ---------- moving channels with the mouse ---------- */
let held = null; // the channel that is being dragged
// While something is dragged the pointer says nothing. If it does, the end was missed, and the list would wait for it forever.
addEventListener('pointermove', () => { if (held != null || dragged != null) { held = null; undrag(); } });
/** Where it would go: above that one, below it (and everything inside it), or into it. */
function spot(e, c, y) { const r = e.getBoundingClientRect(), k = (y - r.top) / r.height, sp = c.depth === 0 && spacer(c.name); return sp ? (k < .5 ? 'over' : 'under') : k < .28 ? 'over' : k > .72 ? 'under' : 'into'; }
function wayTo(moved, c, where) {
  if (inside(c, moved.id)) return null; const up = c.parent ?? '0', last = state.channels.filter(x => (x.parent ?? '0') === c.id && x.id !== moved.id).at(-1)?.id || '0';
  const to = where === 'into' ? { parent: c.id, after: last } : where === 'under' ? { parent: up, after: c.id } : { parent: up, after: c.order === moved.id ? moved.order : c.order ?? '0' };
  return to.parent === (moved.parent ?? '0') && to.after === (moved.order ?? '0') ? null : to;
}
/** The row of a channel can be dragged. */
function roomDrag(e, c) {
  e.draggable = true; e.ondragstart = v => { held = c.id; v.dataTransfer.setData('text/plain', roomTitle(c)); v.dataTransfer.effectAllowed = 'move'; }; e.ondragend = () => { held = null; undrag(); }; roomTake(e, c);
}
/** A row that takes a channel; people are taken by `dropOn`, which comes first. `only`: the one place it stands for. */
function roomTake(e, c, only) {
  const off = () => e.classList.remove('over', 'under', 'into');
  const over = e.ondragover, leave = e.ondragleave, drop = e.ondrop;
  e.ondragover = v => { if (held == null) return over?.(v); const m = state.channels.find(x => x.id === held), w = only || spot(e, c, v.clientY), to = m && wayTo(m, c, w); off(); if (to) { v.preventDefault(); e.classList.add(w); } };
  e.ondragleave = v => { off(); leave?.(v); };
  e.ondrop = v => { if (held == null) return drop?.(v); v.preventDefault(); off(); const m = state.channels.find(x => x.id === held), to = m && wayTo(m, c, only || spot(e, c, v.clientY)); held = null; undrag(); if (to) putRoom(m, to); };
}
async function putRoom(c, to, undo = true) {
  const at = current, was = { parent: c.parent ?? '0', after: c.order ?? '0' }; if (!await desk({ do: 'place', channel: Number(c.id), parent: Number(to.parent), after: Number(to.after) }) || !undo || current !== at) return; foldSeek(c.id);
  toast(tr('«{0}» جابه‌جا شد', roomTitle(c)), [tr('برگردون'), () => { const now = current === at && state?.channels.find(x => x.id === c.id); if (now) putRoom(now, was, false); }]);
}
function leftLooks() { icons.clear(); onServer.clear(); held = null; bannerKey = ''; bannerImg = null; clearTimeout(bannerT); drawBanner(); drawHostBtn(); for (const no of [...iconWait.keys()]) onIconPut({ no, code: 'lost' }); }
