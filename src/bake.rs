//! 部屋の光を頂点に焼く。並べ替えたときだけ、裏で一度動かす。日差し・空・ランプの直接光と影、まわりの面での照り返しまで
use crate::items::{Built, HALF, Layout, Light, TOP, build, encode, lamps};
use glam::{Vec3, vec3};
use std::{collections::HashMap, f32::consts::PI, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{Receiver, channel}}};

#[derive(Clone)]
pub struct Lamp { pub at: Vec3, pub power: f32, pub radius: f32, pub color: Vec3 }
const SKY: Vec3 = vec3(0.80 * 0.62, 0.90 * 0.62, 0.62);
const DUSK: Vec3 = vec3(0.07, 0.049, 0.0315); // ランプの層にも、ごく弱い空の光
const SUN: Vec3 = vec3(1.59, 1.59 * 0.80, 1.59 * 0.55);

struct Tri { a: Vec3, e1: Vec3, e2: Vec3, v: [u32; 3], glow: bool }
struct Node { lo: Vec3, hi: Vec3, /** 葉なら三角形の開始、枝なら右の子 */ at: u32, n: u32, /** 分けた向き */ ax: usize }
/// 光線と三角形の交わりを速く調べる木
struct Tree { tris: Vec<Tri>, nodes: Vec<Node> }
impl Tree {
    fn new(b: &Built) -> Tree {
        let mut t: Vec<Tri> = b.idx.chunks_exact(3).map(|i| { let p = |k: usize| b.verts[i[k] as usize].p; Tri { a: p(0), e1: p(1) - p(0), e2: p(2) - p(0), v: [i[0], i[1], i[2]], glow: b.verts[i[0] as usize].emit > 0. } }).collect();
        let nodes = Self::grow(&mut t, 0, 3); Tree { tris: t, nodes }
    }
    /// 上の段は、左右を別のスレッドで作ってからつなぐ
    fn grow(t: &mut [Tri], off: usize, deep: u32) -> Vec<Node> {
        let mut out = vec![]; if deep == 0 || t.len() < 2000 { Self::split(t, off, &mut out); return out } let (top, k) = Self::part(t, off); let ax = top.ax; out.push(top); if k == 0 { return out }
        let (l, r) = t.split_at_mut(k); let (l, r) = std::thread::scope(|s| { let l = s.spawn(|| Self::grow(l, off, deep - 1)); let r = Self::grow(r, off + k, deep - 1); (l.join().unwrap(), r) });
        for (mut v, right) in [(l, false), (r, true)] { let base = out.len() as u32; if right { (out[0].n, out[0].ax, out[0].at) = (0, ax, base); } for n in &mut v { if n.n == 0 { n.at += base; } } out.append(&mut v); } out
    }
    fn split(t: &mut [Tri], off: usize, out: &mut Vec<Node>) {
        let (top, k) = Self::part(t, off); let me = out.len(); out.push(top); if k == 0 { return }
        out[me].n = 0; let (l, r) = t.split_at_mut(k); Self::split(l, off, out); out[me].at = out.len() as u32; Self::split(r, off + k, out);
    }
    /// 二手に分けて並べ替え、左の数を返す。分けないなら 0
    fn part(t: &mut [Tri], off: usize) -> (Node, usize) {
        let mid = |t: &Tri| t.a + (t.e1 + t.e2) / 3.; let grow = |b: (Vec3, Vec3), t: &Tri| { let (p, q) = (t.a + t.e1, t.a + t.e2); (b.0.min(t.a).min(p).min(q), b.1.max(t.a).max(p).max(q)) }; const NONE: (Vec3, Vec3) = (Vec3::MAX, Vec3::MIN);
        let (lo, hi) = t.iter().fold(NONE, grow); let mut me = Node { lo, hi, at: off as u32, n: t.len() as u32, ax: 0 }; if t.len() <= 4 { return (me, 0) }
        // 表面積の見積もりで分ける
        let (c0, c1) = t.iter().fold(NONE, |b, t| { let c = mid(t); (b.0.min(c), b.1.max(c)) }); const B: usize = 12; let area = |b: (Vec3, Vec3)| { let d = b.1 - b.0; d.x * d.y + d.y * d.z + d.z * d.x };
        let mut best = (f32::MAX, 0, 0.);
        for ax in 0..3 {
            let (o, w) = (c0[ax], c1[ax] - c0[ax]); if w < 1e-5 { continue } let bin = |t: &Tri| (((mid(t)[ax] - o) / w * B as f32) as usize).min(B - 1);
            let mut bs = [(0usize, NONE); B]; for t in t.iter() { let b = &mut bs[bin(t)]; b.0 += 1; b.1 = grow(b.1, t); }
            let join = |a: (usize, (Vec3, Vec3)), b: &(usize, (Vec3, Vec3))| (a.0 + b.0, (a.1.0.min(b.1.0), a.1.1.max(b.1.1)));
            for k in 1..B { let l = bs[..k].iter().fold((0, NONE), join); let r = bs[k..].iter().fold((0, NONE), join); if l.0 == 0 || r.0 == 0 { continue } let c = l.0 as f32 * area(l.1) + r.0 as f32 * area(r.1); if c < best.0 { best = (c, ax, o + w * k as f32 / B as f32); } }
        }
        if best.0 == f32::MAX { return (me, 0) }
        let mut k = 0; for i in 0..t.len() { if mid(&t[i])[best.1] < best.2 { t.swap(i, k); k += 1; } } if k == t.len() { k = 0; } me.ax = best.1; (me, k)
    }
    /// f(三角形, 距離, 重心座標) が true を返すまでたどる。far は f が縮めてよい
    fn walk(&self, o: Vec3, d: Vec3, far: &mut f32, mut f: impl FnMut(&Tri, f32, f32, f32, &mut f32) -> bool) {
        let inv = d.recip(); let mut st = [0u32; 48]; let mut n = 1;
        while n > 0 {
            n -= 1; let i = st[n] as usize; let b = &self.nodes[i]; let (p, q) = ((b.lo - o) * inv, (b.hi - o) * inv); let (a, z) = (p.min(q).max_element().max(0.), p.max(q).min_element().min(*far)); if a > z { continue }
            if b.n > 0 {
                for t in &self.tris[b.at as usize..(b.at + b.n) as usize] {
                    let h = d.cross(t.e2); let det = t.e1.dot(h); if det.abs() < 1e-12 { continue } let k = 1. / det; let s = o - t.a; let u = s.dot(h) * k; if !(0. ..=1.).contains(&u) { continue }
                    let g = s.cross(t.e1); let v = d.dot(g) * k; if v < 0. || u + v > 1. { continue } let r = t.e2.dot(g) * k; if r > 1e-4 && r < *far && f(t, r, u, v, far) { return }
                }
            } else { let (l, r) = (i as u32 + 1, b.at); (st[n], st[n + 1]) = if d[b.ax] > 0. { (r, l) } else { (l, r) }; n += 2; } // 近いほうから
        }
    }
    /// 光がどれだけ届くか。ランプのかさは半分ほど通す
    fn pass(&self, o: Vec3, d: Vec3, mut far: f32) -> f32 { let mut k = 1.; self.walk(o, d, &mut far, |t, _, _, _, _| { if t.glow { k *= 0.55; false } else { k = 0.; true } }); k }
    fn hit(&self, o: Vec3, d: Vec3) -> Option<(&Tri, f32, f32)> { let (mut far, mut best) = (f32::MAX, None); self.walk(o, d, &mut far, |t, r, u, v, far| { *far = r; best = Some((t as *const Tri, u, v)); false }); best.map(|(t, u, v)| (unsafe { &*t }, u, v)) }
}

