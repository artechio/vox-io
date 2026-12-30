'use strict';
/* What a group or a role may do, as switches instead of numbers. One switch stands for all the permissions that belong together. Power over people is a
   number, too: everybody has one that is needed for it, by their groups. So the page asks only up to which group it reaches, and works the numbers out. */
/** `b`: rights that are yes or no; `r`: power over people; `own`: power over things, as strong as the group itself; `c`: also of use in one channel. */
const CAN = {
  'آدم‌ها': [
    { k: 'kickRoom', c: 1, t: 'از کانال بندازه بیرون', r: ['i_client_kick_from_channel_power'] }, { k: 'kick', t: 'از سرور بندازه بیرون', r: ['i_client_kick_from_server_power'] },
    { k: 'ban', t: 'بن کنه', r: ['i_client_ban_power'], with: { i_client_ban_max_bantime: -1 } }, { k: 'bans', t: 'بن‌ها رو ببینه و برداره', b: ['b_client_ban_list', 'b_client_ban_delete'] },
    { k: 'move', c: 1, t: 'ببره توی یه کانال دیگه', r: ['i_client_move_power'] }, { k: 'member', c: 1, t: 'بقیه رو عضو گروه کنه یا بیاره بیرون', r: ['i_group_member_add_power', 'i_group_member_remove_power'] },
    { k: 'plaints', t: 'شکایت‌ها رو ببینه و پاک کنه', b: ['b_client_complain_list', 'b_client_complain_delete'] } ],
  'حرف زدن و چت': [
    { k: 'ask', c: 1, t: 'اجازه‌ی حرف زدن بخواد', b: ['b_client_request_talker'] }, { k: 'give', c: 1, t: 'بذاره بقیه حرف بزنن', b: ['b_client_set_flag_talker'] }, { k: 'first', c: 1, t: 'وقتی حرف می‌زنه، بقیه آروم‌تر شن', b: ['b_client_is_priority_speaker'] },
    { k: 'whisper', t: 'پچ‌پچ کنه', r: ['i_client_whisper_power'] }, { k: 'chat', c: 1, t: 'توی چت کانال بنویسه', b: ['b_client_channel_textmessage_send'] }, { k: 'chatAll', t: 'توی چت سرور بنویسه', b: ['b_client_server_textmessage_send'] },
    { k: 'private', t: 'پیام خصوصی بده', r: ['i_client_private_textmessage_power'] }, { k: 'poke', t: 'سیخونک بزنه', r: ['i_client_poke_power'] } ],
  'کانال‌ها': [
    { k: 'temp', t: 'کانال موقت بسازه', b: ['b_channel_create_temporary'] }, { k: 'perm', t: 'کانال همیشگی بسازه', b: ['b_channel_create_permanent'] },
    { k: 'edit', c: 1, t: 'کانال رو تغییر بده', b: ['b_channel_modify_name', 'b_channel_modify_topic', 'b_channel_modify_description', 'b_channel_modify_password'], own: ['i_channel_modify_power'] }, { k: 'drop', c: 1, t: 'کانال رو پاک کنه', b: ['b_channel_delete_permanent', 'b_channel_delete_semi_permanent', 'b_channel_delete_temporary'], own: ['i_channel_delete_power'] },
    { k: 'nopass', t: 'بدون رمز بره توی کانال‌ها', b: ['b_channel_join_ignore_password'] }, { k: 'full', t: 'توی کانال پر هم بره', b: ['b_channel_join_ignore_maxclients'] } ],
  'سرور': [
    { k: 'name', t: 'اسم و پیام سرور رو عوض کنه', b: ['b_virtualserver_modify_name', 'b_virtualserver_modify_welcomemessage'] }, { k: 'look', t: 'بنر و آیکن‌ها رو عوض کنه', b: ['b_virtualserver_modify_hostbanner', 'b_virtualserver_modify_icon_id', 'b_icon_manage'] },
    { k: 'pass', t: 'رمز و ظرفیت سرور رو عوض کنه', b: ['b_virtualserver_modify_password', 'b_virtualserver_modify_maxclients'] }, { k: 'log', t: 'گزارش سرور رو ببینه', b: ['b_virtualserver_log_view'] },
    { k: 'ranks', t: 'گروه بسازه و دسترسی بده', hint: 'به خودش هم می‌تونه دسترسی بده؛ فقط برای مدیرها.', b: ['b_virtualserver_servergroup_create', 'b_virtualserver_channelgroup_create'], own: ['i_group_modify_power', 'i_permission_modify_power'] } ],
};
const canAll = Object.values(CAN).flat(), neededFor = h => h.replace(/^i_(client|group)_/, 'i_$1_needed_');
/** 'on', 'off' or 'some', from the permissions of a group (name → { value }). */
function canNow(x, m) { const l = [...(x.b || []).map(n => !!m.get(n)?.value), ...(x.r || []).concat(x.own || []).map(n => (m.get(n)?.value ?? 0) !== 0 && m.get(n).value >= -1)], n = l.filter(Boolean).length; return n === l.length ? 'on' : n && (x.b || []).some(b => m.get(b)?.value) || n && !x.b ? 'some' : 'off'; }
/** Reads permissions for a window as long as it is open: name → { value, skip, neg }, or null. Whoever may ask as fast as they like does. */
function reader(page, all) { const byId = new Map(all.map(p => [p.id, p.name])), read = async (of, id) => { if (!read.free) await slowly(); if (!page.on()) return null; const r = await desk({ do: 'perms', of, id: Number(id) }); return r && new Map(r.data.filter(v => !v.grant).map(v => [v.name || byId.get(v.id), v])); }; return read; }
/** Those of all groups, ours first. Null when the server does not tell them. */
async function readGroups(read) {
  const mineG = new Set(mine()?.gids || []), sg = new Map(); for (const g of [...(state.sgroups || [])].sort((a, b) => mineG.has(b.id) - mineG.has(a.id))) { const m = await read('sgroup', g.id); if (!m) return null; sg.set(g.id, m); if (mineG.has(g.id) && m.get('b_client_ignore_antiflood')?.value) read.free = true; } return sg;
}
/** `of`: sgroup or cgroup. */
async function groupPage(of, g, back) {
  const again = () => groupPage(of, g, back), room = of === 'cgroup', page = deskPage(room ? tr('نقش {0} چی کار می‌تونه بکنه؟', g.name) : tr('گروه {0} چی کار می‌تونه بکنه؟', g.name), back, room ? el('p.hint', {}, tr('فقط توی کانالی که این نقش رو داره.')) : ''), foot = page.box.nextElementSibling;
  foot.append(el('button.text', { type: 'button', onclick: () => rights(of, g.id, g.name, again) }, tr('پیشرفته…')));
  const refused = () => page.on() && page.fill(el('p.empty', {}, tr('سرور این رو نشونت نمی‌ده.'))), all = await permList(); if (!page.on()) return; if (!all) return refused();
  const names = new Set(all.map(p => p.name)), read = reader(page, all), sg = await readGroups(read); if (!sg) return refused(); const m = room ? await read('cgroup', g.id) : sg.get(g.id); if (!m) return refused();
  // The groups from the weakest to the strongest, by what it takes to throw somebody out. Those of the app itself are like the newcomers.
  const need = (id, h) => sg.get(id)?.get(neededFor(h))?.value ?? 0, K = 'i_client_kick_from_server_power', line = (state.sgroups || []).filter(notOwn).sort((a, b) => (b.id === state.first?.s) - (a.id === state.first?.s) || need(a.id, K) - need(b.id, K));
  const reach = (h, v) => line.filter(x => need(x.id, h) <= v), HARD = ['kickRoom', 'kick', 'ban', 'move'], hard = canAll.filter(x => HARD.includes(x.k) && (!room || x.c)).flatMap(x => x.r).filter(h => (m.get(h)?.value ?? 0) > 0);
  let upTo = hard.length ? Math.max(0, ...hard.map(h => line.findLastIndex(x => need(x.id, h) <= m.get(h).value))) : Math.max(0, line.findIndex(x => x.id === g.id && !room));
  /** As much as the strongest of those it reaches needs. */
  const soft = new Set(canAll.filter(x => !HARD.includes(x.k) && x.k !== 'member').flatMap(x => x.r || [])), force = h => Math.max(1, ...line.slice(0, soft.has(h) ? line.length : upTo + 1).map(x => need(x.id, h))), own = () => Math.max(1, force(K), room ? 0 : need(g.id, K));
  const put = async (n, value) => { const v = m.get(n); if ((v?.value ?? null) === value) return true; const ok = await desk(value == null ? { do: 'permDrop', of, id: g.id, perm: n } : { do: 'permSet', of, id: g.id, perm: n, value, skip: !!v?.skip, neg: !!v?.neg }); if (ok) { if (value == null) m.delete(n); else m.set(n, { ...v, value }); } return !!ok; };
  const known = l => (l || []).filter(n => names.has(n)); let busy = false;
  const work = async f => { if (busy) return; busy = true; const at = document.activeElement?.dataset?.k; page.box.inert = true; await f(); busy = false; if (page.on()) { page.box.inert = false; draw(at); } };
  const flip = (x, on) => work(async () => {
    for (const n of known(x.b)) if (!await put(n, on ? 1 : null)) return; for (const n of known(x.r)) if (!await put(n, on ? force(n) : null)) return; for (const n of known(x.own)) if (!await put(n, on ? Math.max(own(), m.get(n)?.value ?? 0) : null)) return;
    if (on) for (const [n, v] of Object.entries(x.with || {})) if (names.has(n) && !m.has(n)) await put(n, v);
  });
  const row = x => {
    const now = canNow({ b: known(x.b), r: known(x.r), own: known(x.own) }, m), h = known(x.r)[0], r = h && now !== 'off' && reach(h, m.get(h)?.value ?? 0), i = el('input.sw', { type: 'checkbox', checked: now === 'on', onchange: e => flip(x, e.target.checked) }); i.dataset.k = x.k;
    return el('label.can', {}, el('span', {}, tr(x.t), now === 'some' ? el('small', {}, tr('بخشیش روشنه')) : r && r.length < line.length ? el('small', {}, r.length ? tr('روی {0}', r.map(x => iso(x.name)).join(tr('، '))) : tr('زورش به هیچ گروهی نمی‌رسه')) : x.hint && now !== 'off' ? el('small', {}, tr(x.hint)) : ''), i);
  };
  function draw(at) {
    const to = pickOf(line.map((x, i) => [String(i), i === line.length - 1 ? tr('همه، حتی {0}', x.name) : i ? tr('تا {0}', x.name) : tr('فقط {0}', x.name)]), String(upTo), { onchange: e => { upTo = +e.target.value; work(async () => { for (const x of canAll) if (HARD.includes(x.k) || x.k === 'member') for (const n of known(x.r)) if ((m.get(n)?.value ?? 0) > 0 && !await put(n, force(n))) return; }); } }); to.dataset.k = 'to';
    page.fill(Object.entries(CAN).flatMap(([t, l]) => { const s = l.filter(x => (!room || x.c) && known([...(x.b || []), ...(x.r || [])]).length).map(row); return s.length ? [el('h3', {}, tr(t)), t === 'آدم‌ها' && line.length > 1 ? el('label.can.to', {}, el('span', {}, tr('زورش به کیا برسه؟')), to) : '', ...s] : []; }));
    if (at) page.box.querySelector(`[data-k="${at}"]`)?.focus({ preventScroll: true });
  }
  draw();
}
/** What a role is good for, in a line. */
const canSaid = m => canAll.filter(x => x.c && canNow(x, m) === 'on').map(x => tr(x.t));
