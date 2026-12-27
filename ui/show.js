'use strict';
/* "Show me": opens the real place in the app and points at it, one step after the other.
   Every line of the newest version in `news.js` has an entry here (`features.py show` checks it); `also` names lines of other versions about the same thing. */
const others = () => (state?.clients || []).filter(c => c.id !== state.me && !isBot(c) && !c.bot), someone = () => others().find(c => c.channel === mine()?.channel) || others()[0];
const nameIn = () => { const c = someone(); return c && $(`#rooms .who[data-id="${c.id}"]`); };
/** The smallest row, group or button with these words. */
const rowOf = (root, t) => [...($(root)?.querySelectorAll('.f,.row,button,fieldset') || [])].filter(e => e.textContent.includes(tr(t))).sort((a, b) => a.textContent.length - b.textContent.length)[0];
const point = e => ({ preventDefault() {}, stopPropagation() {}, currentTarget: e });
/** Where a step takes place. Without one it is the window itself. */
const inCfg = tab => Object.assign(async () => { if ($('#cfg').open) $(`#cfg [data-tab=${tab}]`).click(); else { cfgTab = tab; await openSettings(); } }, { box: '#cfg' });
const inPanel = p => () => panel(p, true), inPerson = () => { const e = nameIn(); if (e) { e.scrollIntoView({ block: 'nearest' }); person(someone().id, e); } }, inMore = () => { panel('chat', true); moreMenu($('#more')); };
const inRoom = () => { const c = state.channels.find(c => c.id === mine()?.channel), e = $('#rooms .room.here'); if (c && e) { e.scrollIntoView({ block: 'nearest' }); roomMenu(c, point(e)); } };
const inVote = Object.assign(() => { if (!$('#dlg').open) startVote(); }, { box: '#dlg' });
/** line of `news.js` → on: needs a server; steps: [what to point at, title, words, what to open first] */
const SHOW = {
  'مشکل صدا از کیه: خودش، تو یا سرور': { on: true, steps: [[nameIn, 'کنار اسمش رو ببین', 'صدای یکی که قطع و وصل شه، این‌جا یه علامت میاد.'], ['#pop', 'راست‌کلیک کن', 'بالای این منو می‌گه مشکل از نت اونه، نت تو یا سرور.', inPerson], ['#net', 'نت خودت', 'اگه صدای تو بد به بقیه برسه، این بالا می‌نویسه.']] },
  'عکس توی چت کانال، با Ctrl+V': { on: true, steps: [['#say', 'عکس رو این‌جا بچسبون', 'عکسی که کپی کردی رو با Ctrl+V بیار. اول خودت می‌بینیش، با Enter می‌ره.', inPanel('chat')], [() => rowOf('#pop', 'عکس'), 'یا از روی کامپیوتر', 'از دکمه‌ی + یه عکس انتخاب کن.', inMore]] },
  'فرمان‌های آهنگ توی چت، مثل ‎!play و ‎!skip': { on: true, steps: [['#pMusic', 'اول بات رو بیار', 'بعد از «فرمان‌های چت» پوشه‌ی آهنگ‌هات رو انتخاب کن.', inPanel('music')], ['#say', 'توی چت بنویس ‎!play', 'اسم آهنگ رو جلوش بنویس. ‎!skip می‌ره بعدی، ‎!help بقیه‌ی فرمان‌ها رو می‌گه.', inPanel('chat')]] },
  'آمار: با کی بودی و چی بازی کردی': { on: true, steps: [[() => rowOf('#pPeople', 'آمار'), 'آمارت این‌جاست', 'فقط روی کامپیوتر خودت می‌مونه.', inPanel('people')]] },
  'ساختن و ویرایش کانال، بن‌ها، شکایت‌ها و کلیدها': { on: true, steps: [['#pop', 'راست‌کلیک روی کانال', 'ساختن، ویرایش و حذفش این‌جاست.', inRoom], [() => rowOf('#pop', 'مدیریت سرور'), 'مدیریت سرور', 'بن‌ها، شکایت‌ها و کلیدها این توئه. روی جای خالی کانال‌ها راست‌کلیک کن تا بیاد.', () => roomMenu(null, point($('#rooms')))]] },
  'درخواست اجازه‌ی حرف زدن': { on: true, steps: [['#micText', 'اجازه بخواه', 'توی کانالی که اجازه‌ی حرف زدن نداری، دکمه‌ش این‌جا میاد.'], [nameIn, 'اگه مدیری', 'روی اسم کسی که اجازه خواسته راست‌کلیک کن و بهش بده.']] },
  'کلید پچ‌پچ، کنار خودش': { also: ['پچ‌پچ با یکی دو نفر'], on: true, steps: [[() => rowOf('#pop', 'پچ‌پچ'), 'انتخابش کن', 'روی اسمش راست‌کلیک کن و پچ‌پچ رو روشن کن. این فقط می‌گه کی بشنوه.', inPerson], [() => rowOf('#cfg .body', 'پچ‌پچ'), 'یه کلید بهش بده', 'بدون کلید، پچ‌پچ کار نمی‌کنه.', inCfg('keys')], ['#mic', 'کلید رو نگه دار و حرف بزن', 'فقط اونایی که انتخاب کردی می‌شنون. ولش کنی، باز همه می‌شنون.']] },
  'راهنمای قدم‌به‌قدم برای چیزهای تازه': { steps: [[() => rowOf('#cfg .phead', 'راهنما'), 'همیشه این‌جاست', 'هر وقت یادت رفت چیزی کجاست، از این‌جا پیداش کن.', inCfg('sound')]] },

  'دوست‌های آنلاین، از صفحه‌ی اول هم': { steps: [[() => rowOf('#cfg .body', 'از صفحه‌ی اول ببین')?.parentElement, 'کی آنلاینه؟', 'روشن باشه، زیر اسم هر سرور می‌بینی کی توشه.', inCfg('notify')]] },
  '«چی گفت؟»: ده ثانیه‌ی آخر حرف بقیه، دوباره': { on: true, steps: [[() => rowOf('#pop', 'چی گفت؟'), 'چی گفت؟', 'ده ثانیه‌ی آخر حرف بقیه رو فقط برای خودت پخش می‌کنه.', inMore], [() => rowOf('#cfg .body', 'چی گفت؟'), 'با کلید هم می‌شه', 'وسط بازی راحت‌تره.', inCfg('keys')]] },
  'رأی‌گیری توی چت': { on: true, steps: [[() => rowOf('#pop', 'رأی‌گیری'), 'از دکمه‌ی + شروع کن', 'رأی‌گیری توی چت همین کانال باز می‌شه.', inMore], ['#dlg', 'سؤال و گزینه‌ها', 'بقیه یکی رو می‌زنن، یا شماره‌ش رو توی چت می‌نویسن.', inVote]] },
  'تیم‌کشی شانسی': { on: true, steps: [[() => rowOf('#pop', 'تیم‌کشی'), 'تیم‌کشی', 'آدم‌های کانال رو شانسی تیم می‌کنه و هر تیم رو می‌بره توی کانال خودش.', inMore]] },
  'هر صدا از یه طرف': { steps: [[() => rowOf('#cfg .body', 'هرکی از یه طرف'), 'هرکی از یه طرف', 'با هدفون، صدای هر نفر از یه سمت میاد.', inCfg('sound')]] },
  'تنظیم خودکار صدا با یه کلیک': { also: ['چک میکروفون، که مشکلش رو هم درست می‌کنه'], steps: [['#check', 'یه بار بزن و حرف بزن', 'بهترین تنظیم رو برای صدات پیدا می‌کنه. بدت اومد، برش گردون.', inCfg('sound')]] },
  'مخاطبین، با اسمی که خودت می‌ذاری': { on: true, steps: [[() => rowOf('#pop', 'ذخیره توی مخاطبین') || rowOf('#pop', 'تغییر اسمش برای خودم'), 'با راست‌کلیک ذخیره‌ش کن', 'اسمی که می‌ذاری رو فقط خودت می‌بینی.', inPerson], ['#pPeople', 'همه‌شون این‌جان', 'اسم یکی رو بزن تا بهش پیام بدی.', inPanel('people')]] },
  'صدای استودیویی': { steps: [[() => rowOf('#cfg .body', 'صدای استودیویی'), 'صدای استودیویی', 'بقیه صدات رو شفاف‌تر و یکدست‌تر می‌شنون.', inCfg('sound')], [() => rowOf('#cfg .body', 'صدای خودم رو بشنوم'), 'اول خودت بشنو', 'بزن و حرف بزن تا فرقش رو ببینی.', inCfg('sound')]] },
  'شفاف کردن صدای بم یه نفر': { on: true, steps: [[() => rowOf('#pop', 'شفاف کردن صداش'), 'وقتی صداش بم و گنگه', 'روی اسمش راست‌کلیک کن و این رو روشن کن. فقط برای خودت عوض می‌شه.', inPerson]] },
  'تغییر صدا: ربات، بی‌سیم، غار، زیر آب، بم و زیر': { steps: [['#cfg .morphs', 'یه صدا انتخاب کن', 'بقیه صدات رو این‌جوری می‌شنون.', inCfg('voice')]] },
  'صدای ورود خودت به کانال': { steps: [[() => rowOf('#cfg .body', 'کدوم صدا'), 'با چی وارد شی؟', 'هر بار که می‌ری توی یه کانال، بقیه این رو می‌شنون.', inCfg('voice')]] },
  'ساندبورد: پیدا کردن صدا از اینترنت و ۱۲ صدای تازه': { on: true, steps: [['#kinds .find', 'صدای تازه پیدا کن', 'اسمش رو بنویس، گوش بده، بعد اضافه‌ش کن.', inPanel('fx')]] },
  'عکس پروفایل': { steps: [['#cfg .facebox', 'عکست رو بذار', 'توی همه‌ی سرورها همین رو می‌بینن.', inCfg('safe')]] },
  'پنجره‌ی کوچیکی که رو می‌مونه': { steps: [['#toMini', 'پنجره‌ی کوچیک', 'برنامه رو کوچیک می‌کنه و روی بقیه‌ی پنجره‌ها نگهش می‌داره.']] },
  'نمایش روی بازی، با ظاهر دلخواه': { steps: [['#cfg .body fieldset', 'روی بازی', 'روشنش کن، بعد جا و پررنگیش رو خودت تنظیم کن.', inCfg('over')]] },
};
const showOf = line => SHOW[line] || Object.values(SHOW).find(s => s.also?.includes(line));

