// One click for the best sound: silence, then talking, then everything is set by what was heard. The listening is in core/src/mic.rs, the choosing in core/src/tune.rs.
let checkOn = 0, micUndo = false, checkWas = null, tuned = null; // micUndo: something in Windows was changed. checkWas: the settings before the first run. tuned: what was found last
/** Another device was picked: what was found belongs to the old one. */
const dropCheck = () => { checkOn++; tuned = null; $('#check')?.clear(); };
const TUNED = { studio: true, agc: true, echo: true };
function checkGroup(redraw, hush) {
  const out = el('.check', { role: 'status' }), row = (kind, text, ...acts) => el('.res' + kind, {}, el('span', { dir: 'auto' }, text), ...acts);
  const btn = (t, f, c = '.text') => el('button' + c, { type: 'button', onclick: f }, t), win = () => btn(tr('تنظیمات ویندوز'), () => call('mic_windows'));
  const start = btn(tr('تنظیم کن'), () => run(), '.go');
  const doctor = btn(tr('صدام نمی‌ره'), () => openDoctor()); // not while this one records: there is one recording only
  const back = btn(tr('برگردون'), async () => {
    checkOn++; back.disabled = true; let ok = true; if (micUndo) { try { ok = await call('mic_undo'); } catch { ok = false; } } back.disabled = false; if (ok) micUndo = false;
    const old = checkWas; tuned = checkWas = null; if (old) { setAudio(old); drawDock(); } if (out.isConnected) redraw(); $('#check')?.say(ok ? row('.good', tr('مثل قبل شد')) : row('.bad', tr('ویندوز اجازه نداد. از تنظیمات خود ویندوز درستش کن'), win()));
  });
  const play = (t, now) => { const b = btn(t, async () => { b.disabled = true; try { if (!await call('mic_play', { now })) toast(tr('چیزی برای پخش نیست')); } catch {} b.disabled = false; }); return b; };
  const DONE = { muted: 'میکروفون توی ویندوز باز شد', down: 'میکروفون توی ویندوز بلندتر شد', quiet: 'میکروفون توی ویندوز بلندتر شد', loud: 'میکروفون توی ویندوز آروم‌تر شد' };
  const NAMES = { noise: { strong: 'حذف نویز: قوی', normal: 'حذف نویز: معمولی' }, mode: { voice: 'باز شدن میکروفون: وقتی حرف می‌زنم', open: 'باز شدن میکروفون: همیشه' }, studio: 'صدای استودیویی روشن شد', agc: 'یکسان کردن بلندی روشن شد', echo: 'حذف اکو روشن شد' };
  function show({ r, choice, old = {}, done = [], failed }) {
    const list = [], good = t => list.push(row('.good', t)), bad = (t, ...x) => list.push(row('.bad', t, ...x));
    for (const s of new Set(done.map(s => DONE[s]))) good(tr(s));
    if (failed) bad(tr('ویندوز اجازه نداد. از تنظیمات خود ویندوز درستش کن'), win());
    if (r.state === 'moved') bad(tr('میکروفون عوض شد. یه بار دیگه امتحان کن'));
    if (r.state === 'none') bad(tr('حرف زدنت رو نشنیدم؛ دوباره حرف بزن یا دستگاه رو عوض کن'), win());
    if (r.state === 'talked') bad(tr('موقع سکوت یکی حرف زد. یه بار دیگه امتحان کن'));
    if (r.state === 'loud' && !failed) bad(tr('صدات توی خود میکروفون بریده می‌شه؛ دورتر حرف بزن یا پیچ روی میکروفون رو کم کن'));
    if (r.state === 'quiet' && !failed) bad(tr('صدات خیلی آرومه؛ نزدیک‌تر حرف بزن'));
    if (choice) {
      if (choice.was > .03 && choice.lost < choice.was / 2) good(tr('{0} از حرف‌هات قطع می‌شد؛ درست شد', pct(Math.round(choice.was * 100))));
      else if ('threshold' in old) good(tr('حساسیت با صدای خودت تنظیم شد'));
      const set = Object.entries(NAMES).filter(([k]) => k in old).map(([k, n]) => tr(typeof n === 'string' ? n : n[choice[k]])); if (set.length) good(set.join(' · '));
      if (!list.length) good(tr('همه‌چیز از قبل خوب بود'));
      list.push(row('', tr('صدات رو بشنو'), play(tr('قبل'), false), play(tr('بعد'), true)));
    }
    if (r.better) bad(tr('داری با میکروفون لپ‌تاپ حرف می‌زنی؛ {0} هم وصله', r.better.name), btn(tr('عوضش کن'), () => { setAudio({ input: r.better.id }); redraw(); $('#check').run(true); }));
    else if (r.inside) list.push(row('', tr('میکروفون لپ‌تاپ ازت دوره؛ با هدفون میکروفون‌دار صدات خیلی بهتر می‌شه')));
    if (r.phone) list.push(row('', tr('با میکروفون بلوتوث صدات مثل صدای پشت تلفن می‌شه؛ میکروفون سیمی بهتره')));
    if (choice && r.effects) list.push(row('', tr('اگه صدات خفه‌ست، توی تنظیمات صدای ویندوز میکروفونت رو باز کن و Audio enhancements رو بذار روی Off'), win()));
    out.replaceChildren(...list); g.hold();
  }
  const plan = () => turns([[3, '{0} ثانیه سکوت'], [7, '{0} ثانیه حرف زدن']]), first = () => { out.replaceChildren(el('.turn', {}, plan())); };
  /** `lead`: it was not started here, so there is a moment to read what comes. */
  async function run(lead) {
    const me = ++checkOn, here = () => me === checkOn && out.isConnected; hush(); start.disabled = doctor.disabled = true; back.hidden = true; tuned = null; const a = prefs.audio, done = []; let r = { state: 'none' }, failed = false, clock;
    // Counts down while the promise runs, below it what comes next (`k`: the part that is on); false when the user went elsewhere meanwhile: then nothing is changed any more.
    const step = async (k, text, n, f) => {
      const t = el('b'), tick = () => { t.textContent = n > 0 ? fa(n) : ''; }, p = plan(); tick(); p.at(k); clearInterval(clock); out.replaceChildren(el('.turn', {}, el('div', {}, n ? t : '', el('span', {}, text)), k < 2 ? p : '')); out.firstChild.dataset.k = k; g.hold();
      if (n) clock = setInterval(() => { n = Math.max(1, n - 1); tick(); }, 1000); try { return await f(); } finally { clearInterval(clock); }
    };
    try {
      for (let i = 0; i < 3; i++) {
        if (lead && !i) { await step(-1, tr('آماده باش؛ اول سکوت، بعد حرف زدن'), 3, () => new Promise(r => setTimeout(r, 3000))); if (!here()) return; }
        await inSilence(strict => step(0, tr(i ? 'بلندی میکروفون درست شد. یه بار دیگه، هنوز حرف نزن' : 'هنوز حرف نزن'), 3, () => call('mic_quiet', { strict })), () => step(-1, tr('زود حرف زدی؛ از اول می‌شمارم'), 0, () => {}), here); if (!here()) return;
        r = await step(1, tr('حالا حرف بزن'), 7, () => call('mic_check', { first: !i && !checkWas && !micUndo })); if (!here()) return;
        if (!r.can || !DONE[r.state] || i === 2) break;
        if (!await call('mic_fix', { id: r.id, state: r.state, peak: r.peak })) { failed = true; break; }
        done.push(r.state); micUndo = true; if (!here()) return;
      }
      const found = { r, done, failed };
      if (['loud', 'quiet', 'ok'].includes(r.state)) {
        const c = found.choice = await step(2, tr('داره بهترین تنظیم رو پیدا می‌کنه…'), 0, () => call('mic_tune')); if (!here()) return;
        if (!c) r.state = 'talked';
        else {
          const want = { ...TUNED, noise: c.noise, mode: c.mode, threshold: Math.round(c.threshold) }; found.old = Object.fromEntries(Object.entries(want).filter(([k, v]) => a[k] !== v).map(([k]) => [k, a[k]]));
          if (Object.keys(found.old).length) { checkWas = { ...found.old, ...checkWas }; setAudio(want); drawDock(); }
        }
      }
      tuned = found; redraw();
    } catch { if (here()) out.replaceChildren(row('.bad', tr('نشد؛ یه بار دیگه بزن'))); }
    finally { start.disabled = doctor.disabled = false; back.hidden = !micUndo && !checkWas; }
  }
  const g = group(tr('تنظیم خودکار'), el('p.hint', {}, tr('بزن؛ خودش می‌گه کی ساکت باشی و کی حرف بزنی. برنامه بهترین تنظیم رو برای صدات پیدا می‌کنه. صدای ضبط‌شده جایی ذخیره نمی‌شه.')), out, el('.acts', {}, start, back, doctor));
  g.id = 'check'; g.run = run; g.clear = first; g.say = x => out.replaceChildren(x); g.hold = () => g.isConnected && g.scrollIntoView({ block: 'nearest' });
  back.hidden = !micUndo && !checkWas; if (tuned) { start.textContent = tr('دوباره تنظیم کن'); show(tuned); } else first(); return g;
}
/** From the strip, when the microphone is too loud. */
async function openCheck() { cfgTab = 'sound'; await openSettings(); $('#check').run(true); }
