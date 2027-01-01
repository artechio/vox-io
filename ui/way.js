'use strict';
/* The way to a server: what is being done while we wait, and, when there is no way in, whose fault it is and what helps.
   Silence is judged by `core/src/why.rs`; a server that refuses says the reason by itself. */
const SIDE = { net: 'مشکل از اینترنتته', server: 'مشکل از سروره', addr: 'مشکل از آدرسه', pass: 'مشکل از رمزه', name: 'مشکل از اسمته', app: 'مشکل از برنامه‌ست', both: 'مشکل از سرور یا آدرسشه', line: 'ارتباطت با سرور نصفه موند' };
/** code → [whose fault, what happened and what to do] */
const WHY = {
  NoNetwork: ['net', 'این کامپیوتر به هیچ شبکه‌ای وصل نیست. وای‌فای یا کابل رو چک کن.'],
  NoInternet: ['net', 'اینترنتت جواب نمی‌ده. اول اینترنتت رو درست کن، بعد دوباره امتحان کن.'],
  NoDns: ['net', 'اینترنتت وصله، ولی نمی‌تونه آدرس‌ها رو پیدا کنه. مودم رو خاموش و روشن کن.'],
  NoUdp: ['net', 'اینترنتت وصله، ولی به نظر میاد اجازه‌ی تماس صوتی نمی‌ده. اگه VPN روشنه، خاموش یا عوضش کن.'],
  Filtered: ['net', 'این آدرس روی اینترنت تو بسته‌ست. از صاحب سرور آدرس عددیش رو بگیر.'],
  NotFound: ['addr', 'این آدرس پیدا نشد. ببین درست نوشتیش.'],
  BadAddress: ['addr', 'این آدرس درست نوشته نشده. باید مثل ts.example.com یا ts.example.com:9987 باشه.'],
  WrongPort: ['addr', 'سرور روشنه، ولی روی این پورت جواب نمی‌ده. عدد بعد از «:» رو از صاحب سرور بپرس.'],
  Silent: ['server', 'اینترنتت وصله، ولی سرور جواب نمی‌ده. احتمالاً خاموشه. اگه VPN روشنه، یه بار بدون VPN امتحان کن.'],
  SilentHome: ['server', 'سرور جواب نمی‌ده. احتمالاً خاموشه.'], Stopped: ['server', 'کامپیوتر سرور روشنه، ولی خود سرور جواب نمی‌ده. یا خاموش شده، یا پورتش عوض شده.'],
  NoNick: ['net', 'این اسم کوتاه از روی اینترنت تو پیدا نشد. آدرس کامل سرور رو از صاحبش بگیر.'],
  Closed: ['server', 'کامپیوتر سرور روشنه، ولی تیم‌اسپیک روش جواب نمی‌ده. یا خاموشه، یا پورتش فرق داره.'],
  HalfWay: ['line', 'سرور جواب داد، ولی وسط کار ساکت شد. یه بار دیگه امتحان کن.'],
  OldServer: ['server', 'نسخه‌ی تیم‌اسپیک این سرور خیلی قدیمیه. صاحب سرور باید به‌روزش کنه.'],
  Strange: ['server', 'سرور جواب داد، ولی برنامه جوابش رو نفهمید. شاید سرور تیم‌اسپیک ۳ نباشه.'],
  ServerMaxclientsReached: ['server', 'سرور پره. وقتی یکی رفت، دوباره امتحان کن.'], ClientProtocolLimitReached: ['server', 'سرور پره. وقتی یکی رفت، دوباره امتحان کن.'],
  ServerIsNotRunning: ['server', 'سرور خاموشه. صاحب سرور باید روشنش کنه.'], ServerIsShuttingDown: ['server', 'سرور داره خاموش می‌شه. چند دقیقه دیگه دوباره امتحان کن.'],
  ConnectFailedBanned: ['server', 'از این سرور بن شدی. فقط مدیر سرور می‌تونه برت گردونه.'],
  ClientVersionOutdated: ['server', 'سرور این نسخه از برنامه رو قبول نمی‌کنه.'], IdentityLevel: ['server', 'این سرور سطح امنیت خیلی بالایی می‌خواد.'],
  ClientTooManyClonesConnected: ['server', 'سرور فکر می‌کنه از قبل وصلی. اگه جای دیگه‌ای وصلی، اون‌جا قطعش کن؛ وگرنه یه دقیقه صبر کن.'],
  ClientIsFlooding: ['server', 'پشت سر هم وصل شدی و سرور چند لحظه راهت نمی‌ده. یه دقیقه دیگه امتحان کن.'],
  ClientNicknameInuse: ['name', 'یکی با همین اسم توی سروره. یه اسم دیگه بنویس.'], ShortName: ['name', 'سرور اسمت رو قبول نکرد. باید ۳ تا ۳۰ حرف باشه.'],
  ServerInvalidPassword: ['pass', 'رمز سرور اشتباهه. دوباره بنویسش.'], NeedsPassword: ['pass', 'این سرور رمز داره. رمز رو از صاحب سرور بگیر.'],
};
WHY.Timeout = WHY.Silent; WHY.ParameterInvalidSize = WHY.ShortName;
/** [whose fault, the words]. `s`: the server it is about. Somebody who was on it before had the right address. */
function whyNot(e, s) {
  const code = e.code === 'ServerInvalidPassword' && !s?.password ? 'NeedsPassword' : e.code === 'WrongPort' && s?.title ? 'Stopped' : e.code, w = WHY[code]; if (!w) return e.code === 'Other' ? ['app', tr('برنامه به یه مشکل ناشناخته خورد: {0}', iso(e.detail || ''))] : ['server', errText(e)];
  if (s?.title || !/^(Silent|SilentHome|Timeout|Closed)$/.test(code)) return [w[0], tr(w[1])];
  return ['both', tr(code === 'Closed' ? w[1] : code === 'SilentHome' ? 'سرور جواب نمی‌ده. یا خاموشه، یا آدرسش درست نیست.' : 'اینترنتت وصله، ولی سرور جواب نمی‌ده. یا خاموشه، یا آدرسش درست نیست. اگه VPN روشنه، یه بار بدون VPN امتحان کن.')];
}
const whyText = (e, s) => { const [side, t] = whyNot(e, s); return tr(SIDE[side]) + '. ' + t; };

