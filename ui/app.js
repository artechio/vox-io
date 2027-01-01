'use strict';
const T = window.__TAURI__, call = (c, a) => T.core.invoke(c, a), on = (n, f) => T.event.listen(n, e => f(e.payload));
const $ = s => document.querySelector(s), body = document.body;
/** el('button.text', {onclick}, 'label', child…). Text always goes in as text, never as markup. */
function el(tag, props, ...kids) {
  const [t, ...cls] = tag.split('.'), e = document.createElement(t || 'div');
  if (cls.length) e.className = cls.join(' ');
  if (props && 'ic' in props) { const { ic, ...rest } = props; props = rest; if (ic) { e.classList.add('ic'); e.append(svg(I[ic])); } }
  for (const [k, v] of Object.entries(props || {})) k in e && k !== 'list' ? (e[k] = v) : e.setAttribute(k, v);
  if (props?.type === 'range') queueMicrotask(() => fill(e));
  e.append(...kids.flat().filter(k => k != null && k !== false));
  return e;
}
const svg = d => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 20 20'); s.setAttribute('aria-hidden', 'true'); for (const p of [].concat(d)) { const n = document.createElementNS(s.namespaceURI, 'path'); n.setAttribute('d', p); s.append(n); } return s; };
const I = {
  people: ['M8 4.500a2.700 2.700 0 1 0 0 5.400a2.700 2.700 0 0 0 0-5.400z', 'M3 16v-.8c0-2 2.200-3.200 5-3.200s5 1.200 5 3.200v.8', 'M15.500 7.500v5M13 10h5'],
  mic: ['M10 2.5a2.5 2.5 0 0 1 2.5 2.5v4.5a2.5 2.5 0 0 1-5 0V5A2.5 2.5 0 0 1 10 2.5z', 'M4.5 9.5a5.5 5.5 0 0 0 11 0M10 15v2.5'], ear: ['M3 12.5V10a7 7 0 0 1 14 0v2.5', 'M3 12.5h2.5V17H5a2 2 0 0 1-2-2zM17 12.5h-2.5V17h.5a2 2 0 0 0 2-2z'], off: 'M3 3l14 14',
  mark: 'M5.500 3.500h9v13L10 13l-4.500 3.500z', clip: ['M6 3.500v13M14 3.500v13M3.500 6H6M14 14h2.500', 'M8.300 8.500v3M10 6.500v7M11.700 8.500v3'], lean: 'M3.500 6h13M6 10h8M8.500 14h3', down: 'M6 8l4 4 4-4', fold: ['M6 3.500l4 4 4-4', 'M6 16.500l4-4 4 4'], open: ['M6 7l4-3.500L14 7', 'M6 13l4 3.500 4-3.500'],
  star: 'M10 2.500l2.300 4.900 5.200.7-3.800 3.700.9 5.300L10 14.600l-4.600 2.500.9-5.300L2.500 8.100l5.200-.7z', web: ['M8.500 11.500l3-3', 'M9 6.500l2-2a3.200 3.200 0 0 1 4.500 4.500l-2 2', 'M11 13.500l-2 2a3.200 3.200 0 0 1-4.500-4.500l2-2'],
  mail: ['M2.500 4.500h15v11h-15z', 'M2.500 5.500l7.500 6 7.500-6'], dir: ['M2.500 5.500h5l1.500 2h8.500v8.500h-15z'], file: ['M5 2.500h6.500L15 6v11.500H5z', 'M11.500 2.500V6H15'],
  bell: ['M5 13.500V9a5 5 0 0 1 10 0v4.500l1.500 1.500h-13z', 'M8.500 17.500h3'], up: ['M10 13V3.500', 'M6.500 7L10 3.500 13.500 7', 'M3.500 12.500v4h13v-4'], come: ['M11 3.5h4.500v13H11', 'M3 10h8.500M8 6.500l3.5 3.5L8 13.500'], go: ['M8.500 3.5H4.500v13h4', 'M8.500 10H17M13.500 6.500L17 10l-3.5 3.500'], move: 'M3 10h13.500M11.500 5l5 5-5 5', plug: ['M10 3v6', 'M6 5.500a6 6 0 1 0 8 0'], ban: ['M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14z', 'M5.200 5.200l9.6 9.600'],
  pin: ['M7 3h6l-.8 5.500 2.800 3H5l2.800-3z', 'M10 11.500V17'], grow: ['M11.500 3.500h5v5M16.500 3.500l-6 6', 'M8.500 16.500h-5v-5M3.500 16.500l6-6'], x: 'M5 5l10 10M15 5L5 15',
  prev: 'M4 4h2.2v12H4zM16.5 4v12L7 10z', rew: 'M10 5v10l-7-5zM17 5v10l-7-5z', fwd: 'M10 5v10l7-5zM3 5v10l7-5z', next: 'M13.8 4H16v12h-2.2zM3.5 4v12L13 10z', play: 'M5.5 3.5v13L16.5 10z', pause: 'M5 4h3.6v12H5zM11.4 4H15v12h-3.6z', chat: 'M4 4.500h12a1.5 1.5 0 0 1 1.5 1.500v7a1.5 1.5 0 0 1-1.5 1.500H9l-4 3v-3H4A1.5 1.5 0 0 1 2.5 13V6A1.5 1.5 0 0 1 4 4.500z', fx: ['M3.5 3.500h5v5h-5zM11.5 3.500h5v5h-5zM3.5 11.500h5v5h-5z', 'M14 11.500v5M11.5 14h5'], music: ['M7.5 15V4.500L16 3v10', 'M5.3 17a2.2 2 0 1 0 0-4 2.2 2 0 0 0 0 4zM13.8 15a2.2 2 0 1 0 0-4 2.2 2 0 0 0 0 4z'], cfg: ['M3 6h7M14 6h3M3 14h3M10 14h7', 'M12 4v4M8 12v4'], out: ['M8 3.500H4.500v13H8', 'M12 6.500l3.5 3.5-3.5 3.500M15 10H8'], mix: ['M3 6h3.500l7 8H17M3 14h3.500l2-2.300M11.500 8.300l2-2.300H17', 'M15 4l2 2-2 2M15 12l2 2-2 2'], weak: ['M4 13v3M8 10v6M12 7v9', 'M15 5l3 3M18 5l-3 3'], rep: 'M4 9V7.5A2.5 2.5 0 0 1 6.5 5H15l-2.5-2.500M16 11v1.500a2.5 2.5 0 0 1-2.5 2.500H5l2.5 2.5', plus: 'M10 4v12M4 10h12', spk: ['M3 8v4h3l4 3.500V4.500L6 8z', 'M13 7.500a3.5 3.5 0 0 1 0 5M15.300 5a7 7 0 0 1 0 10'], dark: ['M2.5 10s2.8-4.7 7.5-4.7 7.5 4.7 7.5 4.7-2.8 4.7-7.5 4.7S2.5 10 2.5 10z', 'M4 16L16 4'], lock: ['M5 9h10v7H5z', 'M7 9V6.500a3 3 0 0 1 6 0V9'],
  /* for the menus and the pages of the windows */
  pen: ['M4 16l.8-3.4L13.4 4a1.5 1.5 0 0 1 2.2 0l.4.4a1.5 1.5 0 0 1 0 2.200l-8.600 8.600z', 'M12 5.500l2.500 2.500'], pic: ['M3 4.500h14v11H3z', 'M3 13.500l4-3.500 3.500 3 2.500-2 4 3.500', 'M13 6.700a.8.8 0 1 0 0 1.600a.8.8 0 0 0 0-1.600z'], bin: ['M4 5.500h12M8 5.500v-2h4v2', 'M5.500 5.500l.7 11h7.600l.7-11', 'M8.500 8.500v5M11.500 8.500v5'],
  copy: ['M7 7h9.500v9.500H7z', 'M13 7V3.500H3.500V13H7'], info: ['M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14z', 'M10 9.500v4M10 6.300v.9'], zap: 'M11 2.500L4.500 11.500H10L9 17.500l6.500-9H10z', game: ['M6.500 6h7a4 4 0 0 1 4 4.300l-.3 2.700a2 2 0 0 1-3.600.9l-1.100-1.400h-5l-1.100 1.400a2 2 0 0 1-3.600-.9l-.3-2.700a4 4 0 0 1 4-4.300z', 'M7 8.300v2.600M5.700 9.600h2.600M12.700 9.600h1'],
  guard: ['M10 2.500l6 2.200v4.800c0 4-2.600 6.700-6 8-3.400-1.300-6-4-6-8V4.700z', 'M7.500 9.800l1.900 1.900 3.300-3.600'], key: ['M7 9.500a3.500 3.500 0 1 0 0 7a3.500 3.500 0 0 0 0-7z', 'M9.500 10.500l7-7M13.700 6.300l2.300 2.300'], moon: 'M16.500 11.800A7 7 0 1 1 8.200 3.500a5.600 5.600 0 0 0 8.300 8.300z', sun: ['M10 7a3 3 0 1 0 0 6a3 3 0 0 0 0-6z', 'M10 2.500v1.500M10 16v1.500M2.500 10H4M16 10h1.500M4.700 4.700l1 1M14.300 14.300l1 1M15.300 4.700l-1 1M5.700 14.300l-1 1'],
  vote: 'M4.500 16.500v-6M10 16.500v-13M15.500 16.500v-9', team: ['M6 4.500a2.200 2.200 0 1 0 0 4.400a2.200 2.200 0 0 0 0-4.400zM14 4.500a2.200 2.200 0 1 0 0 4.400a2.200 2.200 0 0 0 0-4.400z', 'M2.500 15.500c0-2.300 1.400-3.700 3.500-3.700s3.500 1.400 3.500 3.700M10.500 15.500c0-2.300 1.400-3.700 3.500-3.700s3.500 1.400 3.500 3.700'], user: ['M10 3.500a3 3 0 1 0 0 6a3 3 0 0 0 0-6z', 'M4 16.500c0-2.800 2.400-4.300 6-4.300s6 1.500 6 4.300'], again: ['M4.200 11a6 6 0 1 0 1.500-5.200', 'M5.500 2.500v3.500H9'],
  flag: 'M5 17.500V3.500h10.500l-2.200 3.500 2.200 3.500H5', eye: ['M2.500 10s2.800-4.700 7.500-4.700 7.500 4.700 7.500 4.700-2.800 4.700-7.500 4.700S2.500 10 2.500 10z', 'M10 8a2 2 0 1 0 0 4a2 2 0 0 0 0-4z'], look: ['M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14z', 'M10 3v14M10 6.500h5.800M10 10h7M10 13.500h5.800'], keys: ['M2.500 5.500h15v9h-15z', 'M5.500 8.500h.8M8.700 8.500h.8M11.900 8.500h.8M14.500 8.500h.3M7 11.500h6'], layer: ['M10 3l7 3.500-7 3.500-7-3.500z', 'M3 10l7 3.500 7-3.500', 'M3 13.500l7 3.500 7-3.500'],
  wave: 'M3 8.500v3M6.500 5.500v9M10 3v14M13.500 6.500v7M17 8.500v3', clock: ['M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14z', 'M10 6v4l2.700 1.800'], back: 'M12 4.500L6.500 10l5.500 5.500', globe: ['M10 3a7 7 0 1 0 0 14a7 7 0 0 0 0-14z', 'M3 10h14M10 3c-4.500 4-4.500 10 0 14M10 3c4.500 4 4.500 10 0 14'], dice: ['M5.500 3.500h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2z', 'M7.200 7.200v.01M12.800 7.200v.01M10 10v.01M7.200 12.800v.01M12.800 12.800v.01'], scissors: ['M5.500 3.500a2 2 0 1 0 0 4a2 2 0 0 0 0-4zM5.500 12.500a2 2 0 1 0 0 4a2 2 0 0 0 0-4z', 'M7.200 6.700L16.500 14M7.200 13.300L16.500 6'], find: ['M9 3.500a5.500 5.500 0 1 0 0 11a5.500 5.500 0 0 0 0-11z', 'M13 13l4 4'], tag: ['M3.500 3.500h6.500l6.500 6.500-6.500 6.500L3.500 10z', 'M6.800 6.300v1'], list: ['M7 5.500h9.500M7 10h9.500M7 14.500h9.500', 'M3.300 5.500h1M3.300 10h1M3.300 14.500h1'], hush: ['M3 8v4h3l4 3.500V4.500L6 8z', 'M13.500 8a3 3 0 0 1 0 4'],
};
let lang = 'fa';
/** Persian is the key, English is looked up. {0} {1} are filled in after the lookup. */
const tr = (s, ...a) => { let t = s; if (lang === 'en' && s) { t = EN[s]; if (t == null) { console.error('untranslated: ' + s); t = s; } } return String(t ?? '').replace(/\{(\d)\}/g, (_, i) => a[i]); };
const fa = n => lang === 'fa' ? String(n).replace(/\d/g, d => '۰۱۲۳۴۵۶۷۸۹'[d]) : String(n);
const pct = n => lang === 'fa' ? fa(n) + '٪' : n + '%';
/** A person's colours come from who they are, kept muted so they never compete with the green ring. */
const tint = c => { const h = hash(c.uid || c.name); return { '--p': h % 360 }; };
const dye = (e, c) => { for (const [k, v] of Object.entries(tint(c))) e.style.setProperty(k, v); return e; };
/** A person: the picture, or the first letter of the name. */
const avatar = (c, url) => dye(url ? el('span.av.pic', { ariaHidden: 'true' }, el('img', { src: url, alt: '', draggable: false })) : el('span.av', { ariaHidden: 'true' }, [...c.name.replace(/^[^\p{L}\p{N}]+/u, '')][0]?.toUpperCase() || '•'), c), av = c => avatar(c, faceOf(c));
const mmss = s => fa(`${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`);

const ERR = {
  Timeout: 'سرور جواب نداد. آدرس و پورت رو چک کن', NotFound: 'این آدرس پیدا نشد', BadAddress: 'این آدرس درست نیست', ServerInvalidPassword: 'رمز سرور اشتباهه', ChannelInvalidPassword: 'رمز کانال اشتباهه',
  ServerMaxclientsReached: 'سرور پره', ChannelMaxclientsReached: 'این کانال پره', ChannelMaxfamilyReached: 'این کانال پره', ClientNicknameInuse: 'این اسم رو یکی دیگه برداشته',
  ClientIsFlooding: 'زیادی تند رفتی. چند ثانیه صبر کن', ClientVersionOutdated: 'سرور این نسخه رو قبول نمی‌کنه', IdentityLevel: 'سطح امنیت سرور خیلی بالاست', ChannelAlreadyIn: '',
  ClientTooManyClonesConnected: 'سرور فکر می‌کنه از قبل وصلی. اگه جای دیگه‌ای وصلی، اون‌جا قطعش کن؛ وگرنه یه دقیقه صبر کن', ClientProtocolLimitReached: 'سرور پره', ServerIsNotRunning: 'سرور خاموشه', ConnectFailedBanned: 'از سرور بن شدی',
  ParameterInvalidSize: 'زیادی کوتاه یا بلنده', ShortName: 'سرور اسمت رو قبول نکرد؛ باید ۳ تا ۳۰ حرف باشه', ClientInvalidId: 'این فرد از سرور رفته', KickServer: 'از سرور انداختنت بیرون', KickServerBan: 'از سرور بن شدی', LostConnection: 'اتصال قطع شد', Serverstop: 'سرور خاموش شد', offline: 'اول وصل شو',
};
const errText = e => (e.code in ERR ? tr(ERR[e.code]) : /perm/i.test(e.code) ? tr('اجازه‌ی این کار رو نداری') : e.code === 'Track' ? tr('پخش نشد: {0}', e.detail.split('\n')[0]) : tr('نشد: {0}', e.detail || e.code));

let prefs, state = null, talk = {}, mic = { db: -100 }, music = { state: 'off' }, muted = false, deaf = false, leaving = false, current = null, asked = null;
let game = null, ids = { default: '', list: [] };
const chats = new Map([['channel', []], ['server', []]]); let tab = 'channel'; const fresh = new Set(); const peers = new Map();
const CMDS = [['mute', 'بستن میکروفون', 'میکروفون بسته'], ['unmute', 'باز کردن میکروفون', 'میکروفون باز'], ['talk', 'نگه داشتن کلید حرف زدن', 'گوش کنید'], ['over', 'رها کردن کلید حرف زدن', 'حرفم تموم'], ['ptt', 'رفتن روی حالت کلید', 'برو روی کلید'], ['voice', 'رفتن روی حالت خودکار', 'برو روی خودکار'], ['deaf', 'قطع صدای بقیه', 'همه ساکت'], ['undeaf', 'وصل صدای بقیه', 'صداها وصل'], ['skip', 'آهنگ بعدی', 'آهنگ بعدی'], ['again', 'چی گفت؟', 'یه بار دیگه']];
/** Groups of the soundboard. A group the user makes is known by its name. */
const KINDS = { win: 'برد', lose: 'باخت', fun: 'شوخی', meme: 'میم', mood: 'حال‌وهوا', alarm: 'هشدار', game: 'بازی', mine: 'مال من', own: 'همراه برنامه' };
const PADS = [['horn', 'بوق'], ['ding', 'دینگ'], ['rimshot', 'با دام تیس'], ['sad', 'باختی'], ['laser', 'لیزر'], ['drum', 'طبل'],
  ['fanfare', 'شیپور'], ['applause', 'تشویق'], ['levelup', 'لول آپ'], ['coin', 'سکه'], ['combo', 'کمبو'],
  ['gameover', 'گیم اوور'], ['buzzer', 'غلطه'], ['fall', 'سقوط'], ['boo', 'هو کردن'], ['powerdown', 'خاموش شدن'],
  ['crickets', 'جیرجیرک'], ['boing', 'فنر'], ['raspberry', 'شیشکی'], ['quack', 'اردک'],
  ['siren', 'آژیر'], ['whistle', 'سوت داور'], ['count', 'شمارش'], ['clock', 'ساعت زنگی'], ['phone', 'تلفن'],
  ['boom', 'انفجار'], ['shot', 'تیر'], ['reload', 'خشاب'], ['teleport', 'تلپورت'], ['heart', 'ضربان'],
  ['thud', 'گرومب'], ['scratch', 'خط صفحه'], ['sting', 'دان دان دان'], ['slide', 'سوت کشویی'], ['honk', 'بوق دلقک'], ['run', 'فرار'],
  ['suspense', 'دلهره'], ['violin', 'ویولن غمگین'], ['dream', 'رؤیا'], ['choir', 'فرشته‌ها'], ['elevator', 'آسانسور'], ['duel', 'دوئل']].map(([k, name]) => ({ id: k, name, kind: 'own', path: 'builtin:' + k, volume: .8 }));
/** Built-in sounds carry a Persian name until someone renames them. */
const padName = p => PADS.some(d => d.path === p.path && d.name === p.name) ? tr(p.name) : p.name;
const VK = { ptt: 'حرف زدن', mute: 'میکروفون', deaf: 'صدای بقیه', whisper: 'پچ‌پچ', again: 'چی گفت؟', clip: 'کلیپ از حرف‌ها', morph: 'تغییر صدا', over: 'نمایش روی بازی' };

let saveT; const save = () => { clearTimeout(saveT); saveT = setTimeout(() => call('save_prefs', { prefs }).catch(() => toast(tr('تنظیمات ذخیره نشد'))), 250); };
const setAudio = p => { if ('input' in p) dropCheck(); Object.assign(prefs.audio, p); call('set_audio', { cfg: prefs.audio }); save(); };
const net = cmd => call('net', { cmd }), bot = cmd => call('bot', { cmd });

