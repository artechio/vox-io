"""Checks of the scripts here: python3 tools/test.py. Run it on your own machine, not in Actions."""
import re, tempfile, licences, support
from pathlib import Path

assert len(support.person({'name': 'x' * 5000, 'amount': 5})['name']) == support.LONG
assert support.person({'name': ' Sara &amp; Ali ', 'amount': '1,000'}) == {'name': 'Sara & Ali', 'amount': 1000}

own, body = licences.split('Copyright 2001 One,\n     Two\n\nRedistribution and use in source and binary forms')
assert own == ['Copyright 2001 One, Two'] and body.startswith('Redistribution')

with tempfile.TemporaryDirectory() as d:  # a licence in the head of a source file, not in its documentation
    (Path(d) / 'a.rs').write_text('// Copyright 2001 One\n//\n// Redistributions in binary form must reproduce this.\n\n//! Docs\nfn a() {}\n')
    (where, head, by), = licences.heads({'name': 'a', 'version': '1', 'manifest_path': d + '/Cargo.toml'})
    assert where == 'a 1 (a.rs)' and by == ['Copyright 2001 One'] and head.endswith('reproduce this.') and licences.holder(by[0]) == 'one'

text = licences.FILE.read_text('utf-8'); ours = text.split(licences.MARK)[1]; packs = licences.linked()
lost = [w for p in packs if not re.search(rf'^  (.*, )?{re.escape(w := p["name"] + " " + p["version"])}(,|$| \()', ours, re.M)]
assert not lost, f'not in LICENSES.txt: {lost}'
for need in ('Redistributions in binary form', 'UNICODE LICENSE V3', 'Jean-Marc Valin, Timothy B. Terriberry', 'Mozilla Public License Version 2.0', 'https://crates.io/crates/', 'Changed by us: symphonia-codec-aac', 'The WebRTC Project Authors',
             'PROVIDED BY DMITRY VYUKOV', 'FFTPACK license', 'Takuya OOURA', 'W3C SHORT NOTICE'):
    assert need in ours, need
assert text == f'{text.split(licences.MARK)[0]}{licences.notices(packs, text.split(licences.MARK)[0].rstrip(chr(10)))}'
print('ok')
