'use strict';
/* "Show me": opens the real place in the app and points at it, one step after the other.
   Every line of `news.js` about something that can be shown has a guide (`features.py show` checks it). */
const others = () => (state?.clients || []).filter(c => c.id !== state.me && !isBot(c) && !c.bot), someone = () => others().find(c => c.channel === mine()?.channel) || others()[0];
const nameIn = () => { const c = someone(); return c && $(`#rooms .who[data-id="${c.id}"]`); };
/** The smallest row, group or button with these words. */
const rowOf = (root, t) => [...($(root)?.querySelectorAll('.f,.row,.own,button,fieldset') || [])].filter(e => e.textContent.includes(tr(t))).sort((a, b) => a.textContent.length - b.textContent.length)[0];
const point = e => ({ preventDefault() {}, stopPropagation() {}, currentTarget: e });
/** Where a step takes place. Without one it is the window itself. */
const inCfg = tab => Object.assign(async () => { if ($('#cfg').open) $(`#cfg [data-tab=${tab}]`).click(); else { cfgTab = tab; await openSettings(); } }, { box: '#cfg' });
const inPanel = p => () => { if (p === 'chat') tab = 'channel'; panel(p, true); }, inPerson = () => { const e = nameIn(); if (e) { e.scrollIntoView({ block: 'nearest' }); person(someone().id, e); } }, inMore = () => { tab = 'channel'; panel('chat', true); moreMenu($('#more')); };
/** Somebody without Vox I/O, if there is one. */
const inForeign = () => { const c = state.clients.find(foreign), e = c && $(`#rooms .who[data-id="${c.id}"]`); if (e) { e.scrollIntoView({ block: 'nearest' }); person(c.id, e); } };
const inEmpty = () => { const e = $('#rooms'); roomMenu(null, point(e)); };
const inRoom = () => { const c = state.channels.find(c => c.id === mine()?.channel), e = $('#rooms .room.here'); if (c && e) { e.scrollIntoView({ block: 'nearest' }); roomMenu(c, point(e)); } };
const inGroups = Object.assign(() => { if (!$('#dlg').open) { deskTab = 'groups'; manage(); } }, { box: '#dlg' });
const inVote = Object.assign(() => { if (!$('#dlg').open) startVote(); }, { box: '#dlg' });
const inMe = () => { const e = $('#rooms .who.me'); e?.scrollIntoView({ block: 'nearest' }); person(state.me, e || $('#mic')); }, inOut = () => $('#outBtn').onclick({ currentTarget: $('#outBtn') });
const inAdmin = () => { const c = someone(), e = nameIn(); if (e) { e.scrollIntoView({ block: 'nearest' }); moderate(c, e); } }, inPad = () => { panel('fx', true); allPads(); const b = $('#pads .pad'), p = b && prefs.pads.find(p => p.id === b.dataset.id); if (p) padMenu(p, b); };
const cfgRow = t => () => rowOf('#cfg .body', t), popRow = t => () => rowOf('#pop', t);
/** Everything the app can do, by subject. t: name; of: lines of `news.js` about it; on: needs a server; off: stands on the start page; steps: [what to point at, title, words, what to open first].
    The words must also be true where the thing is not on the screen: then they stand alone in the middle. */
