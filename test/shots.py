import asyncio, pathlib, sys
from playwright.async_api import async_playwright
R = pathlib.Path(__file__).parent.parent; O = pathlib.Path('/tmp/shots'); O.mkdir(exist_ok=True)
CHAT = '''()=>{fire('mic',{db:-30,tx:false,inOk:true,outOk:true,who:3});fire('net',{ping:42,loss:0});
 fire('chat',{kind:'channel',from:2,name:'Arman_x',text:'کی میاد رنک؟'});fire('chat',{kind:'channel',from:2,name:'Arman_x',text:'map: https://example.com/de_x'});fire('chat',{kind:'channel',from:1,mine:true,name:'سجاد',text:'من هستم، ۵ دقیقه'});fire('people',{what:'moved',id:3,name:'نیلوفر',from:'1',channel:'3'})}'''
async def tour_all(only=None):
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); errs = []
        for theme in ('panel', 'light', 'artech', 'amber', 'blueprint', 'ink'):
            for lang in ('en', 'fa'):
                T = f'{theme}-{lang}-'; pf = '{"guided":true,"toured":true,"lang":"fa","theme":"panel","lang":"%s","theme":"%s","led":true,"servers":[{"address":"ts.x.ir","nickname":"Sajjad","title":"Night LAN"}]}' % (lang, theme)
                g = await b.new_page(viewport={'width': 1120, 'height': 720}); g.on('pageerror', lambda e: errs.append(str(e))); g.on('console', lambda m: errs.append(m.text) if m.type == 'error' else None)
                await g.add_init_script(f'window.demoPrefs={pf}'); await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html'); await g.wait_for_timeout(200)
                await g.evaluate("()=>{let n=0;setInterval(()=>{fire('mic',{db:-56+44*Math.abs(Math.sin(n*.3)*Math.sin(n++*.07+.6)),tx:n%60>25,inOk:true,outOk:true,who:3})},60)}"); await g.wait_for_timeout(4500); await g.screenshot(path=O/(T+'1.png'))
                await g.click('.srv button'); await g.wait_for_timeout(250); await g.evaluate(CHAT); await g.evaluate("()=>{let n=0;setInterval(()=>{const l=.02+.2*Math.abs(Math.sin(n*.33)*Math.sin(n++*.09+1));fire('talk',{2:l})},66)}"); await g.wait_for_timeout(3200); await g.screenshot(path=O/(T+'2.png'))
                await g.click('#panels [data-panel=music]'); await g.evaluate("()=>fire('music',{state:'on',queue:['Lunaticbrain - Dune','Night drive','radio.example.com/live'],cur:1,playing:true,repeat:false,volume:.5,pos:74,dur:215,channel:'3'})"); await g.wait_for_timeout(900); await g.screenshot(path=O/(T+'3.png'))
                await g.click('#cfgBtn'); await g.wait_for_timeout(1500); await g.screenshot(path=O/(T+'4.png')); await g.locator('#cfg .phead .text').first.click(); await g.wait_for_timeout(700); await g.screenshot(path=O/(T+'5.png'))
                await g.click('.lang[lang=%s]' % lang); await g.wait_for_timeout(600)
                for _ in range(2): await g.click('.gnav button:last-child'); await g.wait_for_timeout(500)
                await g.screenshot(path=O/(T+'6.png'))
                if lang == 'en': print(theme, 'persian left:', await g.evaluate("()=>[...document.querySelectorAll('body *')].filter(e=>e.children.length===0&&/[\\u0600-\\u06ff]/.test(e.textContent)&&e.offsetParent&&!e.closest('.tile,.who,.room,.spacer,.msg,.note,#roomTopic,#roomName,#barTitle,.srv')).map(e=>e.textContent)"))
                await g.close()
        print('errors', sorted(set(errs))); await b.close()
