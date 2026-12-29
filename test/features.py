"""Checks of single features against the stand-in backend. python3 test/features.py [names]"""
import asyncio, pathlib, sys
from playwright.async_api import async_playwright
R = pathlib.Path(__file__).parent.parent
PM = "(from,name,text)=>fire('chat',{kind:'private',from,peer:from,name,text})"
async def page(b, lang='en', theme='panel', servers='[{"address":"a","nickname":"S","title":"Night LAN"},{"address":"b","nickname":"S"}]', **kw):
    c = await b.new_context(viewport={'width': 1120, 'height': 720}, permissions=['clipboard-read', 'clipboard-write']); g = await c.new_page(); g.errs = []; g.set_default_timeout(5000)
    g.on('pageerror', lambda e: g.errs.append(str(e))); g.on('console', lambda m: g.errs.append(m.text) if m.type == 'error' else None)
    await g.add_init_script('window.demoPrefs={"guided":true,"toured":true,"led":true,"lang":"%s","theme":"%s","servers":%s}' % (lang, theme, servers))
    await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html'); await g.wait_for_timeout(200); return g
async def join(g): await g.click('.srv button >> nth=0'); await g.wait_for_timeout(250); await g.evaluate("()=>{window.last=n=>calls.filter(c=>c[0]===n).pop()?.[1];window.net_=()=>last('net').cmd}")
async def ctx(g, sel): await g.locator(sel).click(button='right')

async def chat(b):
    g = await page(b); await join(g); pm = lambda *a: g.evaluate(f"([a,b,c])=>({PM})(a,b,c)", list(a))
    await pm(2, 'Arman_x', 'hello'); await pm(5, 'KianBoy', 'hi'); assert await g.locator('.ct').count() == 2
    await g.click('.ct .x >> nth=0'); assert await g.locator('.ct').count() == 1
    await pm(2, 'Arman_x', 'again'); await g.click('.ct >> nth=0', button='middle'); assert await g.locator('.ct').count() == 1
    await pm(5, 'KianBoy', 'one'); await g.click('#chatTabs .all'); assert await g.locator('.ct').count() == 0 and await g.evaluate("()=>tab==='channel'")
    # somebody who comes back keeps the conversation
    await pm(5, 'KianBoy', 'before'); await g.click('.ct button >> nth=0')
    await g.evaluate("()=>{const s=structuredClone(demoState);s.clients=s.clients.filter(c=>c.id!==5);fire('state',s);const t=structuredClone(demoState);t.clients.find(c=>c.id===5).id=77;fire('state',t)}")
    assert await g.evaluate("()=>tab===77&&chats.get(77).at(-1).text==='before'&&!chats.has(5)")
    # writing: Enter sends, Shift+Enter does not; long text goes out in pieces
    await g.fill('#sayIn', 'line'); await g.press('#sayIn', 'Shift+Enter'); assert (await g.input_value('#sayIn')).count('\n') == 1
    await g.press('#sayIn', 'Enter'); await until(g, "()=>{const n=net_();return n.op==='say'&&n.target==='private'&&n.id===77&&n.text==='line'}")
    p = await g.evaluate("()=>[pieces('سلام دنیا '.repeat(200)),pieces('x'.repeat(2500)),pieces('ab')]"); assert all(len(x.encode()) <= 1000 for l in p for x in l) and [len(l) for l in p][1:] == [3, 1] and ' '.join(p[0]) == ('سلام دنیا ' * 200).strip()
    # a selection survives a new message; copy by menu and by hand; paste
    await g.click('#chatTabs button >> nth=0'); say = "t=>fire('chat',{kind:'channel',from:2,name:'Arman_x',text:t})"; await g.evaluate(say, 'pick me https://example.com/x')
    await g.evaluate("()=>getSelection().selectAllChildren(document.querySelector('.msg p'))"); await g.evaluate(say, 'next'); assert 'pick me' in await g.evaluate("()=>String(getSelection())")
    await g.evaluate("()=>getSelection().removeAllRanges()"); await ctx(g, '.msg p >> nth=0'); await g.locator('#pop .text', has_text='Copy message').click(); await until(g, "()=>navigator.clipboard.readText()") == 'pick me https://example.com/x'
    await g.focus('#sayIn'); await g.keyboard.press('Control+V'); assert 'pick me' in await g.input_value('#sayIn')
    assert await g.evaluate("()=>{const go=e=>e.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}));return go($('#sayIn'))&&!go($('#tiles'))}")
    await g.evaluate(say, 'steam://run/570 and steam://run/570//-x'); await g.click('.play >> nth=0'); assert await g.evaluate("()=>last('open_link').url") == 'steam://run/570'
    return g
async def rail(b):
    g = await page(b); await join(g); r = await g.evaluate("()=>[$('#rail').getBoundingClientRect().right,innerWidth]"); assert r[0] == r[1]
    await g.evaluate("()=>setLang('fa')"); r = await g.evaluate("()=>[$('#rail').getBoundingClientRect().right,innerWidth]"); assert r[0] == r[1]; await g.evaluate("()=>setLang('en')")
    await g.click('.sv >> nth=1'); await g.wait_for_timeout(200); assert await g.evaluate("()=>current.address==='b'&&calls.filter(c=>c[0]==='connect').length===2")
    await ctx(g, '.sv >> nth=1'); await g.locator('#pop .del').click(); await g.evaluate("()=>fire('state',demoState)"); await g.evaluate("()=>fire('status',{state:'on'})"); assert await g.evaluate("()=>prefs.servers.length") == 1, 'a removed server came back'
    await g.click('.sv.add'); await g.fill('#dlg [name=address]', 'c.example'); await g.fill('#dlg [name=password]', 'pw'); await g.click('#dlg .go'); await g.wait_for_timeout(300)
    assert await g.evaluate("()=>prefs.servers.map(s=>s.address).join()==='a,c.example'&&prefs.servers[1].password.startsWith('dpapi:')")
    await g.click('#dock #leave'); assert await g.evaluate("()=>calls.some(c=>c[0]==='disconnect')"); return g
async def until(g, js, *a):
    # The answer of the stand-in takes a moment, longer on a busy machine.
    for _ in range(80):
        try:
            if await g.evaluate(js, *a): return True
        except Exception: pass
        await g.wait_for_timeout(25)
    raise AssertionError('never true: ' + js[:120])
async def rooms(b):
    g = await page(b); await join(g); L = "()=>demoState.channels.find(c=>c.locked).id"
    # People stand further in than the name of their channel, however deep it lies, in every theme.
    deep = await g.evaluate("""()=>{const old=state.channels,bad=[],theme=document.documentElement.dataset.theme;for(const th of Object.keys(THEMES)){document.documentElement.dataset.theme=th;for(const d of [0,1,2,5,9]){state.channels=old.map(c=>({...c,depth:d}));drawRooms();
      for(const w of document.querySelectorAll('.who')){let r=w;while(!r.matches('.room'))r=r.previousElementSibling;const x=e=>{const q=e.getBoundingClientRect();return document.dir==='rtl'?-q.right:q.left},t=document.createRange();t.selectNodeContents(r.querySelector('span'));if(x(w.querySelector('.av'))<x(r)+20||x(w.children[1])<x(t)+8)bad.push([th,d,x(w.children[1])-x(t)])}}}
      document.documentElement.dataset.theme=theme;state.channels=old;drawRooms();return bad}"""); assert not deep, deep[:5]
    ch = await g.evaluate(L); room = '.room >> nth=-1'; await g.click(room); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go'); await until(g, "()=>net_().password==='pw'&&!current.rooms")
    move = "ch=>{const s=structuredClone(demoState);s.clients[0].channel=ch;fire('state',s)}"; await g.evaluate(move, ch); assert await g.evaluate("ch=>current.rooms[ch].startsWith('dpapi:')", ch)
    await g.evaluate(move, '3'); await g.click(room); await until(g, "()=>net_().password.startsWith('dpapi:')&&!$('#dlg').open")
    await g.evaluate("()=>fire('error',{code:'ChannelInvalidPassword'})"); await g.wait_for_timeout(60); assert await g.evaluate("ch=>$('#dlg').open&&!current.rooms[ch]", ch); return g
async def admin(b):
    g = await page(b); await g.evaluate("()=>{demoState.sgroups=[{id:6,name:'Server Admin'},{id:7,name:'Normal'}];demoState.cgroups=[{id:5,name:'Channel Admin'},{id:8,name:'Guest'}];for(const c of demoState.clients){c.gids=[7];c.cg=8;c.desc=''}}"); await join(g); await g.wait_for_timeout(700)
    async def menu(): await g.evaluate("()=>$('#pop').hidePopover()"); await g.locator('.who', has_text='Arman_x').click(button='right'); await g.locator('#pop .text', has_text='Manage').click()
    async def pick(t): await g.locator('#pop .text', has_text=t).click()
    await g.locator('.who', has_text='Arman_x').click(button='right'); await g.locator('#pop .text', has_text='Manage').click(); await g.evaluate("()=>fire('info',{id:2,ping:31.6,time:3700,idle:5,ip:null})"); assert 'Ping 32' in await g.inner_text('#cinfo') and '1 h 1 min' in await g.inner_text('#cinfo')
    await pick('Kick from server'); await g.fill('#dlg input', 'spam'); await g.click('#dlg .go'); await until(g, "()=>JSON.stringify(net_())") == '{"op":"kick","id":2,"server":true,"text":"spam"}'
    await menu(); await pick('Ban…'); await pick('1 hour'); await g.click('#dlg .text'); assert await g.evaluate("()=>net_().op") == 'info', 'cancelled but banned'
    await menu(); await pick('Ban…'); await pick('1 hour'); await g.click('#dlg .go'); await until(g, "()=>JSON.stringify(net_())") == '{"op":"ban","id":2,"secs":3600,"text":""}'
    await menu(); await pick('Server groups'); await g.click('#pop .sw >> nth=0'); assert await g.evaluate("()=>JSON.stringify(net_())") == '{"op":"group","id":2,"group":6,"on":true}'
    await g.evaluate("()=>{$('#pop').hidePopover();fire('game',{name:'Dota 2',app:570})}"); await g.locator('.who', has_text='Arman_x').click(button='right'); await pick('Invite to Dota 2'); await g.fill('#dlg input', 'steam://joinlobby/570/1/2'); await g.click('#dlg .go'); await g.wait_for_timeout(50)
    assert await g.evaluate("()=>net_().text") == 'Come play Dota 2: steam://joinlobby/570/1/2'; return g
async def settings(b):
    g = await page(b); await join(g); await g.evaluate("()=>{$('#vol input').value=.5;$('#vol input').dispatchEvent(new Event('input'))}"); assert await g.evaluate("()=>prefs.audio.out_gain===.5&&$('#vol output').textContent==='50%'")
    await g.click('#outBtn'); await g.locator('#pop .dev', has_text='Realtek').click(); assert await g.evaluate("()=>prefs.audio.output==="+"'b'")
    await g.click('#outBtn'); assert await g.locator('#pop .dev[aria-pressed=true]').inner_text() == 'Headphones (Realtek Audio)'; await g.locator('#pop .dev').first.click(); assert await g.evaluate("()=>prefs.audio.output===null")
    # looking for a new version by hand: none, no net, one
    await g.click('#cfgBtn'); ab, up = g.locator('#cfg .about'), g.locator('#cfg .about button:first-of-type'); assert 'Vox I/O 0.13.0' in await ab.inner_text()
    await up.click(); assert await until(g, "()=>$('#cfg .about').textContent.includes('latest version')"); await g.evaluate("()=>{window.offline=true}"); await up.click(); assert await until(g, "()=>$('#cfg .about').textContent.includes('Are you online')")
    await g.evaluate("()=>{window.offline=false;window.demoUpdate='0.20.0'}"); await up.click(); assert await until(g, "()=>$('#cfg .about button:first-of-type').textContent==='Update to 0.20.0'") and await g.locator('#update').is_visible(); await up.click(); assert '0.20.0' in await g.inner_text('#dlg'); await g.click('#dlg .text'); await g.keyboard.press('Escape')
    await g.click('#cfgBtn')
    for k in ('voice', 'notify', 'look', 'safe', 'keys', 'sound'): await g.click(f'#cfg [data-tab={k}] >> nth=0'); assert await g.locator('#cfg fieldset').count() > 0
    await g.click('#cfg [data-tab=notify] >> nth=0'); n = "()=>calls.filter(c=>c[0]==='notify').length"; a = await g.evaluate(n); await g.locator('.note-row .sw').nth(5).click(); await g.evaluate(f"()=>({PM})(2,'x','y')"); assert await g.evaluate(n) == a
    await g.locator('.note-row .sw').nth(5).click(); await g.evaluate(f"()=>({PM})(2,'x','y')"); assert await g.evaluate(n) == a + 1 and await g.evaluate("()=>last('notify').name") == 'pm'
    # turning everybody off and on is heard, and one's own step into another channel
    N = "()=>last('notify').name"; await g.evaluate("()=>setDeaf(true)"); assert await g.evaluate(N) == 'deaf'; await g.evaluate("()=>setDeaf(false)"); assert await g.evaluate(N) == 'undeaf'; await g.evaluate("()=>onPeople({id:state.me,what:'moved',name:'x',channel:mine().channel,from:'1'})"); assert await g.evaluate(N) == 'join'
    await g.locator('#cfg .phead .text', has_text='Report').click(); await g.fill('#dlg textarea >> nth=0', 'صدا نمیاد ' * 200); await g.click('#dlg .go'); await g.wait_for_timeout(80); u = await g.evaluate("()=>last('open_link').url"); assert u.startswith('https://github.com/artechio/vox-io/issues/new?') and len(u) < 1950 and 'version=0.10.0' in u
    assert 'WARN voxio' in await g.evaluate("()=>navigator.clipboard.readText()"); await g.click('#cfg .phead .go')
    await g.click('#panels [data-panel=music]'); await g.evaluate("()=>fire('music',{state:'on',queue:[],cur:null,playing:false,repeat:false,volume:.5,channel:'3'})"); await g.locator('#pMusic .text', has_text='program').click(); await g.locator('.pick button', has_text='Spotify').click(); assert await g.evaluate("()=>{const c=last('bot').cmd;return c.op==='listen'&&c.pid===7&&c.name==='Spotify'}"); return g
async def logo(b):
    g = await page(b); col = "()=>getComputedStyle($('#bar .mark')).fill"; mid = "()=>{const s=last('set_icon').big;return s.length}"; assert await g.evaluate(col) == 'rgb(0, 196, 154)'; await join(g)
    for t, c in (('amber', 'rgb(255, 176, 0)'), ('artech', 'rgb(0, 196, 154)'), ('blueprint', 'rgb(255, 216, 77)')):
        await g.evaluate("t=>setTheme(t)", t); assert await g.evaluate(col) == c and await g.evaluate(mid) == 64*64*4
    await g.click('#cfgBtn'); await g.click('#cfg .sponsor'); assert await g.evaluate("()=>last('open_link').url") == 'https://artechio.com'; assert 'Artech I/O Studio' in await g.inner_text('#cfg .sponsor'); return g
async def hear(b):
    g = await page(b); await join(g); box = lambda: g.evaluate("()=>[$('#rail').getBoundingClientRect().left,$('#app').getBoundingClientRect().left]")
    r, a = await box(); assert r > a; await g.click('#cfgBtn'); await g.click('#cfg [data-tab=look] >> nth=0'); await g.locator('#cfg .seg button', has_text='Left').click(); r, a = await box(); assert r == 0 and a == 64 and await g.evaluate("()=>prefs.rail") == 'left'
    await g.evaluate("()=>setLang('fa')"); r, a = await box(); assert r == 0 and a == 64, 'left in Persian'; await g.evaluate("()=>setLang('en')"); await g.keyboard.press('Escape')
    await g.click('#outBtn'); await g.locator('#pop .row', has_text='Music bots').locator('.sw').click(); assert await g.evaluate("()=>prefs.audio.hear_music===false"); await g.keyboard.press('Escape')
    await g.locator('.tile', has_text='Arman_x').click(); assert await g.evaluate("()=>tab===2&&!$('#pop').matches(':popover-open')"), 'a click writes'; await g.locator('.tile', has_text='Arman_x').click(button='right'); assert 'Their soundboard' in await g.inner_text('#pop'); await g.keyboard.press('Escape')
    await g.locator('.who.me').click(); assert await g.evaluate("()=>muted&&!$('#pop').matches(':popover-open')"); await g.locator('.who.me').click(button='right'); assert 'Change' in await g.inner_text('#pop') or 'name' in await g.inner_text('#pop'); await g.keyboard.press('Escape'); await g.locator('.who.me').click(); assert await g.evaluate('()=>!muted')
    # one person's soundboard, moving somebody by menu and by hand, playing a recorded command
    await g.locator('.who', has_text='Arman_x').click(button='right'); await g.locator('#pop .row', has_text='Their soundboard').locator('.sw').click(); assert await g.evaluate("()=>JSON.stringify(net_())==='{\"op\":\"board\",\"id\":2,\"on\":false}'&&prefs.boards.u2Arman_x===false")
    assert await g.locator('#pop .own [aria-pressed=true]').all_inner_texts() == ['Auto', 'Auto']
    for t, on in (('On', 'true'), ('Off', 'false'), ('Auto', 'null')):
        for row, op in (('Remove noise', 'clean'), ('Remove echo', 'undo')): await g.locator('#pop .own', has_text=row).get_by_text(t, exact=True).click(); assert await g.evaluate("([op,on])=>JSON.stringify(net_())===`{\"op\":\"${op}\",\"id\":2,\"on\":${on}}`&&String(prefs[op].u2Arman_x??null)===on", [op, on]), (t, op)
    await g.locator('#pop .own', has_text='Remove echo').get_by_text('On', exact=True).click()
    await g.evaluate("()=>{fire('echoes',[2]);fire('echo_told',{off:false});fire('echo_told',{off:true});fire('echo_told',{off:true})}"); assert await g.evaluate("()=>$('#toasts').textContent.match(/sends everybody/g).length===1")
    await g.locator('#pop .text', has_text='Manage').click(); await g.locator('#pop .text', has_text='Move to a channel').click(); await g.locator('#pop .text', has_text='Dota 2').click(); assert await until(g, "()=>{const n=net_();return n.op==='move'&&n.id===2&&n.channel===4}")
    await g.locator('.who', has_text='KianBoy').drag_to(g.locator('.room', has_text='AFK')); assert await until(g, "()=>{const n=net_();return n.op==='move'&&n.id===5&&n.channel===7}")
    await g.evaluate("()=>{window.vs={me:false,cmds:['mute'],clips:['mute']}}"); await g.click('#cfgBtn'); await g.click('#cfg [data-tab=voice] >> nth=0'); await g.locator('#cfg .cmd .text', has_text='▶').click(); assert await g.evaluate("()=>last('voice_play').action==='mute'")
    await g.evaluate("()=>fire('voice',{what:'missed'})"); assert 'did not match' in await g.inner_text('#cfg'); await g.keyboard.press('Escape')
    await g.evaluate("()=>fire('music',{state:'on',queue:['Spotify'],cur:0,playing:true,live:true,quiet:true,repeat:false,volume:.5,pos:1,dur:null,channel:'3'})"); await g.click('#panels [data-panel=music]'); assert 'No sound from this program' in await g.inner_text('#pMusic')
    await g.evaluate("()=>{document.hasFocus=()=>false;fire('chat',{kind:'private',from:2,peer:2,name:'Arman_x',text:'[b]hi[/b]'})}"); assert await g.evaluate("()=>{const t=last('toast');return t.text==='hi'&&t.title.includes('Arman_x')&&t.chat.k===2&&t.chat.at===current.address}")
    await g.evaluate("()=>{tab='channel';fire('toast',{k:2,uid:'u2Arman_x',at:'elsewhere'})}"); assert await g.evaluate("()=>tab==='channel'"); await g.evaluate("()=>fire('toast',last('toast').chat)"); assert await g.evaluate("()=>tab===2")
    # after a reconnect the numbers are dealt anew: 2 and 5 swap, chats and switches follow the person
    await g.evaluate("()=>{const s=structuredClone(state);const a=s.clients.find(c=>c.id===2),b=s.clients.find(c=>c.id===5);a.id=5;b.id=2;fire('chat',{kind:'private',from:5,peer:5,name:'KianBoy',text:'kian'});fire('status',{state:'reconnecting'});calls.length=0;fire('state',s)}")
    assert await g.evaluate("()=>tab===5&&chats.get(5).some(m=>m.text==='[b]hi[/b]')&&chats.get(2).some(m=>m.text==='kian')&&!chats.get(2).some(m=>m.text==='[b]hi[/b]')&&calls.some(c=>c[0]==='net'&&c[1].cmd.op==='board'&&c[1].cmd.id===5)&&calls.some(c=>c[0]==='net'&&c[1].cmd.op==='undo'&&c[1].cmd.id===5)")
    # the person is gone and a stranger has the number: the old chat is not theirs
    await g.evaluate("()=>{const s=structuredClone(state);const a=s.clients.find(c=>c.id===5);a.uid='stranger';a.name='New';fire('state',s)}"); assert await g.evaluate("()=>!chats.has(5)&&tab<0&&chatName(tab)==='Arman_x'")
    await g.evaluate("()=>{const s=structuredClone(state);const a=s.clients.find(c=>c.id===5);a.uid='u2Arman_x';a.name='Arman_x';fire('state',s)}"); assert await g.evaluate("()=>tab===5")
    await g.evaluate("()=>{const s=structuredClone(state);const a=s.clients.find(c=>c.id===5),b=s.clients.find(c=>c.id===2);a.id=2;b.id=5;fire('state',s)}")
    n = await g.evaluate("()=>calls.filter(c=>c[0]==='toast').length"); await g.evaluate("()=>{prefs.notify.win=false;fire('chat',{kind:'private',from:2,peer:2,name:'Arman_x',text:'x'})}"); assert n == await g.evaluate("()=>calls.filter(c=>c[0]==='toast').length"); return g
