'use strict';
/* The small player and the icon next to the clock. The window itself is changed by `src-tauri/src/mini.rs`, the icon by `tray.rs`. */
let small = false, miniWho = null, miniSig = '', traySig = '', trayOut = false, moved = 0, atEnd = true, lost = false; // lost: the connection broke and is coming back
const FACES = 8;

/** A dialog needs the big window, whoever opens it. */
{ const open = HTMLDialogElement.prototype.showModal; HTMLDialogElement.prototype.showModal = function () { setMini(false); open.call(this); }; }

async function setMini(on) {
  // Something that waits for an answer stays where it can be answered.
  if (on === small || on && document.querySelector('dialog[open]')) return;
  const box = $('#log'); if (on) atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 60;
  small = on; miniSig = ''; $('#pop').hidePopover?.(); if (on) endWalk();
  body.toggleAttribute('data-mini', on); $('#mini').hidden = !on; if (on) { buildMini(); drawMini(); }
  const o = prefs.mini, was = await call('win_mini', { on, pin: o.pin, at: o.at || null }).catch(() => null);
  if (!on && was) { o.at = was; save(); } if (!on && state && (!prefs.toured || showNext)) setTimeout(arrived, 500);
  if (on) $('#mini .mic').focus({ preventScroll: true }); else { drawTiles(false); drawChat(); if (atEnd) box.scrollTop = box.scrollHeight; }
  wake(400);
}
function buildMini() {
  const b = (cls, d, label, f) => el('button' + cls, { type: 'button', ariaLabel: label, title: label, onclick: f }, svg(d)), o = prefs.mini;
  const pin = b('.pin', I.pin, tr('همیشه رو بمونه'), () => { o.pin = !o.pin; pin.ariaPressed = String(o.pin); save(); call('win_mini', { on: true, pin: o.pin, at: null }); }); pin.ariaPressed = String(o.pin);
  const vol = el('input', { type: 'range', min: 0, max: 2, step: .05, value: prefs.audio.out_gain, ariaLabel: tr('بلندی صدای بقیه'), title: tr('بلندی صدای بقیه'), oninput: () => { const v = $('#vol input'); v.value = vol.value; v.oninput({ target: v }); } });
  $('#mini').replaceChildren(
    el('.mtop', {}, el('b', { dir: 'auto' }), el('span.mn'), pin, b('.big', I.grow, tr('پنجره‌ی کامل'), () => setMini(false)), b('.shut', I.x, tr('بستن'), () => call('win', { act: 'close' }))),
    el('.mnow', {}, el('div', {}, el('b', { dir: 'auto' }), el('small', { dir: 'auto' })), el('canvas', { id: 'miniV', ariaHidden: 'true' })),
    el('.mppl'),
    el('.mctl', {}, b('.mic', I.mic, tr('میکروفون'), () => setMute(!muted)), b('.ears', I.ear, tr('صدای بقیه'), () => setDeaf(!deaf)), vol, el('.mbot', { dir: 'ltr' }, b('.mplay', I.play, tr('پخش'), () => bot({ op: 'toggle' })), b('.mnext', I.next, tr('بعدی'), () => bot({ op: 'next' })))));
}
/** Whoever is on it stays until they are quiet and somebody else talks. */
function miniFollow() {
  const here = mine()?.channel, ppl = state?.clients.filter(c => c.channel === here && !isBot(c)) || [], on = ppl.filter(c => lives(c.id));
  if (!ppl.some(c => c.id === miniWho)) miniWho = null;
  // Others come before yourself, and a microphone that is always open says nothing about you.
  const others = on.filter(c => c.id !== state.me), from = others.length ? others : prefs.audio.mode === 'open' ? [] : on;
  if (!from.some(c => c.id === miniWho)) miniWho = from.length ? from.reduce((a, c) => loud(c.id) > loud(a.id) ? c : a).id : miniWho === state?.me ? null : miniWho;
  return { ppl, on: from };
}
function drawMini() {
  drawTray(); if (!small || !$('#miniV')) return;
  const { ppl, on } = miniFollow(), ch = state?.channels.find(c => c.id === mine()?.channel), who = ppl.find(c => c.id === miniWho), m = music, song = m.state === 'on' && m.cur != null && m.playing ? m.queue[m.cur] : '', live = on.length > 0 && !lost, deafMic = mic.inOk === false;
  const barred = ($('#dock').dataset.s === 'no' || deafMic) && !muted ? $('#micText .led')?.textContent : '';
  const main = lost ? tr('اتصال قطع شد') : !state ? tr($('#goBtn').disabled ? 'داره وصل می‌شه…' : 'وصل نیستی') : live ? who.name : song || tr('کسی حرف نمی‌زنه'), sub = lost ? tr('داره وصل می‌شه…') : !state ? ($('#goBtn').disabled ? '' : $('#helloMsg').textContent) : barred || (live ? on.filter(c => c !== who).map(c => c.name).join(lang === 'fa' ? '، ' : ', ') || song : '');
  const sig = JSON.stringify([lang, prefs.theme, !!state, ch?.name, main, sub, live, lost, deafMic, muted, deaf, mic.tx, m.state, m.playing, ppl.map(c => [c.id, c.name, c.uid, c.mic, c.ears, lives(c.id), faceMark(c)])]);
  if (sig === miniSig) return; miniSig = sig;
  const q = s => $('#mini ' + s), icon = (s, d, off, label) => { const b = q(s), is = String(d); if (b.dataset.i !== is) { b.dataset.i = is; b.replaceChildren(svg(d)); } b.classList.toggle('no', off); if (label) b.title = b.ariaLabel = label; };
  q('.mtop b').textContent = ch?.name || 'Vox I/O'; q('.mn').textContent = state ? fa(ppl.length) : ''; q('.mn').title = state ? tr('{0} نفر', fa(ppl.length)) : '';
  q('.mnow b').textContent = main; q('.mnow small').textContent = sub; q('.mnow').classList.toggle('on', live);
  q('.mppl').replaceChildren(...[...ppl].sort((a, b) => lives(b.id) - lives(a.id)).slice(0, FACES).sort((a, b) => ppl.indexOf(a) - ppl.indexOf(b)).map(c => { const a = av(c); a.classList.toggle('on', lives(c.id)); a.classList.toggle('mute', !c.mic || !c.ears); a.title = c.name; return a; }), ...(ppl.length > FACES ? [el('span.more', {}, '+' + fa(ppl.length - FACES))] : []));
  icon('.mic', muted ? [...I.mic, I.off] : I.mic, muted || deafMic, muted ? tr('میکروفون بسته') : tr('میکروفون باز')); q('.mic').classList.toggle('tx', !!mic.tx && !muted); q('.mic').ariaPressed = String(muted);
  icon('.ears', deaf ? [...I.ear, I.off] : I.ear, deaf); q('.ears').ariaPressed = String(deaf);
  q('.mbot').hidden = m.state !== 'on' || !m.queue?.length; if (!q('.mbot').hidden) icon('.mplay', m.playing ? I.pause : I.play, false, m.playing ? tr('مکث') : tr('پخش'));
  if (!state) lamps($('#miniV'), [], 1); // nothing else would clear the last voice
}
/** The logo in the colour of the theme; a dot says that the microphone is closed. */
function trayIcon() {
  const c = el('canvas', { width: 32, height: 32 }).getContext('2d'), k = 32 / 300; c.save(); c.translate(16, 16); c.scale(k, k); c.translate(-215.2, -142); c.fillStyle = logoInk(); c.fill(new Path2D(LOGO.few)); c.restore();
  if (muted) { c.globalCompositeOperation = 'destination-out'; c.beginPath(); c.arc(24, 24, 9.5, 0, 7); c.fill(); c.globalCompositeOperation = 'source-over'; c.fillStyle = '#f0604d'; c.beginPath(); c.arc(24, 24, 7, 0, 7); c.fill(); }
  return [...c.getImageData(0, 0, 32, 32).data];
}
async function drawTray() {
  if (!prefs?.mini || trayOut) return; const hide = prefs.shut === 'tray', sig = JSON.stringify([lang, prefs.theme, muted, deaf, hide, state?.server]); if (sig === traySig) return;
  traySig = sig; trayOut = true;
  await call('tray', { hide, look: { tip: ['Vox I/O', state?.server, state && muted && tr('میکروفون بسته')].filter(Boolean).join('\n').slice(0, 120), open: tr('باز کن'), mini: tr('پنجره‌ی کوچیک'), mute: tr('بستن میکروفون'), deaf: tr('قطع صدای بقیه'), quit: tr('خروج'), muted, deafened: deaf, icon: trayIcon() } }).catch(() => {});
  trayOut = false; drawTray();
}
const shutGroup = () => group(tr('دکمه‌ی بستن'), seg(prefs.shut, [['quit', tr('خارج شو')], ['tray', tr('برو کنار ساعت')]], v => { prefs.shut = v; save(); drawTray(); }), el('p.hint', {}, tr('کنار ساعت که بره وصل می‌مونه و میکروفونت هم کار می‌کنه. برای خروج روی آیکنش کلیک راست کن.')));
