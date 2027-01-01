"""The real page on the real engine against a real server, two people at once. Only the shell of Windows is missing.

    cargo build -p voxio-core --example live
    python3 test/live.py [names]

Only for a server of its own on this machine: it makes and deletes channels, groups and bans and changes what everybody may do. `LIVE_QUERY` is the password of `serveradmin`; what the page did is looked up there, past our own code.
`LIVE_SOUND` is the socket of a PulseAudio with the null sinks Boss_in, Boss_out, Guest_in … as microphones and ears; without it nothing can be heard, so `talking`, `voice`, `doctor` and `bot` are left out."""
import array, asyncio, atexit, json, math, os, pathlib, signal, socket, struct, subprocess, sys, tempfile, time, wave
from playwright.async_api import async_playwright
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from features import R, ctx, page, until
AT, TMP = os.environ.get('LIVE_AT', '127.0.0.1:9987'), pathlib.Path(tempfile.mkdtemp(prefix='voxio-live-'))
SOUND = os.environ.get('LIVE_SOUND', '')
PX = "([w,h,c])=>{const q=document.createElement('canvas');q.width=w;q.height=h;const x=q.getContext('2d');x.fillStyle=c;x.fillRect(0,0,w,h);x.fillStyle='#fff';x.fillRect(w/4,h/4,w/2,h/2);return q.toDataURL()}"

class Query:
    """ServerQuery, plain. Every question waits for its answer."""
    def __init__(s):
        s.s = socket.create_connection((AT.split(':')[0], 10011), 5); s.s.settimeout(5); s.b = b''; s.line(); s.line(); s('login serveradmin ' + os.environ.get('LIVE_QUERY', 'localtest')); s('use port=' + AT.split(':')[1])
    def line(s):
        while b'\n\r' not in s.b:
            d = s.s.recv(1 << 16)
            if not d: raise EOFError
            s.b += d
        l, s.b = s.b.split(b'\n\r', 1); return l.decode()
    def __call__(s, q):
        plain = lambda t: t.replace('\\s', ' ').replace('\\p', '|').replace('\\/', '/').replace('\\\\', '\\'); s.s.sendall((q + '\n').encode()); out = []
        while True:
            l = s.line()
            if l.startswith('error '):
                n = l.split('id=')[1].split()[0]
                if n not in ('0', '1281'): raise RuntimeError(q + ': ' + plain(l))
                return [{k: plain(v) for k, _, v in (p.partition('=') for p in r.split())} for r in '|'.join(out).split('|')] if out else []
            if l: out.append(l)

class One:
    """A page and the engine behind it."""
    async def start(s, b, name, lang='en'):
        s.b, s.name, s.events, s.broken, s.waits, s.no = b, name, [], [], {}, 0; s.err = open(TMP / f'{name}.log', 'w'); s.line = open(TMP / f'{name}.lines', 'w'); s.up, s.down = [], TMP / name; s.down.mkdir(exist_ok=True)
        s.p = await asyncio.create_subprocess_exec(str(R / 'target/debug/examples/live'), stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=s.err, limit=1 << 26, env={**os.environ, **(dict(PULSE_SERVER='unix:' + SOUND, PULSE_SINK=name + '_out', PULSE_SOURCE=name + '_in.monitor') if SOUND else {})})
        s.g = g = await page(b, lang, 'artech', json.dumps([{'address': AT, 'nickname': name, 'title': 'Test'}])); await g.context.expose_binding('live', lambda _, c, a: s.call(c, a))
        # Everything about the server goes to the engine; the rest stays with the stand-in.
        await g.evaluate("""()=>{const own=window.__TAURI__.core.invoke,real=new Set(['connect','disconnect','net','mutes','set_audio','whisper_to','file_send','file_save','again','talk_take','talk_play','talk_hush','talk_keep','talk_drop','talk_gone','bot_start','bot_stop','bot','who_is_on','fx','fx_stop','set_face','mic_trace']);
          window.__TAURI__.core.invoke=async(c,a)=>{if(!real.has(c))return own(c,a);calls.push([c,a]);const r=await live(c,a||{});if(r?.refused!==undefined)throw r.refused;return r}}""")
        asyncio.create_task(s.read()); return s
    async def read(s):
        async for l in s.p.stdout:
            n, v = json.loads(l); s.note('<', n, v)
            if n == 'answer': s.waits.pop(v[0]).set_result(v[1]); continue
            s.events.append((n, v)); n == 'broken' and s.broken.append(v)
            try: await s.g.evaluate('([n,v])=>fire(n,v)', [n, v])
            except Exception as e: s.g.errs.append(f'{n}: {e}')
    def note(s, *a): a[1] == 'mic' or print(f'{time.time() % 1000:.3f}', *(json.dumps(x, ensure_ascii=False)[:400] for x in a), file=s.line, flush=True)
    async def call(s, c, a):
        if c == 'file_send':
            for f in s.up: await s.call_('file_send', {**a, 'local': str(f)})
            return None
        if c == 'file_save': a = {**a, 'local': str(s.down / a['path'].split('/')[-1])}
        return await s.call_(c, a)
    async def call_(s, c, a):
        s.note('>', c, a); s.no += 1; f = s.waits[s.no] = asyncio.get_running_loop().create_future(); s.p.stdin.write((json.dumps({'c': c, 'a': a, 'no': s.no}) + '\n').encode()); return await asyncio.wait_for(f, 15)
    async def join(s):
        await s.g.evaluate("()=>{window.$$n=x=>document.querySelectorAll(x).length;window.told=[];if(!window.toast0){window.toast0=toast;toast=(...x)=>{told.push(String(x[0]));return toast0(...x)}}}")
        await s.g.evaluate("()=>enterServer(prefs.servers[0])"); await until_(lambda: s.g.evaluate("()=>!!state&&!!mine()"), 'joined', 20)
    async def leave(s): await s.g.evaluate("()=>call('disconnect')"); await asyncio.sleep(.8)
    async def menu(s, sel, text): await ctx(s.g, sel); await s.g.locator('#pop .text', has_text=text).first.click()
    async def shut(s): await s.g.evaluate("()=>{if($('#dlg').open)$('#dlg').close();$('#toasts').replaceChildren()}")
    def room(s, name): return s.g.evaluate("n=>state.channels.find(c=>c.name===n)?.id", name)
    async def row(s, name): return f'.room[data-room="{await s.room(name)}"]'
    async def end(s): s.p.stdin.write(b'{"c":"quit"}\n'); await asyncio.wait_for(s.p.wait(), 5)

async def until_(f, what='', t=8):
    end = time.time() + t; last = None
    while time.time() < end:
        try:
            v = f(); v = await v if asyncio.iscoroutine(v) else v
            if v: return v
            last = v
        except (AssertionError, TypeError, KeyError, IndexError, StopIteration) as e: last = repr(e)
        await asyncio.sleep(.1)
    raise AssertionError(f'never: {what} (last {last})')
async def pull(g, a, b, there, **k):
    # The browser without a screen now and then loses the release; the page has to live with that, and does.
    for n in range(3):
        await asyncio.sleep(.3); await g.locator(a).drag_to(g.locator(b), **k)
        try: return await until_(there, 'dragged', 1.5)
        except AssertionError:
            if n == 2: raise
P = lambda n: f'[data-perm={n}]'
async def put(g, sel, v): await g.fill(sel, v); await g.press(sel, 'Tab')
def chan(q, n): return next(c for c in q('channellist -topic -flags -voice -icon -limits') if c['channel_name'] == n)
def person(q, n): return next(c for c in q('clientlist -uid -groups -voice') if c['client_nickname'] == n)

async def channels(q, a, u):
    """Making, changing, moving, deleting."""
    g = a.g
    if await a.room('Dota'): await a.menu(await a.row('Games'), 'Delete channel'); await g.click('#dlg .go'); await until_(lambda: g.evaluate("()=>!state.channels.some(c=>c.name==='Dota')"), 'deleted with what is inside')
    for n in ('Quiet', 'Locked'):
        if await a.room(n): await a.menu(await a.row(n), 'Delete channel'); await g.click('#dlg .go'); await until_(lambda: g.evaluate("n=>!state.channels.some(c=>c.name===n)", n), n)
    for name, inside in (('Games', None), ('Dota', 'Games'), ('Quiet', None), ('Locked', None)):
        await a.menu(await a.row(inside or 'Default Channel'), 'New channel inside' if inside else 'New channel below'); await until(g, "()=>$('.wideform')&&$('#dlg').open"); await g.fill('.wideform input >> nth=0', name); await g.fill('.wideform input >> nth=1', 'About ' + name)
        if name == 'Locked': await g.fill('.wideform input[type=password]', 'sesame')
        await g.locator('.wideform select').first.select_option('perm'); await g.click('#dlg .go'); await until_(lambda: a.room(name), name); await until(g, "()=>!$('#dlg').open")
    d = chan(q, 'Dota'); assert d['pid'] == chan(q, 'Games')['cid'] and d['channel_topic'] == 'About Dota' and d['channel_flag_permanent'] == '1', d; assert chan(q, 'Locked')['channel_flag_password'] == '1'
    await a.menu(await a.row('Dota'), 'Edit channel'); await until(g, "()=>$('.wideform')"); await g.fill('.wideform textarea', 'hello [b]there[/b]'); await g.fill('.wideform input >> nth=1', 'سلام | دنیا'); await g.click('#dlg .go'); await until_(lambda: chan(q, 'Dota')['channel_topic'] == 'سلام | دنیا', 'topic')
    assert 'hello [b]there' in q(f"channelinfo cid={chan(q, 'Dota')['cid']}")[0]['channel_description']
async def drag(q, a, u):
    """Channels and people with the mouse, and back."""
    g = a.g; order = lambda: [c['channel_name'] for c in q('channellist')]; was = order(); par = lambda n: chan(q, n)['pid']; back = lambda: g.evaluate("()=>[...document.querySelectorAll('.toast .text')].at(-1).click()")
    await pull(g, await a.row('Quiet'), await a.row('Locked'), lambda: order().index('Quiet') < order().index('Locked'), target_position={'x': 40, 'y': 2}); await until(g, "()=>$('.toast .text')"); await back(); await until_(lambda: order() == was, 'undone')
    await a.shut(); await pull(g, await a.row('Quiet'), await a.row('Games'), lambda: par('Quiet') == chan(q, 'Games')['cid']); await until_(lambda: u.g.evaluate("()=>{const c=n=>state.channels.find(x=>x.name===n);return c('Quiet').parent===c('Games').id}"), 'the other one sees it')
    await until(g, "()=>$('.toast .text')"); await back(); await until_(lambda: order() == was and par('Quiet') == '0', 'undone again')
    who = await g.evaluate("n=>state.clients.find(c=>c.name===n).id", u.name); await pull(g, f'.who[data-id="{who}"]', await a.row('Dota'), lambda: person(q, u.name)['cid'] == chan(q, 'Dota')['cid'])
    # a user may not move channels, and is told so
    await u.shut(); await u.g.evaluate("()=>{const c=n=>state.channels.find(x=>x.name===n);putRoom(c('Quiet'),{parent:'0',after:'0'})}"); await until(u.g, "()=>$('#toasts').textContent.length>5"); assert order() == was; print('   refused:', await u.g.inner_text('#toasts'))
