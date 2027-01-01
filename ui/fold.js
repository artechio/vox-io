'use strict';
/* A long list of channels made short: what is folded, only channels with somebody in them, and bookmarks. Each server keeps its own: `folds`, `lean` and `marks` beside its address. */
const marksBox = document.getElementById('marks'), leanBtn = document.getElementById('lean');
/** A heading among the channels, and a mere line, typed out or not. */
const headOf = c => { const t = c.depth === 0 && spacer(c.name); return t ? t[2].trim() : ''; };
const isLine = c => { const t = c.depth === 0 && spacer(c.name); return !!t && (!t[2].trim() || /^[^\p{L}\p{N}\p{Emoji_Presentation}]+$/u.test(t[2].trim())); };
/** Under what each channel stands: its parent, or the heading above it, up to the next one. A line right before a heading belongs to that. */
function owners() {
  const own = new Map(); let head = null, lines = [];
  for (const c of state.channels) {
    if (c.depth > 0) { own.set(c.id, c.parent); if (lines.length) lines = []; continue; }
    if (isLine(c)) { if (head) { own.set(c.id, head); lines.push(c.id); } continue; }
    if (headOf(c)) { for (const l of lines) own.delete(l); lines = []; head = c.id; continue; }
    lines = []; if (head) own.set(c.id, head);
  }
  return own;
}
/** What can be folded: whatever has a channel under it. */
const foldable = (own = owners()) => { const line = new Set(state.channels.filter(isLine).map(c => c.id)); return new Set([...own].filter(([id]) => !line.has(id)).map(([, up]) => up)); };
/** What is left out, and how many people are behind everything folded. The way to your own channel always stays. */
function foldPlan(by, here) {
  const own = owners(), can = foldable(own); if (seek && performance.now() < seek.till) unfold(seek.id, own); const shut = new Set((current?.folds || []).filter(id => can.has(id))), lean = !!current?.lean, off = new Set(), behind = new Map(); let empty = 0;
  const up = id => { const l = []; for (let o = own.get(id); o && o !== '0' && l.length < 99; o = own.get(o)) l.push(o); return l; }, way = new Set(here ? [here, ...up(here)] : []), keep = new Set(way);
  if (lean) for (const c of state.channels) if (by[c.id] || c.dark) { keep.add(c.id); for (const o of up(c.id)) keep.add(o); }
  for (const c of state.channels) {
    if (lean && !keep.has(c.id)) { off.add(c.id); if (!(c.depth === 0 && spacer(c.name))) empty++; continue; }
    if (way.has(c.id)) continue; const l = up(c.id).filter(o => shut.has(o)); if (!l.length) continue;
    off.add(c.id); for (const o of l) behind.set(o, (behind.get(o) || 0) + (by[c.id]?.length || 0));
  }
  return { can, shut, off, behind, empty };
}
let seek = null; // a channel that was just put somewhere: it is not to vanish in something folded
/** Opens whatever hides this channel. */
function unfold(id, own = owners()) { if (!current?.folds?.length) return; const up = []; for (let o = own.get(id); o && o !== '0' && up.length < 99; o = own.get(o)) up.push(o); const l = current.folds.filter(x => !up.includes(x)); if (l.length !== current.folds.length) { current.folds = l; save(); } }
function foldSeek(id) { seek = { id, till: performance.now() + 3000 }; if (state) drawRooms(); }
function fold(id, on = !current?.folds?.includes(id)) { if (!current) return; const l = (current.folds || []).filter(x => x !== id); current.folds = on ? [...l, id] : l; seek = null; save(); drawRooms(); }
function foldAll(on) { if (!current) return; current.folds = on ? [...foldable()] : []; seek = null; save(); drawRooms(); }
/** The small arrow; it stands in the margin, so no name has to move. The row itself says whether it is open. */
const foldArrow = (c, P) => el('span.tw', { title: P.shut.has(c.id) ? tr('باز کردن زیرکانال‌ها') : tr('جمع کردن زیرکانال‌ها'), ariaHidden: 'true', onclick: e => { e.stopPropagation(); fold(c.id); } }, svg(I.down));
const foldCount = (c, P) => { const n = P.shut.has(c.id) && P.behind.get(c.id); return n ? el('em.in', { title: tr('{0} نفر توی زیرکانال‌ها', fa(n)) }, `\u2066+${fa(n)}\u2069`) : ''; };
document.getElementById('rooms').addEventListener('keydown', e => {
  const c = ['ArrowLeft', 'ArrowRight'].includes(e.key) && !hunting() && e.target.closest('#rooms > [aria-expanded]'); if (!c) return;
  const open = e.key === (root.dir === 'rtl' ? 'ArrowLeft' : 'ArrowRight'); e.preventDefault(); if (open === (c.ariaExpanded === 'false')) fold(c.dataset.room, !open);
});
leanBtn.onclick = () => { if (!current || !state) return; current.lean = !current.lean; save(); drawRooms(); };
function drawLean() { const on = !!current?.lean; leanBtn.ariaPressed = on; if (!leanBtn.firstChild) leanBtn.append(svg(I.lean)); }
/** Under the list, so that nobody misses a channel without knowing why. */
const leanRest = n => el('button.rest', { onclick: () => leanBtn.click() }, tr('کانال‌های خالیِ پنهان: {0}', fa(n)));

