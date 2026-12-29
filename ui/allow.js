'use strict';
/* What an admin allows in one channel: music bots and the soundboard, for everybody, for some groups or for nobody. The server knows neither, so the
   rule stands in the channel itself, where every Vox I/O reads it (`rule`: after how the name is spoken, `vox:m0,b6.9`; no word about one of them: everybody).
   Whoever uses Vox I/O is held back by it, and older versions are not heard there by those who have it. Another client does not know it. */
const RULE = /(?:^|\s)vox:([mb][\da-z.]+(?:,[mb][\da-z.]+)*)$/, RULE_MOST = 3, RULE_LONG = 30; // letters the server takes
/** { m, b }: null for everybody, else the groups that may; none of them: nobody. The numbers are written short (base 36), or six of them would not fit. */
function ruleOf(c) { const r = { m: null, b: null }, t = RULE.exec(c?.rule || '')?.[1]; for (const x of t?.split(',') || []) r[x[0]] = x.slice(1).split('.').map(n => parseInt(n, 36)).filter(Boolean); return r; }
/** How the name is spoken stays before it, if there is room for both. */
function ruleText(was, r) {
  const l = ['m', 'b'].filter(k => r[k]).map(k => k + (r[k].map(n => n.toString(36)).join('.') || '0')), t = l.length ? 'vox:' + l.join(',') : '', name = (was || '').replace(RULE, '').trim(), both = [name, t].filter(Boolean).join(' '); return both.length > RULE_LONG ? t : both;
}
const may = (k, ch, who) => { const l = ruleOf(state?.channels.find(c => c.id === ch))[k]; return !l || !!who?.gids?.some(g => l.includes(g)); };
const mayHere = (k, ch = mine()?.channel) => !state || may(k, ch, mine());
const noBots = () => toast(tr('مدیر بات موزیک رو توی این کانال بسته'));
const ruleSaid = c => { const r = ruleOf(c); return [r.m && tr(r.m.length ? 'بات موزیک فقط برای بعضی گروه‌ها' : 'بدون بات موزیک'), r.b && tr(r.b.length ? 'ساندبورد فقط برای بعضی گروه‌ها' : 'بدون ساندبورد')].filter(Boolean).join(tr('، ')); };

/** Looked at with every state. Our own bot goes; what others send against the rule is not heard here. */
const ruled = new Map(); let sentOff = '', padsOk = true;
/** The loudness for the engine: nothing where the rule silences somebody, whatever the user chose; that comes back with the rule gone. */
const loudOf = (c, x) => ruled.has(c.id + ' ' + c.uid) ? 0 : x;
function keepRules(first) {
  if (first) ruled.clear(); if (!state || lost) return; const here = mine()?.channel, pads = mayHere('b'); if (!first && padsOk && !pads) call('fx_stop').then(pollFx); padsOk = pads; // a clip does not follow into a channel without them
  if (ruled.size) { const l = new Set(state.clients.map(c => c.id + ' ' + c.uid)); for (const k of ruled.keys()) if (!l.has(k)) ruled.delete(k); }
  if (music.state === 'on' && music.channel && !may('m', music.channel, mine())) { if (sentOff !== music.channel) { sentOff = music.channel; noBots(); call('bot_stop'); } } else sentOff = '';
  for (const c of state.clients) {
    if (c.id === state.me || isBot(c)) continue; const key = c.id + ' ' + c.uid, l = c.bot && c.channel === here ? ruleOf(state.channels.find(x => x.id === here)).m : null;
    // Whose bot it is nobody can see, so where some groups may bring one it is trusted.
    const no = c.channel !== here ? false : c.bot ? !!l && !l.length : c.vox ? !may('b', here, c) : false; if (no === (ruled.get(key) || false)) continue; if (no) ruled.set(key, true); else ruled.delete(key);
    if (c.bot) net({ op: 'volume', id: c.id, volume: no ? 0 : prefs.volumes[c.uid] ?? 1 }); else net({ op: 'board', id: c.id, on: !no && prefs.boards[c.uid] !== false });
  }
}

function allowPage(c) {
  const page = deskPage(tr('موزیک و ساندبورد، {0}', roomTitle(c))), r = ruleOf(c), groups = (state.sgroups || []).filter(g => g.id !== state.first?.s), foot = page.box.nextElementSibling, shut = foot.querySelector('.go');
  const how = {}, part = (k, t) => {
    how[k] = !r[k] ? 'all' : r[k].length ? 'some' : 'none'; const on = new Set((r[k] || []).filter(id => groups.some(g => g.id === id))), list = el('.rows'); how[k + 'on'] = on;
    const show = () => { list.hidden = how[k] !== 'some'; list.replaceChildren(...groups.map(g => el('label.row.aim', {}, g.icon && icons.get(g.icon) ? ico(g.icon, '') : '', el('span', { dir: 'auto' }, g.name), el('input.sw', { type: 'checkbox', checked: on.has(g.id), onchange: e => { if (e.target.checked && on.size >= RULE_MOST) { e.target.checked = false; return toast(tr('حداکثر {0} گروه', fa(RULE_MOST))); } on[e.target.checked ? 'add' : 'delete'](g.id); } })))); };
    show(); return [el('h3', {}, tr(t)), Object.assign(seg(how[k], [['all', tr('همه')], ['some', tr('چند گروه')], ['none', tr('هیچ‌کس')]], v => { how[k] = v; show(); }), { ariaLabel: tr(t) }), list];
  };
  const go = el('button.go', { type: 'button', onclick: async () => {
    const f = {}; for (const k of ['m', 'b']) { const l = [...how[k + 'on']].filter(id => groups.some(g => g.id === id)); if (how[k] === 'some' && !l.length) return toast(tr('گروهی انتخاب نشده')); f[k] = how[k] === 'all' ? null : how[k] === 'none' ? [] : l; }
    const now = state?.channels.find(x => x.id === c.id); if (!now) return $('#dlg').close(); go.disabled = true; const ok = await desk({ do: 'edit', channel: Number(c.id), form: { rule: ruleText(now.rule, f) } }); go.disabled = false; if (ok && page.on()) { $('#dlg').close(); toast(tr('ذخیره شد')); }
  } }, tr('ذخیره')); shut.className = 'text'; foot.prepend(go);
  page.fill(part('m', 'کی می‌تونه بات موزیک بیاره؟'), part('b', 'کی می‌تونه ساندبورد بزنه؟'), el('p.hint', {}, tr('این فقط روی Vox I/O کار می‌کنه. کسی که برنامه‌ی دیگه‌ای داره جلوش گرفته نمی‌شه.')));
}