async def board(b):
    # seven empty groups and one of our own; an empty one leads to the search, a click on a group shows that one, playing does not lose it
    g = await page(b); await join(g); await g.click('#panels [data-panel=fx]'); ks, pads = g.locator('#kinds button'), g.locator('.pad')
    assert await ks.all_inner_texts() == ['All', 'Win', 'Fail', 'Jokes', 'Memes', 'Mood', 'Alerts', 'Game', 'Built-in', 'Find more'] and await pads.count() == 114 and await g.locator('#pads h3').count() == 0
    for i in range(1, 8): await ks.nth(i).click(); assert await pads.count() == 0 and 'still empty' in await g.inner_text('#pads') and await g.locator('#fxLuck').is_hidden()
    await g.locator('#pads .empty button').click(); assert await g.locator('#find').is_visible(); await ks.nth(8).click()
    await g.evaluate("()=>{window.fxOn=['boom']}"); await g.locator('.pad', has_text='Explosion').click(); await g.wait_for_timeout(100); assert await pads.count() == 114 and await until(g, "()=>prefs.pads.filter(p=>p.src).every(p=>p.path)") and await g.evaluate("()=>last('fx').path==='builtin:boom'"); await g.evaluate("()=>{window.fxOn=[]}")
    # a sound whose file is gone comes again when it is pressed; late, it waits for a second press; without the site it says so; deleted meanwhile, it does not play; the tile beside the call shows it too
    await g.evaluate("()=>{window.p0={id:'v',name:'My boom',kind:'meme',path:'',src:'https://www.myinstants.com/media/sounds/vine-boom.mp3',volume:.8};prefs.pads.push(p0);calls.length=0;kind='';drawPads()}"); assert await g.locator('#pads h3').all_inner_texts() == ['Memes', 'Built-in']
    boom = g.locator('.pad', has_text='My boom'); await boom.click(); assert await until(g, "()=>last('fx')?.path.endsWith('vine-boom.mp3')") and await g.evaluate("()=>calls.filter(c=>c[0]==='sound_keep').length") == 1
    await g.evaluate("()=>{p0.path='';calls.length=0;window.slowKeep=2700}"); await boom.dblclick(); await g.wait_for_timeout(100); assert await boom.get_attribute('aria-busy') == 'true'; await g.wait_for_timeout(2700); await until(g, "()=>$('#toasts').textContent.includes('is ready now')"); assert not await g.evaluate("()=>calls.some(c=>c[0]==='fx')") and await g.evaluate("()=>calls.filter(c=>c[0]==='sound_keep').length") == 1 and await boom.get_attribute('aria-busy') is None
    await g.evaluate("()=>{window.slowKeep=0;window.offline='unreachable';p0.path=''}"); await boom.click(); assert await until(g, "()=>$('#toasts').textContent.includes('did not come from the site')"); await g.evaluate("()=>{window.offline=false}")
    await g.evaluate("()=>{p0.path='C:/gone.mp3';window.goneFx='C:/gone.mp3';calls.length=0}"); await boom.click(); assert await until(g, "()=>last('fx')?.path.endsWith('vine-boom.mp3')")
    await g.evaluate("()=>{window.slowKeep=400;calls.length=0;p0.path='';hit(p0);prefs.pads.pop()}"); await g.wait_for_timeout(600); assert not await g.evaluate("()=>calls.some(c=>c[0]==='fx')")
    await g.evaluate("()=>{prefs.pads.push(p0);p0.path='';panel('chat',true);hit(p0)}"); assert await until(g, "()=>$('.fxw button').textContent==='My boom'&&$('.fxw button').ariaBusy==='true'"); await g.wait_for_timeout(600); assert await g.evaluate("()=>$('.fxw button').ariaBusy!=='true'"); await g.evaluate("()=>{window.slowKeep=0;prefs.pads.pop();panel('fx',true)}")
    await ks.nth(8).click(); await g.click('#fxAdd'); assert not await g.evaluate("()=>calls.some(c=>c[0]==='pick')"); await g.locator('#pop .text', has_text='Mine').click(); assert await until(g, "()=>prefs.pads.at(-1).kind==='mine'&&kind==='mine'"); await g.evaluate("()=>{prefs.pads.pop();drawPads()}"); await ks.nth(7).click()
    # a file goes to the group on screen; into another group and into a new one by the menu, also one that is named like a method
    await g.click('#fxAdd'); assert await pads.count() == 1 and await g.evaluate("()=>prefs.pads.at(-1).kind==='game'")
    await ctx(g, '.pad:has-text("new clip")'); await g.locator('#pop select').select_option('mine'); assert await g.locator('#kinds [aria-pressed=true]').inner_text() == 'Mine' and await pads.count() == 1
    for n in ('constructor', 'fun', 'Mine', 'سه نفره'):
        await ctx(g, '.pad:has-text("new clip")'); await g.locator('#pop select').select_option(''); await g.fill('#dlg input', n); await g.press('#dlg input', 'Enter'); await until(g, f"()=>kindName(prefs.pads.at(-1).kind)==='{n}'&&document.querySelector('#kinds [aria-pressed=true]').textContent==='{n}'"); assert await pads.count() == 1
    # taken out: the empty group goes, everything is shown again
    await ctx(g, '.pad'); await g.locator('#pop .del').click(); assert await pads.count() == 114 and await ks.count() == 10
    # settings from before: the new ones join once, what was removed or renamed stays that way
    assert await g.evaluate("()=>prefs.padSet") == 5
    P = lambda id, name, path, kind='', more='': '{"id":"%s","name":"%s",%s"path":"%s","volume":1%s}' % (id, name, kind and '"kind":"%s",' % kind, path, more)
    S = lambda id, name, kind, vol='.8', more='': '{"id":"s:%s","name":"%s","kind":"%s","path":"","src":"https://www.myinstants.com/media/sounds/%s.mp3","volume":%s%s}' % (id, name, kind, id, vol.replace('.8', '0.8'), more)
    for l, n, setno in (([P('horn', 'Tuut', 'builtin:horn'), P('q', 'mine', 'C:/q.mp3')], 110, 0), ([P('horn', 'Tuut', 'builtin:horn'), P('q', 'mine', 'C:/q.mp3'), P('r', 'r', 'C:/r.mp3', 'Memes')], 87, 2), ([], 72, 3), ([], 0, 4),
        # the links of 0.19 move into Built-in; one that the user put elsewhere stays there, like what the user added; nothing goes
        ([S('vine-boom', 'Vine boom', 'meme'), S('movie_1', 'Mine', 'meme'), S('airhorn_1', 'Airhorn', 'Party'), S('ta-da_yFmzUlv', 'Ta-da', 'win', '1.1'), S('-click-nice', 'Nice', 'win', '.8', ',"key":{"vk":65,"name":"A"}'), S('spongebob-fail', 'SpongeBob fail', 'lose'), P('u', 'Vine boom', 'C:/v.mp3', 'meme', ',"src":"https://www.myinstants.com/media/sounds/vine-boom.mp3"'), P('boom', 'x', 'builtin:boom', 'own')], 8, 4),
        ([S('movie_1', 'Bruh', 'meme')], 1, 5)):  # moved once only
        c = await b.new_context(viewport={'width': 1120, 'height': 720}); o = await c.new_page(); await o.add_init_script('window.demoPrefs={"guided":true,"toured":true,"led":true,"lang":"en","padSet":%d,"enter":"%s","pads":[%s],"servers":[{"address":"a","nickname":"S"}]}' % (setno, '', ','.join(l)))
        await o.add_init_script(path=str(R/'test/mock.js')); await o.goto(f'file://{R}/ui/index.html'); await o.wait_for_timeout(200); await join(o); await o.click('#panels [data-panel=fx]')
        assert await o.locator('.pad').count() == n, (setno, n, await o.locator('.pad').count()); assert await o.locator('#kinds button', has_text='Memes').count() == 1 and await o.evaluate("()=>prefs.pads.filter(builtin).every(p=>kindOf(p)==='own')")
        assert n != 8 or await o.evaluate("()=>prefs.pads.map(kindOf).join()") == 'own,own,Party,own,own,own,meme,own'; assert setno != 5 or await o.evaluate("()=>prefs.pads[0].kind==='meme'")
        assert setno not in (0, 2) or await o.evaluate("()=>prefs.pads[0].name==='mine'&&kindOf(prefs.pads[0])==='mine'&&prefs.pads.some(p=>p.name==='Tuut'&&kindOf(p)==='own')&&prefs.pads.every(p=>p.kind!=='Memes')"); await c.close()
    # sounds from the web: listen, take, more, an answer that comes too late, no answer
    await ks.last.click(); hits = g.locator('.hit'); assert await until(g, "()=>document.querySelectorAll('.hit').length===8") and await pads.count() == 0 and await g.locator('#find').is_visible()
    await hits.nth(1).locator('.try').click(); assert await g.evaluate("()=>last('sound_try').url===found.list[1].url") and await g.evaluate("()=>prefs.pads.length") == 114
    await g.evaluate("()=>{window.fxOn=['~t'+found.list[1].url];pollFx()}"); assert await until(g, "()=>document.querySelectorAll('.hit.on').length===1"); await g.evaluate("()=>{window.fxOn=[]}")
    await ks.nth(1).click(); await ks.last.click(); await hits.nth(1).locator('.take').click(); assert await g.locator('#pop [aria-current]').inner_text() == 'Win' and await g.evaluate("()=>document.activeElement.textContent") == 'Win' and await g.evaluate("()=>prefs.pads.length") == 114; await g.locator('#pop .text', has_text='Memes').click(); assert await until(g, "()=>prefs.pads.length===115&&prefs.pads.at(-1).kind==='meme'&&prefs.pads.at(-1).name==='Popular sound 2'") and await hits.nth(1).locator('.take').is_disabled()
    await g.locator('.more', has_text='More').click(); assert await until(g, "()=>document.querySelectorAll('.hit').length===16"); await g.locator('.more', has_text='More').click(); assert await until(g, "()=>!found.busy&&!found.more")
    # a page that failed is asked for again, the keyboard stays in the list; a cancelled file dialog changes nothing
    await g.evaluate("()=>look('')"); assert await until(g, "()=>document.querySelectorAll('.hit').length===8&&found.more"); await g.evaluate("()=>{window.offline=true}"); await g.locator('.more', has_text='More').focus(); await g.keyboard.press('Enter'); assert await until(g, "()=>found.bad")
    r = await g.evaluate("()=>{const p=$('#pads p.empty'),b=p.querySelector('button').getBoundingClientRect(),t=document.createRange();t.selectNode(p.firstChild);const x=t.getBoundingClientRect();return x.right<=b.left||x.bottom<=b.top}"); assert r, 'button on the text'; await g.evaluate("()=>{window.offline='refused'}"); await g.locator('#pads p.empty button').click(); assert await until(g, "()=>found.bad==='refused'") and 'refused' in await g.inner_text('#pads p.empty')
    await g.evaluate("()=>{window.offline=false}"); await g.locator('#pads .text', has_text='Try again').focus(); await g.keyboard.press('Enter'); assert await until(g, "()=>document.querySelectorAll('.hit').length===16&&document.activeElement===document.querySelectorAll('.hit .try')[8]")
    await g.evaluate("()=>{window.noPick=true}"); await g.click('#fxAdd'); await g.locator('#pop .text', has_text='Mine').click(); await g.wait_for_timeout(80); assert await hits.count() == 16; await g.evaluate("()=>{window.noPick=false}")
    await g.evaluate("()=>{window.slowTry=true;calls.length=0}"); await hits.nth(0).locator('.try').dblclick(); await g.wait_for_timeout(200); assert await g.evaluate("()=>calls.filter(c=>c[0]==='sound_try').length") == 1
    await g.set_viewport_size({'width': 720, 'height': 500}); assert await g.evaluate("()=>$('#pads').clientHeight>140"); await g.set_viewport_size({'width': 1120, 'height': 720})
    await g.locator('#shelf button', has_text='Reactions').click(); assert await until(g, "()=>found.q==='#reactions'&&!found.busy") and await g.locator('#shelf [aria-pressed=true]').inner_text() == 'Reactions'
    await g.fill('#find input', 'slow'); await g.press('#find input', 'Enter'); await g.fill('#find input', 'bruh'); await g.press('#find input', 'Enter'); await g.wait_for_timeout(500); assert (await hits.first.inner_text()).startswith('bruh') and await g.evaluate("()=>document.activeElement.type") == 'search'
    await g.fill('#find input', 'none'); assert await until(g, "()=>$('#pads').textContent.includes('Nothing found')"); await g.evaluate("()=>{window.offline=true}"); await g.fill('#find input', 'x'); assert await until(g, "()=>$('#pads').textContent.includes('did not answer')"); await g.evaluate("()=>{window.offline=false}"); await g.locator('#pads .text', has_text='Try again').click(); assert await until(g, "()=>document.querySelectorAll('.hit').length===8")
    # on its way it cannot be added a second time, also after the list was drawn anew; one that failed can
    await g.evaluate("()=>{window.slowKeep=500}"); await hits.nth(4).locator('.take').click(); await g.locator('#pop .text', has_text='Game').click(); await g.evaluate("()=>drawPads()"); assert await hits.nth(4).locator('.take').is_disabled(); await until(g, "()=>prefs.pads.at(-1).kind==='game'"); await g.evaluate("()=>{window.slowKeep=0;prefs.pads.pop();window.badKeep=found.list[4].url;drawPads()}")
    await hits.nth(4).locator('.take').click(); await g.locator('#pop .text', has_text='Game').click(); await until(g, "()=>$('#toasts').textContent.includes('could not be downloaded')"); assert await hits.nth(4).locator('.take').is_enabled() and not await g.evaluate("()=>prefs.pads.some(p=>p.kind==='game')"); await g.evaluate("()=>{window.badKeep=''}")
    await g.evaluate("()=>{found.list[2].url=prefs.pads[0].src;drawPads()}"); await hits.nth(2).locator('.take').click(); await g.locator('#pop .text', has_text='Mood').click(); assert await until(g, "()=>prefs.pads.at(-1).kind==='mood'&&prefs.pads.filter(p=>p.src===prefs.pads[0].src).length===2") and await hits.nth(2).locator('.take').is_disabled(); await g.evaluate("()=>{prefs.pads.pop()}")
    await hits.nth(3).locator('.take').click(); await g.locator('#pop .text', has_text='New group').click(); await g.fill('#dlg input', 'Party'); await g.press('#dlg input', 'Enter'); assert await until(g, "()=>prefs.pads.at(-1).kind==='Party'") and await ks.nth(9).inner_text() == 'Party'
    await ks.nth(4).click(); assert await pads.count() == 1; await ctx(g, '.pad:has-text("Popular sound 2")'); await g.locator('#pop .del').click(); assert await g.evaluate("()=>last('sound_drop').path.endsWith('-1-1.mp3')") and await pads.count() == 0
    await ks.nth(8).click(); await g.click('#fxLuck'); assert await g.evaluate("()=>kindOf(prefs.pads.find(p=>p.path===last('fx').path))") == 'own'
    return g

async def voice(b):
    g = await page(b); await join(g); await g.click('#cfgBtn'); await g.click('#cfg [data-tab=voice] >> nth=0'); R = '#cfg .kinds button'
    await g.locator(R, has_text='Robot').click(); assert await g.evaluate("()=>last('set_audio').cfg.morph==='robot'&&prefs.morph==='robot'") and 'Voice: Robot' in await g.inner_text('.tile >> nth=1') + await g.inner_text('.tile >> nth=0')
    # the key takes it off and puts the last one back on
    await g.evaluate("()=>fire('hotkey','morph')"); assert await g.evaluate("()=>last('set_audio').cfg.morph===''") and await g.locator('#cfg .morphs [aria-pressed=true]').inner_text() == 'My own'; await g.evaluate("()=>fire('hotkey','morph')"); assert await g.evaluate("()=>prefs.audio.morph==='robot'")
    s = g.locator('#cfg fieldset', has_text='Entrance sound'); assert await s.locator('button').is_disabled(); await s.locator('select').select_option('horn'); await s.locator('button').click(); assert await g.evaluate("()=>last('enter_sound').test&&last('enter_sound').path==='builtin:horn'"); await g.keyboard.press('Escape')
    # only where somebody is, only with an open microphone, and not again right away
    go = lambda ch: g.evaluate("ch=>{calls.length=0;const s=structuredClone(state);s.clients.find(c=>c.id===1).channel=ch;fire('state',s)}", ch); n = lambda: g.evaluate("()=>calls.filter(c=>c[0]==='enter_sound'&&!c[1].test).length")
    await go('5'); await g.wait_for_timeout(900); assert await n() == 0, 'empty channel'; await go('4'); await g.wait_for_timeout(900); assert await n() == 1; await g.evaluate("()=>came.set('',0)")
    await go('5'); await go('4'); await g.wait_for_timeout(900); assert await n() == 0, 'again'; await g.evaluate("()=>{came.clear();setMute(true)}"); await go('1'); await g.wait_for_timeout(900); assert await n() == 0, 'muted'; await g.evaluate("()=>setMute(false)")
    await g.evaluate("()=>came.clear()"); await go('4'); await go('5'); await go('4'); await g.wait_for_timeout(900); assert await n() == 1, 'there and back'; await g.evaluate("()=>came.clear()")
    await go('5'); await go('1'); await go('5'); await g.wait_for_timeout(900); assert await n() == 0, 'only passed through'
    # a clip that comes only after they went on is not played there; the list by keyboard fetches only where it stops
    await g.evaluate("()=>{came.clear();setMute(false);window.slowKeep=500;const p=prefs.pads[0];p.src='https://www.myinstants.com/media/sounds/x.mp3';p.path='';prefs.enter=p.id}"); await go('4'); await g.wait_for_timeout(900); await go('5'); await g.wait_for_timeout(1300); assert await n() == 0, 'late'; await g.evaluate("()=>{window.slowKeep=0;came.clear()}"); await go('4'); await g.wait_for_timeout(1000); assert await n() == 1
    await g.click('#panels [data-panel=fx]'); await ctx(g, '.pad >> nth=1'); await g.locator('#pop .text', has_text='Use as my entrance').click(); assert await g.evaluate("()=>prefs.enter===prefs.pads[1].id"); await ctx(g, '.pad >> nth=1'); await g.locator('#pop .del').click(); assert await g.evaluate("()=>prefs.enter===''")
    await g.click('#outBtn'); await g.locator('#pop .row', has_text='Lower music').locator('.sw').click(); assert await g.evaluate("()=>last('set_audio').cfg.duck===false"); return g
async def support(b):
    g = await page(b); assert 'Artech I/O Studio' in await g.inner_text('#support') and await g.locator('.lamps').count() == 0; await g.locator('#support .go').click()
    assert await g.evaluate("()=>calls.filter(c=>c[0]==='open_link').pop()[1].url") == 'https://reymit.ir/artechio'; await g.locator('.who-pays').click(); assert await g.evaluate("()=>calls.filter(c=>c[0]==='open_link').pop()[1].url") == 'https://artechio.com'
    await g.evaluate("()=>{window.fans={goal:{title:'Server',title_fa:'سرور',raised:10,target:4000000},people:[{name:'<b>A</b>',amount:1250000},{name:'B',amount:0}]};return lookForSupport().then(drawSupport)}")
    t = await g.inner_text('#support'); assert '10 of 4,000,000 toman' in t and '<b>A</b>' in t and '1,250,000 toman' in t and await g.locator('.lamps .y').count() == 1, t
    await g.evaluate("()=>{fans.goal.raised=9e6;return lookForSupport()}"); assert await g.locator('.lamps .y').count() == 40 and '225%' in await g.inner_text('#support'); await g.evaluate("()=>setLang('fa')"); assert '۱٬۲۵۰٬۰۰۰ تومان' in await g.inner_text('#support')
    # a long column beside it does not push the form out of sight, and the name does not touch the button
    g = await page(b, theme='artech', servers='[' + ','.join('{"address":"a%d","nickname":"S"}' % i for i in range(8)) + ']'); await g.set_viewport_size({'width': 900, 'height': 500}); await g.wait_for_timeout(700)
    assert await g.evaluate("()=>$('#goBtn').getBoundingClientRect().bottom<innerHeight&&$('#support strong').getBoundingClientRect().right<$('#support .go').getBoundingClientRect().left"); return g
async def over(b):
    # lines of the log: an icon, the right direction for the language, and the overlay in the settings
    g = await page(b, theme='artech'); await join(g); await g.evaluate("()=>{fire('people',{what:'left',id:2,name:'masih zi',channel:'3'});fire('people',{what:'moved',id:2,name:'masih zi',channel:'3',from:'1'})}")
    n = g.locator('#log .note'); assert await n.count() == 2 and await n.locator('svg').count() == 2 and await n.nth(0).get_attribute('dir') == 'ltr' and '\u2068masih zi\u2069 left' in await n.nth(0).inner_text()
    a = await n.nth(0).evaluate("e=>[e.querySelector('svg').getBoundingClientRect().left,e.querySelector('span').getBoundingClientRect().left,e.getBoundingClientRect().left]"); assert a[2] <= a[0] < a[1]
    ov = "()=>last('overlay_set')"; await g.evaluate("()=>overlay()"); assert (await g.evaluate(ov))['place'] is None, 'off until it is wanted'
    await g.click('#cfgBtn'); await g.click('#cfg [data-tab=over] >> nth=0'); assert await g.locator('.oall[inert]').count() == 2; await g.locator('#cfg .f', has_text='On').first.locator('.sw').click()
    assert await until(g, "()=>{const o=last('overlay_set');return o.place?.preview&&!o.place.always&&o.place.x===0&&o.place.y===.5&&o.view.people.length===4&&o.view.dir===undefined}"); assert await g.locator('.oall[inert]').count() == 0
    box, scr = await g.locator('.obox').bounding_box(), await g.locator('.oscr').bounding_box(); await g.mouse.move(box['x'] + 5, box['y'] + 5); await g.mouse.down(); await g.mouse.move(scr['x'] + scr['width'] + 50, scr['y'] - 40, steps=5); await g.mouse.up()
    assert await until(g, "()=>{const p=last('overlay_set').place;return p.x===1&&p.y===0&&prefs.over.x===1}"); await g.keyboard.press('ArrowLeft'); assert await until(g, "()=>Math.abs(last('overlay_set').place.x-.95)<1e-9"); await g.keyboard.press('ArrowRight')
    w = await g.evaluate("()=>last('overlay_set').place.w"); await g.locator('#cfg .f', has_text='Size').locator('input').fill('1.5'); assert await until(g, f"()=>last('overlay_set').place.w==={w}*1.5"); await g.locator('#cfg .f', has_text='Opacity').locator('input').fill('0.4'); assert await until(g, "()=>last('overlay_set').view.alpha===.4")
    for t in ('Joining', 'Channel chat'): await g.locator('#cfg .f', has_text=t).locator('.sw').click()
    await g.locator('#cfg .seg button', has_text='Always').click(); await g.screenshot(path='/tmp/over-cfg.png'); await g.locator('#cfg .phead .go').click()
    assert await until(g, "()=>{const o=last('overlay_set');return !o.place.preview&&o.place.always&&o.view.people.every(p=>p.id>0)&&!o.view.people.some(p=>'uid' in p)}")
    # what happens in the channel, but not what I write and not private messages
    await g.evaluate("()=>{fire('chat',{kind:'private',from:2,peer:2,name:'A',text:'secret'});fire('chat',{kind:'channel',mine:true,from:1,name:'S',text:'mine'});fire('chat',{kind:'channel',from:2,name:'A',text:'[b]go[/b]'})}"); assert await until(g, "()=>{const l=last('overlay_set').view.lines;return l.length===1&&l[0].text==='go'}")
    # the key works with the settings open too, and words beside the choices are not buttons
    await g.click('#cfgBtn'); await g.click('#cfg [data-tab=over] >> nth=0'); await g.locator('#cfg .seg button', has_text='Whole channel').click(); await g.get_by_text('Who', exact=True).click(); await g.get_by_text('Key to switch it').click(); assert await g.evaluate("()=>prefs.over.who==='all'&&!document.querySelector('.key.rec')")
    await g.evaluate("()=>fire('hotkey','over')"); assert await g.locator('.oall[inert]').count() == 2 and not await g.locator('#cfg .sw').first.is_checked(); await g.evaluate("()=>fire('hotkey','over')"); assert await g.locator('.oall[inert]').count() == 0; await g.locator('#cfg .phead .go').click(); await until(g, "()=>!last('overlay_set').place.preview")
    # a lost connection is said for as long as it is lost
    await g.evaluate("()=>fire('status',{state:'reconnecting'})"); assert await until(g, "()=>last('overlay_set').view.lost?.text.includes('reconnecting')"); lost = await g.evaluate("()=>last('overlay_set').view.lost"); await g.evaluate("()=>{fire('status',{state:'on'});fire('state',structuredClone(demoState))}"); assert await until(g, "()=>last('overlay_set').view.lost===null")
    view = await g.evaluate("()=>last('overlay_set').view"); await g.evaluate("()=>fire('hotkey','over')"); assert await until(g, "()=>last('overlay_set').place===null&&!prefs.over.on"); await g.evaluate("()=>fire('hotkey','over')"); await g.evaluate("()=>fire('status',{state:'off'})"); assert await until(g, "()=>last('overlay_set').place===null"), 'gone with the server'
    # the page itself
    import json; o = await b.new_page(viewport={'width': 360, 'height': 420}); o.on('pageerror', lambda e: g.errs.append(str(e))); await o.add_init_script(path=str(R/'test/mock.js')); view.update(who='talk', lines=[], max=2, size=1, alpha=1)
    await o.add_init_script("const i=__TAURI__.core.invoke;__TAURI__.core.invoke=(c,a)=>c==='overlay_view'?Promise.resolve(%s):i(c,a)" % json.dumps(view)); await o.goto(f'file://{R}/ui/overlay.html'); await o.wait_for_timeout(150)
    rows = "()=>[...document.querySelectorAll('.p b')].map(e=>e.textContent)"; assert await o.evaluate(rows) == [], 'nobody talks'
    await o.evaluate("()=>fire('talk',{2:.1})"); assert await o.evaluate(rows) == ['Arman_x'] and await o.locator('.p.on').count() == 1; await o.evaluate("()=>fire('mic',{db:-20,tx:true})"); assert len(await o.evaluate(rows)) == 2
    await o.evaluate("()=>fire('talk',{2:.1,3:.1,5:.1})"); assert await o.locator('.p b').count() == 2 and '2 more' in await o.locator('.more').inner_text()
    await o.evaluate("()=>{fire('talk',{});fire('mic',{db:-90,tx:false})}"); assert await o.locator('.p.on').count() == 0 and await o.locator('.p b').count() == 2, 'they linger'; await o.wait_for_timeout(1500); assert await o.evaluate(rows) == []
    assert await o.evaluate("()=>['fa','en'].map(lang=>{set({...v,lang,lines:[{name:'',text:'\u2068'+(lang==='fa'?'masih':'علی')+'\u2069 x',until:Date.now()+9e4}]});return document.querySelector('.l span').dir})") == ['rtl', 'ltr']
    await o.evaluate("()=>fire('talk',{2:.1})"); await o.evaluate("lost=>set({...v,lines:[],lost})", lost); await o.wait_for_timeout(1500); assert 'reconnecting' in await o.inner_text('#said') and await o.evaluate(rows) == []; await o.evaluate("()=>set({...v,lost:null})"); assert await o.locator('.l').count() == 0; await o.close(); return g