async def groups(q, a, u):
    """Server groups: make, rename, permissions, members, delete."""
    g = a.g; find = lambda n: next((x for x in q('servergrouplist') if x['name'] == n and x['type'] == '1'), None); await g.evaluate("()=>{deskTab='groups';manage()}"); await until(g, "()=>$('.desk .line input')"); [q(f"servergroupdel sgid={x['sgid']} force=1") for x in q('servergrouplist') if x['type'] == '1' and x['name'] in ('Mods', 'Helpers', 'Mods3')]; [q(f"channelgroupdel cgid={x['cgid']} force=1") for x in q('channelgrouplist') if x['name'] == 'Captain']; await asyncio.sleep(.5); base = (await g.evaluate("()=>state.sgroups.find(x=>x.name==='Normal').id"))
    await g.fill('.line input', 'Mods'); await g.select_option('.line select', str(base)); await g.click('.line .key'); await until_(lambda: find('Mods'), 'copied'); row = g.locator('.desk .idn', has_text='Mods'); await until_(lambda: row.count(), 'shown')
    await row.locator('.text', has_text='Rename').click(); await g.fill('#dlg input', 'Helpers'); await g.click('#dlg .go'); await until_(lambda: find('Helpers') and not find('Mods'), 'renamed'); n = find('Helpers')['sgid']; row = g.locator('.desk .idn', has_text='Helpers'); await until_(lambda: row.count(), 'shown again')
    await row.locator('.text', has_text='Permissions').click(); await until(g, "()=>document.querySelectorAll('.can').length>5"); await g.locator('#dlg > .acts .text', has_text='Advanced').click(); await until(g, "()=>document.querySelectorAll('.perm').length>40"); have = lambda p: next((x for x in q(f'servergrouppermlist sgid={n} -permsid') if x['permsid'] == p), None)
    assert await g.input_value(P('i_client_talk_power') + ' > input') == (have('i_client_talk_power') or {}).get('permvalue', ''), 'shows another number than the server has'
    await put(g, P('i_client_ban_power') + ' > input', '40'); await until_(lambda: have('i_client_ban_power')['permvalue'] == '40', 'number'); await g.select_option(P('b_client_ban_list') + ' select', '1'); await until_(lambda: have('b_client_ban_list')['permvalue'] == '1', 'yes')
    await g.click(P('i_client_ban_power') + ' .text'); await put(g, P('i_client_ban_power') + ' .extra input[type=number]', '60'); await until_(lambda: have('i_needed_modify_power_client_ban_power')['permvalue'] == '60', 'grant')
    for i, f in enumerate(('permskip', 'permnegated')): await g.locator(P('i_client_ban_power') + ' .extra input.sw').nth(i).click(); await until_(lambda: have('i_client_ban_power')[f] == '1', f)
    await put(g, P('i_client_ban_power') + ' > input', ''); await until_(lambda: not have('i_client_ban_power'), 'taken away'); assert have('i_needed_modify_power_client_ban_power')
    # opened again it shows what the server has
    await g.locator('#dlg > .acts .text', has_text='Back').click(); await until(g, "()=>document.querySelectorAll('.can').length>5"); await g.locator('#dlg > .acts .text', has_text='Back').click(); await until_(lambda: row.count(), 'back'); await row.locator('.text', has_text='Permissions').click(); await until(g, "()=>document.querySelectorAll('.can').length>5"); await g.locator('#dlg > .acts .text', has_text='Advanced').click(); await until(g, "()=>document.querySelectorAll('.perm').length>40"); assert await g.input_value(P('b_client_ban_list') + ' select') == '1' and await g.input_value(P('i_client_ban_power') + ' > input') == ''; await g.click('.finder .seg button >> nth=2'); assert await g.locator('.perm').count() > 200
    await g.locator('#dlg > .acts .text', has_text='Back').click(); await until(g, "()=>document.querySelectorAll('.can').length>5"); await g.locator('#dlg > .acts .text', has_text='Back').click(); await until_(lambda: row.count(), 'back'); await row.locator('.text', has_text='Members').click(); await until(g, "()=>$('.line select')"); db = person(q, u.name)['client_database_id']; await g.select_option('.line select', 'd' + db); await g.click('.line .key'); inn = lambda: any(x.get('cldbid') == db for x in q(f'servergroupclientlist sgid={n}')); await until_(inn, 'member'); await until_(lambda: u.g.evaluate("()=>mine().groups.includes('Helpers')"), 'told')
    m = g.locator('.desk .idn', has_text=u.name); await until_(lambda: m.count(), 'in the list'); await m.locator('.del').click(); await m.locator('.del').click(); await until_(lambda: not inn(), 'out')
    await g.click('#dlg > .acts .text'); await until_(lambda: row.count(), 'back'); await asyncio.sleep(.6); await row.locator('.del').click(); await row.locator('.del').click(); await until_(lambda: not find('Helpers'), 'deleted'); await until_(lambda: g.evaluate("()=>!state.sgroups.some(x=>x.name==='Helpers')"), 'gone from the page'); await a.shut()
async def roles(q, a, u):
    """Channel groups, and what holds in one channel."""
    g = a.g; cid, db = chan(q, 'Dota')['cid'], person(q, u.name)['client_database_id']; await g.evaluate("()=>{deskTab='roles';manage()}"); await until(g, "()=>$('.desk .line input')"); await g.fill('.line input', 'Captain'); await g.click('.line .key'); await until_(lambda: any(x['name'] == 'Captain' for x in q('channelgrouplist')), 'made'); await until_(lambda: g.evaluate("()=>state.cgroups.some(x=>x.name==='Captain')"), 'known'); await a.shut()
    await a.menu(await a.row('Dota'), 'Channel roles'); await until(g, "()=>$('.line select')"); await g.select_option('.line select >> nth=0', 'd' + db); await g.select_option('.line select >> nth=1', label='Captain'); await g.click('.line .key'); has = lambda: next((x['cgid'] for x in q(f'channelgroupclientlist cid={cid}') if x.get('cldbid') == db), None); cap = next(x['cgid'] for x in q('channelgrouplist') if x['name'] == 'Captain'); await until_(lambda: has() == cap, 'given')
    line = g.locator('.desk .idn', has=g.locator('b', has_text=u.name)); await until_(lambda: line.count(), 'listed'); await line.locator('.text', has_text='Permissions').first.click(); await until(g, "()=>document.querySelectorAll('.perm').length>40"); there = lambda: {x.get('permsid'): x for x in q(f'channelclientpermlist cid={cid} cldbid={db} -permsid')}
    await put(g, P('i_client_talk_power') + ' > input', '33'); await until_(lambda: there()['i_client_talk_power']['permvalue'] == '33', 'only here'); await g.click(P('i_client_talk_power') + ' .text'); await put(g, P('i_client_talk_power') + ' .extra input[type=number]', '50'); await until_(lambda: there()['i_needed_modify_power_client_talk_power']['permvalue'] == '50', 'its grant')
    await g.click('#dlg > .acts .text'); await until_(lambda: line.count(), 'back'); await line.locator('.text', has_text='Permissions').first.click(); await until(g, "()=>document.querySelectorAll('.perm').length>40"); assert await g.input_value(P('i_client_talk_power') + ' > input') == '33'; await put(g, P('i_client_talk_power') + ' > input', ''); await until_(lambda: 'i_client_talk_power' not in there(), 'gone'); await g.click('#dlg > .acts .text'); await until_(lambda: line.count(), 'back')
    await line.locator('select').select_option(str(await g.evaluate("()=>state.first.c"))); await until_(lambda: has() != cap, 'taken'); await a.shut()
    # a channel, and one person on the whole server
    await a.menu(await a.row('Dota'), 'Permissions'); await until_(lambda: g.evaluate("()=>document.querySelectorAll('.may').length===7"), 'the switches', 15); await g.locator('#dlg > .acts .text', has_text='Advanced').click(); await until(g, "()=>document.querySelectorAll('.perm').length>5"); await put(g, P('i_channel_needed_join_power') + ' > input', '20'); of = lambda c: {x.get('permsid'): x.get('permvalue') for x in q(c)}; await until_(lambda: of(f'channelpermlist cid={cid} -permsid').get('i_channel_needed_join_power') == '20', 'channel'); await a.shut()
    who = await g.evaluate("n=>state.clients.find(c=>c.name===n).id", u.name); await g.evaluate("([d,n])=>rights('client',d,n)", [int(db), u.name]); await until(g, "()=>document.querySelectorAll('.perm').length>40"); await put(g, P('i_client_poke_power') + ' > input', '7'); await until_(lambda: of(f'clientpermlist cldbid={db} -permsid').get('i_client_poke_power') == '7', 'one person'); await a.shut()
    # what a user may not see is said, not left empty
    await u.g.evaluate("()=>{deskTab='roles';roles(state.channels.find(c=>c.name==='Dota'))}"); await asyncio.sleep(1); print('   a user sees roles:', repr(await u.g.inner_text('.desk')), repr(await u.g.inner_text('#toasts'))); assert 'does not show' in await u.g.inner_text('.desk') and 'permission' in await u.g.inner_text('#toasts'); await u.shut()
async def watch(q, a, u):
    """Everybody who was ever here, the log, a guest password that lets somebody in, safety, and where a permission comes from."""
    g, h = a.g, u.g; db, cid = person(q, u.name)['client_database_id'], chan(q, 'Dota')['cid']; await g.evaluate("()=>{deskTab='people';manage()}"); await until(g, "()=>$('.desk .idn')", 15000); await g.fill('.desk input', person(q, u.name)['client_unique_identifier']); row = g.locator('.desk .idn'); await until_(lambda: row.count(), 'found'); await asyncio.sleep(1.2); assert await row.count() == 1 and u.name in await row.inner_text() and 'Online' in await row.inner_text()
    old = next(x for x in q('clientdblist start=0 duration=200') if int(x['cldbid']) > 2 and x['cldbid'] not in {c['client_database_id'] for c in q('clientlist')}); await g.fill('.desk input', old['client_unique_identifier']); await until_(lambda: g.evaluate("n=>$('.desk .idn .del')&&$('.desk .idn').textContent.includes(n)", old['client_nickname']), 'an old one'); await asyncio.sleep(.6); await row.locator('.del').click(); await row.locator('.del').click()
    def gone():
        try: q(f"clientdbinfo cldbid={old['cldbid']}"); return False
        except RuntimeError: return True
    await until_(gone, 'forgotten'); await g.click('#dlg [data-k=log]'); await until(g, "()=>$$n('.log p')>20"); print('   log:', repr(await g.inner_text('.log p >> nth=0'))); n = await g.locator('.log p').count(); await g.click('.log button'); await until(g, "n=>$$n('.log p')>n", n)
    # a password for guests, on a server that has one
    q('serveredit virtualserver_password=real')
    try:
        await g.click('#dlg [data-k=passes]'); await g.fill('.line input >> nth=0', 'guest pw'); await g.fill('.line input >> nth=1', 'a friend'); await g.select_option('.line select >> nth=1', cid); await g.click('.line .key'); await until_(lambda: g.evaluate("()=>$('.desk .idn')?.textContent.includes('guest pw')"), 'made'); q(f'channeladdperm cid={cid} permsid=i_channel_needed_join_power permvalue=0')
        await u.leave(); await u.shut(); await asyncio.sleep(1); await h.evaluate("()=>{prefs.servers[0].password='guest pw'}"); await u.join(); print('   the guest stands in', next(c['channel_name'] for c in q('channellist') if c['cid'] == person(q, u.name)['cid'])); assert person(q, u.name)['cid'] == cid
        d = g.locator('.desk .idn .del'); await d.click(); await d.click(); await until_(lambda: not q('servertemppasswordlist'), 'gone')
    finally: q('serveredit virtualserver_password='); await h.evaluate("()=>{delete prefs.servers[0].password}")
    # safety
    i = lambda: q('serverinfo')[0]; was = i(); await g.click('#dlg [data-k=guard]'); await until(g, "()=>$('.desk form h3')"); await g.click('.desk summary'); f = g.locator('.desk input[type=number]'); await f.nth(0).fill('9'); await f.nth(1).fill('4'); await f.nth(2).fill('30'); await g.locator('.desk select').nth(0).select_option(label='Normal'); await g.click('.desk .go')
    try: await until_(lambda: (i()['virtualserver_needed_identity_security_level'], i()['virtualserver_complain_autoban_count'], i()['virtualserver_complain_autoban_time']) == ('9', '4', '1800'), 'safety'); assert i()['virtualserver_default_server_group'] != was['virtualserver_default_server_group'] and i()['virtualserver_antiflood_points_needed_command_block'] == was['virtualserver_antiflood_points_needed_command_block']
    finally: [q(f'serveredit {k}={was[k]}') for k in ('virtualserver_needed_identity_security_level', 'virtualserver_complain_autoban_count', 'virtualserver_complain_autoban_time', 'virtualserver_default_server_group')]
    await a.shut(); await g.evaluate("([d,n])=>rights('client',d,n,null,null,n)", [int(db), u.name]); await g.click('#dlg .from'); await until(g, "()=>$$n('.why')>10"); assert 'Dota' in await g.inner_text('#dlg .hint'); await a.shut()
    # what counts, where the server says it: the power to talk, with every mixture
    clid = person(q, u.name)['clid']; P = 'permsid=i_client_talk_power permvalue='; sg = [q(f'servergroupadd name=W{n}')[0]['sgid'] for n in 'AB']; cg = q('channelgroupadd name=WC')[0]['cgid']; clean = [f'servergroupdel sgid={x} force=1' for x in sg] + [f'channelgroupdel cgid={cg} force=1']; q(f'channelgroupaddperm cgid={cg} {P}3')
    try:
        for x in sg: q(f'servergroupaddclient sgid={x} cldbid={db}')
        async def same(what):
            q(f'clientmove clid={clid} cid=1'); q(f'clientmove clid={clid} cid={cid}'); await asyncio.sleep(.3); real = next(c for c in q('clientlist -voice') if c['clid'] == clid)['client_talk_power']; ours = await g.evaluate("async([db,c])=>{const id=(await permList(true)).find(p=>p.name==='i_client_talk_power').id,r=await desk({do:'whence',db,channel:c});return String(counts(r.data.filter(x=>x.id===id))?.value??0)}", [int(db), int(cid)]); assert ours == real, f'{what}: {ours}, the server says {real}'
        grp = lambda n, v, neg=0, skip=0: q(f'servergroupaddperm sgid={sg[n]} {P}{v} permnegated={neg} permskip={skip}')
        grp(0, 10); grp(1, 20); await same('two groups'); grp(0, 10, 1); await same('one negated'); grp(1, 40, 0, 1); grp(0, 30); await same('skip'); q(f'setclientchannelgroup cgid={cg} cid={cid} cldbid={db}'); await same('skip and a role'); grp(1, 20, 0, 1); await same('a skip that does not count'); q(f'clientaddperm cldbid={db} {P}5 permskip=0'); q(f'channeladdperm cid={cid} {P}7'); await same('person, channel, role')
        q(f'clientaddperm cldbid={db} {P}5 permskip=1'); await same('person with skip'); q(f'channelclientaddperm cid={cid} cldbid={db} {P}2'); await same('here alone')
    finally:
        for c in clean + [f'channeldelperm cid={cid} permsid=i_client_talk_power', f'clientdelperm cldbid={db} permsid=i_client_talk_power', f'channelclientdelperm cid={cid} cldbid={db} permsid=i_client_talk_power', f'setclientchannelgroup cgid=8 cid={cid} cldbid={db}']:
            try: q(c)
            except RuntimeError as e: print('   not cleaned:', e)
    # moved out of the channel it arrived in, it still sees who is there
    await until_(lambda: h.evaluate("n=>state.clients.some(c=>c.name===n)&&!state.channels.some(c=>c.dark)", a.name), 'still seen'); q(f'clientmove clid={clid} cid=1')
    await h.evaluate("()=>{deskTab='people';manage()}"); await until(h, "()=>$('.desk').textContent.includes('does not show')"); await h.click('#dlg [data-k=log]'); await until(h, "()=>$('.desk').textContent.includes('does not show')"); await u.shut()
