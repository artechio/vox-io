// The microphone check: talk for a few seconds, then see what is wrong and put it right with one click. The looking and the changing is in core/src/mic.rs.
let checkOn = 0, micUndo = false; // something in Windows was changed and can be put back
/** Another device was picked: what was found belongs to the old one. */
const dropCheck = () => { checkOn++; $('#check')?.clear(); };
function checkGroup(again) {
  const out = el('.check', { role: 'status' }), row = (kind, text, ...acts) => el('.res' + kind, {}, el('span', { dir: 'auto' }, text), ...acts);
  const btn = (t, f, c = '.text') => el('button' + c, { type: 'button', onclick: f }, t), win = () => btn(tr('تنظیمات ویندوز'), () => call('mic_windows'));
  const start = btn(tr('چکش کن'), run);
  const back = btn(tr('برگردون'), async () => { checkOn++; back.disabled = true; let ok = false; try { ok = await call('mic_undo'); } catch {} back.disabled = false; if (ok) { micUndo = false; back.hidden = true; } out.replaceChildren(ok ? row('.good', tr('مثل قبل شد')) : row('.bad', tr('نشد؛ از تنظیمات ویندوز درستش کن'), win())); }); back.hidden = !micUndo;
  // The answer to a click takes the place of what was wrong.
  const fix = (t, done, f) => { const b = btn(t, async () => { b.disabled = true; let ok = false; try { ok = await f(); } catch {} if (!b.isConnected) return; b.closest('.res').replaceWith(ok ? done() : row('.bad', tr('نشد؛ از تنظیمات ویندوز درستش کن'), win())); }); return b; };
  const inWindows = (r, t, said) => fix(t, () => row('.good', said), async () => { const ok = await call('mic_fix', { id: r.id, state: r.state, peak: r.peak }); if (ok) { micUndo = true; back.hidden = false; } return ok; });
  function show(r) {
    const a = prefs.audio, list = [];
    if (r.state === 'muted') list.push(row('.bad', tr('میکروفونت توی ویندوز بسته‌ست'), inWindows(r, tr('بازش کن'), tr('باز شد؛ یه بار دیگه چکش کن'))));
    if (r.state === 'moved') return out.replaceChildren(row('', tr('میکروفون عوض شد؛ یه بار دیگه چکش کن')));
    if (r.state === 'none') list.push(row('.bad', tr('حرف زدنت رو نشنیدم؛ دوباره حرف بزن یا دستگاه رو عوض کن'), win()));
    if (r.state === 'down') list.push(row('.bad', tr('بلندی میکروفونت توی ویندوز خیلی پایینه'), inWindows(r, tr('زیادش کن'), tr('زیاد شد؛ یه بار دیگه چکش کن'))));
    if (r.state === 'loud') list.push(r.can ? row('.bad', tr('صدات زیادی بلنده و بریده می‌شه'), inWindows(r, tr('کمش کن'), tr('کم شد؛ یه بار دیگه چکش کن'))) : row('.bad', tr('صدات توی خود میکروفون بریده می‌شه؛ دورتر حرف بزن یا پیچ روی میکروفون رو کم کن')));
    if (r.state === 'quiet') list.push(r.can ? row('.bad', tr('صدات خیلی آرومه'), inWindows(r, tr('زیادش کن'), tr('زیاد شد؛ یه بار دیگه چکش کن'))) : row('.bad', tr('صدات خیلی آرومه؛ نزدیک‌تر حرف بزن')));
    if (r.state === 'ok') list.push(row('.good', tr('بلندی صدات خوبه')));
    if (r.better) list.push(row('.bad', tr('داری با میکروفون لپ‌تاپ حرف می‌زنی؛ {0} هم وصله', r.better.name), btn(tr('عوضش کن'), () => { setAudio({ input: r.better.id }); again(); })));
    else if (r.inside) list.push(row('', tr('میکروفون لپ‌تاپ دوره؛ هدفون میکروفون‌دار خیلی بهتره')));
    if (r.phone) list.push(row('', tr('میکروفون بلوتوث صدات رو مثل تلفن می‌کنه؛ سیمی بهتره')));
    if (!['none', 'muted', 'down'].includes(r.state)) {
      if (!a.studio) list.push(row('', tr('صدای استودیویی خاموشه'), fix(tr('روشنش کن'), () => row('.good', tr('صدای استودیویی روشن شد')), async () => { setAudio({ studio: true }); const s = $('#studioSw'); if (s) s.checked = true; return true; })));
      if (r.effects) list.push(row('', tr('اگه صدات خفه‌ست: ویندوز، میکروفونت، Audio enhancements رو بذار روی Off'), win()));
    }
    out.replaceChildren(...list); g.scrollIntoView({ block: 'nearest' });
  }
  async function run() {
    const me = ++checkOn; start.disabled = true; let n = 6; const t = el('b'), tick = () => { t.textContent = fa(n); }; tick();
    out.replaceChildren(el('.res', {}, el('span', {}, tr('عادی حرف بزن…')), t));
    const clock = setInterval(() => { n = Math.max(1, n - 1); tick(); }, 1000); let r;
    try { r = await call('mic_check'); } catch { r = { state: 'none' }; }
    clearInterval(clock); start.disabled = false; if (me === checkOn && out.isConnected) { start.textContent = tr('دوباره'); show(r); }
  }
  const g = group(tr('چک میکروفون'), el('p.hint', {}, tr('شش ثانیه عادی حرف بزن. مشکلی باشه می‌گم و درستش می‌کنم.')), out, el('.acts', {}, start, back)); g.id = 'check'; g.run = run; g.clear = () => out.replaceChildren(); return g;
}
/** From the strip, when the microphone is too loud. */
async function openCheck() { cfgTab = 'sound'; await openSettings(); const g = $('#check'); g.run(); g.scrollIntoView({ block: 'nearest' }); }
