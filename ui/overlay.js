'use strict';
/* The page of the overlay. `over.js` in the main window sends who is there and how it should look;
   the voices come straight from the engine, because a covered window is slowed down by Windows. */
const T = window.__TAURI__, body = document.body, LINGER = 1200;
let v = null, talk = {}, mic = {}, timer = 0, sig = ''; const last = new Map();
const make = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...kids.filter(k => k != null && k !== false)); return e; };
const icon = d => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 20 20'); for (const p of [].concat(d)) { const n = document.createElementNS(s.namespaceURI, 'path'); n.setAttribute('d', p); s.append(n); } return s; };
/** 0 is silence. A voice that was reported is never quite 0. */
const level = p => p.demo ?? (p.me ? (mic.tx ? Math.max(.001, 10 ** (mic.db / 20)) : 0) : talk[p.id] || 0);
const letter = n => [...n.replace(/^[^\p{L}\p{N}]+/u, '')][0]?.toUpperCase() || '•';
const auto = e => { e.dir = 'auto'; return e; };

function person(p) {
  const e = make('div', 'p', v.faces && (p.face ? Object.assign(make('img', 'a'), { src: p.face, alt: '' }) : make('span', 'a', letter(p.name))), v.names && auto(make('b', '', p.name)), !p.mic && icon(v.icons.mic), !p.ears && icon(v.icons.ear), make('span', 'v', make('i'), make('i'), make('i')));
  e.dataset.id = p.id; e.style.setProperty('--h', p.hue); return e;
}
/** Chat has the direction of its own words, everything else that of the app, whatever the name in it is written in. */
function said(l) { const e = make('span', '', l.name && make('b', '', l.name + ': '), l.text); e.dir = l.name ? 'auto' : v.lang === 'fa' ? 'rtl' : 'ltr'; return e; }
function draw() {
  clearTimeout(timer); if (!v) return; const now = Date.now(); let next = Infinity;
  for (const p of v.people) if (level(p) > 0) last.set(p.id, now);
  const fresh = p => now - (last.get(p.id) ?? -LINGER) < LINGER;
  let ppl = v.people.filter(p => v.who === 'all' || fresh(p)), extra = Math.max(0, ppl.length - v.max);
  // Too many for the space: whoever talks stays, and nobody changes places.
  if (extra) { const keep = new Set([...ppl].sort((a, b) => fresh(b) - fresh(a)).slice(0, v.max)); ppl = ppl.filter(p => keep.has(p)); }
  const lines = v.lines.filter(l => l.until > now); if (v.lost) lines.unshift(v.lost); // stays as long as it is true
  const s = JSON.stringify([ppl, extra, lines, v.names, v.faces, v.more]);
  if (s !== sig) {
    sig = s; document.getElementById('who').replaceChildren(...ppl.map(person), ...(extra ? [make('div', 'p more', v.more.replace('{0}', extra.toLocaleString(v.lang)))] : []));
    document.getElementById('said').replaceChildren(...lines.map(l => make('div', 'l', l.icon && icon(l.icon), said(l))));
  }
  for (const e of document.querySelectorAll('#who [data-id]')) { const p = ppl.find(p => String(p.id) === e.dataset.id), l = level(p); e.classList.toggle('on', l > 0); e.style.setProperty('--l', l > 0 ? Math.min(1, .25 + Math.sqrt(l) * 1.7).toFixed(2) : 0); if (v.who !== 'all' && !(l > 0)) next = Math.min(next, last.get(p.id) + LINGER - now); }
  for (const l of lines) if (l.until) next = Math.min(next, l.until - now);
  if (next < Infinity) timer = setTimeout(draw, Math.max(20, next + 10));
}
function set(n) {
  if (!n?.people) return; v = n; if (n.lost) talk = {}; document.documentElement.lang = n.lang; document.documentElement.style.zoom = n.size;
  for (const [k, x] of [['--alpha', n.alpha], ['--back', n.back], ['--hot', n.hot], ['--ink', n.ink]]) body.style.setProperty(k, x);
  body.className = [n.x > .6 ? 'right' : n.x > .4 && 'center', n.y > .66 ? 'bottom' : n.y > .33 && 'mid', n.preview && 'edit'].filter(Boolean).join(' ');
  const ids = new Set(n.people.map(p => p.id)); for (const id of last.keys()) if (!ids.has(id)) last.delete(id); draw();
}
(async () => {
  await T.event.listen('overlay', e => set(e.payload)); await T.event.listen('talk', e => { talk = e.payload; draw(); });
  await T.event.listen('mic', e => { const was = mic.tx; mic = e.payload; if (was || mic.tx) draw(); });
  set(await T.core.invoke('overlay_view'));
})();