async def chief(q, a, u):
    """A commander, words for being away and for asking to talk, the button of the server."""
    g, h = a.g, u.g; see = lambda f: g.evaluate("([n,f])=>state.clients.find(c=>c.name===n)?.[f]", [u.name, f]); sg, ch = q('serverinfo')[0]['virtualserver_default_server_group'], chan(q, 'Quiet')['cid']
    for n in ('b_client_use_channel_commander', 'b_client_request_talker', 'b_client_ignore_antiflood'): q(f'servergroupaddperm sgid={sg} permsid={n} permvalue=1 permnegated=0 permskip=0')
    await asyncio.sleep(1); clid = person(q, u.name)['clid']; info = lambda: q(f"clientinfo clid={person(q, u.name)['clid']}")[0]
    async def crown(t, on):
        i = await g.evaluate("n=>state.clients.find(c=>(c.real??c.name)===n).id", u.name); await a.menu(f'.who[data-id="{i}"]', t); await until_(lambda: g.evaluate("([n,on])=>!owning&&state.clients.find(c=>c.name===n).boss===on", [u.name, on]), t, 15)
    await crown('Make commander', True); await until_(lambda: info()['client_is_channel_commander'] == '1', 'the star for other clients'); await until_(lambda: g.evaluate("()=>!!document.querySelector('.who .boss')"), 'the star')
    await u.menu('.who.me', 'with a message'); await h.fill('#dlg input', 'شام می‌خورم | back'); await h.click('#dlg .go'); await until_(lambda: info()['client_away_message'] == 'شام می‌خورم | back', 'away'); await u.menu('.who.me', 'Change the message'); await h.fill('#dlg input', 'later'); await h.click('#dlg .go'); await until_(lambda: g.evaluate("n=>state.clients.find(c=>c.name===n)?.away==='later'", u.name), 'another word'); await u.menu('.who.me', "I'm back"); await until_(lambda: info()['client_away'] == '0', 'back')
    # longer than the server takes: cut, not refused again and again
    await h.evaluate("()=>net({op:'away',on:true,text:'x'.repeat(200)})"); await until_(lambda: info()['client_away_message'] == 'x' * 80, 'cut'); await h.evaluate("()=>net({op:'away',on:false,text:''})")
    q(f'channeledit cid={ch} channel_needed_talk_power=50')
    try:
        await h.evaluate("c=>net({op:'join',channel:Number(c)})", ch); await until_(lambda: h.evaluate('c=>mine().channel===c', ch), 'there'); await h.evaluate('()=>void beg()'); await h.fill('#dlg input', 'one question'); await h.click('#dlg .go'); await until_(lambda: see('begs'), 'asked'); assert await see('begs') == 'one question'
        await g.evaluate("i=>net({op:'grant',id:i,on:true})", int(clid)); await until_(lambda: h.evaluate("()=>mine().granted"), 'granted'); assert await see('boss'), 'a commander no more after a move'
    finally: q(f'channeledit cid={ch} channel_needed_talk_power=0')
    await g.evaluate("()=>{deskTab='server';manage()}"); await until(g, "()=>!!document.querySelector('.srvLook')"); i = g.locator('.srvLook input:not([type=file])'); await i.nth(2).fill('Our | shop'); await i.nth(3).fill('https://shop.example/a?b=1&c=2'); await g.click('.desk .go')
    try: await until_(lambda: h.is_visible('#hostBtn'), 'the button'); assert await h.inner_text('#hostBtn') == 'Our | shop' and q('serverinfo')[0]['virtualserver_hostbutton_url'] == 'https://shop.example/a?b=1&c=2'
    finally: q('serveredit virtualserver_hostbutton_url= virtualserver_hostbutton_tooltip= virtualserver_hostbutton_gfx_url=')
    await until_(lambda: h.evaluate("()=>$('#hostBtn').hidden"), 'gone'); await a.shut()
    await crown('Remove as commander', False); await until_(lambda: info()['client_is_channel_commander'] == '0', 'no more'); [q(f"servergroupdel sgid={x['sgid']} force=1") for x in q('servergrouplist') if x['name'] == 'Vox: commander' and x['type'] == '1']; q(f'servergroupdelperm sgid={sg} permsid=b_client_ignore_antiflood'); await h.evaluate("()=>net({op:'join',channel:1})")
async def layouts(q, a, u):
    """A template: headings, channels in their order, groups, icons; what is there stays; everything can be taken back."""
    g = a.g; root = pathlib.Path(__file__).resolve().parent.parent; X = json.loads((root / 'packs/index.json').read_text())['sets']; P = {p['id']: json.loads((root / f"packs/{p['id']}.json").read_text()) for x in X for p in x['packs']}
    for p in P.values(): p['sheet'] = 'data:image/png;base64,' + p['sheet']
    T = json.loads((root / 'templates/index.json').read_text())['templates']
    for r in (r for t in T for r in t['rooms']): r.setdefault('kind', 'voice'); r.setdefault('max', 0)
    before, old = [c['cid'] for c in q('channellist')], [x['sgid'] for x in q('servergrouplist')]
    await g.evaluate("([X,P,T])=>{window.demoSets=X;window.demoPacks=P;window.demoPlans=T;planPage()}", [X, P, T]); await until_(lambda: g.locator('.plan').count(), 'the templates'); await g.locator('.plan', has_text='Clan').click(); await until_(lambda: g.evaluate("()=>document.querySelectorAll('.rows .cut:not(.sign)').length>9"), 'the icons', 10)
    n = await g.inner_text('#dlg > .acts .go'); t0 = time.time(); await g.click('#dlg > .acts .go'); await until_(lambda: g.locator('.done').count(), 'done', 70); print('   ', n, 'in', round(time.time() - t0), 's'); assert 'ready' in await g.inner_text('.done'), await g.inner_text('.done')
    made = [c for c in q('channellist -flags -limits -icon') if c['cid'] not in before]; assert [c['channel_name'].split(']')[-1] for c in made] == [r['en'] for r in T[1]['rooms']], [c['channel_name'] for c in made]
    team = next(c for c in made if c['channel_name'] == 'Main team'); assert team['channel_maxclients'] == '5' and all(c['channel_flag_permanent'] == '1' for c in made) and all((c['channel_icon_id'] != '0') != c['channel_name'].startswith('[cspacer') for c in made)
    gs = [x for x in q('servergrouplist') if x['sgid'] not in old]; assert [x['name'] for x in gs] == [x['en'] for x in T[1]['groups']] and all(x['iconid'] != '0' for x in gs)
    guest = q('serverinfo')[0]['virtualserver_default_server_group']; perms = lambda i: {(p['permid'], p['permvalue']) for p in q(f'servergrouppermlist sgid={i}')}; icon, keep = (q('permidgetbyname permsid=' + n)[0]['permid'] for n in ('i_icon_id', 'b_group_is_permanent')); assert (keep, '1') in perms(gs[0]['sgid']) and {p for p in perms(gs[0]['sgid']) if p[0] not in (icon, keep)} == {p for p in perms(guest) if p[0] not in (icon, keep)}, 'more than a newcomer may'
    await until_(lambda: u.g.evaluate("()=>state.channels.some(c=>c.name==='Main team'&&c.icon)"), 'the other one sees them')
    # again: all of it is there, so nothing is offered twice
    await g.evaluate("()=>planPage()"); await g.locator('.plan', has_text='Clan').click(); await until_(lambda: g.evaluate("()=>$('#dlg > .acts .go').textContent==='Nothing chosen'"), 'nothing twice'); await g.evaluate("([m,s])=>planUndo(current,m,s)", [[c['cid'] for c in made], [int(x['sgid']) for x in gs]])
    assert [c['cid'] for c in q('channellist')] == before and [x['sgid'] for x in q('servergrouplist')] == old; await a.shut()
async def shared(q, a, u):
    """The layout of a server given to another: what is made from a code, channels in channels included, gives the same layout when it is made into one again."""
    g = a.g; r = lambda kind, n, sub=0, top=0, music=False: {'kind': kind, 'fa': n, 'en': n, 'sub': sub, 'max': top, 'music': music, 'ic': ''}
    P = {'id': 'shared', 'fa': 'X', 'en': 'X', 'ic': '', 'about': {'fa': '', 'en': ''}, 'rooms': [r('title', 'Shared one'), r('voice', 'Big room', 0, 9, True), r('voice', 'Team', 1, 5), r('voice', 'Deeper', 2), r('voice', 'Team b', 1), r('line', '-'), r('title', 'Shared two'), r('voice', 'Other room'), r('voice', 'Team', 1)], 'groups': [{'fa': 'Shared boss', 'en': 'Shared boss', 'ic': ''}]}
    before, old = [c['cid'] for c in q('channellist')], [x['sgid'] for x in q('servergrouplist')]
    await g.evaluate("p=>{window.demoSets=[];window.demoPlans=[];window.demoPlan=()=>p;planPage()}", P); await g.fill('.plink input', 'x'); await g.click('.plink button'); await until_(lambda: g.locator('.rows .aim').count(), 'the template'); await g.click('#dlg > .acts .go'); await until_(lambda: g.locator('.done').count(), 'done', 60); assert 'ready' in await g.inner_text('.done'), await g.inner_text('.done')
    made = [c for c in q('channellist') if c['cid'] not in before]; no = {c['cid']: c['channel_name'] for c in made}; assert [(c['channel_name'].split(']')[-1], no.get(c['pid'])) for c in made] == [('Shared one', None), ('Big room', None), ('Team', 'Big room'), ('Deeper', 'Team'), ('Team b', 'Big room'), ('-', None), ('Shared two', None), ('Other room', None), ('Team', 'Other room')], [(c['channel_name'], c['pid']) for c in made]
    await g.evaluate("()=>planShare()"); await g.click('#dlg > .acts .go'); await until_(lambda: g.evaluate("()=>!!window.lastPlan"), 'a code'); L = await g.evaluate('()=>lastPlan'); want = [tuple(x[k] for k in ('kind', 'en', 'sub', 'max', 'music')) for x in P['rooms']]; got = [tuple(x[k] for k in ('kind', 'en', 'sub', 'max', 'music')) for x in L['rooms']]; assert got[-len(want):] == want, got; assert 'Shared boss' in [x['en'] for x in L['groups']]; print('   ', len(L['rooms']), 'rooms in the template')
    # a second time nothing is missing
    await g.evaluate("()=>planPage()"); await g.fill('.plink input', 'x'); await g.click('.plink button'); await until_(lambda: g.evaluate("()=>$('#dlg > .acts .go').textContent==='Nothing chosen'"), 'nothing twice')
    gs = [int(x['sgid']) for x in q('servergrouplist') if x['sgid'] not in old]; await g.evaluate("([m,s])=>planUndo(current,m,s)", [[c['cid'] for c in made], gs]); assert [c['cid'] for c in q('channellist')] == before and [x['sgid'] for x in q('servergrouplist')] == old; await a.shut()