/** null while nobody waits. step: 0 the address, 1 the server is asked, 2 it lets us in, 3 it did not work and the reason is looked for. */
let way = null, wayT = 0, helloSaid = '';
const STEPS = ['داره آدرس سرور رو پیدا می‌کنه…', 'منتظر جواب سروره…', 'سرور جواب داد، داره وارد می‌شه…', 'وصل نشد. داره می‌گرده ببینه مشکل از کجاست…'];
const LONG = 4000; // after that much silence it says that it still waits
function goOn(step = 0, hint = '', level = 0) {
  if (!way) way = { from: Date.now() }; Object.assign(way, { step, hint, level }); clearTimeout(wayT); const left = way.from + LONG - Date.now(); if (step < 2 && left > 0) wayT = setTimeout(drawWay, left); drawWay();
}
function wayWords() {
  if (way.level) return tr('سرور سطح امنیت {0} می‌خواد؛ چند دقیقه طول می‌کشه…', fa(way.level));
  if (way.step < 2 && way.hint) return tr(way.hint === 'NoNetwork' ? 'این کامپیوتر به هیچ شبکه‌ای وصل نیست. هنوز داره تلاش می‌کنه…' : 'اینترنتت جواب نمی‌ده. هنوز داره تلاش می‌کنه…');
  return tr(way.step === 1 && Date.now() - way.from >= LONG ? 'سرور هنوز جواب نداده. یه کم دیگه صبر می‌کنه…' : STEPS[way.step]);
}
/** On the start page below the button; on the page of a server, where we go from one to another, in the middle. What stands there is changed, not made anew, so the light runs on. */
function drawWay() {
  const there = body.dataset.view === 'app' && !state, box = $('#wait'), msg = $('#helloMsg'); box.hidden = !way || !there; $('#goBtn').disabled = !!way; 
  for (const e of [msg, box]) { let fresh = false;
    if (!way || e === box !== there) { if (e === box || way) e.replaceChildren(); continue; }
    if (!e.querySelector('.way')) { e.className = 'ok'; e.replaceChildren(el('b', { dir: 'auto' }), el('.way', { ariaHidden: 'true' }, STEPS.slice(0, 3).map(() => el('i'))), el('span'), el('button.text', { type: 'button', onclick: () => $('#leave').click() }, tr('بی‌خیال'))); fresh = true; }
    const t = wayWords(), s = e.querySelector('span'); e.querySelector('b').textContent = tr('وصل شدن به {0}', iso(current?.title || current?.address || '')); if (s.textContent !== t) s.textContent = t;
    [...e.querySelectorAll('.way i')].forEach((i, n) => { i.className = way.step === 3 ? '' : n < way.step ? 'y' : n === way.step ? 'now' : ''; }); e.querySelector('.way').classList.toggle('seek', way.step === 3); if (fresh) e.scrollIntoView({ block: 'nearest' });
  }
  drawMini();
}
/** The end of the way: in, given up, or plain words about what became of us on the server. */
function hello(t) { way = null; clearTimeout(wayT); drawWay(); const e = $('#helloMsg'); e.className = ''; e.textContent = helloSaid = t || ''; drawMini(); }
/** No way in. */
function noWay(e) {
  const s = current, to = going, /* an invitation still wants to go to its channel */ [side, t] = whyNot(e, s), kept = s && prefs.servers.includes(s), b = (t, f) => el('button.text', { type: 'button', onclick: f }, t), fix = side === 'addr' || side === 'name' || side === 'pass';
  hello(''); helloSaid = t; const m = $('#helloMsg'); m.className = 'why';
  m.replaceChildren(kept ? el('small', { dir: 'auto' }, s.title || s.address) : '', el('b', {}, tr(SIDE[side])), el('p', {}, t), el('.acts', {}, fix && kept ? b(tr('ویرایش سرور'), () => serverForm(s)) : '', s && !(fix && !kept) ? b(tr('دوباره امتحان کن'), () => { join(s); going = to; }) : '', side === 'app' ? b(tr('گزارش باگ'), report) : ''));
  m.scrollIntoView({ block: 'nearest' }); drawMini();
}
