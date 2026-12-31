"""家具を組み立てる部品 (箱・回転体・管・本・植物など)。build_items.py が使う。座標は x 右, y 上, z 手前, m"""
import math, random
from mathutils import Matrix, Vector
R = random.Random(7); H = 1.7; TOP = 1.7*2
V, F, COL, EMIT, SWAY, BREATH, SMOOTH = [], [], [], [], [], [], []
class C(tuple):
    """色。slot はアプリで塗り替えられる区分け (0 は固定)"""
    slot = 0
def tone(c, k): r = C(min(1, x*k) for x in c); r.slot = getattr(c, 'slot', 0); return r
def dark(c): return tone(c, .55)
def light(c): return tone(c, 1.45)
def hexc(s): return C(((int(s[i:i+2], 16)/255+.055)/1.055)**2.4 for i in (0, 2, 4))
def vary(c, a=.08): return tone(c, 1+R.uniform(-a, a))
M = [Matrix()]  # 置き場所の積み重ね
class at:
    def __init__(s, x=0, y=0, z=0, ry=0, rx=0, rz=0, k=1): s.m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(ry, 4, 'Y') @ Matrix.Rotation(rx, 4, 'X') @ Matrix.Rotation(rz, 4, 'Z') @ Matrix.Scale(k, 4)
    def __enter__(s): M.append(M[-1] @ s.m)
    def __exit__(s, *a): M.pop()
def mesh(vs, fs, col, emit=0., smooth=False, sway=None, breath=None):
    o = len(V)
    for v in vs: V.append(tuple(M[-1] @ Vector(v))); SWAY.append(sway(v) if sway else 0.); BREATH.append(breath(v) if breath else 0.)
    for i, f in enumerate(fs): F.append(tuple(o+k for k in f)); COL.append(col(i) if callable(col) else col); EMIT.append(emit); SMOOTH.append(smooth)
def grid(p, u, v, nu, nv, col, **k):
    """p から u と v の向きに張る板。表は u×v の側"""
    p, u, v = Vector(p), Vector(u), Vector(v)
    mesh([p+u*i/nu+v*j/nv for j in range(nv+1) for i in range(nu+1)], [(a := j*(nu+1)+i, a+1, a+nu+2, a+nu+1) for j in range(nv) for i in range(nu)], col, **k)
def box(x0, x1, y0, y1, z0, z1, col, skip='', step=.16, bev=0., **k):
    """skip: 見えない面 (x X y Y z Z の小文字が小さい側)。step: 光のむらを拾う分割の細かさ"""
    n = lambda a: max(1, min(24, math.ceil(abs(a)/step))); a, b, c = x1-x0, y1-y0, z1-z0; e = bev
    for s, p, u, v in (('X', (x1, y0+e, z1-e), (0, 0, -c+2*e), (0, b-2*e, 0)), ('x', (x0, y0+e, z0+e), (0, 0, c-2*e), (0, b-2*e, 0)), ('Y', (x0+e, y1, z1-e), (a-2*e, 0, 0), (0, 0, -c+2*e)),
                       ('y', (x0+e, y0, z0+e), (a-2*e, 0, 0), (0, 0, c-2*e)), ('Z', (x0+e, y0+e, z1), (a-2*e, 0, 0), (0, b-2*e, 0)), ('z', (x1-e, y0+e, z0), (-a+2*e, 0, 0), (0, b-2*e, 0))):
        if s not in skip: grid(p, u, v, n(Vector(u).length), n(Vector(v).length), col, **k)
    if e:  # 面取り (縦4辺と上の4辺)
        for x, xe, z, ze, w in ((x1, x1-e, z1, z1-e, 0), (x1, x1-e, z0, z0+e, 1), (x0, x0+e, z0, z0+e, 0), (x0, x0+e, z1, z1-e, 1)):
            q = [(xe, y0+e, z), (x, y0+e, ze), (x, y1-e, ze), (xe, y1-e, z)]; mesh(q, [(0, 1, 2, 3) if w == 0 else (3, 2, 1, 0)], col, **k)
            mesh([(xe, y1-e, z), (x, y1-e, ze), (xe, y1, ze)], [(0, 1, 2) if w == 0 else (2, 1, 0)], col, **k)
        for q in ([(x0+e, y1-e, z1), (x1-e, y1-e, z1), (x1-e, y1, z1-e), (x0+e, y1, z1-e)], [(x1, y1-e, z1-e), (x1, y1-e, z0+e), (x1-e, y1, z0+e), (x1-e, y1, z1-e)],
                  [(x1-e, y1-e, z0), (x0+e, y1-e, z0), (x0+e, y1, z0+e), (x1-e, y1, z0+e)], [(x0, y1-e, z0+e), (x0, y1-e, z1-e), (x0+e, y1, z1-e), (x0+e, y1, z0+e)]): mesh(q, [(0, 1, 2, 3)], col, **k)
