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
    use: キャラの使い方。kind のほか、座るなら seat [x,z], y (椅子の座面 .34 が 0), hop, lean, exits (降りる所)。desk は天板 [x0,x1,z0,z1,高さ]
    hole: 窓。壁に開ける穴の [幅, 高さ] の半分。アプリで大きさを変えると、穴の縁から外は形を保ち、内側だけが伸びる"""
    def run(f):
        global NV, NI
        for l in (V, F, COL, EMIT, SWAY, BREATH, SMOOTH, LAMPS): l.clear()
        R.seed(id); cs = []
        for i, (_, h) in enumerate(slots): c = hexc(h); c.slot = i+1; cs.append(c)
        f(*cs); P = np.array(V); ls = np.array([len(q) for q in F]); vi = np.concatenate([np.array(q) for q in F])
        st = np.cumsum(ls)-ls; fan = np.repeat(np.arange(len(F)), ls-2); k = np.arange(len(fan))-np.repeat(np.cumsum(ls-2)-(ls-2), ls-2); t = st[fan]; T_ = np.stack([t, t+k+1, t+k+2], 1)  # 面を扇形に分けた三角形
        a, b, c = P[vi[T_]].transpose(1, 0, 2); fn = np.zeros((len(F), 3)); np.add.at(fn, fan, np.cross(b-a, c-a))
        vn = np.zeros_like(P); np.add.at(vn, vi, np.repeat(fn, ls, 0)); unit = lambda a: a/np.maximum(np.linalg.norm(a, axis=1), 1e-12)[:, None]
        sm = np.repeat(np.array(SMOOTH), ls)[:, None]; n = np.where(sm, unit(vn)[vi], np.repeat(unit(fn), ls, 0))
        rec = np.zeros(len(vi), np.dtype([('p', '<i2', 3), ('n', 'i1', 3), ('c', 'u1', 3), ('slot', 'u1'), ('sway', 'u1'), ('breath', 'u1'), ('emit', 'u1')]))
        q = np.round(P*9000); assert abs(q).max() < 32767, id; rec['p'] = q.astype(np.int16)[vi]; rec['n'] = np.round(n*127)
        rec['c'] = np.repeat(np.round(np.sqrt(np.clip(np.array([tuple(c) for c in COL]), 0, 1))*255).astype(np.uint8), ls, 0); rec['slot'] = np.repeat([getattr(c, 'slot', 0) for c in COL], ls)
        rec['sway'] = np.clip(np.array(SWAY)*255, 0, 255)[vi]; rec['breath'] = np.clip(np.array(BREATH)*127, 0, 255)[vi]; rec['emit'] = np.repeat(np.round(np.array(EMIT)*100), ls)
        uq, inv = np.unique(rec, return_inverse=True); inv = inv.ravel()
        ix = inv[T_]; ix = ix[(ix[:, 0] != ix[:, 1]) & (ix[:, 1] != ix[:, 2]) & (ix[:, 0] != ix[:, 2])]
        _, first = np.unique(ix.ravel(), return_index=True); order = ix.ravel()[np.sort(first)]; remap = np.zeros(len(uq), np.int64); remap[order] = np.arange(len(order)); uq = uq[order]; ix = remap[ix]
        lo, hi = P.min(0), P.max(0); m = dict(id=id, name=name, cat=cat, mount=mount, slots=[list(s) for s in slots], box=[round(float(x), 3) for x in (*lo, *hi)], v=[NV, len(uq)], i=[NI, ix.size], **meta)
        if LAMPS: m['lamps'] = [[*map(lambda x: round(x, 4), p), w, r, *c] for p, w, r, c in LAMPS]
        if mount in ('floor', 'small') and 'solid' not in m: m['solid'] = [] if hi[1]-lo[1] < .13 else [[m['box'][0], m['box'][3], m['box'][2], m['box'][5]]]
        VB.append(uq.tobytes()); IB.append(ix.astype('<u4').tobytes()); NV += len(uq); NI += ix.size; ITEMS.append(m); print(f'{id:18} {len(ix):6} 三角形 {hi-lo}')
    return run

# ══ 部屋の箱と電飾。広さと窓に合わせて形が変わるので、アプリの中で作る (src/shell.rs)。ここには名前と色だけ書く
def made(id, name, cat, slots, **meta): ITEMS.append(dict(id=id, name=name, cat=cat, mount='fixed', slots=[list(s) for s in slots], box=[0]*6, v=[0, 0], i=[0, 0], **meta))
made('shell', 'Room', '', [('Wall', '6f9488'), ('Stripes', '789d90'), ('Floor', 'b27a4c'), ('Panels', 'f3e6cf'), ('Trim', 'c08a55')])
made('shell_washitsu', 'Washitsu', '', [('Wall', 'd9c7a0'), ('Upper Wall', 'e6d9bc'), ('Tatami', 'b5b878'), ('Edging', '2f5a4e'), ('Wood', '8a5a36')])
made('shell_manor', 'Manor', '', [('Wallpaper', '3f6656'), ('Pattern', '5c806c'), ('Floor', 'a8683e'), ('Panels', 'f3e6cf'), ('Trim', 'c9a35a')])
made('string_lights', 'String Lights', 'Lights', [('Glow', 'ffc46a')], glow=1)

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
@item('rocking_chair', 'Rocking Chair', 'Comfy', [('Wood', WOOD), ('Cushion', TEAL)], solid=[[-.30, .30, -.40, .32]], use=dict(kind='soft', seat=[0, .10], y=0, hop=.10, lean=.18, exits=[[0, .68], [.40, .66], [-.40, .66]]))
def _(W, K):
    for s in (-1, 1):
        tube([(s*.25, .018+.42*z*z, z) for z in [-.42+.84*i/12 for i in range(13)]], .016, W, 6)
        tube([(s*.25, .05, .20), (s*.25, .46, .22)], .016, W, 6); tube([(s*.25, .04, -.20), (s*.25, .32, -.22), (s*.24, .95, -.36)], .017, W, 6)
        box(s*.25-.03, s*.25+.03, .455, .48, -.27, .27, W, step=.1, bev=.006)
    box(-.25, .25, .27, .30, -.24, .27, W, step=.08, bev=.008)
    with at(0, .325, .02, rx=-pi/2): cushion(.46, .48, .06, K)
    with at(0, .32, -.22, rx=-.217):
        for i in range(5): x = -.16+.08*i; box(x-.018, x+.018, 0, .60, -.008, .008, W, skip='yY', step=.12)
        box(-.26, .26, .57, .67, -.016, .016, W, step=.08, bev=.008)
        with at(0, .30, .055): cushion(.40, .42, .08, K)
@item('papasan', 'Papasan Chair', 'Comfy', [('Rattan', 'b98a5e'), ('Cushion', 'f0dfc0')], solid=[[-.36, .36, -.38, .34]], use=dict(kind='soft', seat=[0, .06], y=0, hop=.12, lean=.34, exits=[[0, .70], [.45, .62], [-.45, .62]]))
def _(W, K):
    ring = lambda r, y, k: tube([(r*math.cos(i*pi/14), y, r*math.sin(i*pi/14)) for i in range(29)], k, W, 6)
    ring(.27, .016, .016); ring(.22, .20, .014)
    for i in range(10): a = i*pi/5; tube([(.27*math.cos(a), .02, .27*math.sin(a)), (.17*math.cos(a+.3), .11, .17*math.sin(a+.3)), (.22*math.cos(a+.6), .20, .22*math.sin(a+.6))], .009, W, 5)
    with at(0, .20, 0, rx=.20):
        lathe([(.12, .015), (.28, .07), (.40, .19), (.415, .24)], 28, W, close=False)
        lathe([(.415, .235), (.43, .27), (.40, .30), (.33, .22), (.22, .155), (.10, .135), (0, .135)], 28, lambda j: K if j % 2 else light(K), close=False)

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
@item('table_round', 'Round Table', 'Tables', [('Top', 'dcb888'), ('Legs', '6e4226'), ('Stool', 'e0b65c')], solid=[[-.36, .36, -.50, .70]], tops=[[-.26, .26, .08, .60, .505]], use=dict(DESKUSE, desk=[-.24, .24, 0, .60, .505]))
def _(T, L, S):
    with at(0, 0, .34):
        lathe([(0, .47), (.33, .47), (.355, .478), (.355, .497), (.345, .505), (.17, .505), (0, .505)], 32, T, close=False); lathe([(.15, 0), (.15, .015), (.035, .05), (.028, .25), (.05, .44), (.12, .47)], 18, L, close=False)
    stool(L, S, -.30)
@item('nightstand', 'Nightstand', 'Tables', [('Wood', 'b98a5e'), ('Knobs', 'f3e6cf')], tops=[[-.17, .17, -.14, .14, .42]])
def _(W, K):
    for x in (-.17, .14):
        for z in (-.14, .11): box(x, x+.03, 0, .10, z, z+.03, dark(W), skip='yY')
    box(-.18, .18, .10, .13, -.15, .14, W, step=.1); box(-.18, .18, .26, .40, -.15, .14, W, step=.08); box(-.18, -.155, .13, .26, -.15, .14, W, skip='yY', step=.1); box(.155, .18, .13, .26, -.15, .14, W, skip='yY', step=.1); box(-.155, .155, .13, .26, -.15, -.13, dark(W), skip='zxXyY')
    box(-.20, .20, .40, .42, -.17, .16, W, step=.07, bev=.006); box(-.165, .165, .275, .385, .14, .153, tone(W, 1.15), skip='z', step=.08, bev=.004)
    with at(0, .33, .162): ball(.014, K, 8, 6)
    with at(-.10, .131, -.11): row(0, .20, .11, .20)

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
@item('wardrobe', 'Wardrobe', 'Storage', [('Wood', 'c08a55'), ('Doors', 'e8dcc8'), ('Knobs', 'd9a441')], tops=[[-.42, .42, -.18, .18, 1.93]])
def _(W, D, K):
    box(-.45, .45, .07, 1.88, -.22, .20, W, skip='y', step=.10, bev=.008); box(-.48, .48, 1.88, 1.93, -.24, .235, W, step=.09, bev=.012); box(-.42, .42, 0, .07, -.18, .16, dark(W), skip='yY')
    for s in (-1, 1):
        x0, x1 = sorted((s*.006, s*.43)); box(x0, x1, .44, 1.85, .20, .216, D, skip='z', step=.10, bev=.005)
        for a, b in ((.50, 1.08), (1.14, 1.79)): box(x0+.05, x1-.05, a, b, .216, .223, light(D), skip='z', step=.10, bev=.005)
        with at(s*.045, 1.11, .235): ball(.018, K, 8, 6)
    box(-.43, .43, .10, .42, .20, .216, D, skip='z', step=.10, bev=.005)
    for x in (-.2, .2):
        with at(x, .26, .23): ball(.018, K, 8, 6)
@item('coat_stand', 'Coat Stand', 'Storage', [('Wood', '6e4226'), ('Coat', 'c9562f'), ('Hat', '3c4f73')], solid=[[-.15, .15, -.15, .15]])
def _(W, A, B):
    lathe([(.024, .04), (.018, .5), (.018, 1.52), (.03, 1.55), (0, 1.585)], 12, W, close=False)
    for i in range(4): c, s = math.cos(i*pi/2+.78), math.sin(i*pi/2+.78); tube([(0, .10, 0), (.10*c, .06, .10*s), (.19*c, .012, .19*s)], .014, W, 6); tube([(0, 1.42, 0), (.09*c, 1.40, .09*s), (.12*c, 1.48, .12*s)], .010, W, 6)
    n = 26; P = [(.035, 1.42), (.085, 1.36), (.10, 1.20), (.105, 1.0), (.135, .74)]; mesh([(.07*.6+r*(1+.16*math.sin(6*2*pi*i/n)*(j > 1))*math.cos(2*pi*i/n), y, .07+r*.72*(1+.16*math.sin(6*2*pi*i/n)*(j > 1))*math.sin(2*pi*i/n)) for j, (r, y) in enumerate(P) for i in range(n)], [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(P)-1) for i in range(n)], A, smooth=True)
    with at(-.085, 1.47, -.085, rz=.25, rx=-.2): lathe([(.13, 0), (.135, .006), (.075, .015), (.072, .07), (.045, .092), (0, .095)], 20, lambda j: light(B) if j == 2 else B, close=False)
@item('basket', 'Yarn Basket', 'Storage', [('Basket', 'c9a06a'), ('Yarn', 'e79aa8'), ('Other', '8fb7e0')], 'small')
def _(B, Y, Z):
    lathe([(.10, 0), (.13, .03), (.145, .09), (.14, .15), (.15, .165), (.138, .17), (.125, .10), (0, .09)], 22, lambda j: dark(B) if j in (1, 3) else B, close=False)
    for x, y, z, r, c in ((-.045, .155, .03, .062, Y), (.055, .15, .02, .056, Z), (.0, .15, -.06, .055, CREAM)):
        with at(x, y, z, rz=x*9, rx=.5):
            ball(r, c, 12, 8)
            for k in (-.35, 0, .35): tube([(r*1.02*math.cos(k)*math.cos(i*pi/8), r*1.02*math.sin(k), r*1.02*math.cos(k)*math.sin(i*pi/8)) for i in range(17)], .004, dark(c), 4)
    for s in (-1, 1): tube([(-.045+s*.02, .17, .03), (-.10+s*.09, .33, .05)], .004, hexc('c08a55'), 5)
@item('record_crate', 'Record Crate', 'Storage', [('Wood', 'b98a5e')], 'small')
def _(W):
    box(-.17, .17, 0, .012, -.13, .13, W, step=.1)
    for s in (-1, 1):
        for y in (.02, .095): box(-.17, .17, y, y+.06, *sorted((s*.13, s*.118)), W, step=.1); box(*sorted((s*.17, s*.158)), y, y+.06, -.118, .118, W, step=.1)
    for i in range(13):
        with at(-.14+i*.0215, .013, 0, rz=R.uniform(-.05, .02)): box(0, .010, 0, .235+R.uniform(-.012, .006), -.112, .112, vary(R.choice(BOOK), .2), skip='y', step=.12)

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
@item('stove', 'Stove', 'Kitchen', [('Body', 'eef4fa'), ('Pot', 'c9562f')], tops=[[-.02, .24, -.18, .18, .565]], steam=[[-.13, .78, 0, 1.6]], use=dict(kind='counter', exits=shelfstands((0, .2, -.2), .60)))
def _(B, P):
    box(-.28, .28, .04, .55, -.23, .20, B, skip='y', step=.08, bev=.012); box(-.25, .25, 0, .04, -.19, .17, INK, skip='yY'); box(-.28, .28, .55, .63, -.23, -.205, B, step=.08); box(-.27, .27, .55, .556, -.20, .19, INK, skip='y', step=.09)
    box(-.24, .24, .08, .40, .20, .216, tone(B, .88), skip='z', step=.08, bev=.006); box(-.17, .17, .13, .32, .216, .220, hexc('5a3420'), skip='z', step=.08); box(-.15, .15, .14, .20, .220, .2215, hexc('ff9a4a'), skip='z', emit=.55, step=.08); tube([(-.19, .365, .216), (-.19, .365, .238), (.19, .365, .238), (.19, .365, .216)], .008, STEEL, 6)
    for i in range(4):
        with at(-.18+.12*i, .475, .208, rx=pi/2): lathe([(.026, 0), (.024, .018)], 12, STEEL)
    for x in (-.13, .13):
        with at(x, .556, 0): lathe([(.09, 0), (.09, .008), (.07, .008)], 18, STEEL)
    with at(-.13, .566, 0):
        lathe([(.095, 0), (.105, .015), (.105, .12), (.112, .125)], 24, P, close=False); lathe([(.112, .125), (.10, .145), (.03, .16), (0, .16)], 24, light(P), close=False)
        with at(0, .172, 0): ball((.02, .014, .02), INK, 8, 5)
        for s in (-1, 1): tube([(s*.10, .10, -.03), (s*.135, .105, -.02), (s*.135, .105, .02), (s*.10, .10, .03)], .009, dark(P), 6)
@item('tea_set', 'Tea Set', 'Kitchen', [('Pot', '6f9488'), ('Tray', WOOD)], 'small', steam=[[.115, .06, .04, .7]])
def _(P, T):
    lathe([(0, .004), (.185, .004), (.20, .022), (.192, .022), (.18, .010), (0, .010)], 28, T, close=False)
    with at(-.055, .011, -.02):
        lathe([(.045, 0), (.078, .035), (.080, .065), (.055, .098), (.030, .104)], 20, P, close=False); lathe([(.036, .102), (.030, .114), (0, .118)], 16, light(P), close=False)
        with at(0, .126, 0): ball(.011, P, 8, 5)
        tube([(.07, .045, 0), (.105, .06, 0), (.125, .10, 0)], lambda t: .014-.006*t, P, 7); tube([(-.06, .085, 0), (-.115, .085, 0), (-.118, .04, 0), (-.07, .03, 0)], .008, P, 6)
    for x, z in ((.115, .04), (.045, .115)):
        with at(x, .011, z): lathe([(.018, 0), (.032, .025), (.033, .048), (.029, .048), (.026, .036)], 14, WHITE, close=False); lathe([(.026, .036), (0, .036)], 14, hexc('8a5a2c'), close=False)
@item('cake', 'Strawberry Cake', 'Kitchen', [('Cream', 'fffaf0'), ('Berries', 'd9484a')], 'small')
def _(K, B):
    lathe([(.04, 0), (.05, .004), (.018, .012), (.018, .045), (.13, .055), (.135, .062), (0, .062)], 24, SKY, close=False); n = 30; a0 = .9
    for y0, y1, c in ((.062, .092, hexc('e8bf7a')), (.092, .102, K), (.102, .130, hexc('e8bf7a')), (.130, .148, K)):
        ang = [a0+(2*pi-.8)*i/n for i in range(n+1)]; r = .105; mesh([(r*math.cos(a), y, -r*math.sin(a)) for y in (y0, y1) for a in ang], [(i, i+1, n+2+i, n+1+i) for i in range(n)], K, smooth=True)
        for a, d in ((ang[0], 1), (ang[-1], -1)): mesh([(0, y0, 0), (r*math.cos(a), y0, -r*math.sin(a)), (r*math.cos(a), y1, -r*math.sin(a)), (0, y1, 0)][::d], [(0, 1, 2, 3)], c)
    mesh([(0, .148, 0)]+[(.105*math.cos(a), .148, -.105*math.sin(a)) for a in ang], [(0, i+1, i+2) for i in range(n)], K)
    for i in range(7):
        a = a0+.25+i*.79
        with at(.078*math.cos(a), .158, -.078*math.sin(a)): ball((.014, .018, .014), B, 8, 6)
@item('toaster', 'Toaster', 'Kitchen', [('Color', 'e8a0a0')], 'small')
def _(K):
    box(-.12, .12, .012, .15, -.07, .07, K, step=.05, bev=.025); box(-.11, .11, 0, .012, -.06, .06, INK, skip='yY'); box(.12, .135, .08, .10, -.012, .012, INK)
    for z in (-.028, .028):
        box(-.085, .085, .150, .1505, z-.013, z+.013, INK, skip='yxXzZ'); box(-.07, .07, .13, .215, z-.010, z+.010, hexc('d79a55'), skip='y', step=.07, bev=.008); box(-.058, .058, .14, .203, z+.010, z+.0106, hexc('f0d9a8'), skip='z', step=.07)
@item('coffee_maker', 'Coffee Maker', 'Kitchen', [('Body', '3a4152'), ('Accent', 'd9764a')], 'small', solid=[], steam=[[.0, .17, .04, .8]])
def _(B, A):
    box(-.085, .085, 0, .025, -.09, .10, B, step=.06, bev=.006); box(-.085, .085, .025, .25, -.09, -.02, B, skip='y', step=.06, bev=.006); box(-.085, .085, .20, .27, -.02, .09, B, step=.06, bev=.008); box(-.05, .05, .225, .245, .09, .093, A, skip='z')
    with at(0, .026, .04): lathe([(.045, 0), (.058, .02), (.055, .08), (.040, .11), (.043, .118)], 18, lambda j: hexc('5a3420') if j < 2 else SKY, close=False); lathe([(.043, .118), (0, .122)], 18, A, close=False); tube([(.05, .10, 0), (.095, .095, 0), (.09, .035, 0), (.057, .03, 0)], .008, B, 6)
@item('bread', 'Bread Board', 'Kitchen', [('Board', 'c08a55')], 'small')
def _(W):
    CR, IN = hexc('c98a4a'), hexc('f3dcae'); box(-.16, .16, 0, .014, -.085, .085, W, step=.08, bev=.004); tube([(.16, .008, 0), (.21, .008, 0)], .010, W, 6)
    with at(-.05, .055, 0): ball((.095, .048, .055), CR, 16, 9)
    for i in range(3):
        with at(-.10+i*.045, .099-.006*abs(i-1), 0, ry=.5): box(-.004, .004, 0, .004, -.025, .025, IN, skip='y')
    for i in range(3):
        with at(.065+i*.026, .014, 0, rz=.55): box(0, .014, 0, .075, -.042, .042, CR, step=.06, bev=.006); box(.0142, .0146, .010, .065, -.033, .033, IN, skip='x', step=.06)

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
@item('fireplace', 'Fireplace', 'Lights', [('Bricks', 'a8553a'), ('Mantel', 'f3e6cf')], solid=[[-.55, .55, -.20, .24]], tops=[[-.54, .54, -.16, .18, .97]])
def _(B, M_):
    def bricks(x0, x1, y0, y1, z):
        h = .07; k = 0; y = y0
        while y < y1-1e-6:
            x = x0-(.08 if k % 2 else 0)
            while x < x1-1e-6: a, b = max(x0, x)+.004, min(x1, x+.16)-.004; (b-a > .012) and box(a, b, y+.004, min(y+h, y1)-.004, z, z+.014, vary(B, .16), skip='z', step=.12); x += .16
            y += h; k += 1
    J = tone(B, .55); box(-.50, .50, .06, .90, -.20, .12, J, skip='yZ', step=.12); box(-.50, -.27, .06, .90, .10, .12, J, skip='zyY', step=.1); box(.27, .50, .06, .90, .10, .12, J, skip='zyY', step=.1); box(-.27, .27, .58, .90, .10, .12, J, skip='zxXY', step=.1)
    bricks(-.50, -.27, .06, .90, .12); bricks(.27, .50, .06, .90, .12); bricks(-.27, .27, .58, .90, .12)
    S = hexc('3a2a26'); grid((-.27, .06, -.14), (.54, 0, 0), (0, .52, 0), 6, 6, S); grid((-.27, .06, .12), (0, 0, -.26), (0, .52, 0), 3, 6, S); grid((.27, .06, -.14), (0, 0, .26), (0, .52, 0), 3, 6, S); grid((-.27, .58, -.14), (.54, 0, 0), (0, 0, .26), 6, 3, S)
    box(-.56, .56, 0, .06, -.20, .24, tone(M_, .85), step=.08, bev=.008); box(-.58, .58, .90, .97, -.20, .20, M_, step=.07, bev=.012)
    for x, z, a in ((0, -.02, .15), (.02, .05, -.25)):
        with at(x, .10+z*.3, z, ry=a, rz=pi/2):
            with at(0, -.17, 0): lathe([(.034, 0), (.036, .17), (.032, .34)], 10, hexc('6e4226'))
    for x, z, h, w, c, e in ((0, .0, .30, .075, 'ff7a2a', 1.1), (-.09, .02, .21, .055, 'ff8a30', 1.1), (.10, .01, .23, .058, 'ff8a30', 1.1), (.01, .04, .18, .042, 'ffd060', 1.5)):
        with at(x, .10, z): lathe([(w*.5, 0), (w, h*.22), (w*.72, h*.52), (w*.26, h*.82), (0, h)], 10, hexc(c), close=False, emit=e, sway=lambda v: v[1]*1.6)
    lamp(0, .30, .32, 9, .08, (1, .50, .20))
@item('lamp_arc', 'Arc Lamp', 'Lights', [('Pole', '9aa7bb'), ('Shade', 'ffe0b0')], solid=[[-.14, .14, -.14, .14]])
def _(B, S):
    lathe([(.15, 0), (.15, .025), (.12, .035)], 22, tone(B, .7)); tube([(0, .03, 0), (-.01, .8, 0), (.03, 1.25, 0), (.14, 1.55, 0), (.32, 1.68, 0), (.50, 1.62, 0), (.56, 1.50, 0)], .011, B, 7)
    with at(.56, 1.33, 0): shade(.17, .06, .16, S, .9); lamp(0, .02, 0, 9, .05)
@item('lantern', 'Paper Lantern', 'Lights', [('Paper', 'ffe6c0'), ('Frame', '4a3226')], 'small', solid=[], glow=1)
def _(P, W):
    box(-.095, .095, 0, .02, -.095, .095, W, bev=.004); box(-.095, .095, .30, .315, -.095, .095, W, bev=.004); box(-.08, .08, .02, .30, -.08, .08, P, skip='yY', step=.05, emit=.85)
    for x in (-1, 1):
        for z in (-1, 1): box(x*.085-.008, x*.085+.008, .02, .30, z*.085-.008, z*.085+.008, W, skip='yY')
    for y in (.11, .20):
        for s in (-1, 1): box(-.077, .077, y-.003, y+.003, *sorted((s*.081, s*.086)), W); box(*sorted((s*.081, s*.086)), y-.003, y+.003, -.077, .077, W)
    lamp(0, .16, 0, 5.5, .06, (1, .70, .40))
@item('lamp_lava', 'Lava Lamp', 'Lights', [('Glow', 'ff7aa8'), ('Base', '5f4b8b')], 'small', solid=[], glow=1)
def _(G, B):
    lathe([(.055, 0), (.050, .01), (.028, .05), (.045, .09)], 18, B, close=False); lathe([(.045, .09), (.052, .13), (.040, .24), (.026, .30)], 18, tone(G, .45), close=False, emit=.45); lathe([(.028, .30), (.020, .34), (0, .345)], 18, B, close=False)
    for x, y, z, r in ((.012, .135, .040, .020), (-.016, .185, .034, .016), (.010, .235, .032, .012), (-.022, .12, .038, .012)):
        with at(x, y, z): ball((r, r*1.25, r*.7), light(G), 9, 7, emit=1.2)
    lamp(0, .20, .06, 3.6, .05, (1, .42, .62))
@item('neon', 'Neon Moon', 'Lights', [('Glow', 'ffd27a'), ('Star', '8fe3f0')], 'wall', glow=1)
def _(G, S):
    arc = [(.17*math.cos(a), .17*math.sin(a), .03) for a in [.55+i*(2*pi-1.1)/20 for i in range(21)]]; inn = [(.075+.13*math.cos(a), .13*math.sin(a), .03) for a in [2*pi-.80-i*(2*pi-1.6)/16 for i in range(17)]]; tube(arc+inn+arc[:1], .008, G, 6, emit=1.5)
    for x, y, r in ((.16, .06, .05), (.24, -.07, .034)): tube([(x+r*(1 if i % 2 == 0 else .42)*math.sin(i*pi/5), y+r*(1 if i % 2 == 0 else .42)*math.cos(i*pi/5), .03) for i in range(11)], .006, S, 5, emit=1.5)
    for x, y in ((-.165, 0), (.05, .15), (.05, -.15)): tube([(x, y, 0), (x, y, .03)], .005, STEEL, 5)
    lamp(0, 0, .16, 3.4, .10, (1, .74, .36))
@item('sconce', 'Wall Lamp', 'Lights', [('Metal', 'd9a441'), ('Shade', 'ffe0b0')], 'wall')
def _(B, S):
    with at(0, -.06, 0, rx=pi/2): lathe([(.045, 0), (.045, .010), (.02, .018)], 16, B)
    tube([(0, -.06, .015), (0, -.08, .07), (0, -.05, .11), (0, .0, .11)], .008, B, 6)
    with at(0, .0, .11): shade(.085, .05, .12, S, .9); lamp(0, .06, .02, 4.6, .05)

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
@item('monstera', 'Monstera', 'Decor', [('Pot', 'eef4fa')], solid=[[-.17, .17, -.17, .17]])
def _(P):
    pot(.17, .27, P)
    for i in range(11):
        a = i*2.4; h = .42+.055*(i*5 % 11); r = .16+.022*(i*3 % 7); c, s = math.cos(a), math.sin(a); G = vary(LEAF[(0, 2)[i % 2]], .12); tube([(.02*c, .24, .02*s), (r*.5*c, .24+h*.6, r*.5*s), (r*c, .24+h, r*s)], .006, LEAF[2], 5, sway=lambda v: max(0, v[1]-.3)*.35)
        with at(r*c, .24+h, r*s, ry=-a, rz=-.55):
            L = .22+.02*(i % 3); o = [(0, 0)]+[(L*x, L*z) for x, z in ((-.10, .26), (.10, .46), (.22, .24), (.34, .48), (.48, .22), (.60, .40), (.72, .16), (1, 0))]; o += [(x, -z) for x, z in o[-2:0:-1]]
            mesh([(L*.45, .012, 0)]+[(x, -.10*x*x/L-.10*abs(z), z) for x, z in o], [f for k in range(len(o)) for f in ((0, k+1, (k+1) % len(o)+1), (0, (k+1) % len(o)+1, k+1))], G, sway=lambda v: .30)
@item('flowers', 'Flower Vase', 'Decor', [('Vase', '8fb7e0'), ('Flowers', 'e79aa8'), ('Other', 'f0cf6a')], 'small', solid=[])
def _(K, A, B):
    lathe([(.035, 0), (.055, .04), (.050, .09), (.026, .13), (.034, .15), (.024, .148)], 16, K, close=False)
    for i in range(9):
        a = i*2.4; r = .03+.011*(i % 5); h = .27+.018*(i*4 % 7); c, s = math.cos(a), math.sin(a); tube([(0, .13, 0), (r*.6*c, h*.8, r*.6*s), (r*1.6*c, h, r*1.6*s)], .003, LEAF[2], 4)
        with at(r*1.6*c, h, r*1.6*s, rz=-c*.6, rx=s*.6):
            for k in range(6):
                with at(.017*math.cos(k*pi/3), .003, .017*math.sin(k*pi/3)): ball((.013, .006, .013), A if i % 3 else B, 6, 4)
            with at(0, .006, 0): ball(.009, B if i % 3 else WHITE, 6, 4)
    for i in range(4):
        with at(0, .15, 0, ry=i*1.6): leaf(.10, .018, 1.2, LEAF[i % 4], .3)
@item('guitar', 'Guitar', 'Decor', [('Body', 'd98f3e'), ('Neck', '6e4226')], solid=[[-.17, .17, -.12, .12]])
def _(B, N):
    for s in (-1, 1): tube([(0, .30, -.09), (s*.10, .14, -.04), (s*.14, .012, .08)], .008, INK, 5); tube([(s*.10, .10, -.02), (s*.09, .10, .09)], .008, INK, 5)
    tube([(0, .32, -.09), (0, .012, -.15)], .008, INK, 5)
    with at(0, .28, .02, rx=-.17):
        n = 36; f = lambda a: .155-.030*math.sin(a)-.030*math.cos(2*a)*-1-.016*math.cos(4*a); o = [(f(a)*math.cos(a), f(a)*math.sin(a)*1.12) for a in [2*pi*i/n for i in range(n)]]
        mesh([(x, y, z) for z in (-.04, .04) for x, y in o], [(i, (i+1) % n, n+(i+1) % n, n+i) for i in range(n)], dark(B), smooth=True); mesh([(x, y, .04) for x, y in o], [tuple(range(n))], B); mesh([(x, y, -.04) for x, y in o], [tuple(range(n))[::-1]], dark(B))
        mesh([(.042*math.cos(i*pi/9), .03+.042*math.sin(i*pi/9), .0405) for i in range(18)], [tuple(range(18))], INK); box(-.045, .045, -.10, -.085, .04, .048, N, skip='z')
        box(-.017, .017, .06, .62, .036, .056, N, step=.1); box(-.028, .028, .62, .72, .034, .050, dark(N), bev=.004)
        for x in (-.009, -.003, .003, .009): box(x-.0007, x+.0007, -.09, .63, .057, .058, STEEL, skip='zxXyY', step=9)
        for s in (-1, 1):
            for y in (.64, .67, .70): box(*sorted((s*.028, s*.042)), y-.005, y+.005, .038, .046, STEEL)
@item('globe', 'Globe', 'Decor', [('Sea', '5c8bd0'), ('Stand', WOOD)], 'small', solid=[])
def _(S, W):
    lathe([(.07, 0), (.07, .012), (.02, .025), (.012, .05)], 18, W, close=False)
    with at(0, .165, 0, rz=-.41):
        ball(.095, S, 22, 14); tube([(.108*math.sin(a), .108*math.cos(a), 0) for a in [i*pi/14 for i in range(15)]], .006, GOLD, 6)
        for la, lo, w, h in ((.5, .2, .55, .35), (.1, .5, .30, .45), (.7, 1.6, .75, .35), (-.4, 2.6, .30, .22), (.5, 3.9, .40, .38), (-.25, 4.4, .24, .45), (.4, 5.6, .3, .3)):
            q = lambda a, b, r=.0962: (r*math.cos(a)*math.cos(b), r*math.sin(a), -r*math.cos(a)*math.sin(b)); o = [(la+h*(.8+.2*math.sin(k*2.1+lo*5))*math.sin(k*pi/7), lo+w*(.8+.2*math.sin(k*1.7+la*9))*math.cos(k*pi/7)) for k in range(14)]
            mesh([q(la, lo, .0975)]+[q(la+(a-la)*t, lo+(b-lo)*t, .0972) for t in (.55, 1) for a, b in o], [(0, k+1, (k+1) % 14+1) for k in range(14)]+[(k+1, k+15, (k+1) % 14+15, (k+1) % 14+1) for k in range(14)], hexc('86a860'), smooth=True)
@item('telescope', 'Telescope', 'Decor', [('Tube', '2c4478'), ('Legs', 'b98a5e')], solid=[[-.18, .18, -.18, .18]])
def _(K, W):
    for i in range(3): a = i*2*pi/3+.5; tube([(.02*math.cos(a), .72, .02*math.sin(a)), (.24*math.cos(a), 0, .24*math.sin(a))], .013, W, 6)
    lathe([(.035, .70), (.035, .75), (.015, .77), (.015, .80)], 12, GOLD)
    with at(0, .84, 0, rx=.95):
        lathe([(.030, -.26), (.030, -.12)], 16, GOLD, close=False)
        with at(0, -.33, 0): lathe([(0, 0), (.022, 0), (.022, .08)], 14, INK, close=False)
        lathe([(.044, -.14), (.044, .30)], 18, K, close=False); lathe([(0, -.14), (.044, -.14)], 18, K, close=False); lathe([(.052, .28), (.052, .42), (.045, .42), (.044, .36), (0, .36)], 18, lambda j: GOLD if j < 2 else INK, close=False)
@item('easel', 'Easel', 'Decor', [('Wood', 'c08a55'), ('Paint', '8fb7e0'), ('Other', 'e79aa8')], solid=[[-.22, .22, -.20, .16]])
def _(W, A, B):
    for s in (-1, 1): tube([(s*.05, 1.22, -.06), (s*.24, 0, .12)], .014, W, 6)
    tube([(0, 1.18, -.07), (0, 0, -.26)], .014, W, 6)
    with at(0, .50, .075, rx=-.147):
        box(-.27, .27, -.025, 0, -.02, .035, W, step=.1); box(-.25, .25, 0, .42, -.012, .010, CREAM, skip='z', step=.08, bev=.003)
        blob = lambda x, y, r, q, c, z: mesh([(x+r*(1+.12*math.sin(k*2.3))*math.cos(k*pi/9), y+r*q*(1+.12*math.sin(k*1.9))*math.sin(k*pi/9), z) for k in range(18)], [tuple(range(18))], c)
        box(-.22, .22, .03, .39, .010, .0106, light(A), skip='z', step=.08); blob(-.03, .12, .16, .42, hexc('7d9a5c'), .0112); blob(.10, .10, .11, .5, hexc('5d8a4a'), .0116); blob(.10, .28, .055, 1, B, .0112); blob(-.10, .31, .07, .4, WHITE, .0114); blob(-.05, .29, .06, .4, WHITE, .0118)
@item('tv', 'Retro TV', 'Decor', [('Case', 'd9764a'), ('Screen', '8fd0e0')], 'small', tops=[[-.12, .12, -.08, .08, .30]])
def _(K, S):
    for x in (-.13, .13):
        for z in (-.07, .07): tube([(x*.85, .05, z*.8), (x*1.1, 0, z*1.2)], .008, INK, 5)
    box(-.19, .19, .04, .30, -.11, .11, K, step=.06, bev=.02); box(-.165, .085, .065, .275, .11, .118, CREAM, skip='z', step=.08, bev=.006); box(-.150, .070, .08, .26, .118, .121, S, skip='z', step=.06, bev=.006, emit=.45)
    for y in (.235, .185):
        with at(.135, y, .11, rx=pi/2): lathe([(.020, 0), (.017, .014)], 12, CREAM)
    for i in range(4): box(.11, .16, .085+i*.018, .091+i*.018, .110, .112, INK, skip='z')
    for s in (-1, 1): tube([(0, .30, -.03), (s*.10, .47, -.05)], .003, STEEL, 4)
    lamp(-.04, .17, .28, 1.6, .06, COOL)
@item('duck', 'Rubber Duck', 'Decor', [('Color', 'f0cf6a')], 'small', solid=[])
def _(K):
    with at(0, .045, 0): ball((.050, .044, .068), K, 14, 9)
    with at(0, .065, -.062, rx=.7): ball((.022, .012, .03), K, 8, 6)
    for s in (-1, 1):
        with at(s*.046, .055, -.008, rz=s*-.2): ball((.012, .022, .036), light(K), 8, 6)
    with at(0, .112, .035):
        ball(.038, K, 14, 9)
        with at(0, -.006, .040): ball((.018, .007, .018), ORANGE, 8, 5)
        for s in (-1, 1):
            with at(s*.018, .010, .030): ball(.006, INK, 6, 5)
@item('screen', 'Folding Screen', 'Decor', [('Frame', '6e4226'), ('Panels', 'f3e6cf'), ('Art', '8fb7e0')], solid=[[-.68, .68, -.12, .12]])
def _(W, P, A):
    for i in range(3):
        with at(-.44+.44*i, 0, 0, ry=(.42 if i % 2 else -.42)):
            for s in (-1, 1): box(s*.225-.015, s*.225+.015, 0, 1.34, -.014, .014, W, step=.16)
            for y in (.08, .40, 1.31): box(-.21, .21, y-.014, y+.014, -.012, .012, W, skip='xX', step=.12)
            box(-.21, .21, .09, .39, -.005, .005, light(W), skip='xXyY', step=.10); box(-.21, .21, .41, 1.30, -.005, .005, P, skip='xXyY', step=.10)
            for k in range(3): r = .055-.006*k; x, y = -.10+.09*((k*2+i) % 3), .62+.21*k; mesh([(x+r*(1 if q % 2 else .72)*math.cos(q*pi/8), y+r*(1 if q % 2 else .72)*math.sin(q*pi/8), .0058) for q in range(16)], [tuple(range(16))], A); mesh([(x+.014*math.cos(q*pi/4), y+.014*math.sin(q*pi/4), .0064) for q in range(8)], [tuple(range(8))], GOLD)
@item('piano', 'Upright Piano', 'Decor', [('Wood', '4a3226'), ('Stool', 'a8442f')], solid=[[-.55, .55, -.24, .22], [-.24, .24, .30, .62]], tops=[[-.53, .53, -.22, -.02, .93]])
def _(W, S):
    box(-.55, .55, .04, .90, -.24, -.02, W, step=.09, bev=.008); box(-.57, .57, .90, .93, -.25, .0, W, step=.09, bev=.008); box(-.55, .55, 0, .04, -.24, .02, dark(W), skip='yY'); box(-.55, .55, .43, .50, -.02, .20, W, step=.08, bev=.008)
    for s in (-1, 1): box(*sorted((s*.55, s*.51)), .50, .57, -.02, .20, W, step=.1, bev=.006); box(*sorted((s*.54, s*.49)), 0, .43, .12, .18, W, skip='yY', step=.1)
    n = 28; w = 1.0/n
    for i in range(n):
        x = -.5+i*w; box(x+.001, x+w-.001, .50, .518, .03, .19, WHITE, skip='yz', step=9)
        if i % 7 not in (2, 6) and i < n-1: box(x+w-.009, x+w+.009, .518, .530, .03, .125, INK, skip='yz', step=9)
    box(-.22, .22, .62, .635, -.02, .035, W); mesh([(-.16, .637, .02), (.16, .637, .02), (.16, .82, -.012), (-.16, .82, -.012)], [(0, 1, 2, 3)], CREAM)
    for k in range(5): mesh([(-.14, .665+k*.03, .0165-.0052*k), (.14, .665+k*.03, .0165-.0052*k), (.14, .669+k*.03, .0160-.0052*k), (-.14, .669+k*.03, .0160-.0052*k)], [(0, 1, 2, 3)], INK)
    box(-.22, .22, .29, .34, .32, .60, S, step=.07, bev=.015); box(-.21, .21, .26, .29, .33, .59, W)
    for x in (-.19, .16):
        for z in (.34, .55): box(x, x+.03, 0, .26, z, z+.03, W, skip='yY')
@item('rug_runner', 'Striped Runner', 'Decor', [('Main', '6f9488'), ('Stripes', 'f0dfc0'), ('Accent', 'd9764a')], **FLOOR)
def _(A, B, K):
    w, d = 1.7, .66; nx, nz = 34, 10; grid((-w/2, .012, d/2), (w, 0, 0), (0, 0, -d), nx, nz, lambda i: (A, A, B, A, A, K, B, K)[(i % nx) % 8]); box(-w/2, w/2, 0, .0118, -d/2, d/2, dark(A), skip='yY')
    for i in range(20):
        for s in (-1, 1): z = -d/2+d*(i+.5)/20; box(*sorted((s*w/2, s*(w/2+.05))), .001, .008, z-.007, z+.007, B, skip='y', step=9)

# ══ PC まわり。画面も正面 (+z) を向くので、座って使う机に置くときは 180 度回す
PCINK = hexc('1a2130'); CODE = [hexc(c) for c in ('8fe3f0', 'f0cf6a', 'e79aa8', 'a8c686', 'cfe2f5')]
def flat(x0, x1, y0, y1, z, col, **k): grid((x0, y0, z), (x1-x0, 0, 0), (0, y1-y0, 0), 1, 1, col, **k)
def code(x0, x1, y0, y1, z, n):
    """画面に並ぶ、色とりどりの行"""
    h = (y1-y0)/n; ind = 0
    for i in range(n):
        y = y1-(i+.75)*h; x = x0+ind*(x1-x0)*.07; ind = max(0, min(3, ind+R.choice((-1, 0, 1, 1))))
        for _ in range(R.randint(1, 3)):
            e = x+(x1-x0)*R.uniform(.10, .28)
            if e > x1: break
            flat(x, e, y, y+h*.5, z, R.choice(CODE), emit=.8); x = e+(x1-x0)*.03
def keys(x0, x1, z0, z1, y, nx, nz, col, accent):
    """キーの並び。いちばん手前の段はスペースキー"""
    a, b = (x1-x0)/nx, (z1-z0)/nz; g = min(a, b)*.10
    key = lambda p, q, j, c: box(p+g, q-g, y, y+.006, z0+j*b+g, z0+(j+1)*b-g, c, skip='y', step=9)
    for j in range(nz-1):
        for i in range(nx): key(x0+i*a, x0+(i+1)*a, j, accent if (i, j) in ((0, 0), (nx-1, 1)) else col)
    m, r = x0+(x1-x0)*.27, x0+(x1-x0)*.70
    for i in range(3): key(x0+i*(m-x0)/3, x0+(i+1)*(m-x0)/3, nz-1, col); key(r+i*(x1-r)/3, r+(i+1)*(x1-r)/3, nz-1, col)
    key(m, r, nz-1, accent)
def ring(r, w, col, **k): tube([(r*math.cos(i*pi/10), r*math.sin(i*pi/10), 0) for i in range(21)], w, col, 5, **k)
def fan(r, glow):
    """+z を向いて光るファン"""
    ring(r, .0045, glow, emit=1.0)
    for i in range(7):
        a = i*2*pi/7; p = lambda q, t: (q*math.cos(a+t), q*math.sin(a+t), -.004); mesh([p(r*.25, 0), p(r*.9, .1), p(r*.9, .65), p(r*.25, .7)], [(0, 1, 2, 3)], glow, emit=.25)
    with at(0, 0, -.002, rx=pi/2): lathe([(r*.28, 0), (r*.24, .005)], 12, INK)
@item('pc_desk', 'PC Desk', 'PC', [('Top', '6e4226'), ('Frame', '2e2a2c'), ('Stool', '4a78bd')], solid=[[-.65, .65, -.50, .44]], tops=[[-.42, .42, .26, .44, .585], [-.65, .65, -.02, .44, .505]], use=dict(DESKUSE, desk=[-.65, .65, -.02, .44, .505], exits=[[s*1.0, z] for z in (-.10, .05, -.25, .18) for s in (-1, 1)]))
def _(T, L, S):  # 天板 .505、モニター台 .585
    box(-.65, .65, .475, .505, -.02, .44, T, step=.07, bev=.008)
    for s in (-1, 1):
        x = s*.57; box(x-.02, x+.02, .025, .475, .19, .23, L, skip='yY', step=.1); box(x-.025, x+.025, 0, .025, .0, .42, L, skip='y', step=.1, bev=.005); box(x-.02, x+.02, .45, .475, .02, .40, L, skip='Y', step=.1)
        box(*sorted((s*.40, s*.38)), .505, .567, .28, .42, L, skip='yY', step=.1)
    box(-.55, .55, .36, .40, .20, .22, L, skip='xX', step=.1); box(-.42, .42, .567, .585, .26, .44, T, step=.07, bev=.005); stool(L, S, -.30)
@item('pc_laptop', 'Laptop', 'PC', [('Body', '9aa7bb'), ('Screen', '2c4478'), ('Keys', '3a4152')], 'small', solid=[])
def _(B, S, K):
    box(-.15, .15, 0, .012, -.10, .10, B, step=.06, bev=.003); keys(-.135, .135, -.085, .025, .011, 12, 5, K, K); box(-.045, .045, .012, .0128, .038, .088, tone(B, .8), skip='y', step=9)
    with at(0, .012, -.098, rx=-.30):
        box(-.15, .15, 0, .195, -.008, 0, B, step=.06, bev=.003); flat(-.142, .142, .010, .187, .0008, PCINK); flat(-.135, .135, .017, .180, .0018, S, emit=.5); code(-.122, .05, .028, .170, .0030, 9); flat(.065, .125, .030, .168, .0030, light(S), emit=.5)
        with at(0, .10, -.008, rx=-pi/2): disc(.018, .0008, WHITE, 14)
    lamp(0, .13, .07, .9, .05, COOL)
def stand(B, h):
    box(-.085, .085, 0, .010, -.07, .06, B, step=.06, bev=.003); box(-.018, .018, .010, h, -.045, -.028, B, skip='y', step=.06)
@item('pc_monitor', 'Monitor', 'PC', [('Frame', '2e2a2c'), ('Screen', '2c4478')], 'small', solid=[])
def _(B, S):
    stand(B, .22); box(-.22, .22, .085, .345, -.028, .0, B, step=.06, bev=.006); flat(-.208, .208, .102, .333, .0015, S, emit=.5)
    flat(-.208, -.165, .102, .333, .0028, tone(S, .6), emit=.4); code(-.150, .060, .115, .320, .0028, 12); flat(.085, .195, .225, .320, .0028, light(S), emit=.5)
    for i, h in enumerate((.03, .055, .04, .075, .06)): flat(.090+i*.021, .105+i*.021, .118, .118+h, .0028, CODE[i], emit=.8)
    for i in range(4): flat(-.195, -.178, .300-i*.030, .317-i*.030, .0040, CODE[i], emit=.8)
    lamp(0, .21, .14, 1.5, .06, COOL)
@item('pc_wide', 'Curved Monitor', 'PC', [('Frame', '2e2a2c'), ('Sky', '8d74b8'), ('Sun', 'f0cf6a'), ('Hills', '2c4478')], 'small', solid=[])
def _(B, S, N, K):
    stand(B, .22); n = 16; W = .34; c = lambda x: .34*x*x  # 両端が手前へ曲がる
    def sheet(f0, f1, z, col, back=False, **k):
        xs = [(-1+2*i/n)*W*(1 if back else .97) for i in range(n+1)]; vs = [(x, f(x), z+c(x)) for f in (f0, f1) for x in xs]
        mesh(vs, [(i, i+1, n+2+i, n+1+i)[::-1 if back else 1] for i in range(n)], col, **k)
    lo, hi = .085, .345; sheet(lambda x: lo, lambda x: hi, -.022, B, True); xs = [(-1+2*i/n)*W for i in range(n+1)]
    sheet(lambda x: lo, lambda x: hi, 0, B)
    for y, up in ((hi, 1), (lo, 0)): mesh([(x, y, z+c(x)) for z in (-.022, 0) for x in xs], [(i, i+1, n+2+i, n+1+i)[::-1 if up else 1] for i in range(n)], B)
    for s in (-1, 1): mesh([(s*W, lo, c(W)-.022), (s*W, lo, c(W)), (s*W, hi, c(W)), (s*W, hi, c(W)-.022)], [(0, 1, 2, 3)[::-s]], B)
    a, b = .097, .334; sheet(lambda x: a, lambda x: b, .0015, S, emit=.6); sheet(lambda x: a, lambda x: a+.10, .0026, light(S), emit=.6)
    mesh([(.10+.042*math.cos(k*pi/10), .235+.042*math.sin(k*pi/10), .0040+c(.10+.042*math.cos(k*pi/10))) for k in range(20)], [tuple(range(20))], N, emit=1.)
    sheet(lambda x: a, lambda x: a+.075+.030*math.sin(x*14+1), .0052, tone(K, 1.8), emit=.4); sheet(lambda x: a, lambda x: a+.040+.022*math.sin(x*19+3), .0064, K, emit=.3)
    lamp(0, .22, .16, 1.8, .08, (.80, .68, 1))
@item('pc_tower', 'Gaming PC', 'PC', [('Case', '2e2a2c'), ('Glow', '35b8e0'), ('Parts', '4a78bd')], 'small', glow=2, tops=[[-.07, .07, -.15, .15, .365]])
def _(B, G, P):  # 右の面が開いていて、中が見える
    X, Z, y0, y1 = .085, .17, .015, .365
    for x in (-.06, .06):
        for z in (-.13, .13): box(x-.015, x+.015, 0, y0, z-.02, z+.02, INK, skip='yY')
    box(-X, X, y0, y0+.014, -Z, Z, B, step=.06); box(-X, X, y1-.014, y1, -Z, Z, B, step=.06, bev=.003); box(-X, -X+.010, y0+.014, y1-.014, -Z, Z, B, step=.06, skip='yY')
    for s in (-1, 1): box(-X+.010, X, y0+.014, y1-.014, *sorted((s*Z, s*(Z-.014))), B, step=.06, skip='yYx')
    box(-X+.010, -X+.014, .09, .335, -.135, .10, PCINK, skip='x', step=.06); box(-X+.010, X-.008, y0+.014, .082, -Z+.014, Z-.014, tone(B, 1.5), skip='xyzZ', step=.06)
    box(-X+.014, .055, .150, .185, -.135, .085, P, skip='x', step=.06, bev=.004); box(.055, .057, .164, .171, -.12, .07, G, skip='x', emit=1.2, step=9)
    for i in range(4): box(-X+.014, -.03, .225, .325, .035+i*.014, .042+i*.014, G if i % 2 else P, skip='x', step=9, emit=.9 if i % 2 else 0)
    with at(-.030, .265, -.045, ry=pi/2): box(-.045, .045, -.045, .045, -.04, -.002, INK, step=9); fan(.040, G)
    for y in (.110, .212, .314):
        with at(0, y-.004, Z+.003): fan(.046, G)
    with at(.055, y1, .12): lathe([(.008, 0), (.007, .004)], 10, G, emit=1.)
    lamp(.15, .22, .02, 1.6, .06, (.25, .75, 1)); lamp(0, .21, .26, 1.2, .06, (.25, .75, 1))
@item('pc_keyboard', 'Keyboard', 'PC', [('Case', 'f3e6cf'), ('Keys', 'eef4fa'), ('Accent', 'd9764a')], 'small', solid=[])
def _(B, K, A):
    with at(0, .004, 0, rx=.07): box(-.165, .165, -.002, .016, -.062, .062, B, step=.06, bev=.004); keys(-.155, .155, -.053, .053, .0155, 14, 5, K, A)
@item('pc_mouse', 'Mouse & Pad', 'PC', [('Mouse', 'eef4fa'), ('Pad', '4f7a6c')], 'small', solid=[])
def _(B, P):
    box(-.10, .10, 0, .004, -.08, .08, P, step=.05); box(-.094, .094, .004, .0046, -.074, .074, light(P), skip='y', step=.05)
    with at(.01, .014, .005, ry=.15):
        ball((.024, .018, .038), B, 14, 9); box(-.0035, .0035, .012, .0195, -.026, -.012, INK, step=9)
@item('pc_retro', 'Retro Computer', 'PC', [('Case', 'f3e6cf'), ('Text', 'a8e08a')], 'small', tops=[[-.12, .12, -.12, .08, .385]], solid=[[-.17, .17, -.15, .15]])
def _(B, G):
    box(-.17, .17, 0, .085, -.15, .13, B, step=.06, bev=.008); box(.03, .14, .045, .052, .130, .1315, INK, skip='z', step=9); box(.03, .14, .025, .030, .130, .1315, tone(B, .6), skip='z', step=9); box(-.14, -.12, .030, .045, .130, .134, G, skip='z', step=9, emit=.9)
    lathe([(.07, .085), (.06, .10)], 16, tone(B, .7), close=False); box(-.145, .145, .100, .385, -.13, .10, B, step=.06, bev=.014)
    box(-.118, .118, .145, .360, .10, .108, tone(B, .75), skip='z', step=.06, bev=.005); box(-.104, .104, .158, .347, .108, .111, hexc('14261f'), skip='z', step=.06, bev=.004, emit=.3)
    for i, w in enumerate((.11, .15, .07, .13, .04)): flat(-.088, -.088+w, .322-i*.028, .333-i*.028, .1125, G, emit=1.1)
    flat(-.040, -.028, .206, .224, .1125, G, emit=1.3); box(.09, .115, .118, .128, .10, .104, tone(B, .6), skip='z', step=9); lamp(0, .25, .24, 1.1, .06, (.55, 1, .60))
@item('pc_speakers', 'Speakers', 'PC', [('Case', '9a6238'), ('Cones', 'f3e6cf')], 'small', solid=[])
def _(B, K):
    for s in (-1, 1):
        with at(s*.13, 0, 0, ry=-s*.18):
            box(-.05, .05, 0, .17, -.05, .05, B, step=.05, bev=.005); box(-.044, .044, .006, .162, .05, .052, INK, skip='z', step=9)
            for y, r in ((.060, .036), (.128, .020)):
                with at(0, y, .052, rx=pi/2): lathe([(r, 0), (r, .004), (r*.85, .005), (r*.35, .001)], 18, K, close=False); ball((r*.36, .005, r*.36), INK, 10, 6)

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
@item('photos', 'Photo String', 'Wall', [('Clips', 'd9a441')], 'wall')
def _(K):
    f = lambda t: Vector((-.5+t, .09*(2*t-1)**2, .012)); tube([f(i/16) for i in range(17)], .003, hexc('6e4226'), 5)
    for i, (a, b) in enumerate((('8fb7e0', '5d8a4a'), ('e79aa8', 'f0cf6a'), ('2c4478', 'f3e6cf'), ('ee9440', '4a78bd'), ('a7c4b8', 'c9562f'))):
        p = f((i+.5)/5)
        with at(p.x, p.y, .014, rz=(-.06, .05, -.03, .07, -.05)[i]):
            box(-.055, .055, -.145, -.005, 0, .002, WHITE, skip='z'); box(-.045, .045, -.11, -.016, .002, .0026, hexc(a), skip='z'); box(-.006, .006, -.018, .008, .002, .010, K, skip='z')
            mesh([(-.045, -.11, .003), (.045, -.11, .003), (.045, -.085, .003), (.012, -.066, .003), (-.02, -.082, .003), (-.045, -.074, .003)], [tuple(range(6))], hexc(b)); mesh([(.02+.011*math.cos(q*pi/5), -.038+.011*math.sin(q*pi/5), .003) for q in range(10)], [tuple(range(10))], RICE)
@item('corkboard', 'Cork Board', 'Wall', [('Frame', WOOD), ('Cork', 'd3a56e')], 'wall')
def _(W, K):
    box(-.34, .34, -.23, .23, 0, .022, W, skip='z', step=.12, bev=.005); box(-.315, .315, -.205, .205, .022, .0226, K, skip='z', step=.06)
    for x, y, w, h, a, c in ((-.20, .09, .15, .12, .08, 'f0cf6a'), (-.02, .10, .12, .15, -.06, 'eef4fa'), (.18, .08, .17, .12, .04, '8fb7e0'), (-.18, -.09, .12, .15, -.05, 'e79aa8'), (.03, -.11, .18, .11, .05, 'f3e6cf'), (.22, -.10, .10, .13, -.09, 'a8c686')):
        with at(x, y, .0235, rz=a):
            box(-w/2, w/2, -h/2, h/2, 0, .001, hexc(c), skip='z')
            for k in range(3): box(-w*.34, w*(.34-.12*(k == 2)), h*(.10-.17*k)-.002, h*(.10-.17*k)+.002, .001, .0014, dark(hexc(c)), skip='z', step=9)
            with at(0, h*.38, .006): ball(.008, hexc('c9562f'), 7, 5)
@item('tapestry', 'Tapestry', 'Wall', [('Cloth', 'f0dfc0'), ('Pattern', 'c9562f'), ('Accent', '2f5a5e')], 'wall')
def _(A, B, K):
    tube([(-.32, .42, .02), (.32, .42, .02)], .011, hexc(WOOD), 7); tube([(-.30, .43, .02), (0, .56, .008), (.30, .43, .02)], .003, hexc('6e4226'), 4)
    nx, ny = 24, 30
    def c(i): x, y = i % nx, i//nx; u, v = abs(x-11.5), y; d = u+abs((v % 10)-4.5)*1.1; return K if v in (1, 28) else B if (3 < d < 5 or d < 1.5) else K if 7 < d < 8.2 else A
    mesh([(-.27+.54*i/nx, -.38+.80*j/ny, .014+.005*math.sin(i*.8)*(1-j/ny)) for j in range(ny+1) for i in range(nx+1)], [((a := j*(nx+1)+i), a+1, a+nx+2, a+nx+1) for j in range(ny) for i in range(nx)], c, sway=lambda v: .12*max(0, .42-v[1]))
    for i in range(13): x = -.26+.52*i/12; box(x-.005, x+.005, -.46, -.38, .012, .018, A, skip='yY', step=9)
@item('hanging_plant', 'Hanging Plant', 'Wall', [('Pot', 'f3e6cf'), ('Bracket', '4a3a30')], 'wall')
def _(P, B):
    box(-.012, .012, -.02, .14, 0, .010, B); tube([(0, .11, .008), (0, .13, .12), (0, .10, .16)], .006, B, 6)
    for a in (0, 2.1, 4.2): tube([(0, .10, .16), (.075*math.cos(a), -.10, .16+.075*math.sin(a))], .003, CREAM, 4)
    with at(0, -.20, .16): pot(.078, .10, P)
    with at(0, -.11, .19): vine(.60); bush(10, .16, .028, .35)
@item('calendar', 'Calendar', 'Wall', [('Picture', '8fb7e0'), ('Accent', 'c9562f')], 'wall')
def _(A, K):
    box(-.12, .12, -.18, .18, .001, .006, WHITE, skip='z', step=.08); box(-.12, .12, .02, .18, .006, .0064, A, skip='z', step=.08); mesh([(-.12, .02, .0068), (.12, .02, .0068), (.12, .06, .0068), (.05, .11, .0068), (-.01, .065, .0068), (-.06, .09, .0068), (-.12, .045, .0068)], [tuple(range(7))], hexc('5d8a4a')); box(-.12, .12, .172, .19, .001, .012, K, skip='z')
    for j in range(5):
        for i in range(7): x, y = -.096+.032*i, -.012-.031*j; box(x-.009, x+.009, y-.008, y+.008, .006, .0064, K if i == 0 or (i, j) == (4, 2) else tone(INK, 3), skip='z', step=9)

# ══ 窓。壁の面が z=0 で、z が負の側が外。穴の縁から外は形を保って伸びる
T = .10
def casing(w, h, FR, TR, sill=True):
    for x0, x1, y0, y1 in ((-w-.05, -w+.02, -h-.05, h+.05), (w-.02, w+.05, -h-.05, h+.05), (-w, w, -h-.05, -h+.02), (-w, w, h-.02, h+.05)): box(x0, x1, y0, y1, -T, .03, FR, step=.2)
    if sill: box(-w-.1, w+.1, -h-.075, -h-.04, -.02, .09, TR, bev=.006)
def bars(w, h, FR, xs, ys):
    for x in xs: box(x-.018, x+.018, -h, h, -.06, -.03, FR, step=.2)
    for y in ys: box(-w, w, y-.014, y+.014, -.06, -.035, FR, step=.2)
def drapes(w, h, TR, CUR, long=1.42):
    tube([(-w-.24, h+.14, .09), (w+.24, h+.14, .09)], .012, TR, 8)
    for s in (-1, 1):
        with at(s*(w+.26), h+.14, .09): ball(.025, TR, 8, 5)
        with at(s*(w+.09), h+.13, .09): curtain(.30, long, .022, CUR)
def lip(o, z0, z1, FR):  # 開口の内側の縁。o は左まわり
    n = len(o); mesh([(x, y, z) for z in (z0, z1) for x, y in o], [(i, n+i, n+(i+1) % n, (i+1) % n) for i in range(n)], FR, smooth=True)
WIN = [('Frame', 'f7ead2'), ('Sill', 'c08a55')]
@item('window', 'Curtain Window', 'Windows', WIN+[('Curtains', 'e9b27a')], 'wall', hole=[.57, .725])
def _(F_, S, K): casing(.57, .725, F_, S); bars(.57, .725, F_, (0,), (-.245, .235)); drapes(.57, .725, S, K)
@item('window_plain', 'Plain Window', 'Windows', WIN, 'wall', hole=[.45, .55])
def _(F_, S): casing(.45, .55, F_, S); bars(.45, .55, F_, (0,), (0,))
@item('window_wide', 'Cafe Window', 'Windows', WIN+[('Awning', 'd9764a')], 'wall', hole=[.95, .50])
def _(F_, S, K):
    casing(.95, .50, F_, S); bars(.95, .50, F_, (-.32, .32), ()); n = 48; w = 1.02; tube([(-w-.05, .575, .05), (w+.05, .575, .05)], .011, S, 8)
    y = lambda i, t: .575-.20*t-(.035*abs(math.sin(i/n*pi*12)) if t == 1 else 0); mesh([(-w+2*w*i/n, y(i, t), .055+.045*t+.010*math.sin(i/n*pi*24)*t) for t in (0, .5, 1) for i in range(n+1)], [((a := j*(n+1)+i), a+n+1, a+n+2, a+1) for j in range(2) for i in range(n)], lambda f: K if (f % n)//4 % 2 else CREAM, smooth=True, sway=lambda v: .25*max(0, .575-v[1]))
@item('window_tall', 'Tall Window', 'Windows', WIN+[('Curtains', '8d74b8')], 'wall', hole=[.45, 1.12])
def _(F_, S, K): casing(.45, 1.12, F_, S); bars(.45, 1.12, F_, (0,), (-.56, 0, .56)); drapes(.45, 1.12, S, K, 2.36)
@item('window_arch', 'Arched Window', 'Windows', WIN, 'wall', hole=[.50, .80])
def _(F_, S):
    w, h, n = .50, .80, 24; casing(w, h, F_, S); r = w-.03; cy = h-w; arc = [(r*math.cos(i*pi/n), cy+r*math.sin(i*pi/n)) for i in range(n+1)]
    mesh([p for x, y in arc for p in ((x, y, .012), (x, h, .012))], [(2*i, 2*i+1, 2*i+3, 2*i+2) for i in range(n)], F_); m = n+1; mesh([(x, y, z) for z in (-.09, .012) for x, y in arc], [(i, m+i, m+i+1, i+1) for i in range(n)], F_, smooth=True)
    tube([(x, y, .014) for x, y in arc], .016, S, 8); box(-.018, .018, -h, cy, -.06, -.03, F_, step=.2); bars(w, h, F_, (), (-.26,)); box(-w, w, cy-.014, cy+.014, -.06, -.035, F_, step=.2)
    for a in (pi/4, pi/2, 3*pi/4): tube([(0, cy, -.047), (r*math.cos(a), cy+r*math.sin(a), -.047)], .013, F_, 6)
@item('window_round', 'Round Window', 'Windows', WIN, 'wall', hole=[.42, .42])
def _(F_, S):
    w, n = .42, 40; r = w-.03; casing(w, w, F_, S, False); o = [(math.cos(2*pi*i/n), math.sin(2*pi*i/n)) for i in range(n)]
    mesh([p for x, y in o for p in ((r*x, r*y, .012), (w*x/max(abs(x), abs(y)), w*y/max(abs(x), abs(y)), .012))], [(2*i, 2*i+1, 2*((i+1) % n)+1, 2*((i+1) % n)) for i in range(n)], F_); lip([(r*x, r*y) for x, y in o], -.09, .012, F_)
    tube([(r*math.cos(2*pi*i/n), r*math.sin(2*pi*i/n), .016) for i in range(n+1)], .022, S, 8); bars(r, r, F_, (0,), (0,))
@item('window_blind', 'Blinds Window', 'Windows', WIN+[('Blinds', 'cfe2f5')], 'wall', hole=[.60, .60])
def _(F_, S, K):
    casing(.60, .60, F_, S); bars(.60, .60, F_, (0,), ()); box(-.57, .57, .535, .58, -.02, .025, K, step=.2)
    for i in range(15):
        with at(0, .515-.040*i, .004, rx=.65): box(-.565, .565, -.0015, .0015, -.019, .019, K, step=.16)
    box(-.565, .565, -.090, -.072, -.012, .018, K, step=.2)
    for x in (-.38, .38): tube([(x, .54, .024), (x, -.08, .022)], .002, WHITE, 4)
    tube([(.52, .54, .034), (.52, -.22, .034)], .0025, WHITE, 4)
@item('window_shoji', 'Shoji Window', 'Windows', [('Frame', '6e4226'), ('Paper', 'fff6e2')], 'wall', hole=[.62, .60])
def _(F_, P):
    casing(.62, .60, F_, F_, False)
    for x0, x1, z in ((-.60, .02, -.035), (.30, .60, -.065)):
        grid((x0, -.58, z), (x1-x0, 0, 0), (0, 1.16, 0), 6, 10, P, emit=.06); grid((x1, -.58, z-.004), (x0-x1, 0, 0), (0, 1.16, 0), 6, 10, P, emit=.06)
        for x in (x0, x1): box(x-.016, x+.016, -.58, .58, z-.012, z+.014, F_, step=.2)
        k = 4 if x1-x0 > .4 else 2
        for i in range(1, k): x = x0+(x1-x0)*i/k; box(x-.005, x+.005, -.58, .58, z, z+.008, F_, skip='z', step=.2)
        for i in range(1, 6): y = -.58+1.16*i/6; box(x0, x1, y-.005, y+.005, z, z+.008, F_, skip='z', step=.2)
@item('window_flower', 'Flower Window', 'Windows', WIN+[('Box', 'c9673a'), ('Flowers', 'e79aa8')], 'wall', hole=[.40, .45])
def _(F_, S, B, K):
    casing(.40, .45, F_, S); bars(.40, .45, F_, (0,), (.10,)); box(-.42, .42, -.60, -.47, .025, .17, B, step=.08, bev=.008); box(-.40, .40, -.472, -.469, .04, .155, hexc('4a3226'), skip='yxXzZ', step=.1)
    for i in range(9):
        x = -.35+.0875*i; h = .10+.03*(i*3 % 4)
        with at(x, -.47, .10): bush(4, .09, .018, .4)
        with at(x+R.uniform(-.02, .02), -.47+h, .10+R.uniform(-.03, .03)):
            for k in range(5):
                with at(.018*math.cos(k*2*pi/5), .018*math.sin(k*2*pi/5), 0): ball((.014, .014, .008), (K, WHITE, light(K))[i % 3], 6, 4)
            with at(0, 0, .007): ball(.009, YEL, 6, 4)

# ══ 和室
def poly(pts, col, **k): mesh(pts, [tuple(range(len(pts)))], col, **k)
def oval(x, y, z, rx, ry, col, n=16, a=0, **k): c, s = math.cos(a), math.sin(a); poly([(x+rx*math.cos(t)*c-ry*math.sin(t)*s, y+rx*math.cos(t)*s+ry*math.sin(t)*c, z) for t in [2*pi*i/n for i in range(n)]], col, **k)
MATCHA, IRON, LACQ, ASH = hexc('8fae4a'), hexc('2b2a2c'), hexc('1e1a1a'), hexc('b8b0a4')
def zabuton(w, d, h, K):
    with at(0, h*.55, 0, rx=-pi/2): cushion(w, d, h, K)
    for s in (-1, 1):
        for t in (-1, 1): tube([(s*w*.43, h*.45, t*d*.43), (s*w*.47, h*.30, t*d*.47), (s*w*.50, .008, t*d*.50)], .005, light(K), 4)
@item('zabuton', 'Zabuton', 'Washitsu', [('Color', '7a3b4e')], 'small', solid=[])
def _(K): zabuton(.50, .50, .10, K)
@item('futon', 'Futon', 'Washitsu', [('Duvet', '5c6f9a'), ('Pattern', 'eef4fa'), ('Mattress', 'f3e6cf')], solid=[[-.46, .46, -1.0, 1.02]], use=dict(BED['use'], y=-.23, hop=.16))
def _(D, P, S):
    box(-.47, .47, 0, .125, -1.0, 1.0, S, skip='y', step=.06, bev=.035)
    with at(0, .17, -.78, rx=-pi/2+.12): cushion(.50, .30, .15, WHITE)
    nu, nv = 32, 36; X, Z0, Z1 = .58, -.34, 1.16; vs = []
    for j in range(nv+1):
        for i in range(nu+1):
            x = -X+2*X*i/nu; z = Z0+(Z1-Z0)*j/nv; s = -1 if x < 0 else 1; a, b = max(0, abs(x)-.48), max(0, z-1.01); m = min(abs(x), .48); q = min(z, 1.01)
            y = .165+.006*math.sin(x*17+z*6)+.006*math.sin(z*19-x*9)+.115*math.exp(-abs(m/.36)**5)*(1 if q < .30 else math.exp(-((q-.30)/.22)**2))*min(1, (q-Z0)/.10+.35); vs.append((x-s*a*.45, max(.014, y-1.2*(a+b)), z-b*.45))
    def c(f): i, j = f % nu, f//nu; return WHITE if j < 4 else P if ((i % 8)-3.5)**2+((j % 8)-3.5)**2 < 5 else D
    mesh(vs, [((a := j*(nu+1)+i), a+nu+1, a+nu+2, a+1) for j in range(nv) for i in range(nu)], c, smooth=True); tube([(v[0], v[1]-.010, v[2]) for v in vs[:nu+1]], .020, WHITE, 8)
LOWUSE = dict(kind='desk', seat=[0, -.47], y=-.18, hop=.20, lean=0, exits=[[s*.80, z] for z in (-.35, -.20, -.5, -.05) for s in (-1, 1)])
@item('chabudai', 'Chabudai', 'Washitsu', [('Wood', '8a4f2c'), ('Cushion', '4f7a6c')], solid=[[-.42, .42, -.70, .50]], tops=[[-.28, .28, -.16, .38, .325]], use=dict(LOWUSE, desk=[-.28, .28, -.20, .40, .325]))
def _(W, K):
    with at(0, 0, .11):
        lathe([(0, .283), (.36, .283), (.395, .292), (.40, .310), (.39, .325), (.26, .325), (.13, .325), (0, .325)], 36, W, close=False); lathe([(.30, .235), (.30, .284)], 28, dark(W), close=False)
        for a in range(4): c, s = math.cos(a*pi/2+.78), math.sin(a*pi/2+.78); tube([(.27*c, .28, .27*s), (.28*c, .12, .28*s), (.27*c, 0, .27*s)], lambda t: .026-.008*t, dark(W), 8)
    with at(0, 0, -.47): zabuton(.52, .50, .15, K)
@item('zaisu', 'Zaisu Chair', 'Washitsu', [('Wood', '8a4f2c'), ('Cushion', 'b5566a')], solid=[[-.25, .25, -.30, .28]], use=dict(kind='soft', seat=[0, .06], y=-.19, hop=.18, lean=.22, exits=[[0, .66], [.45, .56], [-.45, .56], [0, .78]]))
def _(W, K):
    box(-.25, .25, 0, .022, -.26, .26, W, step=.08, bev=.006)
    with at(0, .018, 0): zabuton(.46, .48, .13, K)
    with at(0, .01, -.25, rx=-.24):
        for s in (-1, 1): box(s*.225-.018, s*.225+.018, 0, .56, -.014, .014, W, step=.12)
        box(-.25, .25, .52, .60, -.016, .016, W, step=.08, bev=.008)
        for i in range(5): x = -.15+.075*i; box(x-.010, x+.010, .02, .53, -.007, .007, W, skip='yY', step=.12)
        with at(0, .31, .045): cushion(.38, .34, .07, K)
@item('irori', 'Irori Hearth', 'Washitsu', [('Wood', '5a3a26'), ('Embers', 'ff7a2a')], solid=[[-.46, .46, -.46, .46]], steam=[[.05, .46, .0, 1.5]])
def _(W, G):
    for s in (-1, 1): box(-.46, .46, 0, .085, *sorted((s*.46, s*.33)), W, step=.08, bev=.008); box(*sorted((s*.46, s*.33)), 0, .084, -.33, .33, W, step=.08)
    n = 12; mesh([(-.33+.66*i/n, .035+.018*math.exp(-((i-6)**2+(j-6)**2)/9)+.004*math.sin(i*2+j*3), .33-.66*j/n) for j in range(n+1) for i in range(n+1)], [((a := j*(n+1)+i), a+1, a+n+2, a+n+1) for j in range(n) for i in range(n)], ASH, smooth=True)
    for i in range(7):
        a = i*.9; r = .035+.012*(i % 3)
        with at(r*math.cos(a), .065, r*math.sin(a), ry=a, rx=.3): ball((.030, .018, .020), G if i % 2 else hexc('3a2a26'), 7, 5, emit=1.2 if i % 2 else 0)
    for i in range(3): a = i*2*pi/3+.3; tube([(.13*math.cos(a), .04, .13*math.sin(a)), (.12*math.cos(a), .16, .12*math.sin(a))], .008, IRON, 6)
    tube([(.12*math.cos(i*pi/10), .16, .12*math.sin(i*pi/10)) for i in range(21)], .008, IRON, 6)
    with at(0, .165, 0):  # 鉄瓶
        lathe([(.07, 0), (.125, .04), (.135, .085), (.11, .135), (.06, .155)], 24, IRON, close=False); lathe([(.062, .153), (.055, .165), (0, .170)], 18, tone(IRON, 1.6), close=False)
        with at(0, .180, 0): ball(.013, GOLD, 8, 5)
        tube([(.11, .09, 0), (.155, .115, 0), (.175, .155, 0)], lambda t: .020-.009*t, IRON, 8); tube([(.10*math.cos(a), .13+.13*math.sin(a), 0) for a in [i*pi/12 for i in range(13)]], .007, IRON, 6)
    for x, a in ((-.24, .5), (.24, -.4)):  # 串の団子
        tube([(x, .04, .14), (x*.80, .24, .10)], .004, hexc('d8b48a'), 4)
        for t, c in ((.45, 'e79aa8'), (.65, 'fffaf0'), (.85, 'a8c686')):
            with at(x+(x*.80-x)*t, .04+.20*t, .14-.04*t): ball(.024, hexc(c), 9, 6)
    lamp(0, .14, .17, 4.5, .06, (1, .46, .18))
@item('tokonoma', 'Tokonoma Alcove', 'Washitsu', [('Post', '6e4226'), ('Sill', '2b1d1a'), ('Floor', 'b98a5e')], solid=[[-.72, .72, -.22, .22]], tops=[[-.60, .60, -.18, .15, .17]])
def _(P, S, F_):
    box(-.68, .68, 0, .165, -.22, .16, F_, skip='y', step=.08); box(-.68, .68, .165, .170, -.22, .16, F_, skip='y', step=.07); box(-.68, .68, 0, .178, .16, .22, S, skip='z', step=.08, bev=.012)
    for s, r in ((-1, .050), (1, .042)):  # 床柱は丸太
        with at(s*.69, 0, .17): lathe([(r*(1+.06*math.sin(y*9+s)), y) for y in [2.42*i/12 for i in range(13)]], 14, P)
    box(-.68, .68, 2.04, 2.12, .13, .20, P, step=.1, bev=.006); box(-.68, .68, 2.12, 2.42, .145, .185, hexc('e6d9bc'), step=.1); box(-.74, .74, 2.40, 2.45, -.22, .22, P, step=.1, bev=.006)
@item('tansu', 'Tansu Chest', 'Washitsu', [('Wood', '7a3f24'), ('Iron', '2b2a2c')], solid=[[-.43, .43, -.20, .20]], tops=[[-.42, .42, -.16, .16, .82]], use=dict(kind='counter', exits=shelfstands((0, .2, -.2), .56)))
def _(W, K):
    box(-.44, .44, .03, .80, -.20, .18, W, skip='y', step=.08, bev=.006); box(-.46, .46, .80, .82, -.21, .19, W, step=.07, bev=.005); box(-.42, .42, 0, .03, -.18, .16, K, skip='yY')
    def drawer(x0, x1, y0, y1):
        box(x0, x1, y0, y1, .18, .192, tone(W, 1.2), skip='z', step=.08, bev=.004); c = (x0+x1)/2; y = (y0+y1)/2
        for x, s in ((x0, 1), (x1, -1)):
            for v, t in ((y0, 1), (y1, -1)): box(*sorted((x, x+s*.045)), *sorted((v, v+t*.045)), .192, .196, K, skip='z', step=9)
        oval(c, y+.01, .1935, .042, .030, K); tube([(c-.035, y+.015, .196), (c-.03, y-.018, .212), (c+.03, y-.018, .212), (c+.035, y+.015, .196)], .005, K, 6)
    for y0, y1 in ((.05, .28), (.295, .525)): drawer(-.425, .425, y0, y1)
    drawer(-.425, .02, .54, .785); drawer(.035, .425, .54, .655); drawer(.035, .425, .67, .785)
@item('byobu', 'Gold Byobu', 'Washitsu', [('Gold', 'e0b65c'), ('Frame', '2b1d1a'), ('Pine', '4f7a4a')], solid=[[-.86, .86, -.11, .11]])
def _(G, W, P):
    u = .42; a = .34; x = -2*u*math.cos(a)
    for i in range(4):
        s = -1 if i % 2 else 1
        with at(x+u*math.cos(a)/2, 0, 0, ry=s*a):
            box(-u/2+.014, u/2-.014, .03, 1.15, -.006, .006, G, skip='xXyY', step=.08)
            for q in (-1, 1): box(q*u/2-.014 if q > 0 else -u/2, u/2 if q > 0 else -u/2+.014, 0, 1.17, -.011, .011, W, step=.14)
            for y in (.015, 1.16): box(-u/2+.014, u/2-.014, y-.012, y+.012, -.010, .010, W, skip='xX', step=.12)
            box(-.196, .196, .05, .30, .0062, .0066, tone(P, .8+.1*i), skip='z', step=.08) if i in (0, 3) else None
            tube([(-u/2+.02, .62+.10*i, .010), (-.05, .70+.06*i, .010), (.06, .66+.09*i, .010), (u/2-.02, .72+.08*i, .010)], .010-.0015*i, hexc('6e4226'), 5)
            for k in range(3): oval(-.11+.11*k, .74+.07*i+.05*(k % 2), .0125+.0006*k, .088, .036, tone(P, 1+.16*(k-1)), 14)
            if i == 2: oval(.04, .99, .0070, .075, .075, hexc('c9402f'), 22)
        x += u*math.cos(a)
@item('fusuma', 'Fusuma Doors', 'Washitsu', [('Paper', 'f3e9d2'), ('Frame', '3a2620'), ('Hills', '8fa8b0'), ('Mist', 'e0b65c')], solid=[[-.92, .92, -.04, .04]])
def _(P, W, A, G):
    for s in (-1, 1):
        x0, x1 = sorted((s*.90, -s*.012)); z = .012*s
        with at(0, 0, z):
            box(x0+.02, x1-.02, .03, 1.93, -.009, .009, P, skip='xXyY', step=.10)
            for x in (x0, x1-.022): box(x, x+.022, .01, 1.95, -.012, .012, W, step=.16)
            for y in (.01, 1.928): box(x0+.022, x1-.022, y, y+.022, -.012, .012, W, skip='xX', step=.16)
            n = 16; w = x1-x0-.05; f = lambda x, k: .40+.16*k+(.13+.05*k)*math.sin(x*(3.1+k)+k*2)+.06*math.sin(x*9+k)
            for d in (1, -1):
                for k in (2, 1, 0):
                    q = .0094+.0005*(3-k); vs = [(x0+.025+w*i/n, y, d*q) for i in range(n+1) for y in (.04, f(x0+w*i/n, k))]; mesh(vs, [(2*i, 2*i+2, 2*i+3, 2*i+1)[::d] for i in range(n)], tone(A, 1.45-.28*(2-k)))
                for cx, cy, r in ((.3*w, .98, .17), (.68*w, 1.24, .20), (.45*w, .62, .22)): poly([(x0+.025+cx+r*math.cos(t), cy+.022*math.sin(t), d*.0114) for t in [2*pi*i/16 for i in range(16)]][::d], G)
                with at(s*.06, .92, d*.0125): poly([(.030*math.cos(t), .030*math.sin(t), 0) for t in [2*pi*i/16 for i in range(16)]][::d], W)
    box(-.92, .92, 1.95, 2.0, -.035, .035, W, step=.14); box(-.92, .92, 0, .012, -.035, .035, W, step=.14)
@item('andon', 'Andon Lamp', 'Washitsu', [('Paper', 'ffe6c0'), ('Frame', '3a2620')], 'small', glow=1, solid=[[-.13, .13, -.13, .13]])
def _(P, W):
    box(-.15, .15, 0, .025, -.15, .15, W, step=.08, bev=.005); box(-.115, .115, .11, .55, -.115, .115, P, skip='yY', step=.05, emit=.85)
    for x in (-1, 1):
        for z in (-1, 1): box(x*.122-.009, x*.122+.009, .025, .60, z*.122-.009, z*.122+.009, W, skip='y', step=.16)
    for y in (.11, .33, .55):
        for s in (-1, 1): box(-.113, .113, y-.006, y+.006, *sorted((s*.116, s*.126)), W, step=.12); box(*sorted((s*.116, s*.126)), y-.006, y+.006, -.113, .113, W, step=.12)
    lamp(0, .33, 0, 7.5, .08, (1, .68, .38))
@item('matcha', 'Matcha Set', 'Washitsu', [('Bowl', '5a4a44'), ('Caddy', '8a2f2a'), ('Tray', '3a2620')], 'small', solid=[], steam=[[-.06, .09, .01, .8]])
def _(B, N, T):
    box(-.18, .18, 0, .010, -.12, .12, T, step=.06, bev=.003)
    for s in (-1, 1): box(-.18, .18, .010, .022, *sorted((s*.12, s*.112)), T, step=.1); box(*sorted((s*.18, s*.172)), .010, .022, -.112, .112, T, step=.1)
    with at(-.06, .010, .01): lathe([(.026, 0), (.028, .008), (.050, .022), (.058, .060), (.052, .060), (.047, .040)], 20, lambda j: light(B) if j == 3 else B, close=False); disc(.050, .044, MATCHA)
    with at(.075, .010, -.045): lathe([(.028, 0), (.034, .012), (.034, .036)], 18, N, close=False); lathe([(.0345, .036), (.0345, .050), (.022, .062), (0, .064)], 18, N, close=False)
    with at(.085, .010, .055):  # 茶筅
        lathe([(.014, .0), (.014, .035)], 10, hexc('d8c08a'), close=False); [tube([(.011*math.cos(a), .035, .011*math.sin(a)), (.024*math.cos(a), .060, .024*math.sin(a)), (.016*math.cos(a), .080, .016*math.sin(a))], .0022, hexc('e8d5a0'), 4) for a in [i*pi/6 for i in range(12)]]
@item('kyusu', 'Green Tea Set', 'Washitsu', [('Pot', '8a4632'), ('Cups', '4f7a8a')], 'small', solid=[], steam=[[.11, .08, .03, .7]])
def _(P, K):
    lathe([(0, .004), (.17, .004), (.18, .018), (.173, .018), (.165, .009), (0, .009)], 30, hexc('5a3420'), close=False)
    with at(-.05, .010, -.02):
        lathe([(.035, 0), (.062, .025), (.064, .052), (.045, .078), (.032, .082)], 20, P, close=False); lathe([(.034, .081), (.026, .090), (0, .093)], 16, P, close=False)
        with at(0, .099, 0): ball(.009, P, 8, 5)
        tube([(-.05, .045, .02), (-.075, .060, .03), (-.088, .082, .036)], lambda t: .013-.005*t, P, 7); tube([(.03, .050, .05), (.055, .066, .095), (.065, .074, .118)], .010, P, 8)
    for x, z in ((.11, .03), (.045, .105)):
        with at(x, .010, z): lathe([(.020, 0), (.027, .012), (.028, .058), (.024, .058), (.023, .046)], 14, lambda j: WHITE if j == 1 else K, close=False); disc(.0235, .047, hexc('b5b860'), 14)
@item('dango', 'Dango & Mochi', 'Washitsu', [('Plate', '3c4f73')], 'small', solid=[])
def _(K):
    lathe([(.05, 0), (.06, .008), (.125, .018), (.13, .024), (.12, .022), (0, .014)], 26, K, close=False)
    for i, z in enumerate((-.045, -.005)):
        tube([(-.10, .036, z), (.105, .036, z)], .003, hexc('d8b48a'), 4)
        for x, c in ((-.055, 'e79aa8'), (-.010, 'fffaf0'), (.035, 'a8c686')):
            with at(x, .036, z): ball((.022, .020, .020), hexc(c), 10, 7)
    for x, c in ((-.05, 'f0c8d0'), (.035, 'fffaf0')):
        with at(x, .032, .055): ball((.034, .024, .030), hexc(c), 12, 8)
    with at(-.05, .055, .055): leaf(.035, .012, .5, LEAF[0], 0)
@item('ikebana', 'Ikebana', 'Washitsu', [('Dish', '2c3a4a'), ('Blossom', 'f0b4c0')], 'small', solid=[])
def _(K, A):
    lathe([(.06, 0), (.07, .008), (.125, .024), (.13, .040), (.122, .040), (.115, .026)], 26, K, close=False); disc(.117, .028, hexc('5f8a9a'), 26)
    for pts, r in (([(-.02, .03, 0), (-.05, .16, .01), (.02, .30, -.01), (-.03, .46, .02)], .006), ([(-.03, .10, .005), (.06, .20, .02), (.15, .25, .03)], .0045), ([(.0, .28, 0), (-.10, .36, .02), (-.17, .38, .01)], .004)):
        tube(pts, lambda t: r*(1-.5*t), hexc('5a3f30'), 5)
        for i in range(5):
            t = .35+.16*i; k = min(len(pts)-2, int(t*(len(pts)-1))); f = min(1, t*(len(pts)-1)-k); p = [pts[k][q]+(pts[k+1][q]-pts[k][q])*f for q in range(3)]
            with at(p[0]+R.uniform(-.014, .014), p[1]+.008, p[2]+.012):
                for q in range(5):
                    with at(.010*math.cos(q*2*pi/5), .010*math.sin(q*2*pi/5), 0): ball((.0085, .0085, .005), vary(A, .1), 6, 4)
                with at(0, 0, .005): ball(.004, YEL, 5, 4)
    with at(.01, .03, .01): bush(5, .11, .016, .2)
@item('bonsai', 'Bonsai', 'Washitsu', [('Pot', '3c5a6a'), ('Leaves', '4f7a4a')], 'small', solid=[[-.13, .13, -.09, .09]])
def _(P, G):
    for x in (-.09, .09): box(x-.02, x+.02, 0, .012, -.05, .05, P)
    box(-.13, .13, .012, .062, -.08, .08, P, step=.06, bev=.008); box(-.12, .12, .062, .068, -.07, .07, hexc('4f6a3a'), skip='y', step=.05)
    tube([(-.03, .06, 0), (-.055, .11, .01), (.0, .17, .0), (.045, .22, -.01), (.02, .29, 0)], lambda t: .022-.014*t, hexc('6a4a34'), 8); tube([(-.03, .135, .005), (-.10, .175, .02)], .008, hexc('6a4a34'), 6); tube([(.03, .20, 0), (.11, .215, .02)], .007, hexc('6a4a34'), 6)
    for x, y, z, r in ((-.115, .195, .02, .065), (.125, .235, .02, .058), (.02, .315, 0, .085), (-.03, .25, -.03, .055)):
        for k in range(4):
            a = k*pi/2+x*20
            with at(x+r*.42*math.cos(a), y+.006*(k % 2), z+r*.35*math.sin(a)): ball((r*.66, r*.36, r*.58), vary(G, .14), 9, 6, sway=lambda v: .06)
@item('daruma', 'Daruma', 'Washitsu', [('Color', 'c9402f')], 'small', solid=[])
def _(K):
    lathe([(.040, 0), (.070, .018), (.082, .060), (.076, .105), (.048, .142), (0, .156)], 22, K, close=False)
    with at(0, .092, .050):
        ball((.048, .040, .030), hexc('f3dcc0'), 14, 8)
        for s in (-1, 1): oval(s*.019, .006, .0295, .012, .012, WHITE, 12); oval(s*.019, .006, .0305, .005, .005, INK, 8); tube([(s*.006, .020, .028), (s*.020, .027, .027), (s*.036, .020, .022)], .004, INK, 5)
        tube([(-.012, -.016, .029), (0, -.019, .030), (.012, -.016, .029)], .0022, INK, 4)
    for s in (-1, 1): tube([(s*.030, .045, .077), (s*.045, .030, .068), (s*.030, .018, .066)], .003, GOLD, 5)
    box(-.006, .006, .020, .050, .078, .081, GOLD, skip='z')
@item('kakejiku', 'Hanging Scroll', 'Washitsu', [('Cloth', '4f6a7a'), ('Paper', 'f6eeda'), ('Ink', '3a3a3e')], 'wall')
def _(K, P, I):
    box(-.20, .20, -.56, .56, .003, .008, K, skip='z', step=.10); box(-.155, .155, -.36, .36, .008, .0088, P, skip='z', step=.08)
    for y in (.375, -.375): box(-.17, .17, y-.010, y+.010, .008, .0090, GOLD, skip='z')
    for y, r in ((.57, .010), (-.57, .016)):
        tube([(-.235, y, .016), (.235, y, .016)], r, hexc('3a2620'), 8)
    tube([(-.15, .575, .014), (0, .66, .006), (.15, .575, .014)], .003, hexc('b98a5e'), 4)
    oval(.055, .20, .0094, .055, .055, hexc('c9402f'), 24)
    for x, h, w in ((-.085, .62, .013), (-.030, .46, .009)):  # 竹
        for k in range(5): y = -.34+h*k/5; box(x-w, x+w, y+.004, y+h/5-.004, .0092, .0098, tone(I, 1+.25*k), skip='z', step=9)
    for x, y, a, l in ((-.03, .14, -.5, .085), (.01, .08, -.9, .09), (-.07, .24, .2, .08), (.02, -.04, -.6, .08), (.05, -.10, -1.0, .075), (-.10, .05, 3.7, .06)): oval(x+l*.5*math.cos(a), y+l*.5*math.sin(a), .0102, l*.55, .011, I, 12, a)
    box(.105, .130, -.32, -.27, .0092, .0098, hexc('c9402f'), skip='z')
@item('furin', 'Wind Chime', 'Washitsu', [('Glass', '9fd0dc'), ('Paper', 'f3e6cf'), ('Fish', 'd9484a')], 'wall')
def _(G, P, A):
    tube([(0, .16, 0), (0, .17, .07), (0, .15, .11)], .005, IRON, 6); tube([(0, .15, .11), (0, .10, .11)], .002, CREAM, 4)
    with at(0, .02, .11):
        lathe([(.046, .0), (.060, .020), (.062, .045), (.045, .078), (.012, .090), (0, .090)], 20, lambda j: light(G) if j == 1 else G, close=False, sway=lambda v: .15)
        oval(-.005, .038, .0630, .016, .009, A, 10); poly([(.008, .038, .0630), (.024, .050, .0620), (.024, .026, .0620)], A)
    sw = lambda v: max(0., .05-v[1])*1.6
    tube([(0, .03, .11), (0, -.06, .11)], .0016, CREAM, 4, sway=sw); box(-.024, .024, -.22, -.06, .1095, .1105, P, step=.05, sway=sw); box(-.024, .024, -.20, -.185, .1106, .111, A, skip='z', sway=sw)
@item('tatami_mat', 'Tatami Mat', 'Washitsu', [('Straw', 'b5b878'), ('Edging', '2f5a4e')], **FLOOR)
def _(S, E):
    w, d, n = 1.7, .85, 22; box(-w/2, w/2, 0, .024, -d/2, d/2, tone(S, .8), skip='yY')
    for s in (-1, 1): z = s*(d/2-.02); grid((-w/2, .0242, z+.02), (w, 0, 0), (0, 0, -.04), 20, 1, E)
    for k in range(n): u = (d-.08)/n; grid((-w/2, .024, d/2-.04-k*u), (w, 0, 0), (0, 0, -u), 20, 1, tone(S, 1.04 if k % 2 else .96))
@item('shoji_doors', 'Shoji Doors', 'Washitsu', [('Frame', '6e4226'), ('Paper', 'fff6e2')], 'wall', hole=[.85, .95])
def _(F_, P):
    casing(.85, .95, F_, F_, False)
    for x0, x1, z in ((-.83, -.30, -.035), (-.46, .06, -.065), (.34, .83, -.035)):
        b = -.60; box(x0, x1, -.93, b, z-.004, z+.004, tone(F_, 1.35), skip='xXyY', step=.12)
        cw, ch = (x1-x0)/4, (.93-b)/8  # 紙は格子の枠ごとに張る (桟の影が頂点に乗って、むらにならないように)
        for i in range(4):
            for j in range(8): grid((x0+cw*i+.022, b+ch*j+.022, z+.001), (cw-.044, 0, 0), (0, ch-.044, 0), 1, 1, P, emit=.10)
        grid((x0, b, z), (x1-x0, 0, 0), (0, .93-b, 0), 4, 8, P, emit=.10); grid((x1, b, z-.004), (x0-x1, 0, 0), (0, .93-b, 0), 8, 16, P, emit=.10)
        for x in (x0, x1): box(x-.017, x+.017, -.93, .93, z-.012, z+.014, F_, step=.2)
        for y in (-.915, b, .915): box(x0, x1, y-.016, y+.016, z-.010, z+.012, F_, skip='xX', step=.2)
        for i in range(1, 4): x = x0+(x1-x0)*i/4; box(x-.005, x+.005, b, .93, z, z+.008, F_, skip='zyY', step=.2)
        for i in range(1, 8): y = b+(.93-b)*i/8; box(x0, x1, y-.005, y+.005, z, z+.008, F_, skip='zxX', step=.2)

# ══ イギリスの貴族の部屋
MAHO, GILT, IVORY, TEA = '6e3424', hexc('d9a441'), hexc('f6eee0'), hexc('a8602c')
def teacup(K, G=GILT, full=True):
    lathe([(.030, 0), (.034, .004), (.062, .012), (.064, .015), (.058, .014), (0, .008)], 22, lambda j: G if j == 2 else K, close=False)
    with at(0, .009, 0):
        lathe([(.016, 0), (.018, .006), (.032, .020), (.038, .044), (.0385, .048), (.035, .047), (.031, .030)], 20, lambda j: G if j == 3 else K, close=False); tube([(.035, .040, 0), (.056, .042, 0), (.054, .022, 0), (.031, .018, 0)], .0035, G, 6)
        if full: disc(.0335, .039, TEA, 18)
def teapot(K, G, k=1):
    with at(k=k):
        lathe([(.040, 0), (.036, .008), (.062, .026), (.078, .058), (.066, .092), (.040, .106)], 24, K, close=False); lathe([(.042, .105), (.038, .112), (.020, .124), (0, .128)], 20, K, close=False); lathe([(.079, .054), (.080, .058), (.079, .062)], 24, G, close=False); lathe([(.043, .103), (.045, .107), (.042, .111)], 20, G, close=False)
        with at(0, .136, 0): ball(.010, G, 8, 6)
        tube([(.064, .040, 0), (.098, .054, 0), (.108, .088, 0), (.130, .108, 0)], lambda t: .015-.008*t, K, 8); tube([(-.060, .088, 0), (-.100, .098, 0), (-.118, .066, 0), (-.100, .036, 0), (-.068, .034, 0)], .0065, G, 7)
def rose(r, A, x, y, z):
    with at(x, y, z):
        ball((r, r*.85, r), A, 10, 7)
        for k in range(5):
            with at(r*.62*math.cos(k*1.257), -r*.10, r*.62*math.sin(k*1.257)): ball((r*.55, r*.62, r*.55), vary(A, .16), 7, 5)
        with at(0, r*.70, 0): ball((r*.45, r*.30, r*.45), dark(A), 7, 4)
@item('tea_service', 'Silver Tea Service', 'Manor', [('Silver', 'c8ced8'), ('China', 'f6eee0'), ('Trim', '4a78bd')], 'small', steam=[[.145, .08, .055, .8]], solid=[[-.22, .22, -.15, .15]])
def _(S, K, T):
    n = 36; e = [(math.cos(2*pi*i/n), math.sin(2*pi*i/n)) for i in range(n)]; P = [(.205, .002), (.228, .020), (.222, .022), (.200, .010), (0, .010)]
    mesh([(r*c, y, -r*.68*s) for r, y in P for c, s in e], [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(P)-1) for i in range(n)], S, smooth=True)
    for s in (-1, 1): tube([(s*.216, .020, -.045), (s*.262, .034, -.030), (s*.262, .034, .030), (s*.216, .020, .045)], .006, GILT, 6)
    with at(-.065, .010, -.035): teapot(S, GILT, 1.05)
    with at(.105, .010, -.055): lathe([(.020, 0), (.032, .018), (.030, .045), (.022, .060), (.028, .070), (.023, .068)], 16, S, close=False); tube([(-.024, .060, 0), (-.050, .055, 0), (-.030, .020, 0)], .004, GILT, 6)  # ミルク
    with at(-.155, .010, .045):  # 砂糖
        lathe([(.020, 0), (.036, .015), (.038, .036), (.032, .038), (.030, .026)], 16, S, close=False)
        for i in range(5):
            with at(.014*math.cos(i*1.26), .036+.006*(i % 2), .014*math.sin(i*1.26), ry=i): box(-.008, .008, -.008, .008, -.008, .008, WHITE)
    for x, z in ((.145, .040), (.020, .095)):
        with at(x, .010, z, ry=-.5): teacup(K, T)
@item('teacup', 'Cup of Tea', 'Manor', [('China', 'f6eee0'), ('Trim', 'd9a441')], 'small', solid=[], steam=[[0, .065, 0, .8]])
def _(K, T): teacup(K, T); tube([(-.050, .018, .020), (-.018, .017, .050), (.012, .017, .060)], .0028, hexc('c8ced8'), 5)
@item('teapot', 'Rose Teapot', 'Manor', [('China', 'f6eee0'), ('Trim', 'd9a441'), ('Roses', 'd97a8c')], 'small', solid=[], steam=[[.14, .13, 0, .7]])
def _(K, T, A):
    teapot(K, T, 1.15)
    for a in (-.9, 0, .9, 2.4, 3.9):
        with at(.084*math.sin(a), .068, .084*math.cos(a), ry=a):
            oval(0, 0, .0062, .016, .015, A, 12); oval(0, 0, .0068, .008, .007, light(A), 9)
            for s in (-1, 1): oval(s*.021, -.005, .0050, .009, .005, LEAF[0], 8, s*.5)
@item('cake_stand', 'Three-Tier Stand', 'Manor', [('China', 'f6eee0'), ('Trim', 'd9a441'), ('Icing', 'f0b4c0')], 'small', solid=[[-.13, .13, -.13, .13]])
def _(K, T, A):
    tube([(0, .01, 0), (0, .435, 0)], .006, T, 8); tube([(.030*math.sin(a), .462-.030*math.cos(a), 0) for a in [i*pi/8 for i in range(17)]], .005, T, 6); lathe([(.05, 0), (.045, .008), (.012, .020), (.010, .04)], 18, T, close=False)
    for y, r in ((.035, .145), (.175, .115), (.305, .085)):
        with at(0, y, 0): lathe([(.02, 0), (r*.9, .004), (r, .014), (r*.97, .016), (r*.88, .008), (0, .008)], 28, lambda j: T if j == 2 else K, close=False)
    for i in range(8):  # 下: きゅうりのサンドイッチ
        with at(.095*math.cos(i*pi/4), .046, .095*math.sin(i*pi/4), ry=-i*pi/4):
            for y0, y1, c in ((0, .010, 'fffaf0'), (.010, .014, '8db35a'), (.014, .024, 'fffaf0'), (.024, .028, 'f0a088'), (.028, .038, 'fffaf0')): box(-.028, .028, y0, y1, -.017, .017, hexc(c), skip='y', step=.06)
    for i in range(6):  # 中: スコーン
        with at(.072*math.cos(i*pi/3+.3), .186, .072*math.sin(i*pi/3+.3)): lathe([(.020, 0), (.025, .008), (.024, .024), (.018, .032), (0, .034)], 12, lambda j: hexc('e8bf7a') if j == 1 else hexc('d09a52'), close=False)
    for i in range(5):  # 上: 小さなケーキ
        a = i*2*pi/5
        with at(.050*math.cos(a), .315, .050*math.sin(a)):
            lathe([(.014, 0), (.020, .018), (.019, .020)], 10, (T, K)[i % 2]); lathe([(.021, .020), (.019, .030), (.008, .040), (0, .042)], 10, (A, IVORY, hexc('8a5a3c'))[i % 3], close=False)
            with at(0, .045, 0): ball(.006, hexc('c9303a'), 6, 5)
@item('scones', 'Scones & Jam', 'Manor', [('Plate', 'f6eee0'), ('Rim', '4a78bd'), ('Jam', 'b8323a')], 'small', solid=[])
def _(K, T, J):
    lathe([(.06, 0), (.07, .004), (.125, .014), (.128, .017), (.115, .013), (0, .007)], 28, lambda j: T if j in (2, 3) else K, close=False)
    for x, z, y in ((-.050, -.030, .008), (.005, -.055, .008), (-.040, .030, .008), (-.030, -.018, .046)):
        with at(x, y, z): lathe([(.028, 0), (.034, .010), (.033, .030), (.026, .040), (0, .043)], 14, lambda j: hexc('e8bf7a') if j == 1 else hexc('d09a52'), close=False)
    with at(.065, .008, .005): lathe([(.018, 0), (.026, .010), (.026, .030), (.022, .030), (.021, .022)], 14, K, close=False); disc(.022, .025, J, 14)
    with at(.030, .008, .062):
        lathe([(.018, 0), (.026, .010), (.026, .028), (.022, .028), (.021, .020)], 14, K, close=False)
        with at(0, .028, 0): ball((.021, .014, .021), hexc('fff6dc'), 10, 6)
def manorchair(W, S):
    for x in (-.15, .15):
        tube([(x, .27, .15), (x*1.12, .14, .165), (x*1.02, 0, .155)], lambda t: .019-.007*t, W, 7); tube([(x, .27, -.15), (x*1.05, 0, -.19)], .014, W, 7)
    box(-.19, .19, .255, .290, -.18, .18, W, step=.08, bev=.008); box(-.18, .18, .290, .340, -.17, .17, S, skip='y', step=.06, bev=.020)
    with at(0, .30, -.18, rx=-.14):
        o = [(.165*math.cos(t), .33+.20*math.sin(t), 0) for t in [2*pi*i/28 for i in range(29)]]; tube(o, .015, W, 7); mesh([(0, .33, .022)]+[(.155*math.cos(t), .33+.19*math.sin(t), .006) for t in [2*pi*i/28 for i in range(28)]], [(0, i+1, (i+1) % 28+1) for i in range(28)], S, smooth=True); mesh([(0, .33, -.016)]+[(.155*math.cos(t), .33+.19*math.sin(t), -.006) for t in [2*pi*i/28 for i in range(28)]], [(0, (i+1) % 28+1, i+1) for i in range(28)], S, smooth=True)
        for s in (-1, 1): tube([(s*.12, 0, 0), (s*.10, .17, 0)], .012, W, 6)
@item('tea_table', 'Tea Table', 'Manor', [('Cloth', 'f6eee0'), ('Lace', 'd9a441'), ('Wood', MAHO), ('Seat', '8a3040')], solid=[[-.38, .38, -.56, .72]], tops=[[-.26, .26, .08, .60, .505]], use=dict(DESKUSE, desk=[-.24, .24, 0, .60, .505]))
def _(K, L, W, S):
    with at(0, 0, .34):
        n = 48; P = [(0, .505), (.18, .505), (.335, .505), (.355, .498), (.362, .470), (.368, .410), (.376, .345)]; w = lambda j, a: 1+(0 if j < 3 else (j-2)*.011)*math.sin(a*10)
        mesh([(r*w(j, a)*math.cos(a), y-(.012*abs(math.sin(a*12)) if j == 6 else 0), -r*w(j, a)*math.sin(a)) for j, (r, y) in enumerate(P) for a in [2*pi*i/n for i in range(n)]], [(j*n+(i+1) % n, j*n+i, (j+1)*n+i, (j+1)*n+(i+1) % n) for j in range(len(P)-1) for i in range(n)], lambda f: L if f//n == 5 and f % 2 else K, smooth=True)
        lathe([(.045, .03), (.030, .09), (.050, .20), (.028, .30), (.040, .47)], 16, W, close=False)
        for a in range(3): c, s = math.cos(a*2*pi/3+.5), math.sin(a*2*pi/3+.5); tube([(.03*c, .12, .03*s), (.13*c, .085, .13*s), (.23*c, .014, .23*s)], .016, W, 7)
    with at(0, 0, -.30): manorchair(W, S)
@item('library_desk', "Lord's Desk", 'Manor', [('Wood', MAHO), ('Leather', '2f5a4e'), ('Brass', 'd9a441'), ('Seat', '8a3040')], solid=[[-.60, .60, -.56, .44]], tops=[[-.6, .6, -.02, .44, .505]], use=dict(DESKUSE, desk=[-.6, .6, -.02, .44, .505], exits=[[s*.95, z] for z in (-.10, .05, -.25, .18) for s in (-1, 1)]))
def _(W, L, B, S):
    box(-.62, .62, .465, .500, -.04, .45, W, step=.07, bev=.010); box(-.54, .54, .500, .505, .01, .40, L, skip='y', step=.06)
    for s in (-1, 1):
        x0, x1 = sorted((s*.58, s*.29)); box(x0, x1, .04, .465, .00, .42, W, skip='yY', step=.08); box(x0-.012, x1+.012, 0, .05, -.012, .432, W, skip='y', step=.1, bev=.006)
        for y in (.07, .20, .33): box(x0+.02, x1-.02, y, y+.115, .42, .430, tone(W, 1.3), skip='z', step=.08, bev=.004); tube([(s*.435-.035, y+.065, .430), (s*.435-.028, y+.045, .446), (s*.435+.028, y+.045, .446), (s*.435+.035, y+.065, .430)], .005, B, 6)
    box(-.29, .29, .12, .465, .36, .38, W, skip='Y', step=.08); box(-.25, .25, .17, .43, .38, .386, tone(W, 1.3), skip='z', step=.08, bev=.003)
    with at(0, 0, -.30): manorchair(W, S)
def tufts(x0, x1, y0, y1, z, nx, ny, K, bulge=.018):
    """ボタン留めの革。升目の角がへこむ"""
    a, b = nx*4, ny*4; f = lambda i, j: bulge*(1-max(0, math.cos(i*pi/2)*math.cos(j*pi/2)))
    mesh([(x0+(x1-x0)*i/a, y0+(y1-y0)*j/b, z+f(i, j)*(0 < i < a)*(0 < j < b)) for j in range(b+1) for i in range(a+1)], [((q := j*(a+1)+i), q+1, q+a+2, q+a+1) for j in range(b) for i in range(a)], K, smooth=True)
    for j in range(1, ny):
        for i in range(1, nx):
            if (i+j) % 2 == 0:
                with at(x0+(x1-x0)*i/nx, y0+(y1-y0)*j/ny, z+.005): ball((.010, .010, .006), dark(K), 7, 4)
@item('chesterfield', 'Chesterfield', 'Manor', [('Leather', '7a2f2c'), ('Legs', MAHO), ('Studs', 'd9a441')], tops=[[-.42, .42, -.10, .25, .345]], use=dict(kind='soft', seat=[0, .10], y=0, hop=.10, lean=.14, exits=[[0, .66], [.4, .66], [-.4, .66]]))
def _(K, W, G):
    for x in (-.60, .60):
        for z in (-.24, .24):
            with at(x, 0, z): lathe([(.018, 0), (.030, .02), (.026, .05), (.034, .08)], 10, W)
    box(-.66, .66, .08, .23, -.30, .28, K, step=.07, bev=.02)
    for x in (-.245, .245): box(x-.242, x+.242, .22, .345, -.15, .295, light(K), step=.055, bev=.035)
    box(-.60, .60, .20, .60, -.31, -.19, K, step=.08); tufts(-.52, .52, .34, .60, -.19, 10, 4, K)
    tube([(-.68, .62, -.24), (.68, .62, -.24)], .078, K, 14)
    for s in (-1, 1):
        box(*sorted((s*.52, s*.64)), .10, .58, -.30, .28, K, step=.08, skip='Y'); tube([(s*.60, .60, -.30), (s*.60, .60, .285)], .078, K, 14)
        with at(s*.60, .60, .285, rx=pi/2): lathe([(.078, 0), (.072, .010), (.030, .014), (0, .014)], 16, K, close=False)
        for q in range(8): a = q*pi/4; oval(s*.60+.060*math.cos(a), .60+.060*math.sin(a), .2985, .006, .006, G, 6)
        for q in range(8): oval(s*.60, .50-.045*q, .2812, .006, .006, G, 6)
    for i in range(25): oval(-.60+.05*i, .105, .2812, .006, .006, G, 6)
@item('wingback', 'Wingback Chair', 'Manor', [('Fabric', '3f5f54'), ('Cushion', 'd9a441'), ('Legs', MAHO)], solid=[[-.37, .37, -.34, .30]], use=dict(kind='soft', seat=[0, .10], y=0, hop=.10, lean=.18, exits=[[0, .68], [.35, .64], [-.35, .64]]))
def _(K, C_, W):
    for s in (-1, 1): tube([(s*.27, .13, .22), (s*.31, .07, .25), (s*.28, 0, .26)], lambda t: .024-.010*t, W, 8); tube([(s*.27, .13, -.24), (s*.29, 0, -.29)], .016, W, 7)
    box(-.34, .34, .11, .24, -.28, .27, K, step=.07, bev=.02); box(-.27, .27, .22, .345, -.18, .285, light(K), step=.055, bev=.04)
    with at(0, .20, -.25, rx=-.15):
        box(-.31, .31, 0, .84, -.07, .055, K, step=.07, bev=.045); tufts(-.24, .24, .20, .76, .055, 6, 6, K, .016)
        for s in (-1, 1):
            o = [(.06, .30), (.25, .34), (.23, .52), (.27, .68), (.20, .80), (.06, .82)]; x0, x1 = sorted((s*.335, s*.275)); n = len(o)
            mesh([(x0, y, z-.03) for z, y in o], [tuple(range(n))], K); mesh([(x1, y, z-.03) for z, y in o], [tuple(range(n))[::-1]], K); mesh([(x, y, z-.03) for x in (x0, x1) for z, y in o], [(i, (i+1) % n, n+(i+1) % n, n+i)[::-1] for i in range(n)], K); tube([((x0+x1)/2, y, z-.03) for z, y in o], .032, K, 8)
    for s in (-1, 1): box(s*.315-.045, s*.315+.045, .12, .47, -.24, .25, K, step=.07, bev=.02); tube([(s*.325, .475, -.20), (s*.325, .475, .255)], .052, K, 12); oval(s*.325, .475, .2552, .050, .050, light(K), 14)
    with at(0, .47, -.11, rx=-.28, ry=.12): cushion(.25, .25, .10, C_)
@item('bed_canopy', 'Four-Poster Bed', 'Manor', [('Wood', MAHO), ('Duvet', '8a3040'), ('Drapes', 'c9a35a')], **BED)
def _(W, D, K):
    bedframe(W, IVORY, IVORY, tone(K, 1.2)); duvet(lambda u, v: IVORY if v < 4 else K if v in (30, 31) or (u % 8 == 4 and v % 6 == 2) else D, K, .15); X, Z0, Z1, Y = .47, -1.06, 1.04, 2.10
    for x in (-X, X):
        for z in (Z0, Z1):
            with at(x, 0, z): lathe([(.040, 0), (.040, .42), (.024, .46), (.036, .54), (.030, .80), (.022, 1.3), (.034, 1.36), (.020, 1.42), (.020, Y)], 12, W)
            with at(x, Y+.06, z): ball((.032, .042, .032), GILT, 10, 7)
    for s in (-1, 1): box(s*X-.03, s*X+.03, Y-.02, Y+.03, Z0, Z1, W, step=.12); box(-X, X, Y-.02, Y+.03, *((Z0-.03, Z0+.03) if s < 0 else (Z1-.03, Z1+.03)), W, step=.12)
    def val(p, q, n):  # 上の縁の、波打つ布
        p, q = Vector(p), Vector(q); d = q-p; o = Vector((d.z, 0, -d.x)).normalized(); vs = [p+d*i/n-Vector((0, (.17+.05*abs(math.sin(i/n*pi*(n/8))))*t, 0))+o*(.010*math.sin(i*pi/2)*t) for t in (0, .5, 1) for i in range(n+1)]
        mesh(vs, [((a := j*(n+1)+i), a+n+1, a+n+2, a+1) for j in range(2) for i in range(n)], lambda f: D if f//n else K, smooth=True); mesh(vs, [((a := j*(n+1)+i), a+1, a+n+2, a+n+1) for j in range(2) for i in range(n)], K, smooth=True)
    val((-X, Y, Z1+.035), (X, Y, Z1+.035), 24); val((X+.035, Y, Z1), (X+.035, Y, Z0), 48); val((-X-.035, Y, Z0), (-X-.035, Y, Z1), 48)
    for x, z in ((X, Z0+.16), (-X, Z0+.16)):  # 枕もとに寄せたカーテン
        with at(x, Y-.02, z, ry=pi/2): curtain(.26, 1.55, .020, D)
        with at(x, Y-.02, z, ry=-pi/2): curtain(.26, 1.55, .020, D)
    n = 24; grid((-.44, .70, Z0+.02), (.88, 0, 0), (0, Y-.72, 0), n, 10, lambda f: D if f % 2 else tone(D, 1.25))
@item('fireplace_marble', 'Marble Fireplace', 'Manor', [('Marble', 'eee6da'), ('Gilt', 'd9a441'), ('Hearth', '4a4448')], solid=[[-.66, .66, -.20, .26]], tops=[[-.62, .62, -.16, .18, 1.04]])
def _(M_, G, H_):
    box(-.66, .66, 0, .05, -.20, .26, H_, step=.08, bev=.008); box(-.70, .70, .99, 1.04, -.20, .23, M_, step=.07, bev=.012); box(-.64, .64, .94, .99, -.20, .18, M_, skip='zY', step=.08)
    S = hexc('2e2626'); box(-.60, .60, .74, .94, -.20, .12, M_, skip='zY', step=.08)
    for s in (-1, 1):
        x0, x1 = sorted((s*.60, s*.33)); box(x0, x1, .05, .74, -.20, .12, M_, skip='zyY', step=.08); q = s*.50
        with at(q, .05, .145): lathe([(.050, 0), (.050, .03), (.036, .05), (.038, .30), (.032, .60), (.050, .64), (.050, .69)], 16, M_)
        for y in (.055, .665):
            with at(q, .05+y, .145): lathe([(.039, 0), (.042, .006), (.039, .012)], 16, G, close=False)
        box(*sorted((s*.335, s*.355)), .05, .74, .12, .128, G, skip='z', step=.1)
    box(-.355, .355, .72, .74, .12, .128, G, skip='z', step=.1); grid((-.33, .05, -.14), (.66, 0, 0), (0, .69, 0), 7, 7, S); grid((-.326, .05, .12), (0, 0, -.26), (0, .69, 0), 3, 6, S); grid((.326, .05, -.14), (0, 0, .26), (0, .69, 0), 3, 6, S); grid((-.33, .736, -.14), (.66, 0, 0), (0, 0, .26), 6, 3, S)
    oval(0, .84, .1215, .085, .055, G, 24); oval(0, .84, .1222, .068, .040, M_, 24); oval(0, .84, .1229, .030, .022, G, 14)
    for s in (-1, 1):
        tube([(s*(.12+.36*t), .84+.035*math.sin(t*3*pi), .124) for t in [i/16 for i in range(17)]], .007, G, 5)
    for i in range(7): x = -.24+.08*i; tube([(x, .07, .09), (x, .22, .10)], .006, G, 5)  # 火格子
    tube([(-.27, .22, .10), (.27, .22, .10)], .008, G, 6); tube([(-.27, .09, .09), (.27, .09, .09)], .008, G, 6)
    for x, z, a in ((0, -.03, .15), (.02, .03, -.25)):
        with at(x, .11+z*.3, z, ry=a, rz=pi/2):
            with at(0, -.19, 0): lathe([(.034, 0), (.036, .19), (.032, .38)], 10, hexc('6e4226'))
    for x, z, h, w, c, e in ((0, .0, .36, .085, 'ff7a2a', 1.1), (-.11, .01, .25, .060, 'ff8a30', 1.1), (.12, .0, .28, .062, 'ff8a30', 1.1), (.01, .03, .21, .046, 'ffd060', 1.5)):
        with at(x, .11, z): lathe([(w*.5, 0), (w, h*.22), (w*.72, h*.52), (w*.26, h*.82), (0, h)], 10, hexc(c), close=False, emit=e, sway=lambda v: v[1]*1.6)
    lamp(0, .32, .34, 10, .08, (1, .50, .20))
@item('clock_grand', 'Grandfather Clock', 'Manor', [('Wood', MAHO), ('Brass', 'd9a441'), ('Face', 'f6eee0')], clock=[0, 1.60, .158], solid=[[-.20, .20, -.16, .16]])
def _(W, B, K):
    box(-.20, .20, 0, .07, -.15, .15, W, skip='y', step=.1, bev=.008); box(-.18, .18, .07, .42, -.14, .13, W, step=.08, bev=.006); box(-.12, .12, .13, .36, .13, .137, tone(W, 1.35), skip='z', step=.08, bev=.004); box(-.14, .14, .42, 1.36, -.12, .09, W, step=.1)
    box(-.100, .100, .50, 1.29, .09, .097, tone(W, 1.35), skip='z', step=.08, bev=.003); box(-.078, .078, .53, 1.26, .097, .0985, hexc('2a1c18'), skip='z', step=.08)
    tube([(0, 1.24, .104), (0, .68, .104)], .004, B, 6); oval(0, .66, .108, .050, .050, B, 22); oval(0, .66, .1086, .036, .036, light(B), 20)
    for x, y in ((-.045, .92), (.045, .80)):
        with at(x, y, .106): lathe([(.013, 0), (.013, .12)], 10, B)
        tube([(x, y+.12, .106), (x, 1.24, .106)], .0015, B, 4)
    box(-.18, .18, 1.36, 1.84, -.14, .13, W, step=.08, bev=.006); box(-.20, .20, 1.36, 1.39, -.15, .15, W, step=.1, bev=.005); box(-.21, .21, 1.84, 1.88, -.16, .16, W, step=.1, bev=.008)
    oval(0, 1.60, .1315, .140, .140, B, 36); oval(0, 1.60, .1330, .124, .124, K, 36); [box(.108*math.sin(a)-.0035, .108*math.sin(a)+.0035, 1.60+.108*math.cos(a)-.008, 1.60+.108*math.cos(a)+.008, .1330, .1345, INK, skip='z', step=9) for a in [i*pi/6 for i in range(12)]]
    for s in (-1, 1):  # 白鳥の首の飾り
        tube([(s*.19, 1.89, .10), (s*.14, 1.93, .10), (s*.07, 1.99, .10), (s*.035, 1.97, .10)], .018, W, 8)
        with at(s*.040, 1.965, .115): ball(.016, B, 8, 6)
    with at(0, 1.88, .08): lathe([(.020, 0), (.016, .05), (.026, .08), (.016, .11), (0, .16)], 12, B, close=False)
@item('china_cabinet', 'China Cabinet', 'Manor', [('Wood', MAHO), ('China', 'f6eee0'), ('Blue', '4a78bd')], tops=[[-.44, .44, -.15, .14, 1.97]], use=dict(kind='shelf', exits=shelfstands((0, .2, -.2), .58)))
def _(W, K, B):
    box(-.48, .48, .05, .62, -.20, .20, W, skip='y', step=.08, bev=.006); box(-.46, .46, 0, .05, -.18, .18, dark(W), skip='yY'); box(-.50, .50, .62, .66, -.21, .22, W, step=.08, bev=.008)
    for s in (-1, 1):
        x0, x1 = sorted((s*.01, s*.46)); box(x0, x1, .08, .60, .20, .212, tone(W, 1.25), skip='z', step=.08, bev=.004); box(x0+.06, x1-.06, .14, .54, .212, .218, tone(W, 1.5), skip='z', step=.08, bev=.004)
        with at(s*.045, .36, .225): ball(.013, GILT, 8, 6)
    box(-.46, .46, .66, 1.90, -.20, -.18, tone(W, .8), skip='z', step=.10); box(-.50, .50, 1.90, 1.97, -.21, .17, W, step=.08, bev=.012)
    for x in (-.47, .44): box(x, x+.03, .66, 1.90, -.20, .13, W, skip='yY', step=.12)
    for y in (1.07, 1.48): box(-.44, .44, y-.010, y+.010, -.18, .12, W, skip='xXz', step=.1)
    for x in (-.44, -.015, .41): box(x, x+.03, .66, 1.90, .115, .135, W, skip='yY', step=.14)
    def plate(x, y, r):
        with at(x, y+r, -.135, rx=-.16):
            with at(rx=pi/2): lathe([(r*.55, 0), (r, .012), (r*.97, .014), (r*.66, .006), (r*.60, .006), (0, .006)], 22, lambda j: B if j in (1, 3) else K, close=False)
            oval(0, 0, .0066, r*.26, r*.26, B, 10)
    for y, xs, r in ((.67, (-.30, -.10, .11, .31), .095), (1.08, (-.27, 0, .27), .115), (1.49, (-.30, -.10, .11, .31), .095)):
        for x in xs: plate(x, y, r)
    with at(-.20, 1.08, .02): teapot(K, B, .85)
    for x, y in ((.12, 1.08), (.30, 1.08), (-.32, .66), (-.16, .66), (.18, .66), (.33, .66), (-.25, 1.49), (.02, 1.49), (.27, 1.49)):
        with at(x, y, .03, ry=-.4): teacup(K, B, False)
@item('tea_trolley', 'Tea Trolley', 'Manor', [('Brass', 'd9a441'), ('Shelves', MAHO)], tops=[[-.30, .30, -.17, .17, .512]])
def _(B, W):
    for y in (.17, .50): box(-.33, .33, y, y+.012, -.20, .20, W, step=.07, bev=.003); tube([(-.33, y+.045, -.20), (.33, y+.045, -.20), (.33, y+.045, .20), (-.33, y+.045, .20), (-.33, y+.045, -.20)], .005, B, 6)
    for i in range(5):  # 下の段: 重ねた皿と、たたんだナプキン
        with at(-.14, .182+.007*i, 0): lathe([(.05, 0), (.10, .010), (.104, .012), (.09, .010), (0, .005)], 22, lambda j: GILT if j == 2 else IVORY, close=False)
    for i in range(4): box(.06, .22, .182+.012*i, .193+.012*i, -.08, .08, IVORY if i % 2 else hexc('f0b4c0'), skip='y', step=.08, bev=.003)
    for x in (-.33, .33):
        for z in (-.20, .20): tube([(x, .05, z), (x, .58, z)], .009, B, 7)
        for z in (-.20, .20):
            with at(x, .045, z-.012, rx=pi/2): lathe([(.045, 0), (.045, .024)], 16, INK); lathe([(.018, .024), (.018, .030)], 10, B)
    for z in (-.20, .20): tube([(.33, .58, z), (.40, .64, z*.95)], .009, B, 7)
    tube([(.40, .64, -.19), (.40, .64, .19)], .012, W, 8); tube([(-.33, .58, -.20), (-.33, .58, .20)], .007, B, 6)
@item('bust', 'Marble Bust', 'Manor', [('Marble', 'eee6da'), ('Column', 'd8cfc0')], solid=[[-.17, .17, -.17, .17]])
def _(K, P):
    box(-.17, .17, 0, .06, -.17, .17, P, skip='y', step=.08, bev=.006); n = 32; Y = [.06, .09, .12, .40, .72, .76]; r = [.145, .145, .115, .110, .105, .125]
    mesh([((q := r[j]*(1-(.07 if 1 < j < 5 and i % 2 else 0)))*math.cos(2*pi*i/n), y, -q*math.sin(2*pi*i/n)) for j, y in enumerate(Y) for i in range(n)], [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(Y)-1) for i in range(n)], P); box(-.155, .155, .76, .80, -.155, .155, P, step=.08, bev=.006)
    with at(0, .80, 0):
        lathe([(.07, 0), (.06, .02), (.035, .05), (.04, .07)], 16, K, close=False)
        with at(0, .125, 0): ball((.135, .075, .080), K, 16, 9)
        tube([(0, .16, 0), (0, .25, .005)], .038, K, 12)
        with at(0, .305, .010):
            ball((.062, .080, .070), K, 16, 11)
            with at(0, -.008, .070): ball((.010, .020, .014), K, 7, 6)
            with at(0, .030, -.012): ball((.070, .062, .072), tone(K, .93), 14, 9)
            for s in (-1, 1):
                with at(s*.058, .005, -.005): ball((.018, .045, .030), tone(K, .93), 8, 6)
                with at(s*.024, .010, .062): ball((.010, .006, .006), tone(K, .80), 6, 4)
            with at(0, -.040, .062): ball((.016, .006, .007), tone(K, .85), 7, 4)
@item('candelabra', 'Candelabra', 'Manor', [('Silver', 'd9a441'), ('Wax', 'f6eee0')], 'small', solid=[])
def _(S, X):
    lathe([(.065, 0), (.060, .012), (.022, .028), (.014, .06), (.022, .09), (.011, .12), (.014, .24), (.010, .26)], 18, S, close=False)
    for s in (-1, 1): tube([(0, .17, 0), (s*.045, .145, 0), (s*.095, .165, 0), (s*.105, .215, 0)], .007, S, 7)
    for x, y in ((-.105, .215), (0, .26), (.105, .215)):
        with at(x, y, 0):
            lathe([(.008, 0), (.024, .010), (.022, .014), (.012, .016), (.013, .030)], 14, S); lathe([(.010, .028), (.010, .125), (.006, .127)], 10, X)
            with at(0, .148, 0): ball((.007, .018, .007), hexc('ffb84a'), 6, 5, emit=1.6)
    lamp(0, .46, 0, 4.2, .03)
@item('lamp_banker', "Banker's Lamp", 'Manor', [('Shade', '3f8a5f'), ('Brass', 'd9a441')], 'small', solid=[])
def _(G, B):
    lathe([(.075, 0), (.072, .012), (.030, .022), (.012, .034), (.010, .22)], 20, B); tube([(-.10, .285, .02), (-.11, .24, .0), (0, .215, 0), (.11, .24, .0), (.10, .285, .02)], .006, B, 6)
    n, m = 12, 8; vs = [(-.13+.26*i/n, .255+.060*math.sin(pi*j/m), .025-.060*math.cos(pi*j/m)) for j in range(m+1) for i in range(n+1)]; fs = [((a := j*(n+1)+i), a+n+1, a+n+2, a+1) for j in range(m) for i in range(n)]
    mesh(vs, fs, G, smooth=True, emit=.5); mesh(vs, [f[::-1] for f in fs], light(G), smooth=True, emit=.9)
    for s in (-1, 1): poly([(s*.13, .255+.060*math.sin(pi*j/m), .025-.060*math.cos(pi*j/m)) for j in range(m+1)][::-s], G, emit=.5)
    lamp(0, .235, .03, 4.2, .03, (1, .74, .42))
@item('roses', 'Bowl of Roses', 'Manor', [('Bowl', 'f6eee0'), ('Roses', 'd97a8c'), ('Other', 'f6d8c0')], 'small', solid=[])
def _(K, A, B):
    lathe([(.035, 0), (.030, .010), (.065, .035), (.078, .070), (.070, .095), (.074, .100), (.064, .098)], 22, lambda j: GILT if j == 4 else K, close=False)
    with at(0, .085, 0): bush(12, .12, .022, .15)
    for i, (x, y, z) in enumerate([(0, .185, 0)]+[(.055*math.cos(a), .150+.012*(k % 2), .055*math.sin(a)) for k, a in enumerate([i*pi/3 for i in range(6)])]): rose(.030, (A, B, A)[i % 3], x, y, z)
def gilded(w, h, G, z=.03):
    """彫り物のある額縁。w, h は内側の半分"""
    e = .055
    for x0, x1, y0, y1 in ((-w-e, -w, -h-e, h+e), (w, w+e, -h-e, h+e), (-w, w, -h-e, -h), (-w, w, h, h+e)): box(x0, x1, y0, y1, 0, z, G, skip='z', step=.12, bev=.010)
    tube([(-w-.008, -h-.008, z), (w+.008, -h-.008, z), (w+.008, h+.008, z), (-w-.008, h+.008, z), (-w-.008, -h-.008, z)], .006, light(G), 6)
    for sx in (-1, 1):
        for sy in (-1, 1):
            with at(sx*(w+e*.5), sy*(h+e*.5), z): ball((.040, .040, .014), G, 10, 6)
    for x, y, a, b in ((0, h+e*.6, .075, .030), (0, -h-e*.6, .055, .022), (-w-e*.6, 0, .022, .055), (w+e*.6, 0, .022, .055)):
        with at(x, y, z): ball((a, b, .014), G, 12, 6)
@item('portrait', 'Ancestral Portrait', 'Manor', [('Frame', 'd9a441'), ('Coat', '8a3040'), ('Backdrop', '4a3a30')], 'wall')
def _(G, C_, B):
    w, h = .24, .31; gilded(w, h, G); box(-w, w, -h, h, .004, .010, B, skip='z', step=.08); oval(0, .06, .0104, .18, .22, tone(B, 1.5), 24)
    Z = [.0110+.0006*i for i in range(12)]; sk, hair = hexc('e8bd98'), hexc('e8e0d4')
    poly([(-.20, -h, Z[0]), (.20, -h, Z[0]), (.19, -.14, Z[0]), (.12, -.055, Z[0]), (-.12, -.055, Z[0]), (-.19, -.14, Z[0])], C_); oval(0, .09, Z[1], .088, .105, hair, 20); oval(-.078, .03, Z[1], .032, .050, hair, 12); oval(.078, .03, Z[1], .032, .050, hair, 12); box(-.030, .030, -.08, .02, Z[1], Z[2], tone(sk, .85), skip='z')
    oval(0, .075, Z[3], .060, .080, sk, 20); oval(0, .155, Z[4], .066, .030, hair, 16)
    for s in (-1, 1): oval(s*.022, .085, Z[4], .007, .005, INK, 8); oval(s*.022, .102, Z[4], .013, .003, tone(hair, .6), 8); oval(s*.034, .058, Z[4], .012, .008, hexc('e0a088'), 8); poly([(s*.012, -.075, Z[2]), (s*.085, -.055, Z[2]), (s*.020, -.25, Z[2])][::s], tone(C_, .7))
    poly([(-.004, .085, Z[5]), (.0, .052, Z[5]), (.010, .054, Z[5]), (.005, .085, Z[5])], tone(sk, .8)); oval(0, .034, Z[4], .014, .0035, hexc('b0605a'), 10)
    for k in range(3): oval(0, -.060-.030*k, Z[4]+.0005*k, .034-.004*k, .024, WHITE, 14)
    for k in range(3): oval(0, -.17-.045*k, Z[5], .007, .007, GILT, 8)
    oval(-.10, -.14, Z[4], .020, .020, GILT, 10)
@item('mirror_gilt', 'Gilded Mirror', 'Manor', [('Frame', 'd9a441'), ('Glass', 'cfe0e6')], 'wall')
def _(G, K):
    n = 40; o = lambda k: [(k*.30*math.cos(t), k*.40*math.sin(t)) for t in [2*pi*i/n for i in range(n)]]
    mesh([(0, 0, .012)]+[(x, y, .012) for k in (.45, .86, 1) for x, y in o(k)], [(0, i+1, (i+1) % n+1) for i in range(n)]+[(j*n+i+1, j*n+n+i+1, j*n+n+(i+1) % n+1, j*n+(i+1) % n+1) for j in range(2) for i in range(n)], K); poly([(-.14, .10, .0126), (-.08, .10, .0126), (.10, .30, .0126), (.04, .32, .0126)], light(K)); poly([(-.10, -.06, .0126), (-.07, -.06, .0126), (.16, .22, .0126), (.13, .24, .0126)], light(K))
    tube([(x*1.04, y*1.03, .018) for x, y in o(1)+o(1)[:1]], .030, G, 9); tube([(x, y, .034) for x, y in o(.98)+o(.98)[:1]], .007, light(G), 6)
    for i in range(20):
        a = i*pi/10
        with at(.345*math.cos(a), .445*math.sin(a), .020): ball(.016, G, 7, 5)
    for s in (-1, 1): tube([(0, .46, .025), (s*.06, .53, .025), (s*.13, .50, .025), (s*.11, .46, .025)], .012, G, 7); tube([(0, -.45, .025), (s*.07, -.50, .025), (s*.11, -.46, .025)], .010, G, 7)
    with at(0, .52, .03): ball((.035, .045, .016), G, 10, 7)
@item('rug_persian', 'Persian Rug', 'Manor', [('Main', '8a2f34'), ('Border', '2c3a5a'), ('Ivory', 'ead9b8'), ('Gold', 'c99a4a')], **FLOOR)
def _(A, B, K, G):
    w, d = 2.1, 1.4; nx, nz = 60, 40
    def c(i):
        x, z = i % nx, i//nx; e = min(x, z, nx-1-x, nz-1-z); u, v = abs(x-29.5), abs(z-19.5)
        if e in (0, 7): return B
        if e in (1, 6): return K
        if e < 6: return (G if (x+z) % 6 == 0 else K if (x-z) % 6 == 0 else B)
        m = u/20+v/12; r = (u/11)**2+(v/8)**2
        if m > 1.25: return K if (x+z) % 3 == 0 else B
        if 1.15 < m: return G
        if r < .10: return G
        if r < .35: return B
        if r < .48: return K
        if r < .95: return B if (x*3+z*5) % 7 else G
        if r < 1.15: return G
        return K if (int(u) % 6 == 3 and int(v) % 5 == 2) else G if (int(u)+int(v)*2) % 11 == 0 else A
    grid((-w/2, .012, d/2), (w, 0, 0), (0, 0, -d), nx, nz, c); box(-w/2, w/2, 0, .0118, -d/2, d/2, dark(A), skip='yY')
    for i in range(41):
        for s in (-1, 1): z = -d/2+d*i/40; box(*sorted((s*w/2, s*(w/2+.045))), .001, .007, z-.006, z+.006, K, skip='y', step=9)
@item('window_manor', 'Manor Window', 'Manor', WIN+[('Velvet', '8a3040'), ('Fringe', 'd9a441')], 'wall', hole=[.50, 1.05])
def _(F_, S, K, G):
    w, h = .50, 1.05; casing(w, h, F_, S); bars(w, h, F_, (-.17, .17), (-.60, -.15, .30, .72)); drapes(w, h, G, K, 2.28)
    for s in (-1, 1): tube([(s*(w+.24), -.28, .115), (s*(w+.08), -.33, .135), (s*(w-.02), -.28, .115)], .011, G, 6)
    n = 16  # 上の縁に3つ垂らした布
    for i in range(3):
        x = -.46+.46*i; f = lambda a, t: (x+.25*a, h+.16-(.03+.25*(1-a*a))*t, .135+.022*math.sin(t*9)*(1-a*a)+.02*(1-a*a)); vs = [f(-1+2*q/n, t) for t in [j/7 for j in range(8)] for q in range(n+1)]
        mesh(vs, [((a := j*(n+1)+q), a+n+1, a+n+2, a+1) for j in range(7) for q in range(n)], K, smooth=True); tube(vs[-(n+1):], .009, G, 5)
    box(-w-.24, w+.24, h+.14, h+.20, .0, .135, G, step=.12, bev=.010)

out = sys.argv[sys.argv.index('--')+1]; head = json.dumps(ITEMS, separators=(',', ':')).encode(); head += b' '*(-len(head) % 4)
with open(out, 'wb') as f: f.write(struct.pack('<4sIII', b'ITEM', len(head), NV, NI)); f.write(head); [f.write(b) for b in VB+IB]
print(len(ITEMS), '点', NV, '頂点', NI//3, '三角形', os.path.getsize(out)//1024, 'KB')