async def dock(b):
    # the strip at the bottom: words, meter and slider never lie on each other or leave their place, however narrow the window
    async def one(theme, lang):
        g = await page(b, theme=theme, lang=lang); await join(g); await g.evaluate("()=>{drawDock=()=>{}}")
        for w in (720, 861, 960, 1120, 1400):
            await g.set_viewport_size({'width': w, 'height': 600}); await g.wait_for_timeout(600)
            bad = await g.evaluate("""()=>{const b=$('#micText'),B=b.getBoundingClientRect(),D=$('#dock').getBoundingClientRect(),out=[];
             for(const [t,s] of [['اجازه‌ی حرف زدن نداری',''],['مایکت زیادی بلنده','درستش کن'],['میکروفون بسته','فرمان‌ها رو می‌شنوه'],['کلید نگه داشته شده','']]){b.replaceChildren(el('span.led',{},tr(t)),s?el('small',{dir:'auto'},tr(s)):'');
              const p=getComputedStyle(b,'::before'),c=getComputedStyle(b),pad=parseFloat(c.paddingLeft),mw=artech()&&p.content!=='none'?parseFloat(p.width):0,m0=c.direction==='rtl'?B.left+pad:B.right-pad-mw;
              for(const e of b.children){if(!e.getClientRects().length)continue;const r=document.createRange();r.selectNodeContents(e);const T=r.getBoundingClientRect();if(T.left<B.left||T.right>B.right||T.top<B.top||T.bottom>B.bottom||e.scrollHeight>e.clientHeight+2&&e.matches('small')||mw>1&&T.left<m0+mw-1&&T.right>m0+1)out.push(e.textContent)}}
             for(const e of $('#dock').querySelectorAll('button,input,output')){const r=e.getBoundingClientRect();if(r.width&&(r.left<D.left||r.right>D.right||e.matches('input')&&r.width<50))out.push(e.id||e.tagName)}return out}"""); assert not bad, (theme, lang, w, bad)
        return g
    gs = [await one(t, l) for t, l in (('artech', 'en'), ('artech', 'fa'), ('panel', 'en'))]; g = gs[0]
    await g.set_viewport_size({'width': 720, 'height': 600}); await g.wait_for_timeout(300); assert not await g.locator('#vol input').is_visible(); await g.click('#outBtn'); await g.locator('#pop input[type=range]').fill('0.5'); assert await g.evaluate("()=>prefs.audio.out_gain===.5&&$('#vol input').value==='0.5'"); await g.screenshot(path='/tmp/dock-pop.png')
    for x in gs[1:]: g.errs += x.errs
    return g
async def mini(b):
    # the small player, the icon next to the clock and the close button
    g = await page(b, theme='artech'); await g.evaluate("()=>{window.last=n=>calls.filter(c=>c[0]===n).pop()?.[1]}"); assert await until(g, "()=>last('tray')&&!last('tray').hide&&last('tray').look.quit==='Quit'&&last('tray').look.icon.length===4096")
    await g.evaluate("()=>fire('mini')"); assert await g.locator('#mini .mnow b').inner_text() == 'Not connected' and await g.locator('.srv').first.is_hidden(); await g.click('#mini .big'); await join(g); await g.evaluate("()=>clearInterval(window.mi)")
    n = "()=>calls.filter(c=>c[0]==='win_mini').length"; await g.click('#toMini'); assert await until(g, "()=>last('win_mini').on&&last('win_mini').pin"); await g.set_viewport_size({'width': 340, 'height': 196})
    now = g.locator('#mini .mnow b'); assert await now.inner_text() == 'Nobody is talking' and await g.locator('#app').is_hidden() and await g.locator('#mini .mbot').is_hidden()
    await g.evaluate("()=>fire('talk',{2:.1})"); assert await now.inner_text() == 'Arman_x' and await g.locator('.mppl .on').count() == 1
    # the one on it stays while they talk; somebody new counts at once although the big stage does not know them
    await g.evaluate("()=>{const s=structuredClone(state);s.clients.push({...s.clients[1],id:77,name:'New',uid:'n'});fire('state',s);fire('talk',{2:.1,77:.3})}"); assert await now.inner_text() == 'Arman_x' and await g.locator('#mini small').inner_text() == 'New'
    await g.evaluate("()=>fire('talk',{77:.3})"); assert await now.inner_text() == 'New'; await g.evaluate("()=>fire('talk',{})"); assert await now.inner_text() == 'Nobody is talking'
    # others come before me, a lost connection and a missing microphone are said, a click survives a redraw
    await g.evaluate("()=>{fire('mic',{db:-20,tx:true,inOk:true,outOk:true,who:3})}"); assert await now.inner_text() == 'سجاد'; await g.evaluate("()=>fire('talk',{2:.1})"); assert await now.inner_text() == 'Arman_x'
    await g.locator('#mini .mic').hover(); await g.mouse.down(); await g.evaluate("()=>fire('talk',{77:.2})"); await g.mouse.up(); assert await g.evaluate("()=>muted"); await g.click('#mini .mic'); await g.evaluate("()=>{fire('talk',{});fire('mic',{db:-90,tx:false,inOk:false,outOk:true,who:3})}"); assert await g.locator('#mini small').inner_text() == 'No microphone' and await g.locator('#mini .mic.no').count() == 1
    await g.evaluate("()=>{fire('mic',{db:-90,tx:false,inOk:true,outOk:true,who:3});fire('status',{state:'reconnecting'})}"); assert await now.inner_text() == 'Disconnected'; await g.evaluate("()=>{fire('status',{state:'on'});fire('state',state)}"); assert await now.inner_text() == 'Nobody is talking'
    await g.evaluate("()=>fire('mini_at',[7,8])"); assert await g.evaluate("()=>prefs.mini.at[1]===8"); await g.evaluate("()=>fire('chat',{kind:'channel',from:2,name:'A',text:'hi'})"); assert await g.evaluate("()=>fresh.has('channel')")
    await g.evaluate("()=>fire('music',{state:'on',queue:['Song','B'],cur:0,playing:true,volume:.5,pos:1,dur:9,channel:'3'})"); assert await now.inner_text() == 'Song'; await g.click('#mini .mplay'); assert (await g.evaluate("()=>last('bot')"))['cmd']['op'] == 'toggle'
    out = await g.evaluate("()=>[...document.querySelectorAll('#mini button,#mini input,#mini b,#mini .av')].filter(e=>{const r=e.getBoundingClientRect();return r.width&&(r.left<0||r.right>340||r.top<0||r.bottom>196)}).map(e=>e.className||e.tagName)"); assert not out, out
    await g.click('#mini .mic'); assert await g.evaluate("()=>muted") and await until(g, "()=>last('tray').look.muted&&last('tray').look.tip.includes('Mic off')"); await g.evaluate("()=>fire('hotkey','deaf')"); assert await g.locator('#mini .ears.no').count() == 1 and await until(g, "()=>last('tray').look.deafened")
    await g.locator('#mini input').fill('1.5'); assert await g.evaluate("()=>prefs.audio.out_gain===1.5&&$('#vol input').value==='1.5'"); await g.click('#mini .pin'); assert await g.evaluate("()=>!prefs.mini.pin&&!last('win_mini').pin&&last('win_mini').on")
    # whatever opens a dialog brings the big window back, and with a dialog open there is no small one
    await g.evaluate("()=>{const i=__TAURI__.core.invoke;__TAURI__.core.invoke=(c,a)=>{const r=i(c,a);return c==='win_mini'&&!a.on?Promise.resolve([5,6]):r}}"); await g.evaluate("()=>{openSettings()}"); await g.set_viewport_size({'width': 1120, 'height': 720})
    assert await until(g, "()=>!last('win_mini').on&&prefs.mini.at?.[1]===6") and await g.locator('#mini').is_hidden(); k = await g.evaluate(n); await g.evaluate("()=>fire('mini')"); assert await g.evaluate(n) == k
    await g.click('#cfg [data-tab=look] >> nth=0'); await g.locator('#cfg .seg button', has_text='Next to the clock').click(); assert await until(g, "()=>last('tray').hide&&prefs.shut==='tray'"); await g.locator('#cfg .phead .go').click(); return g
async def face(b):
    # your own picture: chosen from a file, made small and square, seen at once, sent when the program starts
    g = await page(b); await join(g); me = '#tiles .tile[data-id="1"]'
    await g.evaluate("()=>{window.paint=(w,h)=>{const c=document.createElement('canvas');c.width=w;c.height=h;const x=c.getContext('2d');x.fillStyle='#c33';x.fillRect(0,0,w,h);return c.toDataURL('image/png')}}")
    import base64; big = base64.b64decode((await g.evaluate("()=>paint(1600,900)")).split(',')[1])
    async def choose(data, name='a.png'):
        await ctx(g, me)
        async with g.expect_file_chooser() as f: await g.locator('#pop .text', has_text='picture').first.click()
        await (await f.value).set_files({'name': name, 'mimeType': 'image/png', 'buffer': data})
    await choose(b'no picture'); assert await until(g, "()=>$('#toasts').textContent.includes('could not be opened')") and await g.evaluate("()=>!prefs.face")
    await choose(big); assert await until(g, "()=>last('set_face')?.data?.startsWith('data:image/jpeg')") and await until(g, "()=>!!document.querySelector('#tiles .tile[data-id=\"1\"] .pic img')")
    assert await g.evaluate("async()=>{const i=await load(prefs.face);return [i.width,i.height,prefs.face.length<100000].join()}") == '256,256,true'
    await g.evaluate("()=>fire('face_sent',{ok:true})"); assert await until(g, "()=>$('#toasts').textContent.includes('see your picture')")
    # refused later, without a click: a line in the log
    await g.evaluate("()=>fire('face_sent',{ok:false,code:'Permissions'})"); assert await g.evaluate("()=>chats.get('server').at(-1).text.includes('did not take')")
    # somebody else's: only with the sum the server names, everywhere, also in what the overlay gets; gone with the sum
    await g.evaluate("()=>{const s=structuredClone(state);s.clients.find(c=>c.id===2).face='h';fire('state',s);fire('face',{uid:s.clients.find(c=>c.id===2).uid,hash:'old',data:paint(300,200)})}"); await g.wait_for_timeout(150); assert await g.locator('.tile[data-id="2"] .pic').count() == 0
    await g.evaluate("()=>{fire('face',{uid:peers.get(2).uid,hash:'h',data:'data:image/png;base64,AAAA'});fire('face',{uid:peers.get(2).uid,hash:'h',data:paint(300,200)});fire('chat',{kind:'channel',from:2,name:'A',text:'hi'})}"); assert await until(g, "()=>!!document.querySelector('.tile[data-id=\"2\"] .pic')")
    assert await g.locator('.who[data-id="2"] .pic').count() == 1 and await g.locator('#log .msg .pic').count() == 1 and await g.evaluate("()=>overView({...prefs.over,who:'all'}).people.some(p=>p.face?.startsWith('data:'))")
    # in its real size from the menu, not the small one of the cards
    await g.evaluate("()=>fire('face',{uid:peers.get(2).uid,hash:'h',data:paint(700,500)})"); await until(g, "()=>faces.get(peers.get(2).uid).full.length!==faces.get(peers.get(2).uid).url.length"); await ctx(g, '.who[data-id="2"]'); await g.locator('#pop .text', has_text='Show picture').click(); assert await until(g, "()=>$('#big').open&&$('#big img').naturalWidth===700"); await g.click('#big .text'); assert await g.evaluate("()=>!$('#big').open")
    await ctx(g, '.who[data-id="3"]'); assert await g.locator('#pop .text', has_text='Show picture').count() == 0; await g.evaluate("()=>$('#pop').hidePopover()")
    await g.evaluate("()=>{const s=structuredClone(state);s.clients.find(c=>c.id===2).face=null;fire('state',s)}"); assert await g.locator('.tile[data-id="2"] .pic').count() == 0 and await g.locator('.who[data-id="2"] .pic').count() == 0 and await g.locator('#log .msg .pic').count() == 0
    # a picture that is quicker than the state which names it; the chat keeps its place and what is selected
    await g.evaluate("()=>{for(let i=0;i<60;i++)fire('chat',{kind:'channel',from:i%2?2:3,name:i%2?'A':'B',text:'line '+i});$('#log').scrollTop=100;getSelection().selectAllChildren($('#log').children[5]);fire('face',{uid:peers.get(2).uid,hash:'n',data:paint(300,200)})}"); await until(g, "()=>faces.size===1")
    await g.evaluate("()=>{const s=structuredClone(state);s.clients.find(c=>c.id===2).face='n';fire('state',s);faceDraw()}"); assert await g.evaluate("()=>$('#log').scrollTop===100&&String(getSelection()).includes('line')&&!!document.querySelector('.tile[data-id=\"2\"] .pic')&&$('#log').querySelectorAll('.pic').length>20")
    # after a reconnect another person has the number: old lines stay with who wrote them
    await g.evaluate("()=>{const s=structuredClone(state),a=s.clients.find(c=>c.id===2),b=s.clients.find(c=>c.id===3);a.id=3;b.id=2;fire('state',s);drawn=null;drawChat()}"); assert await g.evaluate("()=>[...$('#log').querySelectorAll('.msg')].every(e=>!e.querySelector('.av')||!!e.querySelector('.pic')===(e.m.name==='A'))")
    # taken away in the settings: the letter is back and the server is told
    await g.evaluate("()=>openSettings()"); await g.locator('#cfg [data-tab=safe]').first.click(); await g.locator('.facebox button', has_text='Remove').click(); assert await until(g, "()=>last('set_face').data===''&&last('set_face').gone.some(s=>s.startsWith('sum'))&&!document.querySelector('.facebox .pic')") and await g.locator(me + ' .pic').count() == 0
    # the sum the server still names is not shown; one set with another client later is
    await g.evaluate("()=>{const s=structuredClone(state),m=s.clients.find(c=>c.id===1);m.face=prefs.faceGone[0];faces.set(m.uid,{hash:m.face,url:paint(9,9)});fire('state',s)}"); assert await g.locator(me + ' .pic').count() == 0
    await g.evaluate("()=>{const s=structuredClone(state),m=s.clients.find(c=>c.id===1);m.face='other';faces.set(m.uid,{hash:'other',url:paint(9,9)});fire('state',s)}"); assert await g.locator(me + ' .pic').count() == 1; return g
async def people(b):
    # somebody is kept under a name of the user's choice: seen everywhere, sent nowhere, found again on every server
    g = await page(b); await join(g); row = '.who[data-id="2"]'; uid = await g.evaluate("()=>peers.get(2).uid"); assert uid
    say = "t=>fire('chat',{kind:'channel',from:2,name:'Arman_x',text:t})"; await g.evaluate(say, 'before'); await g.click('#panels [data-panel=people]'); assert 'Nobody saved' in await g.inner_text('#pPeople')
    await ctx(g, row); await g.locator('#pop .text', has_text='Save to contacts').click(); assert await g.input_value('#dlg input') == 'Arman_x'; await g.fill('#dlg input', 'Little Bro'); await g.click('#dlg .go'); await until(g, "()=>prefs.people[peers.get(2).uid]?.name==='Little Bro'")
    assert 'Little Bro' in await g.inner_text(row) and 'Little Bro' in await g.inner_text('.tile[data-id="2"]') and 'Arman_x' in await g.inner_text('.pal.in small') and await g.evaluate("()=>!calls.some(c=>c[0]==='net'&&JSON.stringify(c).includes('Little'))")
    await g.evaluate(say, 'after'); await g.click('.pal > button >> nth=0'); assert await g.evaluate("()=>typeof tab==='number'&&body.dataset.panel==='chat'&&chatName(tab)==='Little Bro'"); await g.click('#chatTabs button >> nth=0')
    assert await g.locator('#log .msg header', has_text='Little Bro').count() > 0 and await g.locator('#log .msg header', has_text='Arman_x').count() == 0
    await g.evaluate("u=>{fire('people',{what:'moved',id:2,uid:u,name:'Arman_x',from:'1',channel:mine().channel,by:'Arman_x',byUid:u});fire('people',{what:'left',id:99,uid:'zz',name:'Zed',channel:mine().channel,why:'KickServer',by:'Arman_x',byUid:u})}", uid); l = await g.evaluate("()=>chats.get('server').slice(-2).map(m=>m.text)"); assert 'Little Bro' in l[0] and '(' not in l[0] and '(' in l[1] and 'Little Bro' in l[1], l
    # they rename themselves: the chosen name stays, theirs is known; the backend's list has only real names
    await g.evaluate("()=>{const s=structuredClone(demoState);s.clients.find(c=>c.id===2).name='Arman_new';delete s.clients.find(c=>c.id===2).real;fire('state',s)}"); await ctx(g, row); assert 'Arman_new' in await g.inner_text('#pop') and await g.inner_text('#pop h2') == 'Little Bro'; await g.evaluate("()=>$('#pop').hidePopover()")
    assert await g.evaluate("()=>JSON.stringify(prefs.people).includes('Arman_new')")
    # gone from the server: still in the list, with a menu
    await g.click('#panels [data-panel=people]'); await g.evaluate("()=>{const s=structuredClone(state);s.clients=s.clients.filter(c=>c.id!==2);fire('state',s)}"); assert 'Not on this server' in await g.inner_text('.pal') and await g.locator('.pal.in').count() == 0
    await g.click('.pal .more'); await g.locator('#pop .text', has_text='Change their name').click(); await g.fill('#dlg input', ''); await g.click('#dlg .go'); await until(g, "()=>$('.pal b').textContent==='Arman_new'")
    await g.click('.pal .more'); await g.locator('#pop .text', has_text='Remove from contacts').click(); assert await g.locator('.pal').count() == 0 and await g.evaluate("()=>!Object.keys(prefs.people).length")
    # the open list follows the language and new pictures, keeps one name for somebody who is here twice, and is empty between servers
    await g.evaluate("()=>{prefs.people[peers.get(3).uid]={name:'',was:peers.get(3).real};renamed()}"); await g.evaluate("()=>setLang('fa')"); assert 'مخاطبین' in await g.inner_text('#pPeople h2'); await g.evaluate("()=>setLang('en')")
    await g.evaluate("()=>{const c=document.createElement('canvas');c.width=c.height=9;c.getContext('2d').fillRect(0,0,9,9);const s=structuredClone(state),p=s.clients.find(c=>c.id===3);p.face='q';fire('state',s);fire('face',{uid:p.uid,hash:'q',data:c.toDataURL()})}"); assert await until(g, "()=>!!document.querySelector('.pal .pic')")
    n = await g.evaluate("()=>{const s=structuredClone(state),p=s.clients.find(c=>c.id===3),was=prefs.people[p.uid].was;s.clients.push({...p,id:88,name:was+'1',real:undefined,shown:undefined});fire('state',structuredClone(s));const n=calls.length;for(let i=0;i<4;i++)fire('state',structuredClone(s));return [prefs.people[p.uid].was===was,$('.pal b').textContent===was]}"); assert n == [True, True]
    await g.evaluate("()=>{const s=state;fire('status',{state:'off',code:'KickServer',by:'X',byUid:'zz'});window.back=s}"); assert await g.locator('.pal').count() == 0; await g.evaluate("()=>{prefs.people={};fire('status',{state:'on'});fire('state',structuredClone(demoState))}")
    # not for yourself; the bot has its picture and stays the bot
    await ctx(g, '.who.me'); assert await g.locator('#pop .text', has_text='contacts').count() == 0; await g.evaluate("()=>$('#pop').hidePopover()")
    await g.evaluate("()=>{const s=structuredClone(state);s.clients.find(c=>c.id===5).bot=true;fire('state',s)}"); assert await g.locator('.who[data-id="5"] img[src="bot.svg"]').count() == 1
    # a closed file port is said as such
    await g.evaluate("()=>{facing=true;fire('face_sent',{ok:false,code:'port'})}"); assert await until(g, "()=>$('#toasts').textContent.includes('30033')"); return g
async def studio(b):
    # the studio voice is off until switched on
    g = await page(b); await join(g); await g.click('#cfgBtn'); sw = g.locator('#cfg .f', has_text='Studio voice').locator('input'); assert not await sw.is_checked(); await sw.click(); assert await g.evaluate("()=>prefs.audio.studio===true&&last('set_audio').cfg.studio===true"); await g.screenshot(path='/tmp/shots/studio.png'); return g
async def check(b):
    # one click: silence, talking, the level in Windows put right and heard again, then the settings; with the way back and both sounds to compare
    g = await page(b); await join(g); await g.click('#cfgBtn'); c = g.locator('#check'); go = c.locator('.acts button').first; n = lambda k: g.evaluate("k=>calls.filter(c=>c[0]===k).length", k); has = lambda *w: until(g, "()=>[%s].every(w=>$('#check').innerText.includes(w))" % ','.join(repr(x) for x in w))
    async def run(mics, tune=None): await g.evaluate("([m,t])=>{demoMics=m;demoTune=t}", [mics, tune]); await go.click(); assert await until(g, "()=>!$('#check .acts button').disabled&&!$('#check .res b')")
    await g.evaluate("()=>{setAudio({noise:'normal',mode:'open',threshold:-30,echo:false})}")
    loud = {'id': 'lap', 'state': 'loud', 'peak': 3, 'can': True}; ok = {'id': 'lap', 'state': 'ok', 'peak': -9, 'inside': True, 'effects': True, 'better': {'id': 'h', 'name': 'Headset Microphone (Realtek)'}}
    await run([loud, ok], {'noise': 'strong', 'mode': 'voice', 'threshold': -61, 'was': .22, 'lost': .01}); assert await n('mic_check') == 2 and await n('mic_quiet') == 2 and await n('mic_fix') == 1
    assert await has('turned down in Windows', '22% of what you said', 'Noise removal: strong', 'Opens: when I talk', 'Echo removal is on', 'Studio voice is on', 'Headset Microphone (Realtek) is connected', 'Audio enhancements'), await c.inner_text(); await g.screenshot(path='/tmp/shots/check.png')
    assert await g.evaluate("()=>{const a=last('set_audio').cfg,f=calls.filter(c=>c[0]==='mic_check').map(c=>c[1].first);return a.noise==='strong'&&a.mode==='voice'&&a.threshold===-61&&a.echo&&a.studio&&f[0]&&!f[1]&&$('#cfg [type=range][max=\"-5\"]').value==='-61'}")
    await c.get_by_text('Before', exact=True).click(); await c.get_by_text('After', exact=True).click(); assert await g.evaluate("()=>calls.filter(c=>c[0]==='mic_play').map(c=>c[1].now).join()==='false,true'")
    await g.evaluate("()=>{$('#cfg').close();openSettings()}"); await c.get_by_text('Undo').click(); assert await has('Back to what it was') and await n('mic_undo') == 1 and await c.get_by_text('Undo').is_hidden()
    assert await g.evaluate("()=>{const a=prefs.audio;return a.noise==='normal'&&a.mode==='open'&&a.threshold===-30&&!a.echo&&!a.studio}")
    # nobody talked, or Windows refuses: nothing is changed
    k = await n('set_audio'); await run([{'state': 'none', 'peak': -40}]); assert await has('Did not hear you talk') and await n('set_audio') == k
    await g.evaluate("()=>{noFix=true}"); await run([{'id': 'lap', 'state': 'muted', 'can': True}]); assert await has('did not allow') and await n('set_audio') == k
    # gone elsewhere meanwhile: no change behind the back of the user
    await g.evaluate("()=>{demoMics=[{id:'lap',state:'ok'}]}"); await go.click(); await g.evaluate("()=>$('#cfg').close()"); await g.wait_for_timeout(300); assert await n('set_audio') == k
    await g.evaluate("()=>{noFix=false;openSettings()}"); await g.wait_for_timeout(100); await run([{'id': 'lap', 'state': 'ok'}], 0); assert await has('talked during the silence') and await n('set_audio') == k
    # a second run does not forget how it was before the first
    for q in (1, 2): await run([{'id': 'lap', 'state': 'ok'}], {'noise': 'strong', 'mode': 'voice', 'threshold': -61, 'was': 0, 'lost': 0})
    await c.get_by_text('Undo').click(); assert await until(g, "()=>{const a=prefs.audio;return a.noise==='normal'&&a.mode==='open'&&a.threshold===-30&&!a.echo&&!a.studio}"); await g.evaluate("()=>$('#cfg').close()")
    # from the strip it starts by itself
    x = await n('mic_quiet'); await g.evaluate("()=>{noFix=false;demoTune=null;fire('mic',{db:-5,tx:true,inOk:true,outOk:true,who:3,hot:true})}"); await g.locator('#micText button').click(); assert await until(g, f"()=>$('#cfg').open&&calls.filter(c=>c[0]==='mic_quiet').length==={x}+1"); assert await until(g, "()=>!$('#check .acts button').disabled"); return g
