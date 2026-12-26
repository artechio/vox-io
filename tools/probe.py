import http.cookiejar, json, os, re, urllib.error, urllib.parse as u, urllib.request as r
for name in ('REYMIT_GOAL', 'REYMIT_LIST'):
    raw = os.environ[name].strip(); m = re.search(r'key=([^&\s]+)', raw); k = m[1] if m else raw
    print(name, 'link' if m else 'bare', 'length', len(raw), 'key', len(k), 'percent', k.count('%'), 'equals', k.count('='), 'odd', len(re.findall(r'[^A-Za-z0-9%=]', k)), 'starts right', raw.startswith('https://reymit.ir/overlay/?key='))
    def go(label, path, key=k, head={}, op=None):
        try:
            with (op or r.build_opener()).open(r.Request('https://reymit.ir/overlay/' + path.replace('KEY', key), headers={'User-Agent': 'vox-io', **head}), timeout=40) as a: c, b, ck = a.status, a.read(), len(a.headers.get_all('Set-Cookie') or [])
        except urllib.error.HTTPError as e: c, b, ck = e.code, e.read(), 0
        except Exception as e: print(' ', label, type(e).__name__); return
        try: s = str(list(json.loads(b)))
        except Exception: s = re.sub(r'[A-Za-z0-9%]{20,}', '#', b[:80].decode('utf8', 'replace')).replace('\n', ' ') if len(b) < 2000 else 'page'
        print(' ', label, c, len(b), 'cookies', ck, s)
    Q = '&md5sum=0&md5overlaydata=0&startedat=0&lastupdate=0'; ref = {'Referer': 'https://reymit.ir/overlay/?key=' + k}
    go('plain', 'data.php?NWSL=1&key=KEY' + Q)
    go('decoded', 'data.php?NWSL=1&key=KEY' + Q, u.quote(u.unquote(u.unquote(k)), safe=''))
    go('no extras', 'data.php?NWSL=1&key=KEY')
    go('referer', 'data.php?NWSL=1&key=KEY' + Q, head=ref)
    op = r.build_opener(r.HTTPCookieProcessor(http.cookiejar.CookieJar()))
    go('page', '?key=KEY', op=op); go('after page', 'data.php?NWSL=1&key=KEY' + Q, op=op); go('after page, referer', 'data.php?NWSL=1&key=KEY' + Q, op=op, head=ref)