/* ---------- the light ---------- */
let walking = null, showNext = null;
/** Ends what is being shown. `done`: the user has seen it or skipped it. */
function endWalk(done) {
  const w = walking; if (!w) return; walking = null; const c = $('#coach'); if (c.matches(':popover-open')) c.hidePopover(); c.hidden = true; body.append(c); $('#pop').popover = 'auto'; if (done) w.done?.();
}
/** steps as in `SHOW`. What a step opened stays open for the next one if that is in the same place. */
function walk(steps, done) { endWalk(); walking = { steps, done, i: -1 }; $('#pop').hidePopover?.(); $('#pop').popover = 'manual'; stepOn(1); }
async function stepOn(by) {
  const w = walking; if (!w || w.busy) return; w.i += by; if (w.i >= w.steps.length) return endWalk(true);
  const c = $('#coach'), [q, t, p, open] = w.steps[w.i], tip = $('#tip'), box = open?.box || ''; w.busy = true;
  if (c.matches(':popover-open')) c.hidePopover(); body.append(c); $('#pop').hidePopover?.(); for (const d of ['#cfg', '#dlg', '#big']) if (d !== box) $(d).close();
  try { await open?.(); } catch { /* the words are still true */ } w.busy = false; if (walking !== w) return;
  const last = w.i === w.steps.length - 1, many = w.steps.length > 1;
  w.at = () => typeof q === 'string' ? $(q) : q?.();
  tip.replaceChildren(el('h2', {}, tr(t)), el('p', {}, tr(p)), el('.acts', {}, el('button.go', { type: 'button', onclick: () => stepOn(1) }, last ? tr('فهمیدم') : tr('بعدی')), many ? el('small', {}, tr('{0} از {1}', fa(w.i + 1), fa(w.steps.length))) : '', last ? '' : el('button.text', { type: 'button', onclick: () => endWalk(true) }, tr('رد کن'))));
  // Above everything, also above an open dialog, and still to be clicked there.
  (box ? $(box) : body).append(c); c.hidden = false; c.showPopover(); w.at()?.scrollIntoView({ block: 'nearest' }); aim(); tip.querySelector('.go').focus({ preventScroll: true });
}
/** Puts light and words where the thing is; without it the words stand in the middle. */
function aim() {
  if (!walking || $('#coach').hidden) return; const h = $('#hole'), tip = $('#tip'), r = walking.at()?.getBoundingClientRect(), w = tip.offsetWidth, H = tip.offsetHeight, there = !!r && r.width > 0 && r.height > 0;
  h.classList.toggle('none', !there); let x = (innerWidth - w) / 2, y = (innerHeight - H) / 2;
  if (there) {
    const s = (k, v) => { h.style[k] = v + 'px'; }; s('left', r.left - 6); s('top', r.top - 6); s('width', r.width + 12); s('height', r.height + 12);
    const side = r.height > innerHeight * .5 || r.top < H + 70 && innerHeight - r.bottom < H + 40;
    x = side ? (r.width > innerWidth * .4 ? r.left + r.width / 2 - w / 2 : r.left > w + 30 ? r.left - w - 22 : r.right + 22) : r.left + r.width / 2 - w / 2; y = side ? r.top + Math.min(60, r.height / 4) : r.top > H + 70 ? r.top - H - 20 : r.bottom + 20;
  } else for (const k of ['left', 'top', 'width', 'height']) h.style[k] = k === 'left' || k === 'top' ? '50%' : '0';
  tip.style.left = Math.max(12, Math.min(innerWidth - w - 12, x)) + 'px'; tip.style.top = Math.max(50, Math.min(innerHeight - H - 12, y)) + 'px';
}
addEventListener('resize', aim);
addEventListener('keydown', e => {
  if (!walking || $('#coach').hidden) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); endWalk(true); }
  if (e.key === 'Tab') { e.preventDefault(); const l = [...$('#tip').querySelectorAll('button')], n = l.length; l[(l.indexOf(document.activeElement) + (e.shiftKey ? n - 1 : 1)) % n]?.focus(); }
}, true);