/** `act`: [words, what to do], for a button in it; then it stays a little longer. */
function toast(t, act) { if (!t) return; const e = el('.toast', {}, t, act && el('button.text', { type: 'button', onclick: () => { e.remove(); act[1](); } }, act[0])); const b = $('#toasts'); b.append(e); b.matches(':popover-open') && b.hidePopover(); b.showPopover(); /* again, so it lands above open dialogs */ setTimeout(() => e.remove(), act ? 8000 : 4200); while ($('#toasts').children.length > 2) $('#toasts').firstChild.remove(); }
/** One question, one field. Resolves to the text, or null. */
function ask(title, { value = '', ok = tr('باشه'), type = 'text', placeholder = '', dir = 'auto', confirm = false, hint = '', min = 0, max = 900, here = false } = {}) {
  return new Promise(res => {
    const d = $('#dlg'), input = el('input', { type, value, placeholder, dir, minLength: min, maxLength: max }); let out = null;
    const f = el('form' + (here ? '.here' : ''), { method: 'dialog', onsubmit: () => { out = confirm ? true : input.value; } }, el('h2', { dir: 'auto' }, title), hint && el('p.hint', {}, hint), confirm ? null : input, el('.acts', {}, el('button.go', {}, ok), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال'))));
    d.replaceChildren(f); d.onclose = () => res(out); d.showModal(); if (!confirm) input.select();
  });
}

/* ---------- connect ---------- */
function drawSaved() {
  $('#hello').classList.toggle('none', !prefs.servers.length);
  $('#saved').replaceChildren(...prefs.servers.map(s => el('.srv', {}, el('button', { type: 'button', onclick: () => join(s) }, badge(s), el('b', { dir: 'auto' }, s.title || s.address), (([t, title]) => el('small', { dir: 'auto', title }, t))(onlineText(s))),
    el('button', { type: 'button', ariaLabel: tr('حذف {0}', s.title || s.address), onclick: () => dropServer(s) }, '✕'))));
}
/** A server's own icon, or a little lamp sign made from its address: always the same one, for everybody. */
function badge(s) {
  if (s.icon && s.ink) return inked(s.ink, '.badge'); if (s.icon) return el('img.badge', { src: s.icon, alt: '' });
  let n = hash('sign:' + s.address.trim().toLowerCase()); const N = 5, half = n % 5 < 3; let g, lit;
  const rnd = () => { n = (n + 0x6d2b79f5) >>> 0; let t = Math.imul(n ^ n >>> 15, n | 1); t ^= t + Math.imul(t ^ t >>> 7, t | 61); return ((t ^ t >>> 14) >>> 0) / 2 ** 32; };
  // Mirrored left to right, or turned by half: either way it reads as a sign and not as noise.
  do { g = Array(N * N).fill(0); for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const i = y * N + x, j = half ? y * N + N - 1 - x : N * N - 1 - i; if (j < i) continue; const r = rnd(); g[i] = g[j] = r < .46 ? 1 : r < .62 ? .4 : 0; } lit = g.filter(v => v === 1).length; } while (lit < 8 || lit > 16);
  const box = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); box.setAttribute('class', 'badge'); box.setAttribute('viewBox', '0 0 25 25'); box.setAttribute('aria-hidden', 'true');
  g.forEach((v, i) => { const r = document.createElementNS(box.namespaceURI, 'rect'), q = artech() ? .3 : 2; for (const [k, w] of [['x', i % N * 5 + .4], ['y', Math.floor(i / N) * 5 + .4], ['width', 4.2], ['height', 4.2], ['rx', q], ['opacity', v || .12]]) r.setAttribute(k, w); box.append(r); });
  return box;
}
/** Big icons are kept small, since they are saved with the settings. */
function onIcon({ address, data }) {
  // The same server may be saved twice, with another name of yours.
  const all = prefs.servers.filter(x => x.address.trim() === address.trim()); if (!all.length) return;
  const put = (v, ink) => { const old = all.filter(s => s.icon !== v || (s.ink || '') !== (ink || '')); if (!old.length) return; for (const s of old) { if (v) s.icon = v; else delete s.icon; if (ink) s.ink = ink; else delete s.ink; } save(); drawServers(); drawSaved(); };
  if (!data) return put(undefined);
  const i = new Image(); i.onload = () => { const c = el('canvas', { width: 64, height: 64 }), k = Math.min(64 / i.width, 64 / i.height), w = i.width * k, h = i.height * k; const x = c.getContext('2d'); x.imageSmoothingEnabled = k < 1; x.drawImage(i, (64 - w) / 2, (64 - h) / 2, w, h); put(c.toDataURL(), inkOf(i)); }; i.src = data;
}
/** Every server you have been on, one click apart. They stay until you take them out. */
function drawServers() {
  const live = body.dataset.view === 'app';
  $('#rail').replaceChildren(...prefs.servers.map(s => { const here = live && s === current, name = s.title || s.address;
    return el('button.sv' + (here && !state ? '.wait' : ''), { type: 'button', title: name, ariaLabel: name, ariaCurrent: String(here), onclick: () => { if (!here) join(s); }, oncontextmenu: e => serverMenu(s, e.currentTarget) }, badge(s), here && fresh.size ? el('em', {}, fa(fresh.size)) : ''); }),
    el('button.sv.add', { type: 'button', title: tr('سرور تازه'), ariaLabel: tr('سرور تازه'), onclick: () => live ? serverForm() : ($('#connect').address.value = '', $('#connect').address.focus()) }, svg(I.plus)));
}
function serverMenu(s, at) {
  const p = $('#pop'), close = () => p.hidePopover(), b = (ic, t, f, c = '') => el('button.text' + c, { ic, onclick: () => { close(); f(); } }, t);
  p.replaceChildren(el('h2', { dir: 'auto' }, s.title || s.address), el('p', { dir: 'ltr' }, s.address),
    s === current && state ? b('guard', tr('مدیریت سرور'), manage) : '', s === current && state ? b('layer', tr('قالب سرور…'), planPage) : '', s === current && state ? b('out', tr('قطع اتصال'), () => $('#leave').click()) : b('plug', tr('وصل شو'), () => join(s)), b('pen', tr('ویرایش'), () => serverForm(s)), b('web', tr('لینک دعوت'), () => share(s)), b('copy', tr('کپی آدرس'), () => copy(s.address)), b('bin', tr('پاک کردن از لیست'), () => dropServer(s), '.del'));
  place(p, at);
}
function dropServer(s) { s.gone = true; prefs.servers = prefs.servers.filter(x => x !== s); save(); drawSaved(); drawServers(); }
/** New server while you are on another one, or changes to a saved one. */
function serverForm(s) {
  const d = $('#dlg'), f = (name, t, p) => el('label.fl', {}, t, el('input', { name, ...p })), idPick = ids.list.length > 1 ? el('label.fl', {}, tr('هویت'), el('select', { name: 'identity' }, ids.list.map(i => el('option', { value: i.id, selected: i.id === (s?.identity || ids.default) }, i.name)))) : '';
  d.replaceChildren(el('form', { onsubmit: async e => {
    e.preventDefault(); const v = Object.fromEntries(new FormData(e.target)), n = { address: v.address.trim(), nickname: v.nickname.trim() }; if (v.identity) n.identity = v.identity;
    if (v.password) n.password = await call('protect', { text: v.password }) || v.password; else if (!s) n.password = '';
    d.close(); if (!s) return enterServer(n); if (n.address !== s.address) { for (const k of ['title', 'icon', 'folds', 'marks', 'lean']) delete s[k]; } Object.assign(s, n); if (!s.password?.startsWith('dpapi:')) s.password = ''; save(); drawSaved(); drawServers();
  } }, el('h2', {}, s ? tr('ویرایش سرور') : tr('سرور تازه')), f('address', tr('آدرس سرور'), { dir: 'ltr', required: true, spellcheck: false, placeholder: 'ts.example.com:9987', value: s?.address || '' }), f('nickname', tr('اسمت'), { required: true, minLength: 3, maxLength: 30, value: s?.nickname || current?.nickname || prefs.nickname }),
    f('password', tr('رمز سرور'), { type: 'password', placeholder: s?.password ? tr('ذخیره شده') : tr('اگه رمز داره') }), idPick, el('.acts', {}, el('button.go', {}, s ? tr('ذخیره') : tr('وصل شو')), el('button.text', { type: 'button', onclick: () => d.close() }, tr('بی‌خیال')))));
  d.onclose = null; d.showModal();
}
/** Which server an address reaches. A name can lead to another port by itself (SRV), so `:9987` says nothing new only behind a number. */
const spotOf = a => String(a || '').trim().toLowerCase().replace(/^((?:\d+\.){3}\d+|localhost|\[.*\]):9987$/, '$1');
/** A place that is saved keeps its entry. With `:9987` more or less it may be another server: we go where the address says, with what is known from the saved one, and it gets its own entry. A password left out is the saved one, and one typed anew takes its place only after it has worked (`landed`). */
function enterServer({ password, ...s }) {
  prefs.nickname = s.nickname; const at = placeOf(s.address), old = prefs.servers.find(x => spotOf(x.address) === spotOf(s.address));
  if (!old) { const near = prefs.servers.find(x => placeOf(x.address) === at); return join({ ...near?.identity && { identity: near.identity }, ...s, password: password || near?.password || '' }); }
  Object.assign(old, s, { address: old.address }); if (!password) return join(old); join({ ...old, password }); going = { at, old, password };
}
/** Everything that belonged to the server we were on. */
function wipe() {
  if (state) endWalk(); forgetAway(); leaveChats();
  tally(); watchStats(false); troubles.clear(); netNow = null; upLoss = 0; shots.clear(); roomPass.clear(); loads.clear(); storeAt = null; pending = wanted = dragged = botWay = null; for (const no of [...asked2.keys()]) onAdmin({ no, code: 'lost' }); $('#big').close(); if ($('#dlg').querySelector('.desk,.wideform,.read2,form.here')) $('#dlg').close();
  for (const e of cells.values()) e.remove(); cells.clear(); $('#lines').replaceChildren(); guides.m = null; hero = null; state = null; leftRanks(); leftLooks(); leftMail(); huntEnd(); talk = {}; overLines = []; overlay(); drawMini(); $('#net').textContent = ''; $('#barTitle').textContent = 'Vox I/O';
  chatUid.clear(); unseen.clear(); drawn = null; for (const k of [...chats.keys()]) if (k === 'channel') chats.set(k, []); else if (k !== 'server') chats.delete(k);
  fresh.clear(); peers.clear(); echoing = whispering = new Set(); toSig = botQuiet = ''; endVote(); moving = null; online.clear(); tab = 'channel'; $('#pop').hidePopover?.(); drawChat(); drawPeople(); drawSaved();
}
function join(s) {
  going = refused = null; // an invite sets it again
  if (body.dataset.view === 'app') { if (state) note('server', tr('اتصال قطع شد'), 'plug'); wipe(); marksBox.replaceChildren(); marksBox.hidden = true; $('#rooms').replaceChildren(srvHead, huntBox, marksBox); for (const q of ['#roomName', '#roomTopic']) $(q).textContent = ''; $('#net').textContent = tr('داره وصل می‌شه…'); }
  current = s; drawDraft(); drawServers(); drawDock(); way = null; goOn(); call('connect', { req: { address: s.address, nickname: s.nickname, password: s.password || '', channel: '' }, id: s.identity || null }).catch(e => onStatus({ state: 'off', code: 'Other', detail: String(e) })); }
/** A server that did not let us in is saved nowhere. What was typed about it, in whatever window, goes back into the form, and the password that was not at fault waits behind it. */
let refused = null;
function giveBack(code) {
  const s = current, f = $('#connect'); if (!s || s.gone || prefs.servers.includes(s)) return; const wrong = code === 'ServerInvalidPassword';
  refused = wrong ? { ...s, password: '' } : s; f.address.value = s.address; f.nickname.value = s.nickname; if (wrong) f.password.value = '';
  const bad = wrong ? f.password : /^(ClientNicknameInuse|ParameterInvalidSize)$/.test(code) ? f.nickname : /^(NotFound|BadAddress|WrongPort)$/.test(code) ? f.address : null; if (bad) { bad.focus(); bad.select(); }
}
$('#connect').onsubmit = async e => {
  e.preventDefault(); const f = Object.fromEntries(new FormData(e.target));
  const r = refused && spotOf(refused.address) === spotOf(f.address) ? refused : null, s = { ...r?.identity && { identity: r.identity }, address: f.address.trim(), nickname: f.nickname.trim(), password: f.password ? (await call('protect', { text: f.password }) || f.password) : r?.password || '' };
  enterServer(s); // same place again: it keeps its icon
};
function onStatus(s) {
  tally(); lost = s.state === 'reconnecting';
  if (s.state === 'connecting') { if (way) goOn(s.step, s.hint); }
  else if (s.state === 'on') {
    hello(''); body.dataset.view = 'app'; landed();
    if (current && !current.gone && !prefs.servers.includes(current)) { prefs.servers = [...prefs.servers.filter(x => spotOf(x.address) !== spotOf(current.address)), current]; if (current.password && !current.password.startsWith('dpapi:')) current.password = ''; }
    if (current?.password && !current.password.startsWith('dpapi:')) current.password = '';
    save(); $('#net').textContent = ''; drawServers(); ring('on', tr('وصل شدی'));
  } else if (s.state === 'reconnecting') { toSig = botQuiet = ''; ruled.clear(); aimTell?.(true); moving = wanted = dragged = null; $('#pop').hidePopover(); /* its numbers mean somebody else afterwards */ mark('cut'); unseen.clear(); const down = s.code === 'Serverstop', t = down ? tr('سرور خاموش شد. وقتی دوباره روشن بشه، خودکار وصل می‌شی') : tr('اتصال قطع شد؛ داره دوباره وصل می‌شه…'); ring('off', tr(down ? 'سرور خاموش شد' : 'اتصال قطع شد')); note('server', (down ? t : tr('اتصال قطع شد؛ دوباره وصل می‌شه')) + because(s), 'plug'); $('#net').replaceChildren(t, ' ', el('button.text', { type: 'button', onclick: () => net({ op: 'now' }) }, tr('الان وصل شو'))); talk = {}; paint(); keepUids(); peers.clear(); }
  else if (s.state === 'identity') { goOn(1, '', s.level); $('#net').textContent = wayWords(); }
  else if (s.state === 'off') { if (state) { note('server', tr('اتصال قطع شد'), 'plug'); if (!leaving) ring('off', tr('اتصال قطع شد')); }
    body.dataset.view = 'hello'; wipe(); drawServers(); drawSupport(); setTimeout(lookAround, 3000);
    if (!leaving && s.code && s.code !== 'None' && (way || WHY[s.code])) noWay(s); else hello(leaving || !s.code || s.code === 'None' ? '' : errText(s.code === 'ParameterInvalidSize' ? { code: 'ShortName' } : s) + (s.by ? ` (${iso(nameFor(s.byUid, s.by))})` : '') + (s.code === 'KickServerBan' && s.secs != null ? tr('، ') + banLength(s.secs) : '') + because(s)); if (!leaving && s.code && s.code !== 'None') giveBack(s.code); leaving = false; turnedAway(s.code);
  }
  drawMini(); overlay();
}

/* ---------- rooms and people ---------- */
const hash = s => { let h = 7; for (const c of s) h = (h * 31 + c.codePointAt(0)) >>> 0; h ^= h >>> 15; h = Math.imul(h, 0x2c1b3c6d); h ^= h >>> 12; h = Math.imul(h, 0x297a2d39); return (h ^ h >>> 15) >>> 0; };
const spacer = n => /^\[(\*|c|l|r)?spacer[^\]]*\](.*)$/i.exec(n);
const mine = () => state?.clients.find(c => c.id === state.me);
const isBot = c => music.state === 'on' && (c.real ?? c.name) === prefs.botName;

let troubles = new Map(), netNow = null, upLoss = 0;
/** Whose line is bad, see `core/src/blame.rs`. */
const TROUBLE = { them: 'قطعی از اینترنت خودشه', me: 'قطعی از اینترنت توئه', server: 'قطعی از سروره' };
let roomsLate = false, tabsLate = false, bellLate = false, pressing = false;
/** A button that is drawn anew between press and release loses its click, so channels, tabs and the list under the bell wait until the click has gone through. */
for (const q of ['#rooms', '#chatTabs', '#bell']) $(q).addEventListener('pointerdown', e => { if (!e.button) pressing = true; });
const letUp = () => setTimeout(() => { pressing = false; if (tabsLate) drawTabs(); if (bellLate) { bellLate = false; if (bellOpen()) drawNotices(); } if (roomsLate && dragged == null && state) drawRooms(); });
for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, letUp); addEventListener('click', () => { pressing = false; }, true);
function onLine(l) {
  const sig = () => [...troubles].map(([id, [w]]) => id + w).join(), was = sig(); troubles = new Map(l.who.map(([id, w, p]) => [id, [w, p]])); upLoss = l.up; drawNet();
  if (state && sig() !== was) { drawRooms(); drawTiles(false); } // the list shows who, not how much
}
function drawNet() { if (!netNow || !state || lost) return; $('#net').textContent = tr('پینگ {0}', fa(Math.round(netNow.ping))) + (netNow.loss > .5 ? tr('، {0} از صدا گم می‌شه', pct(netNow.loss.toFixed(0))) : '') + (upLoss ? tr('، صدات ناقص می‌رسه؛ اینترنتت ضعیفه') : ''); }
function onState(s) {
  tally(); if (state) for (const c of s.clients) if (c.begs != null && c.id !== s.me && c.channel === mine()?.channel && peers.has(c.id) && peers.get(c.id).begs == null) note('channel', tr('{0} اجازه‌ی حرف زدن می‌خواد', iso(nameFor(c.uid, c.name))) + (c.begs ? ': ' + iso(c.begs) : ''), 'mic');
  const before = mine()?.channel, first = !state, gone = mine()?.away; state = s; if (!first) awayNow(gone, mine()?.away); meetPeople(s); drawDock(); if (first) drawServers();
  for (const c of s.clients) if (c.uid && prefs.volumes[c.uid] != null && !peers.has(c.id)) net({ op: 'volume', id: c.id, volume: prefs.volumes[c.uid] });
  for (const c of s.clients) if (c.uid && prefs.clean[c.uid] != null && !peers.has(c.id)) net({ op: 'clean', id: c.id, on: prefs.clean[c.uid] });
  for (const c of s.clients) if (c.uid && prefs.undo[c.uid] != null && !peers.has(c.id)) net({ op: 'undo', id: c.id, on: prefs.undo[c.uid] });
  for (const c of s.clients) if (c.uid && prefs.bright[c.uid] && !peers.has(c.id)) net({ op: 'bright', id: c.id, on: true });
  for (const c of s.clients) if (c.uid && prefs.boards[c.uid] === false && !peers.has(c.id)) net({ op: 'board', id: c.id, on: false });
  for (const c of s.clients) if (faces.has(c.uid) && !s.clients.some(o => o.uid === c.uid && o.face === faces.get(c.uid).hash)) { faces.delete(c.uid); faceChat(); }
  keepUids(); if (trying?.carry != null && s.clients.find(c => c.id === trying.carry)?.channel === trying.c.id) trying = null;
  peers.clear(); for (const c of s.clients) { peers.set(c.id, c); unseen.delete(c.id); } reunite(s.clients); quietBot(s.clients); keepRules(first); whisperTo();
  if (current && current.title !== s.server) { current.title = s.server; save(); drawServers(); }
  $('#barTitle').textContent = s.server;
  const me = mine(), ch = s.channels.find(c => c.id === me?.channel); if (wanted && me?.name === wanted.name) { wanted.server.nickname = wanted.name; wanted = null; save(); }
  if (me && !before) note('server', tr('وصل شدی به {0}', iso(s.server)), 'plug');
  if (me && before !== me.channel) { endVote(); entered(me.channel); if (before || !onward()) arrive(me.channel); if (before && thrown !== me.channel) note('channel', tr('رفتی به {0}', iso(ch?.name || '')), 'move'); } thrown = '';
  $('#roomName').textContent = ch?.name || ''; $('#roomTopic').textContent = ch?.topic || ''; $('#roomTopic').hidden = !ch?.topic;
  drawRooms(); drawTiles(); drawMusic(); drawTabs(); drawPeople(); overlay(); drawMini(); watchStats(true);
  if (first) loadChats(); drawBanner(); drawHostBtn(); askIcons(); lookMail(first);
  if (!before && me && (!prefs.toured || showNext)) setTimeout(arrived, 500); aim();
}
const shutText = p => [p.mic || tr('میکروفون بسته'), p.ears || tr('نمی‌شنوه')].filter(t => t !== true).join(tr('، '));
function drawRooms() {
  roomsLate = pressing || dragged != null || held != null; if (roomsLate) return;
  $('#rooms').oncontextmenu = e => roomMenu(null, e); const by = {}; for (const c of state.clients) (by[c.channel] ??= []).push(c);
  const here = mine()?.channel, top = $('#rooms').scrollTop, out = [], at = document.activeElement?.closest?.('#rooms > button')?.dataset, show = huntShow(by), P = show ? null : foldPlan(by, here), tall = marksBox.offsetHeight; drawMarks(by, here); drawLean(); const more = top > tall + 60 ? marksBox.offsetHeight - tall : 0; // the bookmarks grow above what is being looked at
  for (const c of state.channels) {
    if (show ? !show.has(c.id) : P.off.has(c.id)) continue; const folds = !!P?.can.has(c.id), sp = c.depth === 0 && spacer(c.name), all = by[c.id] || [], ppl = show ? show.get(c.id) : all, step = Math.min(c.depth, 6);
    if (sp && !all.length) { const t = sp[2].trim(), rule = isLine(c) && t.length <= 3, line = el((folds ? 'button' : '') + '.spacer' + (rule ? '.l' : sp[1] === 'c' ? '.c' : ''), { dir: folds ? '' : 'auto', oncontextmenu: e => roomMenu(c, e) }, ...folds ? [foldArrow(c, P), el('bdi', {}, t), foldCount(c, P)] : rule ? [''] : huntMark(t)); line.dataset.room = c.id; if (folds) { line.onclick = () => fold(c.id); line.ariaExpanded = !P.shut.has(c.id); } roomDrag(line, c); if (show || current?.lean || P.shut.has(c.id)) line.draggable = false; /* only the heading would move, not what is folded under it */ out.push(line); continue; }
    const b = el('button.room' + (c.id === here ? '.here' : all.length ? '.full' : ''), { onclick: () => enter(c), oncontextmenu: e => roomMenu(c, e), title: c.topic || '' }, folds && foldArrow(c, P), ico(c.icon), el('span', { dir: 'auto' }, ...huntMark(sp ? sp[2] : c.name)), c.locked && svg(I.lock), c.dark && !all.length ? el('span.dark', { role: 'img', title: tr('نمی‌تونی افراد این کانال رو ببینی'), ariaLabel: tr('نمی‌تونی افراد این کانال رو ببینی') }, svg(I.dark)) : c.max > 0 ? el('em' + (all.length >= c.max ? '.max' : ''), { title: all.length >= c.max ? tr('این کانال پره') : '' }, lang === 'fa' ? fa(`${all.length} از ${c.max}`) : `${all.length}/${c.max}`) : all.length > 0 && el('em', {}, fa(all.length)), folds && foldCount(c, P)); if (folds) b.ariaExpanded = !P.shut.has(c.id);
    b.style.setProperty('--d', step); b.dataset.room = c.id; dropOn(b, c); roomDrag(b, c); if (show || current?.lean) b.draggable = false; out.push(b);
    for (const p of ppl) { const w = el('button.who' + (p.id === state.me ? '.me' : ''), { onclick: e => greet(p.id, e), oncontextmenu: e => whoMenu(p.id, e) }, av(p), el('span', {}, ...huntMark(p.name)), badges(p), p.boss && el('span.boss', { role: 'img', title: tr('فرمانده'), ariaLabel: tr('فرمانده') }, svg(I.star)), p.away != null ? el('small', { dir: 'auto', title: p.away ? tr('نیست') + tr('، ') + p.away : '' }, p.away || tr('نیست')) : p.game && el('small', { dir: 'auto', title: p.game }, p.game), foreign(p) && el('span.ts', { title: tr('با برنامه‌ی تیم‌اسپیک وصل شده') }, 'TS'), troubles.has(p.id) && el('span.weak', { role: 'img', title: tr(TROUBLE[troubles.get(p.id)[0]]), ariaLabel: tr(TROUBLE[troubles.get(p.id)[0]]) }, svg(I.weak)), !isBot(p) && !(p.mic && p.ears) && el('span.shut', { role: 'img', title: shutText(p), ariaLabel: shutText(p) }, p.mic ? '' : svg([...I.mic, I.off]), p.ears ? '' : svg([...I.ear, I.off]))); w.dataset.id = p.id; w.draggable = true; w.ondragstart = e => { dragged = p.id; e.dataTransfer.setData('text/plain', p.name); e.dataTransfer.effectAllowed = 'move'; }; w.ondragend = () => { undrag(); }; dropOn(w, c); roomTake(w, c, 'into'); w.style.setProperty('--d', step); out.push(w); }
  }
  if (P?.empty) out.push(leanRest(P.empty));
  // what is written in the search stays under the hand: its field is never taken out
  for (const x of [...$('#rooms').children]) if (x !== srvHead && x !== huntBox && x !== marksBox) x.remove(); $('#rooms').append(...out); huntDone(here); if (at) out.find(b => b.dataset.id === at.id && b.dataset.room === at.room)?.focus({ preventScroll: true }); $('#rooms').scrollTop = top + more; paint();
}
let trying = null, wanted = null; // wanted: a new name of yours, saved with the server once it is really yours
async function enter(c, again) {
  if (c.id === mine()?.channel) return huntEnd('#rooms .room.here'); if (hunting()) huntGo = c.id; const kept = current?.rooms?.[c.id]; trying = null;
  let password = ''; if (c.locked && kept && !again) { password = kept; trying = { c }; }
  else if (c.locked) {
    // The message of the server may still stand there.
    const d = $('#dlg'), at = current; if (d.open && d.querySelector('.host')) { await new Promise(r => d.addEventListener('close', () => setTimeout(r), { once: true })); if (!state || current !== at || c.id === mine()?.channel) return; }
    password = await ask(again ? tr('رمز {0} عوض شده', c.name) : tr('رمز {0}', c.name), { type: 'password', ok: tr('وارد شو') }); if (password == null) return; if (prefs.keepRooms && current && password) trying = { c, set: await call('protect', { text: password }) }; }
  if (password && password !== kept) roomPass.set(c.id, password); net({ op: 'join', channel: Number(c.id), password });
}
/** A channel password is kept once it has worked, and forgotten once it has not. */
function entered(ch) { if (trying?.key && trying.c.id === ch) roomPass.set(ch, trying.key); if (trying?.set && trying.c.id === ch) { (current.rooms ??= {})[ch] = trying.set; save(); } if (trying?.c.id === ch) trying = null; }
function onError(e) {
  wanted = null;
  if (e.code === 'ChannelInvalidPassword' && trying) { const { c, set, key, carry: who } = trying; trying = null; if (key) return enter(c); if (!set) { delete current?.rooms?.[c.id]; save(); return who != null ? carry(who, c, true) : enter(c, true); } }
  else if (e.code === 'ChannelInvalidPassword' && botWay && botWay === mine()?.channel && !$('#dlg').open) return void botCome(true);
  if (moving && moveError(e)) return; if (e.lack && /perm/i.test(e.code)) return barred(e.lack); toast(errText(e));
}
/* The stage is a bento: whoever is talking gets the big cell, the rest pack around them.
   Cells are placed by hand so they can glide between sizes without stretching what's inside. */
