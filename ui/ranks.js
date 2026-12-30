'use strict';
/* Groups, roles and permissions (`core/src/desk.rs`). A server group counts on the whole server, a role (channel group) in one channel.
   Like the rest of the admin's things it is shown to everybody; the server refuses what is not allowed. */
/** The permissions people ask for, by subject, in plain words. The others show their own name. */
const PERMS = {
  'حرف زدن': { i_client_talk_power: 'قدرت حرف زدن', i_client_needed_talk_power: 'قدرت لازم برای حرف زدن', b_client_request_talker: 'درخواست اجازه برای حرف زدن', b_client_set_flag_talker: 'دادن اجازه‌ی حرف زدن به بقیه', b_client_is_priority_speaker: 'اولویت صدا: کم شدن صدای بقیه موقع حرف زدن', b_client_force_push_to_talk: 'حرف زدن فقط با نگه داشتن کلید', i_client_whisper_power: 'قدرت پچ‌پچ کردن', i_client_needed_whisper_power: 'قدرت لازم برای پچ‌پچ با این عضو' },
  'چت': { b_client_channel_textmessage_send: 'نوشتن توی چت کانال', b_client_server_textmessage_send: 'نوشتن توی چت سرور', i_client_private_textmessage_power: 'قدرت فرستادن پیام خصوصی', b_client_offline_textmessage_send: 'فرستادن پیام آفلاین', i_client_poke_power: 'قدرت سیخونک زدن' },
  'آدم‌ها': { i_client_move_power: 'قدرت جابه‌جا کردن بقیه', i_client_needed_move_power: 'قدرت لازم برای جابه‌جا کردن این عضو', i_client_kick_from_channel_power: 'قدرت بیرون انداختن از کانال', i_client_needed_kick_from_channel_power: 'قدرت لازم برای بیرون انداختن این عضو از کانال', i_client_kick_from_server_power: 'قدرت بیرون انداختن از سرور', i_client_needed_kick_from_server_power: 'قدرت لازم برای بیرون انداختن این عضو از سرور', i_client_ban_power: 'قدرت بن کردن', i_client_needed_ban_power: 'قدرت لازم برای بن کردن این عضو', i_client_ban_max_bantime: 'بیشترین مدت بن (ثانیه)', b_client_ban_list: 'دیدن بن‌ها', b_client_ban_create: 'اضافه کردن بن دستی', b_client_ban_delete: 'برداشتن بن', i_client_complain_power: 'قدرت شکایت کردن', b_client_complain_list: 'دیدن شکایت‌ها', b_client_complain_delete: 'پاک کردن شکایت‌ها', b_client_modify_description: 'نوشتن توضیح کنار اسم بقیه', b_client_modify_own_description: 'نوشتن توضیح کنار اسم خودش', b_client_remoteaddress_view: 'دیدن IP بقیه', b_client_ignore_bans: 'مصونیت از بن شدن', b_client_ignore_antiflood: 'محدود نشدن به‌خاطر کارهای پشت سر هم', i_client_max_avatar_filesize: 'بزرگ‌ترین عکس پروفایل (بایت)', b_client_avatar_delete_other: 'پاک کردن عکس بقیه' },
  'کانال‌ها': { i_channel_join_power: 'قدرت ورود به کانال', i_channel_needed_join_power: 'قدرت لازم برای ورود به کانال', b_channel_join_ignore_password: 'ورود به کانال بدون رمز', b_channel_join_ignore_maxclients: 'ورود به کانال پر', i_channel_subscribe_power: 'قدرت دیدن افراد داخل کانال', i_channel_needed_subscribe_power: 'قدرت لازم برای دیدن افراد داخل کانال', b_channel_create_temporary: 'ساختن کانال موقت', b_channel_create_semi_permanent: 'ساختن کانالی که تا خاموش شدن سرور بمونه', b_channel_create_permanent: 'ساختن کانال همیشگی', b_channel_create_child: 'ساختن کانال داخل یه کانال دیگه', b_channel_create_with_password: 'ساختن کانال رمزدار', i_channel_modify_power: 'قدرت تغییر کانال', i_channel_needed_modify_power: 'قدرت لازم برای تغییر تنظیمات', b_channel_modify_name: 'تغییر اسم کانال', b_channel_modify_topic: 'تغییر موضوع کانال', b_channel_modify_description: 'تغییر توضیح کانال', b_channel_modify_password: 'تغییر رمز کانال', b_channel_modify_parent: 'بردن کانال داخل یه کانال دیگه', b_channel_modify_sortorder: 'جابه‌جا کردن کانال', b_channel_modify_maxclients: 'تغییر ظرفیت کانال', b_channel_modify_needed_talk_power: 'تعیین قدرت لازم برای حرف زدن', i_channel_delete_power: 'قدرت پاک کردن کانال', i_channel_needed_delete_power: 'قدرت لازم برای پاک کردن کانال', b_channel_delete_permanent: 'پاک کردن کانال همیشگی', b_channel_delete_temporary: 'پاک کردن کانال موقت' },
  'گروه‌ها و دسترسی‌ها': { i_group_member_add_power: 'قدرت اضافه کردن عضو به گروه', i_group_needed_member_add_power: 'قدرت لازم برای اضافه کردن عضو به گروه', i_group_member_remove_power: 'قدرت بیرون آوردن عضو از گروه', i_group_needed_member_remove_power: 'قدرت لازم برای بیرون آوردن عضو از گروه', i_group_modify_power: 'قدرت تغییر گروه‌ها', i_group_needed_modify_power: 'قدرت لازم برای تغییر تنظیمات', i_permission_modify_power: 'قدرت تغییر دسترسی‌ها', i_channel_permission_modify_power: 'قدرت تغییر دسترسی‌های کانال', i_channel_needed_permission_modify_power: 'قدرت لازم برای تغییر دسترسی‌های کانال', b_virtualserver_servergroup_create: 'ساختن گروه', b_virtualserver_servergroup_delete: 'پاک کردن گروه', b_virtualserver_channelgroup_create: 'ساختن نقش', b_virtualserver_channelgroup_delete: 'پاک کردن نقش', b_virtualserver_token_list: 'دیدن کلیدها', b_virtualserver_token_add: 'ساختن کلید', i_group_sort_id: 'جایگاه توی فهرست (عدد کوچیک‌تر بالاتره)' },
  'فایل و آیکن': { i_ft_file_browse_power: 'قدرت دیدن فایل‌ها', i_ft_needed_file_browse_power: 'قدرت لازم برای دیدن فایل‌ها', i_ft_file_download_power: 'قدرت دانلود فایل', i_ft_needed_file_download_power: 'قدرت لازم برای دانلود فایل', i_ft_file_upload_power: 'قدرت فرستادن فایل', i_ft_needed_file_upload_power: 'قدرت لازم برای فرستادن فایل', i_ft_file_delete_power: 'قدرت پاک کردن فایل', i_ft_needed_file_delete_power: 'قدرت لازم برای پاک کردن فایل', i_ft_file_rename_power: 'قدرت تغییر اسم فایل', i_ft_needed_file_rename_power: 'قدرت لازم برای تغییر اسم فایل', i_ft_directory_create_power: 'قدرت ساختن پوشه', i_ft_needed_directory_create_power: 'قدرت لازم برای ساختن پوشه', b_icon_manage: 'اضافه کردن آیکن به سرور', i_max_icon_filesize: 'بزرگ‌ترین آیکن (بایت)' },
  'سرور': { b_virtualserver_modify_name: 'تغییر اسم سرور', b_virtualserver_modify_welcomemessage: 'تغییر پیام خوش‌آمد', b_virtualserver_modify_password: 'تغییر رمز سرور', b_virtualserver_modify_maxclients: 'تغییر ظرفیت سرور', b_virtualserver_modify_hostbanner: 'تغییر بنر سرور', b_virtualserver_modify_icon_id: 'تغییر آیکن سرور', b_virtualserver_join_ignore_password: 'وصل شدن به سرور بدون رمز', b_client_use_reserved_slot: 'ورود به سرور پر' },
};
const PERM_NAME = Object.assign({}, ...Object.values(PERMS));
/** What a channel is usually asked for: what somebody needs there. The others work, too; a search and "all" show them. */
const forRoom = n => /^i_(channel|client|ft)_needed_/.test(n) && !/^i_client_needed_(?!talk)/.test(n);
const permHead = n => Object.keys(PERMS).find(k => n in PERMS[k]) || (/_ft_|^i_max_icon|icon/.test(n) ? 'فایل و آیکن' : /group|permission|token/.test(n) ? 'گروه‌ها و دسترسی‌ها' : /serverinstance|serverquery|virtualserver/.test(n) ? 'سرور' : /textmessage|poke/.test(n) ? 'چت' : /talk|whisper|speaker/.test(n) ? 'حرف زدن' : /_channel_/.test(n) ? 'کانال‌ها' : 'آدم‌ها');
/** What stands here is set at another place in the app, or would only confuse. */
const permHidden = n => /^i_icon_id$|^b_group_is_permanent$|^i_group_auto_update|codec_(speex|celt)/.test(n);

