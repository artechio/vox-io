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
/* What an admin allows one person (`c`: is commander of a team, `BOSS` in core/src/net.rs), wherever they are: a group of the server with a name of ours, since only an admin gives those, everybody sees them and
   they stay with the person. It counts before the rule of a channel; whoever is in both may not. The names are the same in every language. */
const OWN = { m: { no: 'Vox: no music bot', yes: 'Vox: music bot' }, b: { no: 'Vox: no soundboard', yes: 'Vox: soundboard' }, c: { yes: 'Vox: commander' } }, OWN_ALL = Object.values(OWN).flatMap(Object.values);
const ownGroup = (k, w) => (state?.sgroups || []).filter(g => g.name === OWN[k][w]), notOwn = g => !OWN_ALL.includes(g.name);
/** 'no', 'yes', or null: as the channel says. */
const ownRule = (k, who) => Object.keys(OWN[k]).find(w => ownGroup(k, w).some(g => who?.gids?.includes(g.id))) || null;
const may = (k, ch, who) => { const o = ownRule(k, who); if (o) return o === 'yes'; const l = ruleOf(state?.channels.find(c => c.id === ch))[k]; return !l || !!who?.gids?.some(g => l.includes(g)); };
const mayHere = (k, ch = mine()?.channel) => !state || may(k, ch, mine());
const noBots = () => toast(tr(ownRule('m', mine()) === 'no' ? 'به خواست مدیر، بات موزیک برای تو بسته‌ست' : 'به خواست مدیر، بات موزیک توی این کانال بسته‌ست'));
const noPads = () => toast(tr(ownRule('b', mine()) === 'no' ? 'به خواست مدیر، ساندبورد برای تو بسته‌ست' : 'به خواست مدیر، ساندبورد توی این کانال بسته‌ست'));
const ownSaid = c => ['m', 'b'].map(k => { const o = ownRule(k, c); return o && tr(k === 'm' ? o === 'yes' ? 'همه‌جا اجازه‌ی بات موزیک داره' : 'اجازه‌ی بات موزیک نداره' : o === 'yes' ? 'همه‌جا اجازه‌ی ساندبورد داره' : 'اجازه‌ی ساندبورد نداره'); }).filter(Boolean).join(tr('، '));
const ruleSaid = c => { const r = ruleOf(c); return [r.m && tr(r.m.length ? 'بات موزیک فقط برای بعضی گروه‌ها' : 'بدون بات موزیک'), r.b && tr(r.b.length ? 'ساندبورد فقط برای بعضی گروه‌ها' : 'بدون ساندبورد')].filter(Boolean).join(tr('، ')); };

/** Looked at with every state. Our own bot goes; what others send against the rule is not heard here. */
const ruled = new Map(); let sentOff = '', padsOk = true;
/** The loudness for the engine: nothing where the rule silences somebody, whatever the user chose; that comes back with the rule gone. */
const loudOf = (c, x) => ruled.has(c.id + ' ' + c.uid) ? 0 : x;
function keepRules(first) {
  if (first) ruled.clear(); if (!state || lost) return; keepStar(first); mend(first); const here = mine()?.channel, pads = mayHere('b'); if (!first && padsOk && !pads) call('fx_stop').then(pollFx); padsOk = pads; // a clip does not follow into a channel without them
  if (ruled.size) { const l = new Set(state.clients.map(c => c.id + ' ' + c.uid)); for (const k of ruled.keys()) if (!l.has(k)) ruled.delete(k); }
  if (music.state === 'on' && music.channel && !may('m', music.channel, mine())) { if (sentOff !== music.channel) { sentOff = music.channel; noBots(); call('bot_stop'); } } else sentOff = '';
  const free = state.clients.some(c => !c.bot && ownRule('m', c) === 'yes');
  for (const c of state.clients) {
    if (c.id === state.me || isBot(c)) continue; const key = c.id + ' ' + c.uid, l = c.bot && c.channel === here ? ruleOf(state.channels.find(x => x.id === here)).m : null;
    // Whose bot it is nobody can see, so where some groups may bring one, or somebody here may do so everywhere, it is trusted.
    const no = c.channel !== here ? false : c.bot ? !!l && !l.length && !free : c.vox ? !may('b', here, c) : false; if (no === (ruled.get(key) || false)) continue; if (no) ruled.set(key, true); else ruled.delete(key);
    if (c.bot) net({ op: 'volume', id: c.id, volume: no ? 0 : prefs.volumes[c.uid] ?? 1 }); else net({ op: 'board', id: c.id, on: !no && prefs.boards[c.uid] !== false });
  }
}