const cells = new Map(); let hero = null, heroAt = 0; const since = new Map();
function keep(key, cls, sig, fill, props = {}) {
  let e = cells.get(key), born = !e;
  if (born) { e = el(cls, props); cells.set(key, e); $('#tiles').append(e); }
  if (e.dataset.sig !== sig) { e.dataset.sig = sig; e.replaceChildren(...fill()); }
  return [e, born];
}
function pack(items, W, H) {
  const G = artech() ? 1 : 12, units = items.reduce((t, i) => t + i.w * i.h, 0);
  // The column count whose cells come out closest to square.
  let C = 2, best = Infinity; for (let n = 2; n <= 6; n++) { const w = (W + G) / n - G, h = Math.max(82, (H + G) / Math.ceil(units / n) - G), off = Math.abs(Math.log(w / h / 1.15)) + (w < 116 && n > 2 ? 9 : 0); if (off < best) { best = off; C = n; } }
  const grid = [], at = (r, c) => grid[r]?.[c], put = (it, r, c, w, h) => { for (let y = r; y < r + h; y++) for (let x = c; x < c + w; x++) (grid[y] ??= [])[x] = it; Object.assign(it, { r, c, cw: w, ch: h }); };
  for (const it of items) { const w = Math.min(it.w, C); place: for (let r = 0; ; r++) for (let c = 0; c + w <= C; c++) { let ok = true; for (let y = 0; y < it.h && ok; y++) for (let x = 0; x < w; x++) if (at(r + y, c + x)) { ok = false; break; } if (ok) { put(it, r, c, w, it.h); break place; } } }
  // No holes: a neighbour stretches into every empty cell.
  const R = Math.max(grid.length, Math.ceil(units / C));
  for (let again = true; again;) { again = false; for (let r = 0; r < R; r++) for (let c = 0; c < C; c++) { if (at(r, c)) continue; const side = c && at(r, c - 1), up = r && at(r - 1, c);
    if (side && side.ch === 1) { put(side, side.r, side.c, side.cw + 1, 1); again = true; } else if (up && up.cw === 1) { put(up, up.r, up.c, 1, up.ch + 1); again = true; }
    else if (up && up.c === c && Array.from({ length: up.cw }, (_, k) => !at(r, c + k)).every(Boolean)) { put(up, up.r, up.c, up.cw, up.ch + 1); again = true; } } }
  const cw = (W - G * (C - 1)) / C, ch = Math.max(82, (H - G * (R - 1)) / R);
  for (const i of items) Object.assign(i, { x: lang === 'fa' ? W - (i.c + i.cw) * (cw + G) + G : i.c * (cw + G), y: i.r * (ch + G), pw: i.cw * (cw + G) - G, ph: i.ch * (ch + G) - G });
  return R * (ch + G) - G;
}
function drawTiles(glide = true) {
  if (!state) return; const g = $('#tiles'), W = g.clientWidth, H = g.clientHeight; if (!W) return;
  const ppl = state.clients.filter(c => c.channel === mine()?.channel), need = Number(state.channels.find(c => c.id === mine()?.channel)?.talkPower || 0);
  if (!ppl.some(c => c.id === hero)) hero = (ppl.find(c => c.id !== state.me && !isBot(c)) || ppl[0])?.id;
  ppl.sort((a, b) => (b.id === hero) - (a.id === hero) || (b.id === state.me) - (a.id === state.me));
  const items = [], open = body.classList.contains('noside') ? '' : body.dataset.panel;
  for (const c of ppl) {
    const st = [], bad = troubles.get(c.id); if (bad) st.push(['bad', tr(TROUBLE[bad[0]])]); if (whispering.has(c.id)) st.push(['game', tr('داره باهات پچ‌پچ می‌کنه')]); if (c.id === state.me && MORPHS[prefs.audio.morph]) st.push(['game', tr('صدات: {0}', tr(MORPHS[prefs.audio.morph]))]); if (c.first) st.push(['game', tr('اولویت صدا')]); if (c.game) st.push(['game', tr('بازی: {0}', c.game)]); if (!c.mic) st.push(['no', tr('میکروفون بسته')]); if (!c.ears) st.push(['no', tr('نمی‌شنوه')]); if (need > c.power && !c.granted) st.push(c.begs != null ? ['bad', tr('اجازه‌ی حرف زدن می‌خواد') + (c.begs ? ': ' + c.begs : '')] : ['no', tr('اجازه‌ی حرف زدن نداره')]);
    if (c.away != null) st.push(['', tr('نیست') + (c.away ? tr('، ') + c.away : '')]); if (c.rec) st.push(['no', tr('داره ضبط می‌کنه')]); if (prefs.volumes[c.uid] === 0) st.push(['', tr('برای تو بی‌صداست')]);
    if (isBot(c)) st.push(['', tr('بات موزیک')]); else if (!st.length && c.boss) st.push(['game', tr('فرمانده')]); else if (!st.length && c.groups[0]) st.push(['', c.groups[0]]);
    const [e, born] = keep(c.id, 'button.cell.tile', JSON.stringify([c.name, st, faceMark(c)]), () => [el('canvas', { ariaHidden: 'true' }), av(c), el('.st', {}, st.map(([k, t]) => el(k ? 'span.' + k : 'span', { dir: 'auto' }, t))), el('b', { dir: 'auto' }, c.name)], { onclick: e => greet(c.id, e), oncontextmenu: e => whoMenu(c.id, e) });
    e.dataset.id = c.id; e.classList.toggle('out', c.away != null); items.push({ e, born, w: c.id === hero ? 2 : 1, h: c.id === hero ? 2 : 1 });
  }
  if (W > 400 && ppl.length < 16) {
    if (open !== 'music') { const m = music, onAir = m.state === 'on', [e, born] = keep('music', '.cell.wid', JSON.stringify([m.state, m.cur, m.playing, m.queue?.[m.cur]]), () => [
      el('button.go2', { ariaLabel: tr('بات موزیک'), onclick: () => panel('music', true) }), el('.eq' + (m.playing ? '.on' : ''), { ariaHidden: 'true' }, el('i'), el('i'), el('i'), el('i')), el('p', { dir: 'auto' }, onAir ? (m.cur != null ? m.queue[m.cur] : tr('صف خالیه')) : m.state === 'connecting' ? tr('بات داره وصل می‌شه…') : tr('موزیک خاموشه')),
      onAir ? el('.mini', {}, el('button', { ariaLabel: m.playing ? tr('مکث') : tr('پخش'), onclick: () => bot({ op: 'toggle' }) }, svg(m.playing ? I.pause : I.play)), el('button', { ariaLabel: tr('بعدی'), onclick: () => bot({ op: 'next' }) }, svg(I.next))) : m.state === 'off' ? el('button.text', { onclick: startBot }, tr('روشن کردن بات')) : '']);
      items.splice(1, 0, { e, born, w: 2, h: 1 }); }
    if (open !== 'fx' && prefs.pads.length) { const [e, born] = keep('fx', '.cell.wid.fxw', JSON.stringify([firstPads().map(p => [p.id, padName(p)]), playing]), () => firstPads().map(p => { const b = el('button' + (playing.includes(p.id) ? '.on' : ''), { dir: 'auto', ariaBusy: loading.has(p.src) ? 'true' : null, onclick: () => hit(p) }, padName(p)); b.dataset.id = p.id; return b; })); items.push({ e, born, w: 2, h: 1 }); }
  }
  const tall = pack(items, W, H); let room = $('#fill'); if (!room) { room = el('div', { id: 'fill' }); g.append(room); } room.style.height = (tall > H + 1 ? tall : 0) + 'px';
  g.classList.toggle('still', !glide);
  items.forEach((i, k) => { const s = i.e.style; if (i.born) s.transition = 'none'; s.transform = `translate(${i.x}px,${i.y}px)`; s.width = i.pw + 'px'; s.height = i.ph + 'px';
    const flat = i.ph < 118 && i.pw > 120; i.e.classList.toggle('flat', flat); i.e.classList.toggle('tight', flat && i.pw < 200); i.e.classList.toggle('tiny', !flat && i.ph < 118); i.e.classList.toggle('big', i.w === 2 && i.h === 2); s.setProperty('--s', Math.round(flat ? i.ph * .5 : Math.min(i.pw * .62, i.ph * .6)) + 'px');
    if (i.born) { i.e.animate([{ opacity: 0, scale: .82 }, { opacity: 1, scale: 1 }], { duration: still.matches ? 0 : 420, delay: Math.min(k * 35, 280), easing: SPRING, fill: 'backwards' }); i.e.offsetWidth; s.transition = ''; } });
  guides(items, glide); wake(900);
  const live = new Set(items.map(i => i.e));
  for (const [k, e] of cells) if (!live.has(e)) { cells.delete(k); e.style.pointerEvents = 'none'; e.animate([{ opacity: 1, scale: 1 }, { opacity: 0, scale: .86 }], { duration: still.matches ? 0 : 180, easing: 'ease-in', fill: 'forwards' }).finished.then(() => e.remove(), () => e.remove()); }
  paint();
}
const SPRING = 'linear(0,.018 3%,.075 6.5%,.2 11.5%,.52 21%,.78 30%,.93 38%,1.005 46%,1.028 54%,1.024 63%,1.007 78%,1)', still = matchMedia('(prefers-reduced-motion:reduce)');
/** Hairlines run through the gutters, with a point wherever two of them cross. They move with the cells. */
function guides(items, glide) {
  if (artech()) return;
  const S = $('#lines'), t = $('#tiles').getBoundingClientRect(), box = q => $(q).getBoundingClientRect(), r = box('#rooms'), h = box('#roomHead'), k = box('#dock'), L = lang === 'fa', xs = [r.left - 6, r.right + 6], ys = [40, h.bottom + 6, k.top - 6, innerHeight - 6];
  if (!body.classList.contains('noside')) xs.push(L ? box('#side').right + 6 : box('#side').left - 6);
  for (const i of items) { if (i.x > 1) xs.push(t.left + i.x - 6); const y = t.top + i.y - 6; if (i.y > 1 && y < innerHeight - 20) ys.push(y); }
  const u = a => [...new Set(a.map(Math.round))].sort((a, b) => a - b), X = u(xs), Y = u(ys), want = [];
  X.forEach((x, i) => want.push(['line', 'x' + i, `translate(${x}px,0)`, { y2: 4000 }])); Y.forEach((y, i) => want.push(['line', 'y' + i, `translate(0,${y}px)`, { x2: 8000 }]));
  X.forEach((x, i) => Y.forEach((y, j) => want.push(['circle', `d${i}.${j}`, `translate(${x}px,${y}px)`, { r: 1.3 }])));
  S.classList.toggle('still', !glide); const old = guides.m ||= new Map(), seen = new Set();
  for (const [tag, key, tr, at] of want) { seen.add(key); let e = old.get(key); if (!e) { e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const a in at) e.setAttribute(a, at[a]); old.set(key, e); S.append(e); } e.style.transform = tr; }
  for (const [key, e] of old) if (!seen.has(key)) { e.remove(); old.delete(key); }
}
/** The big cell follows the conversation, but lazily: a cough must not move the furniture. */
function follow() {
  const now = performance.now(); let best = null, l = 0;
  for (const id of Object.keys(talk).map(Number)) { if (!since.has(id)) since.set(id, now); if (now - since.get(id) > 700 && id !== state.me && cells.has(id) && talk[id] >= l && !isBot(peers.get(id) || {})) { best = id; l = talk[id]; } }
  for (const id of since.keys()) if (!(id in talk)) since.delete(id);
  if (best && best !== hero && !(hero in talk) && now - heroAt > 2500) { hero = best; heroAt = now; drawTiles(); }
}
const loud = id => id === state?.me ? (mic.tx ? 10 ** (mic.db / 20) : 0) : talk[id] || 0;
const lives = id => id === state?.me ? !!mic.tx : id in talk;
function paint() {
  for (const e of document.querySelectorAll('.tile,.who')) { const id = Number(e.dataset.id), on = lives(id); e.classList.toggle('on', on); if (e.classList.contains('tile')) e.style.setProperty('--l', on ? Math.min(1, .55 + loud(id) * 3).toFixed(2) : 0); }
  wake();
}
/** A field of lamps showing the last few seconds of a voice. Runs only while something is lit or moving, 20 times a second. */
const trail = new Map(); let raf = 0, lastT = 0, busy = 0; const P = 8;
function wake(ms = 0) { if (ms > 0) busy = Math.max(busy, performance.now() + ms); if (!raf) raf = requestAnimationFrame(frame); }
function lamps(cv, hist, hot, mid) {
  const w = cv.clientWidth, h = cv.clientHeight, q = Math.min(devicePixelRatio, 1.5); if (!w || !h) return 0;
  if (cv.width !== Math.round(w * q)) cv.width = Math.round(w * q); if (cv.height !== Math.round(h * q)) cv.height = Math.round(h * q);
  if (artech()) return reeds(cv.getContext('2d'), w, h, q, hist, cv.id);
  const c = cv.getContext('2d'), C = Math.floor(w / P), R = Math.floor(h / P), ox = (w - C * P) / 2 + P / 2, oy = h - P / 2; c.setTransform(q, 0, 0, q, 0, 0); c.clearRect(0, 0, w, h);
  const L = root.dataset.mode === 'light', off = new Path2D(), on = [new Path2D(), new Path2D(), new Path2D()], dot = (p, x, y, r) => { p.moveTo(x + r, y); p.arc(x, y, r, 0, 7); };
  for (let i = 0; i < C; i++) { const v = hist[hist.length - 1 - i] || 0, x = ox + (C - 1 - i) * P, top = mid ? v * R / 2 : Math.round(v * R);
    for (let j = 0; j < R; j++) { const y = oy - j * P, k = mid ? Math.abs(j - (R - 1) / 2) : j; k < top ? dot(on[Math.min(2, Math.floor(k / (mid ? R / 2 : R) * 3))], x, y, 2.1) : dot(off, x, y, 1); } }
  const [,, , a1, a2] = THEMES[root.dataset.theme]; c.fillStyle = L ? '#0e131a1f' : '#ffffff18'; c.fill(off); (hot ? a1 : a2 || a1).forEach((f, i) => { c.fillStyle = f; c.fill(on[i]); }); return C;
}
/** Artech: a voice plays the bars of the logo. On the start page they are the logo itself; elsewhere a row of them, spreading from the middle. */
let bars; const REED = '#00c49a', REST = '#1c2a25';
function reeds(c, w, h, q, hist, id) {
  bars ||= LOGO.bars.split('Z').filter(Boolean).map(d => { const n = d.match(/-?[\d.]+/g).map(Number), ys = n.filter((_, i) => i % 2), top = Math.min(...ys), bottom = Math.max(...ys); return { p: new Path2D(d + 'Z'), x: n[0], y: (top + bottom) / 2, h: bottom - top }; }).sort((a, b) => a.x - b.x);
  const was = d => hist[hist.length - 1 - Math.round(d)] || 0;
  const bar = (b, x, y, kx, ky, v) => { c.setTransform(q * kx, 0, 0, q * ky, q * (x - b.x * kx), q * (y - b.y * ky)); c.globalAlpha = 1; c.fillStyle = REST; c.fill(b.p); if (v > 0) { c.globalAlpha = Math.min(1, .35 + v * 1.2); c.fillStyle = REED; c.fill(b.p); } };
  c.setTransform(1, 0, 0, 1, 0, 0); c.clearRect(0, 0, c.canvas.width, c.canvas.height); let seen;
  if (id === 'hero') { const k = Math.min(w * .66 / 376, h * .8 / 400); bars.forEach((b, i) => { const v = was(Math.abs(i - 3) * 2); bar(b, w / 2 + (b.x - bars[3].x) * k, h / 2 + (b.y - 130) * k, k, k * (1 + v * .9), v); }); seen = 8; }
  else { const wide = id === 'gwave' ? 6 : 10, pitch = wide * 1.8, half = Math.floor((w / pitch - 1) / 2), b = bars[0], kx = wide / 56; for (let i = -half; i <= half; i++) { const d = Math.abs(i), v = was(d * 1.3) * (1 - .4 * d / (half || 1)); bar(b, w / 2 + i * pitch, h / 2, kx, Math.max(wide * .8, v * h * .94) / b.h, v); } seen = Math.ceil(half * 1.3) + 1; }
  c.globalAlpha = 1; return seen;
}
function push(key, v) { const h = trail.get(key) || [], l = h[h.length - 1] || 0, n = v > l ? v : l * .55 + v * .45; h.push(n < .03 ? 0 : n); if (h.length > 260) h.shift(); trail.set(key, h); return h; }
const shake = v => Math.min(1, v * (.72 + Math.random() * .4)); // between two level reports, a voice is never flat
function frame(t) {
  raf = 0; if (t - lastT < 48) return wake(); lastT = t; let more = performance.now() < busy;
  if (body.dataset.view === 'app' && state) {
    for (const id of new Set([...Object.keys(talk).map(Number), ...(mic.tx ? [state.me] : []), ...[...trail.keys()].filter(k => typeof k === 'number')])) push(id, lives(id) ? shake(.16 + Math.min(.84, Math.sqrt(loud(id)) * 1.7)) : 0);
    for (const [k, h] of trail) if (typeof k === 'number' && !lives(k) && !h.some(v => v)) trail.delete(k);
    const cv = small ? $('#miniV') : $('.tile.big canvas'); if (cv) { const h = trail.get(small ? miniWho : hero) || []; if (h.length) more = true; lamps(cv, h, 1); }
  }
  for (const id of ['hero', 'gwave']) { const cv = document.getElementById(id); if (cv?.clientWidth) { const v = Math.max(0, (mic.db + 58) / 46), h = push(id, v > .04 ? shake(Math.min(1, v)) * (id === 'hero' ? .74 : .95) : 0); if (still.matches) h.fill(v); const C = lamps(cv, h, 0, 1); if (h.slice(-C).some(v => v)) more = true; } }
  if (more && !document.hidden) wake();
}
document.addEventListener('visibilitychange', () => wake());
function place(p, at) {
  p.style.visibility = 'hidden'; p.showPopover(); const r = at.getBoundingClientRect(), w = p.offsetWidth, h = p.offsetHeight;
  p.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.right - w)) + 'px'; p.style.top = Math.max(44, Math.min(innerHeight - h - 8, r.top + 34)) + 'px'; p.style.visibility = '';
}
/** A click writes to somebody, and on yourself switches the microphone; everything else about them is on the right button (or the menu key). */
function greet(id, e) { const c = peers.get(id); if (!c) return; if (id === state.me) setMute(!muted); else if (isBot(c)) panel('music', true); else if (c.bot) whoMenu(id, e); else openChat(id); }
function whoMenu(id, e) { e.preventDefault(); e.stopPropagation(); const x = e.clientX, y = e.clientY; person(id, x || y ? { getBoundingClientRect: () => ({ right: x + 130, top: y - 28 }) } : e.currentTarget); }
/** From whom an echo comes, and whether the user already heard that one comes from here. */
let echoing = new Set(), echoTold = false;
function onEchoTold(e) { if (!e.off || echoTold) return; echoTold = true; const t = tr('صدای بقیه از میکروفونت برمی‌گرده؛ «حذف اکو» رو توی تنظیمات روشن کن'); note('channel', t, 'mic'); toast(t); }
/** The same person as when the menu was opened, now. Numbers are lent anew after a reconnect, and a question may stand there for long. */
const nowOf = c => { const l = state?.clients || []; return l.find(x => x.id === c.id && x.uid === c.uid) || c.uid && l.find(x => x.uid === c.uid) || null; };
function stillHere(c) { const now = nowOf(c); if (!now) toast(tr('این فرد از سرور رفته')); return now; }
/** Gone, with a word for the others. The last one is kept, since it is often the same. */
async function awayText(was) {
  const t = (await ask(tr('چرا نیستی؟'), { value: was || prefs.awayText || '', ok: tr('ثبت کن'), placeholder: tr('مثلاً شام'), max: 80, here: true }))?.trim(); if (t == null) return; // 80: more is refused by the server
  prefs.awayText = t; save(); if (!state) return; net({ op: 'away', on: true, text: t });
}
function person(id, at) {
  const c = peers.get(id); if (!c) return; if (id !== state.me && (isBot(c) || c.bot)) return botMenu(c, at); const p = $('#pop'), close = () => p.hidePopover();
  if (id === state.me) p.replaceChildren(el('h2', { dir: 'auto' }, c.name),
    el('button.text', { ic: 'pic', onclick: () => { close(); pickFace(); } }, faceOf(c) ? tr('عوض کردن عکس') : tr('عکس بذار')),
    faceOf(c) ? el('button.text', { ic: 'bin', onclick: () => { close(); setFace(''); } }, tr('برداشتن عکس')) : '', seeFace(c, close),
    el('button.text', { ic: 'pen', onclick: async () => { close(); const name = (await ask(tr('اسم تازه'), { value: c.name, min: 3, max: 30 }))?.trim(); if (name == null) return; if (name.length < 3) return toast(tr('اسم باید حداقل ۳ حرف باشه')); wanted = { name, server: current }; net({ op: 'rename', name }); } }, tr('تغییر اسم')),
    el('label.row', {}, tr('تغییر صدا'), el('select', { onchange: e => setMorph(e.target.value) }, el('option', { value: '' }, tr('صدای خودم')), Object.entries(MORPHS).map(([k, t]) => el('option', { value: k, selected: k === prefs.audio.morph }, tr(t))))),
    game?.app ? el('button.text', { ic: 'game', onclick: () => { close(); invite(null); } }, tr('دعوت افراد کانال به {0}', game.name)) : '',
    el('button.text', { ic: 'mic', onclick: () => { close(); openDoctor(); } }, tr('صدام نمی‌ره')),
    el('button.text', { ic: c.away == null ? 'moon' : 'sun', onclick: () => { close(); net({ op: 'away', on: c.away == null, text: '' }); } }, c.away == null ? tr('نیستم') : tr('برگشتم')),
    el('button.text', { ic: 'pen', onclick: () => { close(); awayText(c.away); } }, c.away == null ? tr('نیستم، با متن…') : tr('عوض کردن متن…')),
    bossRow(c, close),
    el('button.text', { ic: 'key', onclick: async () => { close(); const token = await ask(tr('کلید مدیر'), { dir: 'ltr', ok: tr('ثبت کن'), hint: tr('همون کلیدی که سرور بار اول نشون داد، یا مدیر بهت داده.') }); if (token?.trim()) net({ op: 'key', token }); } }, tr('کلید مدیر دارم')));
  else {
    // Automatic unless the user says otherwise; only their word is stored.
    const self = (t, op, title = '') => el('.own', { title: title && tr(title) }, el('span', {}, tr(t)), Object.assign(seg(String(prefs[op][c.uid] ?? 'auto'), [['auto', tr('خودکار')], ['true', tr('روشن')], ['false', tr('خاموش')]], x => {
      const on = x === 'auto' ? null : x === 'true'; if (c.uid) { if (on == null) delete prefs[op][c.uid]; else prefs[op][c.uid] = on; } net({ op, id, on }); save(); }), { ariaLabel: tr(t) }));
    const v = Math.round((prefs.volumes[c.uid] ?? 1) * 100), out = el('output', {}, pct(v));
    p.replaceChildren(el('h2', { dir: 'auto' }, c.name), c.real && c.real !== c.name ? el('p', { dir: 'auto' }, tr('اسم خودش: {0}', iso(c.real))) : '', c.game ? el('p', { dir: 'auto' }, tr('بازی: {0}', c.game)) : '', c.groups.length ? el('p', { dir: 'auto' }, c.groups.join(tr('، '))) : '', ownSaid(c) ? el('p', {}, ownSaid(c)) : '',
      troubles.has(id) ? el('p.weak', {}, tr(TROUBLE[troubles.get(id)[0]]) + tr('؛ حدود {0} از صداش نمی‌رسه', pct(troubles.get(id)[1]))) : '', c.begs != null && !c.granted && c.begs ? el('p', { dir: 'auto' }, tr('اجازه‌ی حرف زدن می‌خواد') + ': ' + c.begs) : '', c.begs != null && !c.granted ? el('button.text', { ic: 'mic', onclick: () => { close(); net({ op: 'grant', id, on: true }); } }, tr('اجازه‌ی حرف زدن بده')) : '',
      el('label.row', {}, tr('صدا'), el('input', { type: 'range', min: 0, max: 200, step: 5, value: v, oninput: e => { const x = e.target.value / 100; out.textContent = pct(e.target.value); if (c.uid) prefs.volumes[c.uid] = x; net({ op: 'volume', id, volume: x }); save(); }, onchange: () => drawTiles() }), out),
      self('حذف نویز صداش', 'clean'), self('حذف اکوی صداش', 'undo', 'وقتی صدای خودت از میکروفونش برمی‌گرده'),
      el('label.row', { title: tr('وقتی صداش بم و گنگه') }, tr('شفاف کردن صداش'), el('input.sw', { type: 'checkbox', checked: !!prefs.bright[c.uid], onchange: e => { const on = e.target.checked; if (c.uid) { if (on) prefs.bright[c.uid] = true; else delete prefs.bright[c.uid]; } net({ op: 'bright', id, on }); save(); } })),
      ...(c.uid && inReach(c) ? whisperRow(c) : []),
      echoing.has(id) ? el('p', {}, tr('الان از میکروفونش اکو میاد')) : '',
      c.vox ? el('label.row', {}, tr('شنیدن ساندبوردش'), el('input.sw', { type: 'checkbox', checked: prefs.boards[c.uid] !== false, onchange: e => { const on = e.target.checked; if (c.uid) { if (on) delete prefs.boards[c.uid]; else prefs.boards[c.uid] = false; } net({ op: 'board', id, on: on && !ruled.has(id + ' ' + c.uid) }); save(); } })) : '',
      el('button.text', { ic: 'chat', onclick: () => { close(); openPerson(c.uid, id); } }, tr('پیام خصوصی')), seeFace(c, close),
      bringRow(c, close), bossRow(c, close), ...personRows(c.uid, c.real ?? c.name, close),
      el('button.text', { ic: 'zap', onclick: async () => { close(); const t = await ask(tr('به {0} سیخونک بزن', c.name), { ok: tr('سیخونک بزن'), placeholder: tr('بیا دیگه') }); const now = t != null && stillHere(c); if (now) net({ op: 'poke', id: now.id, text: t }); } }, tr('سیخونک')),
      game?.app ? el('button.text', { ic: 'game', onclick: () => { close(); invite(c); } }, tr('دعوت به {0}', game.name)) : '',
      c.app ? el('button.text', { ic: 'play', onclick: () => { close(); call('open_link', { url: 'steam://run/' + c.app }); } }, tr('باز کردن {0}', c.game)) : '',
      el('button.text', { ic: 'guard', onclick: () => moderate(c, at) }, tr('مدیریت…')));
  }
  place(p, at);
}

