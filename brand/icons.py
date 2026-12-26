"""Turns the icon SVGs into src-tauri/icons. Needs Playwright and Pillow; run logo.py first."""
import asyncio, io
from pathlib import Path
from PIL import Image
from playwright.async_api import async_playwright
B = Path(__file__).parent; O = B.parent/'src-tauri/icons'
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(); g = await b.new_page(); pics = []
        for n in (16, 24, 32, 48, 64, 128, 256):
            s = (B/('voxio-icon-small.svg' if n < 48 else 'voxio-icon.svg')).read_text().replace('<svg ', f'<svg style="display:block" width="{n}" height="{n}" ', 1)
            await g.set_viewport_size({'width': n, 'height': n}); await g.set_content(f'<body style="margin:0">{s}'); pics.append(Image.open(io.BytesIO(await g.screenshot(omit_background=True))).convert('RGBA'))
        await b.close()
    pics[-1].save(O/'icon.png'); pics[-1].save(O/'icon.ico', sizes=[i.size for i in pics], append_images=pics[:-1])
asyncio.run(main())
