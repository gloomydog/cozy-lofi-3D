"""部屋の箱と、並べ替えられる家具をすべて作り、assets/items.bin にまとめる。光はアプリの中で焼く。
  blender -b --factory-startup --python-exit-code 1 -P tools/build_items.py -- assets/items.bin   (数秒)
家具は床の中心が原点で、正面が手前 (+z)。壁に掛けるものは、壁の面が z=0 で中心が原点。
色の引数は、アプリで塗り替えられる区分け (slot)。ほかの色は変わらない"""
import json, os, struct, sys
sys.dont_write_bytecode = True; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shapes import *
import numpy as np
pi = math.pi; ITEMS, VB, IB, NV, NI = [], [], [], 0, 0
INK, WHITE, ICE, RICE, STEEL, CREAM, ORANGE, YEL, PINK, BLUE, SKY, NAVY = map(hexc, ('24304e', 'eef4fa', 'cfe2f5', 'fffaf0', '9aa7bb', 'f3e6cf', 'ee9440', 'f0cf6a', 'e79aa8', '4a78bd', '8fb7e0', '2c4478'))
WOOD, PALE, RUST, SAND, TEAL = '9a6238', '8fabcf', 'd9764a', 'f0d9b0', '4f7a6c'

def item(id, name, cat, slots=(), mount='floor', **meta):
    """mount: floor 床 / small 床か、ほかの家具の上 / wall 壁 / fixed 動かせない。
    solid: 歩けない範囲 [x0,x1,z0,z1] の並び (なければ全体)。tops: 小物を置ける面 [x0,x1,z0,z1,高さ]
    use: キャラの使い方。kind のほか、座るなら seat [x,z], y (椅子の座面 .34 が 0), hop, lean, exits (降りる所)。desk は天板 [x0,x1,z0,z1,高さ]"""
    def run(f):
        global NV, NI
        for l in (V, F, COL, EMIT, SWAY, BREATH, SMOOTH, LAMPS): l.clear()
        R.seed(id); cs = []
        for i, (_, h) in enumerate(slots): c = hexc(h); c.slot = i+1; cs.append(c)
        f(*cs); P = np.array(V); ls = np.array([len(q) for q in F]); vi = np.concatenate([np.array(q) for q in F])
        fn = np.array([sum(((P[q[k]]-P[q[0]]).__array__()*0+np.cross(P[q[k]]-P[q[0]], P[q[k+1]]-P[q[0]]) for k in range(1, len(q)-1)), np.zeros(3)) for q in F])
        vn = np.zeros_like(P); np.add.at(vn, vi, np.repeat(fn, ls, 0)); unit = lambda a: a/np.maximum(np.linalg.norm(a, axis=1), 1e-12)[:, None]
        sm = np.repeat(np.array(SMOOTH), ls)[:, None]; n = np.where(sm, unit(vn)[vi], np.repeat(unit(fn), ls, 0))
        rec = np.zeros(len(vi), np.dtype([('p', '<i2', 3), ('n', 'i1', 3), ('c', 'u1', 3), ('slot', 'u1'), ('sway', 'u1'), ('breath', 'u1'), ('emit', 'u1')]))
        q = np.round(P*9000); assert abs(q).max() < 32767, id; rec['p'] = q.astype(np.int16)[vi]; rec['n'] = np.round(n*127)
        rec['c'] = np.repeat(np.round(np.sqrt(np.clip(np.array([tuple(c) for c in COL]), 0, 1))*255).astype(np.uint8), ls, 0); rec['slot'] = np.repeat([getattr(c, 'slot', 0) for c in COL], ls)
        rec['sway'] = np.clip(np.array(SWAY)*255, 0, 255)[vi]; rec['breath'] = np.clip(np.array(BREATH)*127, 0, 255)[vi]; rec['emit'] = np.repeat(np.round(np.array(EMIT)*100), ls)
        uq, inv = np.unique(rec, return_inverse=True); inv = inv.ravel(); tri = []; o = 0
        for g in F: tri += [(o, o+i, o+i+1) for i in range(1, len(g)-1)]; o += len(g)
        ix = inv[np.array(tri)]; ix = ix[(ix[:, 0] != ix[:, 1]) & (ix[:, 1] != ix[:, 2]) & (ix[:, 0] != ix[:, 2])]
        _, first = np.unique(ix.ravel(), return_index=True); order = ix.ravel()[np.sort(first)]; remap = np.zeros(len(uq), np.int64); remap[order] = np.arange(len(order)); uq = uq[order]; ix = remap[ix]
        lo, hi = P.min(0), P.max(0); m = dict(id=id, name=name, cat=cat, mount=mount, slots=[list(s) for s in slots], box=[round(float(x), 3) for x in (*lo, *hi)], v=[NV, len(uq)], i=[NI, ix.size], **meta)
        if LAMPS: m['lamps'] = [[*map(lambda x: round(x, 4), p), w, r, *c] for p, w, r, c in LAMPS]
        if mount in ('floor', 'small') and 'solid' not in m: m['solid'] = [] if hi[1]-lo[1] < .13 else [[m['box'][0], m['box'][3], m['box'][2], m['box'][5]]]
        VB.append(uq.tobytes()); IB.append(ix.astype('<u4').tobytes()); NV += len(uq); NI += ix.size; ITEMS.append(m); print(f'{id:18} {len(ix):6} 三角形 {hi-lo}')
    return run

# ══ 部屋の箱 (床・壁・窓・カーテン)。窓は左の壁にあって動かせない
@item('shell', 'Room', '', [('Wall', '6f9488'), ('Stripes', '789d90'), ('Floor', 'b27a4c'), ('Panels', 'f3e6cf'), ('Trim', 'c08a55'), ('Curtains', 'e9b27a')], 'fixed')
def _(WALL, WALL2, FLOOR, PANEL, TRIM, CUR):
    T = .10; SIDE = tone(PANEL, .90); FRAME = tone(PANEL, 1.04)
    n = 14; w = 2*H/n
    for i in range(n):  # 床板
        z = -H+i*w; cuts = sorted(R.uniform(-H+.3, H-.3) for _ in range(2)); cuts = [-H]+([cuts[0], cuts[1]] if cuts[1]-cuts[0] > .5 else [cuts[0]])+[H]
        for a, b in zip(cuts, cuts[1:]): g = .006; grid((a+g/2, 0, z+w-g/2), (b-a-g, 0, 0), (0, 0, -w+g), max(2, round((b-a)/.075)), 3, vary(FLOOR, .10))
    grid((-H, -.006, H), (2*H, 0, 0), (0, 0, -2*H), 8, 8, tone(FLOOR, .35))
    box(-H-T, H+.02, -.16, -.007, -H-T, H+.02, SIDE, skip='', step=.3, bev=.012)  # 台座
    WY0, WY1, WZ0, WZ1 = .80, 2.25, -.62, .52
    def wall(p, u, v, col): grid(p, u, v, max(1, round(Vector(u).length/.085)), max(1, round(Vector(v).length/.085)), col)
    def stripes(p, u, length, y0, y1, k):
        s = .17; a = 0.; u = Vector(u)
        while a < length-1e-6: b = min(length, a+s); grid(Vector(p)+u*a+Vector((0, y0, 0)), u*(b-a), (0, y1-y0, 0), 2, max(1, round((y1-y0)/.085)), WALL if k % 2 else WALL2); a = b; k += 1
    WAIN = .72; stripes((-H, 0, -H), (1, 0, 0), 2*H, WAIN, TOP, 0); wall((-H, 0, -H), (2*H, 0, 0), (0, WAIN, 0), PANEL)
    for z0, z1, y0, y1 in ((-H, WZ0, WAIN, TOP), (WZ1, H, WAIN, TOP), (WZ0, WZ1, WAIN, WY0), (WZ0, WZ1, WY1, TOP)): stripes((-H, 0, z1), (0, 0, -1), z1-z0, y0, y1, int(z1*10) % 2)
    wall((-H, 0, H), (0, 0, -2*H), (0, WAIN, 0), PANEL)
    box(-H-T, H, 0, TOP, -H-T, -H-.002, SIDE, skip='yZ', step=.3); box(-H-T, -H-.002, 0, WY0, -H, H, SIDE, skip='yX', step=.3); box(-H-T, -H-.002, WY1, TOP, -H, H, SIDE, skip='X', step=.3)
    box(-H-T, -H-.002, WY0, WY1, -H, WZ0, SIDE, skip='yYXz', step=.2); box(-H-T, -H-.002, WY0, WY1, WZ1, H, SIDE, skip='yYXz', step=.2)
    box(-H, H, WAIN-.02, WAIN+.025, -H, -H+.022, TRIM, skip='z'); box(-H, -H+.022, WAIN-.02, WAIN+.025, -H, H, TRIM, skip='x'); box(-H, H, 0, .09, -H, -H+.02, TRIM, skip='zy'); box(-H, -H+.02, 0, .09, -H, H, TRIM, skip='xy')
    box(-H, H, TOP-.06, TOP+.02, -H-T, -H+.03, TRIM, bev=.008); box(-H-T, -H+.03, TOP-.06, TOP+.02, -H-T, H, TRIM, bev=.008)
    X0 = -H-.06; zc = (WZ0+WZ1)/2
    for z0, z1, y0, y1 in ((WZ0-.05, WZ0+.02, WY0-.05, WY1+.05), (WZ1-.02, WZ1+.05, WY0-.05, WY1+.05), (WZ0, WZ1, WY0-.05, WY0+.02), (WZ0, WZ1, WY1-.02, WY1+.05)): box(-H-T, -H+.03, y0, y1, z0, z1, FRAME, step=.2)
    box(X0, X0+.03, WY0, WY1, zc-.02, zc+.02, FRAME, step=.2)
    for y in (1.28, 1.76): box(X0, X0+.025, y-.014, y+.014, WZ0, WZ1, FRAME, step=.2)
    box(-H-.02, -H+.09, WY0-.075, WY0-.04, WZ0-.1, WZ1+.1, TRIM, bev=.006); tube([(-H+.09, WY1+.14, WZ0-.24), (-H+.09, WY1+.14, WZ1+.24)], .012, TRIM, 8)
    for z in (WZ0-.26, WZ1+.26):
        with at(-H+.09, WY1+.14, z): ball(.025, TRIM, 8, 5)
    for z in (WZ0-.09, WZ1+.09):
        with at(-H+.09, WY1+.13, z, ry=pi/2): curtain(.30, 1.42, .022, CUR)

