//! 部屋の箱 (床・壁・縁) と電飾。様式は3つ (板張り・和室・貴族の部屋)。広さと窓の穴に合わせて、その場で形を作る
use crate::{bake::Lamp, items::{Placed, TOP, Vert, linear}};
use glam::{Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

const T: f32 = 0.10; // 壁の厚み
/// 部屋の様式ごとの違い。rail は壁を横に通る材の下と上の高さ (腰板の見切り、和室なら長押)
struct Style { rail: [f32; 2], base: f32, /** 腰板があるか */ panels: bool, /** 縦縞 */ stripes: bool }
#[derive(Clone, Copy, PartialEq)]
enum Look { Cozy, Washitsu, Manor }
impl Look { fn of(id: &str) -> Look { match id { "shell_washitsu" => Look::Washitsu, "shell_manor" => Look::Manor, _ => Look::Cozy } } fn style(self) -> Style { match self { Look::Cozy => Style { rail: [0.70, 0.745], base: BASE, panels: true, stripes: true }, Look::Washitsu => Style { rail: [2.12, 2.20], base: 0.045, panels: false, stripes: false }, Look::Manor => Style { rail: [0.93, 0.985], base: 0.14, panels: true, stripes: false } } } }
const BASE: f32 = 0.09; // 床の縁の高さ
const FINE: f32 = 0.085; // 光のむらを拾う分割の細かさ
/// 壁に開ける穴: 左の壁か、壁に沿った範囲と高さの範囲 [u0,u1,y0,y1] (世界の座標)
pub struct Hole { pub left: bool, pub r: [f32; 4] }
/// 頂点と三角形をためる所
pub struct Mesh<'a> { pub verts: &'a mut Vec<Vert>, pub idx: &'a mut Vec<u32> }
/// いつも同じになる、でたらめな数 0〜1
fn chance(a: usize, b: usize) -> f32 { let mut h = (a as u64 * 7919 + b as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15); h ^= h >> 31; h = h.wrapping_mul(0xBF58476D1CE4E5B9); h ^= h >> 29; (h >> 40) as f32 / (1u64 << 24) as f32 }
fn split(len: f32, step: f32) -> usize { (len / step).round().max(1.) as usize }
impl Mesh<'_> {
    fn quad(&mut self, q: [Vec3; 4], c: Vec3) { self.grid(q[0], q[1] - q[0], q[3] - q[0], 1, 1, c) }
    /// p から u と v の向きに張る板。表は u×v の側
    fn grid(&mut self, p: Vec3, u: Vec3, v: Vec3, nu: usize, nv: usize, c: Vec3) {
        let (o, n) = (self.verts.len() as u32, u.cross(v).normalize_or_zero()); let w = nu as u32 + 1;
        for j in 0..=nv { for i in 0..=nu { self.verts.push(Vert::new(p + u * (i as f32 / nu as f32) + v * (j as f32 / nv as f32), n, c, 0.)); } }
        for j in 0..nv as u32 { for i in 0..nu as u32 { let a = o + j * w + i; self.idx.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]); } }
    }
    /// 箱。skip: 作らない面 (x X y Y z Z の小文字が小さい側)。e: 角の面取り
    fn slab(&mut self, a: Vec3, b: Vec3, c: Vec3, skip: &str, e: f32) {
        let n = |l: f32| ((l.abs() / 0.2).ceil() as usize).clamp(1, 40); let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z); let d = (b - a - Vec3::splat(2. * e)).max(Vec3::ZERO); let (i, j) = (a + e, b - e);
        for (s, p, u, v) in [('X', vec3(b.x, i.y, j.z), -z * d.z, y * d.y), ('x', vec3(a.x, i.y, i.z), z * d.z, y * d.y), ('Y', vec3(i.x, b.y, j.z), x * d.x, -z * d.z), ('y', vec3(i.x, a.y, i.z), x * d.x, z * d.z), ('Z', vec3(i.x, i.y, b.z), x * d.x, y * d.y), ('z', vec3(j.x, i.y, a.z), -x * d.x, y * d.y)] {
            if !skip.contains(s) { self.grid(p, u, v, n(u.length()), n(v.length()), c); }
        }
        if e <= 0. { return }
        // 上の手前と右、たての角、手前と右の下
        self.quad([vec3(i.x, j.y, b.z), vec3(j.x, j.y, b.z), vec3(j.x, b.y, j.z), vec3(i.x, b.y, j.z)], c); self.quad([vec3(b.x, j.y, j.z), vec3(b.x, j.y, i.z), vec3(j.x, b.y, i.z), vec3(j.x, b.y, j.z)], c);
        self.quad([vec3(j.x, i.y, b.z), vec3(b.x, i.y, j.z), vec3(b.x, j.y, j.z), vec3(j.x, j.y, b.z)], c); self.quad([vec3(i.x, a.y, j.z), vec3(j.x, a.y, j.z), vec3(j.x, i.y, b.z), vec3(i.x, i.y, b.z)], c); self.quad([vec3(j.x, a.y, j.z), vec3(j.x, a.y, i.z), vec3(b.x, i.y, i.z), vec3(b.x, i.y, j.z)], c);
        self.quad([vec3(i.x, i.y, b.z), vec3(i.x, j.y, b.z), vec3(a.x, j.y, j.z), vec3(a.x, i.y, j.z)], c); self.quad([vec3(b.x, i.y, i.z), vec3(j.x, i.y, a.z), vec3(j.x, j.y, a.z), vec3(b.x, j.y, i.z)], c); // 反対の端の角
    }
    /// 壁に貼る細長い模様。左右の縁の点を、根元から順に
    fn petal(&mut self, e: [[Vec3; 2]; 6], n: Vec3, c: Vec3) { let o = self.verts.len() as u32; for p in e.iter().flatten() { self.verts.push(Vert::new(*p, n, c, 0.)); } let front = (e[1][1] - e[1][0]).cross(e[2][0] - e[1][0]).dot(n) > 0.; for i in 0..5 { let a = o + i * 2; self.idx.extend(if front { [a, a + 1, a + 3, a, a + 3, a + 2] } else { [a, a + 3, a + 1, a, a + 2, a + 3] }); } }
    fn tube(&mut self, pts: &[Vec3], r: f32, n: u32, c: Vec3) {
        let o = self.verts.len() as u32;
        for (i, p) in pts.iter().enumerate() { let d = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize(); let a = d.cross(Vec3::Y).normalize(); let b = d.cross(a); for j in 0..n { let (s, k) = (TAU * j as f32 / n as f32).sin_cos(); let m = a * k + b * s; self.verts.push(Vert::new(*p + m * r, m, c, 0.)); } }
        for i in 0..pts.len() as u32 - 1 { for j in 0..n { let (a, b) = (o + i * n + j, o + i * n + (j + 1) % n); self.idx.extend([a, b, b + n, a, b + n, a + n]); } }
    }
    fn ball(&mut self, p: Vec3, r: Vec3, nu: u32, nv: u32, c: Vec3, emit: f32) {
        let o = self.verts.len() as u32;
        for j in 0..=nv { let (a, b) = (PI * j as f32 / nv as f32).sin_cos(); for i in 0..nu { let (s, k) = (TAU * i as f32 / nu as f32).sin_cos(); let n = vec3(a * k, -b, -a * s); self.verts.push(Vert::new(p + n * r, (n / r).normalize(), c, emit)); } }
        for j in 0..nv { for i in 0..nu { let (a, b) = (o + j * nu + i, o + j * nu + (i + 1) % nu); if j > 0 { self.idx.extend([a, b, b + nu]); } if j + 1 < nv { self.idx.extend([a, b + nu, a + nu]); } } }
    }
}

