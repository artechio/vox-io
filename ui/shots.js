'use strict';
/* Pictures in the chat of a channel (`core/src/shots.rs`). A picture is a file in the storage of the channel and a link to it, so people with the official client can open it too. */
const SHOT = { side: 1920, png: 1.2e6, max: 4.5e6, kept: 60e6 };
/** channel/name → { url } once it is here, { wait } on its way, { why } when it did not come. */
const shots = new Map(), roomPass = new Map(); let shotNo = 0, pending = null;
/** A password typed a moment ago counts before the kept one. */
const passOf = ch => roomPass.get(ch) ?? current?.rooms?.[ch] ?? '';
const SHOTS = /\[url=ts3file:\/\/([^\]\s]*)\]([\s\S]*?)\[\/url\]/gi;
/** The picture behind a link. The server is always the one we are on, whatever the link says. */
function shotOf(link) {
  const q = new URLSearchParams(link.slice(link.indexOf('?') + 1).replace(/&amp;/g, '&')), channel = q.get('channel'), name = q.get('filename') || '', dir = (q.get('path') || '/').replace(/\/*$/, '/');
  return /^\d{1,19}$/.test(channel || '') && q.get('isDir') !== '1' && /^[^/\\]{1,200}\.(png|jpe?g|gif)$/i.test(name) && dir.startsWith('/') && !(+q.get('size') > 5 * 1048576) ? { channel, path: dir + name, key: channel + dir + name } : null;
}
const shotsIn = t => [...t.matchAll(SHOTS)].map(m => shotOf(m[1])).filter(Boolean);
/** What is left of the text without its pictures. */
const noShots = t => t.replace(SHOTS, (all, l) => shotOf(l) ? '' : all).trim();
function getShot(s) { if (!state || shots.get(s.key)?.url || shots.get(s.key)?.wait) return; shots.set(s.key, { wait: true }); net({ op: 'look', key: s.key, channel: Number(s.channel), path: s.path, password: passOf(s.channel) }); }
const shotWhy = c => c === 'port' ? tr('پورت فایل سرور جواب نمی‌ده. مدیر سرور باید بازش کنه (معمولاً {0})', fa(30033)) : /perm/i.test(c) ? tr('این سرور اجازه‌ی کار با فایل‌ها رو بهت نداده') : /quota|space/i.test(c) ? tr('فضای فایل‌های سرور پره') : c === 'moved' ? tr('کانالت عوض شد و عکس فرستاده نشد') : c === 'ChannelInvalidPassword' ? tr('رمز کانال اشتباهه') : tr('عکس نرسید');
function fillShot(b) {
  const h = shots.get(b.dataset.key) || {}; b.classList.toggle('in', !!h.url);
  if (h.url) b.replaceChildren(el('img', { src: h.url, alt: tr('عکس'), draggable: false, onload: () => { const l = $('#log'); if (b.stick) { b.stick = false; l.scrollTop = l.scrollHeight; } } })); else b.replaceChildren(el('span', {}, h.gone ? tr('این عکس پاک شده') : h.why ? /FileNotFound|InvalidPath/i.test(h.why) ? tr('این عکس دیگه روی سرور نیست') : shotWhy(h.why) : h.wait ? tr('عکس داره باز می‌شه…') : tr('دیدن عکس')));
}
function shotBox(s) {
  const b = el('button.shot', { type: 'button', title: tr('دیدن عکس بزرگ‌تر'), onclick: () => { const h = shots.get(s.key); if (h?.url) return bigShot(h.url, s.path.slice(s.path.lastIndexOf('/') + 1)); if (h?.gone) return; if (h?.why === 'ChannelInvalidPassword') return askPass(s.channel, () => { for (const [k, v] of shots) if (v.why === h.why) shots.set(k, {}); getShot(s); drawShot(s.key); }); getShot(s); drawShot(s.key); } });
  b.dataset.key = s.key; b.s = s; b.stick = true; if (!shots.has(s.key)) getShot(s); fillShot(b); return b;
}
/** Somebody brought into a locked room never typed its password, but its files want it. */
async function askPass(ch, then) { if ($('#dlg').open) return; const p = await ask(tr('رمز {0}', roomName(ch)), { type: 'password' }); if (p && state) { roomPass.set(ch, p); then(); } }
const drawShot = key => { for (const b of $('#log').querySelectorAll('.shot')) if (b.dataset.key === key) fillShot(b); };
function keepShot(key, v) {
  shots.delete(key); shots.set(key, v); let n = 0; const had = [...shots.entries()].filter(([, h]) => h.url).reverse();
  for (const [k, h] of had) { n += h.url.length; if (n > SHOT.kept && k !== key) { shots.set(k, {}); drawShot(k); } } // old ones come again with a click
  const l = $('#log'), end = l.scrollHeight - l.scrollTop - l.clientHeight < 60; for (const b of l.querySelectorAll('.shot')) if (b.dataset.key === key) b.stick = end; drawShot(key);
}
const onShot = ({ key, data, why }) => { if (!shots.get(key)?.gone) keepShot(key, data ? { url: data } : { why: why || 'io' }); };
function bigShot(url, name) {
  const d = $('#big'), img = el('img', { src: url, alt: tr('عکس') }); d.replaceChildren(img, el('.acts', {}, el('button.go', { type: 'button', onclick: async () => { if (await call('save_picture', { data: url, name }).catch(() => null)) toast(tr('ذخیره شد')); } }, tr('ذخیره')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بستن'))));
  d.onclick = e => { if (e.target === d || e.target === img) d.close(); }; d.onclose = () => d.replaceChildren(); d.showModal();
}
/** Small enough for everybody, and without what a camera writes into its files (the place, for one). */
async function shrink(file) {
  const url = await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(file); });
  if (file.type === 'image/gif' && file.size < SHOT.max) return url;
  const i = await load(url), k = Math.min(1, SHOT.side / Math.max(i.width, i.height)), c = el('canvas', { width: Math.max(1, Math.round(i.width * k)), height: Math.max(1, Math.round(i.height * k)) }), x = c.getContext('2d'); x.imageSmoothingQuality = 'high'; x.drawImage(i, 0, 0, c.width, c.height);
  if (file.type !== 'image/jpeg') { const p = c.toDataURL('image/png'); if (p.length < SHOT.png) return p; }
  x.globalCompositeOperation = 'destination-over'; x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); return c.toDataURL('image/jpeg', .86);
}
/** It waits above the text until it is sent: what is in the clipboard is not always meant for everybody. */
async function offerShot(file) {
  if (!state) return; if (tab !== 'channel') return toast(tr('عکس رو فقط توی چت کانال می‌شه فرستاد'));
  const busy = () => pending?.no && (toast(tr('عکس قبلی هنوز داره فرستاده می‌شه')), true); if (busy()) return;
  let url; try { url = await shrink(file); } catch { return toast(tr('این فایل عکس نیست')); } if (!state || busy()) return; pending = { url }; shotTray(); $('#sayIn').focus();
}
function shotTray() {
  const t = $('#tray'); t.hidden = !pending || tab !== 'channel'; if (t.hidden) return t.replaceChildren();
  t.classList.toggle('going', !!pending.no); t.replaceChildren(el('img', { src: pending.url, alt: tr('عکس') }), el('span', { role: 'status' }, pending.no ? tr('داره فرستاده می‌شه…') : tr('برای فرستادن Enter بزن')), pending.no ? '' : el('button.x', { type: 'button', ariaLabel: tr('حذف عکس'), title: tr('حذف عکس'), onclick: () => { pending = null; shotTray(); $('#sayIn').focus(); } }, '✕'));
}
function sendShot() { if (!pending || pending.no || !state || lost) return; pending.no = ++shotNo; net({ op: 'picture', no: pending.no, data: pending.url, password: passOf(mine()?.channel) }); shotTray(); }
/** First comes its name on the server, so our own picture is known when the message comes back; then whether the message arrived. */
function onShotSent({ no, ok, key, code }) {
  const p = pending; if (p?.no !== no) return; if (ok == null) return void shots.set(key, { url: p.url });
  if (ok) pending = null; else { p.no = 0; if (code === 'ChannelInvalidPassword') askPass(mine()?.channel, sendShot); toast(shotWhy(code)); } shotTray();
}
async function dropShot(s) { if (await desk({ do: 'fileDrop', channel: Number(s.channel), path: s.path, password: passOf(s.channel) })) { shots.set(s.key, { gone: true }); drawShot(s.key); toast(tr('پاک شد')); } }
const picIn = l => [...(l?.items || [])].find(i => i.kind === 'file' && /^image\//.test(i.type))?.getAsFile();
const hasFile = e => [...(e.dataTransfer?.types || [])].includes('Files');
function pickShot() { const i = el('input', { type: 'file', accept: 'image/png,image/jpeg,image/gif,image/webp', onchange: () => { if (i.files[0]) offerShot(i.files[0]); } }); i.click(); }
function wireShots() {
  $('#sayIn').addEventListener('paste', e => { const f = picIn(e.clipboardData); if (f && !e.clipboardData.getData('text/plain').trim()) { /* office programs put a picture beside the text */ e.preventDefault(); offerShot(f); } });
  // A file that is dropped anywhere else would be opened in place of the app.
  addEventListener('dragover', e => { if (!hasFile(e)) return; e.preventDefault(); if (!e.target.closest?.('#pChat')) e.dataTransfer.dropEffect = 'none'; });
  addEventListener('drop', e => { if (!hasFile(e)) return; e.preventDefault(); if (!e.target.closest?.('#pChat')) return; const f = picIn(e.dataTransfer); f ? offerShot(f) : toast(tr('این فایل عکس نیست')); });
}
