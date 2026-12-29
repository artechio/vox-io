"""The pictures of the app in the README, from the real interface with made-up people. python3 brand/shots.py (needs Playwright)."""
import asyncio, sys
from pathlib import Path
from playwright.async_api import async_playwright
R = Path(__file__).parent.parent; O = Path(sys.argv[1]) if len(sys.argv) > 1 else R/'brand/readme'
STATE = '''()=>{const c=(id,name,o={})=>({...demoState.channels[0],id,name,topic:'',locked:false,parent:'0',order:id==='1'?'0':String(id-1),kind:'perm',first:id==='1',...o});
 const p=(id,name,channel,o={})=>({id,name,channel,uid:'u'+id,mic:true,ears:true,away:null,rec:false,groups:[],power:0,granted:false,...o});
 demoState.server='Night Shift'; demoState.channels=[c('1','Lobby'),c('2','[cspacer0]Games'),c('3','Counter-Strike',{topic:'Ranked, tonight at 10'}),c('4','Dota 2'),c('5','Minecraft'),c('6','[*spacer1]-'),c('7','Away'),c('8','Admins',{locked:true})];
 demoState.clients=[p(1,'Robin','3',{groups:['Server Admin'],game:'Counter-Strike 2',vox:true}),p(2,'Juno','3',{game:'Counter-Strike 2',vox:true}),p(3,'Milo','3',{mic:false}),p(4,'Vex','3',{game:'Counter-Strike 2',vox:true}),p(5,'Pixel','3',{away:'Dinner'}),p(10,'Otis','1'),p(11,'Kit','4',{game:'Dota 2',vox:true}),p(12,'Noor','4',{game:'Dota 2',vox:true}),p(13,'Sage','5',{game:'Minecraft',vox:true}),p(14,'Fern','7',{away:'Asleep',mic:false,ears:false})]}'''
