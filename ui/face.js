'use strict';
/* Pictures of people. The server keeps them (`core/src/face.rs`); here they are made small, once, and shown in place of the letter. */
const FACE = { mine: 256, shown: 208 }; let facing = false;
const faces = new Map(); // uid → { hash, url }
/** The picture of somebody, or nothing. Your own is shown at once, before a server has it. */
const faceOf = c => { if (c.uid && c.uid === mine()?.uid && prefs.face != null) return prefs.face; const f = faces.get(c.uid); return f && (c.face === undefined || c.face === f.hash) ? f.url : ''; };
const faceMark = c => { const f = faceOf(c); return f && f.length + f.slice(-24); };

const load = src => new Promise((ok, no) => { const i = new Image(); i.onload = () => i.width && i.height ? ok(i) : no(); i.onerror = no; i.src = src; });
/** Cut to a square round the middle and drawn at `n` points. */
function square(i, n, back) {
  const c = el('canvas', { width: n, height: n }), x = c.getContext('2d'), s = Math.min(i.width, i.height); if (back) { x.fillStyle = back; x.fillRect(0, 0, n, n); }
  x.imageSmoothingQuality = 'high'; x.drawImage(i, (i.width - s) / 2, (i.height - s) / 2, s, s, 0, 0, n, n); return c;
}
function faceDraw() { if (!state) return; drawRooms(); drawTiles(false); drawn = null; drawChat(); overlay(); drawMini(); }
async function onFace({ uid, hash, data }) {
  const i = await load(data).catch(() => null); if (!i) return;
  const now = [...peers.values()].find(c => c.uid === uid); if (now && now.face !== hash) return; // another one was picked meanwhile
  faces.set(uid, { hash, url: square(i, Math.min(FACE.shown, i.width, i.height)).toDataURL('image/webp', .86) }); faceDraw();
}
/** The answer of the server to our own picture. Without a click before it, only a line in the log. */
function onFaceSent({ ok, code }) {
  const said = facing; facing = false; if (ok) { if (said) toast(prefs.face ? tr('بقیه هم عکست رو می‌بینن') : tr('عکست برداشته شد')); return; }
  const why = code === 'io' || code === 'timeout' ? tr('عکست به سرور نرسید') : tr('این سرور عکست رو قبول نکرد'); said ? toast(why) : note('server', why, 'off');
}
async function setFace(url) {
  try { await call('set_face', { data: url }); } catch { toast(tr('این عکس باز نشد')); return; }
  prefs.face = url; save(); facing = !!state; faceDraw(); faceSync();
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
    const url = prefs.face ?? (mine() ? faceOf(mine()) : ''), me = { name: mine()?.name || prefs.nickname || '', uid: mine()?.uid };
    box.replaceChildren(el('h3', {}, tr('عکست')), el('.facerow', {}, avatar(me, url), el('.acts', {}, btn(url ? tr('عوضش کن') : tr('عکس بذار'), pickFace, '.key'), url ? btn(tr('بردار'), () => setFace('')) : '')), el('p.hint', {}, tr('هر کی توی سرور باشه می‌بیندش، حتی با برنامه‌ی رسمی.')));
  }; faceSync(); return box;
}