/* ---------- chat ---------- */
function log(k, m) { const l = begin(k), x = { at: new Date(), no: ++lineNo, ...m }; l.push(x); if (l.length > 400) l.shift(); remember(k, x); }
/** `icon` tells what happened before the line is read; `ev` is the same for the log of the server, which draws people. */
function note(k, text, icon, ev) { log(k, { note: true, text, icon, ev, dir: root.dir }); if (tab === k) drawChat(); }
function onChat(m) {
  m.uid ??= peers.get(m.from)?.uid; m.bot = peers.get(m.from)?.bot; if (m.name && !m.mine && !m.system) known(m); // numbers are lent anew after a reconnect
  if ((m.kind === 'private' || m.kind === 'poke') && !m.mine && !peers.has(m.from)) meetUnseen(m.from, m.uid);
  if (m.kind === 'poke') { ring('poke', tr('{0} سیخونک زد', m.name), brief(m.text || ''), m.peer); toast(tr('{0} سیخونک زد', m.name) + (m.text ? ': ' + brief(m.text) : '')); log(m.peer, m); }
  const k = m.kind === 'private' || m.kind === 'poke' ? m.peer : m.kind; if (k === 'channel' && voteSay(m)) return;
  if (!m.mine && !m.system && !m.bot && k !== 'server') mark(m.kind === 'poke' ? 'poke' : m.kind === 'private' ? 'pm' : names(plain(m.text)) ? 'call' : 'chat', { uid: m.uid, name: m.name, k: m.peer });
  if (!m.mine && !m.system && !m.bot) tellChat(k, m);
  if (m.kind !== 'poke') log(k, m); if (m.kind === 'channel' && !m.mine && !m.system) overSay('chat', null, m.name, m.text);
  if (!m.mine && !m.system && m.kind === 'private') ring('pm', tr('پیام از {0}', m.name), brief(m.text), k); else if (!m.mine && !m.system && m.kind === 'channel') ring('chat', tr('پیام تازه توی کانال'), `${m.name}: ${brief(m.text)}`, k);
  const seen = !small && tab === k && body.dataset.panel === 'chat' && !body.classList.contains('noside');
  if (!seen && !m.mine && !m.system) { fresh.add(k); if (m.kind === 'private') toast(`${m.name}: ${brief(m.text).slice(0, 90)}`); }
  tab === k ? drawChat() : drawTabs();
}
const plain = t => t.replace(SHOTS, (all, l, n) => shotOf(l) ? tr('عکس') : n).replace(/\[url=([^\]]*)\]([\s\S]*?)\[\/url\]/gi, (_, u, x) => x === u ? u : `${x} ${u}`).replace(/\[\/?(url|b|i|u|s|color|size|center|left|right|img|list|hr|\*)(=[^\]]*)?\]/gi, '');
/** For a toast, the bell, Windows and the overlay: a code is no reading. */
const brief = t => plain(t).replace(/voxt1\.[\w-]{20,}/g, tr('قالب سرور'));
const rich = t => plain(t).split(/((?:https?:\/\/|steam:\/\/(?:run|joinlobby)\/)[^\s<>"']+|voxt1\.[\w-]{20,})/).map((p, i) => i % 2 ? p.startsWith('voxt1.') ? el('button.play', { type: 'button', onclick: async () => { const l = state && await planOpen(p); if (l) planShow(l); else toast(planBad()); } }, tr('قالب سرور رو ببین')) : p.startsWith('steam:') ? el('button.play', { type: 'button', title: p, onclick: () => call('open_link', { url: p }) }, p.includes('joinlobby') ? tr('برو توی بازی') : tr('بازی رو باز کن')) : el('a', { href: '#', dir: 'ltr', title: LINK.test(p) ? p : '', 'data-url': p, onclick: e => { e.preventDefault(); openUrl(p); } }, LINK.test(p) ? inviteText(p) : p) : p);
const chatName = k => k === 'channel' ? tr('کانال') : k === 'server' ? tr('سرور') : peers.get(k)?.name || nameFor(chatUid.get(k), past?.list.get('u:' + chatUid.get(k))?.name || prefs.people[chatUid.get(k)]?.was) || chats.get(k)?.findLast(m => m.from === k || m.name && !m.mine)?.name || tr('رفته');
function drawTabs() {
  const own = [...chats.keys()].filter(k => typeof k === 'number');
  tabsLate = pressing; if (!pressing) $('#chatTabs').replaceChildren(...[...chats.keys()].map(k => { const b = el('button' + (fresh.has(k) ? '.new' : ''), { role: 'tab', ariaSelected: String(k === tab), dir: 'auto', onclick: () => { tab = k; drawChat(); $('#sayIn').focus(); } }, chatName(k));
    return typeof k === 'number' ? el('.ct', { onmousedown: e => { if (e.button === 1) { e.preventDefault(); closeChats([k]); } } }, b, el('button.x', { ariaLabel: tr('بستن {0}', chatName(k)), title: tr('بستن'), onclick: () => closeChats([k]) }, '✕')) : b; }),
    own.length > 1 ? el('button.all', { onclick: () => closeChats(own) }, tr('بستن همه')) : '');
  const n = $('#rail [aria-current=true]'), had = n?.querySelector('em'); if (n && (had?.textContent || '') !== (fresh.size ? fa(fresh.size) : '')) { had?.remove(); if (fresh.size) n.append(el('em', {}, fa(fresh.size))); }
  $('#unread').hidden = !fresh.size;
}
function closeChats(ks) { for (const k of ks) { shutChat(k); chats.delete(k); fresh.delete(k); chatUid.delete(k); if (tab === k) tab = 'channel'; } drawChat(); }
/** Someone who left and came back has a new number. Their conversation follows them instead of opening a second tab. */
const chatUid = new Map();
/** Who writes to us without being in the list: a program of the server, or somebody in a channel we cannot look into. Number → unique id, until the line is cut. */
const unseen = new Map(), uidAt = k => peers.has(k) ? peers.get(k).uid : unseen.get(k);
function meetUnseen(id, uid) { const had = chatUid.get(id), old = uid && [...chatUid].some(([k, u]) => u === uid && k !== id && !unseen.has(k) && !peers.has(k)) || chats.has(id) && had && had !== uid; unseen.set(id, uid); if (old) reunite([...peers.values(), { id, uid }]); if (uid) chatUid.set(id, uid); }
const keepUids = () => { for (const k of chats.keys()) if (typeof k === 'number') { const u = peers.get(k)?.uid; if (u) chatUid.set(k, u); } };
/** Numbers are lent anew after every connection. A chat follows its person; when somebody else has the number now, it waits under a number nobody gets. */
let parked = 0;
function reunite(clients) {
  const moves = [], here = tab;
  for (const [k, u] of chatUid) { if (!chats.has(k) || peers.get(k)?.uid === u) continue; const c = clients.find(c => c.uid === u); if (c || peers.has(k) || unseen.has(k) && unseen.get(k) !== u) moves.push([k, c ? c.id : --parked, u, chats.get(k), fresh.has(k)]); }
  if (!moves.length) return;
  for (const [k] of moves) { chats.delete(k); chatUid.delete(k); fresh.delete(k); }
  for (const [k, n, u, l, f] of moves) { const now = chats.get(n) || [], have = new Set(now.map(m => +m.at + m.text)); chats.set(n, [...l.filter(m => !have.has(+m.at + m.text)), ...now].sort((a, b) => a.at - b.at)); chatUid.set(n, u); if (f) fresh.add(n); if (here === k) tab = n; }
  drawChat();
}
/** A click on a Windows notification, perhaps an old one: only to the same person on the same server. */
function fromToast(c) {
  if (!c || !state || c.at !== current?.address) return; if (typeof c.k !== 'number') return openChat(c.k);
  if (c.uid) openPerson(c.uid, c.k); // who has left still has a talk
}
function words(m) { const l = m.vote ? [] : shotsIn(m.text), t = l.length ? noShots(m.text) : m.text; return [t || !l.length ? el('p', {}, m.kind === 'poke' ? tr('سیخونک: ') : '', rich(t)) : '', ...l.slice(0, 4).map(shotBox)]; }
const joins = (m, prev) => !m.note && !m.system && !!prev && !prev.note && !prev.system && prev.from === m.from && prev.uid === m.uid && m.at - prev.at < 3e5 && prev.at.toDateString() === m.at.toDateString();
/** `cont`: goes on under the same name. `time`: said at the end of a line of the log. */
function line(m, cont, time) {
  if (m.note || m.system) return el('p.note', m.note ? { dir: m.dir } : {}, m.icon && svg(I[m.icon]), el('span', m.note ? {} : { dir: 'auto' }, rich(m.text)), time && [' ', el('time', {}, time)]);
  const who = { name: m.name, uid: m.uid, bot: m.bot };
  const e = dye(el('.msg' + (cont ? '.cont' : ''), {}, cont ? null : av(who), el('div', {}, cont ? null : el('header', {}, el('span', { dir: 'auto' }, m.name), el('time', {}, fa(m.at.toTimeString().slice(0, 5)))), m.vote ? voteCard(m.vote) : words(m))), who); e.m = m; return e;
}
/** New lines are added at the end and the old ones stay as they are, so a selection survives while others write. */
let drawn = null;
/** `atEnd` (mini.js): the newest line is in sight. A log that is not on screen has no size, so what was true last counts. */
$('#log').addEventListener('scroll', e => { const l = e.target; if (l.clientHeight) atEnd = l.scrollHeight - l.scrollTop - l.clientHeight < 60; });
/** What is half written belongs to its talk, and never goes to others when the tab changes by itself. */
const drafts = new Map(); let draftOf = '';
function drawDraft() {
  const key = placeOf(current?.address) + ' ' + (pastKey(tab) ?? tab), i = $('#sayIn'); if (key === draftOf) return;
  if (i.value.trim()) drafts.set(draftOf, i.value); draftOf = key; i.value = drafts.get(key) || ''; drafts.delete(key);
}
function drawChat() {
  drawDraft();
  if (!small && body.dataset.panel === 'chat' && !body.classList.contains('noside')) fresh.delete(tab); readTalk();
  drawTabs(); const l = chats.get(tab) || [], box = $('#log');
  const same = drawn && drawn.tab === tab && drawn.lang === lang, had = new Map(); if (!same) box.replaceChildren();
  const rows = rowsOf(l, tab), want = new Set(rows.map(r => r[0])); for (const e of [...box.children]) if (e.key && want.has(e.key)) had.set(e.key, e); else e.remove();
  let at = box.firstChild; for (const [key, make] of rows) { const e = had.get(key); if (e) { if (e === at) at = e.nextSibling; else box.insertBefore(e, at); } else { const n = make(); n.key = key; box.insertBefore(n, at); } }
  if (!l.length) box.replaceChildren(el('p.empty', {}, tr('هنوز کسی چیزی ننوشته.')));
  drawn = { tab, lang };
  if (!same) atEnd = true; if (atEnd && box.clientHeight) box.scrollTop = box.scrollHeight;
  shotTray(); $('#more').hidden = tab !== 'channel'; $('#sayIn').placeholder = tab === 'channel' ? tr('پیام به افراد کانال') : tab === 'server' ? tr('پیام به کل سرور') : tr('پیام به {0}', chatName(tab));
}
function openChat(k) { begin(k); tab = k; panel('chat', true); $('#sayIn').focus(); }
/** A talk with a person, never with a number alone: that one may belong to somebody else by now, or after the line is back. Whoever is not here gets a number nobody has, until `reunite` finds them. */
function openPerson(uid, id) {
  if (!uid) { if (!lost && peers.has(id)) openChat(id); return; }
  let k = id != null && uidAt(id) === uid ? id : [...peers.values()].find(p => p.uid === uid)?.id ?? [...chatUid].find(([, u]) => u === uid)?.[0]; if (k == null) chatUid.set(k = --parked, uid); openChat(k);
}
/** A server takes about a thousand bytes per message; longer text goes out in pieces, cut between words. */
function pieces(t) {
  const size = x => new TextEncoder().encode(x).length, out = []; let cur = '';
  for (const w of t.split(/(?<=\s)/)) { let rest = w; if (size(cur + rest) > 1000) { if (cur.trim()) out.push(cur.trimEnd()); cur = ''; while (size(rest) > 1000) { let n = 1000; while (size(rest.slice(0, n)) > 1000) n -= 50; out.push(rest.slice(0, n)); rest = rest.slice(n); } } cur += rest; }
  if (cur.trim()) out.push(cur.trimEnd()); return out;
}
/** Texts on their way: number → the message and which piece of it. The server says only what it refuses. */
const sent = new Map(); let sayNo = 0;
/** What came back and still stands in the field, for each talk: { put: as it stands there, all: [number, text, message] }. */
const back = new Map(); let backAt = 0, backWhy;
/** Not sent: the text goes back to where it was written, before what was begun since. Several come back in the order they were written, each on a line of its own, and are told once. */
function onSaid({ no, code, detail }) {
  const [s, i] = sent.get(no) || []; if (!s) return; sent.delete(no);
  if (code !== backWhy || Date.now() - backAt > 2000) toast(code === 'offline' ? tr('پیامت فرستاده نشد؛ دوباره بفرستش') : errText({ code: code || '', detail: detail || '' })); backWhy = code; backAt = Date.now();
  const f = $('#sayIn'), here = s.key === draftOf, now = here ? f.value : drafts.get(s.key) || ''; let b = back.get(s.key), rest = b && now.startsWith(b.put) ? now.slice(b.put.length) : null;
  // Sent again or changed by hand: what stands there now is the user's own.
  if (rest == null || /^\S/.test(rest)) { back.set(s.key, b = { put: '', all: [] }); rest = now && '\n' + now; }
  b.all.push([no, s.all[i], s]); b.all.sort((x, y) => x[0] - y[0]); b.put = b.all.map(([, t, m], n) => (n ? b.all[n - 1][2] === m ? ' ' : '\n' : '') + t).join('');
  if (here) f.value = b.put + rest; else drafts.set(s.key, b.put + rest);
}
$('#say').onsubmit = e => {
  e.preventDefault(); const text = $('#sayIn').value.trim(); if (!text && !pending) return; if (lost || !state) return toast(tr(lost ? 'اتصال قطع شد؛ داره دوباره وصل می‌شه…' : 'داره وصل می‌شه…')); if (tab === 'channel') sendShot(); if (!text) return;
  const priv = typeof tab === 'number', to = tab; if (priv && !peers.has(tab) && !unseen.has(tab)) return toast(tr('این فرد از سرور رفته'));
  const all = pieces(text); if (all.length > 5) return toast(tr('پیام خیلی بلنده؛ کوتاه‌ترش کن'));
  const at = placeOf(current?.address), who = priv && uidAt(to), s = { key: draftOf, all }; back.delete(draftOf);
  all.forEach((t, i) => { const no = ++sayNo; sent.set(no, [s, i]); if (sent.size > 60) sent.delete(sent.keys().next().value);
    const go = () => { if (lost || !state || placeOf(current?.address) !== at || priv && uidAt(to) !== who) return onSaid({ no, code: 'offline' }); net({ op: 'say', target: priv ? 'private' : to, id: priv ? to : 0, text: t, no }); }; i ? setTimeout(go, i * 350) : go(); }); $('#sayIn').value = ''; atEnd = true; $('#log').scrollTop = 1e9;
};
$('#sayIn').onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); $('#say').requestSubmit(); } };
async function copy(t, said) {
  try { await navigator.clipboard.writeText(t); } catch { const a = el('textarea', { value: t, style: 'position:fixed;opacity:0' }), host = document.querySelector('dialog[open]') || body; host.append(a); a.select(); document.execCommand('copy'); a.remove(); }
  toast(said || tr('کپی شد'));
}
/** A line of the log as text: without the letter in the picture. */
const saidIn = x => { const c = x.cloneNode(true); c.querySelector('.evp')?.remove(); c.querySelector('time')?.before(' '); return c.textContent.replace(/\s+/g, ' ').trim(); };
/** Fields keep the menu of Windows (cut, copy, paste). In the chat there is a small one of our own. */
addEventListener('contextmenu', e => {
  if (e.target.closest('input:not([type=range],[type=checkbox]),textarea')) return;
  e.preventDefault(); const at = e.target.closest('#log .msg,#log .note,#log .ev,#log .day'); if (!at) return;
  const p = $('#pop'), sel = String(getSelection()).trim(), a = e.target.closest('a'), link = a && (a.dataset.url ?? a.textContent), pic = e.target.closest('.shot'), b = (ic, t, v) => el('button.text', { ic, onclick: () => { p.hidePopover(); copy(v); } }, t);
  p.replaceChildren(...[pic && at.m?.uid && at.m.uid === mine()?.uid && !shots.get(pic.s.key)?.gone && el('button.text.del', { ic: 'bin', onclick: () => { p.hidePopover(); dropShot(pic.s); } }, tr('پاک کردن عکس از سرور')), sel && b('copy', tr('کپی بخش انتخاب‌شده'), sel), link && b('web', tr('کپی لینک'), link), b('copy', tr('کپی پیام'), at.m ? plain(at.m.text) : saidIn(at)), b('list', tr('کپی کل گفتگو'), [...$('#log').children].map(x => x.m ? `${x.m.name}: ${plain(x.m.text)}` : saidIn(x)).join('\n'))].filter(Boolean));
  place(p, { getBoundingClientRect: () => ({ right: e.clientX + 130, top: e.clientY - 28 }) });
});
const iso = t => '\u2068' + t + '\u2069'; // keeps a Latin name from flipping the sentence
const roomName = id => { const n = state?.channels.find(c => c.id === id)?.name || ''; return spacer(n)?.[2].trim() || n || tr('یه کانال دیگه'); };
function onPeople(p) {
  p.uid ??= peers.get(p.id)?.uid; const out = p.why === 'KickChannel' && p.what === 'moved'; const self = p.by && p.by === p.name; if (p.id !== state?.me) known(p); if (p.by) p.by = self ? p.name : p.byUid === mine()?.uid ? p.by : nameFor(p.byUid, p.by);
  const here = mine()?.channel, nm = iso(p.name), by = p.by ? ` (${iso(p.by)})` : '', left = { KickServer: tr('رو از سرور انداختن بیرون'), KickServerBan: tr('رو بن کردن'), LostConnection: tr('اتصالش قطع شد') }[p.why];
  // The server tab keeps the whole log; the channel tab only what happens around you.
  const kick = /^Kick/.test(p.why || ''), end = kick ? (p.why === 'KickServerBan' && p.secs != null ? tr('، ') + banLength(p.secs) : '') + because(p) : '';
  note('server', out ? `${nm} ${tr('رو از کانال انداختن بیرون')}${by}${end}` : p.what === 'joined' ? tr('{0} وصل شد', nm) : p.what === 'left' ? `${nm} ${left || tr('از سرور رفت')}${by}${end}` : tr('{0} رفت به {1}', nm, iso(roomName(p.channel))) + (p.by && p.by !== p.name ? by : ''), kick ? 'ban' : p.what === 'joined' ? 'come' : p.what === 'moved' ? 'move' : 'go',
    { what: p.what, uid: p.uid, name: p.real ?? p.name, bot: p.bot || isBot(p), room: p.what === 'moved' ? roomName(p.channel) : '', why: p.what === 'left' || out ? p.why : undefined, by: p.by && !self ? p.by : '', end });
  if (out && p.id === state?.me) { const t = tr('از کانال {0} انداختنت بیرون', iso(roomName(p.from))) + by + end; thrown = p.channel; toast(t); note('channel', t, 'ban'); }
  if (p.id === state?.me && p.what === 'moved' && p.by && !self) mark('moved', { name: roomName(p.channel) });
  if (p.id === state?.me && p.what === 'moved') ring('join', tr('وارد {0} شدی', iso(roomName(p.channel)))); // your own steps are heard, too
  if (!here || p.id === state.me) return; const pal = p.what === 'joined' && kept(p.uid) && !prefs.notify.off.includes('friend');
  // A moment later the game is known, and the channel they really went to.
  if (pal) mark('on', { uid: p.uid, name: p.name }); const bot = p.bot || isBot(p) || peers.get(p.id)?.bot;
  if (pal) setTimeout(() => { const c = peers.get(p.id); if (c) friendCame(p.uid, p.name, [roomName(c.channel), c.game && tr('بازی: {0}', c.game)].filter(Boolean).join(' · ')); }, 600);
  if (p.what !== 'left' && p.channel === here) { note('channel', tr('{0} اومد', nm), 'come'); if (!bot) mark('come', { uid: p.uid, name: p.name }); if (!isBot(p)) overSay('come', 'come', '', tr('{0} اومد', nm)); if (!pal) ring('join', tr('{0} اومد', p.name)); } else if ((p.what === 'moved' && p.from === here) || (p.what === 'left' && p.channel === here)) { note('channel', tr('{0} رفت', nm), 'go'); if (!bot) mark('go', { uid: p.uid, name: p.name }); if (!isBot(p)) overSay('come', 'go', '', tr('{0} رفت', nm)); ring('leave', tr('{0} رفت', p.name)); }
}

