"""The picture of the project on GitHub: README and social preview. python3 brand/cover.py writes brand/readme/cover.png (needs Playwright).
What the name says: noise comes In on the left, passes the seven bars of the logo, and a voice goes Out on the right."""
import asyncio, random
from math import sin, pi
from pathlib import Path
from playwright.async_api import async_playwright
import logo
HERE = Path(__file__).parent; W, H = 1280, 640; S = .82; MID = 498          # scale of the logo, middle of the row
X0 = W/2 - logo.C*S; Y0 = MID - 142*S; EDGE = logo.bar(3)[0]*S

def reed(x, h, a=7.5):
    """A bar as the app draws a voice: the outline of the logo's, narrower towards the bottom."""
    p = [((1 - abs(s)**logo.Q)**.5*(a - s*a*.16) if abs(s) < 1 else 0, h/2*s) for s in [sin(pi*t/80) for t in range(-40, 41)]]
    return 'M' + 'L'.join(f'{x + u:.1f} {MID + v:.1f}' for u, v in p + [(-u, v) for u, v in reversed(p)]) + 'Z'
def noise():
    r = random.Random(11); x = W/2 - EDGE - 62; out = []
    while x > -10:
        burst = max(0, sin(x*.021 + 1.1))**2*150 + max(0, sin(x*.0571))**6*110; h = 5 + burst*r.uniform(.15, 1) + r.uniform(0, 16)
        out.append(f'<rect x="{x:.1f}" y="{MID - h*r.uniform(.4, .6):.1f}" width="3" height="{h:.1f}"/>'); x -= r.uniform(7, 10.5)
    return ''.join(out)
def voice():
    """Words: each swells and fades, with a short breath between them."""
    out = []; x = W/2 + EDGE + 62; k = 0
    while x < W + 20:
        t = k*pi/7; out.append(f'<path d="{reed(x, 20 + 172*abs(sin(t + .32))**1.3*(.78 + .22*sin(k*2.1)))}"/>'); x += 27; k += 1
    return ''.join(out)
page = f'''<!doctype html><meta charset="utf-8"><style>
@font-face{{font-family:D;src:url({(HERE.parent/'ui/display.woff2').as_uri()});font-weight:400 700}}
*{{margin:0}}body{{width:{W}px;height:{H}px;background:#000;overflow:hidden;position:relative;color:#f2f2f2;font-family:D}}
h1{{position:absolute;left:64px;top:52px;font-weight:500;font-size:92px;line-height:1.02;letter-spacing:-.045em;word-spacing:.06em}}
p{{position:absolute;left:69px;top:264px;font-size:27px;letter-spacing:-.01em;color:#a3aaa7}}svg{{position:absolute;inset:0}}</style>
<h1>Hear your team.<br>Not their keyboard.</h1><p>Vox I/O, a light voice client for TS3 servers. Windows, free, open source.</p>
<svg viewBox="0 0 {W} {H}"><g fill="#59615d">{noise()}</g><g fill="{logo.ARTECH}">{voice()}<g transform="translate({X0:.1f} {Y0:.1f}) scale({S})">{''.join(f'<path d="{p}"/>' for p in logo.bars())}</g></g></svg>'''
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); g = await b.new_page(viewport={'width': W, 'height': H}, device_scale_factor=2)
        t = HERE/'readme/cover.html'; t.write_text(page); await g.goto(t.as_uri()); await g.evaluate('document.fonts.ready'); await g.screenshot(path=HERE/'readme/cover.png'); t.unlink(); await b.close()
asyncio.run(main())