async def bright(b):
    # a dull voice: switched for one person, kept for the next visit, never offered for a bot or yourself
    g = await page(b); await join(g); sw = g.locator('#pop label', has_text='Clear up their voice').locator('input'); await ctx(g, '.who[data-id="2"]'); assert not await sw.is_checked(); await sw.click()
    assert await g.evaluate("()=>JSON.stringify(net_())==='{\"op\":\"bright\",\"id\":2,\"on\":true}'&&prefs.bright[peers.get(2).uid]===true"); await g.evaluate("()=>$('#pop').hidePopover()")
    n = await g.evaluate("()=>{const s=structuredClone(demoState),q=()=>calls.filter(c=>c[0]==='net'&&c[1].cmd.op==='bright').length,a=q();fire('state',structuredClone(s));const b=q();s.clients.find(c=>c.id===2).id=66;fire('state',s);return [b-a,q()-b,net_().id]}"); assert n[:2] == [0, 1], n
    await ctx(g, '.who[data-id="66"]'); assert await sw.is_checked(); await sw.click(); assert await g.evaluate("()=>!Object.keys(prefs.bright).length&&net_().on===false"); await g.evaluate("()=>$('#pop').hidePopover()")
    await ctx(g, '.who.me'); assert await sw.count() == 0; return g
async def start(b):
    # the start page stands still from the first moment it is seen; a new list of supporters of the same shape is drawn in place, another shape waits
    c = await b.new_context(viewport={'width': 1120, 'height': 720}); g = await c.new_page(); g.errs = []; g.on('pageerror', lambda e: g.errs.append(str(e)))
    async def slow(r): await asyncio.sleep(.1); await r.continue_()
    await g.route('**/*.woff2', slow); await g.add_init_script("window.sh=[];new PerformanceObserver(l=>{for(const e of l.getEntries())sh.push(e.value)}).observe({type:'layout-shift',buffered:true});window.fans={goal:{title:'Server',title_fa:'',raised:3,target:10},people:[{name:'Ali',amount:5}]};window.demoPrefs={guided:true,toured:true,led:true,lang:'fa',theme:'artech',servers:[{address:'a',nickname:'S',title:'Demo',icon:'data:,x'},{address:'a',nickname:'T'}]}")
    await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html'); await g.wait_for_timeout(700)
    assert await g.evaluate("()=>document.body.classList.contains('on')&&sh.reduce((a,b)=>a+b,0)<.001&&!$('#support .goal')&&prefs.support.goal.raised===3"), await g.evaluate("()=>sh")
    await g.evaluate("()=>{drawSupport();const g=prefs.support.goal;prefs.support={people:prefs.support.people,goal:{target:g.target,raised:g.raised,title_fa:'',title:g.title}};window.box=$('#support').firstChild;return lookForSupport()}"); assert await g.evaluate("()=>box===$('#support').firstChild"), 'drawn again for nothing'
    # an icon that was taken away goes from every entry of that server
    await g.evaluate("()=>{prefs.servers[1].icon='data:,y';fire('icon',{address:'a',data:null})}"); assert await g.evaluate("()=>prefs.servers.every(s=>!s.icon)&&!$('img.badge')"); return g
async def friends(b):
    # contacts who come online: from the start page without connecting, and on the server
    g = await b.new_page(); g.errs = []; g.on('pageerror', lambda e: g.errs.append(str(e)))
    await g.add_init_script("""window.demoPrefs={guided:true,toured:true,led:true,lang:'en',theme:'panel',people:{u1:{name:'Bro',was:'x'}},servers:[{address:'a',nickname:'S',title:'Night LAN'},{address:'b',nickname:'S'},{address:'c',nickname:'S'}]};
      window.demoOn={a:[{name:'Zed',uid:'u9',channel:'Lobby'}],c:[]}""")
    await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html'); s = lambda i: g.inner_text(f'.srv small >> nth={i}')
    await until(g, "()=>online.size===3"); assert '1 online: ' in await s(0) and 'Zed' in await s(0) and await s(1) == 'S' and await s(2) == 'Empty right now' and await g.get_attribute('.srv small >> nth=0', 'title') == 'Zed · Lobby'
    # one more comes; a server that refused is left alone
    n = "a=>calls.filter(c=>c[0]==='who_is_on'&&c[1].address===a).length"; await g.evaluate("()=>{demoOn.a.push({name:'Real',uid:'u1',channel:null});for(const o of online.values())if(o.list)o.again=0;return lookAround()}")
    assert 'Bro' in (await s(0)).split(',')[0] and 'Real' not in await s(0) and 'Bro' in await g.inner_text('#toasts') and await g.evaluate(n, 'a') == 2 and await g.evaluate(n, 'b') == 1
    # a fault of the network is no refusal: asked again sooner, and who was there before is still known
    await g.evaluate("()=>{window.keepA=demoOn.a;delete demoOn.a;window.demoWhy='later';online.get('a').again=0;return lookAround()}"); assert await s(0) == 'S' and await g.evaluate("()=>online.get('a').again-Date.now()<6*60000&&online.get('b').again-Date.now()>20*60000")
    await g.evaluate("()=>{$('#toasts').replaceChildren();demoOn.a=keepA;online.get('a').again=0;return lookAround()}"); assert await g.locator('.toast').count() == 0 and 'Bro' in await s(0); n = "a=>calls.filter(c=>c[0]==='who_is_on'&&c[1].address===a).length-2"
    await g.evaluate("()=>{prefs.look=false;for(const o of online.values())o.again=0;return lookAround()}"); assert await g.evaluate(n, 'a') == 2
    # connected: nobody is asked; a contact on the server is told once, a stranger in another channel not
    await g.evaluate("()=>{prefs.look=true}"); await join(g); await g.evaluate("()=>lookAround()"); assert await g.evaluate(n, 'a') == 2
    await g.evaluate("()=>{$('#toasts').replaceChildren();prefs.people[peers.get(2).uid]={name:'Lil',was:'Arman_x'};const c=peers.get(2);for(const [id,uid] of [[2,c.uid],[99,'zz']])fire('people',{what:'joined',id,uid,name:'Arman_x',channel:c.channel})}")
    await until(g, "()=>$('#toasts').textContent.includes('Lil is online')"); assert await g.evaluate("()=>$('#toasts').children.length") == 1; return g
async def whisper(b):
    g = await page(b); await join(g); row = '.who[data-id="2"]'; await g.evaluate("()=>{prefs.keys.whisper=null;fire('hotkey','whisper')}"); assert 'Nobody to whisper' in await g.inner_text('#toasts')
    await ctx(g, row); await g.locator('#pop .row', has_text='Whisper').locator('input').click(); await until(g, "()=>last('whisper_to')?.ids.join()==='2'"); assert 'Without it everybody hears you' in await g.inner_text('#pop .how'); await g.click('#pop .how .key'); await g.keyboard.press('F8'); await until(g, "()=>prefs.keys.whisper?.name==='F8'&&$('#pop .how .key').textContent==='F8'"); await g.evaluate("()=>$('#pop').hidePopover()")
    # they reconnect under another number; nobody is left when they are gone
    await g.evaluate("()=>{const s=structuredClone(demoState);s.clients.find(c=>c.id===2).id=66;fire('state',s)}"); await until(g, "()=>last('whisper_to').ids.join()==='66'")
    await g.evaluate("()=>{const s=structuredClone(demoState);s.clients=s.clients.filter(c=>c.id!==2);fire('state',s)}"); await until(g, "()=>last('whisper_to').ids.length===0"); await g.evaluate("()=>fire('state',demoState)"); await g.wait_for_timeout(400)
    await g.evaluate("()=>{$('#toasts').replaceChildren();fire('whispers',[2]);window.saw=[$('#toasts').textContent,[...document.querySelectorAll('.tile[data-id=\"2\"]')].at(-1).textContent]}"); w = await g.evaluate('()=>saw'); assert 'is whispering' in w[0] and 'Whispering to you' in w[1], w; await g.evaluate("()=>{fire('whispers',[]);fire('whispers',[2]);fire('whispers',[]);window.saw=$('#toasts').children.length}")
    assert await g.evaluate('()=>saw') <= 1 and 'Whispering to you' not in await g.locator('.tile[data-id="2"]').last.inner_html()
    # the last words once more
    await g.evaluate("()=>{$('#toasts').replaceChildren();fire('hotkey','again')}"); await until(g, "()=>calls.some(c=>c[0]==='again')"); assert await g.locator('.toast').count() == 0
    await g.evaluate("()=>{demoAgain=false;fire('hotkey','again')}"); await until(g, "()=>$('#toasts').textContent.includes('Nobody has said')"); return g
async def vote(b):
    g = await page(b); await join(g); say = "([f,t])=>{const c=peers.get(f);fire('chat',{kind:'channel',from:f,uid:c.uid,name:c.name,text:t,mine:f===state.me})}"
    await g.click('#more'); await g.locator('#pop .text', has_text='Vote').click(); await g.fill('#dlg input >> nth=0', 'What now?'); await g.fill('.votes input >> nth=0', 'CS'); await g.fill('.votes input >> nth=1', 'Dota'); await g.click('#dlg .text >> nth=0'); await g.fill('.votes input >> nth=2', 'Sleep'); await g.click('#dlg .go')
    t = await g.evaluate("()=>net_().text"); assert t == '\U0001F4CA What now?\n1) CS\n2) Dota\n3) Sleep'
    await g.evaluate(say, [await g.evaluate("()=>state.me"), t]); assert await g.locator('.vote button:not(.text)').count() == 3; n = await g.locator('#log .msg').count()
    for f, x in ((2, '1'), (3, '۲'), (2, '3'), (3, '9')): await g.evaluate(say, [f, x])
    # one vote each, the last one counts; a number that is no option is a message
    assert await g.evaluate("()=>[...document.querySelectorAll('.vote em')].map(e=>e.textContent).join()") == '0,1,1' and await g.locator('#log .msg').count() == n + 1
    await g.click('.vote button >> nth=1'); await until(g, "()=>net_().op==='say'&&net_().text==='2'"); await g.locator('.vote .text').click(); await until(g, "()=>net_().text.includes('CS: 0')"); end = await g.evaluate("()=>net_().text")
    await g.evaluate(say, [3, end]); assert 'over' not in await g.inner_text('.vote'); await g.evaluate(say, [await g.evaluate("()=>state.me"), end]); assert 'over' in await g.inner_text('.vote') and await g.locator('.vote button').first.is_disabled()
    # while one runs, a second one by somebody else is only a message
    await g.evaluate(say, [2, t]); await g.evaluate(say, [3, t]); assert await g.locator('.vote').count() == 2 and await g.evaluate("()=>vote.by===peers.get(2).uid"); await g.evaluate("()=>startVote()"); assert not await g.evaluate("()=>$('#dlg').open"); await g.evaluate("()=>endVote()")
    m = await g.locator('#log .msg').count(); await g.evaluate(say, [2, '1']); assert await g.locator('#log .msg').count() == m + 1; return g
async def teams(b):
    g = await page(b); await join(g); here = await g.evaluate("()=>mine().channel"); await g.click('#more'); await g.locator('#pop .text', has_text='Teams').click()
    n = await g.evaluate("()=>state.clients.filter(c=>c.channel===mine().channel&&!isBot(c)&&!c.bot).length"); sizes = "()=>[...document.querySelectorAll('.teams section')].map(s=>s.querySelectorAll('button').length)"; a = await g.evaluate(sizes); assert sum(a) == n and 0 <= a[0] - a[1] <= 1
    await g.click('.teams section:nth-child(2) button >> nth=0'); z = await g.evaluate(sizes); assert z[1] == a[1] - 1 and z[2] == a[2] + 1; await g.click('.teams section:nth-child(3) button >> nth=0'); await g.click('#dlg .acts .text >> nth=0')
    to = await g.input_value('.teams select >> nth=1'); assert to != here and await g.input_value('.teams select >> nth=0') == here; size = (await g.evaluate(sizes))[1]; await g.evaluate("()=>{calls.length=0}"); await g.click('#dlg .go')
    await until(g, "n=>calls.filter(c=>c[0]==='net'&&['move','join'].includes(c[1].cmd.op)).length===n", size); assert await g.evaluate("to=>calls.filter(c=>c[1]?.cmd?.channel).every(c=>String(c[1].cmd.channel)===to)&&calls.some(c=>c[1]?.cmd?.text?.includes('Team 1'))", to)
    await g.wait_for_timeout(400); await g.evaluate("to=>{const s=structuredClone(demoState);const c=s.clients.find(c=>home.uids.includes(c.uid)&&c.id!==s.me);window.gone=c.id;c.channel=to;fire('state',s);calls.length=0;teams()}", to); await g.locator('#dlg .text', has_text='Bring everybody back').click(); await until(g, "h=>{const n=net_();return n.op==='move'&&n.id===gone&&String(n.channel)===h}", here)
    # refused twice: nobody else is tried, but the user still goes; a locked room asks first
    ids = await g.evaluate("()=>{fire('state',demoState);$('#toasts').replaceChildren();calls.length=0;const l=state.clients.filter(c=>c.channel===mine().channel).map(c=>[c,'NEW']);const ch=state.channels.find(c=>c.id!==mine().channel&&!c.locked).id;l.forEach(x=>x[1]=ch);window.ran=moveAll(l,{});return l.length}")
    for k in (1, 2): await until(g, "k=>calls.filter(c=>c[0]==='net').length===k", k); await g.evaluate("()=>fire('error',{code:'PermissionsClientInsufficient'})")
    await g.evaluate('()=>ran'); assert ids > 3 and await g.evaluate("()=>calls.filter(c=>c[0]==='net').map(c=>c[1].cmd.op).join()") == 'move,move,join' and await g.locator('.toast').count() == 1
    assert await g.evaluate("()=>{passes([[peers.get(2),state.channels.find(c=>c.locked).id]]).then(p=>window.got=p);return true}"); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go'); await until(g, "()=>Object.values(got)[0]==='pw'")
    # the same from the window itself
    await g.evaluate("()=>{home=null;teams()}"); lock = await g.evaluate("()=>state.channels.find(c=>c.locked).id"); await g.select_option('.teams select >> nth=1', lock); await g.evaluate('()=>{calls.length=0}'); await g.click('#dlg .go'); await g.wait_for_selector('#dlg input[type=password]'); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go')
    await until(g, "h=>calls.some(c=>c[0]==='net'&&String(c[1].cmd.channel)===h&&c[1].cmd.password==='pw')", lock); assert await g.evaluate("()=>!$('#dlg').classList.contains('own')"); return g
async def fits(b):
    # nothing in the settings sticks out of its button or its box, in both languages, also in a small window
    async def one(lang):
        g = await page(b, lang, 'artech'); await join(g); await g.click('#cfgBtn'); await g.wait_for_selector('#cfg[open]'); bad = []
        for w in (1120, 900):
            await g.set_viewport_size({'width': w, 'height': 720})
            for t in await g.evaluate("()=>[...document.querySelectorAll('#cfg [data-tab]')].map(e=>e.dataset.tab)"):
                await g.evaluate("t=>document.querySelector(`#cfg [data-tab=${t}]`).click()", t)
                for i in range(await g.evaluate("()=>Math.max(1,...[...document.querySelectorAll('#cfg .seg')].map(s=>s.children.length))")):
                    # every choice once as the chosen one: it is wider then
                    bad += [(lang, w, t, x) for x in await g.evaluate("""i=>{const o=[];for(const s of document.querySelectorAll('#cfg .seg'))[...s.children].forEach((e,k)=>e.ariaPressed=String(k===i%s.children.length));for(const a of document.getAnimations())a.finish();
                      for(const e of document.querySelectorAll('#cfg fieldset :is(button,select,.seg)')){if(!e.offsetParent)continue;const b=e.getBoundingClientRect(),p=e.closest('fieldset').getBoundingClientRect(),r=document.createRange();r.selectNodeContents(e);const c=r.getBoundingClientRect();if(e.tagName==='BUTTON'&&(c.right>b.right+1||c.left<b.left-1)||b.right>p.right+1||b.left<p.left-1)o.push(e.textContent.slice(0,40))}return o}""", i)]
        assert not bad, bad; return g
    await one('fa'); return await one('en')
async def news(b):
    # the list of what is new: the same in the app and in CHANGELOG.md. It never opens by itself: after an update its button is green and counts the lines since the old version, on a new install it is not
    g = await page(b); nb = '#newsBtn'; assert await g.inner_text(nb) == 'What’s new' and await g.evaluate("()=>!$('#dlg').open"); await g.evaluate("()=>{prefs.news='0.11.0';newsOf=null;drawUpdate()}"); n = await g.evaluate("()=>NEWS.filter(([v])=>['0.12.0','0.13.0'].includes(v)).flatMap(x=>x[1]).length"); assert n > 2 and (await g.inner_text(nb)).split() == ['What’s', 'new', str(n)] and await g.evaluate("()=>getComputedStyle($('#newsBtn')).backgroundColor") == 'rgb(0, 196, 154)'; await g.click(nb)
    assert await g.locator('.news .fresh').count() == 2 and await g.evaluate("()=>{const l=prefs.news;prefs.news='0.14.0';const older=unread();prefs.news='0.12.0';const v=version;version='0.13.5';const none=unread();version=v;prefs.news=l;return !older&&none}")
    assert await g.inner_text(nb) == 'What’s new' and await g.evaluate("()=>prefs.news==='0.13.0'&&$('#dlg').open&&newsOf.map(n=>n[0]).join()==='0.13.0,0.12.0'") and 'Profile pictures' in await g.inner_text('.news'); await g.locator('#dlg .acts button', has_text='Close').click(); assert await g.evaluate("()=>!$('#dlg').open")
    o = await b.new_page(); await o.add_init_script('window.demoPrefs={"guided":true,"toured":true,"led":true,"lang":"en","theme":"panel","news":"0.12.0"}'); await o.add_init_script(path=str(R/'test/mock.js')); await o.goto(f'file://{R}/ui/index.html'); await until(o, "()=>$('#newsBtn').classList.contains('new')"); await o.wait_for_timeout(500); assert await o.evaluate("()=>!$('#dlg').open&&prefs.news==='0.12.0'"); await o.close()
    import json, re; t = (R/'CHANGELOG.md').read_text(); ours = [[m[1], re.findall(r'^- (.*)', m[2], re.M)] for m in re.finditer(r'^## (\S+)\n([\s\S]*?)(?=^## |\Z)', t, re.M)]; assert await g.evaluate("()=>NEWS.map(([v,l])=>[v,l.map(tr)])") == ours and ours[0][0] == json.loads((R/'src-tauri/tauri.conf.json').read_text())['version']
    n = await b.new_page(); await n.add_init_script(path=str(R/'test/mock.js')); await n.goto(f'file://{R}/ui/index.html'); await until(n, "()=>prefs&&prefs.led"); assert await n.evaluate("()=>!$('#newsBtn').classList.contains('new')&&!$('#dlg').open"); await n.close()
    # who is muted or deaf stands beside the name; reasons of a server in plain words
    await join(g); k = lambda i: g.locator(f'.who[data-id="{i}"] .shut svg').count(); assert [await k(i) for i in (2, 3, 11)] == [0, 1, 2] and await g.get_attribute('.who[data-id="11"] .shut', 'title') == "Mic off, Can't hear"
    assert 'already connected' in await g.evaluate("()=>errText({code:'ClientTooManyClonesConnected',detail:'x'})"); return g