/* ---------- soundboard ---------- */
const keyName = k => !k ? '' : [k.ctrl && 'Ctrl', k.alt && 'Alt', k.shift && 'Shift', k.name].filter(Boolean).join(' + ');
let playing = [];
const kindOf = p => p.kind || PADS.find(d => d.path === p.path)?.kind || 'mine', kindName = k => Object.hasOwn(KINDS, k) ? tr(KINDS[k]) : k.replace(/^=/, ''); // a group of the user named like one of our keys is kept as =key
/** Ours first, also while they are empty, so one sees where a sound can go; then those of the user. */
const kinds = () => { const has = new Set(prefs.pads.map(kindOf)); return [...Object.keys(KINDS).filter(k => has.has(k) || (k !== 'mine' && k !== 'own')), ...[...has].filter(k => !Object.hasOwn(KINDS, k)).sort((a, b) => a.localeCompare(b))]; };
/** Sounds from myinstants.com, in place of the groups. No group can be called this. */
const FIND = '\0', builtin = p => !!p.path?.startsWith('builtin:'), ready = p => builtin(p) || (p.id in LINKS && kindOf(p) === 'own'); // ready: came with the app
/** The first sounds, for the tile beside the call: what the user brought comes before what came with the app. */
const firstPads = () => [...prefs.pads].sort((a, b) => ready(a) - ready(b)).slice(0, 6);
let kind = '', into = '', found = { q: null, page: 0, list: [], more: false, busy: false, bad: false }, findT, findNo = 0; const loading = new Set();
/** What is on screen: one group, or whatever fits the words in the search. What was brought by hand stands in its group, the groups in their order. A word of signs only, like 😂, is looked for as it is. */
const typed = () => kind === FIND ? [] : $('#find input').value.trim().split(/\s+/).filter(Boolean).map(raw => ({ raw, s: flat(raw).s }));
const shown = () => { const w = typed(); return kinds().filter(k => !kind || k === kind).flatMap(k => prefs.pads.filter(p => kindOf(p) === k)).filter(p => { const n = padName(p), s = flat(n).s; return w.every(x => x.s ? s.includes(x.s) : n.includes(x.raw)); }); };
/** The shape of a sound, and how far it has played. */
const shapeOf = p => SHAPES[builtin(p) ? p.path.slice(7) : p.src?.split('/').pop().replace(/\.mp3$/, '')] || p.shape;
const reeds14 = (s, n) => [...(s || '22222222222222')].slice(0, n).map((c, i) => { const h = 1 + c * 1.1; return `M${1.5 + i * 5} ${12 - h}V${12 + h}`; }).join('');
function shapeSvg(p) { const s = svg([reeds14(shapeOf(p), 14), '']); s.setAttribute('viewBox', '0 0 68 24'); s.classList.add('shape'); return s; }
const playedTo = (b, far) => { const p = prefs.pads.find(p => p.id === b.dataset.id); if (p) b.querySelector('.shape').lastChild.setAttribute('d', far == null ? '' : reeds14(shapeOf(p), Math.ceil(far * 14))); };
/** Sounds of the user have no shape yet: looked at once, one after the other, while the soundboard is open. */
const shapeless = new Set(); let shaping = false;
async function findShapes() {
  if (shaping) return; shaping = true; let p, some = false;
  while (body.dataset.panel === 'fx' && (p = prefs.pads.find(p => p.path && !shapeOf(p) && !shapeless.has(p.path)))) {
    const s = await call('fx_shape', { path: p.path }).catch(() => ''); if (!/^\d{14}$/.test(s)) { shapeless.add(p.path); continue; }
    p.shape = s; some = true; for (const b of $('#pads').querySelectorAll('.pad')) if (b.dataset.id === p.id) b.querySelector('.shape').replaceWith(shapeSvg(p));
  }
  shaping = false; if (some) save();
}
function drawPads() {
  if (state) drawTiles();
  const ks = kinds(), web = kind === FIND, n = k => prefs.pads.filter(p => !k || kindOf(p) === k).length; if (!web && !ks.includes(kind)) kind = '';
  const q = $('#find input').value.trim(), l = web ? [] : shown(), row = $('#kinds'), had = row.contains(document.activeElement);
  const pick = k => { into = kind = k; drawPads(); if (k) stock(k); $('#pads').scrollTop = 0; };
  row.hidden = web; $('#shelf').hidden = $('#fxBack').hidden = !web; $('#fxTalk').hidden = web; $('#fxLuck').hidden = web || l.length < 2;
  $('#pFx h2').textContent = tr(web ? 'پیدا کردن صدا' : 'ساندبورد'); const say = tr(web ? 'یه اسم یا لینک بنویس' : 'جستجوی صدا'); $('#find input').placeholder = say; $('#find input').ariaLabel = say;
  // Groups with something in them come first. An empty one stays, so one sees where a sound can go.
  row.replaceChildren(...['', ...ks.filter(n), ...ks.filter(k => !n(k))].map(k => el('button' + (k && !n(k) ? '.none' : ''), { ariaPressed: String(k === kind), dir: 'auto', onclick: () => pick(k) }, el('span', {}, k ? kindName(k) : tr('همه')), n(k) ? el('small', {}, fa(n(k))) : '')));
  if (!web && (row.kind !== kind || had)) { row.kind = kind; const b = row.querySelector('[aria-pressed=true]'); b.scrollIntoView({ block: 'nearest', inline: 'nearest' }); if (had) b.focus({ preventScroll: true }); }
  if (web) return drawFound();
  const one = p => { const b = el('button.pad' + (playing.includes(p.id) ? '.on' : ''), { onclick: () => hit(p), oncontextmenu: e => { e.preventDefault(); padMenu(p, b); }, title: tr('راست‌کلیک: تنظیم این صدا'), ariaBusy: loading.has(p.src) ? 'true' : null }, shapeSvg(p), el('span' + (/\S{10}/.test(padName(p)) ? '.long' : ''), { dir: 'auto' }, padName(p)), p.key ? el('kbd', {}, keyName(p.key)) : ''); b.dataset.id = p.id; return b; };
  $('#pads').replaceChildren(...l.map(one),
    ...(l.length ? [] : [el('p.empty', {}, tr(q ? 'صدایی با این اسم نداری.' : kind ? 'این دسته هنوز خالیه.' : 'هنوز صدایی نداری.'), q ? '' : el('button.text', { onclick: () => toWeb() }, tr('پیدا کردن توی وب')))]),
    q ? el('button.web', { onclick: () => toWeb(q) }, svg(I.globe), el('span', {}, tr('پیدا کردن «{0}» توی وب', iso(q)))) : '');
  findShapes();
}
let seeking = false; // the search looks in all groups when it begins, and leads back to the one before when it is over
/** To the sounds of the web, with what was typed, and back to the group that was open before. */
function toWeb(q = '') {
  const f = $('#find input'); kind = FIND; f.value = q || (found.q && found.q[0] !== '#' ? found.q : ''); drawPads(); $('#pads').scrollTop = 0; f.focus(); if (q ? q !== found.q : found.q == null) look(q);
}
function offWeb() { clearTimeout(findT); $('#find input').value = ''; seeking = false; kind = into; drawPads(); if (kind) stock(kind); $('#pads').scrollTop = 0; }
/** All sounds, whatever was searched for before. */
function allPads() { into = ''; offWeb(); }
const SHELF = { '': 'پرطرفدار', '#memes': 'میم', '#reactions': 'واکنش', '#games': 'بازی', '#movies': 'فیلم', '#anime & manga': 'انیمه', '#viral': 'وایرال', '#sound effects': 'افکت', '#sports': 'ورزش' };
function drawFound() {
  const on = $('#shelf [aria-pressed=true]') === document.activeElement;
  $('#shelf').replaceChildren(...Object.entries(SHELF).map(([q, t]) => el('button', { type: 'button', ariaPressed: String(q === found.q), onclick: e => { e.currentTarget.focus(); $('#find input').value = ''; clearTimeout(findT); look(q); $('#pads').scrollTop = 0; $('#shelf [aria-pressed=true]')?.focus(); } }, tr(t))));
  if (on) $('#shelf [aria-pressed=true]')?.focus();
  const has = new Set(prefs.pads.filter(p => !ready(p)).map(p => p.src)), top = $('#pads').scrollTop, was = document.activeElement?.closest?.('.hit')?.dataset.id, at = document.activeElement?.className;
  const one = f => { const id = '~t' + f.url, own = has.has(f.url); return el('.hit' + (playing.includes(id) ? '.on' : ''), {},
    el('button.try', { title: tr('فقط خودت می‌شنوی'), ariaBusy: loading.has(f.url) ? 'true' : null, onclick: async () => { if (loading.has(f.url)) return; const busy = v => { loading[v ? 'add' : 'delete'](f.url); const b = [...$('#pads').querySelectorAll('.hit')].find(h => h.dataset.id === id)?.firstChild; if (b) b.ariaBusy = v; }; busy('true'); try { await call('sound_try', { url: f.url }); pollFx(); } catch { toast(tr('«{0}» پخش نشد', f.name)); } busy(null); } }, svg(I.play), el('span', { dir: 'auto' }, f.name)),
    el('button.take', { disabled: own || taking.has(f.url), onclick: e => { const b = e.currentTarget; whichGroup(b, k => take(f, b, k)); } }, own ? tr('اضافه شده') : tr('اضافه کن'))); };
  const list = found.list.map((f, i) => { const e = one(f); e.dataset.id = '~t' + f.url; return e; });
  $('#pads').replaceChildren(...list,
    found.busy ? el('p.empty', { role: 'status' }, tr('داره می‌گرده…')) : found.bad ? el('p.empty', { role: 'status' }, tr({ refused: 'سایت این اتصال رو قبول نکرد', unreachable: 'به سایت وصل نشد' }[found.bad] || 'سایت جواب نداد'), el('button.text', { onclick: () => look(found.q, found.page + 1) }, tr('دوباره'))) : !list.length ? el('p.empty', { role: 'status' }, tr('چیزی پیدا نشد')) : found.more ? el('button.text.more', { onclick: () => look(found.q, found.page + 1) }, tr('بیشتر')) : '',
    el('button.text.more', { onclick: () => call('open_link', { url: 'https://www.myinstants.com/' }) }, tr('از سایت {0}', 'myinstants.com')));
  $('#pads').scrollTop = top; if (was) [...$('#pads').querySelectorAll('.hit')].find(e => e.dataset.id === was)?.querySelector(at === 'take' ? 'button.take:enabled,button.try' : 'button.try')?.focus();
}
/** Asks the site. An answer that comes after the next question is thrown away. */
async function look(q, page = 1) {
  const no = ++findNo, f = document.activeElement, keys = kind === FIND && $('#pads').contains(f) && !f.closest('.hit'), n = page > 1 ? found.list.length : 0; found = { q, page, list: page > 1 ? found.list : [], more: false, busy: true, bad: false }; if (kind === FIND) drawPads();
  let bad = false; const l = await call('sound_find', { q, page }).catch(e => { bad = String(e) || 'broken'; return null; }); if (no !== findNo) return;
  const fresh = (l || []).filter(f => !found.list.some(o => o.url === f.url)); found = { ...found, page: l ? page : page - 1, list: [...found.list, ...fresh], more: fresh.length > 0, busy: false, bad }; if (kind !== FIND) return; drawPads();
  if (keys && document.activeElement === document.body) ($('#pads').querySelectorAll('.hit .try')[n] || $('#pads .text'))?.focus({ preventScroll: true });
}
/** Asks for the group first; the one that was open before the search is marked. */
function whichGroup(b, then) {
  const m = $('#pop'), to = k => { m.hidePopover(); if (k) then(k); };
  m.replaceChildren(el('h2', {}, tr('به کدوم دسته اضافه بشه؟')), ...groups().filter(k => k !== 'own').map(k => el('button.text', { dir: 'auto', ariaCurrent: k === into ? 'true' : null, onclick: () => to(k) }, kindName(k))),
    el('button.text', { ic: 'plus', onclick: async () => { m.hidePopover(); to(await newGroup()); } }, tr('دسته‌ی تازه…')));
  place(m, b); (m.querySelector('[aria-current]') || m.querySelector('button')).focus();
}
const taking = new Set(); // links on their way into a group
async function take(f, b, to) {
  if (taking.has(f.url)) return; taking.add(f.url); b.disabled = true; try { const path = await call('sound_keep', { url: f.url }); if (!prefs.pads.some(p => p.src === f.url && !ready(p))) prefs.pads.push({ id: crypto.randomUUID(), kind: to, name: f.name, path, src: f.url, volume: .8 }); save(); toast(tr('به «{0}» اضافه شد', kindName(to))); }
  catch { toast(tr('«{0}» دانلود نشد', f.name)); }
  taking.delete(f.url); drawPads();
}
$('#find').prepend(svg(I.find)); for (const [b, ic] of [['#fxBack', 'back'], ['#fxLuck', 'dice'], ['#fxTalk', 'scissors'], ['#fxAdd', 'plus']]) $(b).append(svg(I[ic])); $('#fxLocal').before(svg(I.ear)); $('#pFx .foot').prepend($('#pFx .foot svg'));
$('#fxBack').onclick = () => { offWeb(); $('#find input').focus(); };
// The groups stand in one line: the wheel moves it sideways.
for (const r of ['#kinds', '#shelf']) $(r).addEventListener('wheel', e => { const r = e.currentTarget; if (e.deltaX || e.ctrlKey || r.scrollWidth <= r.clientWidth) return; e.preventDefault(); r.scrollLeft += getComputedStyle(r).direction === 'rtl' ? -e.deltaY : e.deltaY; }, { passive: false });
$('#find').onsubmit = e => { e.preventDefault(); clearTimeout(findT); const q = $('#find input').value.trim(); if (kind === FIND) look(q); else if (q) { const b = $('#pads .pad'); if (b) b.focus(); else toWeb(q); } };
$('#find input').onkeydown = e => { if (e.key !== 'Escape' || e.isComposing) return; if (kind === FIND) offWeb(); else if (e.target.value) { e.target.value = ''; e.target.oninput(e); } else return; e.preventDefault(); e.stopPropagation(); };
$('#find input').oninput = e => { clearTimeout(findT); if (kind !== FIND) { const q = !!e.target.value.trim(); if (!q) kind = into; else if (!seeking) kind = ''; seeking = q; drawPads(); if (!q && kind) stock(kind); $('#pads').scrollTop = 0; return; } findT = setTimeout(() => { const q = e.target.value.trim(); if (q !== found.q && !(!q && found.q?.[0] === '#')) look(q); }, 600); };
$('#fxTalk').onclick = clipTalk;
$('#fxLuck').onclick = () => { const l = shown().filter(p => !playing.includes(p.id)); if (l.length) hit(l[Math.floor(Math.random() * l.length)]); };
const pressed = new Set();
async function hit(p) {
  if (!mayHere('b')) return noPads();
  if (muted) return toast(tr('میکروفونت بسته‌ست؛ صدا به کسی نمی‌رسه'));
  const play = () => call('fx', { id: p.id, path: p.path, volume: p.volume }).then(() => { pollFx(); return true; }, () => false);
  if (p.path && await play()) return; if (!p.src) return toast(tr('«{0}» پخش نشد. شاید فایلش جابه‌جا شده', padName(p)));
  // Not here yet, or its file is gone. A joke that comes late is none: then it only says that it is there now.
  if (pressed.has(p.id)) return; pressed.add(p.id); const at = performance.now(); if (!bringing.has(p)) p.path = ''; const ok = await bring(p); pressed.delete(p.id);
  if (!prefs.pads.includes(p)) return; if (!mayHere('b')) return noPads(); if (!ok) return toast(tr('«{0}» از سایت دانلود نشد', padName(p)));
  if (performance.now() - at > 2500 || muted || !state) return toast(tr('«{0}» حاضره؛ دوباره بزن', padName(p))); if (!await play()) toast(tr('«{0}» پخش نشد', padName(p)));
}
/** Fetches the clip of a pad that is only a link so far. */
const bringing = new Map();
function bring(p) { if (p.path || !p.src) return Promise.resolve(!!p.path); if (!bringing.has(p)) bringing.set(p, fetchPad(p).finally(() => bringing.delete(p))); return bringing.get(p); }
async function fetchPad(p) {
  const busy = v => { loading[v ? 'add' : 'delete'](p.src); for (const b of document.querySelectorAll('#pads .pad,.fxw button')) if (b.dataset.id === p.id) b.ariaBusy = v; };
  busy('true'); try { p.path = await call('sound_keep', { url: p.src }); save(); } catch { /* the caller says so */ } busy(null); return !!p.path;
}
let fxT; async function pollFx() { clearTimeout(fxT); const l = (await call('fx_playing')).filter(x => x[0] !== '~'), n = l.map(x => x[0]), far = new Map(l); if (n.join() !== playing.join()) { playing = n; if (state) drawTiles(); for (const b of $('#pads').querySelectorAll('.pad,.hit')) b.classList.toggle('on', n.includes(b.dataset.id)); } for (const b of $('#pads').querySelectorAll('.pad.on,.pad:has(.shape path:last-child[d^=M])')) playedTo(b, far.get(b.dataset.id)); if (n.length) fxT = setTimeout(pollFx, 150); }
/** Every group a sound can be put into, and a new one: its key, or nothing if the user thought better of it. */
const groups = () => [...new Set([...Object.keys(KINDS), ...kinds()])];
async function newGroup() { const n = (await ask(tr('اسم دسته'), { ok: tr('بساز') }))?.trim(); return n && (groups().find(k => kindName(k) === n) || (Object.hasOwn(KINDS, n) || n[0] === '=' ? '=' + n : n)); }
/** Whoever opens a group gets its clips one after the other, so that a press is heard at once. Stops with the group, or when three in a row do not come; one that is gone from the site does not hold up the others. */
async function stock(k) { let bad = 0; for (const p of prefs.pads.filter(p => kindOf(p) === k && p.src && !p.path)) { if (kind !== k) return; if (!prefs.pads.includes(p)) continue; if (await bring(p)) bad = 0; else if (++bad > 2) return; } }
function padMenu(p, at) {
  const m = $('#pop'), close = () => m.hidePopover();
  m.replaceChildren(el('h2', { dir: 'auto' }, padName(p)), el('label.row', {}, tr('بلندی'), el('input', { type: 'range', min: 0, max: 1.5, step: .05, value: p.volume, oninput: e => { p.volume = +e.target.value; save(); } })),
    el('button.text', { ic: 'pen', onclick: async () => { close(); const n = await ask(tr('اسم صدا'), { value: padName(p) }); if (n?.trim()) { p.name = n.trim(); save(); drawPads(); } } }, tr('تغییر اسم')),
    el('label.row', {}, tr('دسته'), el('select', { onkeydown: e => { if (/^Arrow(Up|Down)$/.test(e.key) && !e.target.matches(':open')) { e.preventDefault(); e.target.showPicker(); } }, onchange: async e => { const v = e.target.value; close(); const to = v || await newGroup(); if (!to) return; p.kind = to; if (kind) into = kind = p.kind; save(); drawPads(); } },
      ...groups().map(k => el('option', { value: k, selected: k === kindOf(p) }, kindName(k))), el('option', { value: '' }, tr('دسته‌ی تازه…')))),
    el('button.text', { ic: 'keys', onclick: async e => { const b = e.currentTarget; if (b.rec) return; b.rec = true; b.textContent = tr('کلیدش رو بزن…'); const k = await grab(b); if (k !== undefined) p.key = k; sameKey(k); save(); pushKeys(); drawPads(); close(); } }, p.key ? tr('کلید: {0}', keyName(p.key)) : tr('کلید میانبر')),
    el('button.text', { ic: 'come', onclick: () => { close(); prefs.enter = prefs.enter === p.id ? '' : p.id; if (prefs.enter) bring(p); save(); drawPads(); if (prefs.enter) toast(tr('از این به بعد با «{0}» وارد می‌شی', padName(p))); } }, prefs.enter === p.id ? tr('حذف از صدای ورودم') : tr('انتخاب به‌عنوان صدای ورودم')),
    el('button.text.del', { ic: 'bin', onclick: () => { close(); if (prefs.enter === p.id) prefs.enter = ''; prefs.pads.splice(prefs.pads.indexOf(p), 1); if (p.src && p.path && !prefs.pads.some(x => x.path === p.path)) call('sound_drop', { path: p.path }); if (p.talk) call('talk_gone', { path: p.path }); save(); pushKeys(); drawPads(); } }, tr('حذف')));
  place(m, at);
}
/** Files go to the group on screen; where there is none, it is asked for first. */
$('#fxAdd').onclick = e => {
  const b = e.currentTarget, m = $('#pop'); m.replaceChildren(el('h2', {}, tr('افزودن صدا')),
    el('button.text', { ic: 'plus', onclick: () => { m.hidePopover(); if (kind && kind !== FIND && kind !== 'own') addFiles(kind); else whichGroup(b, addFiles); } }, tr('فایل از کامپیوتر…')),
    el('button.text', { ic: 'globe', onclick: () => { m.hidePopover(); if (kind === FIND) $('#find input').focus(); else toWeb(typed().length ? $('#find input').value.trim() : ''); } }, tr('پیدا کردن توی وب')));
  place(m, b); m.querySelector('button').focus();
};
async function addFiles(to) {
  const files = await call('pick'); if (!files.length) return; $('#find input').value = ''; seeking = false; into = kind = to;
  for (const path of files) prefs.pads.push({ id: crypto.randomUUID(), kind: to, name: path.split(/[\\/]/).pop().replace(/\.[^.]+$/, ''), path, volume: .8 });
  save(); drawPads();
}

