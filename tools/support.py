"""Copies the goal and the supporters from Reymit into support.json, which the start page of the app shows.

Run by .github/workflows/support.yml. The links of the two overlays come from the secrets REYMIT_GOAL and REYMIT_LIST.
Their keys can do more than read, so nothing here may print an address. An answer that is not clear changes nothing."""
import html, json, os, re, sys, time, urllib.request
from decimal import Decimal, InvalidOperation
from pathlib import Path

FILE = Path(__file__).parent.parent / 'support.json'
SITE = os.environ.get('REYMIT_SITE', 'https://reymit.ir')
PEOPLE, LONG = 60, 80  # so many people, so many letters of a name


def ask(secret, need):
    link = os.environ.get(secret, '').strip()
    if not link: sys.exit(f'The secret {secret} is missing')
    found = re.search(r'key=([^&\s]+)', link); key = found[1] if found else link
    if not re.fullmatch(r'[\w%=+/.~-]+', key, re.A): sys.exit(f'The secret {secret} is not a link of an overlay')
    # Without the page it is asked from, Reymit answers 400.
    page = urllib.request.Request(f'{SITE}/overlay/data.php?NWSL=1&key={key}&md5sum=0&md5overlaydata=0&startedat=0&lastupdate=0', headers={'User-Agent': 'vox-io', 'Referer': f'https://reymit.ir/overlay/?key={key}'})
    for wait in (5, 15, None):
        try:
            with urllib.request.urlopen(page, timeout=60) as r: text = r.read(4 << 20).decode('utf-8-sig')
            break
        except Exception as e:
            why = f'{type(e).__name__} {getattr(e, "code", "")}'.strip()
            if wait is None: sys.exit(f'{secret}: Reymit does not answer ({why})')
            time.sleep(wait if SITE.startswith('https') else 0)
    try: v = json.loads(text)
    except ValueError: sys.exit(f'{secret}: Reymit did not send data')
    if not isinstance(v, dict) or need not in v: sys.exit(f'{secret}: nothing about "{need}", is it the right link?')
    return v[need]


def toman(v):
    """Whole toman; what cannot be read counts as nothing, because one odd number would break the file for everybody."""
    try: n = Decimal(str(v).replace(',', ''))
    except InvalidOperation: return 0
    return int(n) if n.is_finite() and 0 < n < 10 ** 15 else 0


def person(t):
    # The overlay puts names into its page as HTML, the app as plain text. Other currencies: the name without a number.
    ours = t.get('currency') in (None, '', 'Toman'); sum_ = t['real_amount'] if t.get('real_amount') is not None else t.get('amount')
    return {'name': html.unescape(str(t.get('name') or '')).strip()[:LONG].strip(), 'amount': toman(sum_) if ours else 0}


def main():
    old = json.loads(FILE.read_text('utf-8')); goal, all_ = ask('REYMIT_GOAL', 'goal'), ask('REYMIT_LIST', 'transactions')
    if not isinstance(goal, dict) or goal.get('have') not in ('yes', 'no'): sys.exit('The goal cannot be read')
    if not isinstance(all_, list) or not all(isinstance(t, dict) for t in all_): sys.exit('The list cannot be read')
    new = {'english': old.get('english', {}), 'goal': None}
    if goal['have'] == 'yes':
        name, target = str(goal.get('name') or '').strip(), toman(goal.get('goalamount'))
        if not name or not target: sys.exit('The goal cannot be read')
        # Reymit knows one title only; the English one is written by hand into "english".
        new['goal'] = {'title': new['english'].get(name, ''), 'title_fa': name, 'raised': toman(goal.get('donated')), 'target': target}
    new['people'] = [p for p in map(person, reversed(all_)) if p['name']][:PEOPLE]  # the overlay shows the last one first
    if new == old: print('Nothing new'); return
    FILE.write_text(json.dumps(new, ensure_ascii=False, indent=2) + '\n', 'utf-8'); print(f'{len(new["people"])} supporters')


if __name__ == '__main__': main()
