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
const inAdmin = () => { const c = someone(), e = nameIn(); if (e) { e.scrollIntoView({ block: 'nearest' }); moderate(c, e); } }, inPad = () => { if (kind) kind = ''; panel('fx', true); drawPads(); const b = $('#pads .pad'), p = b && prefs.pads.find(p => p.id === b.dataset.id); if (p) padMenu(p, b); };
const cfgRow = t => () => rowOf('#cfg .body', t), popRow = t => () => rowOf('#pop', t);
/** Everything the app can do, by subject. t: name; of: lines of `news.js` about it; on: needs a server; off: stands on the start page; steps: [what to point at, title, words, what to open first].
    The words must also be true where the thing is not on the screen: then they stand alone in the middle. */
const SHOW = {
  'صدای خودت': {
    check: { t: 'تنظیم خودکار صدا', of: ['تنظیم خودکار صدا با یه کلیک', 'چک میکروفون، که مشکلش رو هم درست می‌کنه', 'صدای بلند میکروفون دیگه بریده نمی‌شه'], steps: [['#check', 'بزن، ساکت باش، بعد حرف بزن', 'بهترین تنظیم رو برای صدات پیدا می‌کنه. بدت اومد، برش گردون.', inCfg('sound')]] },
    doctor: { t: 'صدام نمی‌ره', of: ['«صدام نمی‌ره»: می‌گه صدات کجا گیر کرده و درستش می‌کنه'], steps: [[() => [...document.querySelectorAll('#check .acts button')].at(-1), 'کجا گیر کرده؟', 'بزن و پنج ثانیه حرف بزن. می‌گه مشکل از کجاست و با یه دکمه درستش می‌کنه.', inCfg('sound')]] },
    clean: { t: 'حذف نویز و اکو', steps: [[() => cfgRow('یکسان کردن بلندی')()?.closest('fieldset'), 'بدون نویز و اکو', 'صدای کیبورد و فن رد نمی‌شه، صدای بلندگوت هم برنمی‌گرده.', inCfg('sound')]] },
    studio: { t: 'صدای استودیویی', of: ['صدای استودیویی'], steps: [[cfgRow('صدای استودیویی'), 'صدای استودیویی', 'روشنش کن تا بقیه صدات رو شفاف‌تر و یکدست‌تر بشنون.', inCfg('sound')], [cfgRow('صدای خودم رو بشنوم'), 'اول خودت بشنو', 'بزن و حرف بزن تا فرقش رو ببینی.', inCfg('sound')]] },
    mode: { t: 'کی میکروفون باز بشه', steps: [[cfgRow('کی باز بشه'), 'کی باز بشه؟', 'وقتی حرف می‌زنی، وقتی کلید رو نگه داشتی، یا همیشه.', inCfg('sound')]] },
    onlyme: { t: 'فقط صدای خودم', steps: [[cfgRow('فقط صدای خودم'), 'فقط صدای خودت رد شه', 'یه بار ۱۵ ثانیه حرف بزن تا صدات رو یاد بگیره.', inCfg('voice')]] },
    cmds: { t: 'فرمان صوتی', steps: [[() => $('#cmdSw')?.closest('fieldset')?.querySelector('h3'), 'با حرف کنترلش کن', 'کنار هر فرمان ضبط رو بزن و سه بار بگو. از اون به بعد با گفتنش کار می‌کنه.', inCfg('voice')]] },
    morph: { t: 'تغییر صدا', of: ['تغییر صدا: ربات، بی‌سیم، غار، زیر آب، بم و زیر'], steps: [['#cfg .morphs', 'یه صدا انتخاب کن', 'بقیه صدات رو این‌جوری می‌شنون.', inCfg('voice')]] },
    enter: { t: 'صدای ورود', of: ['صدای ورود خودت به کانال'], steps: [[cfgRow('کدوم صدا'), 'با چی وارد شی؟', 'هر بار که می‌ری توی یه کانال، بقیه این رو می‌شنون.', inCfg('voice')]] },
    keys: { t: 'کلیدها', steps: [[cfgRow('کلیدها'), 'همه‌ی کلیدها', 'توی بازی هم کار می‌کنن.', inCfg('keys')]] },
  },
  'صدای بقیه': {
    blame: { t: 'مشکل صدا از کیه؟', of: ['مشکل صدا از کیه: خودش، تو یا سرور'], on: true, steps: [[nameIn, 'کنار اسمش رو ببین', 'صدای یکی که قطع و وصل شه، این‌جا یه علامت میاد.'], ['#pop', 'راست‌کلیک کن', 'بالای این منو می‌گه مشکل از نت اونه، نت تو یا سرور.', inPerson], ['#net', 'نت خودت', 'اگه صدای تو بد به بقیه برسه، این بالا می‌نویسه.']] },
    volume: { t: 'بلندی صدای هر نفر', on: true, steps: [[() => $('#pop input[type=range]')?.closest('.row'), 'یکی بلنده، یکی آروم؟', 'روی اسمش راست‌کلیک کن و بلندیش رو برای خودت عوض کن.', inPerson]] },
    again: { t: 'چی گفت؟', of: ['«چی گفت؟»: ده ثانیه‌ی آخر حرف بقیه، دوباره'], on: true, steps: [[popRow('چی گفت؟'), 'چی گفت؟', 'ده ثانیه‌ی آخر حرف بقیه رو فقط برای خودت پخش می‌کنه.', inMore], [cfgRow('چی گفت؟'), 'با کلید هم می‌شه', 'وسط بازی راحت‌تره.', inCfg('keys')]] },
    bright: { t: 'شفاف کردن صدای بم', of: ['شفاف کردن صدای بم یه نفر'], on: true, steps: [[popRow('شفاف کردن صداش'), 'وقتی صداش بم و گنگه', 'روی اسمش راست‌کلیک کن و این رو روشن کن. فقط برای خودت عوض می‌شه.', inPerson]] },
    undo: { t: 'حذف نویز و اکوی بقیه', of: ['حذف خودکار نویز و اکوی بقیه', 'حذف اکوی یه نفر'], on: true, steps: [[popRow('حذف نویزش'), 'سروصدا داره؟', 'نویزش خودکار حذف می‌شه. اگه نشد، از این‌جا روشنش کن.', inPerson], [popRow('حذف اکوش'), 'صدات ازش برمی‌گرده؟', 'خودکار حذف می‌شه. اگه نشد، از این‌جا روشنش کن.', inPerson]] },
    hear: { t: 'بستن موزیک و ساندبورد بقیه', of: ['بستن موزیک و ساندبورد بقیه برای خودت'], on: true, steps: [[popRow('ساندبورد بقیه'), 'چی بشنوی؟', 'از دکمه‌ی خروجی صدا، موزیک یا ساندبورد رو فقط برای خودت ببند.', inOut]] },
    duck: { t: 'کم شدن موزیک موقع حرف', of: ['کم شدن موزیک بات موقع حرف'], on: true, steps: [[popRow('موزیک موقع حرف کم شه'), 'موزیک خودش کم می‌شه', 'یکی که حرف بزنه، آهنگ بات برات آروم می‌شه.', inOut]] },
    place: { t: 'هرکی از یه طرف', of: ['هر صدا از یه طرف'], steps: [[cfgRow('هرکی از یه طرف'), 'هرکی از یه طرف', 'با هدفون، صدای هر نفر از یه سمت میاد.', inCfg('sound')]] },
    deaf: { t: 'بستن صدای همه', on: true, steps: [['#ears', 'یه لحظه سکوت', 'صدای همه رو قطع می‌کنه و میکروفون خودت رو هم می‌بنده.']] },
    output: { t: 'عوض کردن هدفون یا بلندگو', of: ['هدست که برگرده، صدا هم برمی‌گرده روش'], on: true, steps: [['#outBtn', 'صدا از کجا پخش شه؟', 'این رو بزن و هدفون یا بلندگوت رو انتخاب کن.']] },
  },
  'آدم‌ها': {
    greet: { t: 'پیام خصوصی و منوی آدم‌ها', of: ['منوی آدم‌ها با راست‌کلیک', 'دیدن عکس پروفایل توی اندازه‌ی اصلی'], on: true, steps: [[nameIn, 'روی اسمش بزن', 'چت خصوصیتون باز می‌شه.'], ['#pop', 'بقیه‌ی کارها با راست‌کلیک', 'هر کاری با یه نفر داری، توی این منوئه.', inPerson]] },
    whisper: { t: 'پچ‌پچ', of: ['پچ‌پچ با یکی دو نفر', 'کلید پچ‌پچ، کنار خودش', 'پچ‌پچ با کل یه کانال یا یه گروه'], on: true, steps: [[popRow('پچ‌پچ'), 'انتخابش کن', 'روی اسمش راست‌کلیک کن و پچ‌پچ رو روشن کن. این فقط می‌گه کی بشنوه.', inPerson], [cfgRow('پچ‌پچ'), 'یه کلید بهش بده', 'بدون کلید، پچ‌پچ کار نمی‌کنه.', inCfg('keys')], [popRow('پچ‌پچ با کی؟'), 'با کل یه کانال یا گروه', 'از دکمه‌ی + «پچ‌پچ با کی؟» رو بزن و هر کانال و گروهی خواستی روشن کن.', inMore], ['#mic', 'کلید رو نگه دار و حرف بزن', 'فقط اونایی که انتخاب کردی می‌شنون. ولش کنی، باز همه می‌شنون.']] },
    people: { t: 'مخاطبین', of: ['مخاطبین، با اسمی که خودت می‌ذاری'], on: true, steps: [[() => rowOf('#pop', 'ذخیره توی مخاطبین') || rowOf('#pop', 'تغییر اسمش برای خودم'), 'با راست‌کلیک ذخیره‌ش کن', 'اسمی که می‌ذاری رو فقط خودت می‌بینی.', inPerson], ['#pPeople', 'همه‌شون این‌جان', 'اسم یکی رو بزن تا بهش پیام بدی.', inPanel('people')]] },
    friends: { t: 'دوست‌های آنلاین', of: ['دوست‌های آنلاین، از صفحه‌ی اول هم'], steps: [[() => cfgRow('از صفحه‌ی اول ببین')()?.parentElement, 'کی آنلاینه؟', 'روشن باشه، توی صفحه‌ی اول زیر اسم هر سرور می‌بینی کی توشه.', inCfg('notify')]] },
    face: { t: 'عکس پروفایل', of: ['عکس پروفایل', 'فرستادن عکس پروفایل به سرورهای بیشتر'], steps: [['#cfg .facebox', 'عکست رو بذار', 'توی همه‌ی سرورها همین رو می‌بینن.', inCfg('safe')]] },
    name: { t: 'تغییر اسم', on: true, steps: [[popRow('تغییر اسم'), 'اسمت رو عوض کن', 'روی اسم خودت راست‌کلیک کن و این رو بزن.', inMe]] },
    poke: { t: 'سیخونک', on: true, steps: [[popRow('سیخونک'), 'حواسش نیست؟', 'با سیخونک خبرش کن. یه پیام کوتاه هم می‌تونی باهاش بفرستی.', inPerson]] },
    drag: { t: 'کشیدن آدم‌ها به کانال دیگه', of: ['کشیدن آدم‌ها به کانال دیگه'], on: true, steps: [[nameIn, 'اسمش رو بکش', 'بندازش روی یه کانال دیگه تا بره اون‌جا. سرور باید اجازه‌ش رو بهت داده باشه.']] },
    invite: { t: 'لینک دعوت', of: ['لینک دعوت، که دوستت رو یه‌راست میاره توی کانالت'], on: true, steps: [[() => rowOf('#pPeople', 'لینک دعوت'), 'دوستت رو بیار این‌جا', 'لینک کانالت رو کپی می‌کنه. بفرستش؛ دوستت بزنه، میاد همین‌جا.', inPanel('people')], [popRow('لینک دعوت'), 'یا یه کانال دیگه', 'روی هر کانال راست‌کلیک کن و لینکش رو بگیر.', inRoom]] },
    bring: { t: 'دعوت به Vox I/O', of: ['دعوت بچه‌های تیم‌اسپیک به Vox I/O'], on: true, steps: [['#rooms .ts', 'کی با تیم‌اسپیک اومده؟', 'هرکی با تیم‌اسپیک اومده باشه، کنار اسمش یه TS کوچیک داره.'], [popRow('دعوت به Vox I/O'), 'دعوتش کن', 'روی اسمش راست‌کلیک کن و «دعوت به Vox I/O» رو بزن. لینک همین کانال براش می‌ره.', inForeign]] },
    signs: { t: 'کی میکروفون یا صداش بسته‌ست', of: ['میکروفون و صدای بسته، کنار اسم‌ها'], on: true, steps: [[() => $('#rooms .who:has(.shut svg)') || nameIn(), 'علامت کنار اسم', 'میکروفون یا هدفون خط‌خورده یعنی اون بسته‌ست.']] },
    away: { t: 'نیستم', of: ['متن دلخواه برای «نیستم»'], on: true, steps: [[() => rowOf('#pop', 'نیستم') || rowOf('#pop', 'برگشتم'), 'داری می‌ری؟', 'روی اسم خودت راست‌کلیک کن و این رو بزن. بقیه می‌بینن نیستی.', inMe], [() => rowOf('#pop', 'نیستم، با متن…') || rowOf('#pop', 'عوض کردن متن…'), 'بگو چرا نیستی', 'متنت کنار اسمت میاد. دفعه‌ی بعد هم یادشه.', inMe]] },
    letters: { t: 'پیام آفلاین', of: ['پیام آفلاین برای کسی که نیست'], on: true, steps: [['#mailBtn', 'برای کسی که نیست بنویس', 'از این‌جا پیام بذار. وقتی بیاد، می‌خونه.', inPanel('people')]] },
    stats: { t: 'آمار', of: ['آمار: با کی بودی و چی بازی کردی'], on: true, steps: [[() => rowOf('#pPeople', 'آمار'), 'آمارت این‌جاست', 'فقط روی کامپیوتر خودت می‌مونه.', inPanel('people')]] },
  },
  'چت': {
    kept: { t: 'چت‌های قبلی', of: ['چت‌هات می‌مونن، حتی بعد از بستن برنامه'], on: true, steps: [['#log', 'چت قبلی همین‌جاست', 'دفعه‌ی بعد که بیای توی همین سرور، حرف‌های قبلی هنوز هستن.', inPanel('chat')], [cfgRow('چت‌ها یادش بمونه'), 'نمی‌خوای بمونه؟', 'این‌جا خاموشش کن تا پاک شن.', inCfg('safe')]] },
    shots: { t: 'عکس توی چت', of: ['عکس توی چت کانال، با Ctrl+V'], on: true, steps: [['#say', 'عکس رو این‌جا بچسبون', 'عکسی که کپی کردی رو با Ctrl+V بیار. اول خودت می‌بینیش، با Enter می‌ره.', inPanel('chat')], [popRow('عکس'), 'یا از روی کامپیوتر', 'از دکمه‌ی + یه عکس انتخاب کن.', inMore]] },
    files: { t: 'فایل‌های کانال', of: ['فایل‌های کانال: فرستادن و گرفتن'], on: true, steps: [[popRow('فایل‌ها'), 'هر کانال جای فایل داره', 'روی کانال راست‌کلیک کن. این‌جا فایل بفرست، یا بقیه رو بگیر.', inRoom]] },
    vote: { t: 'رأی‌گیری', of: ['رأی‌گیری توی چت'], on: true, steps: [[popRow('رأی‌گیری'), 'از دکمه‌ی + شروع کن', 'رأی‌گیری توی چت همین کانال باز می‌شه.', inMore], ['#dlg', 'سؤال و گزینه‌ها', 'بقیه یکی رو می‌زنن، یا شماره‌ش رو توی چت می‌نویسن.', inVote]] },
    teams: { t: 'تیم‌کشی', of: ['تیم‌کشی شانسی'], on: true, steps: [[popRow('تیم‌کشی'), 'تیم‌کشی', 'آدم‌های کانال رو شانسی تیم می‌کنه و هر تیم رو می‌بره توی کانال خودش.', inMore]] },
  },
  'موزیک و ساندبورد': {
    bot: { t: 'بات موزیک', of: ['منوی بات موزیک: پخش، صف و صدا، بدون گزینه‌های بی‌ربط', 'عکس برای بات موزیک', 'بات موزیک صفش یادش می‌مونه و از همون‌جا ادامه می‌ده'], on: true, steps: [['#pMusic', 'یه بات بیار که آهنگ بذاره', 'میاد توی کانال. بعد با «افزودن فایل» آهنگ بذار تا همه با هم گوش بدن.', inPanel('music')]] },
    songs: { t: 'فرمان‌های آهنگ توی چت', of: ['فرمان‌های آهنگ توی چت، مثل ‎!play و ‎!skip'], on: true, steps: [['#pMusic', 'اول بات رو بیار', 'بعد از «فرمان‌های چت» پوشه‌ی آهنگ‌هات رو انتخاب کن.', inPanel('music')], ['#say', 'توی چت بنویس ‎!play', 'اسم آهنگ رو جلوش بنویس. ‎!skip می‌ره بعدی، ‎!help بقیه‌ی فرمان‌ها رو می‌گه.', inPanel('chat')]] },
    apps: { t: 'پخش صدای یه برنامه', of: ['صدای یه برنامه از بات'], on: true, steps: [[() => rowOf('#pMusic', 'صدای یه برنامه') || $('#pMusic'), 'آهنگ از یه برنامه‌ی دیگه', 'بات رو بیار، «صدای یه برنامه» رو بزن و برنامه‌ای که آهنگ پخش می‌کنه رو انتخاب کن.', inPanel('music')]] },
    seek: { t: 'عقب و جلو بردن آهنگ', of: ['بات موزیک: عقب و جلو بردن آهنگ'], on: true, steps: [[() => $('#mbar') || $('#pMusic'), 'آهنگ رو ببر جلو یا عقب', 'خط زیر اسم آهنگ رو بکش. دکمه‌های کنارش ۱۰ ثانیه می‌برن عقب و جلو.', inPanel('music')]] },
    pads: { t: 'ساندبورد', of: ['ساندبورد: ۳۰ صدا و گروه‌های خودت', 'ساندبورد: صداهای معروف myinstants توی گروه‌ها'], on: true, steps: [['#pads .pad', 'یکی رو بزن', 'همه‌ی کانال می‌شنونش.', () => { kind = ''; panel('fx', true); drawPads(); }], ['#pop', 'راست‌کلیک: کلید و دسته', 'به هر صدا کلید بده، یا دسته‌ی خودت رو بساز.', inPad]] },
    mine: { t: 'صدای خودت توی ساندبورد', on: true, steps: [['#fxAdd', 'صدای خودت رو بیار', 'یه فایل صدا از کامپیوترت انتخاب کن تا بیاد توی ساندبورد.', inPanel('fx')]] },
    find: { t: 'پیدا کردن صدا از اینترنت', of: ['ساندبورد: پیدا کردن صدا از اینترنت و ۱۲ صدای تازه', 'پیدا کردن صدا با پروکسی ویندوز', 'ساندبورد: خودت می‌گی هر صدا بره توی کدوم دسته'], on: true, steps: [['#kinds .find', 'صدای تازه پیدا کن', 'اسمش رو بنویس، گوش بده، بعد بگو بره توی کدوم دسته.', inPanel('fx')]] },
  },
  'بازی و پنجره': {
    over: { t: 'نمایش روی بازی', of: ['نمایش روی بازی، با ظاهر دلخواه', 'نمایش روی بازی تا بازی جلوی چشمته می‌مونه'], steps: [['#cfg .body fieldset', 'روی بازی', 'روشنش کن، بعد جا و پررنگیش رو خودت تنظیم کن.', inCfg('over')]] },
    game: { t: 'اسم بازی و دعوت', steps: [[() => cfgRow('اسم بازیت رو کسایی می‌بینن که Vox I/O دارن.')(), 'چی بازی می‌کنی؟', 'اسم بازیت کنار اسمت میاد. بازی استیم که باز باشه، با راست‌کلیک روی بقیه دعوتشون کن.', inCfg('keys')]] },
    mini: { t: 'پنجره‌ی کوچیک', of: ['پنجره‌ی کوچیکی که رو می‌مونه'], steps: [['#toMini', 'پنجره‌ی کوچیک', 'برنامه رو کوچیک می‌کنه و روی بقیه‌ی پنجره‌ها نگهش می‌داره.']] },
    tray: { t: 'آیکن کنار ساعت', of: ['آیکن کنار ساعت'], steps: [[cfgRow('دکمه‌ی بستن'), 'بستی، قطع نشه', '«برو کنار ساعت» رو انتخاب کن تا با بستن پنجره وصل بمونی.', inCfg('look')]] },
  },
  'سرور و کانال‌ها': {
    rail: { t: 'عوض کردن سرور با یه کلیک', of: ['فهرست سرورها با یه کلیک', 'سرورها چپ یا راست', 'آیکن سرور، تازه با هر بار وصل شدن'], steps: [['#rail', 'سرورهات این‌جان', 'یکی رو بزن تا بری توش. راست‌کلیک برای ویرایش و پاک کردن.'], [cfgRow('جای سرورها'), 'چپ یا راست', 'هر طرف که راحت‌تری.', inCfg('look')]] },
    beg: { t: 'اجازه‌ی حرف زدن', of: ['درخواست اجازه‌ی حرف زدن', 'دلیل نوشتن وقتی اجازه‌ی حرف زدن می‌خوای'], on: true, steps: [['#micText', 'اجازه بخواه', 'توی کانالی که اجازه‌ی حرف زدن نداری، دکمه‌ش این‌جا میاد.'], [nameIn, 'اگه مدیری', 'روی اسم کسی که اجازه خواسته راست‌کلیک کن و بهش بده.']] },
    boss: { t: 'فرمانده‌ی کانال', of: ['فرمانده‌ی کانال، با ستاره کنار اسم'], on: true, steps: [[() => rowOf('#pop', 'فرمانده‌ی کانال شو') || rowOf('#pop', 'دیگه فرمانده نباشم'), 'یه ستاره کنار اسمت', 'فرمانده‌ی هر کانال که باشی، بقیه‌ی فرمانده‌ها می‌تونن از کانال خودشون باهات پچ‌پچ کنن. سرور باید اجازه‌ش رو بهت داده باشه.', inMe]] },
    rooms: { t: 'ساختن کانال و مدیریت سرور', of: ['ساختن و ویرایش کانال، بن‌ها، شکایت‌ها و کلیدها'], on: true, steps: [['#pop', 'راست‌کلیک روی کانال', 'ساختن، ویرایش و حذفش این‌جاست.', inRoom], [popRow('مدیریت سرور'), 'مدیریت سرور', 'بن‌ها، شکایت‌ها و کلیدها این توئه. روی جای خالی کانال‌ها راست‌کلیک کن تا بیاد.', () => roomMenu(null, point($('#rooms')))]] },
    order: { t: 'جابه‌جا کردن کانال‌ها', of: ['جابه‌جا کردن کانال‌ها با موس'], on: true, steps: [['#rooms .room', 'کانال رو بکش', 'بندازش بین دو تا کانال، یا روی یکی تا بره زیرش. سرور باید اجازه‌ش رو بهت داده باشه.']] },
    may: { t: 'دسترسی‌های کانال', of: ['دسترسی‌های هر کانال با کلید، بدون عدد: کی بیاد تو، کی حرف بزنه'], on: true, steps: [[popRow('دسترسی‌ها…'), 'کی چی کار کنه؟', 'اگه مدیری، روی کانال راست‌کلیک کن و این رو بزن. برای هر کار، گروه‌هاش رو روشن یا خاموش کن.', inRoom]] },
    ranks: { t: 'گروه‌ها و دسترسی‌ها', of: ['گروه‌ها، نقش‌ها و همه‌ی دسترسی‌ها', 'هر گروه چی کار می‌تونه بکنه، با چند تا کلید'], on: true, steps: [['#dlg .seg', 'گروه بساز و مدیریتش کن', 'کنار هر گروه «دسترسی‌ها» رو بزن تا بگی چی کار می‌تونه بکنه.', inGroups], [popRow('مسئول‌های کانال…'), 'نقش هر کانال جداست', 'روی کانال راست‌کلیک کن و بگو هرکی اون‌جا چه نقشی داشته باشه.', inRoom]] },
    watch: { t: 'آدم‌های سرور، گزارش و امنیت', of: ['همه‌ی کسایی که تا حالا اومدن توی سرور', 'گزارش سرور: کی چی کار کرد', 'رمز موقت برای مهمون', 'امنیت سرور: تازه‌واردها، شکایت‌ها و شلوغ‌کاری', 'هر دسترسی یه نفر از کجا میاد', 'امنیت سرور با گزینه‌های ساده به‌جای عدد'], on: true, steps: [['#dlg .seg', 'همه‌ی ابزارهای سرور', 'توی «آدم‌ها» هرکی تا حالا اومده هست، توی «گزارش» چیزهایی که سرور ثبت کرده. رمز موقت و امنیت هم همین‌جاست.', inGroups], ['#pop', 'دسترسی از کجا اومده؟', 'روی اسمش راست‌کلیک کن، «مدیریت…» و بعد «دسترسی‌های خودش…» رو بزن. بالای صفحه می‌گه هر کدوم از کجا میاد.', inAdmin]] },
    plans: { t: 'قالب سرور', of: ['قالب سرور: کانال‌ها و گروه‌های آماده با یه کلیک', 'قالب سرورت رو با یه کد به بقیه بده'], on: true, steps: [[popRow('قالب سرور'), 'سرورت رو با یه کلیک بچین', 'یه قالب انتخاب کن، کد قالب یکی دیگه رو بذار یا از سرور خودت کد بساز. قبلش می‌بینی چی ساخته می‌شه.', inEmpty]] },
    allow: { t: 'بات موزیک و ساندبورد توی کانال', of: ['مدیر می‌گه توی هر کانال کی بات موزیک بیاره یا ساندبورد بزنه'], on: true, steps: [[popRow('موزیک و ساندبورد…'), 'کی اجازه داره؟', 'همه، چند گروه یا هیچ‌کس. فقط جلوی کسایی رو می‌گیره که Vox I/O دارن.', inRoom]] },
    allowOne: { t: 'بات موزیک و ساندبورد هر نفر', of: ['مدیر می‌گه هر کی اجازه‌ی بات موزیک و ساندبورد داره یا نه'], on: true, steps: [[popRow('موزیک و ساندبورد…'), 'برای یه نفر ببند یا باز کن', 'روی اسمش راست‌کلیک کن، «مدیریت…» و بعد «موزیک و ساندبورد…» رو بزن. توی کل سرور کار می‌کنه.', inAdmin]] },
    icon: { t: 'آیکن کانال', of: ['آیکن برای کانال‌ها و گروه‌ها', 'آیکن آماده برای کانال‌ها و گروه‌ها: لوگوی بازی‌ها، نقش‌ها، پرچم‌ها و ایموجی، یک‌رنگ یا رنگی', 'آیکن همه‌ی کانال‌ها با یه کلیک، از روی اسمشون'], on: true, steps: [[popRow('آیکن…'), 'به کانالت آیکن بده', 'لوگوی بازی، یه نشونه یا عکس خودت. از همون‌جا به همه‌ی کانال‌ها هم می‌شه داد.', inRoom]] },
    admin: { t: 'ابزار مدیرها', of: ['ابزار مدیرها'], on: true, steps: [['#pop', 'جابه‌جا کردن، گروه و بن', 'روی اسمش راست‌کلیک کن و «مدیریت…» رو بزن.', inAdmin]] },
    key: { t: 'کلید مدیر', on: true, steps: [[popRow('کلید مدیر دارم'), 'کلید مدیر داری؟', 'روی اسم خودت راست‌کلیک کن و این‌جا واردش کن تا مدیر شی.', inMe]] },
    own: { t: 'ساختن سرور خودت', off: true, steps: [['#ownBtn', 'سرور نداری؟', 'از صفحه‌ی اول یکی بساز. رایگانه و قدم‌به‌قدم می‌گه چی کار کنی.']] },
  },
  'برنامه': {
    themes: { t: 'تم‌ها', of: ['شش تم', 'آرتک، تم پیش‌فرض', 'تم آرتک از نو'], steps: [['#cfg .themes', 'شش تا تم', 'یکی رو بزن تا همون لحظه عوض شه.', inCfg('look')]] },
    lang: { t: 'زبان', steps: [[cfgRow('زبان'), 'فارسی یا انگلیسی', 'هر وقت خواستی از این‌جا عوضش کن.', inCfg('look')]] },
    notes: { t: 'اعلان‌ها', of: ['اعلان با صدا یا گفتار', 'صداهای تازه برای ورود، خروج و پیام'], steps: [[cfgRow('کی خبرت کنه؟'), 'کی خبرت کنه؟', 'هر کدوم رو خواستی روشن یا خاموش کن.', inCfg('notify')], [() => cfgRow('چطوری؟')(), 'با صدا یا حرف', 'می‌تونه اسم کسی که اومده رو هم بگه.', inCfg('notify')]] },
    bell: { t: 'پیام‌هایی که ندیدی', of: ['اعلان‌ها کنار تازه‌ها: هیچ پیامی گم نمی‌شه'], steps: [['#bellBtn', 'پیام‌هایی که ندیدی', 'هر پیام، سیخونک و دوستی که آنلاین شد این‌جا می‌مونه. بزن تا همون گفت‌وگو باز شه.', () => {}]] },
    back: { t: 'وقتی نبودی', of: ['وقتی نبودی: کی اومد، کی رفت و کی صدات کرد'], steps: [[() => cfgRow('برام جمعش کن')()?.closest('fieldset'), 'وقتی نبودی', 'از پشت سیستم که برگردی، می‌گه کی اومد، کی رفت و کی صدات کرد.', inCfg('notify')]] },
    toast: { t: 'اعلان ویندوز', of: ['اعلان ویندوز'], steps: [[cfgRow('اعلان ویندوز'), 'اعلان ویندوز', 'وقتی توی یه برنامه‌ی دیگه‌ای، گوشه‌ی صفحه خبرت می‌کنه.', inCfg('notify')]] },
    ids: { t: 'هویت‌ها', of: ['چند هویت، و آوردنش از برنامه‌ی رسمی'], steps: [[cfgRow('هویت‌ها'), 'سرور تو رو با این می‌شناسه', 'هویتت رو از برنامه‌ی رسمی بیار تا دسترسی‌هات بمونه.', inCfg('safe')]] },
    update: { t: 'آپدیت', of: ['چک کردن دستی آپدیت'], steps: [['#cfg .about', 'آپدیت', 'نسخه‌ی تازه که بیاد خودش می‌گه. از این‌جا هم می‌تونی چک کنی.', inCfg('sound')]] },
    report: { t: 'گزارش باگ', of: ['مشکلی پیش بیاد، اگه اجازه بدی گزارشش برای ما میاد'], steps: [[() => rowOf('#cfg .phead', 'گزارش باگ'), 'چیزی خراب شد؟', 'از این‌جا بگو. اسم‌ها و آدرس سرور ازش پاک می‌شه.', inCfg('sound')], [cfgRow('گزارش مشکل‌ها خودش بره'), 'یا بذار خودش بگه', 'روشنش کن تا هر وقت مشکلی پیش اومد، گزارشش خودش بره.', inCfg('safe')]] },
    fans: { t: 'حامی‌ها', of: ['هدف و حامی‌ها توی صفحه‌ی شروع'], off: true, steps: [['#support', 'هدف و حامی‌ها', 'توی صفحه‌ی اوله. اگه برنامه به دردت خورد، از همون‌جا حمایت کن.']] },
    banner: { t: 'بنر سرور', of: ['بنر سرور', 'بنر سرور بالای لیست کانال‌ها، با لینک یا عکس کامپیوترت'], steps: [[() => cfgRow('بنر سرور')()?.closest('fieldset') || cfgRow('بنر سرور')(), 'بنر رو نمی‌خوای؟', 'بنر بالای لیست کانال‌ها میاد. از این‌جا خاموشش کن.', inCfg('look')]] },
    guide: { t: 'راهنمای همه‌ی امکانات', of: ['راهنمای قدم‌به‌قدم برای همه‌ی امکانات', 'فهرست تازه‌ها'], steps: [['#newsBtn', 'همیشه این‌جاست', 'تازه‌ها و همه‌ی امکانات توی همین دکمه‌ان.']] },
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
  tip.replaceChildren(el('h2', { id: 'tipT' }, tr(t)), el('p', { id: 'tipP' }, tr(p)), el('.acts', {}, el('button.go', { type: 'button', onclick: () => stepOn(1) }, last ? tr('فهمیدم') : tr('بعدی')), many ? el('small', {}, tr('{0} از {1}', fa(nth[0]), fa(nth[1]))) : '', last ? '' : el('button.text', { type: 'button', onclick: enough }, ends > 1 ? tr('بسه') : tr('رد کن'))));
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
  const now = ids.filter(k => state || !GUIDES[k].on), later = ids.filter(k => !now.includes(k)); if (!ids.length) return;
  $('#dlg').close(); showNext = later.length ? later : null; const wait = () => { if (showNext !== later) return; if (state) { for (const d of ['#cfg', '#dlg', '#big']) $(d).close(); return arrived(); } toast(ids.length > later.length ? tr('بقیه‌اش وقتی وصل شدی') : tr('وصل شو تا نشونت بدم')); };
  if (now.length) walk(now.flatMap(k => GUIDES[k].steps.map((s, i, l) => [s[0], s[1], s[2], s[3], i === l.length - 1 ? k : ''])), wait); else wait();
}
/** On the server at last: the first tour, or what the user wanted to see. */
function arrived() {
  if (small || !state || walking || document.querySelector('dialog[open]')) return; const l = showNext;
  if (!prefs.toured) return walk(TIPS, () => { prefs.toured = true; save(); if (l) showMe(l); }); if (l) showMe(l);
}
