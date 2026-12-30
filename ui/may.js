'use strict';
/* Who may do what in one channel, as switches for groups instead of numbers. The server knows only numbers: a group has a power, a channel says how
   much is needed. So the page works them out: the channel needs as much as the weakest group that may, and a group that is no stronger than one that
   may not is lifted just above it. That may open other channels for it, too: these are looked up, and the user is asked before anything is written. */
/** `need` in the channel, `have` in a group. `base`: without this right of its own a group cannot do it anywhere, so it is not offered. */
const MAY = [
  { t: 'بیاد توش', ic: 'come', p: [['i_channel_needed_join_power', 'i_channel_join_power']] },
  { t: 'ببینه کی توشه', ic: 'people', p: [['i_channel_needed_subscribe_power', 'i_channel_subscribe_power']] },
  { t: 'حرف بزنه', ic: 'mic', talk: true, p: [['i_client_needed_talk_power', 'i_client_talk_power']] },
  { t: 'فایل‌ها رو ببینه و بگیره', ic: 'dir', p: [['i_ft_needed_file_browse_power', 'i_ft_file_browse_power'], ['i_ft_needed_file_download_power', 'i_ft_file_download_power']] },
  { t: 'فایل بفرسته', ic: 'up', p: [['i_ft_needed_file_upload_power', 'i_ft_file_upload_power']] },
  { t: 'کانال رو تغییر بده', ic: 'pen', base: 'b_channel_modify_name', p: [['i_channel_needed_modify_power', 'i_channel_modify_power']] },
  { t: 'کانال رو پاک کنه', ic: 'bin', base: 'b_channel_delete_permanent', p: [['i_channel_needed_delete_power', 'i_channel_delete_power']] },
];
/** What has to be written so that exactly `on` may. `has`: group → its power, all groups; `everyone`: nothing is needed. */
function liftFor(has, on, everyone) {
  if (everyone) return { need: 0, lift: [] }; const top = Math.max(0, ...[...has].filter(([g]) => !on.has(g)).map(([, v]) => v));
  const lift = [...on].filter(g => (has.get(g) ?? 0) <= top).map(g => [g, top + 1]), l = [...on].map(g => Math.max(has.get(g) ?? 0, top + 1)); return { need: l.length ? Math.min(...l) : top + 1, lift };
}
async function mayPage(c) {
  const again = () => mayPage(state?.channels.find(x => x.id === c.id) || c), page = deskPage(tr('دسترسی‌های {0}', roomTitle(c)), null, el('p.hint', {}, tr('توی این کانال کی می‌تونه…'))), foot = page.box.nextElementSibling, shut = foot.querySelector('.go');
  foot.append(el('button.text', { type: 'button', onclick: () => rights('channel', c.id, tr('دسترسی‌های {0}', roomTitle(c)), again) }, tr('پیشرفته…')));
  const refused = () => page.on() && page.fill(el('p.empty', {}, tr('سرور این رو نشونت نمی‌ده.'))), all = await permList(); if (!page.on()) return; if (!all) return refused();
  const byId = new Map(all.map(p => [p.id, p.name])); let free = false;
  /** name → { value, skip, neg } of a group or a channel; null when the server does not say. */
  const read = async (of, id) => { if (!free) await slowly(); if (!page.on()) return null; const r = await desk({ do: 'perms', of, id: Number(id) }); return r && new Map(r.data.filter(v => !v.grant).map(v => [v.name || byId.get(v.id), v])); };
  const groups = state.sgroups || [], first = state.first?.s, mineG = new Set(mine()?.gids || []), sg = new Map(), cg = new Map();
  for (const g of [...groups].sort((a, b) => mineG.has(b.id) - mineG.has(a.id))) { const m = await read('sgroup', g.id); if (!m) return refused(); sg.set(g.id, m); if (mineG.has(g.id) && m.get('b_client_ignore_antiflood')?.value) free = true; }
  for (const g of state.cgroups || []) { const m = await read('cgroup', g.id); if (!m) return refused(); cg.set(g.id, m); }
  const room = await read('channel', c.id); if (!room) return refused(); const plain = cg.get(state.first?.c);
  const needOf = (r, n, m, x) => r.talk ? x.talkPower || 0 : m.get(n)?.value ?? 0, power = (g, h) => sg.get(g)?.get(h)?.value ?? 0;
  const rows = MAY.map(r => {
    const has = r.p.map(([, h]) => new Map(groups.map(g => [g.id, power(g.id, h)]))), need = r.p.map(([n]) => needOf(r, n, room, c)), ok = g => has.every((m, i) => (m.get(g) ?? 0) >= need[i]);
    const shown = groups.filter(g => g.id !== first && notOwn(g) && (!r.base || sg.get(g.id).get(r.base)?.value)), everyone = !r.base && (first ? ok(first) : need.every(n => n <= 0)), on = new Set(shown.filter(g => everyone || ok(g.id)).map(g => g.id));
    // A role that everybody has, or a group that counts downwards, turns the numbers around: that is not for switches.
    const odd = r.p.some(([, h]) => plain?.has(h) || [...sg.values()].some(m => m.get(h)?.neg));
    const roles2 = (state.cgroups || []).filter(g => g.id !== state.first?.c && (r.base ? cg.get(g.id).get(r.base)?.value : r.p.some(([, h]) => cg.get(g.id).has(h))) && r.p.every(([, h], i) => (cg.get(g.id).get(h)?.value ?? Math.max(0, ...has[i].values())) >= need[i]));
    return { ...r, has, need, shown: shown.sort((a, b) => has[0].get(b.id) - has[0].get(a.id)), everyone, on, odd, roles2, was: JSON.stringify([everyone, [...on].sort()]) };
  });
  const changed = r => JSON.stringify([r.everyone, [...r.on].sort()]) !== r.was, said = r => r.odd ? tr('با عدد تنظیم شده') : r.everyone ? tr('همه') : r.shown.filter(g => r.on.has(g.id)).map(g => g.name).join(tr('، ')) || tr('هیچ‌کس');
  const warn = el('.warnBox', { role: 'status', hidden: true }), go = el('button.go', { type: 'button', disabled: true, onclick: () => save() }, tr('ذخیره')); let agreed = false; shut.className = 'text'; foot.prepend(go);
  const touched = () => { agreed = false; warn.hidden = true; go.textContent = tr('ذخیره'); go.disabled = !rows.some(changed); };
  const part = r => {
    const out = el('span.now', { dir: 'auto' }), list = el('.rows'), sw = (g, checked, disabled, f) => el('label.row.aim', {}, g.icon && icons.get(g.icon) ? ico(g.icon, '') : '', el('span', { dir: 'auto' }, g.name), el('input.sw', { type: 'checkbox', checked, disabled, onchange: e => { f(e.target.checked); draw(); touched(); } }));
    const draw = () => {
      out.textContent = said(r); const at = [...list.querySelectorAll('input')].indexOf(document.activeElement); if (r.odd) return list.replaceChildren(el('p.hint', {}, tr('این یکی این‌جا عوض نمی‌شه؛ «پیشرفته…» رو بزن.')));
      list.replaceChildren(...[!r.base && sw({ name: tr('همه') }, r.everyone, false, v => { r.everyone = v; if (v) r.on = new Set(r.shown.map(g => g.id)); }), ...r.shown.map(g => sw(g, r.on.has(g.id), r.everyone, v => r.on[v ? 'add' : 'delete'](g.id))),
        !r.shown.length && el('p.hint', {}, tr('هیچ گروهی این اجازه رو نداره.')), r.roles2.length && !r.everyone && !changed(r) && el('p.hint', {}, tr('نقش‌هایی که این‌جا می‌تونن: {0}', r.roles2.map(g => iso(g.name)).join(tr('، '))))].filter(Boolean)); if (at >= 0) list.querySelectorAll('input')[at]?.focus({ preventScroll: true });
    };
    draw(); return el('details.may', { name: 'may' }, el('summary', { ic: r.ic }, el('b', {}, tr(r.t)), out), list);
  };
  async function save() {
    const todo = rows.filter(changed).map(r => ({ r, l: r.has.map(m => liftFor(m, r.everyone ? new Set() : r.on, r.everyone)) })), lifts = todo.flatMap(({ r, l }) => l.flatMap((x, i) => x.lift.map(([g, v]) => ({ r, i, g, v, old: r.has[i].get(g) ?? 0 }))));
    go.disabled = true; page.box.inert = true; const done = () => { page.box.inert = false; go.disabled = false; };
    if (lifts.length && !agreed) {
      go.textContent = tr('یه لحظه…'); const hits = new Map();
      for (const x of state.channels.filter(x => x.id !== c.id && !(x.depth === 0 && spacer(x.name)))) {
        const m = lifts.some(k => !k.r.talk) ? await read('channel', x.id) : new Map(); if (!page.on()) return; if (!m) { go.textContent = tr('ذخیره'); return done(); }
        for (const k of lifts) { const n = needOf(k.r, k.r.p[k.i][0], m, x); if (n > k.old && n <= k.v) { const key = k.g + ' ' + k.r.t; if (!hits.has(key)) hits.set(key, { k, l: new Set() }); hits.get(key).l.add(roomTitle(x)); } }
      }
      if (hits.size) { agreed = true; warn.replaceChildren(...[...hits.values()].map(({ k, l }) => el('p', {}, tr('«{1}» برای {0} این‌جاها هم باز می‌شه: {2}', iso(groups.find(g => g.id === k.g)?.name || ''), tr(k.r.t), [...l].map(iso).join(tr('، ')))))); warn.hidden = false; warn.scrollIntoView({ block: 'nearest' }); go.textContent = tr('قبوله، ذخیره کن'); return done(); }
    }
    let ok = true; const put = async a => { ok = ok && page.on() && !!await desk(a); };
    // First the groups, then the channel: in between nobody is shut out.
    for (const k of lifts) { const h = k.r.p[k.i][1], v = sg.get(k.g)?.get(h); await put({ do: 'permSet', of: 'sgroup', id: k.g, perm: h, value: k.v, skip: !!v?.skip, neg: false }); }
    for (const { r, l } of todo) for (const [i, x] of l.entries()) { const n = r.p[i][0]; if (x.need === r.need[i]) continue; if (r.talk) await put({ do: 'edit', channel: Number(c.id), form: { power: x.need } }); else if (x.need) await put({ do: 'permSet', of: 'channel', id: Number(c.id), perm: n, value: x.need, skip: false, neg: false }); else if (room.has(n)) await put({ do: 'permDrop', of: 'channel', id: Number(c.id), perm: n }); }
    if (!page.on()) return; if (ok) { $('#dlg').close(); toast(tr('ذخیره شد')); } else again();
  }
  page.fill(rows.map(part), warn);
}
