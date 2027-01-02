"""この部屋だけの小道具 (ティーカップ) と動き。export_character.py が書き出す前に、開いている .blend のメモリ上へ足す (.blend は変更しない)。
姿勢の書き方と補助の関数は、キャラの scripts/anim.py のものを使う"""
import bpy, math, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(bpy.data.filepath), 'scripts'))
import anim
from anim import SIDES, X_, Y_, Z_, a_idle, add, bump, hand, legs, pt, quat, reach, sn
FISH = 'propTub' in bpy.data.objects['Rig'].data.bones

def paint(name, base, shade):
    """単色の材質。塗り方は、そのキャラの小道具に合わせる"""
    m = bpy.data.materials['rice' if FISH else 'quill'].copy(); m.name = name; lin = lambda h: [((c/255+.055)/1.055)**2.4 if c > 10 else c/255/12.92 for c in bytes.fromhex(h)]+[1]
    nt = m.node_tree; nt.nodes['PBR'].inputs['Base Color'].default_value = lin(base); next(x for x in nt.nodes if x.type == 'VALTORGB').color_ramp.elements[0].color = lin(shade); return m

def cup(rig):
    """両手で包めるカップ。原点は胴の中央、取っ手は左"""
    bpy.context.view_layer.objects.active = rig; bpy.ops.object.mode_set(mode='EDIT'); e = rig.data.edit_bones; b = e.new('propCup'); b.parent = e['chest']; b.head = (0, -.06, .76); b.tail = (0, -.06, .80); bpy.ops.object.mode_set(mode='OBJECT')
    V, F, M = [], [], []; o = rig.data.bones['propCup'].head_local
    def lathe(p, mats, n=20):
        k = len(V); V.extend((o.x+r*math.cos(2*math.pi*j/n), o.y+r*math.sin(2*math.pi*j/n), o.z+z) for r, z in p for j in range(n))
        for i in range(len(p)-1):
            for j in range(n): F.append((k+i*n+j, k+i*n+(j+1) % n, k+(i+1)*n+(j+1) % n, k+(i+1)*n+j)); M.append(mats[i])
    lathe([(.001, -.034), (.021, -.034), (.024, -.030), (.035, -.016), (.0405, .004), (.0415, .012), (.0425, .022), (.0435, .032), (.041, .032), (.040, .022), (.0395, .018)], [0, 0, 0, 0, 0, 1, 0, 0, 0, 0])  # 外から内へ
    lathe([(.0395, .018), (.001, .018)], [2])
    k = len(V); n, m = 9, 8  # 取っ手
    for i in range(n):
        a = math.pi*(i/(n-1)-.5); c = (.040+.021*math.cos(a), .004+.018*math.sin(a))
        for j in range(m): t = 2*math.pi*j/m; r = .0045*math.cos(t); V.append((o.x+c[0]+r*math.cos(a), o.y+.0045*math.sin(t), o.z+c[1]+r*math.sin(a)))
    for i in range(n-1):
        for j in range(m): F.append((k+i*m+j, k+(i+1)*m+j, k+(i+1)*m+(j+1) % m, k+i*m+(j+1) % m)); M.append(0)
    me = bpy.data.meshes.new('Cup'); me.from_pydata(V, [], F)
    for c in (paint('cup', 'FBF6EC', 'C9BDC6'), paint('cup_line', '4F7FC4' if FISH else 'E07B3C', 'B9B3CC'), paint('tea', 'A8602C', 'C9A08C')): me.materials.append(c)
    for p, i in zip(me.polygons, M): p.material_index = i; p.use_smooth = True
    import bmesh
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free()
    ob = bpy.data.objects.new('Cup', me); bpy.context.scene.collection.objects.link(ob); ob.parent = rig; g = ob.vertex_groups.new(name='propCup'); g.add(range(len(V)), 1., 'REPLACE'); ob.modifiers.new('Armature', 'ARMATURE').object = rig; ob['ol'] = .0016

def hold(d, at, tip=0., s=1.):
    d.setdefault('props', {})['propCup'] = (anim.Vector(at), quat([(X_, tip)]), s)+((1.,) if FISH else ())
def perk(d, a, b=0.):  # クジラの耳びれ
    if FISH:
        for s, S in SIDES: add(d, 'earFin1'+S, Y_, -s*a); add(d, 'earFin2'+S, Y_, -s*(b or a))
def wag(d, p, k, a):
    if FISH:
        for j in range(1, 6): add(d, f'tail{j}', Z_, a*sn(p, k, -.08*j))

