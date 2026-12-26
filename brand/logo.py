"""The Vox I/O logo as equations. No dependencies: python3 brand/logo.py writes the SVG files beside it.

Bars, n = 0..3 counted from the middle, mirrored left and right, y pointing down:
    centre       x(n) = C ± (X1 n + X2 n²)
    top          t(n) = T0 + T1 n + T2 n²
    height       h(n) = H0 + H1 sin(n·30°)
    half width   a(n) = A0 + A1 n + A2 n²
Outline of every bar, s from -1 (top) to 1 (bottom):
    x(s) = ± (a - m·s·h/2) · √(1 - |s|^q)        y(s) = t + h (1 + s)/2
Letters: O is an ellipse minus an ellipse, the rest are straight strokes of two weights.
"""
from math import sin, cos, pi, sqrt, radians, hypot
from pathlib import Path

ARTECH = '#00c49a'                         # the default colour; in the app it follows the theme
W, C = 430.4, 215.2
X1, X2 = 42.5, 3.12
T0, T1, T2 = 216.8, -93.0, 7.05
H0, H1 = 66.0, 119.2
A0, A1, A2 = 16.6, 0.58, 0.86
M, Q = 0.046, 5.7
# Letters
TOP, BASE = 318.4, 388.7
HEAVY, LIGHT = 19.6, 16.8                  # V and I; X and the slash
LEAN, CROSS = 0.487, 0.858                 # run per rise: V and the slash; X
OX, OY, IX, IY = 39.5, 36.7, 20.6, 19.1    # O, outside and inside

def bar(n):
    return X1*n + X2*n*n, T0 + T1*n + T2*n*n, H0 + H1*sin(radians(30*n)), A0 + A1*n + A2*n*n
def edge(n, t):
    """Right outline; t from -1 to 1. The sine keeps the points even where the curve closes."""
    _, top, h, a = bar(n); s = sin(pi*t/2)
    return (a - M*s*h/2)*sqrt(max(0, 1 - abs(s)**Q)), top + h*(1 + s)/2
def slope(n, t, e=1e-5):
    if abs(t) > 1 - e: k = (1 if t < 0 else -1); (x, y) = edge(n, t + k*e); (x0, y0) = edge(n, t); return (k*(x - x0)/e, 0)
    (x, y), (u, v) = edge(n, t - e), edge(n, t + e); return (u - x)/2/e, (v - y)/2/e
KNOTS = (-1, -.78, -.58, -.38, 0, .38, .58, .78, 1)
f = lambda v: f'{v:.2f}'.rstrip('0').rstrip('.').replace('-0', '0') if abs(v) < .005 else f'{v:.2f}'.rstrip('0').rstrip('.')
def segments(n):
    """Cubic Béziers that share point and direction at every knot."""
    for a, b in zip(KNOTS, KNOTS[1:]):
        p, q, u, v, d = edge(n, a), edge(n, b), slope(n, a), slope(n, b), (b - a)/3
        yield p, (p[0] + u[0]*d, p[1] + u[1]*d), (q[0] - v[0]*d, q[1] - v[1]*d), q
def bar_path(n, cx, wide=1):
    seg = list(segments(n)); at = lambda k, p: f'{f(cx + k*wide*p[0])} {f(p[1])}'
    d = 'M' + at(1, seg[0][0]) + ''.join('C' + ' '.join(at(1, p) for p in s[1:]) for s in seg)
    return d + ''.join('C' + ' '.join(at(-1, p) for p in (s[2], s[1], s[0])) for s in reversed(seg)) + 'Z'
def bars(): return [bar_path(abs(n), C + (1 if n > 0 else -1)*bar(abs(n))[0]) for n in range(-3, 4)]

def few():
    """Five bars for tiny sizes: the same laws at n = 0, 1.5 and 3, drawn wider so they do not melt together."""
    return [bar_path(abs(n), C + (1 if n > 0 else -1)*bar(abs(n))[0], 1.32) for n in (-3, -1.5, 0, 1.5, 3)]
def icon(small):
    side = 446 if small else 452; x, y = C - side/2, 142 - side/2; r = side*.225
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{f(x)} {f(y)} {side} {side}"><title>Vox I/O</title><rect x="{f(x)}" y="{f(y)}" width="{side}" height="{side}" rx="{f(r)}" fill="#0b0c0e"/>'
            + ('' if small else f'<rect x="{f(x + 2)}" y="{f(y + 2)}" width="{side - 4}" height="{side - 4}" rx="{f(r - 2)}" fill="none" stroke="#fff" stroke-opacity=".16" stroke-width="4"/>')
            + f'<g fill="{ARTECH}">' + ''.join(f'<path d="{p}"/>' for p in (few() if small else bars())) + '</g></svg>\n')

def poly(*p): return 'M' + 'L'.join(f'{f(x)} {f(y)}' for x, y in p) + 'Z'
def ring(cx):
    cy = (TOP + BASE)/2; e = lambda rx, ry, s: f'M{f(cx - rx)} {f(cy)}' + ''.join(f'A{f(rx)} {f(ry)} 0 0 {s} {f(cx + k*rx)} {f(cy)}' for k in (1, -1)) + 'Z'
    return e(OX, OY, 1) + e(IX, IY, 0)
def letters():
    H = BASE - TOP; w = lambda s, k: s*hypot(1, k)           # weight measured across the stroke, not along the line
    v, x, z = w(HEAVY, LEAN), w(LIGHT, CROSS), w(LIGHT, LEAN); o = LEAN*H; c, b = 44.7, 10.3; l = c - b - o   # middle and half foot of the V
    V = poly((l, TOP), (l + v, TOP), (c, TOP + (c - l - v)/LEAN), (2*c - l - v, TOP), (2*c - l, TOP), (c + b, BASE), (c - b, BASE))
    m, y, r = 206.7, (TOP + BASE)/2, CROSS*H/2; g = x/2; i = g/CROSS
    X = poly((m - r - g, TOP), (m - r + g, TOP), (m, y - i), (m + r - g, TOP), (m + r + g, TOP), (m + g, y), (m + r + g, BASE), (m + r - g, BASE), (m, y + i), (m - r + g, BASE), (m - r - g, BASE), (m - g, y))
    I = poly((275, TOP), (275 + HEAVY, TOP), (275 + HEAVY, BASE), (275, BASE)); q = 301.5
    slash = poly((q + o, TOP), (q + o + z, TOP), (q + z, BASE), (q, BASE))
    return [V, ring(124.4), X, I, slash, ring(W - OX)]

def svg(paths, box, fill, title='Vox I/O'):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" fill="{fill}" fill-rule="evenodd"><title>{title}</title>' + ''.join(f'<path d="{p}"/>' for p in paths) + '</svg>\n'
if __name__ == '__main__':
    out = Path(__file__).parent; full = f'0 -1 {W} 393'; side = 376
    # The app draws its icon and mark itself, in the colour of the theme.
    (out.parent/'ui/logo.js').write_text(f"// Written by brand/logo.py.\nconst LOGO = {{ bars: '{''.join(bars())}', few: '{''.join(few())}' }};\n")
    (out/'voxio-icon.svg').write_text(icon(False)); (out/'voxio-icon-small.svg').write_text(icon(True))
    for name, colour in (('', '#111'), ('-white', '#fff'), ('-artech', ARTECH)):
        (out/f'voxio-logo{name}.svg').write_text(svg(bars() + letters(), full, colour))
        (out/f'voxio-mark{name}.svg').write_text(svg(bars(), f'{f(C - side/2)} {f(142 - side/2)} {side} {side}', colour))