if __name__ == '__main__' and len(sys.argv) > 1: asyncio.run(tour_all()); sys.exit()
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); errs = []
        async def page(w=1120, h=720, q='', prefs='{"guided":true,"toured":true,"lang":"fa","theme":"panel","led":true}'):
            g = await b.new_page(viewport={'width': w, 'height': h}); g.on('pageerror', lambda e: errs.append(str(e))); g.on('console', lambda m: errs.append(m.text) if m.type == 'error' else None)
            await g.add_init_script(f'window.demoPrefs={prefs}'); await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html{q}'); await g.wait_for_timeout(200); return g
        async def enter(g, talk="{2:.14,5:.05}"):
            await g.fill('[name=address]', 'ts.x.ir'); await g.fill('[name=nickname]', 'سجاد'); await g.click('#goBtn'); await g.wait_for_timeout(250); await g.evaluate(CHAT); await g.evaluate("()=>{let n=0;const T={2:.14,5:.05};const f=()=>{const v={};for(const k in T)v[k]=T[k]*(.1+Math.abs(Math.sin(n*.33))*Math.abs(Math.sin(n*.09+1))*1.6);fire('talk',v);if(++n<40)setTimeout(f,66)};f()}"); await g.wait_for_timeout(3000)
        g = await page(prefs='{"guided":true,"toured":true,"lang":"fa","theme":"panel","led":true,"servers":[{"address":"ts.x.ir","nickname":"سجاد","title":"گیم‌نت شبانه"}]}'); await g.evaluate("()=>{let n=0;clearInterval(window.mi);window.mi=setInterval(()=>fire('mic',{db:-56+44*Math.abs(Math.sin(n*.3)*Math.sin(n++*.07+.6)),tx:true,inOk:true,outOk:true,who:3}),60)}"); await g.wait_for_timeout(3800); await g.screenshot(path=O/'1hello.png')
        g = await page(); await enter(g); await g.evaluate("()=>{for(const p of [{what:'joined',id:30,name:'رضا',channel:'1'},{what:'moved',id:30,name:'رضا',from:'1',channel:'4'},{what:'left',id:31,name:'Troll',channel:'1',why:'KickServer',by:'سجاد'}])fire('people',p)}"); await g.screenshot(path=O/'2room.png'); await g.click('#chatTabs button:has-text("سرور")'); await g.screenshot(path=O/'2log.png'); await g.click('#chatTabs button:has-text("کانال")')
        print('glide widths:', await g.evaluate("()=>new Promise(r=>{heroAt=-9999;fire('talk',{5:.12});const e=cells.get(5),o=[];const t0=performance.now();const f=()=>{o.push(e.getBoundingClientRect().width|0);performance.now()-t0<800?setTimeout(f,90):r(o)};f()})")); await g.screenshot(path=O/'2b.png'); await g.wait_for_timeout(700); assert await g.evaluate('()=>hero===5'); await g.screenshot(path=O/'2c.png')
        await g.click('#panels [data-panel=chat]'); await g.wait_for_timeout(1100); await g.evaluate("()=>fire('music',{state:'on',queue:['شب‌های تهران'],cur:0,playing:true,repeat:false,volume:.5,pos:74,dur:215,channel:'3'})"); await g.wait_for_timeout(300); await g.screenshot(path=O/'2d.png')
        await g.click('#panels [data-panel=fx]'); await g.evaluate("()=>{window.fxOn=['horn']}"); await g.click('.pad'); await g.wait_for_timeout(300); await g.screenshot(path=O/'3fx.png'); await g.evaluate("()=>{window.fxOn=[]}")
        await g.click('#panels [data-panel=music]'); await g.evaluate("()=>fire('music',{state:'on',queue:['Homayoun - Chera Rafti','شب‌های تهران','radio.example.com/live'],cur:1,playing:true,repeat:false,volume:.5,pos:74,dur:215,channel:'3'})"); await g.evaluate("()=>fire('mic',{db:-18,tx:true,inOk:true,outOk:true,who:3})"); await g.wait_for_timeout(700); await g.screenshot(path=O/'4music.png')
        await g.click('#cfgBtn'); await g.wait_for_timeout(200); await g.screenshot(path=O/'5cfg.png')
        await g.click('#cfg [data-tab=voice] >> nth=0'); await g.locator('.cmd button >> nth=0').click(); await g.evaluate("()=>fire('voice',{what:'take',action:'mute',n:1})"); await g.evaluate("()=>fire('voice',{what:'different',action:'mute'})"); await g.screenshot(path=O/'6diff.png')
        await g.locator('.cmd.live button').nth(0).click(); assert await g.locator('.cmd.live .dots .y').count()==0 and await g.evaluate("()=>calls.filter(c=>c[0]==='voice_job'&&c[1].kind==='record').length")==2
        await g.evaluate("()=>fire('voice',{what:'take',action:'mute',n:2})"); await g.screenshot(path=O/'6cmds.png')
        await g.evaluate("()=>fire('voice',{what:'take',action:'mute',n:3})"); assert await g.evaluate("()=>prefs.audio.commands===true"); await g.click('#cfg .phead .go')
        await g.evaluate("()=>fire('command','mute')"); assert await g.evaluate('()=>muted'); await g.evaluate("()=>fire('command','talk')"); assert await g.evaluate("()=>!muted&&latched&&prefs.audio.mode==='ptt'"); await g.evaluate("()=>fire('command','over')"); assert await g.evaluate("()=>!latched"); await g.evaluate("()=>fire('command','voice')")
        await g.wait_for_timeout(900); await g.click('.tile >> nth=1', button='right'); await g.wait_for_timeout(100); await g.screenshot(path=O/'7pop.png'); await g.keyboard.press('Escape')
        await g.wait_for_timeout(200); await g.click('.room:has-text("اتاق مدیرها")'); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go'); await g.wait_for_timeout(100); print(await g.evaluate("()=>JSON.stringify(calls.filter(c=>c[0]==='net').pop())"))
        await g.evaluate("()=>setMute(true)"); await g.wait_for_timeout(300); await g.screenshot(path=O/'7muted.png')
        g = await page(prefs='{"theme":"panel","led":true}'); await g.evaluate("()=>{let n=0;clearInterval(window.mi);window.mi=setInterval(()=>fire('mic',{db:-56+44*Math.abs(Math.sin(n*.3)*Math.sin(n++*.07+.6)),tx:true,inOk:true,outOk:true,who:3}),60)}"); await g.wait_for_timeout(3800); await g.screenshot(path=O/'8g1.png')
        await g.click('.lang[lang=fa]'); await g.click('.gnav .go'); await g.click('.gnav .go'); await g.wait_for_timeout(700); await g.click('.step .go'); await g.evaluate("()=>fire('voice',{what:'learning',p:.45})"); await g.wait_for_timeout(300); await g.screenshot(path=O/'8g3.png'); await g.evaluate("()=>fire('voice',{what:'learned'})"); assert await g.evaluate('()=>prefs.audio.only_me')
        await g.click('.gnav .go'); await g.wait_for_timeout(700); await g.click('.cmd .key >> nth=0'); await g.evaluate("()=>fire('voice',{what:'take',action:'mute',n:1})"); await g.wait_for_timeout(200); await g.screenshot(path=O/'8g4.png'); await g.click('.gnav button:last-child'); await g.wait_for_timeout(800); await g.screenshot(path=O/'8g5.png'); await g.click('.gnav .go'); await enter(g); await g.wait_for_timeout(400); await g.screenshot(path=O/'9tour.png')
        for _ in range(4): await g.click('#tip .go')
        assert await g.evaluate('()=>prefs.toured')
        g = await page(720, 500, '?n=14'); await enter(g); await g.screenshot(path=O/'10small.png')
        await g.evaluate("()=>{fire('talk',{});fire('mic',{db:-90,tx:false,inOk:true,outOk:true,who:3})}"); await g.wait_for_timeout(16000); assert await g.evaluate("()=>{const a=document.querySelector('#stage').getBoundingClientRect(),b=document.querySelector('#side').getBoundingClientRect(),h=document.querySelector('#roomHead');return a.left>=b.right&&h.scrollWidth<=h.clientWidth}"); print('idle loop stopped:', await g.evaluate('()=>raf===0'))
        print('errors', errs); await b.close()
if __name__ == '__main__': asyncio.run(main())
