"""blender -b <claude-chan か big-fat-fish>/character.blend -P tools/export_character.py -- assets/claude.glb (か fish.glb)
claude-chan の export_glb.py を元にした軽量版。部屋の中では小さく映るので、面とテクスチャをさらに減らす (.blend は変更しない)"""
import bpy, os, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode = True
arg = sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
OUT = arg[0] if arg else os.path.splitext(bpy.data.filepath)[0]+'.glb'
RATIO = {'Head': .10, 'HairInner': .15, 'Hair': .22, 'Sleeves': .15, 'Skirt': .18, 'OverSkirt': .16, 'Boots': .15, 'Belt': .22, 'Blouse': .22, 'Cloths': .25, 'HairOrnament': .3, 'Hands': .5, 'Props': .5, 'Glints': .4,
         'Headdress': .25, 'Shoes': .2, 'Apron': .25, 'EarFins': .5, 'Tail': .35, 'Socks': .3}
BIG = {'face': 512, 'face_base': 512, 'face_iris': 512, 'skirt': 512, 'hair': 512, 'hair_l': 512, 'hair_b': 512, 'apron': 512}  # 長辺の上限。ほかは 256
# まぶたは閉じたときの向きで陰影を付ける (アプリは表情で法線を変えない)
ex = bpy.data.objects['Expression'].data; t = bpy.data.meshes.new('t'); t.from_pydata([tuple(k.co) for k in ex.shape_keys.key_blocks['blink'].data], [], [tuple(p.vertices) for p in ex.polygons]); t.update()
ex.normals_split_custom_set_from_vertices([tuple(v.normal) for v in t.vertices])
n = 0
for o in [o for o in bpy.data.objects if o.type == 'MESH']:
    bpy.context.view_layer.objects.active = o; ol = o.modifiers.get('Outline')
    if ol: o.data['ol'] = ol.thickness; o.modifiers.remove(ol); o.data.materials.pop(index=len(o.data.materials)-1)
    if o.name in RATIO: m = o.modifiers.new('D', 'DECIMATE'); m.ratio = RATIO[o.name]; bpy.ops.object.modifier_move_to_index(modifier='D', index=0); bpy.ops.object.modifier_apply(modifier='D')
    n += sum(len(p.vertices)-2 for p in o.data.polygons)
import motions; motions.add_all()  # この部屋だけの小道具と動き
for m in bpy.data.materials:
    nt = m.node_tree
    if not nt or 'PBR' not in nt.nodes: continue
    r = next((x for x in nt.nodes if x.type == 'VALTORGB'), None)
    if r:  # 影の色と境目 (Blender の太陽 3、環境光 .25 のときの明るさ → 法線と光の内積)
        e = r.color_ramp.elements; m['shade'] = list(e[0].color)[:3]; m['edge'] = [(x.position-.25)/.955 for x in e]
    nt.links.new(nt.nodes['PBR'].outputs[0], nt.nodes['OUT'].inputs[0])
    for x in [x for x in nt.nodes if x.type in ('EMISSION', 'SHADERTORGB', 'MIX', 'VALTORGB', 'BSDF_DIFFUSE')]: nt.nodes.remove(x)
# 顔は、瞳のない顔と瞳だけの絵に分けて渡す (アプリが視線に合わせて重ねる。瞳は emissive に入れる)
nt = bpy.data.materials['face'].node_tree; next(x for x in nt.nodes if x.type == 'TEX_IMAGE').image = bpy.data.images['face_base']; x = nt.nodes.new('ShaderNodeTexImage'); x.image = bpy.data.images['face_iris']
nt.links.new(x.outputs[0], nt.nodes['PBR'].inputs['Emission Color']); nt.nodes['PBR'].inputs['Emission Strength'].default_value = 1
for im in bpy.data.images:
    w, h = im.size; k = BIG.get(im.name, 256)/max(w, h, 1)
    if 0 < k < 1: im.scale(round(w*k), round(h*k)); im.pack()
for t in bpy.data.objects['Rig'].animation_data.nla_tracks: t.mute = False
bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', export_animation_mode='NLA_TRACKS', export_morph=True, export_morph_normal=False, export_skins=True, export_extras=True, export_influence_nb=4)
subprocess.run([shutil.which('python3'), '-B', '-W', 'ignore', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'pack_glb.py'), OUT, OUT], check=True)  # アプリが使わないデータを省く
print('三角形', n, 'MB', round(os.path.getsize(OUT)/1e6, 1))