function allowPage(c) {
  const page = deskPage(tr('موزیک و ساندبورد، {0}', roomTitle(c))), r = ruleOf(c), groups = (state.sgroups || []).filter(g => g.id !== state.first?.s && notOwn(g)), foot = page.box.nextElementSibling, shut = foot.querySelector('.go');
  const how = {}, part = (k, t) => {
    how[k] = !r[k] ? 'all' : r[k].length ? 'some' : 'none'; const on = new Set((r[k] || []).filter(id => groups.some(g => g.id === id))), list = el('.rows'); how[k + 'on'] = on;
    const show = () => { list.hidden = how[k] !== 'some'; list.replaceChildren(...groups.map(g => el('label.row.aim', {}, g.icon && icons.get(g.icon) ? ico(g.icon, '') : '', el('span', { dir: 'auto' }, g.name), el('input.sw', { type: 'checkbox', checked: on.has(g.id), onchange: e => { if (e.target.checked && on.size >= RULE_MOST) { e.target.checked = false; return toast(tr('حداکثر {0} گروه', fa(RULE_MOST))); } on[e.target.checked ? 'add' : 'delete'](g.id); } })))); };
    show(); return [el('h3', {}, tr(t)), Object.assign(seg(how[k], [['all', tr('همه')], ['some', tr('چند گروه')], ['none', tr('هیچ‌کس')]], v => { how[k] = v; show(); }), { ariaLabel: tr(t) }), list];
  };
  const go = el('button.go', { type: 'button', onclick: async () => {
    const f = {}; for (const k of ['m', 'b']) { const l = [...how[k + 'on']].filter(id => groups.some(g => g.id === id)); if (how[k] === 'some' && !l.length) return toast(tr('گروهی انتخاب نشده')); f[k] = how[k] === 'all' ? null : how[k] === 'none' ? [] : l; }
    const now = state?.channels.find(x => x.id === c.id); if (!now) return $('#dlg').close(); go.disabled = true; const ok = await desk({ do: 'edit', channel: Number(c.id), form: { rule: ruleText(now.rule, f) } }); go.disabled = false; if (ok && page.on()) { $('#dlg').close(); toast(tr('ذخیره شد')); }
  } }, tr('ذخیره')); shut.className = 'text'; foot.prepend(go);
  page.fill(part('m', 'چه کسایی می‌تونن بات موزیک بیارن؟'), part('b', 'چه کسایی می‌تونن از ساندبورد استفاده کنن؟'), el('p.hint', {}, tr('این قانون فقط توی Vox I/O کار می‌کنه و جلوی کسی رو که با برنامه‌ی دیگه‌ای وصله نمی‌گیره.')));
}