/// 半球に散らした向き (cos で重みづけ)。どの頂点も同じ向きを使うので、ざらつかない
fn dome(n: usize) -> Vec<Vec3> { (0..n).map(|i| { let u = (i as f32 + 0.5) / n as f32; let a = i as f32 * 2.399963; let r = u.sqrt(); vec3(r * a.cos(), r * a.sin(), (1. - u).sqrt()) }).collect() }
/// 裏で動く計算。手放すと、途中でも打ち切る
pub struct Job<T> { rx: Receiver<T>, stop: Arc<AtomicBool> }
impl<T: Send + 'static> Job<T> {
    pub fn start(f: impl FnOnce(&AtomicBool) -> Option<T> + Send + 'static) -> Job<T> { let (tx, rx) = channel(); let stop = Arc::new(AtomicBool::new(false)); let s = stop.clone(); std::thread::spawn(move || if let Some(x) = f(&s) { tx.send(x).ok(); }); Job { rx, stop } }
    pub fn poll(&self) -> Option<T> { self.rx.try_recv().ok() }
}
impl<T> Drop for Job<T> { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

/// 光を測る用意
struct Probe<'a> { b: &'a Built, lamps: &'a [Lamp], tree: Tree, /** 頂点ごとの測る所 */ from: Vec<Vec3>, lid: f32, threads: usize, stop: &'a AtomicBool }
impl<'a> Probe<'a> {
    fn new(b: &'a Built, lamps: &'a [Lamp], stop: &'a AtomicBool) -> Self {
        // 面の縁では壁や床と重なるので、まわりの面の内側へ少しずらした所で測る
        let mut mid = vec![(Vec3::ZERO, 0f32); b.verts.len()]; for t in b.idx.chunks_exact(3) { let c = t.iter().map(|&i| b.verts[i as usize].p).sum::<Vec3>() / 3.; for &i in t { mid[i as usize].0 += c; mid[i as usize].1 += 1.; } }
        let from = b.verts.iter().zip(&mid).map(|(v, m)| { let d = m.0 / m.1.max(1.) - v.p; v.p + v.n * 0.004 + d.normalize_or_zero() * (d.length() * 0.25).min(0.012) }).collect();
        // 日差しは窓のほか、壁の上からも奥へ差し込む。広い部屋では、壁をその分だけ高いものとして扱い、手前の床に日なたが広がらないようにする
        let sun = sun(); let lid = TOP + sun.y / -sun.x * 2. * (b.half.x - HALF.x);
        Probe { b, lamps, tree: Tree::new(b), from, lid, threads: std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6), stop }
    }
    /// 頂点 list のそれぞれで f を測る。色だけが違う頂点は、まとめて1回で済ませる。打ち切られたら None
    fn each(&self, list: &[usize], f: impl Fn(usize) -> Light + Sync) -> Option<Vec<Light>> {
        let mut seen = HashMap::new(); let mut one: Vec<usize> = vec![]; let k = |v: Vec3, s: f32| (v * s).round().as_ivec3().to_array();
        let of: Vec<u32> = list.iter().map(|&i| *seen.entry((k(self.from[i], 500.), k(self.b.verts[i].n, 50.))).or_insert_with(|| { one.push(i); one.len() as u32 - 1 })).collect(); drop(seen);
        let mut out = vec![Light::default(); one.len()]; let c = one.len().div_ceil(self.threads * 16).max(1); let work = Mutex::new(out.chunks_mut(c).enumerate());
        std::thread::scope(|s| for _ in 0..self.threads { s.spawn(|| while !self.stop.load(Relaxed) { let Some((k, o)) = work.lock().unwrap().next() else { return }; for (i, o) in o.iter_mut().enumerate() { *o = f(one[k * c + i]); } }); }); drop(work);
        (!self.stop.load(Relaxed)).then(|| of.iter().map(|&k| out[k as usize]).collect())
    }
    /// 日差しとランプの直接光
    fn direct(&self, i: usize) -> Light {
        let (p, v, sun, h) = (self.from[i], &self.b.verts[i], sun(), self.b.half); let c = v.n.dot(sun); let mut day = Vec3::ZERO;
        let over = || { let t = ((p.x + h.x) / -sun.x).min((p.z + h.y) / -sun.z); let y = p.y + sun.y * t; y > TOP && y < self.lid };
        if c > 0. && !over() { let (x, y) = v.n.any_orthonormal_pair(); day = SUN * c * [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)].iter().map(|(a, b)| self.tree.pass(p + (x * *a + y * *b) * 0.012, sun, 20.)).sum::<f32>() / 4.; }
        let mut lit = Vec3::ZERO;
        for l in self.lamps { let d = l.at - p; let r2 = d.length_squared().max(l.radius * l.radius); let r = r2.sqrt(); let c = v.n.dot(d) / r; if c <= 0. { continue } let e = l.power * c / (4. * PI * PI * r2); if e > 0.0015 { lit += l.color * e * self.tree.pass(p, d / r, r - 0.02); } }
        [day, lit]
    }
    /// 空の光と、まわりの面での照り返し。glow はその頂点に当たっている光
    fn around(&self, i: usize, dirs: &[Vec3], glow: impl Fn(usize) -> Light) -> Light {
        let (p, m) = (self.from[i], self.b.verts[i].n); let (x, y) = m.any_orthonormal_pair(); let mut s = [Vec3::ZERO; 2];
        for d in dirs { match self.tree.hit(p, x * d.x + y * d.y + m * d.z) { None => { s[0] += SKY; s[1] += DUSK; } Some((t, u, v)) => for (k, w) in [(0, 1. - u - v), (1, u), (2, v)] { let j = t.v[k] as usize; let q = &self.b.verts[j]; let g = glow(j); s[0] += g[0] * q.c * w; s[1] += (g[1] + q.emit * 0.6) * q.c * w; } } }
        s.map(|s| s / dirs.len() as f32)
    }
}
fn sun() -> Vec3 { -vec3(1., -0.80, 0.22).normalize() }
fn add(a: &[Light], b: &[Light]) -> Vec<Light> { a.iter().zip(b).map(|(a, b)| [a[0] + b[0], a[1] + b[1]]).collect() }

