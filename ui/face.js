'use strict';
/* Pictures of people. The server keeps them (`core/src/face.rs`); here they are made small, once, and shown in place of the letter. */
const FACE = { mine: 256, shown: 208 }; let facing = false;
const faces = new Map(); // uid → { hash, url, full }: small for the cards, and as the server has it
/** The picture of somebody, or nothing. Your own is shown at once, before a server has it. */
const faceOf = c => { if (c.uid && c.uid === mine()?.uid && (prefs.face || faceGone(c.face))) return prefs.face; const f = faces.get(c.uid); return f && (c.face === undefined || c.face === f.hash) ? f.url : c.bot || state && isBot(c) ? 'bot.svg' : ''; };
/** The button that opens a picture in its real size. The drawing of the bot has none. */
function seeFace(c, close) {
  const url = faceOf(c); if (!url || url === 'bot.svg') return '';
  return el('button.text', { ic: 'eye', onclick: () => { const f = faces.get(c.uid); close(); bigShot(f?.url === url && f.full || url, c.name); } }, tr('دیدن عکس'));
}
/** Taken away here; the server may need a moment, or was not visited since. */
const faceGone = sum => !!sum && prefs.faceGone.includes(sum);
const faceMark = c => { const f = faceOf(c); return f && f.length + f.slice(-24); };

const load = src => new Promise((ok, no) => { const i = new Image(); i.onload = () => i.width && i.height ? ok(i) : no(); i.onerror = no; i.src = src; });
/** Cut to a square round the middle and drawn at `n` points. */
function square(i, n, back) {
  const c = el('canvas', { width: n, height: n }), x = c.getContext('2d'), s = Math.min(i.width, i.height); if (back) { x.fillStyle = back; x.fillRect(0, 0, n, n); }
  x.imageSmoothingQuality = 'high'; x.drawImage(i, (i.width - s) / 2, (i.height - s) / 2, s, s, 0, 0, n, n); return c;
}
function faceDraw() { if (!state) return; drawRooms(); drawTiles(false); faceChat(); drawPeople(); overlay(); drawMini(); }
/** Only the pictures in the chat: the rest of it, the place and what is selected stay. */
function faceChat() { for (const e of $('#log').querySelectorAll('.msg')) { const a = e.querySelector(':scope>.av'), who = { name: e.m.name, uid: e.m.uid, bot: e.m.bot }; if (a && (a.querySelector('img')?.getAttribute('src') || '') !== faceOf(who)) a.replaceWith(av(who)); }
  for (const a of $('#log').querySelectorAll('.evp>.av')) if (a.who && (a.querySelector('img')?.getAttribute('src') || '') !== faceOf(a.who)) a.replaceWith(evFace(a.who)); }
async function onFace({ uid, hash, data }) {
  const i = await load(data).catch(() => null); if (!i) return;
  const now = [...peers.values()].find(c => c.uid === uid); if (now && now.face !== hash && faces.get(uid)?.hash === now.face) return; // late; one that is early waits for the state that names it
  faces.set(uid, { hash, full: data, url: square(i, Math.min(FACE.shown, i.width, i.height)).toDataURL('image/webp', .86) }); faceDraw();
}
/** The answer of the server to our own picture. Without a click before it, only a line in the log. */
function onFaceSent({ ok, code }) {
  const said = facing; facing = false; if (ok) { if (said) toast(prefs.face ? tr('حالا بقیه هم عکست رو می‌بینن') : tr('عکست برداشته شد')); return; }
  const why = code === 'port' ? tr('پورت فایل سرور جواب نمی‌ده. مدیر سرور باید بازش کنه (معمولاً {0})', fa(30033)) : code === 'io' || code === 'timeout' ? tr('عکست به سرور نرسید') : tr('این سرور عکست رو قبول نکرد'); said ? toast(why) : note('server', why, 'off');
}
async function setFace(url) {
  // Every server that still has one of the old pictures loses it on the next visit, but not one set with another client.
  const gone = [...new Set([...prefs.faceGone, prefs.faceSum, !url && mine()?.face])].filter(Boolean).slice(-30); let sum;
  try { sum = await call('set_face', { data: url, gone }); } catch { toast(tr('این عکس باز نشد')); return; }
  prefs.face = url; prefs.faceSum = sum || ''; prefs.faceGone = gone.filter(s => s !== sum); save(); facing = !!state; faceDraw(); faceSync();
}
function pickFace() {
  const f = el('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp,image/gif,image/bmp' });
  f.onchange = async () => {
    const file = f.files[0]; if (!file) return; const r = new FileReader();
    const i = await new Promise((ok, no) => { r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(file); }).then(load).catch(() => null); if (!i) return toast(tr('این عکس باز نشد'));
    const c = square(i, FACE.mine, '#14181a'); let q = .88, u = c.toDataURL('image/jpeg', q); while (u.length > 80000 && q > .4) u = c.toDataURL('image/jpeg', q -= .12);
    setFace(u);
  };
  f.click();
}
let faceSync = () => {};
function faceGroup(btn) {
  const box = el('fieldset.facebox'); faceSync = () => {
    const url = prefs.face || (mine() ? faceOf(mine()) : ''), me = { name: mine()?.name || prefs.nickname || '', uid: mine()?.uid };
    box.replaceChildren(el('h3', {}, tr('عکس پروفایلت')), el('.facerow', {}, avatar(me, url), el('.acts', {}, btn(url ? tr('عوضش کن') : tr('عکس بذار'), pickFace, '.key'), url ? btn(tr('بردار'), () => setFace('')) : '')), el('p.hint', {}, tr('همه‌ی افراد سرور عکست رو می‌بینن، حتی با برنامه‌ی رسمی.')));
  }; faceSync(); return box;
}