const SHOW = {
  'صدای خودت': {
    check: { t: 'تنظیم خودکار صدا', of: ['تنظیم خودکار صدا با یه کلیک', 'چک میکروفون، که مشکلش رو هم درست می‌کنه', 'صدای بلند میکروفون دیگه بریده نمی‌شه', 'ضبط صدا و تنظیم خودکار می‌شمارن و می‌گن کی ساکت باشی و کی حرف بزنی'], steps: [['#check', 'بزن، ساکت باش، بعد حرف بزن', 'بهترین تنظیم رو برای صدات پیدا می‌کنه. اگه خوشت نیومد، برش گردون.', inCfg('sound')]] },
    doctor: { t: 'صدام نمی‌ره', of: ['«صدام نمی‌ره»: می‌گه مشکل صدات از کجاست و درستش می‌کنه'], steps: [[() => [...document.querySelectorAll('#check .acts button')].at(-1), 'چرا صدات به بقیه نمی‌رسه؟', 'این دکمه رو بزن و پنج ثانیه حرف بزن. می‌گه مشکل از کجاست و با یه دکمه درستش می‌کنه.', inCfg('sound')]] },
    clean: { t: 'حذف نویز و اکو', steps: [[() => cfgRow('یکسان کردن بلندی')()?.closest('fieldset'), 'بدون نویز و اکو', 'صدای کیبورد و فن به بقیه نمی‌رسه، صدای بلندگوت هم برنمی‌گرده.', inCfg('sound')]] },
    studio: { t: 'صدای استودیویی', of: ['صدای استودیویی'], steps: [[cfgRow('صدای استودیویی'), 'صدای استودیویی', 'روشنش کن تا بقیه صدات رو شفاف‌تر و یکدست‌تر بشنون.', inCfg('sound')], [cfgRow('صدای خودم رو بشنوم'), 'اول خودت صدات رو بشنو', 'این رو بزن و حرف بزن تا فرقش رو بشنوی.', inCfg('sound')]] },
    mode: { t: 'زمان باز شدن میکروفون', steps: [[cfgRow('باز شدن میکروفون'), 'میکروفونت کی باز بشه؟', 'وقتی حرف می‌زنی، وقتی کلید رو نگه داشتی، یا همیشه.', inCfg('sound')]] },
    onlyme: { t: 'فقط صدای خودم', steps: [[cfgRow('فقط صدای خودم'), 'فقط صدای خودت شنیده بشه', 'یه بار ۱۵ ثانیه حرف بزن تا برنامه صدات رو یاد بگیره.', inCfg('voice')]] },
    cmds: { t: 'فرمان صوتی', steps: [[() => $('#cmdSw')?.closest('fieldset')?.querySelector('h3'), 'برنامه رو با صدات کنترل کن', 'کنار هر فرمان، دکمه‌ی ضبط رو بزن و فرمان رو سه بار بگو. از اون به بعد کافیه همون رو بگی.', inCfg('voice')]] },
    morph: { t: 'تغییر صدا', of: ['تغییر صدا: ربات، بی‌سیم، غار، زیر آب، بم و زیر'], steps: [['#cfg .morphs', 'یه صدا انتخاب کن', 'بقیه صدات رو این‌جوری می‌شنون.', inCfg('voice')]] },
    enter: { t: 'صدای ورود', of: ['صدای ورود خودت به کانال'], steps: [[cfgRow('انتخاب صدا'), 'صدای ورودت به کانال', 'هر بار که می‌ری توی یه کانال، بقیه این صدا رو می‌شنون.', inCfg('voice')]] },
    keys: { t: 'کلیدها', steps: [[cfgRow('کلیدها'), 'همه‌ی کلیدها', 'توی بازی هم کار می‌کنن.', inCfg('keys')]] },
  },
  'صدای بقیه': {
    blame: { t: 'مشکل صدا از کجاست؟', of: ['مشکل صدا از کجاست: طرف مقابل، تو یا سرور'], on: true, steps: [[nameIn, 'کنار اسم‌ها رو ببین', 'اگه صدای کسی قطع و وصل بشه، این‌جا یه علامت می‌بینی.'], ['#pop', 'راست‌کلیک کن', 'بالای این منو نوشته که مشکل از اینترنت اونه، اینترنت تو یا سرور.', inPerson], ['#net', 'اینترنت خودت', 'اگه صدات بد به بقیه برسه، این بالا نوشته می‌شه.']] },
    volume: { t: 'بلندی صدای هر نفر', on: true, steps: [[() => $('#pop input[type=range]')?.closest('.row'), 'یکی بلنده، یکی آروم؟', 'روی اسمش راست‌کلیک کن و بلندی صداش رو برای خودت کم یا زیاد کن.', inPerson]] },
    again: { t: 'چی گفت؟', of: ['«چی گفت؟»: پخش دوباره‌ی ده ثانیه‌ی آخر حرف بقیه'], on: true, steps: [[popRow('چی گفت؟'), 'چی گفت؟', 'ده ثانیه‌ی آخر حرف بقیه رو فقط برای خودت پخش می‌کنه.', inMore], [cfgRow('چی گفت؟'), 'با کلید هم کار می‌کنه', 'وسط بازی، کلید راحت‌تره.', inCfg('keys')]] },
    clip: { t: 'کلیپ از حرف‌ها', of: ['کلیپ از حرف‌های کانال برای ساندبورد: سی ثانیه‌ی آخر رو بگیر و ببر'], on: true, steps: [[popRow('کلیپ از حرف‌ها'), 'یکی حرف خنده‌داری زد؟', 'این رو بزن تا سی ثانیه‌ی آخر حرف‌های کانال رو ببری و به ساندبورد اضافه کنی. بقیه با یه پیام توی چت خبردار می‌شن.', inMore], [cfgRow('کلیپ از حرف‌ها'), 'با کلید هم کار می‌کنه', 'وسط بازی کلیدش رو بزن؛ کلیپ می‌مونه تا برگردی.', inCfg('keys')]] },
    bright: { t: 'شفاف کردن صدای بم', of: ['شفاف کردن صدای بم یه نفر'], on: true, steps: [[popRow('شفاف کردن صداش'), 'وقتی صداش بم و گنگه', 'روی اسمش راست‌کلیک کن و این گزینه رو روشن کن. صداش فقط برای خودت عوض می‌شه.', inPerson]] },
    undo: { t: 'حذف نویز و اکوی بقیه', of: ['حذف خودکار نویز و اکوی بقیه', 'حذف اکوی یه نفر'], on: true, steps: [[popRow('حذف نویز صداش'), 'دور و برش سروصداست؟', 'نویز خودکار حذف می‌شه. اگه نشد، حذف نویز رو از این‌جا روشن کن.', inPerson], [popRow('حذف اکوی صداش'), 'صدای خودت از میکروفونش برمی‌گرده؟', 'اکو خودکار حذف می‌شه. اگه نشد، حذف اکو رو از این‌جا روشن کن.', inPerson]] },
    hear: { t: 'بستن موزیک و ساندبورد بقیه', of: ['بستن صدای بات موزیک و ساندبورد بقیه برای خودت'], on: true, steps: [[popRow('ساندبورد بقیه'), 'چی می‌خوای بشنوی؟', 'از دکمه‌ی خروجی صدا می‌تونی موزیک یا ساندبورد رو فقط برای خودت ببندی.', inOut]] },
    even: { t: 'یکسان کردن بلندی بقیه', of: ['صدای ضعیف بقیه خودکار بلند می‌شه، و ولوم تا ۲۰۰٪ خیلی بلندتر از قبل می‌کنه'], steps: [[cfgRow('یکسان کردن بلندی بقیه'), 'صدای بقیه کمه؟', 'صدای هر نفر خودکار به یه بلندی می‌رسه. اگه نمی‌خوای، از این‌جا خاموشش کن.', inCfg('sound')]] },
    duck: { t: 'کم شدن صدای موزیک موقع حرف زدن', of: ['کم شدن صدای بات موزیک موقع حرف زدن بقیه'], on: true, steps: [[popRow('کم شدن موزیک موقع حرف زدن'), 'صدای موزیک خودکار کم می‌شه', 'وقتی یکی حرف می‌زنه، آهنگ بات برای تو آروم‌تر می‌شه.', inOut]] },
    place: { t: 'صدای هر نفر از یه طرف', of: ['شنیدن صدای هر نفر از یه طرف'], steps: [[cfgRow('صدای هر نفر از یه طرف'), 'صدای هر نفر از یه طرف', 'با هدفون، صدای هر نفر از یه سمت میاد.', inCfg('sound')]] },
    deaf: { t: 'بستن صدای همه', on: true, steps: [['#ears', 'یه لحظه سکوت', 'صدای همه رو قطع می‌کنه و میکروفون خودت رو هم می‌بنده.']] },
    output: { t: 'عوض کردن هدفون یا بلندگو', of: ['وقتی هدست دوباره وصل بشه، صدا هم به هدست برمی‌گرده'], on: true, steps: [['#outBtn', 'صدا از کجا پخش بشه؟', 'این رو بزن و هدفون یا بلندگوت رو انتخاب کن.']] },
  },
  'آدم‌ها': {
    greet: { t: 'پیام خصوصی و منوی هر نفر', of: ['منوی هر نفر با راست‌کلیک', 'دیدن عکس پروفایل توی اندازه‌ی اصلی'], on: true, steps: [[nameIn, 'روی اسمش بزن', 'چت خصوصیتون باز می‌شه.'], ['#pop', 'بقیه‌ی کارها با راست‌کلیک', 'هر کاری که با یه نفر داری، توی همین منو پیدا می‌شه.', inPerson]] },
    whisper: { t: 'پچ‌پچ', of: ['پچ‌پچ با کانال‌های دیگه فقط برای مدیر و فرمانده‌هاست، تا دو تا تیم نتونن با هم تقلب کنن', 'پچ‌پچ با یکی دو نفر', 'کلید پچ‌پچ، کنار گزینه‌ی پچ‌پچ', 'پچ‌پچ با کل یه کانال یا یه گروه'], on: true, steps: [[popRow('پچ‌پچ'), 'انتخاب کن با چه کسایی پچ‌پچ کنی', 'روی اسم یه نفر راست‌کلیک کن و پچ‌پچ رو روشن کن. این گزینه فقط مشخص می‌کنه چه کسایی پچ‌پچت رو بشنون.', inPerson], [cfgRow('پچ‌پچ'), 'برای پچ‌پچ یه کلید بذار', 'بدون کلید، پچ‌پچ کار نمی‌کنه.', inCfg('keys')], [popRow('پچ‌پچ با کی؟'), 'پچ‌پچ با چند نفر یا یه گروه', 'دکمه‌ی + و بعد «پچ‌پچ با کی؟» رو بزن و هر کسی یا هر گروهی رو که خواستی روشن کن. مدیر کانال‌های دیگه رو هم می‌بینه.', inMore], ['#mic', 'کلید رو نگه دار و حرف بزن', 'تا وقتی کلید رو نگه داری، فقط کسایی که انتخاب کردی صدات رو می‌شنون. ولش که کنی، دوباره همه می‌شنون.']] },
    people: { t: 'مخاطبین', of: ['مخاطبین، با اسمی که خودت می‌ذاری'], on: true, steps: [[() => rowOf('#pop', 'ذخیره توی مخاطبین') || rowOf('#pop', 'تغییر اسم توی مخاطبین'), 'با راست‌کلیک ذخیره کن', 'اسمی که می‌ذاری رو فقط خودت می‌بینی.', inPerson], ['#pPeople', 'همه‌ی مخاطبینت این‌جان', 'اسم یکی رو بزن تا بهش پیام بدی.', inPanel('people')]] },
    friends: { t: 'دوست‌های آنلاین', of: ['دیدن دوست‌های آنلاین، توی صفحه‌ی اول هم'], steps: [[() => cfgRow('نمایش توی صفحه‌ی اول')()?.parentElement, 'چه کسایی آنلاینن؟', 'اگه روشن باشه، توی صفحه‌ی اول زیر اسم هر سرور می‌بینی چه کسایی اون‌جان.', inCfg('notify')]] },
    face: { t: 'عکس پروفایل', of: ['عکس پروفایل', 'رفع مشکل نرسیدن عکس پروفایل به خیلی از سرورها'], steps: [['#cfg .facebox', 'عکست رو بذار', 'بقیه توی همه‌ی سرورها همین عکس رو می‌بینن.', inCfg('safe')]] },
    name: { t: 'تغییر اسم', on: true, steps: [[popRow('تغییر اسم'), 'اسمت رو عوض کن', 'روی اسم خودت راست‌کلیک کن و این گزینه رو بزن.', inMe]] },
    poke: { t: 'سیخونک', on: true, steps: [[popRow('سیخونک'), 'حواسش نیست؟', 'با سیخونک خبرش کن. می‌تونی یه پیام کوتاه هم همراهش بفرستی.', inPerson]] },
    drag: { t: 'بردن افراد به یه کانال دیگه با موس', of: ['بردن افراد به یه کانال دیگه با موس'], on: true, steps: [[nameIn, 'اسمش رو بکش', 'روی یه کانال دیگه رهاش کن تا اون نفر بره اون‌جا. سرور باید این اجازه رو بهت داده باشه.']] },
    invite: { t: 'لینک دعوت', of: ['لینک دعوت، که دوستت رو مستقیم میاره توی کانالت'], on: true, steps: [[() => rowOf('#pPeople', 'لینک دعوت'), 'دوستت رو به این‌جا دعوت کن', 'لینک کانالت رو کپی می‌کنه. برای دوستت بفرست تا با یه کلیک بیاد همین‌جا.', inPanel('people')], [popRow('لینک دعوت'), 'یا به یه کانال دیگه', 'روی هر کانال راست‌کلیک کن و لینکش رو بگیر.', inRoom]] },
    bring: { t: 'دعوت به Vox I/O', of: ['دعوت بچه‌های تیم‌اسپیک به Vox I/O'], on: true, steps: [['#rooms .ts', 'چه کسایی با تیم‌اسپیک اومدن؟', 'هر کسی که با تیم‌اسپیک اومده باشه، کنار اسمش یه TS کوچیک داره.'], [popRow('دعوت به Vox I/O'), 'دعوتش کن', 'روی اسمش راست‌کلیک کن و «دعوت به Vox I/O» رو بزن. لینک همین کانال براش فرستاده می‌شه.', inForeign]] },
    signs: { t: 'علامت میکروفون یا صدای بسته', of: ['علامت میکروفون یا صدای بسته، کنار اسم‌ها'], on: true, steps: [[() => $('#rooms .who:has(.shut svg)') || nameIn(), 'علامت کنار اسم', 'میکروفون یا هدفون خط‌خورده یعنی میکروفون یا صدای اون نفر بسته‌ست.']] },
    away: { t: 'نیستم', of: ['متن دلخواه برای «نیستم»'], on: true, steps: [[() => rowOf('#pop', 'نیستم') || rowOf('#pop', 'برگشتم'), 'داری می‌ری؟', 'روی اسم خودت راست‌کلیک کن و این گزینه رو بزن. بقیه می‌بینن که نیستی.', inMe], [() => rowOf('#pop', 'نیستم، با متن…') || rowOf('#pop', 'عوض کردن متن…'), 'بگو چرا نیستی', 'متنت کنار اسمت نشون داده می‌شه و برای دفعه‌ی بعد هم می‌مونه.', inMe]] },
    letters: { t: 'پیام آفلاین', of: ['پیام آفلاین برای کسی که نیست'], on: true, steps: [['#mailBtn', 'برای کسی که نیست بنویس', 'از این‌جا پیام بذار تا وقتی اومد بخونه.', inPanel('people')]] },
    stats: { t: 'آمار', of: ['آمار: با چه کسایی بودی و چی بازی کردی'], on: true, steps: [[() => rowOf('#pPeople', 'آمار'), 'آمارت این‌جاست', 'فقط روی کامپیوتر خودت می‌مونه.', inPanel('people')]] },
  },
  'چت': {
    kept: { t: 'چت‌های قبلی', of: ['چت‌هات می‌مونن، حتی بعد از بستن برنامه'], on: true, steps: [['#log', 'چت قبلی همین‌جاست', 'دفعه‌ی بعد که بیای توی همین سرور، پیام‌های قبلی هنوز هستن.', inPanel('chat')], [cfgRow('ذخیره‌ی چت‌ها'), 'نمی‌خوای چت‌ها بمونن؟', 'از این‌جا خاموشش کن تا پاک بشن.', inCfg('safe')]] },
    shots: { t: 'عکس توی چت', of: ['عکس توی چت کانال، با Ctrl+V'], on: true, steps: [['#say', 'عکس رو این‌جا بچسبون', 'عکسی که کپی کردی رو با Ctrl+V این‌جا بذار. اول خودت می‌بینیش، بعد با Enter فرستاده می‌شه.', inPanel('chat')], [popRow('عکس'), 'یا از روی کامپیوتر', 'از دکمه‌ی + یه عکس انتخاب کن.', inMore]] },
    files: { t: 'فایل‌های کانال', of: ['فایل‌های کانال: فرستادن و دانلود'], on: true, steps: [[popRow('فایل‌ها'), 'هر کانال فایل‌های خودش رو داره', 'روی کانال راست‌کلیک کن. از این‌جا می‌تونی فایل بفرستی یا فایل‌های بقیه رو دانلود کنی.', inRoom]] },
    vote: { t: 'رأی‌گیری', of: ['رأی‌گیری توی چت'], on: true, steps: [[popRow('رأی‌گیری'), 'از دکمه‌ی + شروع کن', 'رأی‌گیری توی چت همین کانال باز می‌شه.', inMore], ['#dlg', 'سؤال و گزینه‌ها', 'بقیه یه گزینه رو انتخاب می‌کنن یا شماره‌ی گزینه رو توی چت می‌نویسن.', inVote]] },
    teams: { t: 'تیم‌کشی', of: ['تیم‌کشی شانسی'], on: true, steps: [[popRow('تیم‌کشی'), 'تیم‌کشی', 'افراد کانال رو شانسی تیم‌بندی می‌کنه و هر تیم رو به کانال خودش می‌بره.', inMore]] },
  },
  'موزیک و ساندبورد': {
    bot: { t: 'بات موزیک', of: ['منوی بات موزیک: پخش، صف و صدا، بدون گزینه‌های بی‌ربط', 'عکس برای بات موزیک', 'بات موزیک صف آهنگ‌ها یادش می‌مونه و از همون‌جا ادامه می‌ده'], on: true, steps: [['#pMusic', 'یه بات برای پخش آهنگ روشن کن', 'بات وارد کانال می‌شه. بعد با «افزودن فایل» آهنگ اضافه کن تا همه با هم گوش بدین.', inPanel('music')]] },
    songs: { t: 'فرمان‌های آهنگ توی چت', of: ['فرمان‌های آهنگ توی چت، مثل ‎!play و ‎!skip'], on: true, steps: [['#pMusic', 'اول بات رو روشن کن', 'بعد، توی بخش «فرمان‌های چت» پوشه‌ی آهنگ‌هات رو انتخاب کن.', inPanel('music')], ['#say', 'توی چت بنویس ‎!play', 'اسم آهنگ رو جلوی فرمان بنویس. ‎!skip می‌ره آهنگ بعدی و ‎!help بقیه‌ی فرمان‌ها رو نشون می‌ده.', inPanel('chat')]] },
    apps: { t: 'پخش صدای یه برنامه', of: ['پخش صدای یه برنامه با بات'], on: true, steps: [[() => rowOf('#pMusic', 'صدای یه برنامه') || $('#pMusic'), 'آهنگ از یه برنامه‌ی دیگه', 'بات رو روشن کن، «صدای یه برنامه» رو بزن و برنامه‌ای رو که آهنگ پخش می‌کنه انتخاب کن.', inPanel('music')]] },
    seek: { t: 'عقب و جلو بردن آهنگ', of: ['بات موزیک: عقب و جلو بردن آهنگ'], on: true, steps: [[() => $('#mbar') || $('#pMusic'), 'آهنگ رو ببر جلو یا عقب', 'خط زیر اسم آهنگ رو بکش. با دکمه‌های کنارش هم می‌تونی ۱۰ ثانیه عقب یا جلو بری.', inPanel('music')]] },
    pads: { t: 'ساندبورد', of: ['ساندبورد: ۳۰ صدا و دسته‌های خودت', 'ساندبورد: صداهای معروف myinstants توی دسته‌ها'], on: true, steps: [['#pads .pad', 'یکی رو انتخاب کن', 'همه‌ی افراد کانال این صدا رو می‌شنون.', () => { panel('fx', true); allPads(); }], ['#pop', 'راست‌کلیک: کلید و دسته', 'برای هر صدا یه کلید بذار، یا دسته‌ی خودت رو بساز.', inPad]] },
    mine: { t: 'صدای خودت توی ساندبورد', on: true, steps: [['#fxAdd', 'صدای خودت رو اضافه کن', 'یه فایل از کامپیوترت انتخاب کن، یا توی وب یه صدا پیدا کن.', inPanel('fx')]] },
    find: { t: 'پیدا کردن صدا از اینترنت', of: ['ظاهر تازه‌ی ساندبورد، با شکل هر صدا و جستجو', 'ساندبورد: پیدا کردن صدا از اینترنت و ۱۲ صدای تازه', 'رفع مشکل پیدا کردن صدا با پروکسی ویندوز', 'ساندبورد: انتخاب دسته برای هر صدا'], on: true, steps: [['#find', 'جستجو بین صداها', 'اول صداهای خودت رو نشون می‌ده. زیرش می‌تونی همون اسم رو توی وب پیدا کنی.', () => { if (kind === FIND) offWeb(); panel('fx', true); }], ['#find', 'صدای تازه پیدا کن', 'اسم صدا رو بنویس، گوش بده، بعد دسته‌ای که می‌خوای رو انتخاب کن.', () => { panel('fx', true); toWeb(); }]] },
  },
  'بازی و پنجره': {
    over: { t: 'نمایش روی بازی', of: ['نمایش روی بازی، با ظاهر دلخواه', 'نمایش روی بازی تا وقتی بازی دیده می‌شه می‌مونه'], steps: [['#cfg .body fieldset', 'روی بازی', 'روشنش کن، بعد جا و پررنگیش رو خودت تنظیم کن.', inCfg('over')]] },
    game: { t: 'اسم بازی و دعوت', steps: [[() => cfgRow('اسم بازیت رو کسایی می‌بینن که Vox I/O دارن.')(), 'چی بازی می‌کنی؟', 'اسم بازیت کنار اسمت نشون داده می‌شه. وقتی یه بازی استیم بازه، روی اسم بقیه راست‌کلیک کن و دعوتشون کن.', inCfg('keys')]] },
    mini: { t: 'پنجره‌ی کوچیک', of: ['پنجره‌ی کوچیکی که روی بقیه‌ی پنجره‌ها می‌مونه'], steps: [['#toMini', 'پنجره‌ی کوچیک', 'برنامه رو کوچیک می‌کنه و روی بقیه‌ی پنجره‌ها نگهش می‌داره.']] },
    tray: { t: 'آیکن کنار ساعت', of: ['آیکن کنار ساعت'], steps: [[cfgRow('دکمه‌ی بستن'), 'پنجره رو ببند، وصل بمون', '«رفتن کنار ساعت» رو انتخاب کن تا با بستن پنجره وصل بمونی.', inCfg('look')]] },
  },
  'سرور و کانال‌ها': {
    rail: { t: 'عوض کردن سرور با یه کلیک', of: ['فهرست سرورها با یه کلیک', 'سرورها سمت چپ یا راست', 'آیکن سرور، که با هر بار وصل شدن به‌روز می‌شه'], steps: [['#rail', 'سرورهات این‌جان', 'روی هر سرور بزنی، واردش می‌شی. برای ویرایش یا پاک کردن، راست‌کلیک کن.'], [cfgRow('جای سرورها'), 'چپ یا راست', 'هر طرف که برات راحت‌تره.', inCfg('look')]] },
    beg: { t: 'اجازه‌ی حرف زدن', of: ['درخواست اجازه‌ی حرف زدن', 'نوشتن دلیل، وقتی اجازه‌ی حرف زدن می‌خوای'], on: true, steps: [['#micText', 'اجازه بخواه', 'توی کانالی که اجازه‌ی حرف زدن نداری، دکمه‌ی درخواست اجازه این‌جا میاد.'], [nameIn, 'اگه مدیری', 'روی اسم کسی که اجازه خواسته راست‌کلیک کن و اجازه‌ی حرف زدن بده.']] },
    boss: { t: 'فرمانده‌ی تیم', of: ['فرمانده‌ی کانال، با ستاره کنار اسم', 'فرمانده برای هر تیم، به انتخاب مدیر: فرمانده‌ها با هم پچ‌پچ می‌کنن'], on: true, steps: [[() => rowOf('#pop', 'فرمانده کردن') || rowOf('#pop', 'گرفتن فرماندهی') || nameIn(), 'فرمانده‌ی هر تیم', 'مدیر روی اسم یه نفر راست‌کلیک می‌کنه و «فرمانده کردن» رو می‌زنه. یه ستاره کنار اسمش میاد و می‌تونه با فرمانده‌های بقیه‌ی کانال‌ها پچ‌پچ کنه.', inPerson]] },
    rooms: { t: 'ساختن کانال و مدیریت سرور', of: ['ساختن و ویرایش کانال، بن‌ها، شکایت‌ها و کلیدها'], on: true, steps: [['#pop', 'راست‌کلیک روی کانال', 'ساختن، ویرایش و حذف کانال این‌جاست.', inRoom], [popRow('مدیریت سرور'), 'مدیریت سرور', 'بن‌ها، شکایت‌ها و کلیدها این‌جان. برای باز کردن این منو، روی جای خالی زیر کانال‌ها راست‌کلیک کن.', () => roomMenu(null, point($('#rooms')))]] },
    hunt: { t: 'جستجوی کانال و افراد', of: ['جستجوی کانال و افراد، بالای لیست کانال‌ها'], on: true, steps: [['#hunt input', 'دنبال کسی یا کانالی هستی؟', 'یه تکه از اسمش رو بنویس، همین. کلید میانبرش Ctrl+F هست.']] },
    fold: { t: 'جمع کردن زیرکانال‌ها', of: ['جمع کردن زیرکانال‌ها و بخش‌ها توی لیست'], on: true, steps: [[() => $('#rooms .tw'), 'لیست شلوغه؟', 'این فلش رو بزن تا زیرکانال‌ها جمع بشن. برنامه یادش می‌مونه کدوم‌ها رو جمع کردی.']] },
    lean: { t: 'پنهان کردن کانال‌های خالی', of: ['پنهان کردن کانال‌های خالی با یه دکمه'], on: true, steps: [['#lean', 'فقط کانال‌هایی که کسی داخلشونه', 'این دکمه کانال‌های خالی رو پنهان می‌کنه. یه بار دیگه بزن تا همه برگردن.']] },
    mark: { t: 'بوکمارک کانال‌ها', of: ['بوکمارک کانال‌ها توی سرورهای بزرگ'], on: true, steps: [[() => rowOf('#pop', 'بوکمارک کردن') || rowOf('#pop', 'برداشتن بوکمارک'), 'کانالی که همیشه می‌ری', 'توی سرورهای بزرگ، روی کانال راست‌کلیک کن و بوکمارکش کن تا همیشه بالای لیست باشه.', inRoom]] },
    order: { t: 'جابه‌جا کردن کانال‌ها', of: ['جابه‌جا کردن کانال‌ها با موس'], on: true, steps: [['#rooms .room', 'کانال رو بکش', 'بین دو تا کانال رهاش کن، یا روی یه کانال تا بره داخل اون. سرور باید این اجازه رو بهت داده باشه.']] },
    may: { t: 'دسترسی‌های کانال', of: ['دسترسی‌های هر کانال با کلیدهای روشن و خاموش، بدون عدد: چه کسایی وارد بشن، چه کسایی حرف بزنن'], on: true, steps: [[popRow('دسترسی‌ها…'), 'هر گروه چه اجازه‌هایی داره؟', 'اگه مدیری، روی کانال راست‌کلیک کن و این گزینه رو بزن. برای هر دسترسی، گروه‌ها رو روشن یا خاموش کن.', inRoom]] },
    ranks: { t: 'گروه‌ها و دسترسی‌ها', of: ['گروه‌ها، نقش‌ها و همه‌ی دسترسی‌ها', 'دسترسی‌های هر گروه، با چند تا گزینه‌ی روشن و خاموش'], on: true, steps: [['#dlg .seg', 'گروه بساز و مدیریتش کن', 'کنار هر گروه «دسترسی‌ها» رو بزن و انتخاب کن اون گروه چه کارهایی می‌تونه بکنه.', inGroups], [popRow('مسئول‌های کانال…'), 'نقش‌های هر کانال جداست', 'روی کانال راست‌کلیک کن و نقش هر نفر رو توی اون کانال انتخاب کن.', inRoom]] },
    watch: { t: 'آدم‌های سرور، گزارش و امنیت', of: ['همه‌ی کسایی که تا حالا اومدن توی سرور', 'گزارش سرور: چه کسی چه کاری کرده', 'رمز موقت برای مهمون', 'امنیت سرور: تازه‌واردها، شکایت‌ها و جلوگیری از اسپم', 'دسترسی‌های هر نفر از کجا میاد', 'امنیت سرور با گزینه‌های ساده به‌جای عدد'], on: true, steps: [['#dlg .seg', 'همه‌ی ابزارهای سرور', 'توی «آدم‌ها» همه‌ی کسایی که تا حالا اومدن رو می‌بینی و توی «گزارش» چیزهایی که سرور ثبت کرده. رمز موقت و امنیت هم همین‌جاست.', inGroups], ['#pop', 'هر دسترسی از کجا اومده؟', 'روی اسمش راست‌کلیک کن، «مدیریت…» و بعد «دسترسی‌های شخصی…» رو بزن. دکمه‌ی بالای صفحه نشون می‌ده هر دسترسی از کجا اومده.', inAdmin]] },
    plans: { t: 'قالب سرور', of: ['قالب سرور: کانال‌ها و گروه‌های آماده با یه کلیک', 'قالب سرورت رو با یه کد به بقیه بده'], on: true, steps: [[popRow('قالب سرور'), 'سرورت رو با یه کلیک آماده کن', 'یه قالب انتخاب کن، کد قالب یکی دیگه رو وارد کن یا از سرور خودت کد بساز. قبل از ساختن می‌بینی چه چیزهایی اضافه می‌شه.', inEmpty]] },
    allow: { t: 'بات موزیک و ساندبورد توی کانال', of: ['اجازه‌ی بات موزیک و ساندبورد توی هر کانال، به انتخاب مدیر'], on: true, steps: [[popRow('موزیک و ساندبورد…'), 'چه کسایی اجازه دارن؟', 'همه، چند گروه یا هیچ‌کس. این محدودیت فقط روی کسایی اثر داره که Vox I/O دارن.', inRoom]] },
    allowOne: { t: 'بات موزیک و ساندبورد هر نفر', of: ['اجازه‌ی بات موزیک و ساندبورد برای هر نفر جدا، به انتخاب مدیر'], on: true, steps: [[popRow('موزیک و ساندبورد…'), 'اجازه‌ی یه نفر رو عوض کن', 'روی اسمش راست‌کلیک کن، «مدیریت…» و بعد «موزیک و ساندبورد…» رو بزن. روی کل سرور اثر داره.', inAdmin]] },
    icon: { t: 'آیکن کانال', of: ['آیکن برای کانال‌ها و گروه‌ها', 'آیکن آماده برای کانال‌ها و گروه‌ها: لوگوی بازی‌ها، نقش‌ها، پرچم‌ها و ایموجی، یک‌رنگ یا رنگی', 'آیکن همه‌ی کانال‌ها با یه کلیک، از روی اسمشون'], on: true, steps: [[popRow('آیکن…'), 'برای کانالت آیکن بذار', 'لوگوی یه بازی، یه نشونه یا عکس خودت. از همون‌جا می‌تونی برای همه‌ی کانال‌ها هم آیکن بذاری.', inRoom]] },
    admin: { t: 'ابزار مدیرها', of: ['ابزار مدیرها'], on: true, steps: [['#pop', 'جابه‌جا کردن، گروه و بن', 'روی اسمش راست‌کلیک کن و «مدیریت…» رو بزن.', inAdmin]] },
    key: { t: 'کلید مدیر', on: true, steps: [[popRow('کلید مدیر دارم'), 'کلید مدیر داری؟', 'روی اسم خودت راست‌کلیک کن و کلید رو این‌جا وارد کن تا مدیر بشی.', inMe]] },
    own: { t: 'ساختن سرور خودت', off: true, steps: [['#ownBtn', 'سرور نداری؟', 'از صفحه‌ی اول یکی بساز. رایگانه و قدم‌به‌قدم راهنماییت می‌کنه.']] },
  },
  'برنامه': {
    themes: { t: 'تم‌ها', of: ['شش تم', 'آرتک، تم پیش‌فرض', 'تم آرتک از نو'], steps: [['#cfg .themes', 'شش تا تم', 'روی هر تم بزنی، همون لحظه عوض می‌شه.', inCfg('look')]] },
    lang: { t: 'زبان', steps: [[cfgRow('زبان'), 'فارسی یا انگلیسی', 'هر وقت خواستی از این‌جا عوضش کن.', inCfg('look')]] },
    notes: { t: 'اعلان‌ها', of: ['اعلان با صدا یا گفتار', 'صداهای تازه برای ورود، خروج و پیام'], steps: [[cfgRow('کدوم اعلان‌ها بیاد؟'), 'کدوم اعلان‌ها بیاد؟', 'هر کدوم رو خواستی روشن یا خاموش کن.', inCfg('notify')], [() => cfgRow('چطور خبر بده؟')(), 'با صدا یا گفتار', 'می‌تونه اسم کسی که اومده رو هم بگه.', inCfg('notify')]] },
    bell: { t: 'پیام‌هایی که ندیدی', of: ['اعلان‌ها کنار تازه‌ها: هیچ پیامی گم نمی‌شه'], steps: [['#bellBtn', 'پیام‌هایی که ندیدی', 'هر پیام، سیخونک و خبر آنلاین شدن دوست‌هات این‌جا می‌مونه. روی هر کدوم بزنی، همون گفت‌وگو باز می‌شه.', () => {}]] },
    back: { t: 'وقتی نبودی', of: ['وقتی نبودی: چه کسایی اومدن، رفتن یا صدات کردن'], steps: [[() => cfgRow('خلاصه‌ی اتفاق‌ها')()?.closest('fieldset'), 'وقتی نبودی', 'وقتی برگردی پشت سیستم، می‌گه چه کسایی اومدن، رفتن یا صدات کردن.', inCfg('notify')]] },
    toast: { t: 'اعلان ویندوز', of: ['اعلان ویندوز'], steps: [[cfgRow('اعلان ویندوز'), 'اعلان ویندوز', 'وقتی توی یه برنامه‌ی دیگه باشی، گوشه‌ی صفحه خبرت می‌کنه.', inCfg('notify')]] },
    ids: { t: 'هویت‌ها', of: ['چند هویت، و وارد کردن هویت از برنامه‌ی رسمی'], steps: [[cfgRow('هویت‌ها'), 'سرورها تو رو با این هویت می‌شناسن', 'هویتت رو از برنامه‌ی رسمی بیار تا دسترسی‌هات حفظ بشه.', inCfg('safe')]] },
    update: { t: 'آپدیت', of: ['چک کردن دستی آپدیت'], steps: [['#cfg .about', 'آپدیت', 'نسخه‌ی تازه که بیاد، برنامه خودش خبر می‌ده. از این‌جا هم می‌تونی چک کنی.', inCfg('sound')]] },
    report: { t: 'گزارش باگ', of: ['اگه مشکلی پیش بیاد، با اجازه‌ی خودت گزارشش برای ما فرستاده می‌شه'], steps: [[() => rowOf('#cfg .phead', 'گزارش باگ'), 'چیزی خراب شد؟', 'از این‌جا گزارش بده. اسم‌ها و آدرس سرور از گزارش پاک می‌شه.', inCfg('sound')], [cfgRow('فرستادن خودکار گزارش مشکل‌ها'), 'یا بذار خودکار گزارش بده', 'روشنش کن تا هر وقت مشکلی پیش اومد، گزارشش خودکار فرستاده بشه.', inCfg('safe')]] },
    fans: { t: 'حامی‌ها', of: ['هدف و حامی‌ها توی صفحه‌ی شروع'], off: true, steps: [['#support', 'هدف و حامی‌ها', 'هر دو توی صفحه‌ی اول هستن. اگه برنامه به دردت خورد، از همون‌جا حمایت کن.']] },
    proxy: { t: 'پراکسی ویندوز', of: ['کلید «استفاده از پراکسی ویندوز» توی تنظیمات'], steps: [[cfgRow('استفاده از پراکسی ویندوز'), 'استفاده از پراکسی ویندوز', 'برنامه برای آپدیت و پیدا کردن صدا از پراکسی ویندوز استفاده می‌کنه. اگه مشکل می‌سازه، از این‌جا خاموشش کن.', inCfg('safe')]] },
    banner: { t: 'بنر سرور', of: ['بنر سرور', 'بنر سرور بالای لیست کانال‌ها، با لینک یا عکسی از کامپیوترت'], steps: [[() => cfgRow('بنر سرور')()?.closest('fieldset') || cfgRow('بنر سرور')(), 'بنر رو نمی‌خوای؟', 'بنر بالای لیست کانال‌ها نشون داده می‌شه. از این‌جا خاموشش کن.', inCfg('look')]] },
    guide: { t: 'راهنمای همه‌ی امکانات', of: ['راهنمای قدم‌به‌قدم برای همه‌ی امکانات', 'فهرست تازه‌ها'], steps: [['#newsBtn', 'همیشه این‌جاست', 'تازه‌ها و همه‌ی امکانات رو با همین دکمه می‌بینی.']] },
  },
};
const GUIDES = Object.assign({}, ...Object.values(SHOW)), IDS = Object.keys(GUIDES);
/** The guide about a line of `news.js`. */
const showOf = line => IDS.find(k => GUIDES[k].of?.includes(line));

