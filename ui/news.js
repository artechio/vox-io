'use strict';
/* What is new, the newest first; the same lines stand in CHANGELOG.md. A new version needs an entry here, in `en.js` and there. */
const NEWS = [
  ['0.21.0', ['جابه‌جا کردن کانال‌ها با موس', 'گروه‌ها، نقش‌ها و همه‌ی دسترسی‌ها', 'آیکن برای کانال‌ها و گروه‌ها', 'بنر سرور', 'پیام آفلاین برای کسی که نیست', 'فایل‌های کانال: فرستادن و گرفتن', 'آدم‌ها زیر اسم کانال خودشونن', 'تم Artech مرتب‌تر و خواناتر شد', 'دیدن عکس پروفایل توی اندازه‌ی اصلی', 'تازه‌ها دیگه خودش باز نمی‌شه؛ دکمه‌ش سبز می‌شه و می‌گه چندتاست']],
  ['0.20.3', ['برنامه امن‌تر شد', 'سرورهایی که سطح امنیتی بالا می‌خوان هم وصل می‌شن', 'پیامی که نرسه، متنش برمی‌گرده سر جاش']],
  ['0.20.2', ['اعلان‌ها کنار تازه‌ها: هیچ پیامی گم نمی‌شه', 'نمایش روی بازی تا بازی جلوی چشمته می‌مونه', 'اینترنت که یه لحظه قطع بشه، از سرور پرت نمی‌شی', 'هدست که برگرده، صدا هم برمی‌گرده روش']],
  ['0.20.1', ['ساندبورد: خودت می‌گی هر صدا بره توی کدوم دسته', 'بات موزیک: عقب و جلو بردن آهنگ', 'صداهای تازه برای ورود، خروج و پیام']],
  ['0.20.0', ['لینک دعوت، که دوستت رو یه‌راست میاره توی کانالت', 'وقتی نبودی: کی اومد، کی رفت و کی صدات کرد', 'چت‌هات می‌مونن، حتی بعد از بستن برنامه', 'بات موزیک صفش یادش می‌مونه و از همون‌جا ادامه می‌ده', 'دعوت بچه‌های تیم‌اسپیک به Vox I/O']],
  ['0.19.0', ['مشکل صدا از کیه: خودش، تو یا سرور', 'عکس توی چت کانال، با Ctrl+V', 'فرمان‌های آهنگ توی چت، مثل ‎!play و ‎!skip', 'آمار: با کی بودی و چی بازی کردی', 'ساختن و ویرایش کانال، بن‌ها، شکایت‌ها و کلیدها', 'درخواست اجازه‌ی حرف زدن', 'کلید پچ‌پچ، کنار خودش', 'ساندبورد: صداهای معروف myinstants توی گروه‌ها', 'راهنمای قدم‌به‌قدم برای همه‌ی امکانات']],
  ['0.18.1', ['تنظیمات مرتب‌تر توی پنجره‌ی کوچیک']],
  ['0.18.0', ['دوست‌های آنلاین، از صفحه‌ی اول هم', '«چی گفت؟»: ده ثانیه‌ی آخر حرف بقیه، دوباره', 'پچ‌پچ با یکی دو نفر', 'رأی‌گیری توی چت', 'تیم‌کشی شانسی', 'هر صدا از یه طرف']],
  ['0.17.0', ['تنظیم خودکار صدا با یه کلیک', 'آیکن سرور، تازه با هر بار وصل شدن']],
  ['0.16.0', ['چک میکروفون، که مشکلش رو هم درست می‌کنه']],
  ['0.15.0', ['مخاطبین، با اسمی که خودت می‌ذاری', 'صدای استودیویی', 'شفاف کردن صدای بم یه نفر', 'صدای بلند میکروفون دیگه بریده نمی‌شه', 'میکروفون و صدای بسته، کنار اسم‌ها', 'عکس برای بات موزیک', 'فهرست تازه‌ها', 'فرستادن عکس پروفایل به سرورهای بیشتر', 'پیدا کردن صدا با پروکسی ویندوز', 'پیام روشن‌تر وقتی وصل نمی‌شی']],
  ['0.14.0', ['تغییر صدا: ربات، بی‌سیم، غار، زیر آب، بم و زیر', 'صدای ورود خودت به کانال', 'کم شدن موزیک بات موقع حرف', 'ساندبورد: پیدا کردن صدا از اینترنت و ۱۲ صدای تازه', 'حذف خودکار نویز و اکوی بقیه', 'هدف و حامی‌ها توی صفحه‌ی شروع', 'چک کردن دستی آپدیت']],
  ['0.13.0', ['عکس پروفایل', 'ساندبورد: ۳۰ صدا و گروه‌های خودت', 'پنجره‌ی کوچیکی که رو می‌مونه', 'آیکن کنار ساعت']],
  ['0.12.0', ['نمایش روی بازی، با ظاهر دلخواه', 'آرتک، تم پیش‌فرض', 'حذف اکوی یه نفر']],
  ['0.11.0', ['تم آرتک از نو', 'بستن موزیک و ساندبورد بقیه برای خودت', 'اعلان ویندوز', 'کشیدن آدم‌ها به کانال دیگه', 'منوی آدم‌ها با راست‌کلیک', 'سرورها چپ یا راست']],
  ['0.10.0', ['فهرست سرورها با یه کلیک', 'ابزار مدیرها', 'چند هویت، و آوردنش از برنامه‌ی رسمی', 'اعلان با صدا یا گفتار', 'صدای یه برنامه از بات', 'شش تم']],
];
const num = v => String(v || 0).split('.').reduce((a, x) => a * 1000 + +x, 0);
/** The versions this user has not read about, also those skipped by updating late. */
const missed = () => NEWS.filter(([v]) => num(v) > num(prefs.news) && num(v) <= num(version));
const unread = () => !!prefs && missed().length > 0;
let newsOf = null;
/** What is new, and beside it everything the app can do, each with a button that shows it in its real place (`show.js`). It never opens by itself: after an update the button in the title bar is green and says how many things are new. */
function showNews(page = 'new') {
  if (!newsOf || unread()) { const l = missed(); newsOf = l.length ? l : NEWS.slice(0, 1); }
  const fresh = unread() ? missed() : []; if (num(version) > num(prefs.news)) prefs.news = version; save(); drawUpdate(); const d = $('#dlg'), box = el('.news', { tabIndex: 0 }), go = el('button.go', { type: 'button' });
  const row = (t, id) => el('li' + (prefs.seen.includes(id) ? '.seen' : ''), { dir: 'auto' }, el('span', {}, tr(t)), id ? el('button.text', { type: 'button', ariaLabel: tr('نشونم بده: {0}', tr(t)), onclick: () => showMe([id]) }, prefs.seen.includes(id) ? tr('دوباره ببین') : tr('نشونم بده')) : '');
  const part = (t, rows) => el('section', {}, el('h3', {}, t), el('ul', {}, rows));
  const draw = p => {
    const all = p === 'all', ids = all ? IDS : [...new Set(newsOf.flatMap(([, l]) => l.map(showOf)).filter(Boolean))], left = ids.filter(k => !prefs.seen.includes(k));
    box.replaceChildren(...(all ? Object.entries(SHOW).map(([t, l]) => part(tr(t), Object.entries(l).map(([k, g]) => row(g.t, k)))) : NEWS.map(n => { const s = part(fa(n[0]), n[1].map(t => row(t, showOf(t)))); s.classList.toggle('fresh', fresh.includes(n)); return s; }))); box.scrollTop = 0;
    go.textContent = !left.length ? tr('دوباره همه رو نشونم بده') : left.length < ids.length ? tr('بقیه‌اش رو نشونم بده') : tr('همه رو نشونم بده'); go.onclick = () => showMe(left.length ? left : ids); go.hidden = !ids.length;
  };
  d.replaceChildren(el('h2', {}, tr('چی بلده؟')), seg(page, [['new', tr('تازه‌ها')], ['all', tr('همه‌ی امکانات')]], draw), box, el('.acts', {}, go, el('button.text', { type: 'button', onclick: () => d.close() }, tr('بستن')), el('button.text.first', { type: 'button', onclick: () => { d.close(); guide(); } }, tr('راهنمای شروع'))));
  draw(page); d.classList.add('own'); d.onclose = () => d.classList.remove('own'); if (!d.open) d.showModal();
}