async def show(b):
    # "show me": everything the app can do has a guide. Every line of the news has one too, but for repairs; every step points at something that is there, can be clicked on, and is above everything
    g = await page(b); plain = ['People stand under the name of their channel', 'The Artech theme is tidier and easier to read', 'What’s new no longer opens by itself: its button turns green and says how many', 'A safer app', 'Servers that ask for a high security level work too', 'A message that could not be sent comes back into the field', 'A short network gap no longer throws you off the server', 'Tidier settings in a small window', 'Clearer messages when a server refuses you']
    assert await g.evaluate("()=>NEWS.flatMap(n=>n[1]).filter(l=>!showOf(l)).map(tr)") == plain and await g.evaluate("()=>{const all=NEWS.flatMap(n=>n[1]);return IDS.flatMap(k=>GUIDES[k].of||[]).filter((l,i,a)=>!all.includes(l)||a.indexOf(l)!==i)}") == []
    go = "#tip .go"; ready = "()=>walking&&!walking.busy&&!$('#coach').hidden"; over = "()=>!walking&&$('#coach').hidden&&$('#pop').popover==='auto'"; wrong = []
    # without a server: what needs none is shown, the rest waits for one
    await g.click('#newsBtn'); await g.locator('#dlg .seg button').nth(1).click(); assert await g.locator('.news li').count() == await g.evaluate("()=>IDS.length") > 40; await g.locator('.news li', has_text='Profile picture').locator('button').click(); await until(g, ready); await g.click(go); await until(g, over)
    assert await g.evaluate("()=>$('#cfg').open&&prefs.seen.join()==='face'"); await g.evaluate("()=>$('#cfg').close()")
    async def through(lang, w, ids):
        await g.set_viewport_size({'width': w, 'height': 720 if w > 1000 else 500}); await g.evaluate("([l,k])=>{setLang(l);showMe(k)}", [lang, ids]); n = await g.evaluate("()=>walking.steps.length")
        for i in range(n):
            await until(g, "i=>walking&&walking.i===i&&!walking.busy&&!$('#coach').hidden", i)
            bad = await g.evaluate("""()=>{const t=$('#tip').getBoundingClientRect(),b=$('#tip .go'),r=b.getBoundingClientRect(),h=walking.at()?.getBoundingClientRect();
              return [$('#hole').classList.contains('none')&&'nothing there',document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)!==b&&'covered',(t.left<0||t.top<0||t.right>innerWidth||t.bottom>innerHeight)&&'outside',
                h&&h.width<innerWidth*.4&&h.height<innerHeight*.4&&t.left<h.right&&t.right>h.left&&t.top<h.bottom&&t.bottom>h.top&&'over the thing',h&&(h.bottom<5||h.top>innerHeight-10)&&'not in sight',walking.at()?.getAttribute('role')==='tab'&&'a tab'].filter(Boolean)}""")
            if bad: wrong.append((lang, w, i, await g.inner_text('#tip h2'), bad))
            await g.evaluate("()=>stepOn(1)")
        await until(g, over); await g.evaluate("()=>{$('#cfg').close();$('#dlg').close()}")
    offline = await g.evaluate("()=>IDS.filter(k=>!GUIDES[k].on)")
    for lang in ('en', 'fa'):
        for w in (1120, 720): await through(lang, w, offline)
    await g.set_viewport_size({'width': 1120, 'height': 720}); await g.evaluate("()=>{setLang('en');prefs.seen=['face'];showNews('all')}"); assert await g.inner_text('#dlg .go') == 'Show me the rest'; await g.evaluate("()=>$('#dlg').close()")
    await g.evaluate("()=>showMe(['blame','keys'])"); await until(g, ready); await g.keyboard.press('Escape'); await until(g, over); assert await g.evaluate("()=>showNext===null"); await g.evaluate("()=>$('#cfg').close()")
    await g.evaluate("()=>showMe(['blame','keys'])"); await until(g, ready); assert await g.evaluate("()=>walking.steps.length===1&&showNext.join()==='blame'"); await g.click(go); await until(g, over); await g.evaluate("()=>$('#cfg').close()")
    await join(g); await g.evaluate("()=>fire('net',{ping:40,loss:0})"); await until(g, ready); assert '1 of 3' in await g.inner_text('#tip'); await g.keyboard.press('Tab'); await g.keyboard.press('Tab'); assert await g.evaluate("()=>document.activeElement.matches('#tip .go')"); await g.keyboard.press('Escape'); await until(g, over)
    assert await g.evaluate("()=>showNext===null&&!prefs.seen.includes('blame')")
    online = await g.evaluate("()=>IDS.filter(k=>!GUIDES[k].off)")
    for lang in ('en', 'fa'):
        for w in (1120, 720): await through(lang, w, online)
    assert not wrong, wrong; assert await g.evaluate("()=>IDS.every(k=>GUIDES[k].off||prefs.seen.includes(k))"); await g.evaluate("()=>{prefs.seen=[...IDS]}")
    # the right group in English too; a vote of somebody else does not swallow the guide; the channel chat comes forward; the light follows; enough is enough
    await g.set_viewport_size({'width': 1120, 'height': 720}); await g.evaluate("()=>{setLang('en');showMe(['clean'])}"); await until(g, ready); assert await g.evaluate("()=>walking.at().querySelector('h3').textContent==='Clean up'"); await g.evaluate("()=>{enough();$('#cfg').close()}")
    await g.evaluate("()=>{vote={q:'x',opts:['a','b'],by:'z',mine:false,votes:new Map(),over:false};openChat(2);showMe(['vote','teams'])}"); await until(g, ready); assert await g.evaluate("()=>tab==='channel'&&!$('#more').hidden"); await g.evaluate("()=>stepOn(1)"); await until(g, ready); assert await g.evaluate("()=>$('#tip').offsetWidth>200&&$('#coach').parentNode===document.body"); await g.keyboard.press('Escape'); await g.evaluate("()=>{vote=null}")
    near = "()=>{const h=$('#hole').getBoundingClientRect(),r=walking.at().getBoundingClientRect();return Math.abs(h.top+6-r.top)<2&&Math.abs(h.left+6-r.left)<2}"
    await g.evaluate("()=>{panel('chat',true);panel('chat');}"); await g.wait_for_timeout(600); await g.evaluate("()=>showMe(['shots'])"); await until(g, ready); await g.wait_for_timeout(1000); assert await g.evaluate(near), 'the light stayed behind the panel'; await g.keyboard.press('Escape')
    await g.evaluate("()=>showMe(['drag'])"); await until(g, ready); await g.evaluate("()=>{const c=demoState.clients;fire('state',{...demoState,clients:[...c,{...c[1],id:90,uid:'n1',name:'New1',channel:'1'},{...c[1],id:91,uid:'n2',name:'New2',channel:'1'}]})}"); await g.wait_for_timeout(600); assert await g.evaluate(near), 'the light stayed'; await g.keyboard.press('Escape')
    # nobody there: the words stand alone in the middle. Leaving the server ends it
    await g.set_viewport_size({'width': 1120, 'height': 720}); await g.evaluate("()=>{setLang('en');state.clients=state.clients.filter(c=>c.id===state.me);showMe(['bright'])}"); await until(g, ready); assert await g.evaluate("()=>$('#hole').classList.contains('none')")
    await g.evaluate("()=>wipe()"); assert await g.evaluate(over)
    # connected while the first ones are shown: the rest follows; in the small window nothing starts until it is big again
    o = await page(b); await o.evaluate("()=>showMe(['blame','keys'])"); await until(o, ready); await o.evaluate("()=>join(prefs.servers[0])"); await until(o, "()=>!!state"); await o.wait_for_timeout(700); await o.evaluate("()=>stepOn(1)"); await until(o, "()=>walking?.steps.length===3&&!showNext"); await o.keyboard.press('Escape'); assert not o.errs, o.errs
    await o.evaluate("()=>{setMini(true);showNext=['blame'];arrived()}"); assert await o.evaluate("()=>!walking"); await o.evaluate("()=>setMini(false)"); await until(o, "()=>walking?.steps.length===3"); await o.close()
    # the settings lead to the whole list, and from there to the first steps
    await g.evaluate("()=>openSettings()"); await g.locator('#cfg .phead .text', has_text='Guide').click(); assert await g.locator('.news li').count() == len(set(offline + online)); assert await g.inner_text('#dlg .go') == 'Show me all of it again'; await g.click('#dlg .first'); await until(g, "()=>$('#guide').open"); return g
async def default(b):
    # a new install and settings from before 0.9 open in Artech; a theme somebody picked stays
    async def theme(prefs):
        g = await b.new_page(); await g.add_init_script(f'window.demoPrefs={prefs}'); await g.add_init_script(path=str(R/'test/mock.js')); await g.goto(f'file://{R}/ui/index.html'); await until(g, "()=>prefs&&prefs.led"); t = await g.evaluate("()=>document.documentElement.dataset.theme"); await g.close(); return t
    assert [await theme(x) for x in ('{}', '{"theme":"old","lang":"en"}', '{"led":true,"theme":"panel"}', '{"led":true,"theme":"gone"}')] == ['artech', 'artech', 'panel', 'artech']; return await page(b)
async def blame(b):
    # a broken voice says whose fault it is: on the card, in the list, in the menu, and in the bar when it is our own voice
    g = await page(b); await join(g); await g.evaluate("()=>{fire('net',{ping:40,loss:0});fire('line',{who:[[2,'them',15],[3,'me',10]],up:0})}")
    t = lambda i: g.evaluate("i=>cells.get(i).querySelector('.st').textContent", i); assert 'Their connection' in await t(2) and 'Your connection' in await t(3) and await g.locator('.who .weak').count() == 2 and 'weak' not in await g.inner_text('#net')
    await ctx(g, '.who[data-id="2"]'); assert '15%' in await g.inner_text('#pop p.weak'); await g.evaluate("()=>{$('#pop').hidePopover();fire('line',{who:[],up:10})}"); assert 'your connection is weak' in await g.inner_text('#net') and await g.locator('.who .weak').count() == 0
    return g
PIX = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='
async def repairs(b):
    """What a review of 0.19.0 found."""
    g = await page(b); await join(g)
    # a key that is being chosen is given up with a click beside it
    await ctx(g, '.who[data-id="2"]'); await g.evaluate("()=>{const r=[...document.querySelectorAll('#pop .row')].find(r=>r.nextElementSibling?.matches('.how'));r.querySelector('input').click()}"); await g.locator('#pop .how .key').click(); assert await g.evaluate("()=>last('set_keys').keys.length") == 0
    await g.click('#sayIn'); await g.keyboard.type('salam'); assert await g.input_value('#sayIn') == 'salam' and not await g.evaluate("()=>prefs.keys.whisper") ; assert await g.evaluate("()=>calls.filter(c=>c[0]==='set_keys').length") >= 2
    await g.fill('#sayIn', ''); await g.evaluate("()=>{$('#pop').matches(':popover-open')&&$('#pop').hidePopover()}")
    # a late answer does not take over another window; no text at all is not an empty one
    await g.evaluate("()=>{window.demoDesk=a=>[];roomForm(state.channels[3]);window.got=0;ask('Name?').then(v=>{got=v})}"); await g.fill('#dlg input', 'typed'); await g.wait_for_timeout(150); assert await g.input_value('#dlg input') == 'typed'; await g.click('#dlg .go'); await until(g, "()=>got==='typed'")
    await g.evaluate("()=>{window.demoDesk=a=>null;roomForm(state.channels[3])}"); await until(g, "()=>$('.wideform')&&$('#dlg').open"); assert 'did not arrive' in await g.locator('.wideform textarea').get_attribute('placeholder') and await g.locator('.wideform textarea').is_enabled(); await g.evaluate("()=>$('#dlg').close()"); await g.wait_for_timeout(50)
    # nothing is counted while the line is down, and nothing before that is lost
    d = await g.evaluate("""()=>{prefs.stats.days={};window.now=Date.now();Date.now=()=>now;lastTally=now;fire('talk',{2:.2});now+=15000;fire('status',{state:'reconnecting'});for(let i=0;i<9;i++){now+=20000;tally()}return prefs.stats.days[dayKey()]}"""); assert round(d['on']) == 15 and round(sum(d['talk'].values())) == 15, d
    await g.evaluate("()=>{lost=false;fire('state',structuredClone(demoState))}")
    # the list is not drawn anew for a number it does not show, and keeps the focus
    await g.locator('.who[data-id="2"]').focus(); await g.evaluate("()=>{window.old=$('.who[data-id=\"2\"]');fire('line',{who:[[2,'them',10]],up:0})}"); assert await g.evaluate("()=>document.activeElement.dataset.id==='2'&&document.activeElement!==old"); assert await g.evaluate("()=>{const o=document.activeElement;fire('line',{who:[[2,'them',15]],up:0});return o===document.activeElement&&o.isConnected}")
    await g.evaluate("()=>{dragged=5;fire('line',{who:[],up:0})}"); assert await g.locator('.who .weak').count() == 1; await g.evaluate("()=>peers.get(5)&&$('.who[data-id=\"5\"]').dispatchEvent(new DragEvent('dragend'))"); assert await g.locator('.who .weak').count() == 0 and await g.evaluate("()=>dragged===null")
    # text beside a picture is text; one picture at a time; other files are not opened
    clip = """async ([kind,text,type])=>{const f=await new Promise(r=>{const c=document.createElement('canvas');c.width=c.height=9;c.toBlob(r)}),d=new DataTransfer();if(text)d.setData('text/plain',text);d.items.add(new File([f],'s',{type}));const e=kind==='paste'?new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}):new DragEvent(kind,{dataTransfer:d,bubbles:true,cancelable:true});$('#sayIn').dispatchEvent(e);return e.defaultPrevented}"""
    assert not await g.evaluate(clip, ['paste', 'cells', 'image/png']) and await g.locator('#tray').is_hidden(); assert await g.evaluate(clip, ['drop', '', 'text/plain']); assert 'not a picture' in await g.inner_text('#toasts')
    await g.evaluate(clip, ['paste', '', 'image/png']); await until(g, "()=>!$('#tray').hidden"); await g.press('#sayIn', 'Enter'); await g.evaluate(clip, ['paste', '', 'image/png']); await until(g, "()=>$('#toasts').textContent.includes('still on its way')"); n = await g.evaluate("()=>pending.no"); await g.evaluate("no=>fire('shot_sent',{no,key:'3/k.png'})", n); assert await g.evaluate("()=>!!shots.get('3/k.png').url&&!!pending"); await g.evaluate("no=>fire('shot_sent',{no,ok:true})", n); assert await g.locator('#tray').is_hidden()
    # a password nobody typed yet
    await g.evaluate("()=>{fire('chat',{kind:'channel',from:2,name:'x',text:'[URL=ts3file://e?channel=3&path=%2F&filename=p.png]p[/URL]'});fire('shot',{key:'3/p.png',data:null,why:'ChannelInvalidPassword'})}"); await g.locator('.shot').last.click(); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go'); await until(g, "()=>net_().op==='look'&&net_().password==='pw'"); await g.evaluate("()=>$('#toasts').replaceChildren()")
    # the smallest window: the controls of the bot, asking to talk, and the buttons of the windows are all in sight
    for th in ('artech', 'panel', 'light'):
        await g.evaluate("t=>{document.documentElement.dataset.theme=t==='light'?'panel':t}", th)
        for w, h in ((720, 500), (860, 640), (1120, 720)):
            await g.set_viewport_size({'width': w, 'height': h}); await g.evaluate("()=>{const s=structuredClone(demoState);s.channels.find(c=>c.id==='3').talkPower=50;fire('state',s);panel('music',true);fire('music',{state:'on',queue:['A rather long name of a song that does not fit'],by:[''],cur:0,playing:true,repeat:false,volume:.5,pos:1,dur:9,channel:'3'})}"); await g.wait_for_timeout(450)
            bad = await g.evaluate("()=>{const p=$('#side').getBoundingClientRect();return [...document.querySelectorAll('.ctl button')].filter(b=>{const r=b.getBoundingClientRect();return r.width<20||r.left<p.left-1||r.right>p.right+1}).length}"); assert bad == 0, (th, w, 'ctl', bad)
            r = await g.evaluate("()=>{const r=$('#micText button').getBoundingClientRect(),m=$('#micText').getBoundingClientRect();return [r.width,r.left-m.left,m.right-r.right,r.top-m.top,m.bottom-r.bottom]}"); assert r[0] > 20 and min(r[1:]) >= -1, (th, w, 'beg', r)
            await g.evaluate("()=>{const u=peers.get(2).uid;for(let i=0;i<7;i++)prefs.stats.days[dayKey(i)]={on:9000,me:900,near:Object.fromEntries('abcdefgh'.split('').map((k,n)=>[k,9000-n])),talk:Object.fromEntries('abcdefgh'.split('').map((k,n)=>[k,900-n])),games:{a:9,b:8,c:7,d:6,e:5}};window.demoDesk=a=>a.do==='server'?{name:'x',welcome:'',slots:32,locked:true,up:1,version:'3',os:'L'}:[];const c={...state.channels[3],name:'A channel with quite a long name here'};window.wins=[showStats,manage,()=>roomForm(c,null,'x')]}")
            for i in range(3):
                await g.evaluate("i=>wins[i]()", i); await g.wait_for_timeout(120); r = await g.evaluate("()=>{const d=$('#dlg'),b=[...d.querySelectorAll('.acts .go')].at(-1).getBoundingClientRect(),q=d.getBoundingClientRect();return [q.bottom-b.bottom,d.scrollHeight-d.clientHeight,innerHeight-q.bottom]}"); assert r[0] >= 4 and r[1] <= 1 and r[2] >= 0, (th, w, i, r); await g.evaluate("()=>$('#dlg').close()"); await g.wait_for_timeout(40)
    return g
async def shots(b):
    g = await page(b); await join(g); L = "(ch,name,extra='')=>`[URL=ts3file://evil.example?port=1&serverUID=x&channel=${ch}&path=%2F&filename=${name}&isDir=0&size=99${extra}]${name}[/URL]`"
    await g.evaluate(f"()=>{{window.lnk={L};window.say=(id,t)=>fire('chat',{{kind:'channel',from:id,name:'x',mine:id===1,text:t}})}}")
    # somebody else's picture is fetched from this server, once, and shown
    await g.evaluate("()=>say(2,'look '+lnk(3,'a.jpg'))"); await until(g, "()=>{const n=net_();return n.op==='look'&&n.channel===3&&n.path==='/a.jpg'&&n.key==='3/a.jpg'}"); assert 'Loading' in await g.inner_text('.shot') and await g.inner_text('.msg p') == 'look'
    await g.evaluate("u=>{fire('shot',{key:'3/a.jpg',data:u});say(5,lnk(3,'a.jpg'))}", PIX); assert await g.locator('.shot img').count() == 2 and await g.evaluate("()=>calls.filter(c=>c[0]==='net'&&c[1].cmd.op==='look').length") == 1
    await g.click('.shot >> nth=0'); assert await g.evaluate("()=>$('#big').open"); await g.click('#big .go'); await until(g, "()=>last('save_picture')?.name==='a.jpg'"); await g.click('#big .text')
    # other files stay links by name; one that is gone says so
    await g.evaluate("()=>{say(2,lnk(3,'a.exe'));say(2,lnk('3x','b.jpg'));say(2,lnk(3,'c.png'));fire('shot',{key:'3/c.png',data:null,why:'FileNotFound'})}"); assert await g.locator('.shot').count() == 3 and 'no longer' in await g.locator('.shot').last.inner_text()
    # pasted: waits for Enter, goes with the text, comes back without being fetched
    paste = "async t=>{const c=document.createElement('canvas');c.width=2400;c.height=300;const x=c.getContext('2d');x.fillRect(0,0,9,9);const f=await new Promise(r=>c.toBlob(r,t)),d=new DataTransfer();d.items.add(new File([f],'s',{type:t}));$('#sayIn').dispatchEvent(new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}))}"
    await g.evaluate(paste, 'image/png'); await until(g, "()=>!$('#tray').hidden"); assert await g.evaluate("()=>net_().op") != 'picture'; await g.fill('#sayIn', 'mine'); await g.press('#sayIn', 'Enter'); n = await g.evaluate("()=>calls.filter(c=>c[0]==='net').map(c=>c[1].cmd).find(c=>c.op==='picture')"); assert n['data'].startswith('data:image/png')
    assert await g.evaluate("async u=>{const i=await load(u);return i.width}", n['data']) == 1920
    await g.evaluate("no=>fire('shot_sent',{no,ok:false,code:'PermissionsClientInsufficient'})", n['no']); assert 'does not let you use files' in await g.inner_text('#toasts') and await g.locator('#tray .x').count() == 1
    await g.press('#sayIn', 'Enter'); n = await g.evaluate("()=>net_()"); assert n['op'] == 'picture'; await g.evaluate("no=>{fire('shot_sent',{no,key:'3/voxio-1.png'});say(1,lnk(3,'voxio-1.png'));fire('shot_sent',{no,ok:true})}", n['no']); assert await g.locator('#tray').is_hidden() and await g.locator('.shot').last.locator('img').count() == 1 and await g.evaluate("()=>net_().op") == 'picture'
    await g.evaluate("()=>{window.demoDesk=a=>[]}"); await g.locator('.shot').last.click(button='right'); await g.locator('#pop .del').click(); await until(g, "()=>[...document.querySelectorAll('.shot')].at(-1).textContent.includes('was deleted')"); assert (await g.evaluate("()=>net_().ask"))['path'] == '/voxio-1.png'
    await g.locator('.shot').first.click(button='right'); assert await g.locator('#pop .del').count() == 0; await g.evaluate("()=>$('#pop').hidePopover()")
    # not into a private chat
    await g.evaluate("()=>openChat(2)"); await g.evaluate(paste, 'image/png'); await until(g, "()=>$('#toasts').textContent.includes('only go into the channel')"); assert await g.locator('#tray').is_hidden(); return g
async def music(b):
    g = await page(b); await join(g); await g.click('#panels [data-panel=music]'); R = "()=>calls.filter(c=>c[0]==='bot'&&c[1].cmd.op==='rules').pop()?.[1].cmd"
    await g.evaluate("()=>fire('music',{state:'on',queue:['a','b','c'],by:['','Kian',''],cur:0,playing:true,repeat:false,volume:.5,pos:1,dur:9,channel:'3'})"); r = await g.evaluate(R); assert r['songs'] and not r['links'] and r['owner'] == await g.evaluate("()=>mine().uid") and not r['fa']
    assert 'Kian' in await g.inner_text('#queue'); assert await g.evaluate("()=>{const q=$('#queue').getBoundingClientRect(),h=$('.qhead').getBoundingClientRect(),a=$('.acts.add').getBoundingClientRect();return $('.qhead .del')&&$('.qhead small').textContent==='3'&&h.bottom<=q.top+1&&q.bottom<=a.top+1&&!$('.acts.add .del')}"); await g.click('.ctl [aria-label="Shuffle the queue"]'); assert await g.evaluate("()=>last('bot').cmd.op") == 'shuffle'
    # the song is moved in: by the buttons, by dragging (nothing pulls the line back meanwhile) and by keys; not where there is no length
    B = "()=>last('bot').cmd"; F = "(o)=>fire('music',{state:'on',queue:['a','b','c'],by:['','Kian',''],cur:0,playing:true,repeat:false,volume:.5,pos:100,dur:215,channel:'3',...o})"; await g.evaluate(F, {}); bar = g.locator('#mbar')
    await g.click('.at button >> nth=1'); assert await g.evaluate(B) == {'op': 'wind', 'by': 10} and '1:50' in await g.inner_text('#mpos'); await g.click('.at button >> nth=0'); assert (await g.evaluate(B))['by'] == -10 and '1:40' in await g.inner_text('#mpos')
    r = await bar.bounding_box(); await g.mouse.move(r['x'] + r['width'] / 2, r['y'] + r['height'] / 2); await g.mouse.down(); await g.mouse.move(r['x'] + r['width'] * .8, r['y'] + r['height'] / 2); v = await bar.input_value(); assert 160 < int(v) < 185; await g.evaluate(F, {'pos': 101}); assert await bar.input_value() == v and (await g.evaluate(B))['op'] == 'wind'
    await g.mouse.up(); assert await g.evaluate(B) == {'op': 'seek', 'pos': int(v)}; await g.keyboard.press('ArrowRight'); assert (await g.evaluate(B))['pos'] == int(v) + 1; await g.evaluate(F, {'pos': 20}); assert await bar.input_value() == '20'
    # something else changes meanwhile: the line stays in the hand; another song: the place is not sent to that one
    async def hold(x): await g.mouse.move(r['x'] + r['width'] * .3, r['y'] + r['height'] / 2); await g.mouse.down(); await g.mouse.move(r['x'] + r['width'] * x, r['y'] + r['height'] / 2)
    await hold(.8); await g.evaluate("()=>{calls.length=0}"); await g.evaluate(F, {'queue': ['a', 'b', 'c', 'd'], 'by': ['', '', '', ''], 'playing': False}); await g.mouse.move(r['x'] + r['width'] * .2, r['y'] + r['height'] / 2); assert not await g.evaluate("()=>calls.some(c=>c[0]==='bot')") and await g.locator('.q').count() == 3; await g.mouse.up()
    assert await until(g, "()=>document.querySelectorAll('.q').length===4") and 30 < (await g.evaluate(B))['pos'] < 60 and await g.evaluate("()=>calls.filter(c=>c[0]==='bot').length") == 1
    await hold(.8); await g.evaluate("()=>{calls.length=0}"); await g.evaluate(F, {'cur': 1, 'dur': None, 'pos': 0}); await g.mouse.up(); await g.wait_for_timeout(50); assert not await g.evaluate("()=>calls.some(c=>c[0]==='bot')") and '0:00' in await g.inner_text('#mpos')
    await g.evaluate(F, {'dur': None}); assert await bar.count() == 0 and await g.locator('.at button').count() == 0 and '1:40' in await g.inner_text('#mpos'); await g.evaluate(F, {})
    await g.locator('#pMusic .text', has_text='Chat commands').click(); await g.click('#pop .sw >> nth=1'); assert (await g.evaluate(R))['links']; await g.locator('#pop .text', has_text='Choose a folder').click(); await until(g, "()=>$('#pop').textContent.includes('My songs')"); assert (await g.evaluate(R))['folder'].endswith('My songs')
    await g.evaluate("()=>$('#pop').hidePopover()"); e = g.locator('#pMusic .del'); await e.click(); assert await g.evaluate("()=>last('bot').cmd.op") == 'rules'; await e.click(); assert await g.evaluate("()=>last('bot').cmd.op") == 'clear'; return g
async def stats(b):
    # time counts only with others in the channel, by what was true before; bots do not count
    g = await page(b); await join(g); await g.evaluate("""()=>{window.now=Date.now();Date.now=()=>now;lastTally=now;fire('game',{name:'Dota 2'});fire('talk',{2:.2});now+=60000;fire('talk',{});now+=30000;tally();now+=3600000;tally()}""")
    d = await g.evaluate("()=>prefs.stats.days[dayKey()]"); r = lambda v: round(v); u = await g.evaluate("()=>peers.get(2).uid"); assert r(d['on']) == 90 and r(d['near'][u]) == 90 and r(d['talk'][u]) == 60 and r(d['games']['Dota 2']) == 90, d
    await g.click('#panels [data-panel=people]'); await g.locator('#pPeople .phead .text', has_text='Stats').click(); t = await g.inner_text('#dlg'); assert 'with friends' in t and 'Arman_x' in t and 'Dota 2' in t and await g.locator('.cols span').count() == 7
    await g.locator('#dlg .seg button', has_text='30').click(); assert await g.locator('.cols span').count() == 30; await g.click('#dlg .sw'); await g.evaluate("()=>{now+=50000;tally()}"); assert round(await g.evaluate("()=>prefs.stats.days[dayKey()].on")) == 90
    e = g.locator('#dlg .del'); await e.click(); await e.click(); assert 'Counting is off' in await g.inner_text('.stats'); return g