async def may(q, a, u):
    """Who may do what in a channel, by switches: the numbers the page writes, and whether the server then does what the switches say."""
    g, name = a.g, 'May ' + str(int(time.time()) % 10000); cid = q(f"channelcreate channel_name={name.replace(' ', chr(92) + 's')} channel_flag_permanent=1")[0]['cid']; sg = q('servergrouplist'); new = q('serverinfo')[0]['virtualserver_default_server_group']; normal = next(x['sgid'] for x in sg if x['name'] == 'Normal' and x['type'] == '1'); db = person(q, u.name)['client_database_id']
    crew = q(f'servergroupcopy ssgid={normal} tsgid=0 name=Crew{cid} type=1')[0]['sgid']; [q(f'channeladdperm cid={cid} permsid=i_channel_needed_{n}_power permvalue=75') for n in ('permission_modify', 'delete')]; other = q(f"channelcreate channel_name=Other{cid} channel_flag_permanent=1")[0]['cid']; q(f'channeladdperm cid={other} permsid=i_channel_needed_join_power permvalue=51'); q(f'servergroupaddclient sgid={crew} cldbid={db}')
    need = lambda n: next((x['permvalue'] for x in q(f'channelpermlist cid={cid} -permsid') if x.get('permsid') == n), None); row = lambda t: g.locator('.may', has=g.locator('summary b', has_text=t)); sw = lambda t, n: row(t).locator('.aim', has=g.get_by_text(n, exact=True)).locator('input')
    async def open_(): await a.menu(await a.row(name), 'Permissions'); await until(g, "()=>$$n('.may')===7", 12000)
    async def save(): await g.click('#dlg .go')
    async def tries():
        await u.g.evaluate("c=>net({op:'move',id:state.me,channel:Number(c),password:''})", cid); await asyncio.sleep(1); there = person(q, u.name)['cid'] == cid; await u.g.evaluate("c=>net({op:'move',id:state.me,channel:Number(c),password:''})", '1'); await asyncio.sleep(.6); return there
    try:
        await until_(lambda: a.room(name), 'the channel'); await until_(lambda: g.evaluate("n=>state.sgroups.some(x=>x.name===n)", 'Crew' + cid), 'the group'); assert await tries()
        # Crew is as strong as Normal: it is lifted, and what that opens elsewhere is said first
        await open_(); print('   ', await g.locator('.may summary').all_inner_texts()); await row('Come in').locator('summary').click(); await sw('Come in', 'All').click(); await sw('Come in', 'Normal').click(); await save(); await until(g, "()=>$('.warnBox')&&!$('.warnBox').hidden", 15000); w = await g.inner_text('.warnBox'); print('   ', w); assert 'Other' + cid in w and need('i_channel_needed_join_power') is None
        await save(); await until_(lambda: need('i_channel_needed_join_power') == '51', 'written'); await until(g, "()=>!$('#dlg').open"); assert await tries()
        q(f'servergroupdelclient sgid={crew} cldbid={db}'); await asyncio.sleep(.5); assert not await tries(), 'a stranger came in'
        await open_(); assert (await row('Come in').locator('.now').inner_text()).replace(',', '').split() == ['Server', 'Admin', 'Crew' + cid]; await row('Come in').locator('summary').click(); await sw('Come in', 'All').click()
        await row('Talk').locator('summary').click(); await sw('Talk', 'All').click(); await row('Send files').locator('summary').click(); await sw('Send files', 'All').click(); await save(); await until_(lambda: need('i_channel_needed_join_power') is None and need('i_ft_needed_file_upload_power') and q(f'channelinfo cid={cid}')[0]['channel_needed_talk_power'] != '0', 'the rest'); await until(g, "()=>!$('#dlg').open"); assert await tries()
        await open_(); print('   ', await g.locator('.may summary').all_inner_texts()); await a.shut()
    finally: q(f'channeldelete cid={cid} force=1'); q(f'channeldelete cid={other} force=1'); q(f'servergroupdel sgid={crew} force=1'); [q(f'servergroupdelperm sgid={x["sgid"]} permsid=i_client_talk_power') for x in sg if x['type'] == '1' and x['name'] == 'Normal']

async def allowed(q, a, u):
    """What an admin allows in a channel: written with the button, read by the other one, and longest as it gets."""
    g, h = a.g, u.g; d = chan(q, 'Dota')['cid']; info = lambda: q(f'channelinfo cid={d}')[0].get('channel_name_phonetic', '')
    if any(x.get('permsid') == 'i_channel_needed_join_power' for x in q(f'channelpermlist cid={d} -permsid')): q(f'channeldelperm cid={d} permsid=i_channel_needed_join_power') # left by another test
    await a.menu(await a.row('Dota'), 'Music and soundboard'); await g.locator('.desk .seg').nth(0).locator('button', has_text='Nobody').click(); await g.locator('.desk .seg').nth(1).locator('button', has_text='Some').click(); await g.locator('.desk .rows:not([hidden]) .sw').first.click(); await g.click('#dlg > .acts .go'); await until_(lambda: 'vox:m0,b' in info(), 'written'); print('   ', info())
    await until_(lambda: h.evaluate("d=>!may('m',d,mine())&&!may('b',d,mine())", d), 'read by the other one'); assert not await g.evaluate("d=>may('m',d,mine())", d)
    q(f"channeledit cid={d} channel_name_phonetic=Doh\\sta"); await until_(lambda: h.evaluate("d=>may('m',d,mine())&&may('b',d,mine())", d), 'free again'); t = await g.evaluate("()=>ruleText('Doh ta',{m:[46655,46654,46653],b:[46652,46651,46650]})"); assert len(t) == 29, t
    assert await g.evaluate("([d,t])=>desk({do:'edit',channel:Number(d),form:{rule:t}})", [d, t]) is not None; await until_(lambda: info() == t, 'the longest'); await until_(lambda: h.evaluate("d=>ruleOf(state.channels.find(c=>c.id===d)).b?.join()", d), 'read'); assert await h.evaluate("d=>ruleOf(state.channels.find(c=>c.id===d)).b.join()", d) == '46652,46651,46650'
    await g.evaluate("d=>desk({do:'edit',channel:Number(d),form:{rule:ruleText('Doh ta',{m:[],b:null})}})", d); await until_(lambda: info() == 'Doh ta vox:m0', 'both')
    # a bot that is there already has to go, and none comes; without the rule it does, and its menu speaks to it through the chat
    await until_(lambda: h.evaluate("d=>!may('m',d,mine())", d), 'read once more'); was = await h.evaluate("()=>mine().channel"); await h.evaluate("d=>net({op:'join',channel:Number(d)})", d); await g.evaluate("d=>net({op:'join',channel:Number(d)})", d); await until_(lambda: h.evaluate("d=>mine().channel===d", d), 'there'); await until_(lambda: g.evaluate("d=>mine().channel===d", d), 'both there')
    await h.evaluate("()=>startBot()"); await asyncio.sleep(1); assert not await h.evaluate("()=>state.clients.some(c=>c.bot)") and await h.evaluate("()=>told.some(t=>t.includes('does not allow music bots'))"); await g.evaluate("d=>desk({do:'edit',channel:Number(d),form:{rule:''}})", d); await until_(lambda: h.evaluate("d=>may('m',d,mine())", d), 'allowed again')
    await h.evaluate("()=>startBot()"); await until_(lambda: g.evaluate("()=>state.clients.some(c=>c.bot)"), 'the bot is here', 15); i = await g.evaluate("()=>state.clients.find(c=>c.bot).id"); await g.evaluate("()=>{$('#log').replaceChildren()}"); await ctx(g, f'.who[data-id="{i}"]'); await g.locator('#pop .text', has_text='What is playing').click(); await until_(lambda: g.evaluate("()=>$('#log').textContent.includes('Nothing is playing')"), 'an answer')
    await g.evaluate("d=>desk({do:'edit',channel:Number(d),form:{rule:'Doh ta vox:m0'}})", d); await until_(lambda: g.evaluate("()=>!state.clients.some(c=>c.bot)"), 'the bot is gone', 12); await until_(lambda: g.evaluate("d=>!may('m',d,mine())", d), 'seen here'); [await x.evaluate("c=>net({op:'join',channel:Number(c)})", was) for x in (g, h)]
    assert await g.evaluate("d=>ruleText(state.channels.find(c=>c.id===d).rule,{m:null,b:null})", d) == 'Doh ta'; await g.evaluate("d=>desk({do:'edit',channel:Number(d),form:{rule:''}})", d); await until_(lambda: info() == '', 'gone'); await a.shut()
async def person_rule(q, a, u):
    """What an admin allows one person: a group made when it is needed, stronger than the channel, and nothing the person can take off."""
    g, h = a.g, u.g; d = chan(q, 'Dota')['cid']; db = person(q, u.name)['client_database_id']; find = lambda n: next((x for x in q('servergrouplist') if x['name'] == n and x['type'] == '1'), None); inn = lambda n: bool(find(n)) and any(x.get('cldbid') == db for x in q(f"servergroupclientlist sgid={find(n)['sgid']}"))
    for x in q('servergrouplist'):
        if x['type'] == '1' and x['name'].startswith('Vox:'): q(f"servergroupdel sgid={x['sgid']} force=1")
    q(f'channeledit cid={d} channel_name_phonetic='); await until_(lambda: h.evaluate("()=>!state.sgroups.some(g=>g.name.startsWith('Vox:'))"), 'clean'); had = set(await h.evaluate("()=>mine().gids")); may = lambda k: h.evaluate("([k,d])=>may(k,d,mine())", [k, d]); no, yes, nom = 'Vox: no soundboard', 'Vox: soundboard', 'Vox: no music bot'
    async def put(part, to):
        i = await g.evaluate("n=>state.clients.find(c=>(c.real??c.name)===n).id", u.name); await ctx(g, f'.who[data-id="{i}"]'); await g.locator('#pop .text', has_text='Manage').click(); await g.locator('#pop .text', has_text='Music and soundboard').click(); await g.locator('#pop .own').nth(part).locator('button', has_text=to).click(); await until_(lambda: g.evaluate("()=>!owning"), 'done', 15); assert await g.locator('#pop .own').nth(part).locator('[aria-pressed=true]').inner_text() == to; await g.evaluate("()=>$('#pop').hidePopover()")
    t0 = time.time(); await put(1, 'Nowhere'); print('   first time', round(time.time() - t0, 1), 's'); assert inn(no); await until_(lambda: h.evaluate("d=>!may('b',d,mine())&&may('m',d,mine())", d), 'the person knows')
    perms = lambda i: {(x['permsid'], x['permvalue']) for x in q(f'servergrouppermlist sgid={i} -permsid')}; first = q('serverinfo')[0]['virtualserver_default_server_group']; lock = {(f'i_group_needed_member_{x}_power', '75') for x in ('add', 'remove')}; assert perms(find(no)['sgid']) == perms(first) | lock | {('b_group_is_permanent', '1')}, 'other rights than a newcomer'
    await h.evaluate("()=>{prefs.pads.length||0;told.length=0;noPads()}"); assert await h.evaluate("()=>told.some(t=>t.includes('does not let you use the soundboard'))"); assert not await h.evaluate("()=>mine().groups.some(n=>n.startsWith('Vox:'))")
    # it stays when the person leaves and comes back
    await h.evaluate("()=>call('disconnect')"); await until_(lambda: all(c['client_nickname'] != u.name for c in q('clientlist')), 'gone'); assert inn(no), 'forgotten'; await u.join(); await until_(lambda: h.evaluate("d=>!may('b',d,mine())", d), 'still not allowed')
    # not taken off by the person, nor given
    assert await h.evaluate("([g,db])=>desk({do:'memberDrop',group:g,db},true)", [int(find(no)['sgid']), int(db)]) is None and inn(no); q(f"servergroupdelclient sgid={find(no)['sgid']} cldbid={db}"); assert await h.evaluate("([g,db])=>desk({do:'memberAdd',group:g,db},true)", [int(find(no)['sgid']), int(db)]) is None and not inn(no)
    # over the channel, in both ways, and the other word goes when one is chosen
    q(f'channeledit cid={d} channel_name_phonetic=vox:m0,b0'); await put(1, 'Everywhere'); assert inn(yes) and not inn(no); await until_(lambda: h.evaluate("d=>ruleOf(state.channels.find(c=>c.id===d)).b?.length===0&&may('b',d,mine())&&!may('m',d,mine())", d), 'stronger than the channel')
    q(f'channeledit cid={d} channel_name_phonetic='); await put(0, 'Nowhere'); assert inn(nom) and inn(yes); await until_(lambda: h.evaluate("d=>!may('m',d,mine())", d), 'no bots'); await h.evaluate("()=>startBot()"); await asyncio.sleep(1); assert not await h.evaluate("()=>state.clients.some(c=>c.bot)")
    await put(0, 'By channel'); await put(1, 'By channel'); assert not any(map(inn, (no, yes, nom))); await until_(lambda: h.evaluate("()=>!mine().gids.some(i=>state.sgroups.find(g=>g.id===i)?.name.startsWith('Vox:'))"), 'as before'); assert set(await h.evaluate("()=>mine().gids")) == had, (await h.evaluate("()=>mine().gids"), had)
    for x in q('servergrouplist'):
        if x['type'] == '1' and x['name'].startswith('Vox:'): q(f"servergroupdel sgid={x['sgid']} force=1")
