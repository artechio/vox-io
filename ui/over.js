'use strict';
/* The overlay: what it shows, where it stands, and its settings. The window itself is `overlay.html` and `src-tauri/src/overlay.rs`. */
const OVER = { on: false, when: 'game', who: 'talk', x: 0, y: .5, size: 1, alpha: 1, back: .55, max: 8, show: 'both', self: true, come: false, chat: false };
const ROW = 34, LINES = 3, STAY = 7000; let overShown = false, overBusy = false, overAgain = false, overSig = ''; let overLines = [], overSync = () => {};

/** Something happened: a line that stays for a few seconds. */
function overSay(kind, icon, name, text) {
  if (!prefs.over.on || !prefs.over[kind]) return;
  overLines.push({ icon: I[icon] || null, name, text: brief(text).replace(/\s+/g, ' ').slice(0, 140), until: Date.now() + STAY }); overLines = overLines.slice(-LINES); overlay();
}
function overView(o) {
  const here = mine()?.channel, who = c => ({ id: c.id, name: c.name, hue: hash(c.uid || c.name) % 360, face: faceOf(c), me: c.id === state.me, mic: c.mic, ears: c.ears });
  let people = (state?.clients || []).filter(c => (c.channel === here || whispering.has(c.id)) && !isBot(c) && (o.self || c.id !== state.me)).map(who), lines = overLines.filter(l => l.until > Date.now());
  if (overShown) {
    // The settings are open: something to look at, also when nobody is there.
    const names = lang === 'fa' ? ['آرمان', 'نیلوفر', 'کیان', 'سارا'] : ['Arman', 'Niloofar', 'Kian', 'Sara'];
    people = names.map((name, i) => ({ id: -1 - i, name, hue: hash(name) % 360, me: false, mic: i !== 3, ears: true, demo: [.18, .05, 0, 0][i] })).slice(0, o.max); const until = Date.now() + 9e8; lines = [];
    if (o.come) lines.push({ icon: I.come, name: '', text: tr('{0} اومد', iso(names[2])), until }); if (o.chat) lines.push({ icon: I.chat, name: names[0], text: tr('بیا دیگه'), until });
  }
  const theme = THEMES[prefs.theme], hot = logoInk(); // black or white on it, whichever is easier to read
  const lum = [1, 3, 5].map(i => parseInt(hot.slice(i, i + 2), 16)), ink = lum[0] * .3 + lum[1] * .59 + lum[2] * .11 > 120 ? '#04110c' : '#fff';
  return { lang, people, lines, lost: lost && !overShown ? { icon: I.plug, text: tr('اتصال قطع شد؛ دوباره وصل می‌شه') } : null, who: o.who, max: o.max, names: o.show !== 'face', faces: o.show !== 'name', x: o.x, y: o.y, size: o.size, alpha: o.alpha, back: o.back, hot: theme ? hot : '#00c49a', ink, preview: overShown, more: tr('{0} نفر دیگه', '{0}'), icons: { mic: [...I.mic, I.off], ear: [...I.ear, I.off] } };
}
/** One call at a time, the newest state last: a slider sends faster than a window moves. */
async function overlay() {
  if (!prefs?.over) return; if (overBusy) { overAgain = true; return; }
  const o = prefs.over, up = o.on && (state || overShown), rows = o.max + 1, lines = (o.come || o.chat ? LINES * 44 + 8 : 0) + (lost ? 44 : 0);
  const place = up ? { w: (o.show === 'face' ? (lines ? 240 : 90) : 240) * o.size, h: (rows * ROW + 16 + (lines || 0)) * o.size, x: o.x, y: o.y, always: o.when === 'always', preview: overShown } : null;
  const view = up ? overView(o) : {}, sig = JSON.stringify([place, view]); if (sig === overSig) return;
  overBusy = true; overSig = sig; try { await call('overlay_set', { place, view }); } catch { overSig = ''; } overBusy = false;
  if (overAgain) { overAgain = false; overlay(); }
}
function overToggle() { const o = prefs.over; o.on = !o.on; save(); overlay(); overSync(); toast(o.on ? tr('نمایش روی بازی روشن شد') : tr('نمایش روی بازی خاموش شد')); }