async def desk(b):
    g = await page(b); await g.evaluate("()=>{demoState.sgroups=[{id:6,name:'Server Admin'}];demoState.cgroups=[{id:5,name:'Channel Admin'}]}"); await join(g)
    await g.evaluate("""()=>{window.asks=[];window.demoDesk=a=>{asks.push(a);return {about:'hello there',server:{name:'LAN',welcome:'hi',slots:32,locked:true,up:90000,version:'3.13.7',os:'Linux'},bans:[{id:4,ip:'10\\\\.0\\\\.0\\\\.1',name:'',uid:'',last:'Troll',at:1.7e9,secs:0,by:'S',text:'spam'}],complaints:[{target:7,from:8,name:'A',by:'B',text:'loud',at:1.7e9}],keys:[],keyNew:['KEY1']}[a.do]??[]};window.ask1=()=>asks.at(-1)}""")
    room = g.locator('.room', has_text='Dota 2').first; pick = lambda t: g.locator('#pop .text', has_text=t).click(); await room.click(button='right'); await pick('About'); await until(g, "()=>$('.read2')?.textContent.includes('there')"); await g.click('#dlg .acts .text')
    # only what was changed is sent
    await until(g, "()=>$('.wideform')"); await g.fill('.wideform input >> nth=0', 'Dota'); await g.fill('.wideform input[type=password]', 'pw'); await g.click('#dlg .go'); await until(g, "()=>ask1().do==='edit'"); assert await g.evaluate("()=>JSON.stringify(ask1())") == '{"do":"edit","channel":4,"form":{"name":"Dota","password":"pw"}}'; await until(g, "()=>!$('#dlg').open")
    await room.click(button='right'); await pick('New channel inside'); await until(g, "()=>$('.wideform')&&$('#dlg').open"); await g.fill('.wideform input >> nth=0', 'New'); await g.click('#dlg .go'); await until(g, "()=>ask1().do==='make'"); a = await g.evaluate('()=>ask1()'); assert a['parent'] == 4 and a['after'] == 0 and a['form']['name'] == 'New' and a['form']['kind'] == 'temp', a; await until(g, "()=>!$('#dlg').open")
    # refused: the form stays
    await g.evaluate("()=>{const f=demoDesk;window.demoDesk=a=>a.do==='make'?{code:'PermissionsClientInsufficient'}:f(a)}"); await room.click(button='right'); await pick('New channel below'); await until(g, "()=>$('#dlg').open"); await g.fill('.wideform input >> nth=0', 'No'); await g.click('#dlg .go'); await until(g, "()=>$('#toasts').textContent.length>5&&!$('#dlg .go').disabled"); assert await g.evaluate("()=>$('#dlg').open"); await g.click('#dlg .acts .text'); await until(g, "()=>!$('#dlg').classList.contains('own')")
    await room.click(button='right'); await pick('Delete channel'); assert 'inside go too' in await g.inner_text('#dlg'); await g.click('#dlg .go'); await until(g, "()=>ask1().do==='drop'"); await g.wait_for_timeout(60)
    await ctx(g, '.sv >> nth=0'); await pick('Manage server'); await until(g, "()=>$('.desk form')"); await g.fill('.desk input[type=number]', '40'); await g.click('.desk .go'); await until(g, "()=>asks.some(a=>JSON.stringify(a)==='{\"do\":\"serverSet\",\"slots\":40}')")
    await g.click('#dlg [data-k=bans]'); await until(g, "()=>$('.desk').textContent.includes('Troll')"); assert '10.0.0.1' in await g.inner_text('.desk'); e = g.locator('.desk .del'); await e.click(); await e.click(); await until(g, "()=>asks.some(a=>a.do==='unban'&&a.id===4)")
    for v, k in (('1.2.3.4', 'ip'), ('Bad Guy', 'name'), ('A' * 27 + '=', 'uid')): await g.wait_for_timeout(150); await g.fill('.line input >> nth=0', v); await g.click('.line .key'); await until(g, "([k,v])=>asks.some(a=>a.do==='ban'&&a[k]===v)", [k, v])
    await g.click('#dlg [data-k=complaints]'); await until(g, "()=>$('.desk').textContent.includes('loud')"); await g.click('#dlg [data-k=keys]'); await until(g, "()=>$('.line select')"); await g.select_option('.line select >> nth=0', 'c5'); await g.click('.line .key'); await until(g, "()=>asks.some(a=>a.do==='keyNew'&&a.group===5&&a.channel===3)"); await until(g, "()=>navigator.clipboard.readText().then(t=>t==='KEY1')")
    await g.click('#dlg > .acts .go'); await until(g, "()=>!$('#dlg').open"); await g.evaluate("()=>$('#toasts').replaceChildren()")
    # asking to talk
    await g.evaluate("()=>{const s=structuredClone(demoState);s.channels.find(c=>c.id==='3').talkPower=50;fire('state',s)}"); await g.locator('#micText button').click(); assert await g.evaluate("()=>net_().op==='beg'&&net_().on"); await g.evaluate("()=>{const s=structuredClone(demoState);s.channels.find(c=>c.id==='3').talkPower=50;s.clients.find(c=>c.id===2).begs='pls';fire('state',s)}")
    assert 'asks to talk' in await g.evaluate("()=>chats.get('channel').at(-1).text"); await ctx(g, '.who[data-id="2"]'); await g.locator('#pop .text', has_text='Let them talk').click(); assert await g.evaluate("()=>net_().op==='grant'&&net_().on&&net_().id===2"); return g
async def invite(b):
    # a link brings somebody into a channel: made here, read here, and never without asking
    g = await page(b); L = 'https://artechio.github.io/vox-io/#'; op = "l=>openInvite(l)"; clip = "()=>navigator.clipboard.readText()"
    bad = ['', 'https://example.com/#a=x', L, L + 'a=<b>', L + 'a=x&c=1;2', L + 'a=x%20%20y', L + 'a=' + 'x' * 300, L + 'a=x&s=' + 'y' * 5000, 'voxio://run?a=x']; assert await g.evaluate("l=>l.map(readInvite).every(v=>v===null)", bad)
    v = await g.evaluate("l=>readInvite(l)", L + 'a=play.example.net%3A9988&s=A%E2%80%AEB%0AC&c=3&r=' + 'z' * 200); assert v['address'] == 'play.example.net:9988' and '\u202e' not in v['server'] and '\n' not in v['server'] and len(v['room']) == 80
    # opened with a link: it asks, says where, and connects only after a yes. The server is new, so it wants a name; a word from the link is never markup
    await g.evaluate("()=>{prefs.nickname=''}"); await g.evaluate("l=>{window.demoInvite=l;fire('invite')}", 'voxio://join?a=play.example.net&s=%3Cimg%20src%3Dx%3E&c=1&r=Room&k=key'); await until(g, "()=>$('#dlg').open"); assert not await g.evaluate("()=>calls.some(c=>c[0]==='connect')") and 'play.example.net' in await g.inner_text('#dlg') and await g.locator('#dlg img').count() == 0
    await g.locator('#dlg .go').click(); assert await g.evaluate("()=>$('#dlg').open"); await g.fill('#dlg [name=nickname]', 'Newbie'); await g.locator('#dlg .go').click(); await until(g, "()=>calls.some(c=>c[0]==='connect')")
    r = await g.evaluate("()=>calls.filter(c=>c[0]==='connect').pop()[1].req"); assert r['address'] == 'play.example.net' and r['nickname'] == 'Newbie', r
    await until(g, "()=>calls.some(c=>c[0]==='net'&&c[1].cmd.op==='join'&&c[1].cmd.channel===1)"); assert await g.evaluate("()=>going===null&&prefs.servers.length===3")
    # already there: no new connection; the same place written differently; a channel that is gone
    await g.evaluate("()=>{calls.length=0}"); await g.evaluate(op, L + 'a=PLAY.example.net:9987&c=99'); assert not await g.evaluate("()=>$('#dlg').open"); await g.evaluate(op, L + 'a=PLAY.example.net:9987&c=4&r=x'); await g.locator('#dlg .go').click(); await until(g, "()=>calls.some(c=>c[0]==='net'&&c[1].cmd.op==='join'&&c[1].cmd.channel===4)"); assert not await g.evaluate("()=>calls.some(c=>c[0]==='connect')")
    # a saved server keeps its name and password; it says what is left behind; saying no does nothing
    await g.evaluate("()=>{prefs.servers[0].password='dpapi:11'}"); await g.evaluate(op, L + 'a=a&w=s'); assert await g.locator('#dlg input').count() == 0 and 'You will leave' in await g.inner_text('#dlg'); await g.locator('#dlg .acts .text').click(); assert await g.evaluate("()=>going===null&&current.address==='play.example.net'")
    # a password from the link replaces the saved one only once it has let us in
    await g.evaluate(op, L + 'a=a&p=new'); await g.locator('#dlg .go').click(); await until(g, "()=>calls.some(c=>c[0]==='connect')"); assert await g.evaluate("()=>calls.filter(c=>c[0]==='connect').pop()[1].req.password==='dpapi:00'"); await until(g, "()=>prefs.servers[0].password==='dpapi:00'")
    await g.evaluate("()=>{prefs.servers[1].password='dpapi:11'}"); await g.evaluate(op, L + 'a=b&p=bad'); await g.evaluate("()=>{const o=join;$('#dlg form').requestSubmit()}"); await until(g, "()=>going?.link"); await g.evaluate("()=>fire('status',{state:'off',reason:'x'})"); await g.wait_for_timeout(20); assert await g.evaluate("()=>going===null")
    await g.wait_for_timeout(300)
    # turned away for a wrong password: the question comes back. Joining somewhere else by hand forgets the invitation
    f = await page(b); await f.evaluate("()=>{const c=window.__TAURI__.core,o=c.invoke;c.invoke=(n,a)=>n==='connect'?(calls.push([n,a]),Promise.resolve()):o(n,a)}")
    await f.evaluate(op, L + 'a=new.net&w=s&c=4&r=Dota'); await f.fill('#dlg [name=nickname]', 'Newbie'); await f.fill('#dlg [name=password]', 'wrong'); await f.locator('#dlg .go').click(); await until(f, "()=>going?.link"); await f.evaluate("()=>fire('status',{state:'off',code:'ServerInvalidPassword'})"); assert await f.evaluate("()=>$('#dlg').open&&$('#dlg [name=nickname]').value==='Newbie'&&!!$('#dlg [name=password]')"); await f.evaluate("()=>$('#dlg').close()")
    await f.evaluate("()=>{prefs.servers[0].password='dpapi:GOOD'}"); await f.evaluate(op, L + 'a=a&p=bad'); await f.locator('#dlg .go').click(); await until(f, "()=>going?.old"); await f.evaluate("()=>join(prefs.servers[0])"); assert await f.evaluate("()=>going===null&&prefs.servers[0].password==='dpapi:GOOD'")
    # a key in a link that is out of date gives way to the saved one; the real name of a channel stands in the question; the half-space stays
    await f.evaluate("()=>{fire('status',{state:'on'});fire('state',demoState)}"); await f.wait_for_timeout(100); k = await f.evaluate("()=>{const c=state.channels.find(c=>c.locked).id;current.rooms={[c]:'dpapi:good'};return c}"); await f.evaluate(op, L + f'a=a&c={k}&k=old&r=Totally+Safe'); assert 'Totally' not in await f.inner_text('#dlg'); await f.locator('#dlg .go').click(); await until(f, "()=>calls.some(c=>c[0]==='net'&&c[1].cmd.password==='old')")
    await f.evaluate("()=>fire('error',{code:'ChannelInvalidPassword'})"); await until(f, "()=>calls.some(c=>c[0]==='net'&&c[1].cmd.password==='dpapi:good')"); assert await f.evaluate("k=>!roomPass.has(k)&&!$('#dlg').open", k); assert await f.evaluate("()=>oneLine('گیم\u200cنت',9)==='گیم\u200cنت'") and not f.errs, f.errs
    # the question for the channel that follows is a new one, and what is typed there counts; an empty field after a refusal means the saved password
    await f.evaluate("()=>{calls.length=0;current.rooms={};roomPass.clear();trying=null}"); await f.evaluate(op, L + f'a=a&c={k}&w=r'); await f.locator('#dlg .go').click(); await until(f, "()=>$('#dlg').open"); await f.fill('#dlg input', 'secret'); await f.locator('#dlg .go').click(); await until(f, "()=>calls.some(c=>c[0]==='net'&&c[1].cmd.password==='secret')")
    await f.evaluate("()=>{wipe();prefs.servers[1].password='dpapi:GOOD'}"); await f.evaluate(op, L + 'a=b&p=old'); await f.locator('#dlg .go').click(); await until(f, "()=>going?.old"); await f.evaluate("()=>openSettings()"); await until(f, "()=>$('#cfg').open"); await f.evaluate("()=>fire('status',{state:'off',code:'ServerInvalidPassword'})"); await until(f, "()=>$('#dlg').open&&!!$('#dlg [name=password]')"); await f.locator('#dlg .go').click(); await until(f, "()=>calls.filter(c=>c[0]==='connect').pop()[1].req.password==='dpapi:GOOD'"); assert not f.errs, f.errs
    # making one: no password, one click; with one it asks, and leaves it out unless told
    g2 = await page(b); await join(g2); await ctx(g2, '.ch-row >> nth=0') if await g2.locator('.ch-row').count() else await g2.evaluate("()=>share(current,state.channels[0])"); await g2.evaluate("()=>$('#pop').hidePopover?.()"); await g2.evaluate("()=>{current.password='';share(current,state.channels[2])}")
    await g2.wait_for_timeout(80); l = await g2.evaluate(clip); assert l.startswith(L + 'a=a&s='), l; assert await g2.evaluate("l=>{const v=readInvite(l);return v.address==='a'&&v.channel==='3'&&v.room===roomTitle(state.channels[2])&&!v.password}", l)
    await g2.evaluate("()=>{current.password='dpapi:1';share(current,state.channels[2])}"); await g2.locator('#dlg .go').click(); await g2.wait_for_timeout(50); l = await g2.evaluate(clip); assert 'w=s' in l and 'p=' not in l, l
    await g2.evaluate("()=>share(current,state.channels[2])"); await g2.locator('#dlg .sw').check(); await g2.locator('#dlg .go').click(); await g2.wait_for_timeout(50); l = await g2.evaluate(clip); assert 'p=open+sesame' in l and 'w=' not in l, l
    await g2.evaluate("()=>{current.address='127.0.0.1:9987';share(current)}"); assert not await g2.evaluate("()=>$('#dlg').open") and await g2.evaluate(clip) == l
    # ours in the chat never leaves the app; other links do
    await g2.evaluate("l=>fire('chat',{kind:'channel',from:2,name:'A',text:l+' https://example.com/'})", L + 'a=x.net&r=Den&c=9'); await g2.locator('.msg a').first.click(); assert await g2.evaluate("()=>$('#dlg').open&&!calls.some(c=>c[0]==='open_link')") and 'Invite to' in await g2.locator('.msg a').first.inner_text(); await g2.evaluate("()=>$('#dlg').close()")
    # pasted where the address belongs
    n = await page(b); await n.evaluate("l=>{const i=document.querySelector('[name=address]');i.value=l;i.dispatchEvent(new Event('input',{bubbles:true}))}", L + 'a=x.net'); assert await n.evaluate("()=>$('#dlg').open&&document.querySelector('#connect [name=address]').value===''"); assert not n.errs and not g2.errs, (n.errs, g2.errs)
    # the page behind the link: it reads the same, offers the app, and shows a broken link as such
    c = await b.new_context(user_agent='Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140', locale='en-US'); w = await c.new_page(); u = f'file://{R}/docs/index.html'
    await w.goto(u + '#a=x.net%3A9988&s=N&c=3&r=%3Cb%3EDen&p=s%20p'); t = await w.evaluate("()=>[title.textContent.replace(/[\u2068\u2069]/g,''),join.href,other.hidden,get.hidden]"); assert t[0] == '<b>Den' and t[2] and not t[3], t; assert await g2.evaluate(f"l=>JSON.stringify(readInvite(l))===JSON.stringify(readInvite('{L}'+'a=x.net%3A9988&s=N&c=3&r=%3Cb%3EDen&p=s%20p'))", t[1])
    await w.goto('about:blank'); await w.goto(u + '#a=<x>'); assert await w.evaluate("()=>join.hidden&&!get.hidden") and 'broken' in await w.inner_text('h1'); await w.goto('about:blank'); await w.goto(u); assert await w.evaluate("()=>join.hidden") and 'Hear your team' in await w.inner_text('h1')
    # the button is the file itself, and the guide shows with pictures what to click then
    await w.goto('about:blank'); await w.goto(u + '#a=x.net&s=N&c=3&r=%3Cb%3EDen'); await w.evaluate("()=>{$('get').addEventListener('click',e=>e.preventDefault())}"); assert (await w.get_attribute('#get', 'href')).endswith('/releases/latest/download/VoxIO-Setup.exe'); await w.click('#get'); await w.wait_for_function("()=>guide_.open&&gn.textContent==='Step 1 of 5'".replace('guide_', "$('guide')"))
    for p in ('Click More info', 'Click Run anyway', 'Click Finish', 'Join <b>Den'):
        await w.click('#gf'); assert (got := await w.evaluate("()=>[gt.textContent.replace(/[\\u2068\\u2069]/g,''),document.querySelectorAll('#gp .hit').length]")) == [p, 0 if p[0] == 'J' else 1], got
    assert await w.get_attribute('#gj', 'href') == await w.get_attribute('#join', 'href') and await w.evaluate("()=>$('gf').hidden"); await w.click('#gx'); assert 'GitHub' not in await w.inner_text('main') + await w.inner_text('#what') and 'affiliated' not in await w.inner_text('body')
    # the pictures are turned by the buttons, to the end and back, in both languages and on a phone; every picture is there and has words, and nothing makes the page wider
    async def turned(lang, w_, h):
        k = await b.new_context(locale=lang, viewport={'width': w_, 'height': h}); await k.route('http**', lambda r: r.abort()); y = await k.new_page(); await y.goto(u); at = "()=>[Math.round(Math.abs(film.scrollLeft)),prev.disabled,next.disabled]"
        await y.evaluate("()=>{film.scrollIntoView({behavior:'instant'});for(const i of film.querySelectorAll('img'))i.loading='eager';film.scrollBy=(o=>s=>o.call(film,{...s,behavior:'instant'}))(film.scrollBy)}"); await y.wait_for_function("()=>pics.every(p=>p.firstChild.naturalWidth>600&&p.firstChild.alt&&p.textContent)"); assert (await y.evaluate(at))[:2] == [0, True]; seen = [0]
        while not (await y.evaluate(at))[2]: await y.evaluate("()=>$('next').click()"); await y.wait_for_function("s=>new Promise(r=>{const a=film.scrollLeft;setTimeout(()=>r(a===film.scrollLeft&&(Math.round(Math.abs(a))>s||$('next').disabled)),150)})", arg=seen[-1], timeout=5000); seen.append((await y.evaluate(at))[0])
        while not (await y.evaluate(at))[1]: await y.evaluate("()=>$('prev').click()"); await y.wait_for_function("s=>new Promise(r=>{const a=film.scrollLeft;setTimeout(()=>r(a===film.scrollLeft&&(Math.round(Math.abs(a))<s||$('prev').disabled)),150)})", arg=seen[-1], timeout=5000); seen.append((await y.evaluate(at))[0])
        assert seen[-1] == 0 and len(seen) > 4 and await y.evaluate("()=>document.documentElement.scrollWidth<=innerWidth&&document.querySelectorAll('.row').length===5&&document.querySelectorAll('.row li').length===15&&[...document.querySelectorAll('.row :is(h4,p)')].every(e=>e.textContent)"), (lang, w_, seen); await k.close()
    await asyncio.gather(turned('en-US', 1440, 900), turned('fa-IR', 1440, 900), turned('fa-IR', 390, 844))
    # a new release needs no change here: number and version come from GitHub, a release without its file is passed over, and without an answer the rest still works
    A = lambda v, n, *names: {'tag_name': v, 'draft': False, 'prerelease': False, 'published_at': '2026-01-01T00:00:00Z', 'assets': [{'name': x, 'download_count': n} for x in names]}; import json
    x = await c.new_page(); await x.route('https://api.github.com/**', lambda r: r.fulfill(json=[A('v9.1.0', 0), A('v9.0.0', 30, 'VoxIO-Setup.exe', 'VoxIO-Setup.zip', 'other.txt')], headers={'access-control-allow-origin': '*'})); await x.route('**/support.json*', lambda r: r.fulfill(json={'people': [{'name': '<b>Ada\n', 'amount': 5}, {'name': '<b>Ada'}, {'name': ' '}] + [{'name': f'P{i}'} for i in range(6)]}, headers={'access-control-allow-origin': '*'})); await x.goto(u); await x.wait_for_function("()=>fresh.textContent&&!document.querySelector('#givers').hidden"); assert await x.inner_text('#givers dd') == '<b>Ada 5 toman, P0, P1, P2, P3 and 2 more'
    # an idea goes into the form for ideas, a bug into the one for bugs; without a text nothing opens
    assert await x.evaluate("()=>{const e=new MouseEvent('click',{cancelable:true,bubbles:true});send.dispatchEvent(e);return e.defaultPrevented&&document.activeElement===area&&!send.hasAttribute('href')&&!!$('open').textContent&&area.getAttribute('aria-invalid')==='true'}"); await x.select_option('#area', 'Sound'); await x.select_option('#ver', '9.0.0'); await x.fill('#text', 'Louder & <b>\nmore'); to = "()=>{const p=new URL(send.href).searchParams;return [p.get('template'),p.get('title'),p.get('goal')||p.get('what'),p.get('area'),p.get('version')]}"; assert await x.evaluate(to) == ['idea.yml', '[Sound] Louder & <b>', 'Louder & <b>\nmore', 'Sound', '9.0.0']
    await x.locator('#kind label').nth(1).click(); assert (await x.evaluate(to))[0] == 'bug.yml' and await x.locator('#kind label').count() == 2 and await x.evaluate("()=>[...area.options].slice(1).every(o=>o.value)"); forms = [open(f'{R}/.github/ISSUE_TEMPLATE/{n}.yml').read() for n in ('idea', 'bug')]; subjects = await x.evaluate("()=>[...area.options].slice(1).map(o=>o.value)"); assert all(f'- {a}\n' in f for f in forms for a in subjects) and all(f.index('id: area') < f.index('id: version') < f.index('type: textarea') for f in forms) and await x.locator('#faq details').count() == 7;
    # the labels are made from what the form answers
    import importlib.util as iu; m = iu.spec_from_file_location('tag', f'{R}/tools/tag.py'); tag = iu.module_from_spec(m); m.loader.exec_module(tag); body = '### What is it about?\r\n\r\n{}\r\n\r\n### Version of Vox I/O\r\n\r\n{}\r\n\r\n### What went wrong?\r\n\r\n### Version of Vox I/O\r\n\r\n9.9.9'
    assert set(tag.SUBJECTS) == set(subjects) and tag.wanted(body.format('Sound', '0.19.0')) == ('sound', '0.19.0') and tag.wanted(body.format('Something else', '_No response_')) == (None, None) and tag.wanted(body.format('bug', 'Vox I/O 0.20.0')) == (None, '0.20.0') and tag.wanted(body.format('Chat', '1.2.3.4')) == ('chat', None) and tag.wanted(None) == (None, None); assert await x.inner_text('#many dd') == '60' and '9.0.0' in await x.inner_text('#fresh') and (await x.get_attribute('#get', 'href')).endswith('/download/v9.0.0/VoxIO-Setup.exe')
    # the field of voices rests after gliding in, and after the pointer; Enter joins, and without an answer the app is offered
    await x.goto('about:blank'); await x.goto(u + '#a=x.net&s=N'); await x.wait_for_function("()=>!raf", timeout=9000); await x.mouse.move(300, 600); await x.mouse.move(420, 620); assert await x.evaluate("()=>!!raf"); await x.wait_for_function("()=>!raf"); await x.keyboard.press('Enter'); await x.wait_for_function("()=>$('guide').open&&gt.textContent.includes('open?')", timeout=6000); await x.evaluate("()=>$('gj').addEventListener('click',e=>e.preventDefault())"); await x.click('#gj'); await x.wait_for_function("()=>gn.textContent==='Step 1 of 5'"); await x.close()
    # a phone is never offered the Windows file, and a second link starts at the top again
    p = await b.new_context(user_agent='Mozilla/5.0 (Linux; Android 15) Chrome/140 Mobile', locale='en-US', viewport={'width': 390, 'height': 844}); x = await p.new_page()
    for h in ('', '#a=%3C', '#a=x.net&s=N'):
        await x.goto('about:blank'); await x.goto(u + h); assert await x.evaluate("bad=>get.hidden&&how.hidden&&copy.hidden===bad&&hint.textContent.includes('computer')!==bad", '%3C' in h), h
    await x.goto('about:blank'); await x.goto(u + '#a=x.net%3A9988&s=N&c=3&p=s%20p'); assert await x.evaluate("()=>other.firstChild.href") == 'ts3server://x.net?port=9988&cid=3&password=s%20p'
    await x.evaluate("()=>{navigator.clipboard.writeText=()=>Promise.reject();document.execCommand=()=>false}"); await x.click('#copy'); await x.wait_for_function("()=>hint.textContent.startsWith('Not copied')"); await p.close()
    await w.evaluate("()=>{location.hash='#a=y.net&s=Two&c=1&r=%E2%80%8D'}"); await w.wait_for_function("()=>title.textContent==='Two'&&scrollY===0"); assert await w.evaluate("()=>enter.href===$('join').href&&!$('guide').open")
    return g