async def pictures(q, a, u):
    """Icons of a channel, a group and the server; the banner."""
    import base64; g = a.g
    async def own(color):
        color = '#' + os.urandom(3).hex()
        b = base64.b64decode((await g.evaluate(PX, [300, 200, color])).split(',')[1]); await until(g, "()=>$('#dlg input[type=file]')"); await g.set_input_files('#dlg input[type=file]', {'name': 'a.png', 'mimeType': 'image/png', 'buffer': b})
    await a.menu(await a.row('Dota'), 'Icon'); await own('#a33'); await until_(lambda: chan(q, 'Dota')['channel_icon_id'] != '0', 'icon of the channel', 15); n = int(chan(q, 'Dota')['channel_icon_id']) & 0xffffffff
    for o in (a, u): await until_(lambda: o.g.evaluate("i=>!!icons.get(i)&&!!document.querySelector(`.room[data-room=\"${state.channels.find(c=>c.name==='Dota').id}\"] .ico`)", n), 'drawn for ' + o.name, 12)
    await a.shut(); await g.evaluate("()=>{const x=state.sgroups.find(x=>x.name==='Server Admin');pickIcon('sgroup',x.id,x.icon,x.name)}"); await g.click('#dlg [data-k=own]'); await until_(lambda: g.locator('.icons button').count(), 'to choose from'); await until_(lambda: g.locator(f'.icons button[data-ico="{n}"]').count(), 'the new one'); await g.locator(f'.icons button[data-ico="{n}"]').click(); await until_(lambda: any(int(x['iconid']) & 0xffffffff == n for x in q('servergrouplist')), 'icon of the group'); await until_(lambda: u.g.evaluate("()=>!!document.querySelector('.who .ico')"), 'beside the name', 12)
    await a.shut(); q('serveredit virtualserver_icon_id=0'); await asyncio.sleep(.6); u.events.clear(); await g.evaluate("()=>pickIcon('server',0,1,'x')"); await own('#3a3'); await until_(lambda: q('serverinfo')[0]['virtualserver_icon_id'] != '0', 'icon of the server', 15); await until_(lambda: any(e == 'icon' and v.get('data') for e, v in u.events), 'the other one got it', 15); await a.shut()
    await a.menu(await a.row('Dota'), 'Icon'); await g.click('#dlg .acts.top .del'); await until_(lambda: chan(q, 'Dota')['channel_icon_id'] == '0', 'taken away'); await until_(lambda: u.g.evaluate("()=>!state.channels.find(c=>c.name==='Dota').icon"), 'gone'); await a.shut()
    # ready-made ones: one by hand, then all channels by their names
    root = pathlib.Path(__file__).resolve().parent.parent / 'packs'; X = json.loads((root / 'index.json').read_text())['sets']; P = {p['id']: json.loads((root / f"{p['id']}.json").read_text()) for x in X for p in x['packs']}
    for p in P.values(): p['sheet'] = 'data:image/png;base64,' + p['sheet']
    await g.evaluate("([X,P])=>{window.demoSets=X;window.demoPacks=P}", [X, P]); await a.menu(await a.row('Dota'), 'Icon'); await g.click('#dlg .sets [data-k=colour]'); await g.click('#dlg [data-k=flags]'); await g.click('.packs [title="Japan"]'); await until_(lambda: chan(q, 'Dota')['channel_icon_id'] != '0', 'a ready-made icon', 15); await until_(lambda: u.g.evaluate("()=>!!document.querySelector('.room img.ico')"), 'in its colours for the other one', 15); await g.evaluate("()=>{prefs.iconSet='mono'}"); one = chan(q, 'Dota')['channel_icon_id']; await a.shut(); await g.evaluate("()=>pickIcon('channel',state.channels.find(c=>c.name==='Dota').id,1,'Dota')"); await g.click('#dlg .acts.top .del'); await until_(lambda: chan(q, 'Dota')['channel_icon_id'] == '0', 'away again'); await a.shut()
    names = ['Minecraft 1', 'Valorant', 'Rust', 'AFK room', 'CS2', 'Among Us', 'GTA V', 'Music', 'zzqx']; ids = [q(f'channelcreate channel_name={n} channel_flag_permanent=1'.replace(n, n.replace(' ', '\\s')))[0]['cid'] for n in names]
    for i in ids: q(f'channeldelperm cid={i} permsid=i_channel_needed_permission_modify_power') # made by ServerQuery, so out of reach for everybody else
    try:
        await until_(lambda: g.evaluate("()=>state.channels.some(c=>c.name==='zzqx')"), 'the channels'); await g.evaluate("()=>iconAll()"); await until_(lambda: g.locator('.rows .aim').count(), 'the list'); n = await g.locator('.rows .aim').count(); t0 = time.time(); await g.click('.desk .go'); await until_(lambda: g.evaluate("()=>!$('#dlg').open"), 'done', 60); print('   icons for', n, 'channels in', round(time.time() - t0, 1), 's')
        got = [chan(q, x)['channel_icon_id'] for x in names]; assert all(x != '0' for x in got[:-1]) and got[-1] == '0' and len(set(got)) == len(names) and chan(q, 'Dota')['channel_icon_id'] not in ('0', one), got
        await until_(lambda: u.g.evaluate("()=>document.querySelectorAll('.room .ico').length>=8"), 'the other one sees them', 20)
        await until_(lambda: u.g.evaluate("()=>document.querySelectorAll('.room i.ink').length>=8"), 'in the colour of the theme, after the way over the server')
    finally:
        for i in ids: q(f'channeldelete cid={i} force=1')
        q(f"channeldelperm cid={chan(q, 'Dota')['cid']} permsid=i_icon_id")
    await a.shut()
    await u.g.evaluate("()=>{window.demoBanner=%s}" % ('(' + PX + ")([468,60,'#345'])")); q('serveredit virtualserver_hostbanner_gfx_url= virtualserver_hostbanner_url= virtualserver_hostbanner_gfx_interval=0'); await asyncio.sleep(.5); await g.evaluate("()=>{deskTab='server';manage()}"); await until(g, "()=>$('.desk form')"); await g.evaluate("()=>{$('.desk details').open=true}"); u_ = g.locator('.srvLook input:not([type=file])'); await u_.nth(0).fill('https://example.com/b.png'); await u_.nth(1).fill('https://example.com'); await g.locator('.desk details select').first.select_option(index=1); await g.click('.desk .go'); i = lambda: q('serverinfo')[0]
    await until_(lambda: i()['virtualserver_hostbanner_gfx_url'] == 'https://example.com/b.png' and i()['virtualserver_hostbanner_url'] == 'https://example.com', 'banner'); await until_(lambda: u.g.evaluate("()=>state.banner?.gfx==='https://example.com/b.png'&&!$('#banner').hidden"), 'the other one sees it'); print('   every', i()['virtualserver_hostbanner_gfx_interval'], await u.g.evaluate("()=>state.banner.every")); await a.shut()
async def banner(q, a, u):
    """A banner from this computer: on the server itself, larger than it lets anybody send, and seen by the other one. Then the smaller way."""
    import base64; g = a.g; i = lambda: q('serverinfo')[0]['virtualserver_hostbanner_gfx_url']; q('serveredit virtualserver_hostbanner_gfx_url= virtualserver_hostbanner_url='); db = person(q, a.name)['client_database_id']; size = lambda: next((x['permvalue'] for x in q(f'clientpermlist cldbid={db} -permsid') if x.get('permsid') == 'i_max_icon_filesize'), None)
    noise = "()=>{const c=document.createElement('canvas');c.width=960;c.height=540;const x=c.getContext('2d');for(let i=0;i<3000;i++){x.fillStyle=`hsl(${Math.random()*360} 80% 50%)`;x.fillRect(Math.random()*960,Math.random()*540,40,40)}return c.toDataURL()}"; sizes = []
    try:
        for deny in (False, True):
            if deny: await g.evaluate("()=>{const f=window.desk0=desk;window.desk=(a,q)=>a.do==='permSet'?null:f(a,q)}")
            old = i(); await g.evaluate("()=>{deskTab='server';manage()}"); await until(g, "()=>!!document.querySelector('.srvLook')"); await g.set_input_files('.srvLook input[type=file]', {'name': 'a.png', 'mimeType': 'image/png', 'buffer': base64.b64decode((await g.evaluate(noise)).split(',')[1])})
            await until_(lambda: g.evaluate("()=>!!document.querySelector('.sketch img')?.src.startsWith('data:image/jpeg')&&!document.querySelector('.srvLook .key').disabled"), 'sent', 25); assert await g.locator('.srvLook input:not([type=file])').first.input_value() == ''; await g.click('.desk .go'); await until_(lambda: i() != old and i().startswith('voxio:icon:'), 'on the server'); n = i().split(':')[2]
            size_ = next(int(x['size']) for x in q('ftgetfilelist cid=0 cpw= path=/icons/') if x.get('name') == 'icon_' + n); sizes.append(size_); assert size() is None, 'the larger limit stayed'
            await until_(lambda: u.g.evaluate("n=>state.banner?.gfx==='voxio:icon:'+n&&bannerKey===state.banner.gfx&&!!bannerImg&&!document.querySelector('#banner').hidden", n), 'the other one sees it', 15); await a.shut()
        print('    bytes', sizes); assert sizes[0] > 8192 > sizes[1]
    finally: q('serveredit virtualserver_hostbanner_gfx_url= virtualserver_hostbanner_url='); await g.evaluate("()=>{if(window.desk0)window.desk=desk0}")
async def can(q, a, u):
    """What a group may do, by switches: whom it can then throw out."""
    g, name = a.g, 'Can' + str(int(time.time()) % 10000); sg = {x['name']: x['sgid'] for x in q('servergrouplist') if x['type'] == '1'}; n = q(f"servergroupcopy ssgid={sg['Normal']} tsgid=0 name={name} type=1")[0]['sgid']; db = person(q, u.name)['client_database_id']; q(f'servergroupaddclient sgid={n} cldbid={db}'); have = lambda: {x['permsid']: x['permvalue'] for x in q(f'servergrouppermlist sgid={n} -permsid')}
    async def kick():
        me = person(q, a.name)['clid']; await u.g.evaluate("i=>net({op:'kick',id:Number(i),server:false,reason:'x'})", me); await asyncio.sleep(1.2)
    try:
        await until_(lambda: g.evaluate("n=>state.sgroups.some(x=>x.name===n)", name), 'the group'); cid = chan(q, 'Dota')['cid']; go = lambda p: q(f"clientmove clid={person(q, p.name)['clid']} cid={cid}")
        for p in (a, u):
            if person(q, p.name)['cid'] != cid: go(p)
        await g.evaluate("n=>groupPage('sgroup',state.sgroups.find(x=>x.name===n))", name); await until_(lambda: g.locator('.can').count(), 'the page', 15); print('   ', await g.locator('[data-k=to] option').all_inner_texts(), await g.locator('.can:has(input:checked)').all_inner_texts())
        sw = lambda k: g.locator(f'.can input[data-k={k}]'); was = have()
        if await sw('kickRoom').is_checked(): await sw('kickRoom').click(); await until_(lambda: 'i_client_kick_from_channel_power' not in have(), 'off')
        await asyncio.sleep(.5); await kick(); assert person(q, a.name)['cid'] == cid, 'thrown out without the right'
        opts = await g.locator('[data-k=to] option').all_inner_texts(); mid = next(i for i, t in enumerate(opts) if name in t or 'Normal' in t); await g.select_option('[data-k=to]', str(mid)); await sw('kickRoom').click(); await until_(lambda: 'i_client_kick_from_channel_power' in have(), 'on'); await asyncio.sleep(.5); await kick(); assert person(q, a.name)['cid'] == cid, 'an admin is above it'
        await g.select_option('[data-k=to]', str(len(opts) - 1)); await until_(lambda: int(have()['i_client_kick_from_channel_power']) >= 75, 'everybody'); await asyncio.sleep(.5); await kick(); assert person(q, a.name)['cid'] != cid, 'the switch says everybody'; await a.shut()
    finally: q(f'servergroupdel sgid={n} force=1'); await asyncio.sleep(25)  # the kicks count as flooding, and that fades slowly
async def files(q, a, u):
    """Sending, fetching, folders, names; a locked channel; a user without the right."""
    g, big, small = a.g, TMP / 'a big one.bin', TMP / 'سلام.txt'; big.write_bytes(os.urandom(9_000_000)); small.write_text('hi'); cid = chan(q, 'Dota')['cid']; ls = lambda c, p='/', pw='': {x['name']: x for x in q(f'ftgetfilelist cid={c} cpw={pw} path={p}') if 'name' in x}
    await a.menu(await a.row('Dota'), 'Files'); await until(g, "()=>$('#dlg .acts.top .key')"); a.up = [big, small]; await g.click('#dlg .acts.top .key'); await until_(lambda: ls(cid).get(big.name, {}).get('size') == '9000000' and small.name in ls(cid), 'sent', 30); await until(g, "()=>$$n('.desk .idn')===2")
    await g.locator('.desk .idn', has_text='big').locator('.name').click(); await until_(lambda: (a.down / big.name).exists(), 'fetched', 20); assert (a.down / big.name).read_bytes() == big.read_bytes(); assert not list(a.down.glob('*.part')) and not list(a.down.glob('.voxio*'))
    await g.locator('#dlg .acts.top .text').click(); await g.fill('#dlg input', 'maps old'); await g.click('#dlg .go'); await until_(lambda: ls(cid).get('maps old', {}).get('type') == '0', 'folder'); d = g.locator('.desk .dir .name'); await until_(lambda: d.count(), 'shown'); await d.click(); await until(g, "()=>$('.desk .empty')"); a.up = [small]; await g.click('#dlg .acts.top .key'); await until_(lambda: small.name in ls(cid, '/maps\\sold/'), 'into the folder'); await g.click('.crumbs .text')
    z = g.locator('.desk .idn', has_text='سلام'); await until_(lambda: z.count(), 'back'); await z.locator('.text', has_text='Rename').click(); await g.fill('#dlg input', 'new name.txt'); await g.click('#dlg .go'); await until_(lambda: 'new name.txt' in ls(cid) and small.name not in ls(cid), 'renamed'); z = g.locator('.desk .idn', has_text='new name'); await until_(lambda: z.count(), 'shown'); await z.locator('.del').click(); await z.locator('.del').click(); await until_(lambda: 'new name.txt' not in ls(cid), 'deleted')
    d = g.locator('.desk .dir'); await until_(lambda: d.count(), 'folder still there'); await asyncio.sleep(.6); await d.locator('.del').click(); await d.locator('.del').click(); await until_(lambda: 'maps old' not in ls(cid), 'a full folder goes'); await a.shut()
    # locked: the wrong word is asked for again, the right one opens
    lc = chan(q, 'Locked')['cid']; await u.menu(await u.row('Locked'), 'Files'); await u.g.fill('#dlg input', 'wrong'); await u.g.click('#dlg .go'); await asyncio.sleep(1.2); print('   wrong word:', repr(await u.g.inner_text('#dlg')), repr(await u.g.inner_text('#toasts'))); await until_(lambda: u.g.evaluate("()=>$('#dlg').open&&!!$('#dlg input[type=password]')"), 'asked again'); await u.shut(); await u.menu(await u.row('Locked'), 'Files'); await u.g.fill('#dlg input', 'sesame'); await u.g.click('#dlg .go'); await until(u.g, "()=>$('.desk .empty')")
    u.up = [small]; await u.g.click('#dlg .acts.top .key'); await asyncio.sleep(1.5); print('   a user sends:', list(ls(lc, pw='sesame')), repr(await u.g.inner_text('#toasts'))); assert not ls(lc, pw='sesame') and 'permission' in await u.g.inner_text('#toasts'); await u.shut()
