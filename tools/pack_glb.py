"""python3 scripts/pack_glb.py 入力.glb 出力.glb  アプリが使わないデータを省く (export_glb.py から呼ばれる)。
アプリが読み込み時に捨てる・丸める分だけを先に済ませるので、描かれる絵は変わらない:
- 画像: 大きいものを、アプリの halve と同じ計算で半分ずつ縮める。透明でない画像は RGB にする
- ウェイト: 小数 (16バイト) → 0〜255 (4バイト)
- 動き: 髪の骨 (アプリは物理で動かす)、初期姿勢のままの骨は省く。ずっと同じ値なら1コマ、同じデータは使い回す"""
import io, json, struct, sys
import numpy as np
from PIL import Image
CT = {5121: 'u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}; NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

def shrink(png):
    a = np.asarray(Image.open(io.BytesIO(png)).convert('RGBA'), np.uint32)
    while a.shape[0]*a.shape[1] >= 1 << 19:
        h, w = a.shape[0]//2*2, a.shape[1]//2*2; a = (a[0:h:2, 0:w:2]+a[0:h:2, 1:w:2]+a[1:h:2, 0:w:2]+a[1:h:2, 1:w:2]+2)//4
    im = Image.fromarray(a.astype(np.uint8), 'RGBA'); o = io.BytesIO(); (im if a[..., 3].min() < 255 else im.convert('RGB')).save(o, 'PNG', optimize=True)
    return min(o.getvalue(), png, key=len) if a.shape[:2] == Image.open(io.BytesIO(png)).size[::-1] else o.getvalue()

def pack(b):
    n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20+n]); d = b[28+n:]; acc, bv = j['accessors'], j['bufferViews']
    raw = lambda v: d[bv[v].get('byteOffset', 0):bv[v].get('byteOffset', 0)+bv[v]['byteLength']]
    def read(i):
        a = acc[i]; k = NC[a['type']]; assert 'sparse' not in a and 'byteStride' not in bv[a['bufferView']]
        return np.frombuffer(raw(a['bufferView']), CT[a['componentType']], a['count']*k, a.get('byteOffset', 0)).reshape(a['count'], k)
    body, views, accs, seen = bytearray(), [], [], {}
    def view(x, **k):
        key = (x, tuple(k.items()))
        if key not in seen: body.extend(bytes(-len(body) % 4)); seen[key] = len(views); views.append(dict(buffer=0, byteOffset=len(body), byteLength=len(x), **k)); body.extend(x)
        return seen[key]
    def put(a):
        key = json.dumps(a, sort_keys=True)
        if key not in seen: seen[key] = len(accs); accs.append(a)
        return seen[key]
    def keep(i, target=None):  # そのまま写す
        a = dict(acc[i]); t = dict(target=target) if target else {}
        if 'bufferView' in a: a['bufferView'] = view(raw(a['bufferView']), **t)
        if 'sparse' in a: a['sparse'] = {**a['sparse'], **{k: {**a['sparse'][k], 'bufferView': view(raw(a['sparse'][k]['bufferView']))} for k in ('indices', 'values')}}
        return put(a)
    def new(x, ct, ty, **k):
        x = np.asarray(x, CT[ct]); t = {q: k.pop(q) for q in ('target',) if q in k}; return put(dict(bufferView=view(x.tobytes(), **t), componentType=ct, count=len(x), type=ty, **k))
    for m in j['meshes']:
        for p in m['primitives']:
            at = p['attributes']; w = read(at['WEIGHTS_0']); assert acc[at['WEIGHTS_0']]['componentType'] == 5126
            q = np.floor(w.astype(np.float32)*np.float32(255)+np.float32(.5)); assert np.abs(q.sum(1)-255).max() <= 4 and q.max() <= 255
            p['attributes'] = {k: keep(v, 34962) for k, v in at.items() if k != 'WEIGHTS_0'}; p['attributes']['WEIGHTS_0'] = new(q, 5121, 'VEC4', normalized=True, target=34962)
            p['indices'] = keep(p['indices'], 34963)
            if 'targets' in p: p['targets'] = [{k: keep(v) for k, v in t.items() if k == 'POSITION'} for t in p['targets']]
    for s in j['skins']: s['inverseBindMatrices'] = keep(s['inverseBindMatrices'])
    REST = {'translation': (0, 0, 0), 'rotation': (0, 0, 0, 1), 'scale': (1, 1, 1)}
    for a in j['animations']:
        ends = [read(s['input'])[-1, 0] for s in a['samplers']]; end = max(ends); ch, sm, held = [], [], False
        for c in a['channels']:
            s, t = a['samplers'][c['sampler']], c['target']; node = j['nodes'][t['node']]; path = t['path']; v = read(s['output']); tm = read(s['input'])
            assert 'matrix' not in node and s.get('interpolation', 'LINEAR') != 'CUBICSPLINE'
            if node['name'].startswith('hair'): continue
            if (v == v[0]).all():
                if (v[0] == np.asarray(node.get(path, REST[path]), np.float32)).all(): continue
                v, tm = v[:1], tm[-1:]  # 時刻は長さを決めるのに要る
            held |= tm[-1, 0] == end; ty = 'VEC4' if path == 'rotation' else 'VEC3'
            sm.append(dict(input=new(tm, 5126, 'SCALAR', min=[float(tm.min())], max=[float(tm.max())]), output=new(v, 5126, ty), **({'interpolation': s['interpolation']} if s.get('interpolation', 'LINEAR') != 'LINEAR' else {})))
            ch.append(dict(sampler=len(sm)-1, target=t))
        assert held, a['name']; a['channels'], a['samplers'] = ch, sm
    for i in j['images']: i['bufferView'] = view(shrink(raw(i['bufferView'])))
    body.extend(bytes(-len(body) % 4)); j['accessors'], j['bufferViews'], j['buffers'] = accs, views, [dict(byteLength=len(body))]
    t = json.dumps(j, ensure_ascii=False, separators=(',', ':')).encode(); t += b' '*(-len(t) % 4)
    return struct.pack('<4sII', b'glTF', 2, 28+len(t)+len(body))+struct.pack('<I4s', len(t), b'JSON')+t+struct.pack('<I4s', len(body), b'BIN\0')+bytes(body)

if __name__ == '__main__':
    a = open(sys.argv[1], 'rb').read(); b = pack(a); open(sys.argv[2], 'wb').write(b); print(f'{len(a)/1e6:.2f}MB → {len(b)/1e6:.2f}MB')
