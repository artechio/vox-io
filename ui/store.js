'use strict';
/* The files of a channel (`core/src/files.rs`). Which file of the disk is meant is chosen in the window of Windows; the page never names a place there. */
const loads = new Map(); // number → the last thing that was heard of a transfer
const sizeOf = n => { let i = 0; while (n >= 1000 && i < 4) { n /= 1024; i++; } return fa(i && n < 10 ? n.toFixed(1) : Math.round(n)) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB'][i]; };
let storeAt = null; // { c, path, again } while the window is open
const passFor = async c => { if (!c.locked || roomPass.has(c.id) || passOf(c.id)) return true; const p = await ask(tr('رمز {0}', roomTitle(c)), { type: 'password' }); if (p == null || !state) return false; /* an empty one is for the server to judge: some may go in without */ roomPass.set(c.id, p); return true; };
async function store(c, path = '/') {
  if (!await passFor(c)) return; const pass = () => passOf(c.id), crumbs = path.split('/').filter(Boolean), going = el('.going', { role: 'status' });
  const send = el('button.key', { type: 'button', onclick: () => call('file_send', { channel: Number(c.id), dir: path, password: pass() }) }, tr('فرستادن فایل')), dir = el('button.text', { type: 'button', onclick: async () => { const n = (await ask(tr('اسم پوشه'), { ok: tr('بساز'), max: 80 }))?.trim(); if (n && !/[/\\]/.test(n) && state) await desk({ do: 'fileDir', channel: Number(c.id), path: path + n, password: pass() }); if (state && !$('#dlg').open) store(c, path); } }, tr('پوشه‌ی تازه'));
  const page = deskPage(tr('فایل‌های {0}', roomTitle(c)), null, crumbs.length && el('nav.crumbs', { ariaLabel: tr('پوشه‌ها') }, [tr('پوشه‌ی اصلی'), ...crumbs].map((n, i) => i === crumbs.length ? el('b', { dir: 'auto' }, n) : el('button.text', { type: 'button', dir: 'auto', onclick: () => store(c, '/' + crumbs.slice(0, i).map(x => x + '/').join('')) }, n))), el('.acts.top', {}, send, dir), going);
  const me = storeAt = { c, path, going, again: async () => {
    let why = ''; const r = await desk({ do: 'files', channel: Number(c.id), path, password: pass() }, false, x => { why = x; }); if (!page.on() || storeAt !== me) return;
    if (why === 'ChannelInvalidPassword') { roomPass.delete(c.id); if (current?.rooms) { delete current.rooms[c.id]; save(); } if (c.locked) return store(c, path); }
    if (!r) { return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.'))); }
    const l = r.data.sort((a, b) => b.dir - a.dir || a.name.localeCompare(b.name)), act = (t, f) => el('button.text', { type: 'button', onclick: f }, t);
    page.fill(l.map(f => { const open = () => f.dir ? store(c, path + f.name + '/') : call('file_save', { channel: Number(c.id), path: path + f.name, password: pass() });
      return el('.idn.slim' + (f.dir ? '.dir' : ''), {}, el('button.name', { type: 'button', onclick: open, title: f.dir ? tr('باز کن') : tr('دانلود کن') }, svg(f.dir ? I.dir : I.file), el('span', {}, el('b', { dir: 'auto' }, f.name), el('small', {}, f.dir ? tr('پوشه') : [iso(sizeOf(f.size)), when(f.at)].join(' · ')))), el('.acts', {}, f.dir ? '' : act(tr('دانلود کن'), open),
        act(tr('تغییر اسم'), async () => { const n = (await ask(tr('اسم تازه برای {0}', f.name), { value: f.name, ok: tr('ذخیره'), max: 200 }))?.trim(); if (n && n !== f.name && !/[/\\]/.test(n) && state) await desk({ do: 'fileName', channel: Number(c.id), path: path + f.name, to: path + n, password: pass() }); if (state && !$('#dlg').open) store(c, path); }),
        sure(tr('حذف'), async b => { b.disabled = true; if (await desk({ do: 'fileDrop', channel: Number(c.id), path: path + f.name, password: pass() })) me.again(); else b.disabled = false; }))); }),
      l.length ? '' : el('p.empty', {}, tr('این‌جا هنوز فایلی نیست.')));
  } };
  drawLoads(); await me.again();
}
function drawLoads() {
  const e = storeAt?.going; if (!e?.isConnected) return; const l = [...loads.values()].slice(0, 6), had = document.activeElement?.closest?.('.load')?.dataset.no;
  e.replaceChildren(...l.map(f => { const r = el('.load', {}, el('span', { dir: 'auto' }, f.path.split('/').at(-1)), el('small', {}, f.state === 'wait' ? tr('توی صف') : (f.up ? tr('داره فرستاده می‌شه') : tr('داره دانلود می‌شه')) + ' ' + pct(f.size ? Math.floor(f.done / f.size * 100) : 0)), el('button.x', { type: 'button', ariaLabel: tr('متوقف کن'), title: tr('متوقف کن'), onclick: () => net({ op: 'fileStop', no: f.no }) }, '✕'), el('progress', { max: 1, value: f.size ? f.done / f.size : 0 })); r.dataset.no = f.no; return r; }), loads.size > 6 ? el('small', {}, tr('و {0} تای دیگه', fa(loads.size - 6))) : '');
  if (had) e.querySelector(`[data-no="${had}"] .x`)?.focus();
}
const loadWhy = code => ({ disk: tr('فایل روی این کامپیوتر خونده یا نوشته نشد'), full: tr('فایل‌های زیادی توی صفن. یه کم دیگه دوباره امتحان کن'), port: tr('پورت فایل سرور بسته‌ست'), timeout: tr('سرور جواب نداد'), io: tr('انتقال فایل وسط راه قطع شد'), lost: tr('اتصال قطع شد'), FileAlreadyExists: tr('فایلی با همین اسم اون‌جا هست') })[code] || errText({ code });
function onFile(f) {
  if (f.state === 'wait' || f.state === 'run') { loads.set(f.no, f); return drawLoads(); } loads.delete(f.no); drawLoads(); const n = iso(f.path.split('/').at(-1));
  if (f.state === 'done') toast(f.up ? tr('فرستاده شد: {0}', n) : tr('دانلود شد: {0}', n)); else if (f.state !== 'stop') toast(n + ': ' + loadWhy(f.state));
  if (f.up && storeAt?.c.id === String(f.channel) && storeAt.going.isConnected && ![...loads.values()].some(x => x.up)) storeAt.again();
}