async def letters(q, a, u):
    """Messages for somebody who is away."""
    g = a.g; uid = person(q, u.name)['client_unique_identifier']; await u.leave(); await until_(lambda: g.evaluate("n=>!state.clients.some(c=>c.name===n)", u.name), 'left'); await g.evaluate("([u,n])=>writeTo(u,n)", [uid, u.name]); await until(g, "()=>$('.wideform')"); await g.fill('.wideform input', 'Friday | 20:00'); await g.fill('.wideform textarea', 'سلام\nbring [url]https://example.com[/url]'); await g.click('#dlg .go'); await until_(lambda: g.evaluate("()=>!$('#dlg').open"), 'sent'); print('   sender:', repr(await g.inner_text('#toasts')))
    await u.join(); await asyncio.sleep(6) # as long as anybody needs to read; a robot is taken for a flood
    await until_(lambda: u.g.evaluate("()=>notices.some(x=>x.what==='mail')"), 'told', 12); await u.g.click('#panels [data-panel=people]'); assert '(1)' in await u.g.inner_text('#mailBtn'); await u.g.click('#mailBtn'); await until_(lambda: u.g.evaluate("()=>$('.desk').textContent.includes('Friday | 20:00')"), 'listed'); await until_(lambda: u.g.evaluate("n=>$('.desk').textContent.includes(n)", a.name), 'who wrote it')
    await u.g.click('.desk .name'); await until_(lambda: u.g.evaluate("()=>$('.read2')?.textContent.includes('bring')"), 'read'); await until_(lambda: u.g.evaluate("()=>state.mail===0"), 'no longer new', 12); await u.g.click('.desk .key'); assert await u.g.input_value('.wideform input') == 'Re: Friday | 20:00'; await u.g.fill('.wideform textarea', 'ok'); 
    for n in range(5): # everything typed stays when the server wants a pause
        await u.g.click('#dlg .go'); await asyncio.sleep(1)
        if not await u.g.evaluate("()=>$('#dlg').open"): break
        assert await u.g.input_value('.wideform textarea') == 'ok'; await asyncio.sleep(5)
    else: raise AssertionError('not answered')
    print('   reader:', repr(await u.g.inner_text('#toasts')))
    await until_(lambda: g.evaluate("()=>state.mail>0"), 'the answer arrives while both are here', 70); await g.click('#panels [data-panel=people]'); await g.click('#mailBtn'); await until_(lambda: g.evaluate("()=>$('.desk').textContent.includes('Re: Friday')"), 'listed'); await g.click('.desk .name'); await until_(lambda: g.evaluate("()=>$('.read2')?.textContent.includes('ok')"), 'read'); await a.shut()
async def rules(q, a, u):
    """Bans, kicks, keys, complaints, the welcome."""
    g = a.g; await g.evaluate("()=>{deskTab='bans';manage()}"); await until(g, "()=>$('.desk .line input')"); b = lambda: q('banlist'); q('bandelall'); await g.fill('.line input >> nth=0', 'Bad (Guy).x'); await g.fill('.line input >> nth=1', 'spam | more'); await g.click('.line .key');  await until_(lambda: any('Bad' in x.get('name', '') for x in b()), 'banned'); print('   as a pattern:', [x['name'] for x in b()]); e = g.locator('.desk .idn', has_text='Bad (Guy).x'); await until_(lambda: e.count(), 'shown plainly'); await e.locator('.del').click(); await e.locator('.del').click(); await until_(lambda: not any('Bad' in x.get('name', '') for x in b()), 'free')
    await g.click('#dlg [data-k=keys]'); await until(g, "()=>$('.line select')"); n = len(q('privilegekeylist')); await g.click('.line .key'); await until_(lambda: len(q('privilegekeylist')) > n, 'key'); await a.shut()
    await asyncio.sleep(8); who = await g.evaluate("n=>state.clients.find(c=>c.name===n).id", u.name); await u.g.evaluate("i=>net({op:'complain',id:i,text:'loud'})", await u.g.evaluate("n=>state.clients.find(c=>c.name===n).id", a.name)); await asyncio.sleep(.6); await g.evaluate("()=>{deskTab='complaints';manage()}"); await until_(lambda: g.evaluate("()=>$('.desk').textContent.includes('loud')"), 'complaint'); e = g.locator('.desk .del'); await e.click(); await e.click(); await until_(lambda: g.evaluate("()=>!$('.desk').textContent.includes('loud')"), 'settled'); await a.shut()
    await g.evaluate("i=>net({op:'kick',id:i,server:true,text:'bye | now'})", who); await until_(lambda: u.g.evaluate("()=>!state"), 'out'); print('   thrown out, told:', repr(await u.g.inner_text('#helloMsg'))); await u.join()

async def faces(q, a, u):
    """A profile picture and a game, seen by the other one; a picture in the chat."""
    g = a.g; i = lambda x, n: x.g.evaluate("n=>state.clients.find(c=>c.name===n)?.id", n); pic = await g.evaluate(PX, [256, 256, '#' + os.urandom(3).hex()]); await g.evaluate("u=>setFace(u)", pic)
    seen = "n=>{const c=state.clients.find(c=>c.name===n);return !!c&&!!document.querySelector(`.who[data-id=\"${c.id}\"] .av.pic`)}"
    await until_(lambda: u.g.evaluate(seen, a.name), 'picture seen', 12); await g.evaluate("()=>setFace('')"); await until(u.g, f"()=>!({seen})({json.dumps(a.name)})", 12000)
    await a.call_('game', {'name': 'Dota 2', 'app': 570}); await until_(lambda: u.g.evaluate("n=>state.clients.find(c=>c.name===n).game==='Dota 2'", a.name), 'game seen'); await a.call_('game', {}); await until_(lambda: u.g.evaluate("n=>!state.clients.find(c=>c.name===n).game", a.name), 'game over')
    await g.evaluate("async u=>{const b=await(await fetch(u)).blob();await offerShot(new File([b],'a.png',{type:'image/png'}));sendShot()}", await g.evaluate(PX, [900, 500, '#246'])); await until_(lambda: g.evaluate("()=>!pending"), 'picture sent', 12); await until_(lambda: u.g.evaluate("()=>[...document.querySelectorAll('#log .shot img')].at(-1)?.naturalWidth===900"), 'picture in the chat', 12)
def loud(f):
    """Level of each tenth of a second in dB."""
    with wave.open(str(f)) as w: d = array.array('h', w.readframes(w.getnframes())); k = w.getframerate() * w.getnchannels() // 10
    return [20 * math.log10(max(1, math.sqrt(sum(x * x for x in d[i:i + k]) / k)) / 32768) for i in range(0, len(d) - k, k)]
async def speak(who, to, name, text='Good evening everybody. Tonight we play two rounds, and then we go to sleep. Does anybody hear me well?'):
    """A voice into the microphone of one; what comes out of the loudspeakers of the others is recorded."""
    env = {**os.environ, 'PULSE_SERVER': 'unix:' + SOUND}; wav = TMP / 'speech.wav'; subprocess.run(['espeak-ng', '-v', 'en-us', '-s', '150', '-a', '120', '-w', str(wav), text], check=True)
    rec = [await asyncio.create_subprocess_exec('parec', '-d', p.name + '_out.monitor', '--file-format=wav', '--rate=48000', '--channels=1', str(TMP / f'{name}-{p.name}.wav'), env=env) for p in to]; await asyncio.sleep(.5)
    await (await asyncio.create_subprocess_exec('paplay', '-d', who.name + '_in', str(wav), env=env)).wait(); await asyncio.sleep(1.2)
    for r in rec: r.terminate(); await r.wait()
    return [loud(TMP / f'{name}-{p.name}.wav') for p in to]
async def talking(q, a, u):
    """The talk key, a clip, a whisper that only one hears, a vote."""
    x = await One().start(a.b, 'Third'); await x.join(); heard = lambda p, n, w='talk': sum(1 for e in p.events if e[0] == w and (e[1] if w == 'talk' else [str(i) for i in e[1]]) and str(n) in (e[1] if w == 'talk' else [str(i) for i in e[1]])); me = await a.g.evaluate("()=>state.me")
    def fresh():
        for p in (a, u, x): p.events.clear()
    try:
        for p in (a, u, x): await p.g.evaluate("()=>{prefs.audio.mode='ptt';call('set_audio',{cfg:prefs.audio})}")
        await until_(lambda: x.g.evaluate("()=>mic.inOk&&mic.outOk"), 'devices open'); fresh(); await a.call_('fx', {'id': 't', 'path': 'builtin:horn', 'volume': 1}); await until_(lambda: heard(u, me) and heard(x, me), 'a clip is heard'); await a.call_('fx_stop', {}); await asyncio.sleep(2)
        uid = await a.g.evaluate("n=>state.clients.find(c=>c.name===n).uid", u.name); await a.g.evaluate("i=>{prefs.whisper={[i]:true};whisperTo()}", uid); fresh(); await a.call_('key', {'whisper': True, 'down': True}); await until_(lambda: heard(u, me, 'whispers'), 'whispered to'); near, far = await speak(a, (u, x), 'whisper'); print(f'   whispered: {max(near):.0f} dB where it should, {max(far):.0f} dB where not'); assert max(near) > -30 and max(far) < -80 and not heard(x, me), 'the third one hears the whisper'
        await a.call_('key', {'whisper': True, 'down': False}); await asyncio.sleep(1); fresh(); await a.call_('fx', {'id': 't', 'path': 'builtin:horn', 'volume': 1}); await until_(lambda: heard(x, me) and heard(u, me), 'aloud again'); assert not heard(u, me, 'whispers'); await asyncio.sleep(1); await a.call_('fx_stop', {})  # a second, or there is too little for a clip below
        await a.g.evaluate("()=>net({op:'say',target:'channel',text:VOTE+'What now?\\n1) CS\\n2) Dota'})"); await until_(lambda: x.g.evaluate("()=>$('.vote')?.textContent.includes('What now?')"), 'vote shown')
        for p, n in ((u, '2'), (x, '2')): await p.g.evaluate("t=>net({op:'say',target:'channel',text:t})", n)
        for p in (a, u, x): await until_(lambda: p.g.evaluate("()=>[...document.querySelectorAll('.vote em')].map(e=>e.textContent).join()==='0,2'"), 'counted by ' + p.name)
        assert await x.call_('again', {}) is True
        await a.g.evaluate("()=>{clipTalk()}"); await until_(lambda: a.g.evaluate("()=>$('#dlg').open&&!!$('.cutbox')"), 'the window to cut'); await until_(lambda: x.g.evaluate("()=>chats.get('channel').some(m=>m.text?.includes('took a clip'))"), 'the others are told'); await a.g.keyboard.press('Escape')
        # a clip of the talk: both voices are in it, a whisper is not
        for p in (a, u, x): await p.g.evaluate("()=>{prefs.audio.mode='voice';prefs.audio.threshold=-48;call('set_audio',{cfg:prefs.audio})}")
        other = await u.g.evaluate("()=>mine().channel"); take = lambda p: p.call_('talk_take', {}); await asyncio.sleep(1); before = ((await take(x)) or {}).get('secs', 0); await speak(a, (u,), 'clip-a'); await speak(u, (a,), 'clip-u')
        t = await take(x); m = await take(a); print(f'   clip: {t["secs"] - before:.1f} s for the third, {m["secs"]:.1f} s for one who talks'); assert t['secs'] - before > 8 and m['secs'] > 8
        f = await a.call_('talk_keep', {'id': m['id'], 'from': 0, 'to': 30}); assert max(loud(f)) > -30, 'silent file'; os.remove(f)
        await a.g.evaluate("i=>{prefs.whisper={[i]:true};whisperTo()}", uid); await asyncio.sleep(.5); was = [(await take(p))['secs'] for p in (a, u)]; await a.call_('key', {'whisper': True, 'down': True}); await speak(a, (u,), 'clip-w'); now = [(await take(p))['secs'] for p in (a, u)]; print('   whispered meanwhile:', was, now); assert all(n - w < 2.2 for n, w in zip(now, was)), 'a whisper is in the clip'
    finally: await a.call_('key', {'whisper': True, 'down': False}); await a.g.evaluate("()=>{prefs.whisper={};whisperTo()}"); a.broken += x.broken + x.g.errs; await x.end()
