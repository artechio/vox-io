'use strict';
/* What an admin does with rooms and the server (`core/src/desk.rs`). Everything is shown to everybody; the server refuses what is not allowed. */
let deskNo = 0; const asked2 = new Map();
let floodAt = 0; const flooding = () => Date.now() - floodAt < 8000;
/** One question to the server. Resolves to { data }, or to null after telling the user why not. `quiet`: the user did not ask, so nothing is told; `why` gets the reason. */
function desk(ask, quiet = false, why) { const no = ++deskNo; return new Promise(r => { asked2.set(no, { r, quiet, why, t: setTimeout(() => onAdmin({ no, code: 'late' }), 15000) }); net({ op: 'admin', no, ask }); }); }
function onAdmin({ no, ok, code, data, lack, guess }) { const w = asked2.get(no); if (!w) return; asked2.delete(no); clearTimeout(w.t); if (code === 'ClientIsFlooding') floodAt = Date.now(); if (!ok) w.why?.(code); if (!ok && !w.quiet) if (/perm/i.test(code) && lack) barred(lack); else toast(code === 'late' ? tr('سرور جواب نداد') : code === 'lost' ? tr('اتصال قطع شد') : errText({ code })); w.r(ok ? { data, guess } : null); }
/** The server keeps the name of a ban as a pattern. One that means only itself (`exact` in desk.rs) is shown as the name it is, any other as it stands. */
const banned = n => { const p = n.replace(/\\([^\p{L}\p{N}])/gu, '$1'); return p.replace(/[$()*+.?[\\\]^{|}]/g, '\\$&') === n ? p : n; };
/** The server says which permission is missing, by its number. */
async function barred(id) { const at = current, l = await permList(true); if (state && current === at) { const n = l?.find(p => p.id === (id & 0x7fff))?.name; toast(n ? tr('اجازه‌ی این کار رو نداری: {0}', PERM_NAME[n] ? tr(PERM_NAME[n]) : iso(n)) : errText({ code: 'perm' })); } }
/** Asks in the button itself, so no window has to close for it. */
const sure = (t, f) => { let T; const b = el('button.text.del', { type: 'button', onclick: () => { if (!T) { b.textContent = tr('مطمئنی؟'); T = setTimeout(() => { T = 0; b.textContent = t; }, 4000); } else { clearTimeout(T); T = 0; b.textContent = t; f(b); } } }, t); return b; };
const roomTitle = c => spacer(c.name)?.[2].trim() || c.name, inside = (c, top) => { for (let n = 0; c && n < 99; n++) { if (c.id === top) return true; c = state.channels.find(x => x.id === c.parent); } return false; };