/* ---------- the light ---------- */
let walking = null, showNext = null;
/** Ends what is being shown. `done`: the user has seen it or skipped it. */
function endWalk(done) {
  const w = walking; if (!w) return; walking = null; const c = $('#coach'); if (c.matches(':popover-open')) c.hidePopover(); c.hidden = true; body.append(c); $('#pop').popover = 'auto'; if (done) w.done?.();
}
/** The user has seen enough: nothing waits for a server any more. */
function enough() { showNext = null; endWalk(true); }
/** steps as in `SHOW`, the last one of a guide with its name as the fifth, so it counts as seen; of several guides the guides are counted, not the steps. What a step opened stays open for the next one if that is in the same place. */
function walk(steps, done) { endWalk(); walking = { steps, done, i: -1 }; $('#pop').hidePopover?.(); $('#pop').popover = 'manual'; stepOn(1); }
async function stepOn(by) {
  const w = walking; if (!w || w.busy) return; const was = w.steps[w.i]?.[4]; if (was && !prefs.seen.includes(was)) { prefs.seen.push(was); save(); } w.i += by; if (w.i >= w.steps.length) return endWalk(true);
  const c = $('#coach'), [q, t, p, open] = w.steps[w.i], tip = $('#tip'), box = open?.box || ''; w.busy = true;
  if (c.matches(':popover-open')) c.hidePopover(); body.append(c); $('#pop').hidePopover?.(); for (const d of ['#cfg', '#dlg', '#big']) if (d !== box) $(d).close();
  try { await open?.(); } catch { /* the words are still true */ } w.busy = false; if (walking !== w) return;
  const last = w.i === w.steps.length - 1, ends = w.steps.filter(s => s[4]).length, many = w.steps.length > 1, nth = ends > 1 ? [w.steps.slice(0, w.i).filter(s => s[4]).length + 1, ends] : [w.i + 1, w.steps.length];
  w.at = () => typeof q === 'string' ? $(q) : q?.();
  tip.replaceChildren(el('h2', { id: 'tipT' }, tr(t)), el('p', { id: 'tipP' }, tr(p)), el('.acts', {}, el('button.go', { type: 'button', onclick: () => stepOn(1) }, last ? tr('فهمیدم') : tr('بعدی')), many ? el('small', {}, tr('{0} از {1}', fa(nth[0]), fa(nth[1]))) : '', last ? '' : el('button.text', { type: 'button', onclick: enough }, ends > 1 ? tr('توقف') : tr('رد کن'))));
  // Above everything, also above an open dialog, and still to be clicked there.
  (box && $(box).open ? $(box) : body).append(c); c.hidden = false; c.showPopover(); w.at()?.scrollIntoView({ block: 'nearest' }); aim(); tip.querySelector('.go').setAttribute('aria-describedby', 'tipT tipP'); tip.querySelector('.go').focus({ preventScroll: true });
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
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); enough(); }
  if (e.key === 'Tab') { e.preventDefault(); const l = [...$('#tip').querySelectorAll('button')], n = l.length; l[(l.indexOf(document.activeElement) + (e.shiftKey ? n - 1 : 1)) % n]?.focus(); }
}, true);

/* ---------- where to start it ---------- */
/** Shows these guides. What needs a server waits until there is one, after the rest. */
function showMe(ids) {
  huntEnd();   const now = ids.filter(k => state || !GUIDES[k].on), later = ids.filter(k => !now.includes(k)); if (!ids.length) return;
  $('#dlg').close(); showNext = later.length ? later : null; const wait = () => { if (showNext !== later) return; if (state) { for (const d of ['#cfg', '#dlg', '#big']) $(d).close(); return arrived(); } toast(ids.length > later.length ? tr('وقتی وصل شدی، بقیه رو نشونت می‌دم') : tr('به یه سرور وصل شو تا نشونت بدم')); };
  if (now.length) walk(now.flatMap(k => GUIDES[k].steps.map((s, i, l) => [s[0], s[1], s[2], s[3], i === l.length - 1 ? k : ''])), wait); else wait();
}
/** On the server at last: the first tour, or what the user wanted to see. */
function arrived() {
  if (small || !state || walking || document.querySelector('dialog[open]')) return; const l = showNext;
  if (!prefs.toured) return walk(TIPS, () => { prefs.toured = true; save(); if (l) showMe(l); }); if (l) showMe(l);
}