/// 床板。奥から順に並べ、長さは板ごとに違う
fn planks(m: &mut Mesh, half: Vec2, floor: Vec3) {
    let (w, d) = (half.x, half.y);
    let n = split(2. * d, 0.243); let b = 2. * d / n as f32; let g = 0.006;
    for i in 0..n {
        let z = -d + (i + 1) as f32 * b; let (mut x, mut k) = (-w, 0);
        while x < w - 1e-3 { let next = x + 0.75 + 1.35 * chance(i, k); let next = if next > w - 0.4 { w } else { next }; m.grid(vec3(x + g / 2., 0., z - g / 2.), Vec3::X * (next - x - g), Vec3::Z * (g - b), split(next - x, 0.075).max(2), 3, floor * (0.90 + 0.20 * chance(i, k + 50))); x = next; k += 1; }
    }
}
/// 畳。8畳の広さなら、4つの角が集まらない敷き方。ほかの広さでは半畳ずつずらして並べる
fn tatami(m: &mut Mesh, half: Vec2, mat: Vec3, edge: Vec3) {
    let (nx, nz) = (split(2. * half.x, 1.7), split(2. * half.y, 0.85)); let (a, b) = (half.x / nx as f32, 2. * half.y / nz as f32); let mut all: Vec<[usize; 4]> = vec![]; // 半畳の升目での [x, z, 幅, 奥行き]
    if (nx, nz) == (2, 4) { all.extend([[0, 0, 2, 1], [2, 0, 2, 1], [0, 1, 1, 2], [1, 1, 2, 1], [3, 1, 1, 2], [1, 2, 2, 1], [0, 3, 2, 1], [2, 3, 2, 1]]); }
    else { for j in 0..nz { if j % 2 == 0 { all.extend((0..nx).map(|i| [i * 2, j, 2, 1])); } else { all.push([0, j, 1, 1]); all.extend((1..nx).map(|i| [i * 2 - 1, j, 2, 1])); all.push([2 * nx - 1, j, 1, 1]); } } }
    for (k, [x, z, nw, nd]) in all.into_iter().enumerate() {
        let g = 0.003; let (x0, z0) = (x as f32 * a - half.x + g, z as f32 * b - half.y + g); let (lx, lz) = (nw as f32 * a - 2. * g, nd as f32 * b - 2. * g); let along = nd == 1; let (len, wide) = if along { (lx, lz) } else { (lz, lx) }; let c = mat * (0.95 + 0.10 * chance(k, 3));
        // s: 長いほうに沿った向き、t: 幅の向き。表が上を向く順に張る
        let mut strip = |t0: f32, t1: f32, c: Vec3| { let n = split(len, 0.08); if along { m.grid(vec3(x0, 0., z0 + t1), Vec3::X * len, Vec3::Z * (t0 - t1), n, 1, c); } else { m.grid(vec3(x0 + t0, 0., z0 + len), Vec3::X * (t1 - t0), Vec3::Z * -len, 1, n, c); } };
        let h = 0.036; strip(0., h, edge); strip(wide - h, wide, edge); let n = 12; let u = (wide - 2. * h) / n as f32; for i in 0..n { strip(h + i as f32 * u, h + (i + 1) as f32 * u, c * if i % 2 == 0 { 1.03 } else { 0.96 }); } // い草の目
    }
}
/// 寄木の床。4枚ずつ向きを変えた升目
fn parquet(m: &mut Mesh, half: Vec2, floor: Vec3) {
    let (nx, nz) = (split(2. * half.x, 0.425), split(2. * half.y, 0.425)); let (a, b) = (2. * half.x / nx as f32, 2. * half.y / nz as f32); let g = 0.004;
    for j in 0..nz { for i in 0..nx { let (x, z) = (i as f32 * a - half.x, j as f32 * b - half.y); for k in 0..4 {
        let c = floor * (0.84 + 0.30 * chance(j * 64 + i, k)); let t = k as f32 / 4.;
        if (i + j) % 2 == 0 { let d = b / 4.; m.grid(vec3(x + g / 2., 0., z + t * b + d - g / 2.), Vec3::X * (a - g), Vec3::Z * (g - d), 5, 1, c); } else { let d = a / 4.; m.grid(vec3(x + t * a + g / 2., 0., z + b - g / 2.), Vec3::X * (d - g), Vec3::Z * (g - b), 1, 5, c); }
    } } }
}

