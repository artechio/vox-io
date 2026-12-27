"""The cover of the project on GitHub: README and social preview. python3 brand/cover.py writes brand/readme/cover.png (needs Playwright).
The logo beside the app itself; run brand/shots.py first when the look of the app changed."""
import asyncio
from pathlib import Path
from playwright.async_api import async_playwright
import logo
HERE = Path(__file__).parent; W, H = 1280, 640
paths = lambda l: ''.join(f'<path d="{p}"/>' for p in l)
page = f'''<!doctype html><meta charset="utf-8"><style>
@font-face{{font-family:D;src:url({(HERE.parent/'ui/display.woff2').as_uri()});font-weight:400 700}}
*{{margin:0}}body{{width:{W}px;height:{H}px;background:#000;overflow:hidden;position:relative;color:#f2f2f2;font-family:D}}
svg{{position:absolute;left:64px;top:64px;width:262px}}
h1{{position:absolute;left:62px;bottom:112px;font-weight:500;font-size:58px;line-height:1.04;letter-spacing:-.045em;word-spacing:.06em}}
p{{position:absolute;left:64px;bottom:62px;font-size:23px;color:#a3aaa7}}
div{{position:absolute;left:560px;top:64px;width:1120px;height:720px;border-radius:18px;overflow:hidden;box-shadow:0 0 0 1px #ffffff38}}img{{width:100%;display:block}}</style>
<svg viewBox="0 -1 {logo.W} 393" fill-rule="evenodd"><g fill="{logo.ARTECH}">{paths(logo.bars())}</g><g fill="#fff">{paths(logo.letters())}</g></svg>
<h1>Hear your team.<br>Not their<br>keyboard.</h1><p>Free and open source, for Windows</p>
<div><img src="app.png"></div>'''
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); g = await b.new_page(viewport={'width': W, 'height': H}, device_scale_factor=2)
        t = HERE/'readme/.cover.html'; t.write_text(page); await g.goto(t.as_uri()); await g.evaluate('document.fonts.ready'); await g.wait_for_timeout(300); await g.screenshot(path=HERE/'readme/cover.png'); t.unlink(); await b.close()
asyncio.run(main())
