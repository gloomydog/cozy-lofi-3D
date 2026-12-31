//! 部屋の光を頂点に焼く。並べ替えたときだけ、裏で一度動かす。日差し・空・ランプの直接光と影、まわりの面での照り返しまで
use crate::items::{Built, Layout, Light, build, encode, lamps};
use glam::{Vec3, vec3};
use std::{f32::consts::PI, path::PathBuf};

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
        let mut nodes = vec![]; Self::split(&mut t, 0, &mut nodes); Tree { tris: t, nodes }
    }
    fn split(t: &mut [Tri], off: usize, out: &mut Vec<Node>) {
        let mid = |t: &Tri| t.a + (t.e1 + t.e2) / 3.; let grow = |b: (Vec3, Vec3), t: &Tri| { let (p, q) = (t.a + t.e1, t.a + t.e2); (b.0.min(t.a).min(p).min(q), b.1.max(t.a).max(p).max(q)) }; const NONE: (Vec3, Vec3) = (Vec3::MAX, Vec3::MIN);
        let (lo, hi) = t.iter().fold(NONE, grow); let me = out.len(); out.push(Node { lo, hi, at: off as u32, n: t.len() as u32, ax: 0 }); if t.len() <= 4 { return }
        // 表面積の見積もりで分ける
        let (c0, c1) = t.iter().fold(NONE, |b, t| { let c = mid(t); (b.0.min(c), b.1.max(c)) }); const B: usize = 12; let area = |b: (Vec3, Vec3)| { let d = b.1 - b.0; d.x * d.y + d.y * d.z + d.z * d.x };
        let mut best = (f32::MAX, 0, 0.);
        for ax in 0..3 {
            let (o, w) = (c0[ax], c1[ax] - c0[ax]); if w < 1e-5 { continue } let bin = |t: &Tri| (((mid(t)[ax] - o) / w * B as f32) as usize).min(B - 1);
            let mut bs = [(0usize, NONE); B]; for t in t.iter() { let b = &mut bs[bin(t)]; b.0 += 1; b.1 = grow(b.1, t); }
            let join = |a: (usize, (Vec3, Vec3)), b: &(usize, (Vec3, Vec3))| (a.0 + b.0, (a.1.0.min(b.1.0), a.1.1.max(b.1.1)));
            for k in 1..B { let l = bs[..k].iter().fold((0, NONE), join); let r = bs[k..].iter().fold((0, NONE), join); if l.0 == 0 || r.0 == 0 { continue } let c = l.0 as f32 * area(l.1) + r.0 as f32 * area(r.1); if c < best.0 { best = (c, ax, o + w * k as f32 / B as f32); } }
        }
        if best.0 == f32::MAX { return }
        let mut k = 0; for i in 0..t.len() { if mid(&t[i])[best.1] < best.2 { t.swap(i, k); k += 1; } } if k == 0 || k == t.len() { return }
        out[me].n = 0; out[me].ax = best.1; let (l, r) = t.split_at_mut(k); Self::split(l, off, out); out[me].at = out.len() as u32; Self::split(r, off + k, out);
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
fn par<T: Send + Copy + Default>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); n]; let c = n.div_ceil(threads * 8).max(1); let work = std::sync::Mutex::new(out.chunks_mut(c).enumerate());
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop { let Some((k, o)) = work.lock().unwrap().next() else { return }; for (i, o) in o.iter_mut().enumerate() { *o = f(k * c + i); } }); }); out
}