async def back(b):
    # while you were away: five minutes without a key or a word, then it says who came, who left and who called, once
    g = await page(b); await join(g); text = lambda: g.evaluate("()=>$('#back').innerText.replace(/[\u2068\u2069]/g,'')"); shown = "()=>$('#back').matches(':popover-open')"; await g.evaluate("()=>{window.ago=m=>Date.now()-m*60000;for(const h of happened)h.t=0}")
    await g.evaluate("()=>fire('back',{from:ago(10)})"); assert not await g.evaluate(shown), 'nothing happened'
    await g.evaluate("""()=>{const me=mine();for(const [w,u,n] of [['come','u1','Juno'],['go','u1','Juno'],['come','u2','Pixel'],['come','u2','Pixel']])mark(w,{uid:u,name:n});
      fire('chat',{kind:'channel',from:2,uid:'x',name:'Arman_x',text:'hey '+me.name+', where are you?'});fire('chat',{kind:'channel',from:2,uid:'x',name:'Arman_x',text:'hm'+me.name+'x'});fire('chat',{kind:'private',from:5,peer:5,uid:'u5KianBoy',name:'KianBoy',text:'psst'});fire('chat',{kind:'poke',from:5,peer:5,uid:'u5KianBoy',name:'KianBoy',text:'wake up'})}""")
    await g.evaluate("()=>fire('back',{from:ago(2)})"); assert not await g.evaluate(shown), 'two minutes are not away'
    await g.evaluate("()=>{prefs.notify.back=false;fire('back',{from:ago(10)});prefs.notify.back=true}"); assert not await g.evaluate(shown); await g.evaluate("()=>{seenAt=0;fire('back',{from:ago(10)})}"); t = await text()
    assert all(x in t for x in ('KianBoy poked you, sent you a message', 'Arman_x called you in the chat', 'Came: Pixel', 'Came and left: Juno', '2 messages in the channel')), t
    # still open when we go again: the old lines stay. A row leads to the conversation; closed means read
    await g.evaluate("()=>{mark('go',{uid:'u3',name:'Otis'});fire('back',{from:ago(6)})}"); t = await text(); assert 'Otis' in t and 'Juno' in t; await g.locator('#back li button', has_text='KianBoy').click(); assert not await g.evaluate(shown) and await g.evaluate("()=>tab===5")
    await g.evaluate("()=>fire('back',{from:ago(10)})"); assert not await g.evaluate(shown), 'the same twice'
    # who spoke was here; "I'm away" counts too; leaving the server forgets it all
    await g.evaluate("()=>{seenAt=0;spokeAt=Date.now();fire('back',{from:ago(10)})}"); assert not await g.evaluate(shown); await g.evaluate("()=>{spokeAt=0;happened=[];const s=w=>{const t=structuredClone(demoState);t.clients.find(c=>c.id===t.me).away=w;fire('state',t)};s('');leftAt=ago(3);mark('come',{uid:'u9',name:'Milo'});happened.at(-1).t=ago(1);s(null)}"); assert 'Came: Milo' in await text()
    # what a review found: a cough does not count as being there, a talk does; a busy chat pushes nothing out; votes and bots do not count
    reset = "()=>{closeBack();happened=[];chatted=[];seenAt=spokeAt=heardAt=talked=0;prefs.notify.win=true}"; await g.evaluate(reset)
    await g.evaluate("()=>{mark('poke',{uid:'u5KianBoy',name:'KianBoy',k:5});for(let i=0;i<700;i++)mark('chat');mark('cut');mark('cut');spoke();fire('back',{from:ago(10)})}"); t = await text(); assert 'KianBoy poked you' in t and '700 messages' in t and 'dropped 2 times' in t, t
    # still open and nothing new: neither a second notification nor another time in the heading
    n = "()=>calls.filter(c=>c[0]==='toast').length"; a, h = await g.evaluate(n), await g.inner_text('#back header small'); await g.evaluate("()=>new Promise(r=>setTimeout(r,5))"); await g.evaluate("()=>fire('back',{from:ago(6)})"); assert await g.evaluate(n) == a and await g.inner_text('#back header small') == h
    # the number belongs to somebody else by now: no conversation with a stranger
    await g.evaluate("()=>{const s=structuredClone(demoState);Object.assign(s.clients.find(c=>c.id===5),{uid:'stranger',name:'Stranger'});tab='channel';fire('state',s)}"); await g.locator('#back li button', has_text='KianBoy').click(); assert await g.evaluate("()=>tab!==5")
    await g.evaluate(reset); await g.evaluate("()=>{heardAt=Date.now()-1000;talked=4500;spoke();mark('cut');fire('back',{from:ago(10)})}"); assert not await g.evaluate(shown), 'they were talking'
    await g.evaluate(reset); ch = await g.evaluate("()=>mine().channel"); await g.evaluate("c=>{fire('people',{what:'joined',id:80,uid:'bb',name:'DJ',bot:true,channel:c});fire('chat',{kind:'channel',from:2,uid:'x',name:'A',text:'📊 q\\n1) a\\n2) b'});fire('chat',{kind:'channel',from:3,uid:'y',name:'B',text:'1'});fire('back',{from:ago(10)})}", ch); t = await text(); assert 'DJ' not in t and '1 message in the channel' in t, t
    # an open dialog comes first; Escape closes it
    await g.evaluate(reset); await g.evaluate("()=>{endVote();openSettings()}"); await until(g, "()=>$('#cfg').open"); await g.evaluate("()=>{mark('cut');fire('back',{from:ago(10)})}"); assert not await g.evaluate(shown); await g.evaluate("()=>$('#cfg').close()"); await until(g, shown); await g.keyboard.press('Escape'); assert not await g.evaluate(shown)
    # twice away behind a dialog: both are said, once. Talking while "away", with a held key or one more cough changes nothing; the mini window says it in a line
    await g.evaluate(reset); await g.evaluate("()=>openSettings()"); await until(g, "()=>$('#cfg').open"); await g.evaluate("()=>{mark('poke',{uid:'u5KianBoy',name:'KianBoy',k:5});fire('back',{from:ago(10)})}"); await g.wait_for_timeout(5); await g.evaluate("()=>{mark('cut');fire('back',{from:ago(6)});$('#cfg').close()}"); await until(g, shown); t = await text(); assert 'KianBoy' in t and 'dropped once' in t, t
    await g.evaluate(reset); await g.evaluate("()=>{heardAt=ago(1.5);spoke();spoke();const m={db:-30,tx:true,inOk:true,outOk:true};talked=9e3;heardAt=0;fire('mic',{...m,latch:true});fire('mic',{...m,latch:false})}"); assert await g.evaluate("()=>spokeAt===0&&talked===0")
    await g.evaluate("()=>{setMini(true);mark('cut');fire('back',{from:ago(10)})}"); assert 'dropped once' in await g.inner_text('#toasts'); await g.evaluate("()=>{setMini(false);closeBack()}"); assert not await g.evaluate(shown)
    await g.evaluate("()=>wipe()"); assert await g.evaluate("()=>!happened.length&&!$('#back').matches(':popover-open')"); return g
async def bell(b):
    # what was not seen stays under the bell: one line for each talk, the newest first; reading the talk quiets it
    g = await page(b); await join(g); await g.click('#panels [data-panel=music]'); n = "()=>$('#bellBtn em').textContent"; li = g.locator('#bell li'); say = "([kind,from,name,text])=>fire('chat',{kind,from,peer:from,name,text})"
    assert await g.evaluate(n) == '' and await g.get_attribute('#bellBtn', 'title') == 'Notifications'; await g.click('#bellBtn'); assert 'Nothing new' in await g.inner_text('#bell'); await g.keyboard.press('Escape')
    await g.evaluate(say, ['channel', 3, 'Sara', 'hello all']); assert await g.evaluate(n) == '' and await g.evaluate("()=>$('#bellBtn').classList.contains('dot')")
    await g.evaluate(say, ['private', 2, 'Arman_x', 'one']); await g.evaluate(say, ['private', 2, 'Arman_x', '<b>two</b>']); await g.evaluate(say, ['poke', 3, 'Sara', 'hey']); await g.evaluate("()=>friendCame('',1)"); assert await g.evaluate(n) == '3'
    await g.click('#bellBtn'); assert await li.count() == 3 and 'Poke: hey' in await li.nth(0).inner_text() and '<b>two</b>' in await li.nth(1).inner_text() and 'hello all' in await li.nth(2).inner_text() and await li.nth(1).locator('em').inner_text() == '2'
    await g.evaluate(say, ['private', 2, 'Arman_x', 'three']); assert 'three' in await li.nth(0).inner_text() and await g.evaluate(n) == '4'  # also while it is open
    await li.nth(0).locator('button').click(); assert await g.evaluate("()=>tab===2&&document.activeElement.id==='sayIn'&&!$('#bell').matches(':popover-open')") and await g.evaluate(n) == '1'; await g.evaluate(say, ['private', 2, 'Arman_x', 'read at once']); assert await g.evaluate(n) == '1'
    await g.click('#bellBtn'); await g.click('#bellBtn'); assert await g.evaluate("()=>!$('#bell').matches(':popover-open')")  # the same button closes it
    # both sides of the window, no line is cut, nothing hangs over the edge
    for l in ('fa', 'en'):
        await g.evaluate("l=>setLang(l)", l); await g.set_viewport_size({'width': 720, 'height': 500}); await g.click('#bellBtn'); await g.wait_for_timeout(350); assert await g.evaluate("()=>{const r=$('#bell').getBoundingClientRect();return r.left>=0&&r.right<=innerWidth&&r.bottom<=innerHeight&&$('#bell').scrollWidth<=$('#bell').clientWidth}"); await g.keyboard.press('Escape')
    # after the server is left it is still there, but leads nowhere
    await g.set_viewport_size({'width': 1120, 'height': 720}); await g.evaluate("()=>{tell('cut');wipe()}"); await g.click('#bellBtn'); got = [await li.count(), await g.locator('#bell li button').count(), await g.evaluate(n)]; assert got[:2] == [4, 0], got
    await g.keyboard.press('Escape'); await g.wait_for_timeout(60); assert await g.evaluate(n) == '1', await g.evaluate("()=>JSON.stringify([notices,$('#bell').matches(':popover-open')])")
    await g.click('#bellBtn'); await g.locator('#bell header .text').click(); assert await li.count() == 0 and await g.evaluate(n) == ''; return g
async def keep(b):
    g = await page(b); await join(g); say = "([k,f,n,t])=>fire('chat',{kind:k,from:f,peer:f,name:n,text:t})"; leave = "()=>{leaving=true;fire('status',{state:'off'})}"
    # what was said comes back with the server, private talks with their person, a closed one only when it is opened
    for m in (['channel', 2, 'Arman_x', 'first'], ['private', 2, 'Arman_x', 'psst'], ['private', 5, 'KianBoy', 'closed one']): await g.evaluate(say, m)
    await g.evaluate("()=>closeChats([5])"); await g.evaluate(leave); await g.wait_for_timeout(80); assert await g.evaluate("()=>past===null&&'a' in demoChats") and await g.evaluate("()=>chats.get('channel').length") == 0
    await join(g); assert await g.evaluate("()=>chats.get('channel').some(m=>m.text==='first')") and await g.locator('.ct').count() == 1 and await g.evaluate("()=>chats.get(2)[0].text") == 'psst'
    await g.evaluate(say, ['private', 5, 'KianBoy', 'new']); assert await g.evaluate("()=>chats.get(5).map(m=>m.text).join()") == 'closed one,new'
    # twice there and back: nothing doubled
    await g.evaluate(leave); await g.wait_for_timeout(80); await join(g); assert await g.evaluate("()=>chats.get('channel').filter(m=>m.text==='first').length") == 1 and await g.evaluate("()=>chats.get(5).length") == 2
    # another server has its own; somebody who is not there waits under a number of nobody
    await g.evaluate(leave); await g.wait_for_timeout(80); await g.evaluate("()=>{const v=JSON.parse(demoChats.a);v.push(['u:gone',{name:'Ghost',open:true,l:[{at:Date.now()-864e5,name:'me',text:'bye',mine:true}]}],['u:__proto__',{name:'x',l:[{at:1,text:'too old'}]}]);demoChats.a=JSON.stringify(v)}")
    await g.click('.srv button >> nth=2'); await g.wait_for_timeout(250); assert not await g.evaluate("()=>chats.get('channel').some(m=>m.text==='first')"); await g.evaluate(leave); await g.wait_for_timeout(80); await join(g)
    assert await g.locator('.ct', has_text='Ghost').count() == 1; await g.locator('.ct', has_text='Ghost').locator('button >> nth=0').click(); assert await g.inner_text('#log .day') == 'Yesterday' and await g.locator('#log .msg').count() == 1
    # the switch and the button take it all away
    await g.evaluate("()=>forgetChats(true)"); assert await g.evaluate("()=>!Object.keys(demoChats).length&&!chats.get('channel').some(m=>!m.note)") and await g.locator('.ct').count() == 0
    await g.evaluate("()=>{prefs.keepChat=false;past=null}"); await g.evaluate(say, ['channel', 2, 'Arman_x', 'x']); await g.evaluate(leave); await g.wait_for_timeout(80); assert await g.evaluate("()=>!Object.keys(demoChats).length"); return g
async def log(b):
    g = await page(b); await join(g); await g.evaluate("()=>{chats.set('server',[]);panel('chat',true);tab='server';drawn=null;drawChat();const f=(what,id,name,channel,o={})=>fire('people',{what,id,uid:'u'+id,name,channel,...o});f('joined',50,'Otis','1');f('moved',50,'Otis','3');f('moved',50,'Otis','7');f('moved',51,'Juno','4');f('moved',52,'Mira','4');f('left',51,'Juno','4');f('left',52,'Mira','4',{why:'KickServer',by:'Boss',byUid:'q'})}")
    rows = await g.locator('#log .ev p').all_inner_texts(); assert len(rows) == 4, rows
    assert rows[0].startswith('Otis connected and moved to') and rows[0].count('›') == 1 and rows[1] == 'Juno, Mira moved to Dota 2' and rows[2] == 'Juno disconnected' and '(Boss)' in rows[3], rows
    # an old line stays the same element while others come, and a server message is an ordinary one
    await g.evaluate("()=>{window.e0=$('#log .ev')}"); await g.evaluate("()=>fire('chat',{kind:'server',from:2,name:'Arman_x',text:'hi all'})"); assert await g.evaluate("()=>e0===$('#log .ev')") and await g.locator('#log .msg').count() == 1
    await g.evaluate("()=>{for(let i=0;i<500;i++)note('server','n'+i,'mic')}"); assert await g.locator('#log>*').count() == 400; return g
async def bring(b):
    g = await page(b); await join(g); assert await g.locator('#rooms .who', has_text='Arman_x').locator('.ts').count() == 0 and await g.locator('#rooms .who', has_text='KianBoy').locator('.ts').count() == 1 and await g.locator('#rooms .who.me .ts').count() == 0
    await ctx(g, '#rooms .who[data-id="2"]'); assert 'Invite to Vox' not in await g.inner_text('#pop'); await g.keyboard.press('Escape')
    n = "()=>calls.filter(c=>c[0]==='net'&&c[1].cmd.op==='say').length"; row = g.locator('#pop button', has_text='Invite to Vox I/O'); await ctx(g, '#rooms .who[data-id="5"]'); await row.click(); assert await g.evaluate(n) == 0; await g.click('#dlg .text'); await g.wait_for_timeout(50); assert await g.evaluate(n) == 0, 'asked first'
    await ctx(g, '#rooms .who[data-id="5"]'); await row.click(); await g.click('#dlg .go'); await until(g, "()=>net_().op==='say'"); m = await g.evaluate('net_'); assert m['target'] == 'private' and m['id'] == 5 and '[URL]https://artechio.github.io/vox-io/#a=a' in m['text'] and len(m['text'].encode()) <= 1000
    # the talk key with the microphone off says so, once; a program of an administrator, too
    say = "()=>$('#toasts').textContent"; await g.evaluate("()=>{setMute(true);fire('hotkey','ptt')}"); assert 'Switch it on first' not in await g.evaluate(say); await g.evaluate("()=>{prefs.audio.mode='ptt';fire('hotkey','ptt');fire('hotkey','ptt')}"); assert (await g.evaluate(say)).count('Switch it on first') == 1
    await g.evaluate("()=>{prefs.keys.ptt={vk:1,name:'X'};fire('no_keys',{name:'Dota 2'})}"); assert 'Dota 2' in await g.evaluate(say); return g
async def again_bot(b):
    g = await page(b); await g.evaluate("()=>{botSongs=botAll=3}"); await join(g); await g.click('#panels [data-panel=music]'); assert '3 songs from last time' in await g.inner_text('#pMusic')
    await g.evaluate("()=>fire('music',{state:'on',queue:['Edge'],cur:0,playing:true,live:true,waiting:true,repeat:false,volume:.5,channel:'3'})"); assert 'playing the sound' not in await g.evaluate("()=>$('#toasts').textContent") and 'Waiting for' in await g.inner_text('#mpos'); await g.evaluate("()=>fire('music',{state:'on',queue:['Edge'],cur:0,playing:true,live:true,repeat:false,volume:.5,channel:'3'})"); assert 'playing the sound of' in await g.evaluate("()=>$('#toasts').textContent"); await g.evaluate("()=>fire('music',{state:'on',queue:['Edge'],cur:0,playing:true,live:true,repeat:false,volume:.2,channel:'3'})"); assert await g.evaluate("()=>prefs.botVolume") == .2
    await g.evaluate("()=>fire('music',{state:'off'})"); assert 'One song from last time' in await g.inner_text('#pMusic'); s = g.locator('#pMusic .off button').nth(1); await s.click(); await s.click(); assert await g.evaluate("()=>calls.some(c=>c[0]==='bot_forget')") and 'last time' not in await g.inner_text('#pMusic'); return g
