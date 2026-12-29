"""Writes the notices of everything that is linked into VoxIO.exe into LICENSES.txt, which the installer ships.

    python3 tools/licences.py          writes the part below MARK; what stands above it is kept as it is
    python3 tools/licences.py --check  changes nothing, fails when a library or a text is missing

Run it on your own machine before a release, after Cargo.lock has changed; never in Actions. Needs cargo only.
What is linked says `cargo tree` for the Windows target, without what runs only while building. The texts are
those that come with the packages, also with the C code inside them (Opus, aws-lc), and those in the head of a
source file that names somebody the files do not. Each text stands there once."""
import collections, json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE, TARGET = ROOT / 'LICENSES.txt', 'x86_64-pc-windows-msvc'
MARK = '===== Libraries inside VoxIO.exe (written by tools/licences.py) ====='
NAME = re.compile(r'(licen[sc]e|copying|copyright|notice|unlicense)', re.I)
CODE = re.compile(r'\.(rs|c|h|cc|py|go|pl|spdx|html)$', re.I)
SKIP = {'tests', 'test', 'examples', 'benches', 'target', '.github', 'xdg_desktop_portal'}  # not in the Windows program
OTHER = re.compile(r'apache|zlib|0bsd|bsd|unlicense|blue|cc0|gpl|boost', re.I)
LINE = re.compile(r'^[\s*#/>-]*((?:portions )?(?:copyright\b\s*:?\s*(?:\(c\)|©|\d{4}|the\s+\w+.*(?:developers|authors|contributors)|\w+ foundation)|\(c\)\s|©).*)$', re.I)
START = re.compile(r'\W*(permission|redistribution|licensed|all rights|this|the|these|everyone|mit|isc|apache|spdx)\b', re.I)  # not a name any more

TERMS = re.compile(r'in binary form must|permission to (use|copy)|permission is hereby granted', re.I)
NOTE = re.compile(r'/\*.*?\*/|(?:^[ \t]*//(?![/!])[^\n]*\n\s*)+', re.M | re.S)  # one comment, not the documentation
ELSE = re.compile(r'(^|[/_])(arm|neon|aarch64)', re.I)  # for other processors

# What no package brings a text for.
WEBVIEW = '''Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.'''

# Ported to Rust in sonora-fft without their texts: those that Chromium and WebRTC keep beside the same code.
OOURA = '''Copyright Takuya OOURA, 1996-2001
http://www.kurims.kyoto-u.ac.jp/~ooura/fft.html

You may use, copy, modify and distribute this code for any purpose (include
commercial use) and without fee. Please refer to this package when you modify
this code.'''
PFFFT = '''Copyright (c) 2013  Julien Pommier ( pommier@modartt.com )

Based on original fortran 77 code from FFTPACKv4 from NETLIB,
authored by Dr Paul Swarztrauber of NCAR, in 1985.

As confirmed by the NCAR fftpack software curators, the following
FFTPACKv5 license applies to FFTPACKv4 sources. My changes are
released under the same terms.

FFTPACK license:

http://www.cisl.ucar.edu/css/software/fftpack5/ftpk.html

Copyright (c) 2004 the University Corporation for Atmospheric
Research ("UCAR"). All rights reserved. Developed by NCAR's
Computational and Information Systems Laboratory, UCAR,
www.cisl.ucar.edu.

Redistribution and use of the Software in source and binary forms,
with or without modification, is permitted provided that the
following conditions are met:

- Neither the names of NCAR's Computational and Information Systems
Laboratory, the University Corporation for Atmospheric Research,
nor the names of its sponsors or contributors may be used to
endorse or promote products derived from this Software without
specific prior written permission.

- Redistributions of source code must retain the above copyright
notices, this list of conditions, and the disclaimer below.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions, and the disclaimer below in the
documentation and/or other materials provided with the
distribution.

THIS SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING, BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE CONTRIBUTORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES OR OTHER LIABILITY, WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS WITH THE
SOFTWARE.'''


def cargo(*a):
    r = subprocess.run(['cargo', *a], cwd=ROOT, stdout=subprocess.PIPE, text=True, encoding='utf-8')  # it says itself what is wrong
    return r.stdout if r.returncode == 0 else sys.exit('cargo failed')


def linked():
    """The packages inside the program, without our own two."""
    tree = cargo('tree', '--locked', '-p', 'voxio', '--target', TARGET, '-e', 'normal,no-proc-macro', '--prefix', 'none')
    names = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
    all_ = json.loads(cargo('metadata', '--locked', '--format-version', '1', '--filter-platform', TARGET))['packages']
    got = [p for p in all_ if (p['name'], 'v' + p['version']) in names]
    lost = names - {(p['name'], 'v' + p['version']) for p in got}
    if lost: sys.exit(f'cargo metadata does not know {sorted(lost)}')
    return sorted((p for p in got if p['name'] not in ('voxio', 'voxio-core')), key=lambda p: (p['name'], p['version']))