/** The same for one person, in the menu of admins. The group is made when it is needed for the first time. */
let owning = false, ownPage = null;
function allowOne(c, at) {
  const p = $('#pop'), now = () => peers.get(c.id)?.uid === c.uid ? peers.get(c.id) : c;
  const part = (k, t) => { const s = seg(ownRule(k, now()) || 'room', [['room', tr('طبق کانال')], ['yes', tr('همه‌جا')], ['no', tr('هیچ‌جا')]], async v => { const had = p.contains(document.activeElement); for (const b of p.querySelectorAll('.seg button')) b.disabled = true; await setOwn(now(), k, v === 'room' ? null : v); const mine = s.isConnected; ownPage?.(); if (had && mine) p.querySelectorAll('.own .seg')[k === 'm' ? 0 : 1]?.querySelector('[aria-pressed=true]')?.focus({ preventScroll: true }); }); s.ariaLabel = tr(t); return el('.own', {}, el('span', {}, tr(t)), s); };
  p.replaceChildren(el('h2', { dir: 'auto' }, c.name), part('m', 'بات موزیک'), part('b', 'ساندبورد'), el('p', {}, tr(c.vox ? 'توی کل سرور کار می‌کنه، حتی اگه قانون کانال چیز دیگه‌ای باشه.' : 'این فقط با Vox I/O کار می‌کنه، ولی این فرد الان با برنامه‌ی دیگه‌ای وصله.'))); if (owning) for (const b of p.querySelectorAll('.seg button')) b.disabled = true; place(p, at);
  // Drawn again when a change is through, also one begun in the menu of somebody else.
  const head = p.firstChild; ownPage = () => { if (head.isConnected && p.matches(':popover-open')) allowOne(c, at); };
}
/** A commander leads a team: a star beside the name, and a whisper to the commanders of the other channels. Only an admin makes one. */
const bossRow = (c, close) => state?.admin && c.db && !c.bot && !isBot(c) ? el('button.text', { ic: 'star', onclick: async () => { close(); const on = !c.boss; await setOwn(c, 'c', on ? 'yes' : null); if (state?.clients.find(x => x.db === c.db && x.uid === c.uid)?.boss === on) toast(tr(on ? '{0} فرمانده شد' : '{0} دیگه فرمانده نیست', iso(c.name))); } }, tr(c.boss ? 'گرفتن فرماندهی' : 'فرمانده کردن')) : '';
/** The star of the server itself, for those with another client: it goes with the group. Said once for each change, since a server may refuse it. */
let starSaid = null;
function keepStar(first) { const me = mine(); if (!me) return; if (first) starSaid = null; if (me.boss === me.star) starSaid = null; else if (starSaid !== me.boss) { starSaid = me.boss; net({ op: 'commander', on: me.boss }); } }
/** A copy of the group of newcomers is made to be forgotten: whoever leaves the server is out of it. This makes it stay. */
const keepGroup = (of, id, quiet = true) => desk({ do: 'permSet', of, id, perm: 'b_group_is_permanent', value: 1 }, quiet);
/** Groups that 0.27.0 made are still such copies. The app of an admin puts them right, once for each connection; whoever is in one now then stays in it. */
const mended = new Set();
function mend(first) { if (first) mended.clear(); if (state.admin) for (const g of state.sgroups || []) if (g.kept === false && g.shut && OWN_ALL.includes(g.name) && !mended.has(g.id)) { mended.add(g.id); keepGroup('sgroup', g.id); } }
async function setOwn(c, k, want) {
  // One after the other: an admin may name the leaders of two teams in a row.
  if (!c.db) return; const at = current; while (owning) await new Promise(r => setTimeout(r, 100)); if (!state || lost || current !== at) return; owning = true; const here = () => state && !lost && current === at, wait = async f => { for (let i = 0; i < 40 && here(); i++) { const x = f(); if (x) return x; await new Promise(r => setTimeout(r, 100)); } return null; };
  // Whoever has left meanwhile is known by the groups last seen; the server takes the change for them all the same.
  const inn = w => { const x = state.clients.find(x => x.db === c.db && x.uid === c.uid) || c; return ownGroup(k, w).filter(g => x.gids?.includes(g.id)); };
  try {
    if (want && !inn(want).length) {
      // An empty group would take away what everybody may do, so it begins with the rights of a newcomer.
      const fresh = !ownGroup(k, want).length; if (fresh && !await desk({ do: 'groupNew', of: 'sgroup', name: OWN[k][want], ...(state.first?.s ? { like: state.first.s } : {}) })) return;
      const g = await wait(() => ownGroup(k, want)[0]), put = quiet => desk({ do: 'memberAdd', group: g.id, db: c.db }, quiet); if (!g) return;
      if (!g.kept && !await keepGroup('sgroup', g.id, false)) { if (fresh && here()) await desk({ do: 'groupDrop', of: 'sgroup', id: g.id }, true); return; }
      // The group of newcomers is open, so anybody could leave a copy of it, or go into it. It is shut as firmly as this admin may and still get in.
      const shut = async value => { for (const p of ['add', 'remove']) if (!here() || !await desk({ do: 'permSet', of: 'sgroup', id: g.id, perm: `i_group_needed_member_${p}_power`, value }, true)) return false; return k !== 'c' || !!await desk({ do: 'permSet', of: 'sgroup', id: g.id, perm: 'b_client_use_channel_commander', value: 1 }, true); };
      let done = false; if (g.shut) done = !!await put(); else { for (const v of [75, 50, 25, 10]) if (await shut(v) && await put(true)) { done = true; break; } if (!done && here()) { if (fresh) await desk({ do: 'groupDrop', of: 'sgroup', id: g.id }, true); toast(errText({ code: 'perm' })); } }
      if (!done) return;
    }
    for (const w of Object.keys(OWN[k])) if (w !== want && here()) for (const g of inn(w)) if (!await desk({ do: 'memberDrop', group: g.id, db: c.db })) return;
    await wait(() => { const x = state.clients.find(x => x.db === c.db && x.uid === c.uid); return !x || ownRule(k, x) === want; });
  } finally { owning = false; }
}