CHAT = '''()=>{const say=(id,name,text,mine)=>fire('chat',{kind:'channel',from:id,mine:!!mine,name,text}); say(4,'Vex','one more before midnight?'); say(1,'Robin','always',true); say(2,'Juno','picking Mirage, last word'); say(3,'Milo','mic is off, eating'); say(4,'Vex','we noticed'); fire('net',{ping:24,loss:0})}'''
TALK = '''()=>{let n=0;setInterval(()=>{fire('talk',{2:.05+.2*Math.abs(Math.sin(n*.33)*Math.sin(n++*.09+1))});fire('mic',{db:-58,tx:false,inOk:true,outOk:true,who:2})},66)}'''
LOG = '''()=>{const i=__TAURI__.core.invoke,t='2026-12-29T20:14:',l=['02.118Z  WARN voxio: Vox I/O 0.26.0 started','02.391Z  WARN voxio_core::audio: mic: Microphone at 48000 Hz, 2 channels, f32','02.402Z  WARN voxio_core::audio: mic: open','02.418Z  WARN voxio_core::audio: speaker: Headphones at 48000 Hz, 2 channels, f32','02.431Z  WARN voxio_core::audio: speaker: open'];__TAURI__.core.invoke=(c,a)=>c==='read_log'?Promise.resolve(l.map(x=>t+x).join('\\n')):i(c,a)}'''
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); errs = []
        async def app(theme='artech', w=1120, h=720, lang='en'):
            g = await b.new_page(viewport={'width': w, 'height': h}, device_scale_factor=2); g.on('pageerror', lambda e: errs.append(str(e)))
            await g.add_init_script('window.demoPrefs={"guided":true,"toured":true,"led":true,"lang":"%s","theme":"%s","nickname":"Robin","servers":[{"address":"a","nickname":"Robin","title":"Night Shift"},{"address":"b","nickname":"Robin","title":"Old friends"},{"address":"c","nickname":"Robin","title":"LAN"}]}' % (lang, theme))
            await g.add_init_script(path=str(R/'test/mock.js')); await g.goto((R/'ui/index.html').as_uri()); await g.wait_for_timeout(300); await g.evaluate(STATE); return g
        async def call(theme='artech', **k):
            g = await app(theme, **k); await g.click('.srv button >> nth=0'); await g.wait_for_timeout(300); await g.evaluate(CHAT); await g.evaluate(TALK); await g.mouse.move(1, 1); await g.wait_for_timeout(5000); return g
        async def themes():
            """One window, cut into six slanted strips, each in another theme."""
            T = ('artech', 'panel', 'light', 'amber', 'blueprint', 'ink'); f = {n: O/f'.{n}.png' for n in T}
            async def one(n): g = await call(n); await g.screenshot(path=f[n]); await g.close()
            await asyncio.gather(*map(one, T)); w, s = 1120/6, 46; x = lambda k, d: -99 if k == 0 else 1300 if k == 6 else k*w + d
            h = O/'.themes.html'; h.write_text('<style>*{margin:0}body{background:#000}img{position:absolute;inset:0;width:1120px}</style>' + ''.join(f'<img src=".{n}.png" style="clip-path:polygon({x(k, s)}px 0,{x(k + 1, s) - 2}px 0,{x(k + 1, -s) - 2}px 720px,{x(k, -s)}px 720px)">' for k, n in enumerate(T)))
            g = await b.new_page(viewport={'width': 1120, 'height': 720}, device_scale_factor=2); await g.goto(h.as_uri()); await g.wait_for_timeout(400); await g.screenshot(path=O/'themes.png'); h.unlink(); [q.unlink() for q in f.values()]
        PANEL = {'x': 740, 'y': 45, 'width': 316, 'height': 490}
        async def parts():
            g = await call(); await g.screenshot(path=O/'app.png')
            await g.evaluate("()=>{for(const p of prefs.pads)p.kind=LINKS[p.id]||p.kind}"); await g.click('#panels [data-panel=fx]'); await g.locator('#kinds button', has_text='Memes').click(); await g.evaluate("()=>{window.fxOn=['s:vine-boom'];pollFx()}"); await g.wait_for_timeout(700); await g.screenshot(path=O/'soundboard.png', clip=PANEL); await g.evaluate("()=>{window.fxOn=[]}")
            await g.click('#panels [data-panel=music]'); await g.evaluate("()=>fire('music',{state:'on',queue:['Night drive','Rainy arcade','Last train home'],cur:0,playing:true,repeat:false,volume:.5,pos:74,dur:215,channel:'3'})"); await g.wait_for_timeout(700); await g.screenshot(path=O/'music.png', clip=PANEL)
        async def report(lang):
            """The window for reports, which the site explains."""
            g = await app(w=1120, h=900, lang=lang); await g.evaluate(LOG); await g.evaluate("()=>report()"); await g.wait_for_timeout(300); await g.locator('#dlg textarea').first.fill({'en': 'My friends say I sound far away', 'fa': 'بچه‌ها می‌گن صدام از دور میاد'}[lang]); await g.evaluate("()=>document.activeElement.blur()"); await g.wait_for_timeout(300); await g.locator('#dlg').screenshot(path=O/f'.report.{lang}.png'); await g.close()
        await asyncio.gather(themes(), parts(), report('en'), report('fa'))
        if O == R/'brand/readme':  # the site shows the same pictures
            from PIL import Image
            for l, n in (('en', 'report'), ('fa', 'report.fa')): i = Image.open(O/f'.report.{l}.png').convert('RGB'); i.save(R/f'docs/{n}.webp', quality=84, method=6)
            for n in ('app', 'soundboard', 'music', 'themes'): i = Image.open(O/f'{n}.png').convert('RGB'); (i.resize((1920, 1234), Image.LANCZOS) if i.width > 1920 else i).save(R/f'docs/{n}.webp', quality=84, method=6)
        for l in ('en', 'fa'): (O/f'.report.{l}.png').unlink()
        print('errors', errs); await b.close()
asyncio.run(main())