def lathe(prof, n, col, close=True, **k):
    """prof: (半径, 高さ) を下から"""
    vs = [(r*math.cos(2*math.pi*i/n), y, -r*math.sin(2*math.pi*i/n)) for r, y in prof for i in range(n)]
    fs = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(prof)-1) for i in range(n)]
    k.setdefault('smooth', True); mesh(vs, fs, (lambda i: col(i//n)) if callable(col) else col, **k)
    if close and prof[-1][0] > 1e-4: r, y = prof[-1]; mesh([(r*math.cos(2*math.pi*i/n), y, -r*math.sin(2*math.pi*i/n)) for i in range(n)], [tuple(range(n))], col(len(prof)) if callable(col) else col, **{**k, 'smooth': False})
def ball(r, col, nu=10, nv=6, **k):
    rx, ry, rz = r if isinstance(r, tuple) else (r, r, r); p = [(math.sin(math.pi*j/nv), -math.cos(math.pi*j/nv)) for j in range(nv+1)]
    vs = [(rx*a*math.cos(2*math.pi*i/nu), ry*b, -rz*a*math.sin(2*math.pi*i/nu)) for a, b in p for i in range(nu)]
    mesh(vs, [(j*nu+i, j*nu+(i+1) % nu, (j+1)*nu+(i+1) % nu, (j+1)*nu+i) for j in range(nv) for i in range(nu)], col, smooth=True, **k)
def tube(pts, r, col, n=6, **k):
    pts = [Vector(p) for p in pts]; vs = []
    for i, p in enumerate(pts):
        d = (pts[min(i+1, len(pts)-1)]-pts[max(i-1, 0)]).normalized(); a = d.cross(Vector((0, 1, 0)) if abs(d.y) < .9 else Vector((1, 0, 0))).normalized(); b = d.cross(a)
        vs += [p+(a*math.cos(2*math.pi*j/n)+b*math.sin(2*math.pi*j/n))*(r(i/(len(pts)-1)) if callable(r) else r) for j in range(n)]
    mesh(vs, [(i*n+j, i*n+(j+1) % n, (i+1)*n+(j+1) % n, (i+1)*n+j) for i in range(len(pts)-1) for j in range(n)], col, smooth=True, **k)

# ── 本
BOOK = [hexc(c) for c in ('a8442f', 'c9673a', 'd98f3e', 'e0b65c', '4f7a6c', '2f5a5e', '3c4f73', '6b7fa3', '7a4a5e', '51302a', 'e8dcc0', 'b9a78a', '8d9a5b', 'c98a86', '2e2a2c')]
PAGE = hexc('efe2c6')
def book(w, h, d, col, up='Z', deco=True):
    """背を手前 (+z) に向けて立つ本。左下奥が原点"""
    c = min(.004, w*.15)
    box(0, w, 0, h, 0, d, col, skip='yz', step=9)
    mesh([(c, h+.0006, d-c), (w-c, h+.0006, d-c), (w-c, h+.0006, 0), (c, h+.0006, 0)], [(0, 1, 2, 3)], PAGE)  # 小口
    if deco and w > .022:
        g = GOLD if sum(col) < 1.2 else BOOK[9]
        for a, b in R.choice([[(.12, .15), (.82, .85)], [(.62, .82)], [(.1, .13), (.16, .18), (.8, .83)], [(.5, .78), (.12, .14)]]): mesh([(w*.12, h*a, d+.0008), (w*.88, h*a, d+.0008), (w*.88, h*b, d+.0008), (w*.12, h*b, d+.0008)], [(0, 1, 2, 3)], g)
def row(x0, x1, hmax, d, fill=1.):
    """棚1段分。ときどき傾けたり、横に積んだりする"""
    x = x0+.006; end = x0+(x1-x0)*fill
    while x < end-.02:
        q = R.random()
        if q < .07 and end-x > .2:  # 横積み
            y = 0; w = R.uniform(.15, .19)
            for _ in range(R.randint(2, 4)):
                t = R.uniform(.022, .038)
                if y+t > hmax-.05: break
                with at(x+R.uniform(0, .01), y+t, d-.17, rz=-math.pi/2): book(t, w-.01, .15, vary(R.choice(BOOK)))
                y += t+.001
            x += w+.012; continue
        base = R.choice(BOOK); n = R.choice((1, 1, 1, 2, 3, 4)); w = R.uniform(.02, .046); h = R.uniform(.64, .93)*hmax
        for _ in range(n):  # 同じ全集
            if x+w > end: return
            with at(x, 0, d-.155+R.uniform(-.008, .008)): book(w-.0015, h, .145, vary(base, .05))
            x += w
        if R.random() < .1 and x+.09 < end:
            w = .03; a = .22
            with at(x+.004+math.sin(a)*.2*hmax/.3, 0, d-.16, rz=a): book(w, hmax*.72, .145, vary(R.choice(BOOK)))
            x += .05+math.sin(a)*.2*hmax/.3
def pile(n, k=1.):
    y = 0
    for _ in range(n):
        t, w, d = R.uniform(.028, .05)*k, R.uniform(.2, .26)*k, R.uniform(.15, .19)*k
        with at(0, y, 0, ry=R.uniform(-.35, .35)):
            c = vary(R.choice(BOOK)); box(-w/2, w/2, 0, .004, -d/2, d/2, c, step=9); box(-w/2+.004, w/2-.006, .004, t-.004, -d/2+.005, d/2-.005, PAGE, skip='yY', step=9); box(-w/2, w/2, t-.004, t, -d/2, d/2, c, step=9); box(-w/2-.002, -w/2+.004, 0, t, -d/2, d/2, c, step=9)
        y += t+.001
    return y
GOLD = hexc('d9a441')
def shelf(w, h, d, rows, wood, fills=None, gaps=()):
    """奥の面が z=0、左下が原点の本棚"""
    t = .032
    box(0, t, 0, h, 0, d, wood, skip='yz', bev=.005); box(w-t, w, 0, h, 0, d, wood, skip='yz', bev=.005); box(-.02, w+.02, h, h+.04, 0, d+.025, wood, skip='z', bev=.008); box(t, w-t, 0, .07, 0, d-.02, dark(wood), skip='yzxX')
    grid((t, .07, .004), (w-2*t, 0, 0), (0, h-.07, 0), int(w/.12), int(h/.1), dark(wood)); u = (h-.07)/rows
    for i in range(rows):
        y = .07+i*u; box(t, w-t, y-.012, y+.012, .005, d-.008, wood, skip='zxX')
        with at(0, y+.0125, 0):
            if i in gaps: continue
            row(t, w-t, u-.045, d-.03, fills[i] if fills else R.choice((1, 1, .86, .94)))

# ── 植物・小物
LEAF = [hexc(c) for c in ('5d8a4a', '6fa055', '4a7546', '86b366')]
def pot(r, h, col): lathe([(r*.72, 0), (r*.95, h*.75), (r*1.05, h*.76), (r*1.05, h), (r*.9, h), (r*.88, h*.88)], 14, col, close=False); lathe([(r*.88, h*.88), (.0, h*.9)], 10, hexc('4a3226'), close=False)
def leaf(l, w, bend, col, sw):
    n = 5; vs = []
    for i in range(n+1):
        t = i/n; a = bend*t; x, y = l*t*math.cos(a*.6), l*t*math.sin(.9-a); q = w*math.sin(math.pi*min(1, t*.94+.06))**.8
        vs += [(x, y+q*.18, -q), (x, y, 0), (x, y+q*.18, q)]
    mesh(vs, [f for i in range(n) for f in ((3*i+1, 3*i+4, 3*i+3, 3*i), (3*i+2, 3*i+5, 3*i+4, 3*i+1))], col, smooth=True, sway=lambda v: sw*max(0, v[0])/l)
def bush(n, l, w, sw=.5):
    for i in range(n):
        with at(0, 0, 0, ry=i*2.4+R.uniform(-.2, .2), rz=R.uniform(-.1, .55)): leaf(l*R.uniform(.7, 1.1), w, R.uniform(.7, 1.6), vary(R.choice(LEAF)), sw)
def vine(l, side=1):
    for k in range(4):
        ph = R.uniform(0, 6); L = l*R.uniform(.55, 1); x = (k-1.5)*.05
        pts = [(x+.02*math.sin(ph+t*5), .02-L*t, .035+.02*math.sin(t*7+ph)) for t in [i/8 for i in range(9)]]; tube(pts, .003, LEAF[2], 4, sway=lambda v: max(0, -v[1])*1.2)
        for i, p in enumerate(pts[1:]):
            with at(*p, ry=R.uniform(-1.2, 1.2)-math.pi/2, rz=-.6): mesh([(0, 0, 0), (.03, .008, -.02), (.055, 0, 0), (.03, .008, .02)], [(0, 3, 2, 1)], vary(R.choice(LEAF)), sway=lambda v, y=p[1]: max(0, -y)*1.2)
def mug(col): lathe([(.026, 0), (.031, .006), (.031, .066), (.027, .066), (.026, .05)], 14, col, close=False); lathe([(.026, .05), (0, .05)], 14, hexc('5a3420'), close=False); tube([(.03, .055, 0), (.052, .05, 0), (.052, .022, 0), (.03, .014, 0)], .0055, col, 6)
def cushion(w, h, d, col): 
    n = 8; vs = []; fs = []
    for s in (1, -1):
        o = len(vs)
        for j in range(n+1):
            for i in range(n+1): u, v = i/n*2-1, j/n*2-1; e = (1-u**4)*(1-v**4); p = 1-.10*(1-abs(u))*abs(v)-.0; q = 1-.10*(1-abs(v))*abs(u); vs.append((u*w/2*q, v*h/2*p, s*d/2*e**.5))
        fs += [((a := o+j*(n+1)+i), a+1, a+n+2, a+n+1)[::s] for j in range(n) for i in range(n)]
    mesh(vs, fs, col, smooth=True)
def curtain(w, h, z_amp, col, n=22, m=9):  # 上で束ねた布
    vs = [((i/n-.5)*w*(1-.30*math.sin(math.pi*min(1, t*1.25))), -h*t, z_amp*math.sin(i/n*math.pi*7)*(.6+.4*t)) for t in [j/m for j in range(m+1)] for i in range(n+1)]
    fs = [((a := j*(n+1)+i), a+n+1, a+n+2, a+1) for j in range(m) for i in range(n)]
    mesh(vs, fs, col, smooth=True, sway=lambda v: .55*(-v[1]/h)**2)
LAMPS = []  # (位置, 強さW, 半径, 色)
WARM = (1, .62, .30)
def lamp(x, y, z, watt, r=.03, c=WARM): p = M[-1] @ Vector((x, y, z)); LAMPS.append((tuple(p), watt, r, c))
def shade(r0, r1, h, col, e): lathe([(r0, 0), (r0*.5+r1*.5, h*.5), (r1, h)], 18, col, close=False, emit=e)