async def aims(q, a, u):
    """How far a whisper goes, with real sound: an admin into any channel, a commander to the other commanders, anybody else only in their own channel."""
    x = await One().start(a.b, 'Third'); await x.join(); ch, home = int(chan(q, 'Quiet')['cid']), int(await a.g.evaluate("()=>mine().channel")); all_ = (a, u, x); heard = lambda p: any(e[0] == 'whispers' and e[1] for e in p.events); cid = {}
    sees = lambda p, o, f: p.g.evaluate("([n,f])=>{const c=state.clients.find(c=>(c.real??c.name)===n);return !!c&&eval(f)(c)}", [o.name, f])
    async def go(what, who, to, ear, on):
        """`who` whispers after `to` was run in the page; `ear` hears it, or nobody does."""
        third = next(p for p in all_ if p not in (who, ear)); await who.g.evaluate("f=>{prefs.whisper={};delete current.whisper;eval(f);whisperTo()}", to); await asyncio.sleep(.3)
        for p in all_: p.events.clear()
        await who.call_('key', {'whisper': True, 'down': True}); await (until_(lambda: heard(ear), what) if on else asyncio.sleep(1)); near, far = await speak(who, (ear, third), 'aims', 'Good evening everybody.'); print(f'   {what}: {max(near):.0f} dB, the third {max(far):.0f} dB')
        assert (max(near) > -30) == on and max(far) < -80 and heard(ear) == on and not heard(third), what; await who.call_('key', {'whisper': True, 'down': False}); await asyncio.sleep(.5)
    pick = lambda p: f"prefs.whisper[state.clients.find(c=>(c.real??c.name)==='{p.name}').uid]=true"; room = lambda c: f"aim2('rooms','{c}',true)"; crown = lambda p, on: a.g.evaluate("async([n,on])=>{await setOwn(state.clients.find(c=>(c.real??c.name)===n),'c',on?'yes':null)}", [p.name, on])
    try:
        assert await a.g.evaluate("()=>state.admin") and not await u.g.evaluate("()=>state.admin"), 'who is an admin'
        for p in all_: await p.g.evaluate("()=>{prefs.audio.mode='ptt';call('set_audio',{cfg:prefs.audio})}")
        await until_(lambda: x.g.evaluate("()=>mic.inOk&&mic.outOk"), 'devices open'); await u.g.evaluate("c=>net({op:'join',channel:c})", ch); await until_(lambda: sees(x, u, f"c=>c.channel==='{ch}'"), 'in its place')
        # x and the admin sit together, u somewhere else
        await go('an admin into another channel', a, room(ch), u, True); await go('an admin to one person elsewhere', a, pick(u), u, True)
        await go('anybody to somebody elsewhere', x, pick(u), u, False); await go('anybody in the same channel', x, pick(a), a, True)
        # Asked for past the page, all the same: the engine looks for itself. The admin's own channel is not a way either.
        await x.g.evaluate("([i,c])=>call('whisper_to',{ids:[i],rooms:[c]})", [int(person(q, u.name)['clid']), ch]); [p.events.clear() for p in all_]; await x.call_('key', {'whisper': True, 'down': True}); near, = await speak(x, (u,), 'past', 'Good evening everybody.'); await x.call_('key', {'whisper': True, 'down': False}); assert max(near) < -80 and not heard(u), 'past the page'; await asyncio.sleep(.5)
        await crown(x, True); await until_(lambda: sees(x, x, 'c=>c.boss&&c.star'), 'a commander'); await go('one commander, the other is none', x, "aim2('boss',0,true)", u, False)
        await crown(u, True); await until_(lambda: sees(x, u, 'c=>c.boss'), 'two commanders'); await go('commander to commander', x, "aim2('boss',0,true)", u, True); await go('and back', u, "aim2('boss',0,true)", x, True); await go('a commander to an admin elsewhere', u, pick(a), a, False)
        await crown(u, False); await until_(lambda: sees(x, u, 'c=>!c.boss'), 'one commander'); await go('no longer', x, "aim2('boss',0,true)", u, False)
    finally:
        for p in all_: await p.call_('key', {'whisper': True, 'down': False}); await p.g.evaluate("()=>{prefs.whisper={};delete current.whisper;whisperTo()}")
        await u.g.evaluate("c=>net({op:'join',channel:c})", home); [q(f"servergroupdel sgid={g['sgid']} force=1") for g in q('servergrouplist') if g['name'] == 'Vox: commander' and g['type'] == '1']
        a.broken += x.broken + x.g.errs; await x.end()
async def voice(q, a, u):
    """Real sound from one microphone to the other one's ears. The recording stays for listening and measuring."""
    for p in (a, u): await p.g.evaluate("()=>{prefs.audio.mode='voice';call('set_audio',{cfg:prefs.audio})}")
    await until_(lambda: a.g.evaluate("()=>mic.inOk&&mic.outOk!==false"), 'devices open'); me = await a.g.evaluate("()=>state.me"); u.events.clear(); l, = await speak(a, (u,), 'voice')
    assert any(e[0] == 'talk' and str(me) in e[1] for e in u.events), 'no light'; assert sum(v > -30 for v in l) > 40 and min(l) < -60, l
async def doctor(q, a, u):
    """Nobody hears me: silence, a talk key that is not pressed, a gate that is shut, and everything as it should be, all with real sound."""
    g = a.g; mode = lambda **k: g.evaluate("k=>{setAudio(k);call('set_audio',{cfg:prefs.audio})}", k); await mode(mode='voice', threshold=-48); await until_(lambda: g.evaluate("()=>mic.inOk&&mic.outOk!==false"), 'devices open')
    async def look(*w, sound=True, key=False):
        await a.shut(); key and await a.call_('key', {'down': True}); await g.evaluate("()=>openDoctor()") # the key first: the engine of this test does one thing at a time
        if sound: await speak(a, (), 'doctor', 'Good evening everybody. Tonight we play two rounds, and then we go to sleep.')
        await until_(lambda: g.evaluate("()=>!$('#dlg .check .res b')"), 'an answer', 15); key and await a.call_('key', {'down': False}); t = await g.inner_text('#dlg .check'); assert all(x in t for x in w), (w, t); print('  ', repr(t))
    try:
        await look('Your voice reaches the server'); await look('comes from the microphone', sound=False); await mode(threshold=-1); await look('does not get past the sensitivity'); await mode(mode='ptt', threshold=-48); await g.evaluate("()=>{prefs.keys.ptt=[86]}"); await look('did not reach us'); await look('reaches the server', key=True)
        # the silence of the automatic setup and of a sample: talking in it is noticed at once, and a silent room is one
        for what, still in (('mic_quiet', True), ('sample', {'state': 'none'})):
            t = time.time(); r = await a.call_(what, {'strict': True}); print('  ', what, 'silent:', r, round(time.time() - t, 1), 's'); assert r == still, r
            t = time.time(); job = asyncio.create_task(a.call_(what, {'strict': True})); await asyncio.sleep(.3); await asyncio.gather(speak(a, (), 'early', 'Good evening everybody.'), job); print('  ', what, 'talked:', job.result()); assert job.result() in (False, {'state': 'talked'})
    finally: await mode(mode='voice')
async def bot(q, a, u):
    """The music bot: comes, plays, listens to the chat, goes."""
    for n, f in (('first song', 300), ('second song', 500)):
        with wave.open(str(TMP / (n + '.wav')), 'wb') as w: w.setparams((1, 2, 48000, 0, 'NONE', '')); w.writeframes(b''.join(struct.pack('<h', int(9000 * math.sin(i * f * math.tau / 48000))) for i in range(48000 * 30)))
    await a.g.evaluate("()=>startBot()"); await until_(lambda: u.g.evaluate("()=>state.clients.some(c=>c.bot)"), 'here', 15); n = await u.g.evaluate("()=>state.clients.find(c=>c.bot).id"); await a.g.evaluate("i=>call('bot',{cmd:{op:'add',items:i}})", [str(TMP / 'first song.wav'), str(TMP / 'second song.wav')])
    u.events.clear(); await until_(lambda: any(e[0] == 'talk' and str(n) in e[1] for e in u.events), 'heard'); say = lambda t: u.g.evaluate("t=>net({op:'say',target:'channel',text:t})", t); log = lambda t: until_(lambda: u.g.evaluate("t=>$('#log').textContent.includes(t)", t), t)
    await say('!np'); await log('first song'); await say('!skip'); await asyncio.sleep(1); await say('!np'); await log('second song'); print('   chat:', repr((await u.g.inner_text('#log'))[-400:])); await a.g.evaluate("()=>call('bot_stop')"); await until_(lambda: u.g.evaluate("()=>!state.clients.some(c=>c.bot)"), 'gone')
async def friends(q, a, u):
    """Who is on, asked without connecting."""
    sg = next(x['sgid'] for x in q('servergrouplist') if x['name'] == 'Guest Server Query'); [q(f'servergroupaddperm sgid={sg} permsid={n} permvalue=1 permnegated=0 permskip=0') for n in ('b_virtualserver_client_list', 'b_virtualserver_channel_list')]; l = await u.call_('who_is_on', {'address': AT});  assert {'Boss', 'Guest'} <= {x.get('name') for x in l}
def wall(how):
    for way in ('--dport', '--sport'):
        go = lambda: subprocess.run(['iptables', how, 'INPUT', '-p', 'udp', way, AT.split(':')[1], '-j', 'DROP'], capture_output=True, check=how == '-I').returncode
        while not go() and how == '-D': pass
async def lost(q, a, u):
    """The line is cut and comes back; with `LIVE_CUT=1` only, since it takes root and iptables."""
    if not os.environ.get('LIVE_CUT'): return print('   skipped: no LIVE_CUT')
    ch = chan(q, 'Quiet')['cid']; await u.g.evaluate("c=>net({op:'join',channel:Number(c)})", ch); await until_(lambda: person(q, u.name)['cid'] == ch, 'moved'); atexit.register(wall, '-D'); ok = lambda x: x.g.evaluate("()=>!lost&&!!state&&!!mine()"); await a.g.evaluate("()=>setOwn(mine(),'c','yes')"); star = lambda: q(f"clientinfo clid={person(q, a.name)['clid']}")[0]['client_is_channel_commander']; await until_(lambda: star() == '1', 'a commander')
    for cut in (12, 40):
        try: wall('-I'); await asyncio.sleep(cut); gone = not await ok(u); print(f'   cut for {cut} s, noticed: {gone}'); assert gone == (cut > 30)
        finally: wall('-D')
        t = time.time(); await until_(lambda: ok(u), 'back', 60); print(f'   back after {time.time() - t:.0f} s'); await until_(lambda: ok(a), 'the other one, too', 60); await until_(lambda: person(q, u.name)['cid'] == ch, 'in the same channel', 10); await until_(lambda: person(q, a.name) and q(f"clientinfo clid={person(q, a.name)['clid']}")[0]['client_is_channel_commander'] == '1', 'still a commander', 10)
    [q(f"servergroupdel sgid={x['sgid']} force=1") for x in q('servergrouplist') if x['name'] == 'Vox: commander' and x['type'] == '1']
    await a.g.evaluate("()=>net({op:'commander',on:false})")