/// 部屋全体を焼く。打ち切られたら None
pub fn bake(b: &Built, lamps: &[Lamp], stop: &AtomicBool) -> Option<Vec<Light>> {
    let p = Probe::new(b, lamps, stop); let all: Vec<usize> = (0..b.verts.len()).collect(); let direct = p.each(&all, |i| p.direct(i))?;
    let mut around: Vec<Light> = vec![[SKY * 0.5, DUSK]; all.len()];
    for rays in [16, 64] { let dirs = dome(rays); let last = add(&direct, &around); around = p.each(&all, |i| p.around(i, &dirs, |j| last[j]))?; } // 1回目は粗く、2回目はその結果を使って細かく
    Some(add(&direct, &around))
}
/// 家具が動いたときの、さしあたりの光。boxes (前と今の範囲) のまわりと、そこが影を落とす所だけを測り直し、ほかは light のまま使う。新しく灯ったり消えたりした明かり (moved) は、届く所すべてで測り直す
pub fn relight(b: &Built, lamps: &[Lamp], moved: &[Lamp], boxes: &[(Vec3, Vec3)], light: &[Light], stop: &AtomicBool) -> Option<Vec<Light>> {
    let sun = sun(); const NEAR: f32 = 0.30; const LAMP: f32 = 2.; // 弱い明かりの違いは、全体を焼くときに任せる
    // o から d の向きへ far まで進む間に、箱を通るか
    let through = |o: Vec3, d: Vec3, far: f32| { let inv = d.recip(); boxes.iter().any(|(lo, hi)| { let (p, q) = ((*lo - 0.03 - o) * inv, (*hi + 0.03 - o) * inv); p.min(q).max_element().max(0.) <= p.max(q).min_element().min(far) }) };
    let list: Vec<usize> = (0..b.verts.len()).filter(|&i| { let v = &b.verts[i];
        boxes.iter().any(|(lo, hi)| (*lo - v.p).max(v.p - *hi).max(Vec3::ZERO).length_squared() < NEAR * NEAR) || v.n.dot(sun) > 0. && through(v.p, sun, 20.)
            || lamps.iter().any(|l| { let d = l.at - v.p; let r = d.length(); v.n.dot(d) > 0. && l.power * v.n.dot(d) / r.powi(3).max(1e-3) > LAMP && through(v.p, d / r, r) })
            || moved.iter().any(|l| { let d = l.at - v.p; v.n.dot(d) > 0. && l.power * v.n.dot(d) / d.length().powi(3).max(1e-3) > LAMP }) }).collect();
    let p = Probe::new(b, lamps, stop); let direct = p.each(&list, |i| p.direct(i))?; let mut out = light.to_vec();
    for rays in [8, 20] { let dirs = dome(rays); let around = p.each(&list, |i| p.around(i, &dirs, |j| out[j]))?; for (&i, l) in list.iter().zip(add(&direct, &around)) { out[i] = l; } }
    Some(out)
}

