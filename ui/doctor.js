'use strict';
/* "Nobody hears me": follows the voice from the microphone to the server and names the first thing that stops it, with one button that mends it. The listening is `trace` in core/src/mic.rs. */
let keysHidden = 0; // when the app last said that a program in front hides the keys
function openDoctor() {
  const d = $('#dlg'); if (d.open) return; $('#pop').hidePopover();
  const out = el('.check', { role: 'status' }), btn = (t, f, c = '.text') => el('button' + c, { type: 'button', onclick: f }, t), row = (k, t, ...b) => el('.res' + k, {}, el('span', { dir: 'auto' }, t), ...b);
  const again = btn(tr('دوباره'), run, '.go'), tell = btn(tr('گزارش باگ'), () => { d.addEventListener('close', () => setTimeout(report), { once: true }); d.close(); }); let turn = 0;
  // The word that this window closed comes late and would answer a question that opens at once.
  const to = (t, f) => btn(t, () => { d.addEventListener('close', () => setTimeout(f), { once: true }); d.close(); }), fix = (t, f) => btn(t, async () => { await f(); run(); });
  const settings = tab => { if ($('#cfg').open) $('#cfg').close(); cfgTab = tab; openSettings(); }, tune = () => to(tr('تنظیم کن'), () => { if ($('#cfg').open) $('#cfg').close(); openCheck(); });
  const windows = () => btn(tr('تنظیمات ویندوز'), () => call('mic_windows')), allow = () => btn(tr('اجازه دادن توی ویندوز'), () => call('mic_allow')), device = () => to(tr('عوضش کن'), () => settings('sound'));
  /** What can be seen without listening. */
  function before() {
    const me = mine();
    if (mic.inOk === false) return row('.bad', tr('میکروفون باز نشد. شاید ویندوز اجازه نداده، یا وصل نیست.'), allow(), device());
    if (muted) return row('.bad', tr('میکروفونت توی Vox I/O بسته‌ست'), fix(tr('بازش کن'), () => setMute(false)));
    if (lost) return row('.bad', tr('اتصال به سرور قطعه'), fix(tr('الان وصل شو'), async () => { net({ op: 'now' }); await new Promise(r => setTimeout(r, 3000)); }));
    if (me?.away != null) return row('.bad', tr('روی «نیستم» هستی؛ تا برنگردی کسی صدات رو نمی‌شنوه'), fix(tr('برگشتم'), async () => { net({ op: 'away', on: false, text: '' }); await new Promise(r => setTimeout(r, 700)); }));
    if (me && !me.granted && Number(state.channels.find(c => c.id === me.channel)?.talkPower || 0) > me.power) return row('.bad', tr('توی این کانال اجازه‌ی حرف زدن نداری'), to(tr('اجازه بخواه'), beg));
    if (prefs.audio.mode === 'ptt' && !prefs.keys.ptt && !latched) return row('.bad', tr('میکروفون با کلید باز می‌شه، ولی هنوز کلیدی انتخاب نکردی'), to(tr('انتخاب کلید'), () => settings('sound')), fix(tr('حالت بدون کلید'), () => setMode('voice')));
  }
  /** The first broken link of what was heard. */
  function found(r) {
    const a = prefs.audio, me = mine(), list = [], good = t => list.push(row('.good', t)), bad = (t, ...b) => { list.push(row('.bad', t, ...b)); return list; };
    const mend = () => fix(tr('درستش کن'), async () => { if (await call('mic_fix', { id: r.id, state: r.state, peak: r.peak })) micUndo = true; else toast(tr('ویندوز اجازه نداد. از تنظیمات خود ویندوز درستش کن')); });
    if (standIn.input) list.push(row('', standText('input')));
    if (r.state === 'moved') return bad(tr('میکروفون عوض شد. یه بار دیگه امتحان کن'));
    if (r.state === 'muted') return bad(tr('میکروفون توی ویندوز بسته‌ست'), r.can ? mend() : windows());
    if (r.state === 'down') return bad(tr('بلندی میکروفون توی ویندوز خیلی کمه'), r.can ? mend() : windows());
    if (r.peak < -75) return bad(tr('از میکروفون هیچ صدایی نمیاد. دکمه‌ی روی هدستت بسته نیست؟'), allow(), device());
    if (r.state === 'none') return bad(tr('حرف زدنت رو نشنیدم؛ دوباره حرف بزن یا دستگاه رو عوض کن'), r.better ? fix(r.better.name, () => setAudio({ input: r.better.id })) : device());
    good(tr('میکروفونت صدات رو می‌گیره'));
    if (a.mode === 'ptt' && r.pressed < 10 && r.aired < 20) return bad(Date.now() - keysHidden < 6e5 ? tr('Vox I/O متوجه کلیدت نشد، چون برنامه‌ای که جلوته با دسترسی مدیر ویندوز بازه') : tr('کلیدت رو نزدی، یا Vox I/O متوجهش نشد'), to(tr('عوض کردن کلید'), () => settings('sound')), fix(tr('حالت بدون کلید'), () => setMode('voice')));
    if (r.aired < 20 && a.only_me && a.mode !== 'ptt') return bad(tr('«فقط صدای خودم» صدات رو نشناخت'), fix(tr('خاموشش کن'), () => { setAudio({ only_me: false }); drawDock(); }));
    if (a.mode === 'voice' && r.aired < r.talk * .4) return bad(tr(r.aired < 20 ? 'صدات به حد حساسیت نمی‌رسه و فرستاده نمی‌شه' : 'بیشتر حرف‌هات فرستاده نمی‌شه؛ حساسیت زیاده'), tune());
    if (!me) { good(tr('از سمت تو همه‌چیز درسته. به یه سرور وصل شو و دوباره امتحان کن.')); return list; }
    if (r.sent < 5) return bad(tr('صدات از برنامه بیرون نمی‌ره'), to(tr('از نو وصل شو'), afresh));
    if (me.mic === false) return bad(tr('سرور هنوز میکروفونت رو بسته می‌بینه'), to(tr('از نو وصل شو'), afresh));
    good(tr('صدات به سرور می‌رسه'));
    if (r.state === 'loud' || r.state === 'quiet') bad(tr(r.state === 'loud' ? 'صدات زیادی بلنده و بریده می‌شه' : 'صدات خیلی آرومه'), tune());
    if (upLoss) bad(tr('صدات ناقص می‌رسه، چون اینترنتت ضعیفه'));
    const others = state.clients.filter(c => c.channel === me.channel && c.id !== me.id && !c.bot && !isBot(c)), shut = others.filter(c => c.ears === false);
    if (!others.length) list.push(row('', tr('توی این کانال جز تو کسی نیست')));
    else if (shut.length) list.push(row('', tr('برای {0} صدای همه قطعه، حتی صدای تو', shut.map(c => iso(c.name)).join(tr('، ')))));
    else if (list.every(x => !x.classList.contains('bad'))) list.push(row('', tr('اگه کسی هنوز صدات رو نمی‌شنوه، مشکل از سمت خودشه: صدای تو رو کم کرده یا هدفون اشتباهی رو انتخاب کرده.')));
    return list;
  }
  async function run() {
    const me = ++turn, here = () => me === turn && d.open; again.disabled = true; let clock;
    const stop = before(); if (stop) { out.replaceChildren(stop); again.disabled = false; return; }
    let n = 5; const t = el('b', {}, fa(n)); out.replaceChildren(el('.res', {}, el('span', {}, tr(prefs.audio.mode === 'ptt' && !latched ? 'کلید حرف زدنت رو نگه دار و حرف بزن…' : 'عادی حرف بزن…')), t)); clock = setInterval(() => { n = Math.max(1, n - 1); t.textContent = fa(n); }, 1000);
    try { const r = await call('mic_trace'); if (here()) out.replaceChildren(...found(r)); } catch { if (here()) out.replaceChildren(row('.bad', tr('نشد؛ یه بار دیگه بزن'))); } finally { clearInterval(clock); if (me === turn) again.disabled = false; }
  }
  d.replaceChildren(el('.doctor', {}, el('h2', {}, tr('صدام نمی‌ره')), el('p.hint', {}, tr('پنج ثانیه حرف بزن تا بگم صدات کجا قطع می‌شه. اگه توی کانالی، بقیه هم می‌شنون.')), out, el('.acts', {}, again, tell, btn(tr('بستن'), () => d.close()))));
  d.onclose = () => { if (!d.open) turn++; }; d.showModal(); run(); // the word of the one before may come late
}
/** Leaves and comes back, as one would do by hand; the engine says goodbye by itself. */
function afresh() { if (current) join(current); }