async def noway(q, a, u):
    """No way in: what is really wrong is said, by the real engine, and the way there is shown. This machine may have no internet, so that is said where it comes first."""
    g = u.g; await g.evaluate("()=>{window.ways=[];const d=goOn;goOn=(...x)=>{ways.push(x[0]||0);return d(...x)}}"); host = AT.split(':')[0]; say = lambda: g.inner_text('#helloMsg'); own = (await g.evaluate("()=>current.nickname"))
    async def go(at, name=own, **k): await g.evaluate("([a,n,k])=>{ways.length=0;leaving=false;join({address:a,nickname:n,password:'',...k})}", [at, name, k])
    async def fails(what, *words, t=20):
        s = time.time(); await until_(lambda: g.evaluate("()=>!way"), what, t); m = await say(); print(f'   {what}: {time.time() - s:.1f} s', repr(m), await g.evaluate("()=>ways.join('')")); assert any(w in m for w in words), m
    await u.leave(); was = await g.evaluate("()=>structuredClone(prefs.servers)")
    await go(f'{host}:9'); await until_(lambda: g.evaluate("()=>way?.step===1"), 'asked'); await fails('a wrong port', 'port', 'TeamSpeak doesn'); assert '3' in await g.evaluate("()=>ways.join('')")
    await go('nobody.invalid'); await fails('no such name', 'be found', 'look up addresses', 'internet', t=60)
    await go('203.0.113.7'); await fails('silence', 'internet', 'the server')
    await go('a:b:c:99999999'); await fails('nonsense', 'written correctly')
    q('serveredit virtualserver_password=secret')
    try:
        await go(AT); await fails('no password', 'has a password'); await go(AT, password='wrong'); await fails('a wrong password', 'Wrong server password'); await go(AT, password='secret'); await until_(lambda: g.evaluate("()=>!!state&&!!mine()"), 'in', 20); w = await g.evaluate("()=>ways.join('')"); print('   the way in:', w); assert not await g.evaluate("()=>way") and '3' not in w
    finally: q('serveredit virtualserver_password=')
    await u.leave(); await go(AT, name=a.name); await until_(lambda: g.evaluate("()=>!way"), 'an answer', 20); print('   a name that is taken:', repr(await say())); await u.leave()
    # leaving while the server is asked
    for step in (1,): await go('203.0.113.7'); await until_(lambda: g.evaluate("s=>way?.step===s", step), f'step {step}', 20); t = time.time(); await g.click('#helloMsg button'); await until_(lambda: g.evaluate("()=>!way"), 'given up', 8); print(f'   given up at step {step}: {time.time() - t:.1f} s'); assert await say() == ''
    await g.evaluate("l=>{prefs.servers=l}", was); await u.join()

async def told(q, a, u):
    """What the server and its programs say: kicks and bans with a reason, its message, a private word, rooms that are closed or full, who has priority."""
    await asyncio.sleep(8); g, h = a.g, u.g; note = lambda x, k='server': x.g.evaluate("k=>(chats.get(k)||[]).slice(-6).map(m=>m.text+(m.ev?.end||'')).join(' / ').replace(/[\\u2068\\u2069]/g,'')", k); who = lambda: g.evaluate("n=>state.clients.find(c=>c.name===n)?.id", u.name); ch = chan(q, 'Quiet')['cid']; q('bandelall')
    async def again(): await u.leave(); await u.shut(); await asyncio.sleep(1); await u.join(); await asyncio.sleep(2.5)
    await h.evaluate("c=>net({op:'join',channel:Number(c)})", ch); await until_(lambda: person(q, u.name)['cid'] == ch, 'moved'); await g.evaluate("i=>net({op:'kick',id:i,server:false,text:'too loud'})", await who())
    await until_(lambda: person(q, u.name)['cid'] != ch, 'out of the room'); await asyncio.sleep(.5); n, m = await note(u, 'channel'), await note(a); assert f'You were kicked from Quiet ({a.name}): too loud' in n and 'You moved' not in n.split('kicked')[1], n; assert f'was kicked from the channel ({a.name}): too loud' in m, m
    # a program that is in no list
    b = Query(); b('servernotifyregister event=textprivate'); b(f"sendtextmessage targetmode=1 target={person(q, u.name)['clid']} msg=who\\sare\\syou"); await until_(lambda: h.evaluate("()=>[...chats].some(([k,l])=>typeof k==='number'&&l.some(m=>m.text==='who are you'))"), 'a word from a program')
    await h.evaluate("()=>{openChat([...chats].find(([k,l])=>l.some(m=>m.text==='who are you'))[0]);$('#sayIn').value='a friend';$('#say').requestSubmit()}"); print('   it hears:', next(l for l in iter(b.line, '') if 'notifytextmessage' in l and 'friend' in l)[:60]); b.s.close()
    # closed to the eyes, and full
    q(f'channeladdperm cid={ch} permsid=i_channel_needed_subscribe_power permvalue=75'); lim = chan(q, 'Dota')['cid']; q(f'channeledit cid={lim} channel_maxclients=1 channel_flag_maxclients_unlimited=0'); await g.evaluate("c=>net({op:'join',channel:Number(c)})", lim)
    try:
        await again(); r = await h.evaluate("([a,b])=>[a,b].map(i=>$(`.room[data-room=\"${i}\"]`)).map(e=>[!!e.querySelector('.dark'),e.querySelector('em')?.textContent,!!e.querySelector('.max')])", [ch, lim]); assert r == [[True, None, False], [False, '1/1', True]], r; assert not await g.evaluate("()=>!!document.querySelector('.room .dark')")
        db = person(q, a.name)['client_database_id']; q(f'clientaddperm cldbid={db} permsid=b_client_is_priority_speaker permvalue=1 permskip=0'); await until_(lambda: h.evaluate("n=>state.clients.find(c=>c.name===n).first", a.name), 'priority'); q(f'clientdelperm cldbid={db} permsid=b_client_is_priority_speaker')
    finally: q(f'channeldelperm cid={ch} permsid=i_channel_needed_subscribe_power'); q(f'channeledit cid={lim} channel_flag_maxclients_unlimited=1')
    # the message for everybody, set in the app
    await g.evaluate("()=>{deskTab='server';manage()}"); await g.click('summary >> text=Message on arrival'); await g.locator('details[open] textarea').fill('We are\nback'); await g.locator('details[open] select').last.select_option('1'); await g.click('.desk .go'); await until_(lambda: q('serverinfo')[0]['virtualserver_hostmessage_mode'] == '1', 'set'); await a.shut()
    try:
        await again(); assert 'We are' in await note(u); assert not await h.evaluate("()=>$('#dlg').open"); q('serveredit virtualserver_hostmessage_mode=2'); await again(); assert 'back' in await h.inner_text('#dlg .host'); await h.click('#dlg .go')
        q('serveredit virtualserver_hostmessage_mode=3'); await u.leave(); await h.evaluate("()=>enterServer(prefs.servers[0])"); await until(h, "()=>$('#dlg').open&&!state"); await asyncio.sleep(2); print('   with 3:', repr(await h.inner_text('#dlg')), repr(await h.inner_text('#helloMsg'))); assert not [c for c in q('clientlist') if c['client_nickname'] == u.name]
    finally: q('serveredit virtualserver_hostmessage_mode=0 virtualserver_hostmessage='); await u.shut()
    await u.join(); await asyncio.sleep(2.5); await g.evaluate("i=>net({op:'ban',id:i,secs:600,text:'cheating'})", await who()); await until_(lambda: h.evaluate("()=>!state"), 'banned'); n, m = await h.inner_text('#helloMsg'), await note(a); print('   banned, told:', repr(n)); assert '10 minutes' in n and 'cheating' in n and a.name in n; assert 'cheating' in m and '10 minutes' in m, m
    q('bandelall'); await asyncio.sleep(1); await u.join()
async def stopped(q, a, u):
    """The server is shut down with a word, and comes back."""
    q('serverstop sid=1 reasonmsg=New\\sdisk')
    try:
        for x in (a, u): await until_(lambda: x.g.evaluate("()=>lost&&$('#net').textContent.includes('shut down')&&chats.get('server').some(m=>m.text.includes('New disk'))"), 'told ' + x.name)
    finally: q('serverstart sid=1'); q('use sid=1')
    for x in (a, u): await until_(lambda: x.g.evaluate("()=>!lost&&!!state"), 'back', 60)

class Slow(asyncio.DatagramProtocol):
    """A slow line to the server."""
    def __init__(s, wait): s.wait, s.ways = wait, {}
    def connection_made(s, t): s.t = t
    def later(s, f): asyncio.get_running_loop().call_later(s.wait, f)
    def datagram_received(s, d, a): asyncio.ensure_future(s.on(d, a))
    async def on(s, d, a):
        if a not in s.ways:
            f = s.ways[a] = asyncio.get_running_loop().create_future(); me = s
            class Back(asyncio.DatagramProtocol):
                def datagram_received(_, d, x): me.later(lambda: me.t.sendto(d, a))
            f.set_result((await asyncio.get_running_loop().create_datagram_endpoint(Back, remote_addr=(AT.split(':')[0], int(AT.split(':')[1]))))[0])
        t = await s.ways[a]; s.later(lambda: t.sendto(d))

async def rejoin(q, a, u):
    """In and out quickly over a slow line, also in the middle of coming in: there is never a second one of us."""
    g = u.g; await u.leave(); was = await g.evaluate("()=>structuredClone(prefs.servers)"); name = await g.evaluate("()=>current.nickname"); sg = q('serverinfo')[0]['virtualserver_default_server_group']; old = [p for p in q(f'servergrouppermlist sgid={sg} -permsid') if p.get('permsid') == 'i_client_max_clones_uid']
    line, _ = await asyncio.get_running_loop().create_datagram_endpoint(lambda: Slow(.25), local_addr=('127.0.0.1', 0)); at = '127.0.0.1:%d' % line.get_extra_info('sockname')[1]; most, run, seen = 0, True, set()
    async def watch():
        nonlocal most
        while run: l = [c['client_nickname'] for c in q('clientlist') if c['client_nickname'].startswith(name)]; seen.update(l); most = max(most, len(l)); await asyncio.sleep(.1)
    q(f'servergroupaddperm sgid={sg} permsid=i_client_max_clones_uid permvalue=-1 permnegated=0 permskip=1'); w = asyncio.ensure_future(watch())
    try:
        for hold in (2.3, 2.6, .3, 9, None):  # in the middle of the login, before it, when in
            await g.evaluate("([a,n])=>{leaving=false;join({address:a,nickname:n,password:''})}", [at, name])
            if hold is None: await until_(lambda: g.evaluate("()=>!!state&&!!mine()"), 'in at last', 25)
            else: await asyncio.sleep(hold); await g.click('#leave') if await g.locator('#leave').is_visible() else await g.evaluate("()=>$('#leave').click()"); await asyncio.sleep(.1)
        await asyncio.sleep(1)
    finally:
        run = False; await w; q(f'servergroupdelperm sgid={sg} permsid=i_client_max_clones_uid')
        for p in old: q(f"servergroupaddperm sgid={sg} permsid=i_client_max_clones_uid permvalue={p['permvalue']} permnegated={p['permnegated']} permskip={p['permskip']}")
    print('   at most', most, seen); assert most == 1 and seen == {name}, (most, seen)
    await u.leave(); line.close(); await g.evaluate("s=>{prefs.servers=s}", was); await u.join()

ALL = (noway, rejoin, channels, drag, groups, roles, watch, chief, pictures, banner, can, layouts, shared, may, allowed, person_rule, files, letters, rules, faces, talking, aims, voice, doctor, bot, friends, told, stopped, lost)
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(args=['--allow-file-access-from-files']); q = Query(); q('bandelall'); q('serveredit virtualserver_antiflood_points_needed_ip_block=100000'); a, u = await One().start(b, 'Boss'), await One().start(b, 'Guest'); await a.join(); await u.join()
        db = person(q, 'Boss')['client_database_id']; g = next(x['sgid'] for x in q('servergrouplist') if x['name'] == 'Server Admin' and x['type'] == '1'); q(f'servergroupaddclient sgid={g} cldbid={db}'); await until_(lambda: a.g.evaluate("()=>mine().groups.includes('Server Admin')"), 'admin')
        # what most servers allow everybody, and an empty one does not
        for n, v in (('b_client_offline_textmessage_send', 1), ('i_client_complain_power', 75), ('i_client_private_textmessage_power', 50), ('i_client_poke_power', 50), ('i_client_whisper_power', 50), ('i_ft_file_upload_power', 0)): q(f"servergroupaddperm sgid={q('serverinfo')[0]['virtualserver_default_server_group']} permsid={n} permvalue={v} permnegated=0 permskip=0")
        ran = bad_ = 0
        for f in ALL:
            if sys.argv[1:] and f.__name__ not in sys.argv[1:]: continue
            t = time.time(); ran += 1
            if f in (talking, aims, voice, doctor, bot) and not SOUND: print(f'{f.__name__}: left out, no LIVE_SOUND'); continue
            try: await f(q, a, u); r = 'ok'
            except Exception as e:
                import traceback; os.environ.get('LIVE_TRACE') and traceback.print_exc(); l = [x for x in traceback.extract_tb(e.__traceback__) if x.filename == __file__ and x.name == f.__name__]; r = f'FAILED line {l[-1].lineno if l else "?"} {str(e)[:400]} | {[await x.g.evaluate("()=>told.slice(-4)") for x in (a, u)]}'
                for x in (a, u): await x.g.screenshot(path=str(TMP / f'{f.__name__}-{x.name}.png'))
            for x in (a, u):
                bad = x.broken + x.g.errs
                if bad: r += f' | {x.name}: {bad[:3]}'; x.g.errs.clear(); x.broken.clear()
                await x.shut()
            print(f'{f.__name__}: {r} ({time.time() - t:.1f} s)', flush=True); bad_ += r != 'ok'
        print('left in', TMP); await a.end(); await u.end(); return bad_ or not ran
if __name__ == '__main__':
    if AT.split(':')[0] not in ('127.0.0.1', 'localhost'): sys.exit('only for a server on this machine')
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1)); sys.exit(1 if asyncio.run(main()) else 0)