let permAll = null; // the list of the server we are on; `leftRanks` empties it
const people2 = new Map(); // number in the database → { name, uid }
function leftRanks() { permAll = crowd = null; people2.clear(); }
/** A server that does not tell its numbers gets those of the usual list (`guess`). `sure`: only what the server said itself, and nothing is told when it does not. */
async function permList(sure) {
  let l = permAll; if (!l) { const r = await desk({ do: 'names' }, sure); if (!r) return null; l = r.data; l.guess = !!r.guess; if (!sure || !l.guess) permAll = l; }
  return sure && l.guess ? null : l;
}
/** Ten questions at once, then one a second, or the server takes it for a flood. */
let breath = 10, breathAt = 0;
async function slowly() { const now = Date.now(); breath = Math.min(10, breath + (now - breathAt) / 1000) - 1; breathAt = now; if (breath < 0) await new Promise(r => setTimeout(r, -breath * 1000)); }
/** The name of somebody who may not be here. */
async function whoIs(db) {
  const c = state?.clients.find(c => c.db === db); if (c) return { name: c.name, uid: c.uid, here: true }; if (people2.has(db)) return people2.get(db);
  const at = current; await slowly(); if (!state || current !== at || flooding()) return null;
  const r = (await desk({ do: 'known', db }, true))?.data?.[0], v = r ? { name: nameFor(r.uid, r.name), uid: r.uid } : null; if (state && current === at && !flooding()) people2.set(db, v); return v;
}
/** People to choose from: who is here, then the contacts who are not. */
function peopleChoice(not = new Set()) {
  const here = state.clients.filter(c => c.db && !isBot(c) && !not.has(c.db)).map(c => ['d' + c.db, c.name]), uids = new Set(state.clients.map(c => c.uid));
  return [['', tr('یه نفر رو انتخاب کن')], ...here.filter((x, i) => here.findIndex(y => y[0] === x[0]) === i), ...Object.entries(prefs.people).filter(([u]) => !uids.has(u)).map(([u, p]) => ['u' + u, tr('{0} (توی سرور نیست)', p.name || p.was)])];
}
/** The number of the one who was chosen. */
async function chosen(v) { if (v[0] === 'd') return +v.slice(1); const r = await desk({ do: 'number', uid: v.slice(1) }); return r?.data?.[0]?.db || null; }