/** A small screen: the box on it is the overlay, and can be dragged or moved with the arrow keys. */
function overScreen(o, moved) {
  const box = el('button.obox', { type: 'button', ariaLabel: tr('جای نمایش روی بازی. با موس بکشش یا با کلیدهای جهت جابه‌جاش کن') }, el('i'), el('i'), el('i')), scr = el('.oscr', { dir: 'ltr' }, box);
  const put = (x, y) => { [o.x, o.y] = [x, y].map(v => Math.min(1, Math.max(0, v))); box.style.left = `calc((100% - var(--w)) * ${o.x})`; box.style.top = `calc((100% - var(--h)) * ${o.y})`; box.classList.toggle('right', o.x > .6); moved(); };
  const snap = v => [0, .5, 1].find(s => Math.abs(s - v) < .05) ?? v;
  box.onpointerdown = e => {
    e.preventDefault(); box.focus(); box.setPointerCapture(e.pointerId); const s = scr.getBoundingClientRect(), b = box.getBoundingClientRect(), dx = e.clientX - b.left, dy = e.clientY - b.top;
    box.onpointermove = m => put(snap((m.clientX - dx - s.left) / (s.width - b.width)), snap((m.clientY - dy - s.top) / (s.height - b.height)));
    box.onpointerup = box.onpointercancel = () => { box.onpointermove = null; };
  };
  box.onkeydown = e => { const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (!d) return; e.preventDefault(); put(o.x + d[0] * .05, o.y + d[1] * .05); };
  const size = () => { box.style.setProperty('--w', 13 * o.size + '%'); box.style.setProperty('--h', Math.min(90, 26 * o.size) + '%'); }; size(); put(o.x, o.y); scr.size = size; return scr;
}
function overTab(own) {
  const o = prefs.over, go = () => { save(); overlay(); }, sw = k => own(o, k, go), scr = overScreen(o, go);
  const range = (k, min, max, step, show = v => pct(Math.round(v * 100))) => { const out = el('output', {}, show(o[k])); return el('.row', {}, el('input', { type: 'range', min, max, step, value: o[k], oninput: e => { o[k] = +e.target.value; out.textContent = show(o[k]); scr.size(); go(); } }), out); };
  const line = (t, c) => el('.f', {}, el('span', {}, t), c); // no label: a click on the words would press the first button
  const pick = (k, opts) => seg(o[k], opts, v => { o[k] = v; go(); });
  const all = el('.oall', { inert: !o.on }, group(tr('جایگاه'), scr, el('p.hint', {}, tr('مربع رو بکش و جایی بذار که مزاحم بازی نباشه.'))));
  const more = el('.oall', { inert: !o.on }, group(tr('شکل ظاهری'), field(tr('اندازه'), range('size', .7, 1.8, .05)), field(tr('پررنگی'), range('alpha', .2, 1, .05)), field(tr('پس‌زمینه'), range('back', 0, 1, .05)), field(tr('حداکثر تعداد افراد'), range('max', 1, 16, 1, fa)), line(tr('نمایش هر نفر'), pick('show', [['both', tr('هر دو')], ['name', tr('اسم')], ['face', tr('حرف اول')]]))),
    group(tr('چیزهایی که نشون می‌ده'), line(tr('چه کسایی'), pick('who', [['talk', tr('کسایی که حرف می‌زنن')], ['all', tr('همه‌ی کانال')]])), field(tr('نمایش خودم'), sw('self')), field(tr('اومدن و رفتن'), sw('come')), field(tr('چت کانال'), sw('chat'))));
  const on = own(o, 'on', () => { overSync(); go(); }); overSync = () => { on.checked = o.on; all.inert = more.inert = !o.on; };
  return [[group(tr('نمایش روی بازی'), field(tr('روشن'), on), line(tr('زمان نمایش'), pick('when', [['game', tr('فقط توی بازی')], ['always', tr('همیشه')]])), line(tr('کلید روشن و خاموش کردن'), keyBtn('over')),
    el('p.hint', {}, tr('کلیک‌ها از این نمایش رد می‌شن و چیزی وارد خود بازی نمی‌شه. اگه بازی روی Fullscreen بود و نمایش رو ندیدی، بازی رو بذار روی Borderless.'))), all], [more]];
}