/* ---------- bookmarks ---------- */
/** Only on a big server (the owner's wish): a short list is its own bookmark. So many channels no longer fit the window. */
const BIG_LIST = 20, bigList = () => state.channels.filter(c => !(c.depth === 0 && spacer(c.name))).length >= BIG_LIST;
const marked = id => !!current?.marks?.includes(id);
function bookmark(c) { if (!current) return; const on = !marked(c.id), l = (current.marks || []).filter(id => id !== c.id); current.marks = on ? [...l, c.id] : l; save(); drawRooms(); toast(on ? tr('«{0}» بوکمارک شد', roomTitle(c)) : tr('بوکمارک «{0}» برداشته شد', roomTitle(c))); }
/** Above the list; the channel itself stays where it is. */
function drawMarks(by, here) {
  const l = hunting() || !bigList() ? [] : (current?.marks || []).map(id => state.channels.find(c => c.id === id)).filter(Boolean), at = document.activeElement?.dataset?.pin; marksBox.hidden = !l.length;
  marksBox.replaceChildren(...l.length ? [el('h3', {}, svg(I.mark), tr('بوکمارک‌ها'))] : [], ...l.map(c => {
    const ppl = by[c.id] || [], names = ppl.slice(0, 12).map(p => p.name).join(tr('، ')) + (ppl.length > 12 ? '…' : '');
    const b = el('button.room.pin' + (c.id === here ? '.now' : ppl.length ? '.full' : ''), { onclick: () => c.id === here ? $('#rooms > .room.here')?.scrollIntoView({ block: 'center' }) : enter(c), oncontextmenu: e => roomMenu(c, e), title: names || c.topic || '' }, ico(c.icon), el('span', { dir: 'auto' }, roomTitle(c)), c.locked && svg(I.lock), ppl.length > 0 && el('i.faces', { ariaHidden: 'true' }, ppl.slice(0, 3).map(p => av(p))), ppl.length > 0 && el('em', {}, fa(ppl.length)));
    b.dataset.pin = c.id; if (c.id === here) b.ariaCurrent = 'true'; dropOn(b, c); return b;
  })); if (at) [...marksBox.children].find(b => b.dataset.pin === at)?.focus({ preventScroll: true });
}
/** What the menu of a channel, or of the free space, has of all this. */
const foldRows = (c, b) => c ? [bigList() && !headOf(c) && !isLine(c) && b('mark', marked(c.id) ? tr('برداشتن بوکمارک') : tr('بوکمارک کردن'), () => bookmark(c)), foldable().has(c.id) && b('fold', current?.folds?.includes(c.id) ? tr('باز کردن زیرکانال‌ها') : tr('جمع کردن زیرکانال‌ها'), () => fold(c.id))]
  : foldable().size ? [b('fold', tr('جمع کردن همه‌ی زیرکانال‌ها'), () => foldAll(true)), current?.folds?.length > 0 && b('open', tr('باز کردن همه‌ی زیرکانال‌ها'), () => foldAll(false)), el('hr')] : [];
