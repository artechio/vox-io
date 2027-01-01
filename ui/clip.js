'use strict';
/* A clip of the talk: the last half minute of the channel, cut and put on the soundboard.
   Nobody is recorded in secret: the channel reads it in the chat, and where that line does not get through there is no clip. */
const talksLeft = [], telling = new Map(); let cutting = false, clipBusy = false;
const clipTold = (no, ok) => telling.get(no)?.(ok);
/** Did the channel get the line? */
const tellClip = () => new Promise(res => { const no = ++sayNo, end = ok => { clearTimeout(t); telling.delete(no); res(ok); }, t = setTimeout(end, 8000, false); telling.set(no, end); net({ op: 'say', target: 'channel', id: 0, text: '\u{1F3AC} ' + tr('از حرف‌های همین الان کانال یه کلیپ برداشتم'), no }); });
async function clipTalk() {
  if (!state || clipBusy) return; clipBusy = true;
  try {
    const t = await call('talk_take').catch(() => null); if (!t) return toast(tr('هنوز کسی چیزی نگفته')); const drop = o => call('talk_drop', { id: o.id });
    if (!state || lost || !await tellClip()) { drop(t); return toast(tr('کلیپ برداشته نشد، چون پیامش به کانال نرسید')); }
    t.at = new Date(); talksLeft.push(t); if (talksLeft.length > 5) talksLeft.splice(cutting ? 1 : 0, 1).forEach(drop);
  } finally { clipBusy = false; }
  // In the middle of a game nothing may open: a sound says that it is kept, and the window waits.
  if (small || !document.hasFocus()) { call('chirp', { up: true }); toast(tr('کلیپ آماده‌ست؛ هر وقت برگشتی، ببرش')); } cutNext();
}
/** One after the other, when the user is here and nothing else is open. A window that something else closed comes back. */
async function cutNext() {
  if (cutting) return; cutting = true; const rest = ms => new Promise(r => setTimeout(r, ms));
  try { while (talksLeft.length) { while (small || !document.hasFocus() || document.querySelector('dialog[open]')) await rest(300); const t = talksLeft[0]; if (await cutTalk(t)) { talksLeft.splice(talksLeft.indexOf(t), 1); call('talk_drop', { id: t.id }); } await rest(0); } } finally { cutting = false; }
}
function cutTalk(t) {
  const d = $('#dlg'), LEAST = Math.min(.5, t.secs); let from = Math.max(0, t.secs - 10), to = t.secs, timer = 0, run = 0, asking = false, done = false;
  const end = (label, set) => el('input', { type: 'range', min: 0, max: t.secs, step: .1, ariaLabel: label, oninput: e => { set(+e.target.value); draw(); } });
  const a = end(tr('شروع کلیپ'), v => { from = Math.min(v, to - LEAST); }), z = end(tr('پایان کلیپ'), v => { to = Math.max(v, from + LEAST); });
  const wave = el('.vwave', { ariaHidden: 'true' }, t.bars.map(v => { const i = el('i'); i.style.setProperty('--v', v); return i; })), bars = [...wave.children], time = el('time'), frame = el('.cutwin', { ariaHidden: 'true' });
  const play = el('button.vbtn', { type: 'button', onclick: () => timer ? still() : hear() }), box = el('.cutbox', { dir: 'ltr' }, a, z, wave, frame);
  const name = el('input', { maxLength: 60, dir: 'auto', value: tr('کلیپ {0}', t.at.toLocaleTimeString(prefs.lang === 'fa' ? 'fa-IR' : 'en-GB', { hour: '2-digit', minute: '2-digit' })) }), group = el('select', {}, groups().filter(k => k !== 'own').map(k => el('option', { value: k, selected: k === 'mine' }, kindName(k))));
  const len = n => tr('{0} ثانیه', fa((Math.round(n * 10) / 10).toFixed(1).replace(/\.0$/, '')));
  const sign = () => { play.replaceChildren(svg(timer ? I.pause : I.play)); play.ariaLabel = play.title = tr(timer ? 'توقف' : 'گوش بده'); };
  const quiet = () => { clearInterval(timer); timer = 0; bars.forEach(b => b.classList.remove('now')); sign(); }, still = () => { run++; if (timer) { quiet(); call('talk_hush'); } };
  function draw() {
    still(); a.value = from; z.value = to; a.ariaValueText = len(from); z.ariaValueText = len(to); time.textContent = len(to - from); frame.style.left = from / t.secs * 100 + '%'; frame.style.right = 100 - to / t.secs * 100 + '%';
    bars.forEach((b, i) => { const m = (i + .5) / bars.length * t.secs; b.className = m >= from && m <= to ? 'in' : ''; });
  }
  async function hear() {
    if (asking) return; asking = true; const no = ++run, [f, e] = [from, to], ok = await call('talk_play', { id: t.id, from: f, to: e }).catch(() => false); asking = false; if (!ok) return; if (no !== run) { if (!timer) call('talk_hush'); return; } const t0 = performance.now();
    timer = setInterval(() => { const m = f + (performance.now() - t0) / 1000; if (m >= e) return quiet(); bars.forEach((b, i) => b.classList.toggle('now', (i + .5) / bars.length * t.secs <= m && b.className.includes('in'))); }, 60); sign();
  }
  // Pressed anywhere on the picture, the nearer end comes there and follows.
  box.onpointerdown = e => {
    if (e.button) return; e.preventDefault(); const r = box.getBoundingClientRect(), at = x => Math.max(0, Math.min(1, (x - r.left) / r.width)) * t.secs, left = Math.abs(at(e.clientX) - from) <= Math.abs(at(e.clientX) - to);
    const go = x => { if (left) from = Math.min(at(x), to - LEAST); else to = Math.max(at(x), from + LEAST); draw(); }; (left ? a : z).focus(); box.setPointerCapture(e.pointerId); go(e.clientX); box.onpointermove = v => go(v.clientX); box.onpointerup = box.onpointercancel = () => { box.onpointermove = null; };
  };
  const save_ = async e => {
    e.preventDefault(); const b = d.querySelector('.go'); b.disabled = true; still(); let path; try { path = await call('talk_keep', { id: t.id, from, to }); } catch { b.disabled = false; return toast(tr('کلیپ ذخیره نشد')); }
    const p = { id: crypto.randomUUID(), kind: group.value, name: name.value.trim() || tr('کلیپ'), path, talk: true, volume: .8 }; prefs.pads.push(p); save(); drawPads(); done = true; d.close(); toast(tr('به «{0}» اضافه شد', kindName(p.kind)));
  };
  d.replaceChildren(el('form.talkcut', { onsubmit: save_ }, el('h2', {}, tr('کلیپ از حرف‌ها')), el('.vrec', {}, play, el('div', {}, el('.vsay', {}, el('span', {}, tr('دو سرش رو بکش تا کوتاه بشه')), time), box)),
    el('label.row', {}, el('span', {}, tr('اسم')), name), el('label.row', {}, el('span', {}, tr('دسته')), group), el('p.hint', {}, tr('بقیه با یه پیام توی چت کانال خبردار شدن.')),
    el('.acts', {}, el('button.go', {}, tr('اضافه به ساندبورد')), el('button.text', { type: 'button', onclick: () => { done = true; d.close(); } }, tr('بی‌خیال')))));
  sign(); draw(); return new Promise(r => { const esc = () => { done = true; }; d.onclose = null; d.addEventListener('cancel', esc); d.addEventListener('close', () => { d.removeEventListener('cancel', esc); still(); r(done); }, { once: true }); d.showModal(); play.focus(); });
}