/// 焼いた部屋は覚えておき、次からはすぐ出す
fn cached(l: &Layout) -> Option<PathBuf> {
    let mut h = 0xcbf29ce484222325u64; for b in l.save().to_string().bytes().chain(crate::items::DATA.iter().copied()).chain(*b"v4") { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
    Some(crate::store::folder("XDG_CACHE_HOME", ".cache", "LOCALAPPDATA")?.join(format!("{h:016x}.room")))
}
/// 覚えている部屋の (頂点, 焼いた光)。光は編集を始めるときに使う
fn recall(l: &Layout) -> Option<(Vec<u8>, Vec<u8>)> { let mut d = std::fs::read(cached(l)?).ok()?; let n = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize); let (v, i) = (n(4)?, n(8)?); let m = 12 + v * 16 + i * 4; if !d.starts_with(b"ROOM") || d.len() != m + v * 6 { return None } let g = d.split_off(m); Some((d, g)) }
pub fn load(l: &Layout) -> Option<Vec<u8>> { recall(l).map(|r| r.0) }
pub fn light(l: &Layout) -> Option<Vec<Light>> { let g = recall(l)?.1; Some(g.chunks_exact(6).map(|c| { let f = |o: usize| Vec3::from([c[o], c[o + 1], c[o + 2]].map(|x| { let x = x as f32 / 255.; x * x * 4. })); [f(0), f(3)] }).collect()) }
pub fn store(l: &Layout, mesh: &[u8], light: &[Light]) {
    let Some(p) = cached(l) else { return }; let dir = p.parent().unwrap(); let tmp = p.with_extension(format!("tmp{}", std::process::id())); let mut d = mesh.to_vec(); d.extend(light.iter().flatten().flat_map(|v| v.to_array()).map(|x| ((x / 4.).clamp(0., 1.).sqrt() * 255. + 0.5) as u8));
    if std::fs::create_dir_all(dir).is_err() { return } if std::fs::write(&tmp, d).is_err() || std::fs::rename(&tmp, &p).is_err() { std::fs::remove_file(&tmp).ok(); return }
    // 古いものは消す
    let mut old: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "room")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    old.sort(); for (_, p) in old.iter().rev().skip(8) { std::fs::remove_file(p).ok(); }
}
/// 並べ方から、焼いた部屋を作る (覚えていればそれを使う)。打ち切られたら None
pub fn room(l: &Layout, stop: &AtomicBool) -> Option<Vec<u8>> { if let Some(d) = load(l) { return Some(d) } let b = build(l); let g = bake(&b, &lamps(l), stop)?; let d = encode(&b, |i| g[i]); store(l, &d, &g); Some(d) }