def chosen(files, licence):
    """One licence is enough where the choice is ours: MIT, whose texts are short. Notices always stay."""
    choice = re.search(r'\bOR\b|/', licence) and ' AND ' not in licence
    if not choice: return files
    keep = [f for f in files if re.match(r'notice|copyright', f.name, re.I)]; rest = [f for f in files if f not in keep]
    mit = [f for f in rest if re.search(r'mit', f.name, re.I)] if 'MIT' in licence else []
    return keep + (mit or [f for f in rest if not OTHER.search(f.name)] or [f for f in rest if re.search('apache', f.name, re.I)] or rest)


def texts(p):
    """The licence files of a package: (which part, file)."""
    d = Path(p['manifest_path']).parent; lic = p['license'] or ''; by = collections.defaultdict(list)
    for f in sorted(d.rglob('*')):
        if f.is_file() and NAME.match(f.name) and not CODE.search(f.name) and not SKIP & set(f.relative_to(d).parts[:-1]): by[f.parent].append(f)
    if d not in by and ROOT / 'vendor' in d.parents:  # part of a workspace, which has the texts at its top
        for up in d.parents:
            if up == ROOT / 'vendor': break
            by[d] = [f for f in sorted(up.iterdir()) if f.is_file() and NAME.match(f.name)]
            if by[d]: break
    who = f'{p["name"]} {p["version"]}'; out, dropped = [], []
    for at, files in by.items():
        inner = at != d; use = chosen(files, 'MIT OR Apache-2.0' if inner else lic)
        out += [(f'{who} ({at.relative_to(d).as_posix()})' if inner else who, f) for f in use]
        if not inner: dropped = [f for f in files if f not in use]
    return out, [l for f in dropped for l in split(read(f))[0] if 'Free Software Foundation' not in l], bool(by.get(d))


def read(f):
    t = f.read_text('utf-8-sig', 'replace').replace('\r\n', '\n').replace('\f', '\n').strip('\n')
    return re.sub(r'^// ?', '', t, flags=re.M) if all(l.startswith('//') for l in t.split('\n') if l.strip()) else t


def split(text):
    """The copyright lines at the head of a text, and the text without them. Lines further down stay in the text."""
    lines, own, head, goes = text.split('\n'), [], [], False
    for i, l in enumerate(lines + ['']):
        m = LINE.match(l); plain = ' '.join(l.split())
        if m: own.append(' '.join(m[1].split()).rstrip('*/ ')); goes = True
        elif goes and plain and not START.match(plain): own[-1] += ' ' + plain  # the names go on in the next line
        elif plain and (len(words(l)) > 45 or own and not plain.lower().startswith('all rights')): break
        else: goes = False; head.append(l)
    return own, re.sub(r'\n{3,}', '\n\n', '\n'.join(head + lines[i:])).strip('\n')


def heads(p):
    """Licences that stand in the sources themselves: (which part, text)."""
    d = Path(p['manifest_path']).parent
    for f in sorted(d.rglob('*')):
        at = f.relative_to(d)
        if f.suffix not in ('.rs', '.c', '.h', '.inc') or SKIP & set(at.parts[:-1]) or ELSE.search(at.as_posix()) or not f.is_file(): continue
        for m in NOTE.finditer(f.read_text('utf-8', 'replace').replace('\r\n', '\n')):
            if not TERMS.search(words(m[0])): continue
            t = re.sub(r'^[ \t]*(//|/\*+|\*+(?!/))?[ \t]?|[ \t]*\*+/[ \t]*$', '', m[0], flags=re.M).strip('\n')
            if own := [l for l in t.split('\n') if LINE.match(l)]: yield f'{p["name"]} {p["version"]} ({at.as_posix()})', t, own


def holder(l):
    """Who a copyright line names, without the years."""
    return words(re.sub(r'<.*?>|\(c\)|©|\b(portions|copyright|all rights reserved|see the)\b.?|[\d,-]+', ' ', l, flags=re.I))


def words(t): return re.sub(r'[^a-z0-9]+', ' ', t.lower()).strip()


def key(body):
    k = re.sub(r'^(the )?(mit|isc|bsd 3 clause)( license)?( mit| isc)? ', '', re.sub(r'^all rights reserved ', '', words(body)))
    m = re.search(r'end of terms and conditions(.*)', k)
    return k[:m.end() - len(m[1])] if m and len(m[1]) < 1600 else k  # how to use the Apache licence is not part of it