/* ---------- rooms ---------- */
function roomMenu(c, e) {
  e.preventDefault(); e.stopPropagation(); const p = $('#pop'), b = (ic, t, f, k = '') => el('button.text' + k, { ic, onclick: () => { p.hidePopover(); f(); } }, t), here = mine()?.channel, all = state.clients.filter(x => x.channel === c?.id && x.id !== state.me);
  const at = e.clientX || e.clientY ? { getBoundingClientRect: () => ({ right: e.clientX + 130, top: e.clientY - 28 }) } : e.currentTarget;
  p.replaceChildren(...(c ? [el('h2', { dir: 'auto' }, roomTitle(c)), c.topic && el('p', { dir: 'auto' }, c.topic), ruleSaid(c) && el('p', {}, ruleSaid(c)), c.id !== here && b('come', tr('وارد شو'), () => enter(c)), ...foldRows(c, b), current && b('web', tr('لینک دعوت'), () => share(current, c)), b('info', tr('توضیح کانال'), () => aboutRoom(c)), ...(state?.admin && !(c.depth === 0 && spacer(c.name)) ? roomWhisper(c) : []), all.length && c.id !== here && b('people', tr('همه رو بیار پیش من'), async () => { const l = all.map(x => [x, here]), pass = await passes(l); if (pass) moveAll(l, pass); }),
    b('dir', tr('فایل‌ها'), () => store(c)), el('hr'), b('pen', tr('ویرایش کانال'), () => roomForm(c)), b('pic', tr('آیکن…'), () => pickIcon('channel', c.id, c.icon, roomTitle(c))), b('tag', tr('مسئول‌های کانال…'), () => roles(c)), b('music', tr('موزیک و ساندبورد…'), () => allowPage(c)), b('guard', tr('دسترسی‌ها…'), () => mayPage(c)), b('plus', tr('کانال تازه داخل این کانال'), () => roomForm(null, { parent: c.id, after: '0' })), b('plus', tr('کانال تازه بعد از این کانال'), () => roomForm(null, { parent: c.parent ?? '0', after: c.id })), b('bin', tr('حذف کانال'), () => dropRoom(c), '.del')]
    : [...foldRows(null, b), b('plus', tr('کانال تازه'), () => roomForm(null, { parent: '0', after: state.channels.filter(x => (x.parent ?? '0') === '0').at(-1)?.id || '0' })), b('layer', tr('قالب سرور…'), planPage), b('pic', tr('آیکن برای کانال‌ها…'), iconAll), b('guard', tr('مدیریت سرور'), manage)]).filter(Boolean));
  place(p, at);
}
async function dropRoom(c) {
  const n = state.clients.filter(x => inside(state.channels.find(r => r.id === x.channel), c.id)).length, sub = state.channels.some(x => x.parent === c.id);
  if (await ask(tr('کانال «{0}» پاک بشه؟', roomTitle(c)), { confirm: true, ok: tr('پاک کن'), hint: [sub && tr('کانال‌های داخل این کانال هم پاک می‌شن.'), n && tr('{0} نفر توی این کانالن و می‌رن به کانال پیش‌فرض.', fa(n))].filter(Boolean).join(' ') }) && await desk({ do: 'drop', channel: Number(c.id) })) toast(tr('پاک شد'));
}
async function aboutRoom(c) {
  const r = await desk({ do: 'about', channel: Number(c.id) }), d = $('#dlg'); if (!r || !state || d.open) return; // something else was opened meanwhile
  d.classList.add('own'); d.replaceChildren(el('h2', { dir: 'auto' }, roomTitle(c)), el('p.read2', { dir: 'auto', tabIndex: 0 }, r.data ? rich(r.data) : r.data == null ? tr('توضیح کانال بارگذاری نشد. این پنجره رو دوباره باز کن.') : tr('این کانال توضیحی نداره.')), el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن')), el('button.text', { type: 'button', onclick: () => { d.onclose = () => { d.classList.remove('own'); roomForm(c, null, r.data); }; d.close(); } }, tr('ویرایش'))));
  d.onclose = () => d.classList.remove('own'); d.showModal();
}
const pickOf = (l, v, p = {}) => el('select', p, l.map(([k, t]) => el('option', { value: k, selected: k === v }, t)));
/** `text`: the description; null when it did not come, undefined to ask for it. A room of its own or a change of one. Only what was changed is sent, since every single thing may be forbidden. */
async function roomForm(c, at, text) {
  let barred = false; if (c && text == null) { const r = await desk({ do: 'about', channel: Number(c.id) }); if (!state || $('#dlg').open) return; barred = !r; text = r?.data; }
  const d = $('#dlg'), fl = (t, i) => el('label.fl', {}, t, i), num = (v, min, max, ph = '') => el('input', { type: 'number', value: v, min, max, placeholder: ph, dir: 'ltr' });
  const name = el('input', { value: c?.name || '', required: true, maxLength: 40, dir: 'auto' }), topic = el('input', { value: c?.topic || '', dir: 'auto', maxLength: 250 }), about = el('textarea', { rows: 3, dir: 'auto', value: text || '', disabled: barred, placeholder: c && !barred && text == null ? tr('توضیح فعلی بارگذاری نشد. اگه این‌جا رو خالی بذاری، عوض نمی‌شه') : '' });
  const pass = el('input', { type: 'password', placeholder: c?.locked ? tr('بدون تغییر') : tr('بدون رمز'), autocomplete: 'new-password' }), open = el('input.sw', { type: 'checkbox', onchange: e => { pass.disabled = e.target.checked; } });
  const kind = pickOf([['temp', tr('تا وقتی خالی بشه')], ['semi', tr('تا خاموش شدن سرور')], ['perm', tr('همیشه')]], c?.kind || 'temp'), max = num(c && c.max >= 0 ? c.max : '', 0, 9999, tr('بی‌نهایت'));
  const music = pickOf([['no', tr('حرف زدن')], ['yes', tr('موزیک')]], c?.music ? 'yes' : 'no'), q0 = c?.quality ?? 10, qOut = el('output', {}, fa(q0)), quality = el('input', { type: 'range', min: 0, max: 10, value: q0, oninput: () => { qOut.textContent = fa(quality.value); } }), first = el('input.sw', { type: 'checkbox', checked: !!c?.first, disabled: !!c?.first });
  const were = { parent: at?.parent ?? c?.parent ?? '0', after: at?.after ?? c?.order ?? '0' }, parent = pickOf([['0', tr('هیچ‌کدوم')], ...state.channels.filter(x => !(c && inside(x, c.id))).map(x => [x.id, '\u2003'.repeat(x.depth) + roomTitle(x)])], were.parent, { onchange: () => sib('0') }), after = el('select');
  const sib = v => { after.replaceChildren(...pickOf([['0', tr('اول از همه')], ...state.channels.filter(x => (x.parent ?? '0') === parent.value && x.id !== c?.id).map(x => [x.id, tr('بعد از {0}', roomTitle(x))])], v).children); after.value = v; }; sib(were.after);
  const go = el('button.go', {}, c ? tr('ذخیره') : tr('بسازش')), was = [max.value, quality.value];
  const send = async e => {
    e.preventDefault(); const f = {}, put = (k, v, old) => { if (v !== old) f[k] = v; }; put('name', name.value.trim(), c?.name); put('topic', topic.value.trim(), c?.topic || ''); if (!about.disabled) put('text', about.value, text || '');
    if (open.checked) f.password = ''; else if (pass.value) f.password = pass.value; put('kind', kind.value, c?.kind); if (max.value !== was[0]) f.max = max.value === '' ? -1 : +max.value;
    if (music.value !== (c?.music ? 'yes' : 'no')) f.music = music.value === 'yes'; if (quality.value !== was[1]) f.quality = +quality.value; if (c && first.checked && !c.first) f.first = true;
    go.disabled = true; let ok = true;
    if (!c) ok = await desk({ do: 'make', parent: Number(parent.value), after: Number(after.value), form: f });
    else { if (Object.keys(f).length) ok = await desk({ do: 'edit', channel: Number(c.id), form: f }); if (ok && (parent.value !== were.parent || after.value !== were.after)) ok = await desk({ do: 'place', channel: Number(c.id), parent: Number(parent.value), after: Number(after.value) }); }
    go.disabled = false; if (!ok) return; if (c && 'password' in f) { roomPass.set(c.id, f.password); if (current?.rooms) delete current.rooms[c.id]; } if (form.isConnected) d.close(); toast(c ? tr('ذخیره شد') : tr('کانال ساخته شد'));
  };
  const form = el('form.wideform', { onsubmit: send }, el('h2', { dir: 'auto' }, c ? tr('ویرایش {0}', roomTitle(c)) : tr('کانال تازه')), el('.body2', {}, fl(tr('اسم'), name), fl(tr('موضوع'), topic), fl(tr('توضیح'), about), fl(tr('رمز'), pass), c?.locked ? el('label.row', {}, tr('حذف رمز'), open) : '', fl(tr('تا کی بمونه؟'), kind),
    el('details', {}, el('summary', {}, tr('بیشتر')), el('.two', {}, fl(tr('داخل کدوم کانال؟'), parent), fl(tr('جایگاه'), after), fl(tr('ظرفیت'), max), fl(tr('نوع صدا'), music), el('label.fl', {}, el('.row', {}, tr('کیفیت صدا'), qOut), quality)), c ? el('label.row', {}, tr('کانال پیش‌فرض موقع ورود به سرور'), first) : '')), el('.acts', {}, go, el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))));
  d.classList.add('own'); d.replaceChildren(form); d.onclose = () => d.classList.remove('own'); d.showModal(); name.focus();
}