def a_sip(p):  # 両手でカップを包み、ふうっとしてから、ゆっくり2口飲む。1口めの時刻は brain.rs の SIP と合わせる
    d = a_idle(p); b = sn(p, 3); up = bump(p, .20, .32, .44, .54)+bump(p, .62, .72, .82, .92); near = bump(p, .04, .12, .14, .22); at = anim.Vector((0, -.262, .715+.002*b)).lerp(anim.Vector((0, -.258, .892)), up)+anim.Vector((0, .012*near, .060*near))
    hold(d, at, -30*up)
    for s, S in SIDES: reach(d, S, at+anim.Vector((s*.083, .050, -.042+.006*up)), (s, .2, -.7), (-s*.62, -.62, .48), (-s*.75, -.45, .1)); hand(d, S, 1.1)
    d['chest'] = [(X_, .8*b-1.5*up)]; d['head'] = [(X_, 5*(1-up)-5*up+4*near), (Y_, 2*sn(p)*(1-up))]; perk(d, 4*up, 6*up); wag(d, p, 3, 3); return d
def a_dance(p):  # 音楽に合わせて、左右に重心を移しながら弾む
    d = a_idle(p); w = sn(p, 2); beat = .5-.5*math.cos(2*math.pi*4*p); dx = .036*w; d['loc'] = (dx, 0, -.006-.020*beat)
    for s, S in SIDES:
        lift = .022*max(0, -s*w)**2; legs(d, S, pt('foot'+S)+anim.Vector((s*.012, 0, lift)), 1., 0.); k = sn(p, 2, .06*s)
        reach(d, S, (s*.205+.045*k, -.190, .715+.050*s*k+.012*beat), (s, .5, -.5), (-s*.25, -.60, .75), (-s*.9, .2, 0)); hand(d, S, 2.2); add(d, 'shoulder'+S, Y_, -s*3*beat)
    d['hips'] = [(Y_, 3*w), (Z_, 8*w)]; d['spine'] = [(Y_, -3*w)]; d['chest'] = [(Y_, -3*w), (Z_, -9*w), (X_, 2*beat)]; d['head'] = [(Y_, 8*sn(p, 2, -.06)), (X_, 3*beat-1)]; perk(d, 7*beat, 8*beat); wag(d, p, 2, 7); return d
def a_nod(p):  # ひざに手を重ね、目を閉じて揺れながら聴く (座っているときは上半身だけ使う)
    d = a_idle(p); w = sn(p, 2); beat = .5-.5*math.cos(2*math.pi*8*p)
    for s, S in SIDES: reach(d, S, (s*.052, -.208-.012*(s < 0), .585+.012*(s < 0)), (s, .4, -.1), (-s*.85, -.25, -.45), (-s*.2, 1, -.2)); hand(d, S, 1.5)
    d['spine'] = [(Y_, 2.6*w)]; d['chest'] = [(Y_, 2.2*w), (X_, 1.2*beat)]; d['head'] = [(Y_, 6*sn(p, 2, -.05)), (X_, 1+4*beat), (Z_, 3*sn(p))]; perk(d, 5*beat, 6*beat); wag(d, p, 4, 5); return d
def a_clap(p):  # 胸の前で小さく拍手する
    d = a_idle(p); e = bump(p, 0, .14, .84, 1); c = .5+.5*math.cos(2*math.pi*9*p)
    for s, S in SIDES: reach(d, S, (s*(.046+.050*c), -.232, .715), (s, .3, -.5), (-s*(.10-.25*c), -.45, .9), (-s, .1, 0), e); hand(d, S, 1-.9*e); add(d, 'shoulder'+S, Y_, -s*3*e)
    d['loc'] = (0, 0, 0); d['chest'] = [(X_, 1.*c*e)]; d['head'] = [(Y_, 5*e*sn(p, 1, .1)), (X_, 2*e+1.5*e*c)]; perk(d, 6*e, 8*e); wag(d, p, 3, 6*e); return d
CLIPS = (('sip', 210, a_sip), ('dance', 96, a_dance, 2), ('nod', 192, a_nod), ('clap', 84, a_clap, 1))
UNUSED = ('hang', 'busy', 'peekL', 'peekR', 'angry', 'throw', 'huff')  # この部屋では使わない動き

def add_all():
    rig = bpy.data.objects['Rig']; cup(rig); anim.PB = rig.pose.bones; anim.PROPS = anim.PROPS+('propCup',); ad = rig.animation_data
    for b in rig.pose.bones: b.rotation_mode = 'QUATERNION'
    b = rig.pose.bones['propCup']; b.scale = (.001,)*3
    for t in [t for t in ad.nla_tracks if t.name in UNUSED]: ad.nla_tracks.remove(t)
    for t in ad.nla_tracks:  # もとの動きでは、カップを縮めて隠す
        ac = t.strips[0].action; ad.action = ac; ad.action_slot = ac.slots[0]; b.keyframe_insert('scale', frame=0)
    for c in CLIPS: anim.act(rig, *c)
    ad.action = None
    for x in rig.pose.bones: x.matrix_basis.identity()
    for n in anim.PROPS: rig.pose.bones[n].scale = (.001,)*3