/// 床と壁。half は部屋の内側の幅と奥行きの半分
pub fn room(m: &mut Mesh, p: &Placed, half: Vec2, holes: &[Hole]) {
    let look = Look::of(&p.info().id); let st = look.style(); let [wall, wall2, floor, panel, trim] = [0, 1, 2, 3, 4].map(|i| linear(p.color(i))); let (w, d) = (half.x, half.y); let side = if look == Look::Washitsu { trim } else { panel } * 0.90;
    match look { Look::Cozy => planks(m, half, floor), Look::Washitsu => tatami(m, half, floor, panel), Look::Manor => parquet(m, half, floor) }
    m.grid(vec3(-w, -0.006, d), Vec3::X * 2. * w, Vec3::Z * -2. * d, split(w, 0.21), split(d, 0.21), floor * 0.35);
    m.slab(vec3(-w - T, -0.16, -d - T), vec3(w + 0.02, -0.007, d + 0.02), side, "", 0.012); // 台座
    for left in [true, false] {
        let len = if left { 2. * d } else { 2. * w }; let start = if left { -d } else { -w }; let mine: Vec<[f32; 4]> = holes.iter().filter(|h| h.left == left).map(|h| [h.r[0] - start, h.r[1] - start, h.r[2], h.r[3]]).collect();
        // s: 隅からの長さ、y: 高さ、o: 壁の面から部屋の内側へ
        let at = |s: f32, y: f32, o: f32| if left { vec3(-w + o, y, -d + s) } else { vec3(-w + s, y, -d + o) };
        // 縞と腰板と窓の縁で切り分け、窓に当たる所だけを抜く。縁の板や窓枠に隠れる所も切り分けて、その影が見える所へにじまないようにする
        let cuts = |mut v: Vec<f32>, end: f32| { v.retain(|x| *x > 1e-3 && *x < end - 1e-3); v.extend([0., end]); v.sort_by(f32::total_cmp); v.dedup_by(|a, b| (*a - *b).abs() < 1e-3); v };
        let edge = |a: f32, b: f32| [a - 0.05, a, b, b + 0.05]; let (posts, frames) = (split(len, 1.7), split(len, 0.57));
        let lines: Vec<f32> = match look { Look::Cozy => (1..(len / 0.17) as usize + 1).map(|i| i as f32 * 0.17).collect(), Look::Washitsu => (0..=posts).flat_map(|i| { let c = (i as f32 * len / posts as f32).clamp(0.045, len - 0.045); [c - 0.045, c + 0.045] }).collect(), Look::Manor => (0..frames).flat_map(|i| { let (a, b) = (i as f32 * len / frames as f32 + 0.06, (i + 1) as f32 * len / frames as f32 - 0.06); [a, a + 0.022, b - 0.022, b] }).collect() };
        let us = cuts(lines.into_iter().chain(mine.iter().flat_map(|h| edge(h[0], h[1]))).collect(), len); let ys = cuts(mine.iter().flat_map(|h| edge(h[2], h[3])).chain([st.base, st.rail[0], (st.rail[0] + st.rail[1]) / 2., st.rail[1]]).chain(if look == Look::Manor { vec![st.base + 0.07, st.base + 0.092, st.rail[0] - 0.092, st.rail[0] - 0.07, TOP - 0.15] } else { vec![] }).collect(), TOP);
        let open = |s: f32, y: f32| mine.iter().any(|h| s > h[0] && s < h[1] && y > h[2] && y < h[3]);
        let (ou, oy) = (cuts(mine.iter().flat_map(|h| [h[0], h[1]]).collect(), len), cuts(mine.iter().flat_map(|h| [h[2], h[3]]).collect(), TOP)); // 外側の面は見えないが、光をさえぎる
        for u in ou.windows(2) { for y in oy.windows(2) { if !open((u[0] + u[1]) / 2., (y[0] + y[1]) / 2.) { m.quad([at(u[0], y[0], -T), at(u[1], y[0], -T), at(u[1], y[1], -T), at(u[0], y[1], -T)], side); } } }
        for u in us.windows(2) { for y in ys.windows(2) {
            let (c, k) = ((u[0] + u[1]) / 2., (y[0] + y[1]) / 2.); if open(c, k) { continue }
            let paint = if k < (st.rail[0] + st.rail[1]) / 2. { if st.panels { panel } else { wall } } else if if st.stripes { (c / 0.17) as usize % 2 == 0 } else { !st.panels } { wall2 } else { wall }; let (a, b) = if left { (u[1], u[0]) } else { (u[0], u[1]) };
            m.grid(at(a, y[0], 0.), at(b, y[0], 0.) - at(a, y[0], 0.), Vec3::Y * (y[1] - y[0]), split(u[1] - u[0], FINE), split(y[1] - y[0], FINE), paint);
        } }
        let mut bar = |s0: f32, s1: f32, y0: f32, y1: f32, o0: f32, o1: f32, c: Vec3, e: f32| { let (a, b) = (at(s0, y0, o0), at(s1, y1, o1)); m.slab(a, b, c, if o1 > 0. { "xz" } else if left { "xXzy" } else { "zZxy" }, e) };
        bar(-T, len, 0., TOP, -T, 0., side, 0.); // 厚み (端と上だけが見える)
        // 腰板と床の縁は、窓のところで切る
        for (y0, y1, o, c) in [(st.rail[0], st.rail[1], 0.022, trim), (0., st.base, 0.02, trim)] { let mut s = 0.; let mut gaps: Vec<_> = mine.iter().filter(|h| h[2] < y1 && h[3] > y0).collect(); gaps.sort_by(|a, b| a[0].total_cmp(&b[0])); for h in gaps { if h[0] > s { bar(s, h[0], y0, y1, 0., o, c, 0.); } s = s.max(h[1]); } if s < len { bar(s, len, y0, y1, 0., o, c, 0.); } }
        bar(-T, len, TOP - 0.06, TOP + 0.02, -T, 0.03, trim, 0.008);
        let clear = |s0: f32, s1: f32, y0: f32, y1: f32| mine.iter().all(|h| s1 < h[0] - 0.06 || s0 > h[1] + 0.06 || y1 < h[2] - 0.06 || y0 > h[3] + 0.06);
        match look {
            Look::Cozy => {}
            Look::Washitsu => { // 柱。窓に当たる所は切る
                let n = posts; let r = 0.045; for i in 0..=n { let c = (i as f32 * len / n as f32).clamp(r, len - r); let mut y = 0.; let mut gaps: Vec<_> = mine.iter().filter(|h| h[0] - 0.05 < c + r && h[1] + 0.05 > c - r).collect(); gaps.sort_by(|a, b| a[2].total_cmp(&b[2])); for h in gaps { if h[2] - 0.05 > y { bar(c - r, c + r, y, h[2] - 0.05, 0., 0.016, trim, 0.); } y = y.max(h[3] + 0.05); } if y < TOP { bar(c - r, c + r, y, TOP - 0.06, 0., 0.016, trim, 0.); } }
            }
            Look::Manor => { // 腰板の額縁、天井ぎわの飾り、壁紙の模様
                let n = frames; let u = len / n as f32; let (y0, y1) = (st.base + 0.07, st.rail[0] - 0.07);
                for i in 0..n { let (a, b) = (i as f32 * u + 0.06, (i + 1) as f32 * u - 0.06); if !clear(a, b, y0, y1) { continue } let e = 0.022; for (s0, s1, a0, a1) in [(a, b, y0, y0 + e), (a, b, y1 - e, y1), (a, a + e, y0 + e, y1 - e), (b - e, b, y0 + e, y1 - e)] { bar(s0, s1, a0, a1, 0., 0.010, panel, 0.); } }
                bar(0., len, TOP - 0.15, TOP - 0.06, 0., 0.018, panel, 0.); let n = split(len, 0.085); for i in 0..n { let c = (i as f32 + 0.5) * len / n as f32; bar(c - 0.021, c + 0.021, TOP - 0.10, TOP - 0.06, 0.018, 0.034, panel, 0.); }
                // ダマスク柄: しずく形の花びらと、まわりの葉
                let n = split(len, 0.34); let u = len / n as f32; let (lo, hi) = (st.rail[1] + 0.14, TOP - 0.28); let rows = split(hi - lo, 0.30);
                for j in 0..=rows { for i in 0..n { let c = (i as f32 + if j % 2 == 0 { 0.5 } else { 0. }) * u; if c < 0.1 { continue } let y = lo + (hi - lo) * j as f32 / rows as f32; if !clear(c - 0.09, c + 0.09, y - 0.13, y + 0.13) { continue }
                    for (dx, dy, l, r, a) in [(0., -0.045, 0.145, 0.034, 0f32), (0., -0.03, 0.10, 0.022, 0.85), (0., -0.03, 0.10, 0.022, -0.85), (0., -0.055, 0.065, 0.016, 2.5), (0., -0.055, 0.065, 0.016, -2.5)] { let (sn, cs) = a.sin_cos(); m.petal([-1., -0.55, -0.1, 0.35, 0.75, 1.].map(|t: f32| { let (q, v) = ((t + 1.) / 2. * l, r * (1. - t * t).max(0.).sqrt() * (1. - 0.35 * t)); [-v, v].map(|v| at(c + dx + v * cs + q * sn, y + dy + q * cs - v * sn, 0.0012)) }), if left { Vec3::X } else { Vec3::Z }, wall2); } } }
            }
        }
    }
}