/* ---------- hotkeys ---------- */
/** Resolves to a key, null for "none" (Backspace), undefined when cancelled (Esc, or a click beside the button `at`). */
function grab(at) {
  call('set_keys', { keys: [] });
  return new Promise(res => {
    let up; const done = v => { if (up) removeEventListener('keyup', up, true); removeEventListener('keydown', kd, true); removeEventListener('mousedown', md, true); removeEventListener('blur', off); res(v); }, off = () => done(undefined); // in another window no key would reach us, and all the others would stay off
    addEventListener('blur', off);
    const kd = e => { e.preventDefault(); e.stopPropagation(); if (e.code === 'Escape') return done(undefined); if (e.code === 'Backspace') return done(null);
      const solo = /^(Control|Shift|Alt|Meta)/.test(e.code); if (solo) { if (up) removeEventListener('keyup', up, true); up = u => { if (u.code === e.code) { done({ vk: e.keyCode, name: e.code.replace(/(Left|Right)$/, '') }); } }; addEventListener('keyup', up, true); return; }
      done({ vk: e.keyCode, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, name: e.code.replace(/^(Key|Digit)/, '').replace('Numpad', 'Num ') }); };
    const md = e => { if (e.button === 0 || e.button === 2) { if (at && !at.contains(e.target)) done(undefined); return; } e.preventDefault(); done({ vk: { 1: 4, 3: 5, 4: 6 }[e.button], name: 'Mouse ' + (e.button + 1) }); };
    addEventListener('keydown', kd, true); addEventListener('mousedown', md, true);
  });
}
/** One key for two things does both. That may be wanted, so it is only said. */
function sameKey(k) {
  const same = v => v && v !== k && v.vk === k.vk && ['ctrl', 'alt', 'shift'].every(m => !v[m] === !k[m]); if (!k) return;
  const l = [...Object.entries(prefs.keys).filter(([, v]) => same(v)).map(([a]) => tr(VK[a])), ...prefs.pads.filter(p => same(p.key)).map(padName)]; if (l.length) toast(tr('کلید {0} برای این هم تنظیم شده: {1}', iso(keyName(k)), iso(l.join(tr('، ')))));
}
function pushKeys() {
  const k = Object.entries(prefs.keys).filter(([, v]) => v).map(([action, v]) => ({ action, ...v })); for (const p of prefs.pads) if (p.key) k.push({ action: 'pad:' + p.id, ...p.key });
  call('set_keys', { keys: k });
}
function onHotkey(a) { if (a === 'ptt') { if (latched) setLatch(false); if (prefs.audio.mode === 'ptt') talkKey(); return; } if (a === 'mute') setMute(!muted); else if (a === 'deaf') setDeaf(!deaf); else if (a === 'over') overToggle(); else if (a === 'morph') morphKey(); else if (a === 'again') sayAgain(); else if (a === 'clip') clipTalk(); else if (a === 'whisper') { whisperKey(); talkKey(); } else if (a.startsWith('pad:') && state) { const p = prefs.pads.find(p => 'pad:' + p.id === a); if (p) hit(p); } }