# ══ くつろぐ
def side(x): return [[x, 0], [-x, 0]]
@item('bench', 'Window Bench', 'Comfy', [('Wood', WOOD), ('Seat', RUST), ('Cushions', SAND)], tops=[[-.72, .72, -.27, .25, .34]], use=dict(kind='soft', seat=[.16, .095], y=0, hop=.10, lean=0, exits=[[.16, .63], [-.3, .63], [.5, .63]]))
def _(W, S, K):
    with at(ry=-pi/2):
        with at(1.425, 0, .06):
            Z0, Z1, X = -.80, .68, -1.15; box(-H, X, .24, .285, Z0, Z1, W, step=.1, bev=.006); box(-H, X-.02, 0, .03, Z0, Z1, dark(W), skip='y')
            for z in (Z0, -.32, .18, Z1-.03): box(-H, X-.01, .03, .24, z, z+.03, W, skip='yY')
            grid((-H+.16, .03, Z1), (0, 0, Z0-Z1), (0, .21, 0), 12, 2, dark(W)); box(-H, -H+.02, .03, .24, Z0, Z1, W, skip='X')
            for a, b in ((Z0+.03, -.32), (-.29, .18), (.21, Z1-.03)):
                with at(-H+.02, .031, b, ry=pi/2): row(0, b-a, .19, .50, .92)
            box(-H+.01, X+.012, .286, .34, Z0+.015, Z1-.015, S, skip='y', step=.07, bev=.018)
            for z, y, a in ((-.66, .47, .35), (.55, .46, -.3)):
                with at(-H+.13, y, z, ry=pi/2+a*1.2, rx=-.30): cushion(.27, .26, .11, K)
@item('sofa', 'Sofa', 'Comfy', [('Fabric', '7d9a8c'), ('Cushions', SAND), ('Legs', WOOD)], tops=[[-.42, .42, -.12, .25, .345]], use=dict(kind='soft', seat=[0, .10], y=0, hop=.10, lean=.16, exits=[[0, .66], [.4, .66], [-.4, .66]]))
def _(S, K, W):
    for x in (-.56, .56):
        for z in (-.26, .22): box(x-.025, x+.025, 0, .09, z-.025, z+.025, W, skip='yY')
    box(-.62, .62, .08, .22, -.32, .27, S, step=.07, bev=.03)
    for x in (-.225, .225): box(x-.222, x+.222, .21, .345, -.16, .285, S, step=.055, bev=.04)
    with at(0, .20, -.27, rx=-.14): box(-.60, .60, 0, .50, -.09, .09, S, step=.07, bev=.05)
    for x in (-.225, .225):
        with at(x, .34, -.185, rx=-.18): box(-.215, .215, 0, .30, -.05, .05, light(S), step=.055, bev=.04)
    for s in (-1, 1): box(s*.55-.095, s*.55+.095, .10, .47, -.30, .28, S, step=.07, bev=.045)
    for x, a in ((-.36, .3), (.36, -.35)):
        with at(x, .47, -.09, rx=-.35, ry=a): cushion(.25, .25, .11, K)
@item('armchair', 'Armchair', 'Comfy', [('Fabric', 'c98a5e'), ('Cushion', 'f3e6cf'), ('Legs', WOOD)], use=dict(kind='soft', seat=[0, .10], y=0, hop=.10, lean=.20, exits=[[0, .66], [.35, .62], [-.35, .62]]))
def _(S, K, W):
    for x in (-.30, .30):
        for z in (-.26, .20): tube([(x*.9, .12, z*.9), (x*1.06, 0, z*1.06)], .02, W, 8)
    box(-.36, .36, .10, .24, -.30, .27, S, step=.07, bev=.035); box(-.27, .27, .22, .345, -.18, .285, light(S), step=.055, bev=.045)
    with at(0, .20, -.26, rx=-.16): box(-.33, .33, 0, .62, -.09, .09, S, step=.07, bev=.07)
    for s in (-1, 1): box(s*.355-.075, s*.355+.075, .11, .48, -.30, .27, S, step=.07, bev=.055)
    with at(.0, .50, -.13, rx=-.25, ry=.1): cushion(.26, .26, .10, K)