/// 電飾: 2つの壁の上をたるませて渡す。壁1.65mごとに2たるみ
fn garland(half: Vec2) -> [(Vec3, Vec3, Vec3, f32); 2] { let (w, d) = (half.x, half.y); let y = 3.17; [(vec3(-w + 0.06, y, -d + 0.05), vec3(w - 0.02, y, -d + 0.05), Vec3::Z), (vec3(-w + 0.05, y, d - 0.02), vec3(-w + 0.05, y, -d + 0.06), Vec3::X)].map(|(a, b, n)| (a, b, n, (a.distance(b) / 0.83).round().max(1.))) }
fn sag((a, b, _, k): (Vec3, Vec3, Vec3, f32), t: f32) -> Vec3 { a.lerp(b, t) - Vec3::Y * 0.13 * (1. - (2. * (t * k).fract() - 1.).powi(2)) }
pub fn lights(m: &mut Mesh, p: &Placed, half: Vec2) {
    let c = linear(p.color(0));
    for g in garland(half) {
        let n = g.3 as usize * 10; let pts: Vec<Vec3> = (0..=n).map(|i| sag(g, i as f32 / n as f32 * 0.99999)).collect(); m.tube(&pts, 0.003, 4, vec3(0.069, 0.042, 0.030));
        let n = g.3 as usize * 5; for i in 0..n { m.ball(sag(g, (i as f32 + 0.5) / n as f32) - Vec3::Y * 0.022, vec3(0.013, 0.019, 0.013), 6, 4, c, 1.3); }
    }
}
pub fn light_lamps(half: Vec2, color: Vec3) -> Vec<Lamp> { garland(half).into_iter().flat_map(|g| { let n = (g.3 * 2.5).round(); (0..n as usize).map(move |i| Lamp { at: sag(g, (i as f32 + 0.5) / n) + g.2 * 0.13 - Vec3::Y * 0.04, power: 0.46, radius: 0.05, color }) }).collect() }