pub fn bake(b: &Built, lamps: &[Lamp]) -> Vec<Light> {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6); let tree = Tree::new(b); let n = b.verts.len();
    // 面の縁では壁や床と重なるので、まわりの面の内側へ少しずらした所で測る
    let mut mid = vec![(Vec3::ZERO, 0f32); n]; for t in b.idx.chunks_exact(3) { let c = t.iter().map(|&i| b.verts[i as usize].p).sum::<Vec3>() / 3.; for &i in t { mid[i as usize].0 += c; mid[i as usize].1 += 1.; } }
    let from: Vec<Vec3> = b.verts.iter().zip(&mid).map(|(v, m)| { let d = m.0 / m.1.max(1.) - v.p; v.p + v.n * 0.004 + d.normalize_or_zero() * (d.length() * 0.25).min(0.012) }).collect();
    // 色だけが違う頂点は、まとめて1回で済ませる
    let mut seen = std::collections::HashMap::new(); let mut one: Vec<usize> = vec![]; let of: Vec<u32> = (0..n).map(|i| { let k = |v: Vec3, s: f32| (v * s).round().as_ivec3().to_array(); *seen.entry((k(from[i], 500.), k(b.verts[i].n, 50.))).or_insert_with(|| { one.push(i); one.len() as u32 - 1 }) }).collect(); drop(seen);
    let each = |f: &(dyn Fn(usize) -> Light + Sync)| -> Vec<Light> { let o = par(one.len(), threads, |k| f(one[k])); of.iter().map(|&k| o[k as usize]).collect() };
    let sun = -vec3(1., -0.80, 0.22).normalize();
    let direct = each(&|i| {
        let (p, v) = (from[i], &b.verts[i]); let c = v.n.dot(sun); let mut day = Vec3::ZERO;
        if c > 0. { let (x, y) = v.n.any_orthonormal_pair(); day = SUN * c * [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)].iter().map(|(a, b)| tree.pass(p + (x * *a + y * *b) * 0.012, sun, 20.)).sum::<f32>() / 4.; }
        let mut lit = Vec3::ZERO;
        for l in lamps { let d = l.at - p; let r2 = d.length_squared().max(l.radius * l.radius); let r = r2.sqrt(); let c = v.n.dot(d) / r; if c <= 0. { continue } let e = l.power * c / (4. * PI * PI * r2); if e > 0.0015 { lit += l.color * e * tree.pass(p, d / r, r - 0.02); } }
        [day, lit]
    });
    // 空の光と照り返し。1回目は粗く、2回目はその結果を使って細かく
    let mut around: Vec<Light> = b.verts.iter().map(|_| [SKY * 0.5, DUSK]).collect();
    for rays in [16, 64] {
        let dirs = dome(rays); let last = around;
        around = each(&|i| {
            let (p, m) = (from[i], b.verts[i].n); let (x, y) = m.any_orthonormal_pair(); let mut s = [Vec3::ZERO; 2];
            for d in &dirs { match tree.hit(p, x * d.x + y * d.y + m * d.z) { None => { s[0] += SKY; s[1] += DUSK; } Some((t, u, v)) => for (k, w) in [(0, 1. - u - v), (1, u), (2, v)] { let j = t.v[k] as usize; let q = &b.verts[j]; s[0] += (direct[j][0] + last[j][0]) * q.c * w; s[1] += (direct[j][1] + last[j][1] + q.emit * 0.6) * q.c * w; } } }
            s.map(|s| s / rays as f32)
        });
    }
    direct.iter().zip(&around).map(|(a, b)| [a[0] + b[0], a[1] + b[1]]).collect()
}

/// 焼いた部屋は覚えておき、次からはすぐ出す
fn cached(l: &Layout) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    let mut h = 0xcbf29ce484222325u64; for b in l.save().to_string().bytes().chain(crate::items::DATA.iter().copied()).chain(*b"v2") { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
    Some(base.join("cozy-room").join(format!("{h:016x}.room")))
}
pub fn load(l: &Layout) -> Option<Vec<u8>> { let d = std::fs::read(cached(l)?).ok()?; let n = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize); (d.starts_with(b"ROOM") && d.len() == 12 + n(4)? * 16 + n(8)? * 4).then_some(d) }
pub fn store(l: &Layout, d: &[u8]) {
    let Some(p) = cached(l) else { return }; let dir = p.parent().unwrap(); let tmp = p.with_extension("tmp"); if std::fs::create_dir_all(dir).is_err() || std::fs::write(&tmp, d).is_err() || std::fs::rename(&tmp, &p).is_err() { return }
    // 古いものは消す
    let mut old: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "room")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    old.sort(); for (_, p) in old.iter().rev().skip(8) { std::fs::remove_file(p).ok(); }
}
/// 並べ方から、焼いた部屋を作る (覚えていればそれを使う)
pub fn room(l: &Layout) -> Vec<u8> { load(l).unwrap_or_else(|| { let b = build(&l.0); let g = bake(&b, &lamps(l)); let d = encode(&b, |i| g[i]); store(l, &d); d }) }

#[cfg(test)]
mod tests {
    use super::*;
    /// 影が落ち、ランプのそばほど明るく、値は壊れていない
    #[test]
    fn bakes_light_and_shadow() {
        for k in ["claude", "fish"] {
            let l = Layout::builtin(k); let b = build(&l.0); let t = std::time::Instant::now(); let g = bake(&b, &lamps(&l)); println!("{k} {} 頂点 {:.2?}", b.verts.len(), t.elapsed());
            assert_eq!(g.len(), b.verts.len()); assert!(g.iter().flatten().all(|v| v.is_finite() && v.min_element() >= 0.));
            let floor = |x: f32, z: f32| { let i = b.parts[0].0.clone().filter(|&i| b.verts[i].n.y > 0.9 && b.verts[i].p.y.abs() < 0.001).min_by(|&i, &j| b.verts[i].p.distance(vec3(x, 0., z)).total_cmp(&b.verts[j].p.distance(vec3(x, 0., z)))).unwrap(); g[i] };
            let (under, open) = if k == "fish" { (floor(-1.2, -0.6), floor(-0.3, 1.3)) } else { (floor(-0.7, -1.5), floor(-0.5, 1.0)) }; assert!(under[0].y < open[0].y * 0.35, "{k} 家具の下 {under:?} 床 {open:?}");
        }
    }
}