/* ---------- where to start it ---------- */
/** Shows these lines; what needs a server waits until there is one. */
function showMe(lines) {
  const l = [...new Set(lines.map(showOf).filter(Boolean))], later = l.some(s => s.on) && !state; if (!l.length) return; $('#dlg').close();
  if (later) { showNext = lines; return toast(tr('وصل شو تا نشونت بدم')); } showNext = null; walk(l.flatMap(s => s.steps));
}
const showBtn = line => showOf(line) ? el('button.text', { type: 'button', ariaLabel: tr('نشونم بده: {0}', tr(line)), onclick: () => showMe([line]) }, tr('نشونم بده')) : '';
/** On the server at last: the first tour, or what the user wanted to see. */
function arrived() {
  if (!state || walking || document.querySelector('dialog[open]')) return; const l = showNext;
  if (!prefs.toured) return walk(TIPS, () => { prefs.toured = true; save(); if (l) showMe(l); }); if (l) showMe(l);
}
/** Everything that can be shown, from the settings. */
function showList() {
  const d = $('#dlg'); d.replaceChildren(el('h2', {}, tr('راهنما')), el('.news', { tabIndex: 0 }, el('ul', {}, Object.keys(SHOW).map(t => el('li', { dir: 'auto' }, el('span', {}, tr(t)), showBtn(t))))),
    el('.acts', {}, el('button.go', { type: 'button', onclick: () => d.close() }, tr('بستن')), el('button.text', { type: 'button', onclick: () => { d.close(); guide(); } }, tr('راهنمای شروع'))));
  d.classList.add('own'); d.onclose = () => d.classList.remove('own'); if (!d.open) d.showModal();
}