async def reports(b):
    """What a review of 0.20.2 found."""
    g = await page(b); await join(g); st = "(f)=>{const s=structuredClone(demoState);f&&new Function('s',f)(s);fire('state',s)}"; n = "op=>calls.filter(c=>c[0]==='net'&&c[1].cmd.op===op).map(c=>c[1].cmd)"; toasts = "()=>$('#toasts').textContent"
    # a held talk key is let go by the switch of the mode, by the key itself and with the sound
    for end in ("[...modeSeg().children][0].click()", "fire('hotkey','ptt')", "setDeaf(true)"): await g.evaluate("()=>onCommand('talk')"); assert await g.evaluate("()=>latched&&last('latch').on"); await g.evaluate("()=>{" + end + "}"); assert await g.evaluate("()=>!latched&&!last('latch').on"), end
    await g.evaluate("()=>{setDeaf(false);setMode('voice')}")
    # a new name is saved once it is yours, never a refused one
    async def rename(x): await ctx(g, '.who.me'); await g.locator('#pop .text', has_text='Rename').click(); await g.fill('#dlg input', x); await g.click('#dlg .go')
    await rename('  A '); await until(g, "()=>$('#toasts').textContent.includes('at least 3')"); assert await g.evaluate(n, 'rename') == [] and await g.get_attribute('#dlg input', 'maxlength') == '30'
    await rename('Taken'); await until(g, "()=>net_().op==='rename'"); await g.evaluate("()=>fire('error',{code:'ClientNicknameInuse'})"); await g.evaluate(st, "s.clients[0].name='Taken'"); assert await g.evaluate("()=>current.nickname") == 'S'
    await rename('Mine'); await until(g, "()=>net_().name==='Mine'"); await g.evaluate(st); assert await g.evaluate("()=>current.nickname") == 'S'; await g.evaluate(st, "s.clients[0].name='Mine'"); assert await g.evaluate("()=>prefs.servers[0].nickname") == 'Mine'
    # numbers are lent anew while a question stands there: the same person or nobody
    async def ban(): await ctx(g, '.who[data-id="5"]'); await g.locator('#pop .text', has_text='Manage').click(); await g.locator('#pop .del', has_text='Ban').click(); await g.locator('#pop .del').last.click()
    await g.evaluate(st); await ban(); await g.evaluate(st, "s.clients.find(c=>c.id===2).id=50;s.clients.find(c=>c.id===5).id=60;s.clients.find(c=>c.id===50).id=5"); await g.click('#dlg .go'); await until(g, "()=>net_().op==='ban'"); assert (await g.evaluate(n, 'ban'))[0]['id'] == 60
    await g.evaluate(st); await ban(); await g.evaluate(st, "s.clients=s.clients.filter(c=>c.id!==5);s.clients.find(c=>c.id===2).id=5"); await g.click('#dlg .go'); await until(g, "()=>$('#toasts').textContent.includes('left the server')"); assert len(await g.evaluate(n, 'ban')) == 1
    await g.evaluate(st); await ctx(g, '.who[data-id="5"]'); await g.evaluate("()=>fire('status',{state:'reconnecting'})"); assert not await g.evaluate("()=>$('#pop').matches(':popover-open')")
    # nothing is sent, and nothing lost, while the line is down
    k = len(await g.evaluate(n, 'say')); await g.evaluate("()=>{tab='channel';drawChat()}"); await g.fill('#sayIn', 'long one'); await g.press('#sayIn', 'Enter'); assert await g.input_value('#sayIn') == 'long one' and len(await g.evaluate(n, 'say')) == k and 'reconnecting' in await g.evaluate(toasts)
    await g.evaluate("()=>fire('status',{state:'on'})"); await g.evaluate(st); await g.press('#sayIn', 'Enter'); await until(g, "()=>net_().text==='long one'"); assert await g.input_value('#sayIn') == ''
    # half a message stays with its talk, also when the connection is lost or somebody gets another number
    await g.evaluate("()=>openChat(2)"); await g.fill('#sayIn', 'a secret'); await g.click('#chatTabs button >> nth=0'); assert await g.input_value('#sayIn') == ''; await g.fill('#sayIn', 'hi all'); await g.evaluate("()=>openChat(2)"); assert await g.input_value('#sayIn') == 'a secret'
    await g.evaluate(st, "s.clients.find(c=>c.id===2).id=70"); assert await g.evaluate("()=>tab") == 70 and await g.input_value('#sayIn') == 'a secret'; await g.evaluate("()=>fire('status',{state:'off'})"); await g.click('.srv button >> nth=2'); await g.wait_for_timeout(250); assert await g.input_value('#sayIn') == '' and await g.evaluate("()=>tab==='channel'")
    await g.evaluate("()=>fire('status',{state:'off'})"); await join(g); assert await g.input_value('#sayIn') == 'hi all'; await g.evaluate("()=>openChat(2)"); assert await g.input_value('#sayIn') == 'a secret'; await g.fill('#sayIn', '')
    # the newest line is in sight when the chat comes back, and a place further up is kept
    say = "k=>{for(let i=0;i<k;i++)fire('chat',{kind:'channel',from:i%2?2:3,name:'x',text:'line '+i})}"; end = "()=>{const l=$('#log');return l.scrollHeight-l.scrollTop-l.clientHeight}"
    await g.click('#chatTabs button >> nth=0'); await g.evaluate(say, 60); await g.wait_for_timeout(80); await g.click('#panels [data-panel=music]'); await g.wait_for_timeout(80); await g.evaluate(say, 30); await g.click('#panels [data-panel=chat]'); assert await g.evaluate(end) < 5
    await g.evaluate("()=>{$('#log').scrollTop=100}"); await g.wait_for_timeout(80); await g.click('#panels [data-panel=music]'); await g.evaluate(say, 5); await g.click('#panels [data-panel=chat]'); assert await g.evaluate("()=>$('#log').scrollTop") == 100
    # a state between press and release takes no click away, and is drawn right after
    for sel, js, ok in (('#rooms .room >> nth=-2', st, "()=>net_().op==='join'"), ('.ct button >> nth=0', st, "()=>tab===2")):
        await g.locator(sel).hover(); await g.mouse.down(); await g.evaluate(js, "s.clients.push({...s.clients[2],id:90,uid:'late',name:'Late'})"); await g.mouse.up(); await until(g, ok); await until(g, "()=>!!$('.who[data-id=\"90\"]')"); await g.evaluate(st)
    # a notification of somebody who has left opens the talk
    await g.evaluate("()=>{tab='channel';drawChat()}"); await g.evaluate(st, "s.clients=s.clients.filter(c=>c.id!==2)"); await g.evaluate("()=>fire('toast',{k:2,uid:'u2Arman_x',at:current.address})"); assert await g.evaluate("()=>tab") == 2; await g.evaluate(st)
    # a key that is taken is said
    await g.evaluate("()=>{prefs.keys.mute={vk:120,ctrl:false,alt:false,shift:false,name:'F9'};$('#toasts').replaceChildren();document.body.append(window.kb=keyBtn('over'));$('#dlg').replaceChildren(kb);$('#dlg').showModal();kb.click()}"); await g.keyboard.press('F9'); await until(g, "()=>$('#toasts').textContent.includes('F9')&&$('#toasts').textContent.includes('Microphone')"); await g.evaluate("()=>{$('#toasts').replaceChildren();kb.click()}"); await g.keyboard.press('Shift+F9'); await until(g, "()=>prefs.keys.over.shift"); assert await g.evaluate(toasts) == ''; await g.evaluate("()=>$('#dlg').close()"); await g.wait_for_timeout(60)  # its event comes later
    # the bot into a locked channel: the password is asked for once, handed over, and asked for again when it is refused
    await g.evaluate(st, "s.clients[0].channel='8'"); await g.evaluate("()=>{startBot()}"); await g.fill('#dlg input', 'pw'); await g.click('#dlg .go'); await until(g, "()=>last('bot_start')?.password==='pw'"); assert await g.evaluate("()=>!!last('bot_start').name")
    await g.evaluate("()=>{panel('music',true);fire('music',{state:'on',queue:[],cur:null,playing:false,repeat:false,volume:.5,channel:'1'})}"); await g.locator('#pMusic .wide').click(); await until(g, "()=>{const c=last('bot').cmd;return c.op==='come'&&c.channel===8&&c.password==='pw'}")
    await g.evaluate("()=>fire('error',{code:'ChannelInvalidPassword'})"); await g.fill('#dlg input', 'new'); await g.click('#dlg .go'); await until(g, "()=>last('bot').cmd.password==='new'"); await g.evaluate(st); await g.evaluate("()=>{startBot()}"); await until(g, "()=>last('bot_start').password===null")
    # a saved server typed again, spelled another way: its password stays, and a new one counts only after it has worked
    await g.evaluate("()=>{fire('status',{state:'off'});prefs.servers=[{address:'ts.example',nickname:'Old',password:'dpapi:good',title:'T'}]}"); await g.evaluate("()=>enterServer({address:' TS.example ',nickname:'New',password:''})"); assert await g.evaluate("()=>[prefs.servers.length,prefs.servers[0].password,prefs.servers[0].nickname,last('connect').req.password,last('connect').req.address]") == [1, 'dpapi:good', 'New', 'dpapi:good', 'ts.example']
    await g.wait_for_timeout(150); await g.evaluate("()=>{fire('status',{state:'off'});const i=__TAURI__.core.invoke;__TAURI__.core.invoke=(c,a)=>c==='connect'?(calls.push([c,a]),Promise.resolve()):i(c,a);enterServer({address:'ts.example',nickname:'New',password:'dpapi:typo'});fire('status',{state:'off',code:'ServerInvalidPassword'})}"); assert await g.evaluate("()=>[last('connect').req.password,prefs.servers[0].password]") == ['dpapi:typo', 'dpapi:good']
    await g.evaluate("()=>{enterServer({address:'ts.example',nickname:'New',password:'dpapi:next'});fire('status',{state:'on'});fire('state',demoState)}"); assert await g.evaluate("()=>[prefs.servers.length,prefs.servers[0].password,current===prefs.servers[0]]") == [1, 'dpapi:next', True]
    # a typed port reaches the server, since the name alone can lead to another one; the saved password is tried, both keep an entry. Behind a number it is the same place
    await g.evaluate("()=>{fire('status',{state:'off'});enterServer({address:'ts.example:9987',nickname:'New',password:''});fire('status',{state:'on'})}"); assert await g.evaluate("()=>[last('connect').req.address,last('connect').req.password,prefs.servers.map(s=>s.address).join()]") == ['ts.example:9987', 'dpapi:next', 'ts.example,ts.example:9987']
    await g.evaluate("()=>{fire('status',{state:'off'});prefs.servers=[{address:'192.0.2.1',nickname:'Old',password:''}];enterServer({address:'192.0.2.1:9987',nickname:'New',password:''});fire('status',{state:'on'})}"); assert await g.evaluate("()=>[last('connect').req.address,prefs.servers.length]") == ['192.0.2.1', 1]; return g
async def loose(b):
    # what was found in a second hunt for bugs
    g = await page(b); await join(g); nets = "()=>calls.filter(c=>c[0]==='net').map(c=>c[1].cmd)"; toasts = "()=>$('#toasts').textContent"
    lose = "()=>fire('status',{state:'reconnecting'})"; again = "ids=>{fire('status',{state:'on'});const s=structuredClone(demoState);s.me=ids[s.me]??s.me;for(const c of s.clients)c.id=ids[c.id]??c.id;fire('state',s)}"; own = "f=>{const o=__TAURI__.core.invoke;const g=eval(f);__TAURI__.core.invoke=(c,a)=>g(c,a)??o(c,a)}"
    # a talk that is opened while the line is lost belongs to the person, not to the number
    await g.evaluate("()=>{prefs.people['u5KianBoy']={name:'',was:'KianBoy'};panel('people',true)}"); await g.evaluate(lose); await g.locator('.pal button >> nth=0').click()
    assert await g.evaluate("()=>[tab<0,chatName(tab)]") == [True, 'KianBoy']; await g.fill('#sayIn', 'for Kian'); await g.evaluate(again, {'5': 50, '2': 5}); assert await g.evaluate("()=>[tab,chatName(tab),$('#sayIn').value]") == [50, 'KianBoy', 'for Kian']
    # the same from the bell, also when the person has left; without an id there is nothing to open then
    await g.evaluate("()=>{fire('state',demoState);closeChats([...chats.keys()].filter(k=>typeof k==='number'));panel('music',true)}"); await g.evaluate(f"()=>({PM})(5,'KianBoy','keep me')"); await g.evaluate("()=>{closeChats([5]);const s=structuredClone(demoState);s.clients=s.clients.filter(c=>c.id!==5);fire('state',s)}")
    await g.click('#bellBtn'); await g.locator('#bell li button').click(); assert await g.evaluate("()=>[tab<0,chatName(tab),chats.get(tab).at(-1).text]") == [True, 'KianBoy', 'keep me']; assert await g.evaluate("()=>[canTalk({k:77}),canTalk({k:2}),canTalk({uid:'x'}),(lost=true,canTalk({k:2})),(lost=false)]") == [False, True, False, False, False]
    # a notice that comes between press and release does not eat the click
    await g.evaluate("()=>{fire('state',demoState);closeChats([...chats.keys()].filter(k=>typeof k==='number'));notices.length=0;panel('music',true)}"); await g.evaluate(f"()=>({PM})(2,'Arman_x','psst')"); await g.click('#bellBtn'); await g.locator('#bell li button').hover(); await g.mouse.down(); await g.evaluate("()=>fire('chat',{kind:'channel',from:3,name:'N',text:'noise'})"); assert await g.locator('#bell li').count() == 1; await g.mouse.up(); await until(g, "()=>tab===2&&!bellOpen()")
    await g.evaluate("()=>panel('music',true)"); await g.click('#bellBtn'); await g.locator('#bell h2').hover(); await g.mouse.down(); await g.evaluate("()=>fire('chat',{kind:'channel',from:3,name:'N',text:'late'})"); await g.mouse.up(); await until(g, "()=>$('#bell').textContent.includes('late')"); await g.keyboard.press('Escape')
    # deleting the chats empties the bell, and a file that stays is said
    await g.evaluate("()=>forgetChats(true)"); assert await g.evaluate("()=>notices.length") == 0; await g.evaluate(own, "(c)=>c==='chats_forget'&&!window.fine?Promise.reject('in use'):undefined"); assert await g.evaluate("()=>forgetChats(true).then(()=>'gone',e=>e)") == 'in use'
    await g.evaluate("()=>{cfgTab='safe';$('#toasts').replaceChildren();openSettings()}"); await g.locator('#cfg button', has_text='Clear chats').click(); await g.click('#dlg .go'); await until(g, "()=>$('#toasts').textContent.includes(\"couldn't be deleted\")"); await g.evaluate("()=>{fine=true;$('#cfg').close();$('#toasts').replaceChildren()}")
    # muted while deaf: hearing the others again leaves the microphone closed
    await g.evaluate("()=>{onCommand('deaf');onCommand('mute');onCommand('undeaf')}"); assert await g.evaluate("()=>[muted,deaf]") == [True, False]; await g.evaluate("()=>{setMute(false);setDeaf(true);setDeaf(false)}"); assert not await g.evaluate("()=>muted")
    # the bot stays silent for its owner over a lost line, and its slider does not undo that
    await g.evaluate("()=>{prefs.botName='بات موزیک';calls.length=0;fire('music',{state:'on',queue:['app'],cur:0,playing:true,live:true,repeat:false,volume:.5,channel:'3'})}"); vol = "()=>calls.filter(c=>c[1]?.cmd?.op==='volume').map(c=>[c[1].cmd.id,c[1].cmd.volume])"; assert await g.evaluate(vol) == [[4, 0]]
    await g.evaluate(lose); await g.evaluate("()=>fire('music',{...music,live:false})"); await g.evaluate("()=>fire('music',{...music,live:true})"); await g.evaluate(again, {}); assert (await g.evaluate(vol))[-1] == [4, 0] and len(await g.evaluate(vol)) == 2
    await g.evaluate("()=>{person(4,$('#mic'));const r=$('#pop input[type=range]');r.value=80;r.oninput({target:r})}"); assert len(await g.evaluate(vol)) == 2 and await g.evaluate("()=>prefs.volumes[peers.get(4).uid]") == .8; await g.evaluate("()=>{$('#pop').hidePopover();fire('music',{state:'off'})}")
    # F5 and Ctrl+R stay with us
    assert await g.evaluate("()=>[[116,0,0],[82,1,0],[82,1,1],[82,0,0],[67,1,0]].map(([keyCode,ctrlKey,shiftKey])=>!body.dispatchEvent(new KeyboardEvent('keydown',{keyCode,ctrlKey:!!ctrlKey,shiftKey:!!shiftKey,bubbles:true,cancelable:true})))") == [True, True, True, False, False]
    # the address of an invitation is copied, not its words
    link = 'https://artechio.github.io/vox-io/#a=x.example&c=3&r=Room'; await g.evaluate("l=>{panel('chat',true);tab='channel';drawChat();fire('chat',{kind:'channel',from:2,name:'Arman_x',text:'come '+l})}", link); await ctx(g, '#log .msg a >> nth=-1'); await g.locator('#pop .text', has_text='Copy link').click(); assert await g.evaluate("()=>navigator.clipboard.readText()") == link
    # a short heading in Persian is a heading, signs are a line
    await g.evaluate("()=>{const s=structuredClone(demoState);s.channels=['چت','گپ','---','─','🎮','VIP'].map((t,i)=>({...s.channels[0],id:'9'+i,name:'[cspacer'+i+']'+t})).concat(s.channels);fire('state',s)}"); assert await g.evaluate("()=>[...document.querySelectorAll('.spacer')].slice(0,6).map(e=>e.textContent)") == ['چت', 'گپ', '', '', '🎮', 'VIP']; await g.evaluate("()=>fire('state',demoState)")
    # what the server refused comes back into the field, before what was begun since; long texts in their order; into its own talk
    await g.fill('#sayIn', 'no way'); await g.press('#sayIn', 'Enter'); n = await g.evaluate("()=>last('net').cmd.no"); await g.fill('#sayIn', 'next'); await g.evaluate("no=>{$('#toasts').replaceChildren();fire('said',{no,code:'ClientIsFlooding',detail:''})}", n); assert n > 0 and await g.input_value('#sayIn') == 'no way\nnext' and 'Too fast' in await g.evaluate(toasts); await g.evaluate("no=>fire('said',{no,code:'x'})", n); assert await g.input_value('#sayIn') == 'no way\nnext'
    long = 'word ' * 450; await g.fill('#sayIn', long); await g.press('#sayIn', 'Enter'); await until(g, "n=>last('net').cmd.no===n+3", n); await g.evaluate("n=>{fire('said',{no:n+3,code:'x'});fire('said',{no:n+1,code:'x'});fire('said',{no:n+2,code:'x'})}", n); assert await g.input_value('#sayIn') == long.strip(); await g.fill('#sayIn', '')
    # several messages keep their order, are told once, and do not come back again after they were sent anew
    async def three():
        for t in ('one', 'two', 'three'): await g.fill('#sayIn', t); await g.press('#sayIn', 'Enter')
        await g.evaluate("()=>$('#toasts').replaceChildren()"); return await g.evaluate("()=>last('net').cmd.no-2")
    n = await three(); await g.fill('#sayIn', 'next'); await g.evaluate("n=>[0,1,2].forEach(i=>fire('said',{no:n+i,code:'offline'}))", n); assert await g.input_value('#sayIn') == 'one\ntwo\nthree\nnext' and await g.evaluate("()=>$('#toasts').children.length") == 1
    n = await three(); await g.evaluate("n=>fire('said',{no:n,code:'offline'})", n); assert await g.input_value('#sayIn') == 'one'; await g.press('#sayIn', 'Enter'); await g.evaluate("n=>[2,1].forEach(i=>fire('said',{no:n+i,code:'offline'}))", n); assert await g.input_value('#sayIn') == 'two\nthree'; await g.fill('#sayIn', '')
    await g.evaluate("()=>openChat(2)"); await g.fill('#sayIn', 'private'); await g.press('#sayIn', 'Enter'); await g.evaluate("()=>{const no=last('net').cmd.no;tab='channel';drawChat();fire('said',{no,code:'x'})}"); assert await g.input_value('#sayIn') == ''; await g.evaluate("()=>openChat(2)"); assert await g.input_value('#sayIn') == 'private'; await g.fill('#sayIn', '')
    # the rest of a long text does not go out into a lost line
    await g.fill('#sayIn', long); await g.evaluate("()=>{calls.length=0}"); await g.press('#sayIn', 'Enter'); await g.evaluate(lose); await g.wait_for_timeout(900); assert len([c for c in await g.evaluate(nets) if c['op'] == 'say']) == 1 and (await g.input_value('#sayIn')).startswith('word') and (await g.input_value('#sayIn')) in long and "wasn't sent" in await g.evaluate(toasts); await g.fill('#sayIn', ''); await g.evaluate(again, {})
    # a device that is away: said once, and it stands in the settings
    await g.evaluate("()=>{$('#toasts').replaceChildren();fire('device',{input:'Webcam',output:null})}"); assert 'Webcam' in await g.evaluate(toasts); await g.evaluate("()=>{cfgTab='sound';openSettings()}"); await until(g, "()=>$('.standin[data-k=input]')?.textContent.includes('Webcam')&&$('.standin[data-k=output]').hidden"); await g.evaluate("()=>{fire('device',{input:null,output:null})}"); assert await g.evaluate("()=>$('.standin').hidden"); await g.evaluate("()=>$('#cfg').close()")
    # two teams: the numbers of now, whoever it is by then
    await g.evaluate("()=>{home=null;teams();calls.length=0}"); two = await g.evaluate("()=>[...document.querySelectorAll('.teams section:nth-child(2) button')].map(b=>peers.get(+b.dataset.id).uid)"); await g.evaluate(lose); await g.evaluate(again, {'1': 101, '2': 10, '3': 103, '5': 105, '10': 2}); await g.evaluate("()=>{calls.length=0}"); await g.click('#dlg .go')
    await until(g, "n=>calls.filter(c=>['move','join'].includes(c[1]?.cmd?.op)).length===n", len(two)); assert sorted(await g.evaluate("()=>calls.filter(c=>['move','join'].includes(c[1]?.cmd?.op)).map(c=>peers.get(c[1].cmd.id??state.me).uid)")) == sorted(two); await until(g, "()=>!moving"); await g.evaluate("()=>{fire('state',demoState);teams();calls.length=0}"); await g.evaluate(lose); await g.click('#dlg .go'); await g.wait_for_timeout(50); assert await g.evaluate("()=>calls.filter(c=>c[0]==='net').length") == 0; await g.evaluate(again, {})
    # a high security level can be given up
    await g.evaluate("()=>{fire('status',{state:'off'});calls.length=0;fire('status',{state:'identity',level:26})}"); assert '26' in await g.inner_text('#helloMsg'); await g.locator('#helloMsg button').click(); assert await g.evaluate("()=>calls.some(c=>c[0]==='disconnect')"); await g.evaluate("()=>fire('status',{state:'off'})"); assert await g.inner_text('#helloMsg') == '' and await g.evaluate("()=>!$('#goBtn').disabled&&!leaving")
    # refused by a server that is not saved: nothing has to be typed again, and a good password waits
    hold = "(c,a)=>c==='connect'?(calls.push([c,a]),Promise.resolve()):undefined"; await g.evaluate(own, hold); F = "()=>['address','nickname','password'].map(n=>$('#connect')[n].value).concat(document.activeElement.name||'')"
    await g.evaluate("()=>{enterServer({address:'new.example',nickname:'Ali',password:'dpapi:pw'});fire('status',{state:'off',code:'ClientNicknameInuse'})}"); assert await g.evaluate(F) == ['new.example', 'Ali', '', 'nickname']; await g.fill('#connect [name=nickname]', 'Ali2'); await g.click('#goBtn'); await until(g, "()=>{const r=last('connect').req;return r.nickname==='Ali2'&&r.password==='dpapi:pw'}")
    await g.evaluate("()=>fire('status',{state:'off',code:'ServerInvalidPassword'})"); assert await g.evaluate(F) == ['new.example', 'Ali2', '', 'password']; await g.click('#goBtn'); await until(g, "()=>last('connect').req.password===''"); await g.evaluate("()=>{fire('status',{state:'off'});$('#connect').reset();join(prefs.servers[0]);fire('status',{state:'off',code:'Timeout'})}"); assert (await g.evaluate(F))[:2] == ['', '']
    # an invitation asks again, with what was typed; also for a saved server the name then
    await g.evaluate("()=>openInvite('https://artechio.github.io/vox-io/#a=inv.example&c=8&r=Den&w=sr')"); await g.fill('#dlg [name=nickname]', 'Ali'); await g.fill('#dlg [name=password]', 'pw'); await g.fill('#dlg [name=key]', 'k'); await g.click('#dlg .go'); await until(g, "()=>last('connect').req.address==='inv.example'&&!!going"); await g.evaluate("()=>fire('status',{state:'off',code:'ClientNicknameInuse'})")
    await until(g, "()=>$('#dlg').open"); assert await g.locator('#dlg input').count() == 1 and 'taken' in await g.inner_text('#dlg .why'); await g.fill('#dlg input', 'Ali3'); await g.click('#dlg .go'); await until(g, "()=>{const r=last('connect').req;return r.nickname==='Ali3'&&r.password==='dpapi:00'&&going?.key==='k'&&going.channel==='8'}")
    await g.evaluate("()=>fire('status',{state:'off',code:'Timeout'})"); await until(g, "()=>$('#dlg').open"); await g.evaluate("()=>$('#dlg').close()"); await g.evaluate("()=>{prefs.servers[0].nickname='Old';openInvite('https://artechio.github.io/vox-io/#a=a&c=1&r=R')}"); assert await g.locator('#dlg input').count() == 0; await g.click('#dlg .go'); await until(g, "()=>!!going"); await g.evaluate("()=>fire('status',{state:'off',code:'ClientNicknameInuse'})"); await until(g, "()=>$('#dlg').open"); assert await g.input_value('#dlg [name=nickname]') == 'Old'; await g.fill('#dlg input', 'New'); await g.click('#dlg .go'); await until(g, "()=>last('connect').req.nickname==='New'&&prefs.servers[0].nickname==='New'")
    # the password typed after a refusal stays, also when the next one is about something else; the one in the link was wrong
    await g.evaluate(own, "(c,a)=>c==='protect'?Promise.resolve('dpapi:'+a.text):undefined"); tried = "p=>{const r=last('connect').req;return r.address==='pw.example'&&r.password==='dpapi:'+p&&!!going}"; await g.evaluate("()=>{fire('status',{state:'off'});openInvite('https://artechio.github.io/vox-io/#a=pw.example&p=old')}"); await g.fill('#dlg [name=nickname]', 'Ali'); await g.click('#dlg .go'); await until(g, tried, 'old')
    await g.evaluate("()=>fire('status',{state:'off',code:'ServerInvalidPassword'})"); await until(g, "()=>$('#dlg').open"); await g.fill('#dlg [name=password]', 'right'); await g.click('#dlg .go'); await until(g, tried, 'right')
    await g.evaluate("()=>{calls.length=0;fire('status',{state:'off',code:'ClientNicknameInuse'})}"); await until(g, "()=>$('#dlg').open"); await g.fill('#dlg [name=nickname]', 'Ali2'); await g.click('#dlg .go'); await until(g, "()=>last('connect')?.req.nickname==='Ali2'"); assert await g.evaluate("()=>last('connect').req.password") == 'dpapi:right'
    # no microphone from the start: asked for, since the only event came before the page listened
    m = await page(b); h = await (c := m.context).new_page(); h.errs = m.errs; await h.add_init_script("window.demoPrefs={guided:true,toured:true,led:true,lang:'en',theme:'artech',servers:[]};window.demoMicState={db:-100,tx:false,inOk:false,outOk:true,who:3,device:{input:null,output:'Speakers'}}"); await h.add_init_script(path=str(R/'test/mock.js')); await h.goto(f'file://{R}/ui/index.html'); await until(h, "()=>mic.inOk===false&&standIn.output==='Speakers'&&$('#micText').textContent.includes('No microphone')")
    await until(h, "()=>$('#wave .nomic').offsetHeight>0&&$('#wave .nomic').textContent.includes(\"didn't open\")"); await h.evaluate("()=>{guide()}"); await h.click('#guide .lang >> nth=0'); await until(h, "()=>$('#guide .nomic').offsetHeight>0"); await h.click('#guide .nomic button'); assert await h.evaluate("()=>calls.some(c=>c[0]==='mic_windows')"); await h.evaluate("()=>fire('mic',{db:-60,tx:false,inOk:true,who:3})"); await until(h, "()=>$('#guide .nomic').hidden&&$('#wave .nomic').hidden"); return g
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files'])
        async def run(f):
            try: g = await f(b); return f'{f.__name__}: {"ok" if not g.errs else g.errs}'
            except Exception as e:
                import traceback; t = traceback.extract_tb(e.__traceback__); l = [x for x in t if x.filename == __file__][-1]; return f'{f.__name__}: FAILED line {l.lineno} {str(e)[:300]}'
        print('\n'.join(await asyncio.gather(*map(run, (f for f in (chat, bell, keep, log, bring, again_bot, show, rail, rooms, admin, settings, logo, hear, voice, support, board, over, dock, mini, face, people, bright, studio, check, start, friends, whisper, vote, teams, fits, news, default, blame, shots, music, stats, desk, invite, back, repairs, loose, reports) if not sys.argv[1:] or f.__name__ in sys.argv))))); await b.close()
if __name__ == "__main__": asyncio.run(main())