def title(k):
    for t, w in (('Apache License 2.0', 'apache license version 2 0 january'), ('Mozilla Public License 2.0', 'mozilla public license version 2 0'),
                 ('MIT License', 'permission is hereby granted free of charge to any person'), ('ISC License', 'permission to use copy modify and'),
                 ('BSD License', 'redistribution and use in source and binary forms'), ('Unicode License', 'unicode'), ('Community Data License Agreement', 'community data license')):
        if k.startswith(w): return t
    return 'Notice'


def notices(packs, above):
    """The part below MARK."""
    found = {}  # key → {body, who: {copyright lines: [parts]}}
    def add(who, text, more=()):
        own, body = split(text); k = key(body)
        g = found.setdefault(k, {'body': body, 'who': collections.defaultdict(list)})
        g['who'][tuple(dict.fromkeys([*own, *more]))].append(who)
    have = {p['id']: texts(p) for p in packs}; bare = []
    for p in packs:
        out, more, own = have[p['id']]
        for who, f in out: add(who, read(f), more if own and who.endswith(p['version']) else ())
        if own: continue
        near = next((q for q in packs if q is not p and p['repository'] and q['repository'] == p['repository'] and q['license'] == p['license'] and have[q['id']][2]), None)
        if near:
            who = f'{p["name"]} {p["version"]}'
            for _, f in have[near['id']][0]:
                if f.parent == Path(near['manifest_path']).parent: add(who, read(f), have[near['id']][1])
        else: bare.append(p)
    # A package that brings no text gets the usual one, with its authors.
    for p in bare:
        want = 'MIT License' if 'MIT' in (p['license'] or '') else {'BSD-3-Clause': 'BSD License', 'MPL-2.0': 'Mozilla Public License 2.0'}.get(p['license'])
        fits = [(sum(map(len, g['who'].values())), k) for k, g in found.items() if title(k) == want and (want != 'BSD License' or 'neither the name of the copyright holder' in k)]
        if not fits: sys.exit(f'No text for {p["name"]} ({p["license"]}): add one by hand')
        by = ', '.join(re.sub(r'\s*<.*?>', '', a) for a in p['authors']) or f'the authors of {p["name"]}'
        found[max(fits)[1]]['who'][(f'Copyright (c) {by}',)].append(f'{p["name"]} {p["version"]}')
    # Whoever is named only in the head of a source file.
    known = words(' '.join([above, *(g['body'] for g in found.values()), *(l for g in found.values() for own in g['who'] for l in own)]))
    for p in packs:
        for who, t, own in heads(p):
            if all(holder(l) in known for l in own): continue
            add(who, t); known += ' ' + words(t)
    add('sonora-fft (Ooura FFT, src/fft4g.rs, src/ooura_fft.rs)', OOURA)
    add('sonora-fft (PFFFT and FFTPACK, src/pffft.rs)', PFFFT)
    add('WebView2 loader (Microsoft, inside webview2-com-sys)', WEBVIEW)
    mit = max((sum(map(len, g['who'].values())), k) for k, g in found.items() if title(k) == 'MIT License')[1]
    found[mit]['who'][('Copyright (c) The Rust Project Contributors',)].append('Rust standard library')

    mpl = [p for p in packs if 'MPL' in (p['license'] or '')]; ours = [p['name'] for p in mpl if ROOT / 'vendor' in Path(p['manifest_path']).parents]
    out = [MARK, '', f'{len(packs)} libraries. Each text stands here once, below the copyright lines and the parts it belongs to.', '',
           'Under the Mozilla Public License 2.0: ' + ', '.join(f'{p["name"]} {p["version"]}' for p in mpl) + '.',
           'Their source is at https://crates.io/crates/<name>/<version>. Changed by us: ' + ', '.join(ours) + '; that source is in the folder vendor',
           'of https://github.com/artechio/vox-io, together with the source of Vox I/O itself.', '']
    kept = words(above)
    for k, g in sorted(found.items(), key=lambda x: (title(x[0]), -sum(map(len, x[1]['who'].values())), x[0])):
        out += [f'----- {title(k)} -----', '']
        for own, who in sorted(g['who'].items(), key=lambda x: x[1]): out += [*own, '  ' + ', '.join(dict.fromkeys(who))]
        there = k.startswith('apache license') and k in kept
        out += ['', 'The text is the Apache License 2.0 further up in this file.' if there else '\n'.join(l.rstrip() for l in g['body'].split('\n')), '']
    return '\n'.join(out).rstrip('\n') + '\n'


def main():
    old = FILE.read_text('utf-8'); above = old.split(MARK)[0].rstrip('\n'); new = f'{above}\n\n{notices(linked(), above)}'
    if '--check' in sys.argv:
        if new != old: sys.exit('LICENSES.txt is out of date: run python3 tools/licences.py')
        print('LICENSES.txt is up to date'); return
    with open(FILE, 'w', encoding='utf-8', newline='\n') as f: f.write(new)
    print(f'LICENSES.txt: {len(new.encode()) // 1024} KB')


if __name__ == '__main__': main()