#[cfg(test)]
mod tests {
    use super::*;
    /// いちばん広い部屋でも焼ける。窓から日が差し、手前の床に大きな日なたはできない
    #[test]
    fn bakes_the_widest_room() {
        let l = Layout::builtin("claude").resize(glam::Vec2::splat(crate::items::WIDE)); let b = build(&l); let t = std::time::Instant::now(); let g = bake(&b, &lamps(&l), &AtomicBool::new(false)).unwrap(); println!("4倍 {} 頂点 {:.2?}", b.verts.len(), t.elapsed()); assert!(g.iter().flatten().all(|v| v.is_finite() && v.min_element() >= 0.));
        let floor: Vec<usize> = b.parts[0].0.clone().filter(|&i| b.verts[i].n.y > 0.9 && b.verts[i].p.y.abs() < 0.001).collect(); let sunny = floor.iter().filter(|&&i| g[i][0].x > 1.0).count(); println!("日なた {sunny} / {}", floor.len()); assert!(sunny > 20 && sunny * 5 < floor.len());
    }
    /// 影が落ち、ランプのそばほど明るく、値は壊れていない
    #[test]
    fn bakes_light_and_shadow() {
        for k in ["claude", "fish", "washitsu", "manor"] {
            let l = Layout::builtin(k); let b = build(&l); let t = std::time::Instant::now(); let g = bake(&b, &lamps(&l), &AtomicBool::new(false)).unwrap(); println!("{k} {} 頂点 {:.2?}", b.verts.len(), t.elapsed());
            assert_eq!(g.len(), b.verts.len()); assert!(g.iter().flatten().all(|v| v.is_finite() && v.min_element() >= 0.));
            let floor = |x: f32, z: f32| { let i = b.parts[0].0.clone().filter(|&i| b.verts[i].n.y > 0.9 && b.verts[i].p.y.abs() < 0.001).min_by(|&i, &j| b.verts[i].p.distance(vec3(x, 0., z)).total_cmp(&b.verts[j].p.distance(vec3(x, 0., z)))).unwrap(); g[i] };
            let (under, open) = if k == "fish" { (floor(-1.2, -0.6), floor(-0.3, 1.3)) } else if k == "washitsu" { (floor(1.2, -0.6), floor(-0.9, 1.3)) } else if k == "manor" { (floor(-1.56, -1.79), floor(0.3, 1.5)) } else { (floor(-0.7, -1.5), floor(-0.5, 1.0)) }; assert!(under[0].y < open[0].y * 0.35, "{k} 家具の下 {under:?} 床 {open:?}");
        }
    }
    /// 家具を動かしたら、跡の影はさしあたりの光だけで消え、全体を焼き直したときとほとんど変わらない。古い計算は打ち切れる
    #[test]
    fn relights_where_furniture_was() {
        let go = AtomicBool::new(false); let l = Layout::builtin("claude"); let mut m = l.clone(); let i = m.0.iter().position(|p| p.info().id == "bookshelf_low" || p.info().name == "Low Bookshelf").unwrap(); let kids = m.riders(i); let by = vec3(1.6, 0., 0.); for k in kids.into_iter().chain([i]) { m.0[k].at += by; }
        let (a, b) = (build(&l), build(&m)); let old = bake(&a, &lamps(&l), &go).unwrap(); let want = bake(&b, &lamps(&m), &go).unwrap(); let (boxes, moved) = l.changes(&m); assert!(!boxes.is_empty() && l.changes(&l).0.is_empty());
        let t = std::time::Instant::now(); let got = relight(&b, &lamps(&m), &moved, &boxes, &old, &go).unwrap(); println!("照らし直し {:.2?}", t.elapsed());
        let (lo, hi) = l.0[i].span(); let under: Vec<usize> = b.parts[0].0.clone().filter(|&k| { let q = l.0[i].inside(glam::vec2(b.verts[k].p.x, b.verts[k].p.z)); b.verts[k].p.y < 1.2 && q.x > lo.x + 0.1 && q.x < hi.x - 0.1 && q.y > lo.z - 0.1 && q.y < hi.z }).collect(); assert!(under.len() > 5);
        let sum = |g: &[Light]| under.iter().map(|&k| g[k][0].y).sum::<f32>() / under.len() as f32; let (o, g, w) = (sum(&old), sum(&got), sum(&want)); println!("跡の明るさ 前 {o:.3} さしあたり {g:.3} 本番 {w:.3}"); assert!(o < w * 0.5 && (g - w).abs() < w * 0.15);
        let stop = AtomicBool::new(true); assert!(bake(&b, &lamps(&m), &stop).is_none() && relight(&b, &lamps(&m), &moved, &boxes, &old, &stop).is_none());
    }
}