/* ---------- music ---------- */
let musicSig = '', botSongs = 0, botAll = 0; // what is in the queue while the bot is away: still to come, and all
function onMusic(m) {
  if (m.state === 'off') { if (m.code && m.code !== 'None') toast(m.code === 'ClientNicknameInuse' ? tr('اسم بات رو یکی دیگه برداشته. یه اسم دیگه انتخاب کن') : tr('بات وصل نشد: {0}', errText(m))); m = { state: 'off' }; }
  // Whenever the sound of a program begins to go out, also after a pause of days: nobody should send it without knowing.
  const sends = m => m.state === 'on' && m.live && m.playing && !m.waiting ? m.queue[m.cur] : ''; if (sends(m) && sends(m) !== sends(music)) { const t = tr('بات داره صدای {0} رو پخش می‌کنه', iso(sends(m))); toast(t); if (prefs.notify.win && !document.hasFocus()) winNote(t, ''); }
  if (m.state === 'on') { botAll = m.queue.length; botSongs = m.repeat ? botAll : m.cur == null ? 0 : botAll - m.cur; if (music.state === 'on' && m.volume != null && m.volume !== music.volume && m.volume !== prefs.botVolume) { prefs.botVolume = m.volume; save(); } }
  if (m.channel && m.channel === botWay) botWay = null; const live = !!music.live !== !!m.live; const came = music.state !== 'on' && m.state === 'on'; music = m; if (came) sendRules(); if (live && state) quietBot(state.clients); $('#musicOn').hidden = !m.playing; drawMusic(); tickMenu(); keepRules(); const w = JSON.stringify([m.state, m.cur, m.playing, m.queue?.[m.cur]]); if (w !== onMusic.last) { onMusic.last = w; drawTiles(); drawMini(); }
}
function drawMusic() {
  // While the line is held it stays where it is; what else is new is drawn when it is let go. Taken away, it must not send a place meant for another song.
  const m = music, bar = $('#mbar'); if (bar?.held && m.state === 'on' && m.queue[m.cur] === bar.song && m.dur === bar.dur) return tickMusic(); if (bar) bar.onchange = null;
  const box = $('#pMusic'), here = mine()?.channel, sig = JSON.stringify([m.state, m.queue, m.cur, m.playing, m.repeat, m.dur, m.channel === here, m.by, m.waiting, m.state === 'off' && [botSongs, botAll]]);
  if (sig === musicSig) { if (bar) bar.onchange = placed; if ($('#mpos')) tickMusic(); return; } musicSig = sig;
  if (m.state === 'off') return box.replaceChildren(el('.phead', {}, el('h2', {}, tr('بات موزیک'))), el('.off', {}, el('p', {}, tr('بات یه عضو جدا می‌شه و توی کانال آهنگ پخش می‌کنه. همه با ‎!play و ‎!skip توی چت کنترلش می‌کنن.')), botSongs ? el('p.left', {}, botSongs === 1 ? tr('یه آهنگ از دفعه‌ی قبل توی صفه') : tr('{0} آهنگ از دفعه‌ی قبل توی صفه', fa(botSongs))) : '', el('button.go', { onclick: startBot }, tr('روشن کردن بات')), botAll ? sure(tr('خالی کردن صف'), () => { call('bot_forget'); botSongs = botAll = 0; drawMusic(); }) : '',
    el('button.text', { onclick: async () => { const n = await ask(tr('اسم بات'), { value: prefs.botName }); if (n?.trim().length >= 3) { prefs.botName = n.trim(); save(); } } }, tr('تغییر اسم بات'))));
  if (m.state === 'connecting') return box.replaceChildren(el('.phead', {}, el('h2', {}, tr('بات موزیک'))), el('.off', {}, el('p', {}, tr('در حال وصل شدن…')), el('button.text', { onclick: () => call('bot_stop') }, tr('بی‌خیال'))));
  const q = m.queue, b = (d, label, cmd, c = '', extra = {}) => el('button' + c, { ariaLabel: label, title: label, onclick: () => bot(cmd), ...extra }, svg(d)), sc = $('#queue')?.scrollTop || 0, all = box.scrollTop;
  box.replaceChildren(el('.phead', {}, el('h2', {}, tr('بات موزیک')), el('button.text', { onclick: () => call('bot_stop') }, tr('خاموش کردن بات'))),
    el('div', { id: 'now' }, el('b', {}, m.cur != null ? q[m.cur] : q.length ? tr('تموم شد') : tr('آهنگ اضافه کن')), 
      m.dur ? el('input', { id: 'mbar', type: 'range', min: 0, max: Math.floor(m.dur), step: 1, ariaLabel: tr('جای آهنگ'), oninput: e => { e.target.held = true; tickMusic(); }, onchange: placed, onpointerup: letGo, onblur: letGo }) : '',
      el('.at', {}, m.dur ? wind(-10) : '', el('small', { id: 'mpos' }), m.dur ? wind(10) : '')),
    el('.ctl', {}, b(I.prev, tr('قبلی'), { op: 'prev' }), b(m.playing ? I.pause : I.play, m.playing ? tr('مکث') : tr('پخش'), { op: 'toggle' }, '.main', { disabled: !q.length }), b(I.next, tr('بعدی'), { op: 'next' }), b(I.mix, tr('تصادفی کردن صف'), { op: 'shuffle' }, '.rep', { disabled: q.length < 3 }), b(I.rep, tr('تکرار صف'), { op: 'repeat', on: !m.repeat }, '.rep', { ariaPressed: String(m.repeat) })),
    el('label.row.foot', {}, tr('بلندی'), el('input', { type: 'range', min: 0, max: 1, step: .02, value: m.volume, oninput: e => { prefs.botVolume = +e.target.value; bot({ op: 'volume', volume: prefs.botVolume }); save(); } })),
    q.length ? el('.qhead', {}, el('h3', {}, tr('توی صف'), el('small', {}, q.length.toLocaleString(lang === 'fa' ? 'fa' : 'en'))), sure(tr('خالی کردن صف'), () => bot({ op: 'clear' }))) : '',
    el('div', { id: 'queue' }, q.map((t, i) => el('.q' + (i === m.cur ? '.cur' : ''), {}, el('button', { dir: 'auto', onclick: () => bot({ op: 'jump', index: i }) }, t, m.by?.[i] ? el('small', { dir: 'auto' }, m.by[i]) : ''), el('button', { ariaLabel: tr('حذف {0}', t), onclick: () => bot({ op: 'remove', index: i }) }, '✕')))),
    el('.acts.add', {}, el('button.text', { onclick: async () => { const items = await call('pick'); if (items.length) bot({ op: 'add', items }); } }, tr('افزودن فایل')),
      el('button.text', { onclick: appSound }, tr('صدای یه برنامه')),
      el('button.text', { onclick: async () => { const u = (await ask(tr('لینک مستقیم آهنگ یا رادیو'), { dir: 'ltr', placeholder: 'https://…/song.mp3', ok: tr('اضافه کن') }))?.trim(); if (!u) return; if (/^(https?:\/\/([\w-]+\.)*(spotify\.com|soundcloud\.com|youtube\.com|youtu\.be)\/|spotify:)/i.test(u)) { if (/^http/i.test(u)) call('open_link', { url: u }); return appSound(); } /^https?:\/\//.test(u) ? bot({ op: 'add', items: [u] }) : toast(tr('لینک باید با http شروع بشه')); } }, tr('افزودن لینک')),
      el('button.text', { onclick: e => botRules(e.currentTarget) }, tr('فرمان‌های چت')),
      m.channel !== here && el('button.text.wide', { onclick: () => botCome() }, tr('آوردن بات به کانال من'))));
  Object.assign($('#mbar') || {}, { song: q[m.cur], dur: m.dur }); $('#queue').scrollTop = sc; box.scrollTop = all; tickMusic();
}
/** Ten seconds back or on. The new place is shown at once, the bot confirms it a moment later. */
const wind = by => { const t = tr(by < 0 ? '۱۰ ثانیه عقب' : '۱۰ ثانیه جلو'); return el('button', { ariaLabel: t, title: t, onclick: () => { music.pos = Math.max(0, Math.min(music.dur, music.pos + by)); bot({ op: 'wind', by }); tickMusic(); } }, svg(by < 0 ? I.rew : I.fwd)); };
function placed(e) { e.target.held = false; music.pos = +e.target.value; bot({ op: 'seek', pos: music.pos }); drawMusic(); }
function letGo(e) { e.target.held = false; setTimeout(drawMusic); } // a change comes right after it and goes first
function tickMusic() { const m = music, bar = $('#mbar'), at = bar?.held ? +bar.value : m.pos; $('#mpos').textContent = m.waiting && m.playing ? tr('منتظر باز شدن {0}', iso(m.queue[m.cur])) : m.live && m.playing ? (m.quiet ? tr('از این برنامه صدایی نمیاد؛ توی خود برنامه پخش رو بزن') : tr('داره توی کانال پخش می‌شه')) : m.cur == null ? '' : mmss(at) + (m.dur ? tr(' از ') + mmss(m.dur) : ''); if (bar) { bar.value = at; bar.ariaValueText = mmss(at); fill(bar); } }
/** What others may do with the bot from the chat. Your own `!play` always works; it knows you by your identity. */
function sendRules() { bot({ op: 'rules', ...prefs.botRules, owner: mine()?.uid || '', fa: lang === 'fa' }); }
function botRules(at) {
  const p = $('#pop'), R = prefs.botRules, sw = k => el('input.sw', { type: 'checkbox', checked: R[k], onchange: e => { R[k] = e.target.checked; save(); sendRules(); } }), dir = el('span.val', { dir: 'auto' });
  const draw = () => { dir.textContent = R.folder ? R.folder.split(/[\\/]/).filter(Boolean).pop() : tr('انتخاب نشده'); }; draw();
  p.replaceChildren(el('h2', {}, tr('فرمان‌های چت')), el('label.row', {}, tr('اجازه‌ی اضافه کردن آهنگ به بقیه'), sw('songs')), el('label.row', { title: tr('سایتی که لینکش رو می‌دن، IP تو رو می‌بینه.') }, tr('اجازه‌ی اضافه کردن با لینک'), sw('links')),
    el('.row', {}, tr('پوشه‌ی آهنگ‌ها'), dir), el('button.text', { ic: 'dir', onclick: async () => { const f = await call('pick_folder'); if (f) { R.folder = f; save(); sendRules(); draw(); } } }, tr('انتخاب پوشه')),
    el('p', {}, tr('وقتی کسی اسم آهنگی رو بنویسه، بات توی این پوشه دنبالش می‌گرده.')), el('.cmdlist', {}, BOTCMDS.flatMap(([c, t]) => [el('code', { dir: 'ltr' }, c), el('span', {}, tr(t))])));
  place(p, at);
}
const BOTCMDS = [['!play', 'اسم آهنگ یا لینک'], ['!skip', 'آهنگ بعدی، با رأی بقیه'], ['!queue', 'صف'], ['!np', 'آهنگی که داره پخش می‌شه'], ['!pause', 'مکث'], ['!resume', 'ادامه'], ['!prev', 'قبلی'], ['!seek 1:30', 'برو به این‌جای آهنگ'], ['!vol 40', 'بلندی'], ['!remove 2', 'حذف از صف'], ['!clear', 'خالی کردن صف'], ['!shuffle', 'تصادفی کردن صف'], ['!loop', 'تکرار صف']];
/** The channel the bot was last sent to with a password. */
let botWay = null;
/** A locked channel wants its password from the bot, too: the one we know, or the answer to a question. Null: thought better of it. */
async function botPass(again) {
  const c = state?.channels.find(c => c.id === mine()?.channel); botWay = null; if (!c?.locked) return ''; let p = again ? '' : passOf(c.id);
  if (!p) { p = await ask(again ? tr('رمز {0} عوض شده', c.name) : tr('رمز {0}', c.name), { type: 'password' }); if (p == null || mine()?.channel !== c.id) return null; if (p) roomPass.set(c.id, p); }
  botWay = c.id; return p;
}
async function botCome(again) { if (!mayHere('m')) return noBots(); const password = await botPass(again); if (password != null && state) bot({ op: 'come', channel: Number(mine().channel), password }); }
async function startBot() { if (!mayHere('m')) return noBots(); const password = await botPass(); if (password != null) call('bot_start', { name: prefs.botName, volume: prefs.botVolume, password: password || null }).catch(e => toast(ERR[e] ? tr(ERR[e]) : String(e))); }

/* ---------- dock ---------- */
let latched = false;
function drawDock() {
  const m = $('#mic'), ptt = prefs.audio.mode === 'ptt', stranger = !muted && prefs.audio.only_me && mic.who === 2;
  const self = mine(), need = Number(state?.channels.find(c => c.id === self?.channel)?.talkPower || 0), away = self?.away != null, barred = !!self && !self.granted && need > self.power, lost = !muted && (away || barred);
  m.className = muted || lost ? 'no' : mic.tx ? 'tx' : ''; m.style.setProperty('--m', lvl(mic.db));
  if (m.dataset.t !== String(muted)) { m.dataset.t = muted; m.lastElementChild.tagName === 'svg' && m.lastElementChild.remove(); m.append(svg(muted ? [...I.mic, I.off] : I.mic)); }
  const [t, sub] = muted ? [tr('میکروفون بسته'), prefs.audio.commands ? tr('فرمان‌ها رو می‌شنوه') : ''] : mic.inOk === false ? [tr('میکروفونی پیدا نشد'), tr('تنظیمات رو نگاه کن')] : away ? [tr('نیستی'), tr('صدات نمی‌ره')] : mic.whisper ? [tr('پچ‌پچ'), aimed() && aimText() || tr('کسی نمی‌شنوه')] : barred ? [tr('اجازه‌ی حرف زدن نداری'), el('button.text', { type: 'button', onclick: beg }, self.begs != null ? tr('پس گرفتن درخواست') : tr('اجازه بخواه'))] : mic.hot ? [tr('میکروفونت خیلی بلنده'), el('button.text', { type: 'button', onclick: openCheck }, tr('درستش کن'))] : stranger ? [tr('صدای تو نیست'), tr('فرستاده نمی‌شه')] : latched ? [tr('کلید نگه داشته شده'), ''] : ptt && !mic.tx ? [tr('با کلید'), keyName(prefs.keys.ptt) || tr('هنوز کلیدی انتخاب نکردی')] : mic.tx ? [tr('صدات می‌ره'), MORPHS[prefs.audio.morph] ? tr(MORPHS[prefs.audio.morph]) : ''] : [tr('داره گوش می‌ده'), prefs.audio.only_me ? tr('فقط به صدای تو') : ''];
  const box = $('#micText'); const said = t + (sub.textContent ?? sub); if (box.dataset.t !== said) { box.dataset.t = said; box.replaceChildren(el('span.led', {}, t), sub ? el('small', { dir: 'auto' }, sub) : ''); }
  box.style.setProperty('--m', muted || lost ? 0 : lvl(mic.db)); $('#dock').dataset.s = muted || lost ? 'no' : mic.tx ? 'tx' : '';
  $('#vol').classList.toggle('off', deaf); $('#ears').className = deaf ? 'no' : ''; drawMini();
  if ($('#ears').dataset.t !== String(deaf)) { $('#ears').dataset.t = deaf; $('#ears').replaceChildren(svg(deaf ? [...I.ear, I.off] : I.ear)); $('#ears').title = deaf ? tr('صدای بقیه قطعه') : tr('صدای بقیه'); }
}
for (const [q, i] of [['#panels [data-panel=chat]', I.chat], ['#panels [data-panel=fx]', I.fx], ['#panels [data-panel=music]', I.music], ['#panels [data-panel=people]', I.people], ['#cfgBtn', I.cfg], ['#leave', I.out], ['#vol', I.spk]]) { const b = $(q); if (q !== '#vol') { b.title = b.textContent.trim(); b.ariaLabel = b.title; } b.querySelector('s').replaceWith(svg(i)); }
const lvl = db => Math.max(0, Math.min(1, (db + 70) / 65)).toFixed(3);
const sendMutes = () => { call('mutes', { muted, deaf }); drawDock(); };
let wasMuted = false; const unlatch = () => { if (latched) { latched = false; call('latch', { on: false }); } };
/** How loud everybody is, always at hand under the microphone. */
function drawVol() { const v = prefs.audio.out_gain, i = $('#vol input'); i.value = v; fill(i); $('#vol output').textContent = pct(Math.round(v * 100)); }
$('#outBtn').onclick = async e => {
  const at = e.currentTarget, p = $('#pop'), { output } = await call('devices'), cur = output.some(d => d.id === prefs.audio.output) ? prefs.audio.output : null;
  // The slider in the dock goes when the window is narrow.
  const vol = el('output', {}, pct(Math.round(prefs.audio.out_gain * 100)));
  p.replaceChildren(el('label.row', {}, tr('بلندی'), el('input', { type: 'range', min: 0, max: 2, step: .05, value: prefs.audio.out_gain, oninput: e => { setAudio({ out_gain: +e.target.value }); drawVol(); vol.textContent = pct(Math.round(e.target.value * 100)); } }), vol), el('h2', {}, tr('خروجی صدا')), ...[{ id: null, name: tr('پیش‌فرض ویندوز') }, ...output].map(d => el('button.text.dev', { dir: 'auto', ariaPressed: String(d.id === cur), onclick: () => { p.hidePopover(); setAudio({ output: d.id }); } }, d.name)),
    el('h2', { className: 'mid' }, tr('چی می‌خوای بشنوی؟')), ...[['hear_music', 'موزیک بات‌ها'], ['hear_fx', 'ساندبورد بقیه'], ['duck', 'کم شدن موزیک موقع حرف زدن']].map(([k, t]) => el('label.row', {}, tr(t), el('input.sw', { type: 'checkbox', checked: prefs.audio[k], onchange: e => setAudio({ [k]: e.target.checked }) }))),
    el('p', {}, tr('فقط برای خودت قطع می‌شه. ساندبورد کسایی که Vox I/O ندارن از صداشون جدا نمی‌شه.')));
  p.append(el('button.text', { ic: 'again', onclick: () => { p.hidePopover(); sayAgain(); } }, tr('چی گفت؟ ده ثانیه‌ی آخر'))); place(p, at);
};
$('#vol input').oninput = e => { setAudio({ out_gain: +e.target.value }); drawVol(); };
function setMute(v, quiet) { if (v !== muted && !quiet) ring(v ? 'mute' : 'unmute', v ? tr('میکروفون بسته') : tr('میکروفون باز')); muted = v; if (v) unlatch(); if (v && deaf) wasMuted = true; if (!v && deaf) deaf = false; sendMutes(); }
function setDeaf(v) { if (v === deaf) return; ring(v ? 'deaf' : 'undeaf', v ? tr('صدای بقیه قطعه') : tr('صدای بقیه وصله')); if (v) { wasMuted = muted; unlatch(); } deaf = v; muted = v ? true : wasMuted; sendMutes(); }
$('#mic').onclick = () => setMute(!muted); $('#ears').onclick = () => setDeaf(!deaf);
$('#cfgBtn').onclick = () => openSettings();
// Windows has a network again.
addEventListener('online', () => { if (lost) net({ op: 'now' }); });
$('#leave').onclick = () => { leaving = true; call('disconnect'); };
function panel(p, force) {
  const same = body.dataset.panel === p && !body.classList.contains('noside'); body.classList.toggle('noside', same && !force); body.dataset.panel = p; prefs.panel = same && !force ? '' : p; save();
  for (const b of document.querySelectorAll('#panels [data-panel]')) b.ariaPressed = String(b.dataset.panel === p && !body.classList.contains('noside'));
  drawChat(); drawPeople(); if (p === 'fx') findShapes(); if (state) drawTiles();
}
for (const b of document.querySelectorAll('#panels [data-panel]')) b.onclick = () => panel(b.dataset.panel);
for (const b of document.querySelectorAll('[data-win]')) b.onclick = () => call('win', { act: b.dataset.win });
$('#more').append(svg('M10 4v12M4 10h12')); $('#more').onclick = e => moreMenu(e.currentTarget);
$('#toMini').onclick = () => setMini(true);
$('#fxLocal').oninput = e => setAudio({ fx_local: +e.target.value });

/** The page must not be loaded anew under a running call, as a browser does with F5 and Ctrl+R. The key itself still works where the user gave it a meaning. */
addEventListener('keydown', e => { if ([116, 168].includes(e.keyCode) || e.ctrlKey && !e.altKey && e.keyCode === 82) e.preventDefault(); }, true);

/* ---------- settings ---------- */
/** Why nothing is heard, wherever one looks at the microphone. A device takes a moment to open, so a gap is not told at once. */
let noMicT = 0, noMicNow = false;
const drawNoMic = () => { for (const e of document.querySelectorAll('.nomic')) { e.hidden = !noMicNow; e.replaceChildren(...(noMicNow ? [el('span', {}, tr('میکروفون باز نشد. شاید ویندوز اجازه نداده، یا وصل نیست.')), ' ', el('button.text', { type: 'button', onclick: () => call('mic_windows') }, tr('تنظیمات ویندوز'))] : [])); } };
const noMic = () => { const e = el('p.nomic', { role: 'status' }); queueMicrotask(drawNoMic); return e; };
/** The chosen device is away and another one stands in for it: its name, from the engine. */
let standIn = { input: null, output: null };
function onDevice(d) {
  const was = standIn; standIn = { input: d.input || null, output: d.output || null }; document.querySelectorAll('.standin').forEach(drawStand);
  for (const k of ['input', 'output']) if (standIn[k] && standIn[k] !== was[k]) toast(standText(k));
}
const standText = k => tr(k === 'input' ? 'میکروفونی که انتخاب کردی وصل نیست؛ فعلاً از {0} استفاده می‌شه' : 'هدفون یا بلندگویی که انتخاب کردی وصل نیست؛ فعلاً از {0} استفاده می‌شه', iso(standIn[k]));
const drawStand = e => { const k = e.dataset.k; e.hidden = !standIn[k]; e.textContent = standIn[k] ? standText(k) : ''; };
const standLine = k => { const e = el('p.hint.standin', { dir: 'auto', 'data-k': k }); drawStand(e); return e; };
const gateRow = () => el('.f', { id: 'gateRow', hidden: prefs.audio.mode !== 'voice' }, el('span', {}, tr('حساسیت')), el('.gate', {}, el('i', { id: 'gate' }), el('input', { type: 'range', ariaLabel: tr('حساسیت'), min: -70, max: -5, value: prefs.audio.threshold, oninput: e => setAudio({ threshold: +e.target.value }) })));
const keyBtn = k => el('button.key', { type: 'button', onclick: async e => { const b = e.currentTarget; if (b.classList.contains('rec')) return; b.classList.add('rec'); b.textContent = tr('کلید رو بزن…'); const v = await grab(b); if (v !== undefined) prefs.keys[k] = v; sameKey(v); b.classList.remove('rec'); b.textContent = keyName(prefs.keys[k]) || tr('نداره'); save(); pushKeys(); drawDock(); } }, keyName(prefs.keys[k]) || tr('نداره'));
const modeSeg = () => seg(prefs.audio.mode, [['voice', tr('وقتی حرف می‌زنم')], ['ptt', tr('با کلید')], ['open', tr('همیشه')]], v => { setMode(v); if ($('#gateRow')) $('#gateRow').hidden = v !== 'voice'; if ($('#pttRow')) $('#pttRow').hidden = v !== 'ptt'; });
const seg = (cur, opts, f) => { const s = el('.seg', { role: 'group' }, opts.map(([v, t]) => el('button', { type: 'button', ariaPressed: String(v === cur), onclick: e => { for (const b of s.children) b.ariaPressed = String(b === e.currentTarget); f(v); } }, t))); return s; };
const field = (t, ...c) => el('label.f', {}, el('span', {}, t), ...c), group = (t, ...c) => el('fieldset', {}, el('h3', {}, t), ...c);
function onMic(m) {
  if (m.tx !== mic.tx) tally(); if (m.tx && !m.latch && prefs.audio.mode !== 'open' && mine()?.away == null) spoke(); if (m.inOk !== mic.inOk) { clearTimeout(noMicT); noMicT = setTimeout(() => { noMicNow = mic.inOk === false; drawNoMic(); }, m.inOk === false ? 1000 : 0); } mic = m; drawDock(); state ? paint() : wake(); if ($('#guide').open) wake(); const g = $('#gate');
  if (g) { g.style.setProperty('--m', lvl2(m.db)); g.style.setProperty('--c', m.db > prefs.audio.threshold ? 'var(--lit)' : 'var(--line)'); }
}
const lvl2 = db => Math.max(0, Math.min(1, (db + 70) / 65)).toFixed(3);

/* ---------- my voice, my commands ---------- */
let onVoice = null; // whoever is on screen listening to the learning progress
const READ = 'امشب قراره با بچه‌ها بازی کنیم. دارم همون‌جوری حرف می‌زنم که همیشه حرف می‌زنم، نه بلندتر و نه آروم‌تر. هوا یه کم سرد شده، شام هم هنوز نخوردم. مثل همیشه یکی دیر می‌کنه و بقیه باید منتظرش بمونیم.';
/** Learning UI, shared by settings and the guide. */
function learner(done) {
  const bar = el('.bar', {}, el('i')), say = el('p.read', {}, tr(READ)), box = el('div', { style: 'display:grid;gap:14px' });
  const idle = again => box.replaceChildren(el('div', {}, el('button.go', { type: 'button', onclick: start }, again ? tr('صدام رو دوباره یاد بگیر') : tr('صدام رو یاد بگیر'))));
  const start = () => { bar.style.setProperty('--p', 0); box.replaceChildren(say, el('p.hint', {}, tr('این متن رو بلند بخون یا هرچی خواستی بگو. ۱۵ ثانیه حرف زدن لازمه. تا اون موقع تلویزیون رو خاموش کن.')), bar, el('div', {}, el('button.text', { type: 'button', onclick: () => { call('voice_job', { kind: 'stop', action: '' }); idle(); } }, tr('بی‌خیال')))); call('voice_job', { kind: 'enrol', action: '' });
    onVoice = v => { if (v.what === 'learning') { bar.style.setProperty('--p', v.p); heard?.(pct(Math.round(v.p * 100))); } if (v.what === 'learned') { onVoice = null; heard?.(''); setAudio({ only_me: true }); drawDock(); call('chirp', { up: true }); done(); } }; };
  return [box, idle];
}
function voiceGroup(vs, sw) {
  const [box, idle] = learner(() => { toast(tr('صدات رو یاد گرفت')); vs.me = true; draw(); }), g = el('fieldset');
  const draw = () => { idle(vs.me); g.replaceChildren(el('h3', {}, tr('فقط صدای خودم')), el('p.hint', {}, tr('صدای تلویزیون و آدم‌های دور و برت فرستاده نمی‌شه. اگه درست هم‌زمان با تو حرف بزنن، یه کم از صداشون شنیده می‌شه.')), vs.me ? field(tr('روشن'), sw('only_me')) : '', box,
    vs.me ? el('div', {}, el('button.text', { type: 'button', onclick: () => { call('voice_forget', { action: '' }); vs.me = false; setAudio({ only_me: false }); drawDock(); draw(); } }, tr('صدام رو پاک کن'))) : ''); };
  draw(); return g;
}
let hearing = null; // the line in the settings that says what became of the last thing you said
let heard = null; // lets the guide's big display show progress
function cmdRow([id, t0, e0], vs) {
  const title = tr(t0), eg = tr(e0);
  const row = el('.cmd'); let live = false, n = 0;
  const btn = (t, f, c = '.text', a) => el('button' + c, { type: 'button', ariaLabel: a || t, onclick: f }, t);
  const draw = msg => { const has = vs.cmds.includes(id); row.classList.toggle('live', live); row.classList.toggle('has', has && !live);
    row.replaceChildren(el('div', {}, el('b', {}, title), el('small', {}, msg || (live ? [tr('سه بار بگو، با مکث'), tr('یه بار دیگه'), tr('بار آخر')][n] : has ? tr('آماده‌ست') : tr('مثلاً «{0}»', eg)))),
      ...(live ? [el('.dots', {}, [0, 1, 2].map(i => el('i' + (i < n ? '.y' : '')))), btn(tr('از اول'), start), btn(tr('توقف'), stop)] : [btn(has ? tr('عوضش کن') : tr('ضبط'), start, '.key'), has && vs.clips?.includes(id) ? btn('▶', () => call('voice_play', { action: id }), '.text', tr('پخش صدای ضبط‌شده برای {0}', title)) : '', has ? btn('✕', () => { call('voice_forget', { action: id }); vs.cmds.splice(vs.cmds.indexOf(id), 1); draw(); }, '.text', tr('حذف فرمان {0}', title)) : '']));
    if (live) heard?.(tr('{0} از ۳', fa(n))); };
  const stop = () => { live = false; onVoice = null; call('voice_job', { kind: 'stop', action: '' }); heard?.(''); draw(); };
  const start = () => { if (!live) onVoice?.({ what: 'steal' }); live = true; n = 0; call('voice_job', { kind: 'record', action: id }); onVoice = hear; draw(); };
  const hear = v => {
    if (v.what === 'steal') { live = false; return draw(); } if (v.action !== id) return;
    if (v.what !== 'take') { call('chirp', { up: false }); return draw(v.what === 'similar' ? tr('شبیه یه فرمان دیگه‌ست. یه چیز دیگه بگو') : tr('با دفعه‌ی قبل فرق داشت. همین رو یه بار دیگه بگو')); }
    n = v.n; call('chirp', { up: true }); if (n < 3) return draw();
    live = false; onVoice = null; if (!vs.cmds.includes(id)) vs.cmds.push(id); (vs.clips ??= []).push(id); setAudio({ commands: true }); const s = $('#cmdSw'); if (s) s.checked = true; drawDock(); heard?.(''); draw(); row.dispatchEvent(new Event('learned', { bubbles: true }));
  };
  draw(); return row;
}
const cmdGroup = (vs, sw) => { const s = sw('commands'); s.id = 'cmdSw'; const said = el('p.hint', { role: 'status' }); hearing = (t, c) => { if (said.isConnected) said.textContent = t; else hearing = null; }; return group(tr('فرمان صوتی'), el('p.hint', {}, tr('جمله‌ی خودت رو سه بار ضبط کن. جمله‌ی دو سه کلمه‌ای بهتر جواب می‌ده. وقتی میکروفون بازه، بقیه هم صدات رو می‌شنون.')), field(tr('روشن'), s), said, el('.cmds', {}, CMDS.map(c => cmdRow(c, vs)))); };
function setLatch(v) { latched = v; call('latch', { on: v }); if (v && prefs.audio.mode !== 'ptt') setAudio({ mode: 'ptt' }); if (v && muted) setMute(false); drawDock(); }
function setMode(m) { latched = false; call('latch', { on: false }); setAudio({ mode: m }); drawDock(); }
function onCommand(a) {
  const f = { mute: () => setMute(true, true), unmute: () => setMute(false, true), talk: () => setLatch(true), over: () => setLatch(false), ptt: () => setMode('ptt'), voice: () => setMode('voice'), deaf: () => setDeaf(true), undeaf: () => setDeaf(false), skip: () => bot({ op: 'next' }), again: sayAgain }[a]; if (!f) return;
  f(); call('chirp', { up: !['mute', 'over', 'deaf'].includes(a) }); const t = tr(CMDS.find(c => c[0] === a)[1]); toast(t); hearing?.(tr('شناختم: {0}', t));
}

/* ---------- first run ---------- */
const MAP = [['منوی Connections', 'صفحه‌ی اول. سرورهات همون‌جا می‌مونن'], ['دوبار کلیک روی کانال', 'یه کلیک روی اسم کانال'], ['چراغ آبی کنار اسم', 'کارت کسی که حرف می‌زنه روشن و بزرگ می‌شه'], ['راست‌کلیک روی اسم افراد', 'همون راست‌کلیک: بلندی صدا، سیخونک (Poke)، مدیریت. کلیک ساده: پیام خصوصی'], ['Capture و Playback', 'تنظیمات، پایین صفحه'], ['Identities و Security', 'تنظیمات، هویت و امنیت'], ['Notifications', 'تنظیمات، اعلان‌ها'], ['پلاگین ساندبورد، بات موزیک جدا', 'ساندبورد و موزیک، بالای صفحه'], ['فایل‌ها و دسترسی‌های کانال', 'راست‌کلیک روی کانال'], ['گروه‌ها، بن‌ها و شکایت‌ها', 'راست‌کلیک روی جای خالی لیست کانال‌ها، مدیریت سرور'], ['چند سرور هم‌زمان', 'فعلاً نه. هر بار به یه سرور وصل می‌شی']];
async function guide() {
  const d = $('#guide'), [dev, vs] = await Promise.all([call('devices'), call('voice_state')]); let i = 0;
  const pick = (l, name, note) => el('button.lang', { lang: l, dir: l === 'fa' ? 'rtl' : 'ltr', type: 'button', ariaPressed: String(lang === l), onclick: () => { setLang(l); go(1); } }, el('b', {}, name), el('small', {}, note));
  const steps = [
    () => ['Language, زبان', el('.langs', {}, pick('en', 'English', 'Everything in English'), pick('fa', 'فارسی', 'همه‌چیز به فارسی'))],
    () => [tr('صدات میاد؟'), el('p', {}, tr('یه چیزی بگو. اگه چراغ‌ها روشن شدن، میکروفونت درست کار می‌کنه.')), field(tr('میکروفون'), el('select', { onchange: e => setAudio({ input: e.target.value || null }) }, el('option', { value: '' }, tr('پیش‌فرض ویندوز')), dev.input.map(x => el('option', { value: x.id, selected: x.id === prefs.audio.input }, x.name)))), noMic()],
    () => { const p = el('.f', {}, el('span', {}, tr('کلید')), el('div', {}, keyBtn('ptt'))); /* no label: it would press the button again */ p.id = 'pttRow'; p.hidden = prefs.audio.mode !== 'ptt'; return [tr('میکروفون کی باز بشه؟'), el('p', {}, tr('بعداً هم می‌تونی عوضش کنی.')), modeSeg(), gateRow(), p]; },
    () => { const [box, idle] = learner(() => { vs.me = true; idle(true); toast(tr('صدات رو یاد گرفت')); nav(); }); idle(vs.me); return [tr('فقط صدای خودت فرستاده بشه'), el('p', {}, tr('برنامه صدات رو یاد می‌گیره و بعدش صدای تلویزیون یا آدم کناریت رو نمی‌فرسته. الگوی صدات هم فقط روی همین کامپیوتر می‌مونه.')), box]; },
    () => [tr('با صدات کنترلش کن'), el('p', {}, tr('دستت بنده؟ با صدات میکروفون رو باز و بسته کن. بقیه‌ی فرمان‌ها توی تنظیماته.')), ...CMDS.slice(0, 4).map(c => cmdRow(c, vs))],
    () => [tr('از تیم‌اسپیک میای؟'), el('.map', {}, el('div.th', {}, tr('توی تیم‌اسپیک')), el('div.th', {}, tr('این‌جا')), MAP.flatMap(([a, b]) => [el('.old', {}, tr(a)), el('.new', {}, tr(b))]))],
  ];
  const foot = el('.gnav'), skip = () => d.close(), stop = () => { onVoice = null; heard = null; call('voice_job', { kind: 'stop', action: '' }); };
  const word = el('p.led', { role: 'status' }), num = el('b'), show = el('.show', {}, el('canvas', { id: 'gwave', ariaHidden: 'true' }), num, word), step = el('.step', { tabIndex: -1 });
  const nav = () => { const last = i === steps.length - 1, optional = i === 3 && !vs.me || i === 4 && !vs.cmds.length; foot.replaceChildren(el('.dots', { ariaHidden: 'true' }, steps.map((_, k) => el('i' + (k === i ? '.y' : '')))), last || !i ? '' : el('button.text', { onclick: skip }, tr('بستن راهنما')), i ? el('button.text', { onclick: () => go(-1) }, tr('قبلی')) : '', el(optional ? 'button.text' : 'button.go', { onclick: () => last ? skip() : go(1) }, last ? tr('بزن بریم') : optional ? tr('فعلاً نه') : tr('بعدی'))); };
  const go = n => { stop(); i += n; const [t, ...c] = steps[i](); num.textContent = fa(i + 1); word.textContent = ''; heard = v => { word.textContent = v; }; step.replaceChildren(el('h2', {}, t), ...c); d.classList.toggle('wide', i === steps.length - 1); nav(); step.scrollTop = 0; step.focus();
    if (!still.matches) [...step.children].forEach((e, k) => e.animate([{ opacity: 0, translate: `${n < 0 ? 18 : -18}px 0` }, { opacity: 1, translate: '0 0' }], { duration: 480, delay: k * 45, easing: SPRING, fill: 'backwards' })); wake(600); };
  d.replaceChildren(show, step, foot); d.showModal(); go(0); step.addEventListener('learned', nav); d.onclose = () => { stop(); prefs.guided = true; save(); pushKeys(); };
}
const TIPS = [['#rooms', 'کانال‌ها', 'روی هر کانال بزن تا واردش بشی. اسم افراد، زیر اسم کانال نوشته شده.'], ['#tiles', 'افراد این کانال', 'کارت کسی که حرف می‌زنه روشن و بزرگ می‌شه. برای پیام دادن، روی کارتش بزن. بلندی صدا و بقیه‌ی گزینه‌ها با راست‌کلیک باز می‌شن.'], ['#mic', 'میکروفونت', 'برای بستن میکروفون، این دکمه رو بزن. وقتی نوارش سبزه، بقیه صدات رو می‌شنون.'], ['#panels', 'چت، ساندبورد، موزیک', 'کنار صفحه باز می‌شن. برای بستن، دوباره بزن تا جا بازتر بشه.']];

/* ---------- language and look ---------- */
const root = document.documentElement, FIXED = [];
{ const w = document.createTreeWalker(body, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT), P = /[\u0600-\u06ff]/;
  for (let n = w.currentNode; n; n = w.nextNode()) if (n.nodeType === 3) P.test(n.nodeValue) && n.parentNode.tagName !== 'SCRIPT' && FIXED.push([n, '', n.nodeValue.trim()]); else for (const a of ['placeholder', 'aria-label', 'title']) if (P.test(n.getAttribute(a) || '')) FIXED.push([n, a, n.getAttribute(a)]); }
const BOT = 'بات موزیک';
function redraw() {
  drawPeople(); overlay(); miniSig = ''; if (small) buildMini(); drawMini();
  musicSig = ''; for (const q of ['#mic', '#ears', '#micText']) delete $(q).dataset.t;
  for (const e of cells.values()) e.remove(); cells.clear(); $('#lines').replaceChildren(); guides.m = null;
  drawSaved(); drawSupport(); drawServers(); drawPads(); drawMusic(); drawDock(); drawChat(); if (state) { drawRooms(); drawTiles(false); } wake(500);
  if (way) { for (const q of ['#wait', '#helloMsg']) $(q).replaceChildren(); drawWay(); }
}
function setLang(l) {
  const was = [BOT, EN[BOT]].includes(prefs.botName); lang = prefs.lang = l; root.lang = l; root.dir = l === 'fa' ? 'rtl' : 'ltr';
  for (const [n, a, v] of FIXED) a ? n.setAttribute(a, tr(v)) : (n.nodeValue = tr(v));
  for (const q of ['#panels [data-panel=chat]', '#panels [data-panel=fx]', '#panels [data-panel=music]', '#panels [data-panel=people]', '#cfgBtn', '#leave']) { const b = $(q); b.title = b.ariaLabel = b.textContent.trim(); }
  drawVol(); drawNoMic(); if (music.state === 'on') sendRules();
  if (was && music.state === 'off') prefs.botName = tr(BOT);
  if (state) $('#barTitle').textContent = state.server; drawUpdate(); redraw(); save();
}
/** id, name, light or dark, three colours for the picture in the settings, lamps from low to high. */
const THEMES = { artech: ['Artech', 'dark', ['#050706', '#00c49a', '#f2f2f2'], ['#007a60', '#00c49a', '#8ff5dc']], panel: ['LED', 'dark', ['#08090a', '#5f8fd0', '#f1f2f3'], ['#5f8fd0', '#a9c8f2', '#fff'], ['#7d838b', '#c3c7cc', '#fff']], light: ['تم روشن', 'light', ['#e6e8eb', '#2f66b8', '#14181e'], ['#9dbbe6', '#4f80cb', '#1f4f9e'], ['#a3a9b1', '#5b626c', '#14181e']],
  amber: ['Amber', 'dark', ['#0b0702', '#ffb000', '#ffd98f'], ['#7a4d00', '#ffb000', '#ffe2a3']], blueprint: ['Blueprint', 'dark', ['#0b2f6b', '#ffd84d', '#f2f7ff'], ['#6fa0e8', '#cfe0ff', '#ffd84d'], ['#5c8bd6', '#a9c6f7', '#fff']], ink: ['Ink', 'light', ['#f1ede3', '#d8361f', '#15130f'], ['#8a857a', '#f1ede3', '#ff5a3c'], ['#a39d90', '#4b473f', '#15130f']] };
function setTheme(t) { if (!THEMES[t]) t = 'artech'; prefs.theme = t; root.dataset.theme = t; root.dataset.mode = THEMES[t][1]; paintLogo(); redraw(); save(); }
const artech = () => root.dataset.theme === 'artech';
/** Sliders paint their filled part from --v. */
const fill = e => e.style.setProperty('--v', (e.value - e.min) / (e.max - e.min) * 100 + '%');
addEventListener('input', e => { if (e.target.type === 'range') fill(e.target); }, true);

/* ---------- new versions ---------- */
let newer = null, fetching = false;
function drawUpdate() { drawBell(); const b = $('#update'); const n = $('#newsBtn'), on = unread(); n.classList.toggle('new', on); n.replaceChildren(tr('تازه‌ها') + (on ? ' ' : ''), on ? el('b', {}, fa(missed().reduce((s, [, l]) => s + l.length, 0))) : ''); b.hidden = !newer; if (newer) b.textContent = fetching ? tr('داره دانلود می‌شه…') : tr('آپدیت به {0}', fa(newer)); b.disabled = fetching; }
$('#newsBtn').onclick = () => showNews(); $('#app').addEventListener('transitionend', aim);
$('#update').onclick = async () => {
  if (!newer) return;
  if (!await ask(tr('برنامه بسته می‌شه و با نسخه‌ی {0} باز می‌شه.', fa(newer)), { ok: tr('نصب کن'), confirm: true })) return;
  fetching = true; drawUpdate(); try { await call('update_install'); } catch (e) { fetching = false; drawUpdate(); toast(String(e) === 'admin' ? tr('برای آپدیت، Vox I/O رو ببند و معمولی باز کن، نه با Run as administrator') : tr('آپدیت نشد؛ یه بار دیگه بزن')); }
};
/** True when it could be asked. */
const lookForUpdate = async () => { if (fetching) return true; try { newer = await call('update_check') || newer; drawUpdate(); return true; } catch { return false; } };
let version = '';
/** The version, and a button that looks for a newer one now. */
function aboutRow() {
  const say = el('span', { role: 'status' }), b = el('button.text', { type: 'button', onclick: async () => {
    if (newer) return $('#update').click(); b.disabled = true; say.textContent = tr('داره می‌گرده…'); const ok = await lookForUpdate(); b.disabled = false;
    say.textContent = !ok ? tr('نشد؛ اینترنتت وصله؟') : newer ? '' : tr('تازه‌ترین نسخه رو داری'); name(); } });
  const name = () => { b.textContent = newer ? tr('آپدیت به {0}', fa(newer)) : tr('چک کردن آپدیت'); }; name();
  return el('.about', {}, el('bdi', {}, 'Vox I/O ' + version), b, el('button.text', { type: 'button', onclick: () => showNews() }, tr('تازه‌ها')), say);
}

/* ---------- your own server ---------- */
$('#ownBtn').onclick = () => {
  const d = $('#dlg'), steps = [
    [tr('از سایت تیم‌اسپیک، Server ویندوز رو بگیر و از zip دربیار.'), tr('صفحه‌ی دانلود'), () => call('open_link', { url: 'https://www.teamspeak.com/en/downloads/#server' })],
    [tr('فایل ts3server.exe رو باز کن. شرایط استفاده رو نشون می‌ده؛ اگه قبول داری، تأییدش کن.')],
    [tr('بار اول، رمز و کلید مدیر رو نشون می‌ده. یه جای امن نگهشون دار. بعد از وصل شدن، روی کارت خودت راست‌کلیک کن و «کلید مدیر دارم» رو انتخاب کن.')],
    [tr('توی تنظیمات مودم، پورت 9987 از نوع UDP رو به این کامپیوتر بده (Port Forwarding).')],
    [tr('IP اینترنتت رو به دوست‌هات بده. خودت با 127.0.0.1 وصل می‌شی.'), tr('آدرس رو پر کن'), () => { d.close(); $('#connect').address.value = '127.0.0.1'; $('#connect').nickname.focus(); }],
  ];
  d.classList.add('own'); d.replaceChildren(el('h2', {}, tr('سرور خودت رو بساز')), el('p.hint', {}, tr('رایگانه و ۳۲ نفر جا داره. تا وقتی کامپیوترت روشنه کار می‌کنه.')),
    el('ol', {}, steps.map(([t, b, f]) => el('li', {}, t, b && el('button.text', { type: 'button', onclick: f }, b)))),
    el('p.hint', {}, tr('دوست‌هات وصل نمی‌شن؟ شاید اینترنتت IP اختصاصی نداره. همین کارها رو روی یه سرور مجازی (VPS) بکن.')), el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن'))));
  d.onclose = () => d.classList.remove('own'); d.showModal();
};

/* ---------- start ---------- */
/** Nothing is seen before everything stands in its place, with its own letters. `app.css` shows it in any case after a moment. */
async function appear() { void body.offsetHeight; await Promise.race([document.fonts.ready, new Promise(r => setTimeout(r, 4000))]); body.classList.add('on'); }
(async () => {
  const b = await call('boot'), p = b.prefs || {};
  const known = !!p.lang; prefs = { theme: 'artech', servers: [], rail: 'right', nickname: '', volumes: {}, clean: {}, boards: {}, undo: {}, bright: {}, people: {}, whisper: {}, seen: [], look: true, banner: true, proxy: true, game: true, face: '', faceSum: '', faceGone: [], keepRooms: true, keepChat: true, panel: 'chat', botName: 'بات موزیک', botVolume: .5, ...p, botRules: { songs: true, links: false, folder: '', ...p.botRules }, stats: { on: true, days: {}, names: {}, ...p.stats }, notify: { mode: 'sound', volume: .6, voice: '', deaf: false, win: p.notify?.mode !== 'off', back: true, off: ['chat'], ...p.notify }, morph: MORPHS[p.morph] ? p.morph : 'robot', enter: p.enter || '', keys: { ptt: null, mute: null, deaf: null, whisper: null, again: null, clip: null, morph: null, over: null, ...p.keys }, over: { ...OVER, ...p.over }, shut: p.shut === 'tray' ? 'tray' : 'quit', mini: { pin: true, at: null, ...p.mini }, pads: p.pads || structuredClone(PADS), audio: { duck: true, ...b.audio, ...p.audio, morph: '' } };
  // Above 100 % a slider does more than it did, and quiet people are made louder by themselves: who was turned up by hand for that is back at 100 %.
  if (!prefs.loudSet) { for (const l of [prefs.volumes, prefs.hushed || {}]) for (const k in l) if (l[k] > 1) l[k] = 1; const v = prefs.audio.out_gain; if (v > 1) { prefs.audio.out_gain = Math.round((1 + Math.log10(Math.min(v, 2)) / .6) * 20) / 20; call('set_audio', { cfg: prefs.audio }); } prefs.loudSet = 1; if (known) save(); }
  // Sounds that came later join once; what the user took out stays out.
  [botSongs, botAll] = b.songs || [0, 0]; version = b.version || ''; if (!known) prefs.news = version; const since = { 5: PADS.length, 4: PADS.length, 3: PADS.length, 2: 30 }[prefs.padSet] ?? 6;
  if (p.pads && !(prefs.padSet > 3)) for (const x of p.pads) for (const k of since < PADS.length ? ['meme', 'mood', 'own'] : ['own']) if (x.kind === KINDS[k] || x.kind === EN[KINDS[k]]) x.kind = k; // a group of the user that is one of ours now
  if (p.pads) prefs.pads = [...p.pads, ...structuredClone(PADS.slice(since)).filter(d => !p.pads.some(x => x.path === d.path))];
  // What came with the app stands in one group. What the user brought stands first.
  if (!(prefs.padSet > 3)) {
    const ours = builtin, l = prefs.pads; for (const x of l) if (ours(x) && (!x.kind || Object.hasOwn(KINDS, x.kind))) x.kind = 'own';
    prefs.pads = [...l.filter(x => !ours(x)), ...structuredClone(SITE).filter(d => !l.some(x => x.src === d.src)), ...l.filter(ours)];
  }
  // 0.19 and 0.20 filled the other groups with links to the site; he wants those empty until the user adds something. One that the user moved elsewhere stays there.
  if (p.pads && !(prefs.padSet > 4)) { for (const x of prefs.pads) if (x.kind && x.kind === LINKS[x.id]) x.kind = 'own'; save(); }
  prefs.padSet = 5;
  if (!prefs.led) { prefs.led = true; prefs.theme = 'artech'; } // settings from before 0.9 start with the default; a choice made after that is kept
  $('#connect').nickname.value = prefs.nickname; $('#fxLocal').value = prefs.audio.fx_local; const want = prefs.panel;
  body.dataset.panel = want || 'chat'; body.classList.toggle('noside', !want); if (want) panel(want, true);
  fill($('#fxLocal')); if (!THEMES[prefs.theme]) prefs.theme = 'artech'; root.dataset.rail = prefs.rail; root.dataset.theme = prefs.theme; root.dataset.mode = THEMES[prefs.theme][1]; paintLogo(); ids = await call('identity', { act: 'list', id: '', name: '' }).catch(() => ids) || ids; drawVol(); setLang(prefs.lang || 'en'); pushKeys(); drawServers(); appear();
  on('status', onStatus); on('state', onState); on('chat', onChat); on('people', onPeople); on('music', onMusic); on('icon', onIcon); on('face', onFace); on('face_sent', onFaceSent); on('game', g => { tally(); game = g; }); on('info', onInfo); on('toast', c => { setMini(false); fromToast(c); }); on('mini', () => setMini(true)); on('mini_at', at => { if (small) { prefs.mini.at = at; clearTimeout(moved); moved = setTimeout(save, 400); } }); on('leaving', () => { leaving = true; keepNow(); }); on('no_keys', onNoKeys); on('said', v => telling.has(v.no) ? clipTold(v.no, false) : onSaid(v)); on('through', no => clipTold(no, true)); on('device', onDevice); on('mic', onMic).then(() => call('mic_state')).then(m => { if (m?.device && !standIn.input && !standIn.output) onDevice(m.device); if (m && mic.inOk == null) onMic(m); }).catch(() => {}); /* what was said before the page listened */ on('hotkey', onHotkey); on('voice', v => v.what === 'missed' ? hearing?.(tr('شنیدم، ولی شبیه هیچ فرمانی نبود')) : onVoice?.(v)); on('command', onCommand);
  on('whispers', onWhispers); on('echoes', v => { echoing = new Set(v); }); on('echo_told', onEchoTold);
  on('talk', t => { tally(); talk = t; paint(); if (state) follow(); if (small) drawMini(); }); on('error', onError);
  on('net', n => { netNow = n; drawNet(); }); on('line', onLine); on('admin', onAdmin); on('host', onHost); on('icons', onIcons); on('icon_put', onIconPut); on('file', onFile); on('shot', onShot); on('shot_sent', onShotSent); wireShots();
  new ResizeObserver(() => drawTiles(false)).observe($('#tiles')); addEventListener('resize', () => wake(400)); wake(); on('back', b => cameBack(b.from, AWAY, b.playing));
  // The first steps come before an invitation, so that it is read in the language chosen there.
  if (!prefs.guided || !known) { await guide().catch(() => {}); takeInvite(); } else await takeInvite();
  on('invite', takeInvite); takeInvite().then(lookForTrouble);
  call('set_face', { data: prefs.face, gone: prefs.faceGone }).catch(() => {}); call('show_game', { on: prefs.game }); lookForSupport(); lookForUpdate(); setInterval(lookForUpdate, 6 * 36e5); lookAround(); setInterval(lookAround, EACH);
})();