/** A window with a head, a way back and a box that scrolls. Returns the box and whether it is still there. */
function deskPage(title, back, ...head) {
  const d = $('#dlg'), box = el('.desk', { tabIndex: 0 }, el('p.empty', {}, tr('یه لحظه…'))); d.classList.add('own'); d.onclose = () => d.classList.remove('own');
  d.replaceChildren(el('h2', { dir: 'auto' }, title), ...head.filter(Boolean), box, el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن')), back ? el('button.text', { type: 'button', onclick: back }, tr('برگرد')) : ''));
  if (!d.open) d.showModal(); return { box, on: () => box.isConnected && d.open && !!state, fill: (...l) => { const y = box.scrollTop; box.replaceChildren(...l.flat().filter(Boolean)); box.scrollTop = y; } };
}

/* ---------- the permissions of a group, a channel or a person ---------- */
/** `of`: sgroup, cgroup, channel, client or there (one person in one `channel`); `id`: its number. `who`: the name of a person who may not be here. */
async function rights(of, id, title, back, channel, who) {
  const more = channel ? { channel: Number(channel) } : {};
  const find = el('input', { type: 'search', dir: 'auto', placeholder: tr('بگرد: بن، کانال، فایل…'), ariaLabel: tr('بگرد'), oninput: () => draw() });
  let which = 'some'; const kinds = el('.seg', { role: 'group' }, [['some', tr('مهم‌ها')], ['set', tr('تنظیم‌شده')], ['all', tr('همه')]].map(([k, t]) => el('button', { type: 'button', ariaPressed: String(k === which), onclick: e => { which = k; for (const b of kinds.children) b.ariaPressed = String(b === e.currentTarget); draw(); } }, t)));
  const page = deskPage(title, back, el('p.hint', {}, tr('عددها یعنی قدرت: هرکی عددش به قدرت لازم برسه، اجازه‌ی اون کار رو داره. جای خالی یعنی این‌جا چیزی تنظیم نشده.')), el('.finder', {}, find, kinds, of === 'client' || of === 'there' ? el('button.text.from', { type: 'button', onclick: () => { const c = state?.clients.find(c => c.db === Number(id)); whence(Number(id), c?.name || who || tr('شماره‌ی {0}', fa(id)), channel || c?.channel || mine()?.channel, () => rights(of, id, title, back, channel, who)); } }, tr('هر دسترسی از کجا میاد؟')) : ''));
  const all = await permList(), r = all && await desk({ do: 'perms', of, id: Number(id), ...more }); if (!page.on()) return; if (!r) return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.')));
  const byId = new Map(all.map(p => [p.id, p])), now = new Map(), grants = new Map(); let open = null;
  for (const v of r.data) { const n = v.name?.replace(/^i_needed_modify_power_/, '') || byId.get(v.id)?.name; if (n) (v.grant ? grants : now).set(v.grant && v.name ? all.find(p => p.name.replace(/^[bi]_/, '') === n)?.name || n : n, v); }
  const grantName = n => 'i_needed_modify_power_' + n.replace(/^[bi]_/, '');
  /** Sends it at once. What the server refuses jumps back. */
  async function put(n, value, extra = {}) {
    const old = now.get(n), v = { skip: false, neg: false, ...old, ...extra, value }; const ok = await desk(value == null ? { do: 'permDrop', of, id: Number(id), perm: n, ...more } : { do: 'permSet', of, id: Number(id), perm: n, value, skip: !!v.skip, neg: !!v.neg, ...more });
    if (ok) { if (value == null) now.delete(n); else now.set(n, v); } if (page.on()) redo(n);
  }
  async function grant(n, value) { if (await desk(value == null ? { do: 'permDrop', of, id: Number(id), perm: grantName(n), ...more } : { do: 'permSet', of, id: Number(id), perm: grantName(n), value, ...more })) { if (value == null) grants.delete(n); else grants.set(n, { value }); } if (page.on()) redo(n); }
  /** Only this row, since the user may be typing in the next one by now. While a number in this one is being typed, the row waits until that is done. */
  function redo(n) {
    const p = all.find(p => p.name === n), e = page.box.querySelector(`[data-perm="${n}"]`), at = document.activeElement; if (!p || !e) return;
    if (e.contains(at) && at.type === 'number' && !at.disabled) { if (!e.late) { e.late = true; at.addEventListener('blur', () => setTimeout(() => { e.late = false; if (e.isConnected && !at.disabled) redo(n); }), { once: true }); } return; }
    const l = x => [...x.querySelectorAll('input,select,button')], i = l(e).indexOf(at), f = line(p); e.replaceWith(f); l(f)[i]?.focus({ preventScroll: true });
  }
  const number = (v, label, f) => { const i = el('input', { type: 'number', dir: 'ltr', value: v ?? '', placeholder: '—', min: -1, max: 2147483647, ariaLabel: label, onchange: () => { const t = i.value.trim(), x = Math.trunc(+t); if (t !== '' && !(x >= -2147483648 && x <= 2147483647)) return draw(); i.disabled = true; f(t === '' ? null : x); } }); return i; };
  function line(p) {
    const n = p.name, v = now.get(n), t = PERM_NAME[n] ? tr(PERM_NAME[n]) : n, wide = open === n;
    const field = n[0] === 'b' ? pickOf([['', '—'], ['1', tr('بله')], ['0', tr('نه')]], v ? String(+!!v.value) : '', { ariaLabel: t, onchange: e => { e.target.disabled = true; put(n, e.target.value === '' ? null : +e.target.value); } }) : number(v?.value, t, x => put(n, x));
    const flag = (k, label) => el('label.row', {}, label, el('input.sw', { type: 'checkbox', checked: !!v?.[k], disabled: !v, onchange: e => { e.target.disabled = true; put(n, v.value, { [k]: e.target.checked }); } }));
    const row = el('.perm' + (v ? '.has' : ''), {}, el('div', {}, el('b', { dir: 'auto' }, t), PERM_NAME[n] ? '' : el('small', { dir: 'auto' }, p.text || '')), field, el('button.text', { type: 'button', ariaLabel: tr('تنظیمات بیشتر برای {0}', t), title: tr('بیشتر'), ariaExpanded: String(wide), onclick: () => { open = wide ? null : n; draw(); page.box.querySelector(`[data-perm="${n}"] .text`)?.focus(); } }, '⋯'),
      wide && el('.extra', {}, el('small', { dir: 'ltr' }, n), p.text && PERM_NAME[n] ? el('small', { dir: 'auto' }, p.text) : '', el('label.row', {}, tr('قدرت لازم برای تغییر این دسترسی'), number(grants.get(n)?.value, tr('قدرت لازم برای تغییر این دسترسی'), x => grant(n, x))),
        of === 'sgroup' || of === 'client' ? flag('skip', tr('بی‌اثر بودن نقش کانال روی این دسترسی')) : '', of === 'sgroup' ? flag('neg', tr('حساب شدن کمترین عدد بین گروه‌ها')) : ''));
    row.dataset.perm = n; return row;
  }
  function draw() {
    const q = find.value.trim().toLowerCase(), l = all.filter(p => !permHidden(p.name) && (q || which !== 'some' || (p.name in PERM_NAME)) && (of !== 'channel' || q || which === 'all' || now.has(p.name) || forRoom(p.name)) && (q || which !== 'set' || now.has(p.name) || grants.has(p.name)) && (!q || [p.name, p.text || '', PERM_NAME[p.name] ? tr(PERM_NAME[p.name]) : ''].some(t => t.toLowerCase().includes(q))));
    const had = document.activeElement?.closest?.('.perm')?.dataset.perm, heads = Object.keys(PERMS), of2 = new Map(heads.map(h => [h, []])); for (const p of l) of2.get(permHead(p.name)).push(p);
    const order = h => Object.keys(PERMS[h]), at = (h, n) => { const i = order(h).indexOf(n); return i < 0 ? 999 : i; }; for (const [h, x] of of2) x.sort((a, b) => at(h, a.name) - at(h, b.name));
    page.fill([...of2].filter(([, x]) => x.length).flatMap(([h, x]) => [el('h3', {}, tr(h)), ...x.map(line)]), l.length ? '' : el('p.empty', {}, q ? tr('چیزی پیدا نشد') : tr('هنوز چیزی تنظیم نشده.')));
    if (had && document.activeElement === document.body) page.box.querySelector(`[data-perm="${had}"] :is(input,select)`)?.focus();
  }
  draw();
}

/* ---------- lists of groups, for the window of the server ---------- */
/** `of`: sgroup or cgroup. */
function groupRows(of, show) {
  const server = of === 'sgroup', l = (server ? state.sgroups : state.cgroups) || [], back = () => { deskTab = server ? 'groups' : 'roles'; manage(); };
  const name = el('input', { required: true, maxLength: 30, dir: 'auto', placeholder: server ? tr('اسم گروه تازه') : tr('اسم نقش تازه') }), like = pickOf([['', tr('خالی')], ...l.map(g => [String(g.id), tr('مثل {0}', g.name)])], '', { ariaLabel: tr('مثل کدوم؟') });
  const add = el('form.line.three', { onsubmit: async e => { e.preventDefault(); const n = name.value.trim(), all = () => (of === 'sgroup' ? state?.sgroups : state?.cgroups) || [], had = new Set(all().map(g => g.id)); if (!n || !await desk({ do: 'groupNew', of, name: n, ...(like.value ? { like: +like.value } : {}) })) return;
    let g; for (let i = 0; i < 40 && state && !(g = all().find(g => g.name === n && !had.has(g.id))); i++) await new Promise(r => setTimeout(r, 100)); if (g) await keepGroup(of, g.id); later(show); } }, name, like, el('button.key', {}, tr('بسازش')));
  return [el('p.hint', {}, server ? tr('دسترسی‌های گروه سرور توی کل سرور کار می‌کنه.') : tr('با نقش، یه نفر فقط توی یه کانال دسترسی بیشتری می‌گیره، مثلاً مسئول اون کانال می‌شه. برای دادن نقش، روی کانال راست‌کلیک کن.')), add, ...l.map(g => {
    const first = state.first?.[server ? 's' : 'c'] === g.id;
    return el('.idn', {}, el('div', {}, el('b', { dir: 'auto' }, ico(g.icon), g.name), first ? el('small', {}, server ? tr('گروه پیش‌فرض تازه‌واردها') : tr('نقش پیش‌فرض همه')) : ''), el('.acts', {},
      el('button.text', { type: 'button', onclick: () => groupPage(of, g, back) }, tr('دسترسی‌ها')), server ? el('button.text', { type: 'button', onclick: () => members(g, back) }, tr('اعضا')) : '',
      el('button.text', { type: 'button', onclick: () => pickIcon(of, g.id, g.icon, g.name, back) }, tr('آیکن')), el('button.text', { type: 'button', onclick: () => rename(of, g, back) }, tr('تغییر اسم')),
      first ? '' : sure(tr('حذف'), async b => { b.disabled = true; if (await desk({ do: 'groupDrop', of, id: g.id })) later(show); else b.disabled = false; })));
  })];
}
/** The list of groups comes a moment after the answer. */
const later = f => setTimeout(f, 400);
async function rename(of, g, back) { const n = (await ask(tr('اسم تازه برای {0}', g.name), { value: g.name, ok: tr('ذخیره'), max: 30 }))?.trim(); if (n && n !== g.name && state) await desk({ do: 'groupName', of, id: g.id, name: n }); if (state) later(() => state && !$('#dlg').open && back()); }

async function members(g, back) {
  const page = deskPage(tr('اعضای {0}', g.name), back), r = await desk({ do: 'members', group: g.id }); if (!page.on()) return; if (!r) return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.')));
  const l = r.data.map(m => ({ db: m.db, name: m.name && nameFor(m.uid, m.name) })), again = () => page.on() && members(g, back), who = pickOf(peopleChoice(new Set(l.map(m => m.db))), '', { ariaLabel: tr('یه نفر رو انتخاب کن'), required: true });
  const add = el('form.line', { onsubmit: async e => { e.preventDefault(); const db = who.value && await chosen(who.value); if (db && await desk({ do: 'memberAdd', group: g.id, db })) again(); } }, who, el('button.key', {}, tr('اضافه کن')));
  const row = m => { const b = el('b', { dir: 'auto' }, m.name || tr('شماره‌ی {0}', fa(m.db))), s = el('small', {}, state.clients.some(c => c.db === m.db) ? tr('آنلاین') : ''); m.b = b; return el('.idn.slim', {}, el('div', {}, b, s), el('.acts', {}, el('button.text', { type: 'button', onclick: () => rights('client', m.db, tr('دسترسی‌های {0}', b.textContent), () => members(g, back), null, b.textContent) }, tr('دسترسی‌ها')), sure(tr('حذف کن'), async x => { x.disabled = true; if (await desk({ do: 'memberDrop', group: g.id, db: m.db })) again(); else x.disabled = false; }))); };
  page.fill(add, l.map(row), l.length ? '' : el('p.empty', {}, tr('کسی توی این گروه نیست.'))); await nameThem(l.filter(m => !m.name), page);
}
/** Names come one by one behind the list; a long one stops at a hundred. */
async function nameThem(l, page) { for (const m of l.slice(0, 100)) { const w = await whoIs(m.db); if (!page.on() || flooding()) return; if (w) m.b.textContent = w.name; } }

/** Who has which role in a channel. */
async function roles(c, back) {
  const page = deskPage(tr('مسئول‌های {0}', roomTitle(c)), back, el('p.hint', {}, tr('این‌جا می‌تونی به یه نفر نقش بدی تا فقط توی همین کانال دسترسی بیشتری داشته باشه.'))), r = await desk({ do: 'roles', channel: Number(c.id) }); if (!page.on()) return; if (!r) return page.fill(el('p.empty', {}, tr('سرور اجازه نمی‌ده این بخش رو ببینی.')));
  const first = state.first?.c, gs = (state.cgroups || []).map(g => [String(g.id), g.name]), l = r.data.filter(m => m.group !== first), again = () => page.on() && roles(c, back), give = (db, group) => desk({ do: 'role', channel: Number(c.id), db, group });
  const who = pickOf(peopleChoice(new Set(l.map(m => m.db))), '', { ariaLabel: tr('یه نفر رو انتخاب کن'), required: true }), what = pickOf(gs.filter(g => +g[0] !== first), '', { ariaLabel: tr('نقش') });
  const add = el('form.line.three', { onsubmit: async e => { e.preventDefault(); const db = who.value && what.value && await chosen(who.value); if (db && await give(db, +what.value)) again(); } }, who, what, el('button.key', {}, tr('نقش رو بده')));
  /** What somebody may do in this channel alone, with or without a role. */
  const there = (db, name) => rights('there', db, tr('{0} توی {1}', name, roomTitle(c)), () => roles(c, back), c.id, name);
  const alone = el('button.text', { type: 'button', onclick: async () => { if (!who.value) return who.focus(); const name = who.selectedOptions[0].textContent, db = await chosen(who.value); if (db && page.on()) there(db, name); } }, tr('دسترسی‌های خاص همین یه نفر…'));
  const said = el('div'); page.fill(add, el('.acts', {}, alone), l.map(m => { const b = el('b', { dir: 'auto' }, tr('شماره‌ی {0}', fa(m.db))); m.b = b; const s = pickOf(gs, String(m.group), { ariaLabel: tr('نقش'), onchange: async () => { s.disabled = true; if (await give(m.db, +s.value)) again(); else { s.value = String(m.group); s.disabled = false; } } }); return el('.idn.slim', {}, el('div', {}, b), el('.acts', {}, s, el('button.text', { type: 'button', onclick: () => there(m.db, b.textContent) }, tr('دسترسی‌ها…')))); }),
    l.length ? '' : el('p.empty', {}, tr('این کانال هنوز مسئولی نداره.')), el('.acts', {}, el('button.text', { type: 'button', onclick: () => { deskTab = 'roles'; manage(); } }, tr('ساختن و تغییر نقش‌ها'))), said);
  await nameThem(l, page); const all = page.on() && !flooding() && await permList(true); if (!all || !page.on()) return; const read = reader(page, all);
  // What each role is good for, in words.
  for (const g of state.cgroups || []) { if (g.id === first) continue; const m = await read('cgroup', g.id); if (!m) return; const t = canSaid(m); said.append(el('p.role2', {}, el('b', { dir: 'auto' }, g.name), ': ', t.length ? t.join(tr('، ')) : tr('دسترسی خاصی نداره'))); }
}