/* ---------- the server ---------- */
let deskTab = 'server';
const when = t => new Date(t * 1000).toLocaleDateString(lang === 'fa' ? 'fa-IR' : 'en', { year: 'numeric', month: 'short', day: 'numeric' });
/** People leave the beginning out, and without it neither the picture nor the link works. */
const webby = v => { v = v.trim(); return v && !/^[a-z][a-z0-9+.-]*:/i.test(v) ? 'https://' + v : v; };
function manage() {
  const d = $('#dlg'), box = el('.desk', { tabIndex: 0 }); let turn = 0;
  const row = (t, lines, ...acts) => el('.idn', {}, el('div', {}, el('b', { dir: 'auto' }, t), ...lines.filter(Boolean).map(l => Array.isArray(l) ? el('small', { dir: 'auto' }, l[0]) : el('small', {}, l))), el('.acts', {}, ...acts)), drop = (t, ask) => sure(t, async b => { b.disabled = true; if (await desk(ask)) show(); else b.disabled = false; }), fl = (t, i) => el('label.fl', {}, t, i);
  const TAB2_ICONS = { server: 'cfg', guard: 'guard', people: 'user', groups: 'team', roles: 'tag', bans: 'ban', complaints: 'flag', keys: 'key', passes: 'clock', log: 'list' };
  const TABS2 = {
    server: ['سرور', { do: 'server' }, s => {
      const name = el('input', { value: s.name, dir: 'auto', required: true }), hello = el('textarea', { rows: 3, dir: 'auto', value: s.welcome }), slots = el('input', { type: 'number', min: 1, max: 1024, value: s.slots, dir: 'ltr' }), pass = el('input', { type: 'password', placeholder: s.locked ? tr('بدون تغییر') : tr('بدون رمز'), autocomplete: 'new-password' }), open = el('input.sw', { type: 'checkbox', onchange: () => { pass.disabled = open.checked; } }), banner = el('input', { value: s.banner || '' }), link = el('input', { value: s.link || '', dir: 'ltr', placeholder: 'https://…' }), bText = el('input', { value: s.button || '', dir: 'auto', maxLength: 50, placeholder: tr('مثلاً سایت ما') }), bLink = el('input', { value: s.button_link || '', dir: 'ltr', placeholder: 'https://…' }), bGfx = el('input', { value: s.button_gfx || '', dir: 'ltr', placeholder: 'https://…' }), host = el('textarea', { rows: 3, dir: 'auto', value: s.host || '' }), how = pickOf([['0', tr('نشون نده')], ['1', tr('یه خط توی چت سرور')], ['2', tr('یه پنجره')], ['3', tr('یه پنجره، بدون اجازه‌ی ورود')]], String(s.host_mode || 0)), every = pickOf([['0', tr('فقط یه بار')], ['60', tr('هر دقیقه')], ['300', tr('هر ۵ دقیقه')], ['3600', tr('هر ساعت')], ...[0, 60, 300, 3600].includes(s.every || 0) ? [] : [[String(s.every), tr('هر {0} ثانیه', fa(s.every))]]], String(s.every || 0));
      /** A picture from this computer goes to the server at once; it is shown to everybody only with "Save". */
      const pic = (input, W, H, none) => { const file = el('input', { type: 'file', hidden: true, accept: 'image/png,image/jpeg,image/gif,image/webp', onchange: async () => { const f = file.files[0]; file.value = ''; if (!f) return; pickB.disabled = true; let r = null; try { r = await gfxSend(f, W, H); } catch { toast(tr('این فایل عکس نیست')); } pickB.disabled = false; if (r) { input.value = r.gfx; sent.set(r.gfx, r.data); sketch(); } } }), pickB = el('button.key', { type: 'button', onclick: () => file.click() }, tr('انتخاب عکس')), gone = el('button.text.del', { type: 'button', onclick: () => { input.value = ''; sketch(); } }, tr('حذف کن')); gone.sync = () => { gone.hidden = !input.value; }; goneB.push(gone); return el('.acts', {}, pickB, file, gone, none || ''); };
      // An address of the web stands in its field; a picture that lies on the server has none to show.
      const bUrl = el('input', { dir: 'ltr', placeholder: 'https://…' }), sent = new Map(), goneB = [], look = el('.sketch', { ariaHidden: 'true' }); let sketchNo = 0;
      async function sketch() {
        const me = ++sketchNo, u = banner.value.trim(), box = el('.pic', {}, tr('بنر')), t = bText.value.trim() || bLink.value.trim().replace(/^https?:\/\/(www\.)?/i, '').split('/')[0]; if (document.activeElement !== bUrl) bUrl.value = OURS.test(u) ? '' : u; for (const g of goneB) g.sync();
        look.replaceChildren(box, el('.btn' + (bLink.value.trim() ? '' : '.off'), {}, svg(I.web), el('span', { dir: 'auto' }, t || tr('دکمه‌ی سرور'))), el('.lines', {}, ...[1, 2, 3, 4].map(() => el('i')))); if (!u) return;
        const d = sent.get(u) || await gfxData(OURS.test(u) ? u : webby(u)).catch(() => null); if (me === sketchNo && d) { sent.set(u, d); box.replaceChildren(el('img', { src: d, alt: '' })); }
      }
      for (const i of [bText, bLink]) i.addEventListener('input', sketch); bUrl.addEventListener('change', () => { banner.value = bUrl.value; sketch(); }); bUrl.addEventListener('input', () => { banner.value = bUrl.value; }); sketch();
      return [el('form', { onsubmit: async e => { e.preventDefault(); const f = { do: 'serverSet' }; if (name.value.trim() !== s.name) f.name = name.value.trim(); if (hello.value !== s.welcome) f.welcome = hello.value; if (+slots.value !== s.slots) f.slots = +slots.value; if (open.checked) f.password = ''; else if (pass.value) f.password = pass.value; for (const [k, i] of [['banner', banner], ['link', link], ['button_link', bLink], ['button_gfx', bGfx]]) if (i.value.trim() !== (s[k] || '')) f[k] = webby(i.value); if (+every.value !== (s.every || 0)) f.every = +every.value; if (bText.value.trim() !== (s.button || '')) f.button = bText.value.trim(); if (host.value !== (s.host || '')) f.host = host.value; if (+how.value !== (s.host_mode || 0)) f.host_mode = +how.value; if (Object.keys(f).length > 1 && await desk(f)) { toast(tr('ذخیره شد')); show(); } } },
        fl(tr('اسم سرور'), name), fl(tr('پیام خوش‌آمد'), hello), fl(tr('ظرفیت سرور'), slots), fl(tr('رمز سرور'), pass), s.locked ? el('label.row', {}, tr('حذف رمز'), open) : '', el('.srvLook', {}, look, el('div', {}, el('h3', {}, tr('بنر سرور')), pic(banner, 480, 270), fl(tr('یا لینک عکس'), bUrl, tr('عکسی که با لینک بذاری رو همه می‌بینن، حتی توی تیم‌اسپیک. عکسی که از کامپیوترت بذاری رو فقط Vox I/O نشون می‌ده.')), fl(tr('با کلیک چه صفحه‌ای باز بشه؟'), link), el('h3', {}, tr('دکمه‌ی سرور')), fl(tr('نوشته‌ی دکمه'), bText), fl(tr('با کلیک چه صفحه‌ای باز بشه؟'), bLink))), el('details', {}, el('summary', {}, tr('تنظیمات بیشتر بنر و دکمه')), fl(tr('بنر هر چند وقت یه بار تازه بشه؟'), every), fl(tr('لینک عکس دکمه'), bGfx)), el('details', { open: !!s.host_mode }, el('summary', {}, tr('پیام موقع ورود')), fl(tr('متن پیام'), host), fl(tr('چطور نشون داده بشه؟'), how)), el('.acts', {}, el('button.go', {}, tr('ذخیره')), el('button.text', { type: 'button', onclick: () => pickIcon('server', 0, 1, s.name, manage) }, tr('آیکن سرور')))), el('p.hint.after', {}, [s.version && tr('نسخه‌ی {0}', iso(s.version)), s.os, s.up != null && tr('{0} هست که روشنه', span(s.up))].filter(Boolean).join(' · '))]; }],
    guard: ['امنیت', { do: 'server' }, s => guardTab(s.guard, show)],
    people: ['آدم‌ها', null, () => everybody(async uid => { deskTab = 'bans'; await show(); const i = box.querySelector('.line input'); if (i && deskTab === 'bans') { i.value = uid; i.focus(); } })],
    groups: ['گروه‌ها', null, () => groupRows('sgroup', () => deskTab === 'groups' && box.isConnected && show())],
    roles: ['نقش‌ها', null, () => groupRows('cgroup', () => deskTab === 'roles' && box.isConnected && show())],
    bans: ['بن‌ها', { do: 'bans' }, l => {
      const who = el('input', { required: true, dir: 'auto', placeholder: tr('شناسه، IP یا اسم') }), text = el('input', { dir: 'auto', placeholder: tr('دلیل، اگه خواستی') }), time = pickOf(BANS.map(([t, s]) => [String(s), tr(t)]), '86400');
      const add = el('form.line', { onsubmit: async e => { e.preventDefault(); const v = who.value.trim(), k = /^[A-Za-z0-9+/]{27}=$/.test(v) ? 'uid' : /^(\d{1,3}(\.\d{1,3}){3}|[\da-f]*:[\da-f:.]+)$/i.test(v) ? 'ip' : 'name'; if (v && await desk({ do: 'ban', [k]: v, secs: +time.value, text: text.value.trim() })) show(); } }, who, text, time, el('button.key', {}, tr('بن کن')));
      return [add, ...l.reverse().map(b => { b.name = banned(b.name); const left = b.secs ? b.at + b.secs - Date.now() / 1000 : 0; return row(nameFor(b.uid, b.last || b.name || b.ip.replace(/\\/g, '') || b.uid), [[b.ip && 'IP: ' + iso(b.ip.replace(/\\/g, '')), b.name && tr('اسم: {0}', iso(b.name)), b.uid && iso(b.uid)].filter(Boolean).join(' · '), b.text && [b.text], [when(b.at), b.by && tr('از طرف {0}', iso(b.by)), b.secs ? tr('{0} مونده', span(Math.max(0, left))) : tr('برای همیشه')].filter(Boolean).join(' · ')], drop(tr('بن رو بردار'), { do: 'unban', id: b.id })); })]; }, 'کسی بن نیست.'],
    complaints: ['شکایت‌ها', { do: 'complaints' }, l => l.map(c => row(tr('درباره‌ی {0}', iso(c.name)), [c.text && [c.text], tr('نوشته‌ی {0}', iso(c.by)) + ' · ' + when(c.at)], drop(tr('پاک کن'), { do: 'settle', target: c.target, from: c.from }))), 'شکایتی نیست.'],
    keys: ['کلیدها', { do: 'keys' }, l => {
      const S = state, all = [...(S.sgroups || []).map(g => ['s' + g.id, g.name]), ...(S.cgroups || []).map(g => ['c' + g.id, tr('نقش: {0}', g.name)])], g = pickOf(all, all[0]?.[0], { ariaLabel: tr('گروه'), onchange: () => { ch.hidden = g.value[0] !== 'c'; } }), ch = pickOf(S.channels.filter(c => !(c.depth === 0 && spacer(c.name))).map(c => [c.id, c.name]), mine()?.channel, { ariaLabel: tr('کانال'), hidden: g.value[0] !== 'c' }), text = el('input', { dir: 'auto', placeholder: tr('برای چه کسی؟') });
      const nm = k => (k.channel ? (S.cgroups || []).find(x => x.id === k.group)?.name + ' · ' + roomName(k.channel) : (S.sgroups || []).find(x => x.id === k.group)?.name) || tr('گروه {0}', fa(k.group));
      return [el('p.hint', {}, tr('هرکی کلید رو وارد کنه، عضو اون گروه می‌شه. هر کلید فقط یه بار کار می‌کنه.')), el('form.line', { onsubmit: async e => { e.preventDefault(); const r = await desk({ do: 'keyNew', group: +g.value.slice(1), channel: g.value[0] === 'c' ? Number(ch.value) : 0, text: text.value.trim() }); if (!r) return; if (r.data?.[0]) copy(r.data[0]); show(); } }, g, ch, text, el('button.key', {}, tr('کلید بساز'))),
        ...l.map(k => row(nm(k), [k.text && [k.text], iso(k.key), when(k.at)], el('button.text', { type: 'button', onclick: () => copy(k.key) }, tr('کپی')), drop(tr('پاک کن'), { do: 'keyDrop', key: k.key })))]; }, 'کلیدی نیست.'],
    passes: ['رمز موقت', { do: 'passes' }, l => passTab(l, row, drop, show), 'رمز موقتی نیست.'],
    log: ['گزارش', null, serverLog],
  };
  const nav = el('.seg.many', { role: 'group' }, Object.entries(TABS2).map(([k, [t]]) => el('button', { ic: TAB2_ICONS[k], type: 'button', 'data-k': k, onclick: () => { deskTab = k; show(); } }, tr(t))));
  async function show() {
    const [, q, view, none] = TABS2[deskTab], me = ++turn, tabNow = deskTab; for (const b of nav.children) b.ariaPressed = String(b.dataset.k === tabNow); if (box.dataset.k !== tabNow) box.replaceChildren(el('p.empty', {}, tr('یه لحظه…'))); box.dataset.k = tabNow;
    const r = q ? await desk(q) : { data: [] }; if (me !== turn || !box.isConnected || !state) return; const y = box.scrollTop; box.replaceChildren(...(r ? [...view(r.data), none && !r.data.length ? el('p.empty', {}, tr(none)) : ''] : [el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.'))])); box.scrollTop = y;
  }
  d.classList.add('own'); d.replaceChildren(el('h2', {}, tr('مدیریت سرور')), nav, box, el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن')))); d.onclose = () => d.classList.remove('own'); if (!d.open) d.showModal(); show();
}
const BEG_MAX = 50; // more is refused by the server
/** Where talking needs a permission: asking for it, or taking that back. */
async function beg() {
  if (mine()?.begs != null) return net({ op: 'beg', on: false, text: '' }); const ch = mine()?.channel;
  const text = await ask(tr('اجازه‌ی حرف زدن'), { ok: tr('اجازه بخواه'), placeholder: tr('دلیل، اگه خواستی'), max: BEG_MAX, here: true }); if (text != null && state && mine()?.channel === ch) net({ op: 'beg', on: true, text: text.trim() });
}