@item('pouf', 'Pouf', 'Comfy', [('Color', TEAL), ('Stripes', 'f0dfc0')], tops=[[-.15, .15, -.15, .15, .34]], use=dict(kind='soft', seat=[0, .08], y=0, hop=.10, lean=0, exits=[[0, .60], [.55, .2], [-.55, .2]]))
def _(A, B):
    P = [(.19, 0), (.245, .045), (.265, .13), (.262, .21), (.235, .29), (.17, .325), (.10, .335), (0, .335)]; k = lambda i, r: r*(1-.035*(i % 2 == 0)*(r > .1))
    mesh([(k(i, r)*math.cos(2*pi*i/48), y, -k(i, r)*math.sin(2*pi*i/48)) for r, y in P for i in range(48)], [(j*48+i, j*48+(i+1) % 48, (j+1)*48+(i+1) % 48, (j+1)*48+i) for j in range(len(P)-1) for i in range(48)], lambda f: (A, B)[(f % 48)//4 % 2], smooth=True)
@item('beanbag', 'Bean Bag', 'Comfy', [('Color', '4a78bd'), ('Panels', '5c8bd0')], solid=[[-.27, .27, -.30, .27]], use=dict(kind='bag', seat=[0, .04], y=0, hop=.10, lean=.42, exits=[[round(r*math.sin(math.radians(t)), 3), round(.04+r*math.cos(math.radians(t)), 3)] for r in (.56, .66) for t in (0, 30, -30, 55, -55, 80, -80)]))
def _(A, B):
    n = 36; P = [(.80, 0), (.97, .05), (1.0, .14), (.95, .235), (.80, .30), (.55, .33), (.28, .335), (0, .335)]
    def bv(r, y, a): x, z = .39*r*math.sin(a), .39*r*math.cos(a); k = max(0, min(1, (-z-.02)/.30)); return x*(1+.03*math.sin(a*6)), y*(1+.85*k*k*(3-2*k))+.006*math.sin(a*9+y*20)*(r > .3), z-.05*k*y/.3
    mesh([bv(r, y, 2*pi*i/n) for r, y in P for i in range(n)], [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(P)-1) for i in range(n)], lambda f: A if (f % n)//6 % 2 else B, smooth=True)
BED = dict(solid=[[-.435, .47, -1.03, 1.04]], tops=[[-.40, .40, .35, .95, .43]], use=dict(kind='bed', seat=[0, -.14], y=0, hop=.34, lean=1.05, exits=[[.82, -.10], [.82, .2], [.82, .5], [-.82, -.10], [-.82, .2], [-.82, .5]]))
def bedframe(W, sheet, P1, P2):  # 頭は奥 (-z)。もとの部屋の座標で書いてあるので、中心へずらす
    BX0, BX1, BZ0, BZ1 = -.435, .435, -1.02, 1.02
    box(BX0, BX1, .10, .20, BZ0, BZ1, W, skip='y', bev=.012)
    for x in (BX0+.02, BX1-.08):
        for z in (BZ0+.05, BZ1-.08): box(x, x+.06, 0, .10, z, z+.06, dark(W), skip='yY')
    grid((BX1-.05, .0, BZ1-.03), (0, 0, BZ0-BZ1), (0, .10, 0), 12, 1, INK); grid((BX0+.05, .0, BZ0+.03), (0, 0, BZ1-BZ0), (0, .10, 0), 12, 1, INK)
    box(BX0-.01, BX1+.01, .10, .74, BZ0-.056, BZ0, W, step=.10, bev=.02); box(BX0+.05, BX1-.05, .42, .68, BZ0, BZ0+.008, light(W), skip='z', step=.12)
    box(BX0+.01, BX1-.01, .20, .36, BZ0+.01, BZ1-.01, sheet, skip='y', step=.06, bev=.035)
    for x, y, z, w, h, d, rx, rz, c in ((-.165, .55, -.86, .46, .36, .17, -.42, .10, P1), (.185, .54, -.85, .44, .36, .17, -.45, -.13, P2), (-.015, .46, -.62, .56, .36, .18, -1.05, .05, tone(P1, 1.2))):
        with at(x, y, z, rx=rx, rz=rz): cushion(w, h, d, c)
def duvet(col, trim, mess):
    nu, nv = 40, 38; BX0, BX1, BZ1 = -.435, .435, 1.02; X0, X1, Z0, Z1 = BX0-.18, BX1+.21, -.33, BZ1+.20; hem = lambda t: mess*(.05*math.sin(t*9)+.03*math.sin(t*21+1))
    def h(x, z):
        y = .395+mess*(.012*math.sin(x*17+z*6)+.012*math.sin(z*19-x*9)+.010*math.sin((x+z)*31))
        y += .125*math.exp(-abs(x/.36)**5)*(1 if z < .30 else math.exp(-((z-.30)/.20)**2))*min(1, (z-Z0)/.10+.35)  # 体の分
        return y+mess*(.09*math.exp(-((x-.2)/.17)**2-((z-.50)/.10)**2))
    vs = []
    for j in range(nv+1):
        for i in range(nu+1):
            x = X0+(X1-X0)*i/nu; z = Z0+(Z1-Z0)*j/nv+hem(x)*(.6 if j in (0, nv) else 0); s = -1 if x < 0 else 1
            a, b = max(0, abs(x)-(BX1+.015)), max(0, z-(BZ1+.015)); y = h(max(BX0, min(x, BX1)), min(z, BZ1))-1.35*(a+b)*(1+mess*.12*math.sin(z*13+x*11)); vs.append((x-s*a*.72+mess*.02*math.sin(z*14)*(a > 0), max(.10, y), z-b*.72+mess*.02*math.sin(x*15)*(b > 0)))
    mesh(vs, [((a := j*(nu+1)+i), a+nu+1, a+nu+2, a+1) for j in range(nv) for i in range(nu)], lambda i: col(i % nu, i//nu), smooth=True); tube([(v[0], v[1]-.012, v[2]) for v in vs[:nu+1]], .022, trim, 8)
@item('bed_cozy', 'Unmade Bed', 'Comfy', [('Frame', PALE), ('Duvet', '4a78bd'), ('Pillows', '8fb7e0')], **BED)
def _(W, D, P): bedframe(W, WHITE, P, WHITE); duvet(lambda u, v: ICE if v < 4 else (WHITE if (u % 8 == 3 or v % 8 == 1) else (dark(D) if (u//8+v//8) % 2 else D)), ICE, 1)
@item('bed_simple', 'Tidy Bed', 'Comfy', [('Frame', WOOD), ('Duvet', 'c9673a'), ('Pillows', 'f3e6cf')], **BED)
def _(W, D, P): bedframe(W, CREAM, P, tone(D, 1.3)); duvet(lambda u, v: CREAM if v < 4 else (light(D) if v in (30, 31, 33) else D), CREAM, .25)

# ══ 机
def stool(W, S, z):
    with at(0, 0, z):
        lathe([(.17, .29), (.185, .30), (.185, .325), (.165, .34)], 18, S); lathe([(.15, .27), (.16, .29)], 14, W, close=False)
        for a in range(4): c, s = math.cos(a*pi/2+.78), math.sin(a*pi/2+.78); tube([(.13*c, .28, .13*s), (.17*c, 0, .17*s)], .014, W, 6)
DESKUSE = dict(kind='desk', seat=[0, -.27], y=0, hop=.10, lean=0, exits=[[s*.87, z] for z in (-.10, .05, -.25, .18) for s in (-1, 1)])
@item('desk', 'Writing Desk', 'Tables', [('Wood', WOOD), ('Stool', RUST)], solid=[[-.50, .50, -.50, .44]], tops=[[-.5, .5, -.02, .44, .505]], use=dict(DESKUSE, desk=[-.5, .5, -.02, .44, .505]))
def _(W, S):  # 天板 .505
    box(-.5, .5, .47, .505, -.02, .44, W, step=.07, bev=.008)
    for x in (-.47, .425):
        for z in (.01, .365): box(x, x+.045, 0, .47, z, z+.045, dark(W), skip='yY')
    box(-.42, .20, .40, .47, .395, .415, W, skip='Y'); box(.205, .422, .25, .47, .01, .42, W, skip='Y', bev=.006)
    for y in (.31, .41):
        with at(.31, y, .428): ball(.013, GOLD, 8, 5)
    stool(W, S, -.30)
@item('desk_modern', 'Modern Desk', 'Tables', [('Top', 'e8dcc8'), ('Legs', '3a4152'), ('Stool', '5b9aa0')], solid=[[-.55, .55, -.50, .44]], tops=[[-.55, .55, -.02, .44, .505]], use=dict(DESKUSE, desk=[-.55, .55, -.02, .44, .505], exits=[[s*.90, z] for z in (-.10, .05, -.25, .18) for s in (-1, 1)]))
def _(T, L, S):
    box(-.55, .55, .475, .505, -.02, .44, T, step=.07, bev=.010)
    for x in (-.48, .48): tube([(x, .475, .02), (x*1.02, .0, .0)], .014, L, 8); tube([(x, .475, .40), (x*1.02, .0, .42)], .014, L, 8); tube([(x*1.01, .20, .01), (x*1.01, .20, .41)], .009, L, 6)
    box(-.30, .30, .425, .475, .30, .415, tone(T, .85), skip='Y', step=.1, bev=.005); stool(L, S, -.30)
@item('kotatsu', 'Kotatsu', 'Tables', [('Blanket', '4a78bd'), ('Table', 'dbe6f2'), ('Cushion', '8fb7e0')], solid=[[-.45, .45, -.52, .52]], tops=[[-.35, .35, -.20, .40, .325]], use=dict(kind='desk', seat=[0, -.47], y=-.18, hop=.20, lean=0, exits=[[s*.80, z] for z in (-.35, -.20, -.5, -.05) for s in (-1, 1)], desk=[-.35, .35, -.20, .40, .325]))
def _(B, T, K):
    KZ, KW, KD = .10, .35, .30; n, prof = 72, [(0, .287), (.03, .286), (.07, .262), (.11, .20), (.145, .12), (.18, .05), (.215, .012)]
    def rim(a, o): c, s = math.cos(a), math.sin(a); q = (abs(c)**5+abs(s)**5)**(-1/5); return c*q*(KW-.01+o), KZ-s*q*(KD-.01+o)
    vs = []
    for j, (o, y) in enumerate(prof):
        for i in range(n): a = 2*pi*i/n; x, z = rim(a, o+(.012*math.sin(a*12)+.012*math.sin(a*7+1))*j/6); vs.append((x, y+.006*math.sin(a*9)*(0 < j < 6), z))
    mesh(vs, [(j*n+i, (j+1)*n+i, (j+1)*n+(i+1) % n, j*n+(i+1) % n) for j in range(len(prof)-1) for i in range(n)], lambda f: ICE if f//n == 5 else (WHITE if (f % n) % 9 == 0 or f//n == 2 else (dark(B) if (f % n)//9 % 2 else B)), smooth=True)
    box(-KW, KW, .287, .325, KZ-KD, KZ+KD, T, step=.06, bev=.010); box(-KW+.03, KW-.03, .325, .3256, KZ-KD+.03, KZ+KD-.03, tone(T, .72), skip='xXzZy', step=.06)
    with at(0, .085, -.48, rx=-pi/2): cushion(.52, .50, .17, K)
@item('coffee_table', 'Coffee Table', 'Tables', [('Wood', 'b98a5e')], tops=[[-.30, .30, -.30, .30, .30]])
def _(W):
    lathe([(.38, .265), (.41, .272), (.41, .292), (.40, .30), (.25, .30), (.10, .30), (0, .30)], 32, W); lathe([(0, .264), (.2, .264), (.38, .265)][::1], 24, dark(W), close=False)
    for a in range(3): c, s = math.cos(a*2*pi/3+.5), math.sin(a*2*pi/3+.5); tube([(.22*c, .27, .22*s), (.31*c, 0, .31*s)], .018, dark(W), 8)
@item('side_table', 'Side Table', 'Tables', [('Top', 'c08a55'), ('Legs', '4a3a30')], tops=[[-.15, .15, -.15, .15, .44]])
def _(T, L):
    lathe([(.18, .41), (.20, .415), (.20, .435), (.19, .44), (.1, .44), (0, .44)], 24, T); lathe([(0, .41), (.18, .41)], 24, T, close=False); lathe([(.12, .16), (.13, .165), (.13, .175), (0, .175)], 20, T)
    for a in range(3): c, s = math.cos(a*2*pi/3), math.sin(a*2*pi/3); tube([(.13*c, .41, .13*s), (.12*c, .17, .12*s), (.17*c, 0, .17*s)], .010, L, 6)

# ══ しまう
def shelfstands(xs, z): return [[x, z] for x in xs]
@item('library', 'Library Wall', 'Storage', [('Wood', WOOD), ('Ladder', 'c08a55')], solid=[[-1.03, 1.03, -.19, .17], [-.75, -.42, .1, .52]], tops=[[-1, 1, -.17, .17, 2.66]], use=dict(kind='shelf', exits=shelfstands((.33, .73, 0), .53)))
def _(W, L):
    with at(1.695-1.01+0-.0, 0, H-.024-.165):
        with at(-1.695, 0, -H+.024): shelf(2.02, 2.62, .33, 8, W, gaps=(5,), fills=[1, .95, 1, 1, .9, 1, 1, .84])
        with at(-1.66, .07+5*(2.55/8)+.0125, -H+.024):
            row(0, .62, .27, .30)
            with at(.82, 0, .18): lathe([(.05, 0), (.045, .012), (.012, .02), (.012, .05)], 12, dark(W))
            with at(.82, .13, .18): ball(.075, hexc('5f93a6'), 16, 10); tube([(.09*math.sin(a), .09*math.cos(a), 0) for a in [i*pi/10+.2 for i in range(11)]], .005, GOLD, 5)
            row(.98, 1.42, .27, .30)
            with at(1.60, 0, .2): pot(.055, .085, hexc(RUST))
            with at(1.60, .08, .2): bush(9, .12, .022, .3)
            with at(1.80, 0, .2): lathe([(.035, 0), (.05, .05), (.03, .12), (.018, .15), (.024, .165)], 14, hexc('3c4f73'))
        LX = -1.27
        for s in (-.13, .13): tube([(LX+s, .0, -.98), (LX+s, 2.58, -1.33)], .016, L, 6)
        for i in range(8): t = .1+i*.11; tube([(LX+s, 2.58*t, -.98-.35*t) for s in (-.112, 0, .112)], .012, L, 6)
def backed(w, h, d, W): box(-w/2, w/2, 0, h, -d/2, -d/2+.004, W, skip='Z', step=.2)
@item('shelf_tall', 'Tall Bookshelf', 'Storage', [('Wood', WOOD)], tops=[[-.45, .45, -.15, .15, 2.04]], use=dict(kind='shelf', exits=shelfstands((0, .2, -.2), .53)))
def _(W):
    with at(-.5, 0, -.16): shelf(1.0, 2.0, .32, 6, W)
    backed(1, 2, .32, W)
@item('shelf_low', 'Low Bookshelf', 'Storage', [('Wood', WOOD)], tops=[[-.40, .40, -.15, .15, 1.342]], use=dict(kind='shelf', exits=shelfstands((0, -.15, .15), .54)))
def _(W):
    with at(-.40, 0, -.15): shelf(.80, 1.30, .30, 4, W, fills=[1, 1, .9, .95])
    backed(.8, 1.3, .30, W)
@item('shelf_cube', 'Cube Shelf', 'Storage', [('Frame', 'f3e6cf'), ('Boxes', 'e0b65c')], tops=[[-.42, .42, -.15, .15, .86]], use=dict(kind='shelf', exits=shelfstands((0, .2, -.2), .54)))
def _(W, B):
    t = .03; u = .275; box(-.43, .43, 0, .03, -.16, .16, W, step=.1); box(-.44, .44, .83, .86, -.17, .17, W, step=.08, bev=.006); backed(.86, .85, .32, W); grid((-.43, 0, -.15), (.86, 0, 0), (0, .85, 0), 8, 8, tone(W, .75))
    for i in range(4): x = -.43+i*(.86-t)/3; box(x, x+t, .03, .83, -.16, .16, W, skip='yY', step=.1)
    for y in (.29, .56): box(-.41, .41, y-.012, y+.012, -.155, .155, W, skip='xX', step=.1)
    for k, (i, j) in enumerate([(i, j) for j in range(3) for i in range(3)]):
        x = -.40+i*.2767; y = (.03, .302, .572)[j]
        with at(x, y, -.15):
            if k in (0, 5, 7): box(.012, .235, 0, .20, .03, .28, vary(B, .12), step=.08, bev=.01); box(.09, .155, .11, .13, .281, .285, dark(B), skip='z')
            elif k == 4: 
                with at(.12, 0, .17): pot(.05, .08, WHITE)
                with at(.12, .075, .17): bush(8, .11, .02, .3)
            else: row(.004, .24, .23, .27, .95)
@item('dresser', 'Dresser', 'Storage', [('Body', 'd8b48a'), ('Knobs', 'f3e6cf')], tops=[[-.40, .40, -.17, .17, .70]], use=dict(kind='counter', exits=shelfstands((0, .2, -.2), .56)))
def _(W, K):
    box(-.40, .40, .08, .67, -.19, .18, W, skip='y', step=.08); box(-.42, .42, .67, .70, -.20, .20, W, step=.07, bev=.008)
    for x in (-.36, .32):
        for z in (-.16, .11): box(x, x+.04, 0, .08, z, z+.04, dark(W), skip='yY')
    for j in range(3):
        for x0, x1 in ((-.385, -.005), (.005, .385)) if j == 2 else ((-.385, .385),):
            y = .095+j*.19; box(x0, x1, y, y+.178, .18, .194, tone(W, 1.12), skip='z', step=.08, bev=.005)
            for x in ((x0+x1)/2,) if j == 2 else (-.2, .2):
                with at(x, y+.09, .203): ball(.016, K, 8, 6)
@item('counter', 'Kitchen Counter', 'Storage', [('Doors', PALE), ('Body', 'eef4fa')], tops=[[-.52, .52, -.20, .20, .56]], use=dict(kind='counter', exits=shelfstands((-.24, .16, 0), .58)))
def _(W, B):
    with at(.06, 0, 1.46):
        X0, X1 = -.58, .46; box(X0, X1, .05, .53, -H+.024, -1.26, B, skip='yY', step=.08); box(X0-.02, X1+.02, .53, .56, -H+.022, -1.24, W, step=.06, bev=.006); box(X0+.02, X1-.02, 0, .05, -H+.1, -1.29, INK, skip='yY')
        for i in range(3):
            x = X0+.025+i*.335; box(x, x+.32, .08, .505, -1.26, -1.245, W, skip='z', step=.1, bev=.005)
            with at(x+(.27 if i < 2 else .05), .42, -1.238): ball(.012, WHITE, 8, 5)
def handle(x, a, b, z): tube([(x, a, z), (x, a, z+.025), (x, b, z+.025), (x, b, z)], .009, STEEL, 6)
@item('fridge', 'Mini Fridge', 'Storage', [('Color', 'eef4fa')], tops=[[-.24, .24, -.20, .20, .90]], use=dict(kind='fridge', exits=shelfstands((0, .2, -.2), .67)))
def _(B):
    with at(0, 0, -.25):
        box(-.27, .27, .03, .90, 0, .46, B, skip='y', step=.07, bev=.03); box(-.24, .24, 0, .03, .04, .42, INK, skip='yY')
        for a, b in ((.05, .56), (.575, .885)): box(-.258, .258, a, b, .462, .495, tone(B, .86), skip='z', step=.07, bev=.012)
        handle(-.21, .40, .53, .495); handle(-.21, .61, .72, .495)
        for x, y, w, h, c, z in ((.08, .70, .10, .12, YEL, .06), (-.05, .76, .07, .08, WHITE, -.1), (.12, .38, .13, .10, SKY, -.05)):
            with at(x, y, .4965, rz=z): box(-w/2, w/2, -h/2, h/2, 0, .002, c, skip='z', step=9); box(-.012, .012, h/2-.02, h/2+.004, .002, .008, ORANGE, skip='z', step=9)
@item('storage_box', 'Storage Box', 'Storage', [('Color', 'c9a06a')], 'small', tops=[[-.16, .16, -.10, .10, .16]])
def _(B): box(-.17, .17, 0, .16, -.11, .11, B, step=.06, bev=.01); box(-.05, .05, .06, .10, .111, .114, CREAM, step=9)

# ══ 台所
def disc(r, y, col, n=20): mesh([(r*math.cos(2*pi*i/n), y, -r*math.sin(2*pi*i/n)) for i in range(n)], [tuple(range(n))], col)
def rice(r, h, y):
    n, m = 18, 5; vs = [(r*math.cos(a)*(k := math.cos(j/m*pi/2)), y+h*math.sin(j/m*pi/2)*(1+.10*math.sin(a*5+j*2)), -r*math.sin(a)*k) for j in range(m+1) for a in [2*pi*i/n for i in range(n)]]
    mesh(vs, [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(m) for i in range(n)], RICE, smooth=True)
def cooker(r, h, body, lid, open_=False):
    lathe([(r*.80, 0), (r*.92, h*.05), (r, h*.30), (r*.99, h*.66), (r*.95, h*.74)], 24, body, close=False); lathe([(r*.95, h*.74), (r*.965, h*.745), (r*.965, h*.775), (r*.94, h*.78)], 24, INK, close=False)
    top = [(r*.96, 0), (r*.95, h*.09), (r*.80, h*.19), (r*.45, h*.245), (0, h*.26)]
    if open_:
        lathe([(r*.94, h*.78), (r*.80, h*.785), (r*.78, h*.70)], 24, STEEL, close=False); rice(r*.79, h*.20, h*.72); box(-r*.30, r*.30, h*.62, h*.86, -r*1.06, -r*.86, INK, bev=r*.03)
        with at(0, h*.80, -r*.95, rx=-1.75):
            with at(0, 0, r*.95): lathe(top, 24, lid, close=False); mesh([(r*.93*math.cos(2*pi*i/20), -.002, r*.93*math.sin(2*pi*i/20)) for i in range(20)], [tuple(range(20))], STEEL)
    else:
        with at(0, h*.78, 0): lathe(top, 24, lid, close=False)
        with at(0, h*1.03, -r*.25): lathe([(r*.13, 0), (r*.11, h*.03)], 10, INK)
        tube([(-r*.98, h*.62, 0), (-r*.80, h*1.05, r*.12), (0, h*1.17, r*.2), (r*.80, h*1.05, r*.12), (r*.98, h*.62, 0)], r*.055, STEEL, 6)
    with at(0, 0, r*.80):
        box(-r*.42, r*.42, h*.18, h*.62, 0, r*.27, INK, skip='z', bev=r*.05); box(-r*.27, r*.27, h*.40, h*.55, r*.27, r*.285, hexc('8fe3f0'), skip='z', emit=.55)
        for x, c in ((-.2, ORANGE), (.0, WHITE), (.2, WHITE)): box(r*(x-.065), r*(x+.065), h*.25, h*.33, r*.27, r*.295, c, skip='z')
@item('cooker', 'Rice Cooker', 'Kitchen', [('Body', 'eef4fa'), ('Lid', '4a78bd')], 'small', steam=[[0, .30, 0, 1.7]])
def _(B, L): cooker(.165, .27, B, L)
@item('cooker_open', 'Open Rice Cooker', 'Kitchen', [('Body', '8fb7e0'), ('Lid', 'eef4fa')], 'small', steam=[[0, .23, 0, 1.5]])
def _(B, L): cooker(.118, .19, B, L, True)
@item('cooker_small', 'Small Rice Cooker', 'Kitchen', [('Body', '5c8bd0'), ('Lid', 'eef4fa')], 'small')
def _(B, L): cooker(.135, .22, B, L)
def bowl(r, col, food=False):
    lathe([(r*.45, 0), (r*.48, r*.10), (r*.80, r*.32), (r, r*.78), (r*.93, r*.78), (r*.72, r*.36), (0, r*.22)], 16, col, close=False)
    if food: rice(r*.92, r*.62, r*.70)
@item('rice_bowl', 'Bowl of Rice', 'Kitchen', [('Bowl', '4a78bd')], 'small')
def _(B): bowl(.062, B, True)
@item('bowls', 'Stacked Bowls', 'Kitchen', [('Color', '4a78bd')], 'small', solid=[])
def _(B):
    for i in range(5):
        with at(R.uniform(-.006, .006), i*.028, R.uniform(-.006, .006)): bowl(.066, (WHITE, light(B), B)[i % 3])
def cup(col, lid=True): lathe([(.040, 0), (.056, .095), (.060, .098), (.060, .104)], 16, lambda j: col if j == 0 else WHITE, close=False); disc(.059, .104, WHITE if lid else hexc('d79a55'), 16)
@item('cup_noodles', 'Cup Noodles', 'Kitchen', [('Color', 'ee9440')], 'small')
def _(C_): cup(C_)
@item('cup_empty', 'Empty Cups', 'Kitchen', [('Color', 'ee9440'), ('Other', '4a78bd')], 'small')
def _(A, B):
    with at(-.09, 0, -.01): cup(A, False)
    with at(.08, .058, .02, ry=.3, rz=pi/2): cup(B, False)
def bottle(col, cap): lathe([(.030, 0), (.033, .01), (.033, .13), (.012, .175), (.012, .19)], 12, col, close=False); lathe([(.015, .19), (.015, .212)], 10, cap)
@item('bottle', 'Bottle', 'Kitchen', [('Bottle', '7cc4e8'), ('Cap', 'eef4fa')], 'small', solid=[])
def _(B, K): bottle(B, K)
@item('mug', 'Hot Mug', 'Kitchen', [('Mug', 'f3e6cf')], 'small', steam=[[0, .075, 0, 1.0]])
def _(B): mug(B)
@item('mandarins', 'Mandarins', 'Kitchen', [('Basket', 'b98a5e'), ('Fruit', 'ee9440')], 'small')
def _(B, O_):
    lathe([(.05, 0), (.085, .035), (.08, .035), (0, .012)], 16, B, close=False)
    for x, y, z in ((-.035, .045, .02), (.035, .045, .018), (0, .045, -.035), (0, .088, .003)):
        with at(x, y, z): ball((.032, .027, .032), O_, 10, 7)
@item('rice_sack', 'Rice Sack', 'Kitchen', [('Band', '4a78bd')], 'small')
def _(B):
    n = 20; P = [(.80, 0), (1, .04), (1.05, .16), (1, .30), (.86, .38), (.40, .415), (.34, .44), (.50, .49)]; f = lambda a: math.copysign(abs(a)**.6, a)
    mesh([(.155*r*f(math.cos(a)), y, -.10*r*f(math.sin(a))) for r, y in P for a in [2*pi*(i+.5)/n for i in range(n)]], [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(P)-1) for i in range(n)], lambda i: B if i//n in (1, 5) else WHITE, smooth=True)
    with at(0, .20, .1075):
        def g(x0, y0, x1, y1, w=.009): d = Vector((x1-x0, y1-y0, 0)).normalized(); mesh([(x0-d.y*w, y0+d.x*w, 0), (x0+d.y*w, y0-d.x*w, 0), (x1+d.y*w, y1-d.x*w, 0), (x1-d.y*w, y1+d.x*w, 0)], [(0, 1, 2, 3)], NAVY)
        g(-.07, 0, .07, 0); g(0, -.075, 0, .075); g(-.012, -.012, -.06, -.06); g(.012, -.012, .06, -.06); g(-.05, .055, -.025, .02); g(.05, .055, .025, .02)
@item('snack', 'Snack Bag', 'Kitchen', [('Bag', 'ee9440'), ('Label', 'eef4fa')], 'small')
def _(A, B):
    with at(0, .036, 0, rx=-pi/2): cushion(.17, .24, .075, lambda i: B if 2 <= i % 64//8 <= 4 else A)
    for x, z in ((.13, .10), (.16, .04), (.11, .16)):
        with at(x, .006, z): ball((.020, .005, .014), YEL, 6, 4)

# ══ 明かり
LAMP = hexc('ffc985'); COOL = (.55, .80, 1)
@item('lamp_table', 'Table Lamp', 'Lights', [('Base', TEAL), ('Shade', 'ffd9a6')], 'small', solid=[])
def _(B, S):
    lathe([(.055, 0), (.055, .012), (.02, .03), (.045, .09), (.03, .15), (.009, .17), (.009, .25)], 14, B)
    with at(0, .20, 0): shade(.125, .075, .15, S, .9); lamp(0, .07, 0, 7)
@item('lamp_desk', 'Desk Lamp', 'Lights', [('Base', '2f5a5e'), ('Shade', 'ffd9a6')], 'small', solid=[])
def _(B, S):
    lathe([(.06, 0), (.055, .015), (.012, .022)], 14, B); tube([(0, .02, 0), (.03, .16, 0), (0, .30, 0), (-.08, .36, .01)], .008, GOLD, 6)
    with at(-.10, .30, .01, rz=.25): shade(.085, .035, .085, S, .9); lamp(0, .02, 0, 4.2)
@item('lamp_floor', 'Floor Lamp', 'Lights', [('Pole', '4a3a30'), ('Shade', 'ffe0b0')], solid=[[-.12, .12, -.12, .12]])
def _(B, S):
    lathe([(.13, 0), (.13, .012), (.02, .03), (.012, .06), (.012, 1.35)], 16, B)
    with at(0, 1.24, 0): shade(.19, .12, .24, S, .9); lamp(0, .10, 0, 9, .05)
@item('lamp_jelly', 'Jellyfish Lamp', 'Lights', [('Glow', '9fdcff'), ('Base', '3d5684')], 'small', solid=[], glow=1)
def _(G, B):
    lathe([(.06, 0), (.055, .015), (.012, .022), (.010, .10)], 14, B, close=False)
    with at(0, .15, 0):
        lathe([(.055, -.005), (.105, .0), (.125, .04), (.115, .10), (.075, .15), (0, .17)], 20, G, close=False, emit=1.0); lamp(0, .04, 0, 6, .06, COOL)
        for a in [i*pi/3 for i in range(6)]: tube([(.085*math.cos(a), .0, .085*math.sin(a)), (.095*math.cos(a+.2), -.05, .095*math.sin(a+.2)), (.080*math.cos(a), -.10, .080*math.sin(a))], .006, light(G), 5, emit=.5)
@item('lamp_moon', 'Moon Lamp', 'Lights', [('Glow', 'ffe9b8'), ('Stand', WOOD)], 'small', solid=[], glow=1)
def _(G, B):
    lathe([(.07, 0), (.075, .012), (.05, .02), (.045, .03)], 16, B, close=False)
    with at(0, .135, 0): ball(.115, G, 20, 12, emit=1.0); lamp(0, 0, 0, 5.5, .08, (1, .78, .45))
@item('candles', 'Candles', 'Lights', [('Wax', 'f3e6cf')], 'small')
def _(X):
    for x, z, r, h in ((-.045, .01, .028, .11), (.03, -.03, .025, .075), (.035, .04, .022, .05)):
        with at(x, 0, z): lathe([(r, 0), (r, h), (r*.7, h+.002)], 12, X); 
        with at(x, h+.022, z): ball((.007, .016, .007), hexc('ffb84a'), 6, 5, emit=1.6)
    lathe([(.09, 0), (.095, .006), (0, .006)], 18, GOLD); lamp(0, .16, 0, 2.4, .02)
@item('string_lights', 'String Lights', 'Lights', [('Glow', 'ffc46a')], 'fixed', glow=1)
def _(G):
    def garland(a, b, n, sag):
        a, b = Vector(a), Vector(b); m = 4; f = lambda t: a.lerp(b, t)-Vector((0, sag*(1-(2*((t*m) % 1)-1)**2), 0)); tube([f(i/40*.99999) for i in range(41)], .003, hexc('4a3a30'), 4)
        for i in range(n):
            p = f((i+.5)/n)
            with at(p.x, p.y-.022, p.z): ball((.013, .019, .013), G, 6, 4, emit=1.3)
        for i in range(10): p = f((i+.5)/10); LAMPS.append(((p.x+(.13 if abs(a.x-b.x) < .1 else 0), p.y-.04, p.z+(.13 if abs(a.x-b.x) > .1 else 0)), .46, .05, WARM))
    garland((-H+.06, 3.17, -H+.05), (H-.02, 3.17, -H+.05), 20, .13); garland((-H+.05, 3.17, H-.02), (-H+.05, 3.17, -H+.06), 20, .13)

# ══ 飾り
def rug(rings, N, wave=0):
    R_ = rings[-1][0]; f = lambda r, a: r*(1+wave*abs(math.sin(a*5))*(r/R_)**3)
    rad = [0.]+[r for a, b in zip(rings, rings[1:]) for r in np.linspace(a[0], b[0], max(1, round((b[0]-a[0])/.07))+1)[1:]]; cl = [next(c for r, c in reversed(rings) if r <= (a+b)/2) for a, b in zip(rad, rad[1:])]
    mesh([(f(r, a)*math.cos(a), .014-.010*(r > R_-.03), -f(r, a)*math.sin(a)) for r in rad for a in [2*pi*i/N for i in range(N)]], [(j*N+i, (j+1)*N+i, (j+1)*N+(i+1) % N, j*N+(i+1) % N) for j in range(len(rad)-1) for i in range(N)], lambda i: cl[i//N], smooth=True)
FLOOR = dict(solid=[], use=dict(kind='floor', exits=[[-.07, -.03], [0, .3], [-.3, 0], [.3, 0], [0, -.3]]))
@item('rug_sun', 'Sun Rug', 'Decor', [('Main', 'c9562f'), ('Rings', '4f7a6c'), ('Base', 'f0dfc0')], **FLOOR)
def _(A, B, K):
    rug([(0, K), (.16, light(A)), (.22, K), (.40, B), (.46, K), (.62, tone(A, 1.7)), (.68, K), (.80, A), (.905, A)], 56)
    for i in range(56): a = 2*pi*(i+.5)/56; c, s = math.cos(a), math.sin(a); mesh([(.90*c-.018*s, .008, .90*s+.018*c), (.90*c+.018*s, .008, .90*s-.018*c), (.955*c+.012*s, .004, .955*s-.012*c), (.955*c-.012*s, .004, .955*s+.012*c)], [(0, 1, 2, 3)], K)
    for i in range(12):
        with at(0, .0155, 0, ry=i*pi/6): mesh([(.255, 0, 0), (.31, 0, .035), (.37, 0, 0), (.31, 0, -.035)], [(0, 1, 2, 3)], light(A))
@item('rug_cloud', 'Cloud Rug', 'Decor', [('Main', 'eef4fa'), ('Rings', '8fb7e0')], **FLOOR)
def _(A, B): rug([(0, A), (.19, B), (.28, A), (.43, B), (.51, A), (.66, B), (.79, B)], 64, .055)
@item('rug_square', 'Woven Rug', 'Decor', [('Main', 'b5566a'), ('Pattern', 'f0dfc0')], **FLOOR)
def _(A, B):
    w, d = 1.5, 1.1; nx, nz = 30, 22
    def c(i): x, z = i % nx, i//nx; e = min(x, z, nx-1-x, nz-1-z); return B if e in (1, 3) else (A if e < 4 else (B if (abs(x-14.5)+abs(z-10.5)) % 7 < 1.5 else tone(A, .8 if (x+z) % 2 else 1)))
    grid((-w/2, .012, d/2), (w, 0, 0), (0, 0, -d), nx, nz, c); box(-w/2, w/2, 0, .0118, -d/2, d/2, dark(A), skip='yY')
    for i in range(31):
        for s in (-1, 1): z = -d/2+d*i/30; box(*sorted((s*w/2, s*(w/2+.05))), .001, .008, z-.006, z+.006, B, skip='y', step=9)
@item('cat', 'Sleepy Cat', 'Decor', [('Fur', 'e8dccb'), ('Patches', 'b98a5e')], 'small', solid=[], use=dict(kind='cat', exits=[]))
def _(C1, C2):
    br = lambda v: max(0., v[1])/.12
    with at(0, .062, 0): ball((.135, .068, .10), C1, 16, 9, breath=br)
    with at(-.05, .075, -.01): ball((.085, .064, .086), C2, 12, 8, breath=br)
    with at(.125, .055, .045):
        ball((.055, .047, .052), C1, 12, 8)
        for s in (-1, 1):
            with at(-.004, .034, s*.028, rx=s*.25): mesh([(-.012, 0, -.018), (-.012, 0, .018), (.012, 0, 0), (0, .038, s*.004)], [(0, 1, 3), (1, 2, 3), (2, 0, 3)], C2)
            with at(.046, .004, s*.020): box(-.001, .006, -.0018, .0018, -.009, .009, hexc('4a2f25'), step=9)
        with at(.055, -.010, 0): ball(.006, hexc('d98a80'), 6, 4)
    tube([(-.12, .03, .03), (-.12, .025, .09), (-.05, .025, .125), (.04, .025, .12), (.09, .024, .105)], lambda t: .021-.008*t, C2, 8)
@item('plant', 'Potted Plant', 'Decor', [('Pot', 'f3e6cf')], 'small', solid=[[-.12, .12, -.12, .12]])
def _(P):
    pot(.115, .20, P)
    with at(0, .19, 0): bush(16, .34, .055, .5)
@item('plant_tall', 'Tall Plant', 'Decor', [('Pot', 'c9673a')], solid=[[-.14, .14, -.14, .14]])
def _(P):
    pot(.14, .24, P)
    for i, (h, a) in enumerate(((.62, 0), (.88, 2.1), (.46, 4.1))):
        x, z = .035*math.cos(a), .035*math.sin(a); tube([(x, .2, z), (x*1.6, h*.6+.1, z*1.6), (x*2.4, h+.1, z*2.4)], .011, hexc('7a5a3a'), 6, sway=lambda v: max(0, v[1]-.3)*.3)
        with at(x*2.4, h+.08, z*2.4, ry=i): bush(9, .30, .048, .6)
@item('plant_vine', 'Trailing Ivy', 'Decor', [('Pot', 'f3e6cf')], 'small', solid=[])
def _(P):
    pot(.075, .11, P)
    with at(0, .10, .04): vine(.75); bush(10, .15, .028, .35)
@item('cactus', 'Cactus', 'Decor', [('Pot', 'd9764a')], 'small', solid=[])
def _(P):
    G = hexc('5d8a4a'); pot(.055, .08, P)
    with at(0, .15, 0): ball((.042, .085, .042), G, 10, 8)
    tube([(.03, .13, 0), (.075, .135, 0), (.08, .19, 0)], .017, G, 8); tube([(-.03, .16, 0), (-.07, .165, 0), (-.073, .205, 0)], .014, G, 8)
    with at(0, .238, 0): ball((.018, .012, .018), PINK, 8, 5)
@item('books', 'Book Stack', 'Decor', (), 'small', solid=[], tops=[[-.08, .08, -.06, .06, .16]])
def _(): pile(4)
@item('books_tall', 'Tall Book Stack', 'Decor', (), 'small')
def _(): pile(8, 1.02)
@item('books_small', 'Three Books', 'Decor', (), 'small')
def _(): pile(3, .85)
@item('book_open', 'Open Book', 'Decor', [('Cover', 'a8442f')], 'small')
def _(K):
    for s in (-1, 1):
        vs = [(s*x, y, z) for z in (.11, -.11) for x, y in ((0, .012), (.03, .026), (.09, .022), (.155, .008))]; f = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6)]; mesh(vs, f if s > 0 else [q[::-1] for q in f], PAGE); grid((0 if s > 0 else -.165, .003, .118), (.165, 0, 0), (0, 0, -.236), 2, 2, K)
        for i in range(5): x0, x1 = sorted((s*.035, s*.13)); mesh([(x0, .0265 if s > 0 else .0185, -.075+i*.032), (x0, .0265 if s > 0 else .0185, -.069+i*.032), (x1, .0185 if s > 0 else .0265, -.069+i*.032), (x1, .0185 if s > 0 else .0265, -.075+i*.032)], [(0, 1, 2, 3)], BOOK[11])
@item('pencils', 'Pencil Cup', 'Decor', [('Cup', '3c4f73')], 'small')
def _(K): lathe([(.028, 0), (.03, .075), (.026, .075), (.025, .02)], 10, K, close=False); [tube([(0, .02, 0), (.022*math.cos(a), .15, .022*math.sin(a))], .0035, c, 5) for a, c in ((0, GOLD), (2, BOOK[0]), (4, hexc('c08a55')))]
@item('whale', 'Whale Plush', 'Decor', [('Color', '4a78bd'), ('Belly', 'cfe2f5')], 'small', solid=[])
def _(K, B):
    with at(0, .085, 0, rx=-.05, k=.40):
        n, m = 16, 12; pr = lambda t: math.sin(pi*min(1, t*1.02))**.62*(1-.55*(1-t)**2.2)
        mesh([(-.5+t, .55*pr(t)*.5*math.sin(2*pi*i/n)*(1 if math.sin(2*pi*i/n) > 0 else .8)+.14*(1-t)**3, -.5*pr(t)*.5*1.15*math.cos(2*pi*i/n)) for t in [(j+.02)/(m+.04) for j in range(m+1)] for i in range(n)], [(j*n+i, (j+1)*n+i, (j+1)*n+(i+1) % n, j*n+(i+1) % n)[::-1] for j in range(m) for i in range(n)], lambda i: B if math.sin(2*pi*((i % n)+.5)/n) < -.35 and i//n > 3 else K, smooth=True)
        for s in (-1, 1):
            with at(-.50, .15, s*.09, ry=s*.75, rz=.25): ball((.12, .025, .065), K, 10, 6)
            with at(.10, -.12, s*.27, rx=s*.5, ry=s*.4): ball((.09, .02, .05), K, 10, 6)
            with at(.36, .03, s*.215): ball((.022, .026, .012), INK, 8, 6)
@item('bear', 'Teddy Bear', 'Decor', [('Fur', 'b98a5e'), ('Ribbon', 'c9562f')], 'small', solid=[])
def _(K, B):
    L_ = light(K)
    with at(0, .10, 0): ball((.075, .09, .065), K, 12, 8)
    with at(0, .09, .035): ball((.048, .06, .040), L_, 10, 6)
    with at(0, .225, .01):
        ball((.068, .062, .060), K, 12, 8)
        with at(0, -.014, .048): ball((.028, .022, .022), L_, 8, 6)
        with at(0, -.006, .069): ball((.009, .007, .006), INK, 6, 4)
        for s in (-1, 1):
            with at(s*.048, .050, 0): ball((.024, .024, .014), K, 8, 6)
            with at(s*.026, .012, .053): ball(.007, INK, 6, 5)
    for s in (-1, 1):
        with at(s*.075, .125, .025, rz=s*.7): ball((.024, .052, .024), K, 8, 6)
        with at(s*.050, .030, .065, rx=1.3): ball((.028, .055, .028), K, 8, 6)
        with at(s*.022, .168, .060, rz=s*.4): ball((.022, .012, .008), B, 8, 5)
@item('fishtank', 'Fish Tank', 'Decor', [('Water', '5aa9d6'), ('Frame', '3a4152')], 'small', solid=[], glow=1)
def _(W, K):
    box(-.17, .17, 0, .025, -.10, .10, K, bev=.004); box(-.16, .16, .025, .20, -.09, .09, W, skip='yY', step=.05, emit=.35); box(-.17, .17, .20, .222, -.10, .10, K, bev=.004); box(-.16, .16, .025, .05, .0905, .0915, hexc('e8d8b0'), skip='z', step=.05)
    for x, y, s, c in ((-.06, .13, 1, ORANGE), (.07, .09, -1, YEL), (.03, .15, 1, PINK)): mesh([(x+s*.022, y, .092), (x+s*.004, y+.012, .092), (x-s*.014, y, .092), (x-s*.028, y+.012, .092), (x-s*.028, y-.012, .092), (x+s*.004, y-.012, .092)], [(0, 1, 2, 5)[::s], (2, 3, 4)[::s]], c, emit=.35)
    for x in (-.12, .12): tube([(x, .04, .0925), (x+.01, .08, .0925), (x-.005, .13, .0925)], .005, hexc('4fa36a'), 4, emit=.2)
    lamp(0, .30, .02, 2.2, .05, COOL)
@item('record_player', 'Record Player', 'Decor', [('Case', WOOD)], 'small', solid=[])
def _(W):
    box(-.17, .17, 0, .07, -.14, .14, W, step=.06, bev=.008); lathe([(.115, .071), (.115, .078), (.04, .0785), (0, .0785)], 28, INK)
    with at(-.03, 0, 0): pass
    lathe([(.036, .0790), (0, .0791)], 16, hexc('c9562f')); tube([(.14, .075, -.10), (.14, .10, -.10), (.13, .098, .0), (.085, .083, .06)], .005, STEEL, 6)
@item('console', 'Game Console', 'Decor', [('Left', '4a78bd'), ('Right', 'ee9440')], 'small')
def _(A, B): box(-.10, .10, 0, .016, -.042, .042, INK, bev=.004); box(-.062, .062, .016, .0165, -.034, .034, hexc('8fe3f0'), skip='xXyzZ', emit=.35, step=9); box(-.10, -.068, .0162, .018, -.04, .04, A, skip='y', step=9); box(.068, .10, .0162, .018, -.04, .04, B, skip='y', step=9)
@item('laundry', 'Laundry Pile', 'Decor', [('Cloth', 'eef4fa'), ('Other', '2c4478')], 'small')
def _(A, B):
    def heap(r, h, col, s):
        n, m = 22, 6; f = lambda a, t: 1+.18*math.sin(a*3+s)+.10*math.sin(a*7+s*2+t*4); vs = [(r*(1-t)*f(a, t)*math.cos(a), .004+h*t**.7*(1+.35*math.sin(a*4+s+t*7)*(1-t)), -r*(1-t)*f(a, t)*math.sin(a)) for t in [j/m for j in range(m+1)] for a in [2*pi*i/n for i in range(n)]]
        mesh(vs, [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(m) for i in range(n)], col, smooth=True)
    with at(.02, 0, -.06): heap(.16, .15, A, 1)
    with at(-.05, 0, .10): heap(.12, .10, B, 4)
@item('cushion', 'Floor Cushion', 'Decor', [('Color', 'e0b65c')], 'small', solid=[])
def _(K):
    with at(0, .065, 0, rx=-pi/2): cushion(.34, .34, .13, K)

# ══ 壁
def ledge(W, w, d=.20):
    box(-w/2, w/2, -.028, 0, 0, d, W, step=.08, bev=.005)
    for x in (-w/2+.12, w/2-.12): box(x-.012, x+.012, -.12, -.028, 0, .12, dark(W), skip='Y')
@item('ledge_books', 'Book Ledge', 'Wall', [('Wood', WOOD)], 'wall', tops=[[-.5, .5, .02, .18, 0]])
def _(W):
    ledge(W, 1.04)
    with at(-.52, .001, .015): row(.28, .92, .27, .17)
    with at(-.40, 0, .1): pot(.05, .08, CREAM)
    with at(-.40, .08, .12): vine(.42); bush(6, .10, .02, .3)
@item('ledge_short', 'Small Ledge', 'Wall', [('Wood', WOOD)], 'wall', tops=[[-.38, .38, .02, .18, 0]])
def _(W):
    ledge(W, .80)
    with at(-.40, .001, .015): row(.02, .56, .26, .17)
    with at(.28, 0, .1): lathe([(.04, 0), (.05, .03), (.02, .10), (.026, .11)], 12, hexc('c98a86'))
@item('ledge_empty', 'Empty Ledge', 'Wall', [('Wood', WOOD)], 'wall', tops=[[-.38, .38, .02, .18, 0]])
def _(W): ledge(W, .80)
@item('ledge_food', 'Pantry Shelf', 'Wall', [('Wood', PALE)], 'wall', tops=[[-.48, .48, .02, .18, .34]])
def _(W):
    ledge(W, 1.0)
    with at(0, .34, 0): ledge(W, 1.0)
    for i, c in enumerate((ORANGE, BLUE, PINK, BLUE, YEL)):
        with at(-.40+i*.135, .001, .10): cup(c)
    for i, c in enumerate((BLUE, ORANGE)):
        with at(-.33+i*.135, .106, .10): cup(c)
    for x, y, k in ((.37, 0, 5), (-.37, .34, 4)):
        for i in range(k):
            with at(x, y+i*.0294, .11): bowl(.07, (WHITE, SKY, BLUE)[i % 3])
    for i, c in enumerate((SKY, ORANGE, BLUE)):
        with at(.18+i*.085, .341, .10): lathe([(.036, 0), (.036, .012), (.036, .062), (.036, .075)], 14, lambda j, c=c: STEEL if j != 1 else c)
    box(-.20, .20, -.034, -.022, .10, .14, hexc('ffd9a0'), skip='Y', emit=.9); lamp(0, -.15, .36, 3.2, .06)
def picture(W, w, h): box(-w/2, w/2, -h/2, h/2, 0, .025, W, skip='z', step=.2, bev=.005); grid((-w/2+.02, -h/2+.02, .0265), (w-.04, 0, 0), (0, h-.04, 0), 3, 3, CREAM)
@item('pic_sun', 'Sun Picture', 'Wall', [('Frame', 'd9a441'), ('Sun', 'e8752f')], 'wall')
def _(W, S):
    picture(W, .24, .28)
    with at(0, 0, .028): mesh([(.07*math.cos(i*pi/12)*(1 if i % 2 else .55), .07*math.sin(i*pi/12)*(1 if i % 2 else .55), 0) for i in range(24)], [tuple(range(24))], S); mesh([(.025*math.cos(i*pi/6), .025*math.sin(i*pi/6), .001) for i in range(12)], [tuple(range(12))], GOLD)
@item('pic_hills', 'Hills Picture', 'Wall', [('Frame', 'd9a441'), ('Hills', '6f9488')], 'wall')
def _(W, G):
    picture(W, .30, .21)
    with at(0, 0, .028):
        for k, c in enumerate((tone(G, 1.7), G, tone(G, .6))): y = .03-.045*k; mesh([(-.13, -.085, k*.0008)]+[(-.13+.26*i/8, y+.018*math.sin(i*.9+k*2), k*.0008) for i in range(9)]+[(.13, -.085, k*.0008)], [tuple(range(11))[::-1]], c)
        mesh([(.06+.022*math.cos(i*pi/6), .055+.022*math.sin(i*pi/6), 0) for i in range(12)], [tuple(range(12))], hexc('e8752f'))
def poster(w, h, bg):
    box(-w/2, w/2, -h/2, h/2, .001, .004, bg, skip='z', step=.08)
    for s in (-1, 1): x, y = s*w/2, h/2; mesh([(x-.025, y-.012, .005), (x+.025, y-.012, .005), (x+.025, y+.012, .005), (x-.025, y+.012, .005)], [(0, 1, 2, 3)], YEL)
@item('poster_whale', 'Whale Poster', 'Wall', [('Paper', '2c4478'), ('Whale', '8fb7e0')], 'wall')
def _(P, K):
    with at(rz=.05):
        poster(.40, .52, P)
        with at(-.01, .04, .006, rz=.35, k=.30): mesh([(-.5+t, s*.27*math.sin(pi*min(1, t*1.02))**.62*(1-.55*(1-t)**2.2)+.14*(1-t)**3, 0) for s, ts in ((-1, [i/14 for i in range(15)]), (1, [1-i/14 for i in range(15)])) for t in ts], [tuple(range(30))], K); mesh([(-.48, .14, 0), (-.66, .34, 0), (-.60, .14, 0), (-.72, .02, 0)], [(0, 1, 2, 3)], K); mesh([(.30, .02, .002), (.34, .02, .002), (.34, .06, .002), (.30, .06, .002)], [(0, 1, 2, 3)], INK)
        for k in range(3): mesh([(-.18+.36*i/12, -.17-.028*k+.010*math.sin(i*1.5+k)+d, .0055) for i in range(13) for d in (0, .010)], [(2*i, 2*i+2, 2*i+3, 2*i+1) for i in range(12)], ICE)
        for x, y, r in ((.12, .17, .012), (.15, .13, .007), (-.13, .19, .008), (.09, .21, .006)): mesh([(x+r*math.cos(i*pi/5), y+r*math.sin(i*pi/5), .006) for i in range(10)], [tuple(range(10))], ICE)
@item('poster_onigiri', 'Onigiri Poster', 'Wall', [('Paper', 'cfe2f5')], 'wall')
def _(P): poster(.26, .34, P); mesh([(.085*math.cos(pi/2+i*2*pi/3+d), .01+.085*math.sin(pi/2+i*2*pi/3+d), .006) for i in range(3) for d in (-.32, 0, .32)], [tuple(range(9))], RICE); mesh([(-.035, -.045, .007), (.035, -.045, .007), (.035, .012, .007), (-.035, .012, .007)], [(0, 1, 2, 3)], INK)
@item('clock', 'Wall Clock', 'Wall', [('Rim', WOOD), ('Face', 'f3e6cf')], 'wall', clock=[0, 0, .024])
def _(W, B):
    with at(0, 0, .002, rx=pi/2): lathe([(.125, 0), (.125, .028), (.108, .032), (.106, .018)], 28, W, close=False); lathe([(.104, .019), (.092, .019), (.05, .019), (0, .019)], 28, B, close=False)
    for i in range(12): a = i*pi/6; s = .006 if i % 3 else .010; x, y = .088*math.sin(a), .088*math.cos(a); box(x-s/2, x+s/2, y-s/2, y+s/2, .021, .022, dark(W), skip='z', step=9)
@item('mirror', 'Round Mirror', 'Wall', [('Frame', 'd9a441')], 'wall')
def _(W):
    with at(0, 0, .002, rx=pi/2): lathe([(.19, 0), (.19, .022), (.17, .026), (.165, .014)], 32, W, close=False); lathe([(.166, .014), (.1, .014), (0, .014)], 32, hexc('d5e6ee'), close=False)
@item('pennants', 'Pennants', 'Wall', [('First', 'c9562f'), ('Second', 'e0b65c')], 'wall')
def _(A, B):
    f = lambda t: Vector((-.5+t, .10*(2*t-1)**2, .012)); tube([f(i/16) for i in range(17)], .004, CREAM, 5)
    for i in range(7): p = f((i+.5)/7); mesh([(p.x-.05, p.y, .012), (p.x, p.y-.13, .014), (p.x+.05, p.y, .012)], [(0, 1, 2)], (A, B)[i % 2], sway=lambda v: .3*max(0, -v[1]))

out = sys.argv[sys.argv.index('--')+1]; head = json.dumps(ITEMS, separators=(',', ':')).encode(); head += b' '*(-len(head) % 4)
with open(out, 'wb') as f: f.write(struct.pack('<4sIII', b'ITEM', len(head), NV, NI)); f.write(head); [f.write(b) for b in VB+IB]
print(len(ITEMS), '点', NV, '頂点', NI//3, '三角形', os.path.getsize(out)//1024, 'KB')
