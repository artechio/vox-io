'use strict';
/* Finding a channel or a person in the list of a big server: what does not fit is left out, the way down to what fits stays. Only while something is written. */
const huntBox = document.getElementById('hunt'), huntIn = huntBox.querySelector('input'), huntSaid = huntBox.querySelector('p');
let huntFor = [], huntTop = 0, huntGo = null; const flats = new Map();
/** A name without spaces, signs and accents, with both kinds of digits and letters alike, and where each letter of it stands in the name. */
function flat(t) {
  let f = flats.get(t); if (f) return f; f = { s: '', at: [] }; let i = 0;
  for (const c of t) { const x = bare(c.normalize('NFKD').replace(/[\p{M}ـ]/gu, '').replace(/ى/g, 'ی').replace(/[٠-٩]/g, d => d.charCodeAt(0) - 0x660)).replace(/ /g, ''); for (const k of x) for (let n = 0; n < k.length; n++) f.at.push([i, i + c.length]); f.s += x; i += c.length; }
  flats.set(t, f); return f;
}
const hunting = () => huntFor.length > 0;
/** Every word has to be in the name. A word of signs alone is looked for as it is. */
const fitsHunt = t => !!t && huntFor.every(w => w.s ? flat(t).s.includes(w.s) : t.includes(w.raw));
/** The name, with what was looked for marked. */
function huntMark(t) {
  if (!hunting() || !fitsHunt(t)) return [t];
  const on = new Uint8Array(t.length), f = flat(t); for (const w of huntFor) { if (!w.s) { const i = t.indexOf(w.raw); on.fill(1, i, i + w.raw.length); continue; } const i = f.s.indexOf(w.s); on.fill(1, f.at[i][0], f.at[i + w.s.length - 1][1]); }
  const out = []; for (let i = 0, j; i < t.length; i = j) { j = i; while (j < t.length && on[j] === on[i]) j++; const x = t.slice(i, j); out.push(on[i] ? el('mark', {}, x) : x); } return out;
}
/** What is shown: channel → its people. In a channel that fits everybody stays, in another only who fits. Nothing while nobody searches. */
function huntShow(by) {
  if (!hunting()) return null; const show = new Map(), up = new Map(state.channels.map(c => [c.id, c.parent])); let rooms = 0, folk = 0;
  for (const c of state.channels) {
    const l = by[c.id] || [], sp = c.depth === 0 && spacer(c.name), hit = fitsHunt(sp ? sp[2].trim() : c.name), who = l.filter(p => fitsHunt(p.name) || fitsHunt(p.real)); if (!hit && !who.length) continue;
    rooms += hit; folk += who.length; show.set(c.id, hit ? l : who); for (let p = up.get(c.id), n = 0; p && p !== '0' && n < 99; p = up.get(p), n++) if (!show.has(p)) show.set(p, []);
  }
  const t = rooms || folk ? tr('افراد: {0}، کانال‌ها: {1}', fa(folk), fa(rooms)) : [tr('چیزی پیدا نشد.'), state.channels.some(c => c.dark) ? tr('افراد بعضی کانال‌ها رو این سرور بهت نشون نمی‌ده.') : ''].filter(Boolean).join(' ');
  if (huntSaid.textContent !== t) huntSaid.textContent = t; return show;
}
function huntSet(q) {
  const was = hunting(); huntFor = q.trim().split(/\s+/).filter(Boolean).map(raw => ({ raw, s: flat(raw).s })); if (!was && hunting()) huntTop = $('#rooms').scrollTop;
  huntSaid.hidden = !hunting(); if (!hunting()) { huntSaid.textContent = ''; flats.clear(); } if (!was && !hunting() || !state) return;
  drawRooms(); $('#rooms').scrollTop = hunting() ? 0 : huntTop;
}
/** The whole list again; `to`: what should be seen in it then. */
function huntEnd(to) { huntGo = null; if (!huntIn.value && !hunting()) return; huntIn.value = ''; huntSet(''); if (to) $(to)?.scrollIntoView({ block: 'center' }); }
/** Who went into a channel they had searched for sees the whole list again, and themselves in it. */
function huntDone(here) { if (huntGo == null || huntGo !== here) return; huntGo = null; setTimeout(() => huntEnd('#rooms .room.here')); }
huntIn.oninput = () => huntSet(huntIn.value);
huntBox.oncontextmenu = e => e.stopPropagation();
const huntRows = () => [...$('#rooms').querySelectorAll(':scope > button')], huntFirst = () => huntRows().find(b => b.querySelector('mark') || b.dataset.id && fitsHunt(state.clients.find(c => c.id === Number(b.dataset.id))?.real));
document.getElementById('rooms').addEventListener('keydown', e => {
  if (!hunting() || e.isComposing) { if (e.target === huntIn && e.key === 'Escape') huntIn.blur(); return; }
  if (e.key === 'Escape' && $('#pop').matches(':popover-open')) return; // the menu goes first
  const on = e.target.closest('#rooms > button'), l = huntRows(), i = l.indexOf(on);
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); if (on) unfold(on.dataset.room || state.clients.find(c => c.id === Number(on.dataset.id))?.channel); huntEnd(on && (on.dataset.id ? `#rooms .who[data-id="${on.dataset.id}"]` : `#rooms .room[data-room="${on.dataset.room}"]`)); if (!on || !document.activeElement.closest('#rooms')) huntIn.focus({ preventScroll: true }); }
  else if (e.target === huntIn && ['Enter', 'ArrowDown'].includes(e.key)) { e.preventDefault(); huntFirst()?.focus(); }
  else if (on && ['ArrowDown', 'ArrowUp'].includes(e.key)) { e.preventDefault(); (l[i + (e.key === 'ArrowDown' ? 1 : -1)] || (i ? on : huntIn)).focus(); }
});
addEventListener('keydown', e => {
  if (!e.ctrlKey || e.altKey || e.shiftKey || e.code !== 'KeyF' || !state || small || walking || body.dataset.view !== 'app' || document.querySelector('dialog[open]')) return;
  e.preventDefault(); $('#pop').hidePopover?.(); huntIn.focus({ preventScroll: true }); huntIn.select();
});
