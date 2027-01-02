//! 家具のカタログと、部屋の並べ方。部屋の頂点を組み立て、どこを歩けて何ができるかも、並べ方から決める
use crate::{bake::Lamp, cast::{Cast, Seat, Spot}, shell};
use glam::{Vec2, Vec3, vec2, vec3};
use serde_json::{Value, json};
use std::{f32::consts::PI, sync::OnceLock};

pub static DATA: &[u8] = include_bytes!("../assets/items.bin"); // tools/build_items.sh が作る
const VS: usize = 16; // pos i16x3 (9000/m) | normal i8x3 | 色の平方根 u8x3 | slot | そよぎ | 寝息 | 発光 (100分の1)
/// 部屋の内側の幅と奥行きの半分。いちばん狭いときと、いちばん広いとき (面積で4倍)
pub const HALF: Vec2 = vec2(1.7, 1.7);
pub const WIDE: f32 = 3.4;
pub const TOP: f32 = 3.4;
pub type Rgb = [u8; 3];

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Mount { Floor, Small, Wall, Fixed }
pub struct Item {
    pub id: String, pub name: String, pub cat: String, pub mount: Mount,
    /// 塗り替えられる所の名前と、もとの色
    pub slots: Vec<(String, Rgb)>,
    pub lo: Vec3, pub hi: Vec3, v: (usize, usize), i: (usize, usize),
    /// 歩けない範囲、小物を置ける面 ([x0,x1,z0,z1] と高さ)
    solid: Vec<[f32; 4]>, pub tops: Vec<([f32; 4], f32)>,
    lamps: Vec<(Vec3, f32, f32, Vec3)>, /** 明かりの色を決める slot */ glow: usize,
    steam: Vec<(Vec3, f32)>, clock: Option<Vec3>, /** 窓なら、壁に開ける穴の半分 */ pub hole: Option<Vec2>, using: Option<Use>,
}
impl Item { /** 部屋の箱か。様式ごとに1つずつある */ pub fn is_shell(&self) -> bool { self.id.starts_with("shell") } }
struct Use { kind: &'static str, seat: Option<Seat>, exits: Vec<Vec2>, desk: Option<([f32; 4], f32)> }
const KINDS: [&str; 9] = ["bed", "bag", "soft", "desk", "shelf", "counter", "fridge", "cat", "floor"];
const NO_SOLID: [f32; 4] = [0.; 4];

pub fn hex(s: &str) -> Option<Rgb> { let n = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?; Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]) }
pub fn unhex(c: Rgb) -> String { format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
pub fn linear(c: Rgb) -> Vec3 { Vec3::from(c.map(|c| { let c = c as f32 / 255.; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } })) }

/// カタログ。最初に使うときに見出しだけ読む
pub fn catalog() -> &'static [Item] {
    static C: OnceLock<Vec<Item>> = OnceLock::new();
    C.get_or_init(|| {
        let n = word(4); let v: Value = serde_json::from_slice(&DATA[16..16 + n]).expect("items.bin");
        let f = |v: &Value| v.as_f64().unwrap_or(0.) as f32; let fs = |v: &Value| v.as_array().map_or(vec![], |a| a.iter().map(f).collect::<Vec<f32>>());
        let all = |v: &Value| v.as_array().map_or(vec![], |a| a.iter().map(fs).collect::<Vec<_>>()); let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let rect = |a: &[f32]| ([a[0], a[1], a[2], a[3]], a.get(4).copied().unwrap_or(0.)); let pair = |v: &Value| (v[0].as_u64().unwrap() as usize, v[1].as_u64().unwrap() as usize);
        v.as_array().unwrap().iter().map(|v| {
            let mut b = fs(&v["box"]); let u = &v["use"]; let hole = v.get("hole").map(|h| Vec2::from_slice(&fs(h))); if hole.is_some() { b[2] = 0.; } // 壁に埋まる分は数えない
            Item { id: s(&v["id"]), name: s(&v["name"]), cat: s(&v["cat"]), mount: match v["mount"].as_str() { Some("small") => Mount::Small, Some("wall") => Mount::Wall, Some("fixed") => Mount::Fixed, _ => Mount::Floor },
                slots: v["slots"].as_array().unwrap().iter().map(|x| (s(&x[0]), hex(x[1].as_str().unwrap()).unwrap())).collect(),
                lo: vec3(b[0], b[1], b[2]), hi: vec3(b[3], b[4], b[5]), v: pair(&v["v"]), i: pair(&v["i"]),
                solid: all(&v["solid"]).iter().map(|a| rect(a).0).collect(), tops: all(&v["tops"]).iter().map(|a| rect(a)).collect(),
                lamps: all(&v["lamps"]).iter().map(|a| (vec3(a[0], a[1], a[2]), a[3], a[4], vec3(a[5], a[6], a[7]))).collect(), glow: v["glow"].as_u64().unwrap_or(0) as usize,
                steam: all(&v["steam"]).iter().map(|a| (vec3(a[0], a[1], a[2]), a[3])).collect(), clock: v.get("clock").map(|c| Vec3::from_slice(&fs(c))), hole,
                using: u.is_object().then(|| Use { kind: KINDS.iter().find(|k| **k == u["kind"]).expect("kind"),
                    seat: u.get("seat").map(|p| { let p = fs(p); Seat { pos: vec2(p[0], p[1]), near: Vec2::ZERO, y: f(&u["y"]), hop: f(&u["hop"]), lean: f(&u["lean"]) } }),
                    exits: all(&u["exits"]).iter().map(|p| vec2(p[0], p[1])).collect(), desk: u.get("desk").map(|d| rect(&fs(d))) }) }
        }).collect()
    })
}
fn word(o: usize) -> usize { u32::from_le_bytes(DATA[o..o + 4].try_into().unwrap()) as usize }
pub fn find(id: &str) -> Option<usize> { catalog().iter().position(|c| c.id == id) }

/// 窓の穴の半分として選べる範囲
pub const HOLE: (Vec2, Vec2) = (vec2(0.25, 0.25), vec2(1.2, 1.2));
/// 置いてある家具ひとつ。rot は度。size は窓の大きさの倍率 (ほかはいつも1)
#[derive(Clone, PartialEq, Debug)]
pub struct Placed { pub item: usize, pub at: Vec3, pub rot: f32, pub colors: Vec<Option<Rgb>>, pub size: Vec2 }
impl Placed {
    pub fn new(item: usize, at: Vec3, rot: f32) -> Self { Placed { item, at, rot, colors: vec![None; catalog()[item].slots.len()], size: Vec2::ONE } }
    pub fn info(&self) -> &'static Item { &catalog()[self.item] }
    pub fn out(&self, p: Vec3) -> Vec3 { let (s, c) = self.rot.to_radians().sin_cos(); self.at + vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s) }
    fn out2(&self, p: Vec2) -> Vec2 { let q = self.out(vec3(p.x, 0., p.y)); vec2(q.x, q.z) }
    pub fn inside(&self, p: Vec2) -> Vec2 { let (s, c) = self.rot.to_radians().sin_cos(); let d = p - vec2(self.at.x, self.at.z); vec2(d.x * c - d.y * s, d.x * s + d.y * c) }
    pub fn color(&self, slot: usize) -> Rgb { self.colors[slot].unwrap_or(self.info().slots[slot].1) }
    /// 上の面の高さ (その点に小物を置けるなら)
    pub fn top_at(&self, p: Vec2) -> Option<f32> { let q = self.inside(p); self.info().tops.iter().find(|(r, _)| (r[0]..=r[1]).contains(&q.x) && (r[2]..=r[3]).contains(&q.y)).map(|t| self.at.y + t.1) }
    /// 窓の穴の半分 (大きさを変えた後)
    pub fn hole(&self) -> Option<Vec2> { self.info().hole.map(|h| h * self.size) }
    /// 窓の大きさを変える。穴の縁から外は形を保ってずらし、内側だけを伸ばす
    fn stretch(&self, p: Vec3) -> Vec3 {
        let Some(h) = self.info().hole.filter(|_| self.size != Vec2::ONE) else { return p }; let f = |x: f32, h: f32, k: f32| { let (a, b) = (h - 0.05, h * k - 0.05); if x.abs() < a { x * b / a } else { x + x.signum() * (b - a) } }; vec3(f(p.x, h.x, self.size.x), f(p.y, h.y, self.size.y), p.z)
    }
    /// 窓の穴の半分を決める
    pub fn resize(&mut self, hole: Vec2) { if let Some(h) = self.info().hole { let k = hole.clamp(HOLE.0, HOLE.1) / h; self.size = if k.distance(Vec2::ONE) < 0.002 { Vec2::ONE } else { (k * 1000.).round() / 1000. }; } }
    /// 占める範囲
    pub fn span(&self) -> (Vec3, Vec3) { let i = self.info(); (self.stretch(i.lo), self.stretch(i.hi)) }
    /// 壁に沿った範囲と高さの範囲 [u0,u1,y0,y1] (世界の座標)。穴があればその穴
    fn on_wall(&self) -> [f32; 4] { let (lo, hi) = self.hole().map_or_else(|| { let (a, b) = self.span(); (vec2(a.x, a.y), vec2(b.x, b.y)) }, |h| (-h, h)); let (u, y) = if self.rot == 90. { ([self.at.z - hi.x, self.at.z - lo.x], self.at.y) } else { ([self.at.x + lo.x, self.at.x + hi.x], self.at.y) }; [u[0], u[1], y + lo.y, y + hi.y] }
    /// 床での四隅
    pub fn corners(&self) -> [Vec3; 4] { let (a, b) = self.span(); [(a.x, b.z), (b.x, b.z), (b.x, a.z), (a.x, a.z)].map(|(x, z)| self.out(vec3(x, 0., z))) }
    /// 部屋からはみ出さない位置へ
    pub fn clamp(&mut self, half: Vec2) {
        let i = self.info(); if i.mount == Mount::Fixed { return }
        if i.mount == Mount::Wall {
            let (lo, hi) = self.span(); let fit = |v: f32, a: f32, b: f32| if a > b { (a + b) / 2. } else { v.clamp(a, b) }; self.at.y = fit(self.at.y, 0.12 - lo.y, TOP - 0.10 - hi.y);
            if self.rot == 90. { self.at.x = -half.x; self.at.z = fit(self.at.z, -half.y + hi.x, half.y + lo.x); } else { self.rot = 0.; self.at.z = -half.y; self.at.x = fit(self.at.x, -half.x - lo.x, half.x - hi.x); }
            return
        }
        let c = self.corners().map(|c| c - self.at); let m = 0.004; let lo = c.iter().fold(Vec3::MAX, |a, b| a.min(*b)); let hi = c.iter().fold(Vec3::MIN, |a, b| a.max(*b));
        let fit = |v: f32, lo: f32, hi: f32, h: f32| if hi - lo > 2. * h { v } else { v.clamp(-h - lo + m, h - hi - m) }; self.at.x = fit(self.at.x, lo.x, hi.x, half.x); self.at.z = fit(self.at.z, lo.z, hi.z, half.y);
    }
}

/// はじめからある部屋: 番号、名前、並べ方。先頭の2つはキャラの部屋 (番号はキャラの key)
pub const ROOMS: [(&str, &str, &str); 4] = [("claude", "Claude's Room", include_str!("../assets/rooms/claude.json")), ("fish", "Deepseek's Room", include_str!("../assets/rooms/fish.json")), ("washitsu", "Washitsu", include_str!("../assets/rooms/washitsu.json")), ("manor", "Manor Tea Room", include_str!("../assets/rooms/manor.json"))];
/// 部屋の並べ方と、部屋の広さ (内側の幅と奥行きの半分)。先頭はいつも部屋の箱
#[derive(Clone, PartialEq, Debug)]
pub struct Layout(pub Vec<Placed>, pub Vec2);
impl Layout {
    pub fn parse(v: &Value) -> Option<Layout> {
        let mut out = vec![]; let all = v.as_array()?;
        // 部屋の箱の x と z には、部屋の幅と奥行きを書く。0 なら窓が作り付けだったころの部屋なので、同じ所に窓を足す
        let shell = all.iter().find(|v| v[0].as_str().is_some_and(|s| s.starts_with("shell"))); let side = |i: usize| shell.and_then(|v| v[i].as_f64()).unwrap_or(0.) as f32; let half = room(vec2(side(1), side(3)) / 2.);
        if side(1) == 0. { let old = |i: usize| shell.and_then(|v| v[5][i].as_str()).and_then(hex); let mut p = Placed::new(find("window")?, vec3(-half.x, 1.525, -0.05), 90.); p.colors = vec![old(3), old(4), old(5)]; out.push(p); }
        for v in all {
            let Some(item) = v[0].as_str().and_then(find) else { continue }; // なくなった家具は飛ばす
            let n = |i: usize| v[i].as_f64().map(|x| x as f32).filter(|x| x.is_finite() && x.abs() < 1e4); let mut p = Placed::new(item, vec3(n(1)?, n(2)?.clamp(0., TOP), n(3)?), n(4)?);
            for (c, v) in p.colors.iter_mut().zip(v[5].as_array().into_iter().flatten()) { *c = v.as_str().and_then(hex); }
            if let Some(h) = p.info().hole && let (Some(x), Some(y)) = (v[6][0].as_f64(), v[6][1].as_f64()) { p.resize(h * vec2(x as f32, y as f32)); }
            if p.info().mount == Mount::Fixed { (p.at, p.rot) = (Vec3::ZERO, 0.); if out.iter().any(|q: &Placed| q.item == item) { continue } }
            p.clamp(half); out.push(p);
        }
        match out.iter().position(|p| p.info().is_shell()) { Some(i) => { let s = out.remove(i); out.retain(|p| !p.info().is_shell()); out.insert(0, s); } None => out.insert(0, Placed::new(find("shell").unwrap(), Vec3::ZERO, 0.)) }
        out.truncate(MAX); Some(Layout(out, half))
    }
    pub fn save(&self) -> Value {
        let r = |x: f32| (x as f64 * 1000.).round() / 1000.;
        Value::Array(self.0.iter().enumerate().map(|(i, p)| { let at = if i == 0 { vec3(self.1.x * 2., 0., self.1.y * 2.) } else { p.at }; let sized = p.size != Vec2::ONE; let mut v = json!([p.info().id, r(at.x), r(at.y), r(at.z), r(p.rot)]); if sized || p.colors.iter().any(|c| c.is_some()) { v.as_array_mut().unwrap().push(Value::Array(p.colors.iter().map(|c| c.map_or(Value::Null, |c| Value::String(unhex(c)))).collect())); } if sized { v.as_array_mut().unwrap().push(json!([r(p.size.x), r(p.size.y)])); } v }).collect())
    }
    /// はじめから用意してある部屋。知らない名前なら最初の部屋
    pub fn builtin(key: &str) -> Layout { Self::parse(&serde_json::from_str(ROOMS.iter().find(|r| r.0 == key).unwrap_or(&ROOMS[0]).2).unwrap()).unwrap() }
    /// 小物を、その真下にある面 (なければ床) に載せたときの高さ
    pub fn support(&self, skip: usize, p: Vec2, below: f32) -> f32 {
        if self.0[skip].info().mount != Mount::Small { return 0. }
        self.0.iter().enumerate().filter(|(i, _)| *i != skip).filter_map(|(_, q)| q.top_at(p)).filter(|y| *y <= below).fold(0., f32::max)
    }
    /// 家具 i に載っているもの (その上に載っているものも)
    pub fn riders(&self, i: usize) -> Vec<usize> {
        let mut out = vec![i]; let mut k = 0;
        while k < out.len() { let on = &self.0[out[k]]; for (j, q) in self.0.iter().enumerate() { if !out.contains(&j) && q.info().mount == Mount::Small && on.top_at(vec2(q.at.x, q.at.z)).is_some_and(|y| (y - q.at.y).abs() < 0.02) { out.push(j); } } k += 1; }
        out.remove(0); out
    }
    /// 支えを失った小物を、下の面まで降ろす
    pub fn settle(&mut self) { let mut order: Vec<usize> = (0..self.0.len()).filter(|&i| self.0[i].info().mount == Mount::Small).collect(); order.sort_by(|&a, &b| self.0[a].at.y.total_cmp(&self.0[b].at.y)); for i in order { let p = self.0[i].at; self.0[i].at.y = self.support(i, vec2(p.x, p.z), p.y + 0.02); } }
    /// 部屋の広さを変える。奥の隅を基準に、家具と壁との間合いを保つ。狭くしてはみ出すものは中へ寄せる
    pub fn resize(&self, half: Vec2) -> Layout {
        let half = room(half); let d = self.1 - half; let mut l = self.clone(); l.1 = half; let mut done = vec![false; l.0.len()];
        for small in [false, true] { for i in 1..l.0.len() { // 載っているものは、載せているものと一緒に動かす
            let m = l.0[i].info().mount; if done[i] || m == Mount::Fixed || (m == Mount::Small) != small { continue }
            let p = &mut l.0[i]; p.at += vec3(d.x, 0., d.y); p.clamp(half); let by = p.at - self.0[i].at; done[i] = true; for k in self.riders(i) { if !std::mem::replace(&mut done[k], true) { l.0[k].at += by; l.0[k].clamp(half); } }
        } }
        if d.max_element() > 0. { l.settle(); } l // 狭くしたときは、支えからずれた小物を降ろす
    }
    /// to になるまでに動いた家具の、前と今の範囲と、その明かり。塗り替えただけのものは含まない
    pub fn changes(&self, to: &Layout) -> (Vec<(Vec3, Vec3)>, Vec<Lamp>) {
        let mut left: Vec<Option<&Placed>> = self.0.iter().map(Some).collect(); let mut out: Vec<&Placed> = vec![]; let same = |a: &Placed, b: &Placed| (a.item, a.at, a.rot, a.size) == (b.item, b.at, b.rot, b.size);
        for (i, p) in to.0.iter().enumerate() { let j = if left.get(i).is_some_and(|q| q.is_some_and(|q| same(p, q))) { Some(i) } else { left.iter().position(|q| q.is_some_and(|q| same(p, q))) }; match j { Some(j) => left[j] = None, None => out.push(p) } } out.extend(left.into_iter().flatten());
        let boxes = out.iter().map(|p| if p.info().mount == Mount::Fixed { let h = self.1.max(to.1); (vec3(-h.x, 0., -h.y), vec3(h.x, TOP, h.y)) } else { let (lo, hi) = p.span(); (0..8).map(|i| p.out(vec3(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z }))).fold((Vec3::MAX, Vec3::MIN), |m, c| (m.0.min(c), m.1.max(c))) }).collect();
        (boxes, lamps(&Layout(out.into_iter().cloned().collect(), to.1)))
    }
    /// 部屋の箱の形を決めるもの
    pub fn shape(&self) -> Vec<f32> { let mut v = self.1.to_array().to_vec(); for h in self.holes() { v.push(h.left as u8 as f32); v.extend(h.r); } v }
    fn holes(&self) -> Vec<shell::Hole> { self.0.iter().filter(|p| p.info().hole.is_some()).map(|p| shell::Hole { left: p.rot == 90., r: p.on_wall() }).collect() }
    /// ほかの壁のものと重なっているか (カーテンなども含む)
    pub fn crowded(&self, i: usize) -> bool { let r = |p: &Placed| { let (a, b) = p.span(); let u = if p.rot == 90. { [p.at.z - b.x, p.at.z - a.x] } else { [p.at.x + a.x, p.at.x + b.x] }; [u[0], u[1], p.at.y + a.y, p.at.y + b.y] }; let p = &self.0[i]; let a = r(p); self.0.iter().enumerate().any(|(j, q)| { let b = r(q); j != i && q.info().mount == Mount::Wall && q.rot == p.rot && a[0] < b[1] && b[0] < a[1] && a[2] < b[3] && b[2] < a[3] }) }
    /// ほかの家具と重なっているか
    pub fn overlaps(&self, i: usize) -> bool {
        let rects = |p: &Placed| -> Vec<[Vec2; 4]> { p.info().solid.iter().map(|r| [(r[0], r[3]), (r[1], r[3]), (r[1], r[2]), (r[0], r[2])].map(|(x, z)| p.out2(vec2(x, z)))).collect() };
        let apart = |a: &[Vec2; 4], b: &[Vec2; 4]| (0..4).any(|k| { let n = (a[(k + 1) % 4] - a[k]).perp().normalize_or_zero(); let r = |q: &[Vec2; 4]| q.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.dot(n)), m.1.max(p.dot(n)))); let ((a0, a1), (b0, b1)) = (r(a), r(b)); a1 < b0 + 0.02 || b1 < a0 + 0.02 });
        let p = &self.0[i];
        if p.info().mount == Mount::Wall { // 窓に、ほかの壁のものが掛かっていないか
            let a = p.on_wall(); return self.0.iter().enumerate().any(|(j, q)| { let b = q.on_wall(); j != i && q.info().mount == Mount::Wall && q.rot == p.rot && (p.info().hole.is_some() || q.info().hole.is_some()) && a[0] < b[1] && b[0] < a[1] && a[2] < b[3] && b[2] < a[3] })
        }
        if p.info().mount != Mount::Floor { return false } let mine = rects(p);
        self.0.iter().enumerate().any(|(j, q)| j != i && q.info().mount == Mount::Floor && rects(q).iter().any(|b| mine.iter().any(|a| !apart(a, b) && !apart(b, a))))
    }
}
/// 置ける数の上限
pub const MAX: usize = 240;
/// 選べる部屋の広さに直す (幅と奥行きは10cm刻み)
pub fn room(half: Vec2) -> Vec2 { ((half * 20.).round() / 20.).clamp(HALF, Vec2::splat(WIDE)) }

// ── 頂点の組み立て
#[derive(Clone, Copy)]
pub struct Vert { pub p: Vec3, pub n: Vec3, /** 光に掛ける色 */ pub c: Vec3, pub emit: f32, sway: u8, breath: u8 }
impl Vert { pub fn new(p: Vec3, n: Vec3, c: Vec3, emit: f32) -> Self { Vert { p, n, c: c.min(Vec3::ONE), emit, sway: 0, breath: 0 } } }
/// 頂点に当たる光: [日差しと空, ランプ]
pub type Light = [Vec3; 2];
#[derive(Default)]
pub struct Built { pub verts: Vec<Vert>, pub idx: Vec<u32>, /** 家具ごとの頂点と三角形の添字の範囲 */ pub parts: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>, pub half: Vec2 }
pub fn build(l: &Layout) -> Built {
    let mut b = Built { half: l.1, ..Built::default() }; let (n, nv) = (word(4), word(8)); let (v0, i0) = (16 + n, 16 + n + nv * VS);
    for p in &l.0 {
        let it = p.info(); let (a, k) = (b.verts.len(), b.idx.len()); let (s, c) = p.rot.to_radians().sin_cos();
        let paint: Vec<Vec3> = std::iter::once(Vec3::ONE).chain(it.slots.iter().zip(&p.colors).map(|((_, d), c)| c.map_or(Vec3::ONE, |c| linear(c) / linear(*d).max(Vec3::splat(0.004))))).collect();
        if it.mount == Mount::Fixed { let mut m = shell::Mesh { verts: &mut b.verts, idx: &mut b.idx }; if it.is_shell() { shell::room(&mut m, p, l.1, &l.holes()) } else { shell::lights(&mut m, p, l.1) } }
        for v in DATA[v0 + it.v.0 * VS..][..it.v.1 * VS].chunks_exact(VS) {
            let q = |o: usize| i16::from_le_bytes([v[o], v[o + 1]]) as f32 / 9000.; let m = |o: usize| v[o] as i8 as f32 / 127.; let col = |o: usize| { let c = v[o] as f32 / 255.; c * c };
            let nn = vec3(m(6), m(7), m(8)); b.verts.push(Vert { p: p.out(p.stretch(vec3(q(0), q(2), q(4)))), n: vec3(nn.x * c + nn.z * s, nn.y, nn.z * c - nn.x * s), c: (vec3(col(9), col(10), col(11)) * paint[v[12] as usize]).min(Vec3::ONE), emit: v[15] as f32 / 100., sway: v[13], breath: v[14] });
        }
        b.idx.extend(DATA[i0 + it.i.0 * 4..][..it.i.1 * 4].chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) + a as u32)); b.parts.push((a..b.verts.len(), k..b.idx.len()));
    }
    b
}
/// 焼く前の、向きだけで決めたおおよその光
pub fn guess(n: Vec3) -> Light { [vec3(0.80, 0.84, 0.86) * (0.42 + 0.16 * n.y + 0.10 * n.x + 0.10 * n.z), vec3(1., 0.72, 0.45) * (0.12 + 0.05 * n.y)] }
/// GPU へ渡す形 (render.rs の set_mesh)
pub fn encode(b: &Built, light: impl Fn(usize) -> Light) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + b.verts.len() * 16 + b.idx.len() * 4); out.extend(b"ROOM"); out.extend((b.verts.len() as u32).to_le_bytes()); out.extend((b.idx.len() as u32).to_le_bytes());
    let enc = |v: Vec3| ((v.max(Vec3::ZERO) * 0.5).min(Vec3::ONE).powf(0.5) * 255. + 0.5).to_array().map(|c| c as u8);
    for (i, v) in b.verts.iter().enumerate() {
        for c in v.p.to_array() { out.extend(((c * 9000.).clamp(-32767., 32767.) as i16).to_le_bytes()); } out.extend([0, 0]);
        let [d, l] = light(i); out.extend(enc(d * v.c)); out.push(v.sway); out.extend(enc((l + v.emit) * v.c)); out.push(v.breath);
    }
    for i in &b.idx { out.extend(i.to_le_bytes()); } out
}

// ── 部屋での暮らし方
/// 歩けない四角と、体の幅の余裕
pub struct Block { at: Placed, r: [f32; 4], m: f32 }
pub struct World { half: Vec2, /** 10cm の升目の数 */ n: (usize, usize), blocks: Vec<Block>, /** 歩いて行ける升目 */ cells: Vec<bool>, pub start: Vec2, pub spots: Vec<Spot>, pub lamps: Vec<Lamp>, /** 座って使う机: spots の番号、[x0,x1,z0,z1] と高さ、置き方 */ #[cfg(test)] pub desks: Vec<(usize, [f32; 4], f32, Placed)> }
const S: f32 = 0.1;
/// 部屋のほかに毎回描くもの: 湯気、時計の針の中心と壁の右向き、窓の中心と壁の右向きと穴の半分
#[derive(Default)]
pub struct Trim { pub half: Vec2, pub steam: Vec<(Vec3, f32)>, pub clocks: Vec<(Vec3, Vec3)>, pub panes: Vec<(Vec3, Vec3, Vec2)> }
pub fn trim(l: &Layout) -> Trim {
    let mut t = Trim { half: l.1, ..Trim::default() };
    for p in &l.0 { let i = p.info(); let x = p.out(Vec3::X) - p.at; for (q, k) in &i.steam { t.steam.push((p.out(*q), *k)); } if let Some(c) = i.clock { t.clocks.push((p.out(c), x)); } if let Some(h) = p.hole() { t.panes.push((p.at, x, h)); } } t
}
impl World {
    /** 升目の数 */ pub fn len(&self) -> usize { self.n.0 * self.n.1 }
    pub fn cell(&self, i: usize) -> Vec2 { vec2((i % self.n.0) as f32, (i / self.n.0) as f32) * S - self.half + S / 2. }
    pub fn around(&self, i: usize) -> impl Iterator<Item = usize> + use<> { let (n, m) = self.n; let (x, y) = (i % n, i / n); [(x > 0).then(|| i - 1), (x + 1 < n).then(|| i + 1), (y > 0).then(|| i - n), (y + 1 < m).then(|| i + n)].into_iter().flatten() }
    pub fn free(&self, p: Vec2) -> bool {
        p.x.abs() <= self.half.x - 0.34 && (0.34 - self.half.y..=self.half.y - 0.36).contains(&p.y) && self.blocks.iter().all(|b| { let q = b.at.inside(p); let r = b.r; let d = vec2((r[0] - q.x).max(q.x - r[1]).max(0.), (r[2] - q.y).max(q.y - r[3]).max(0.)); d.length_squared() > b.m * b.m })
    }
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool { let n = (a.distance(b) / 0.01).ceil().max(1.) as u32; (0..=n).all(|i| self.free(a.lerp(b, i as f32 / n as f32))) }
    /// 近くの、歩いて行ける升目
    pub fn near(&self, p: Vec2) -> Option<usize> { let d = |i: usize| self.cell(i).distance_squared(p); let mut c: Vec<usize> = (0..self.len()).filter(|&i| self.cells[i] && d(i) < 0.36).collect(); c.sort_by(|&i, &j| d(i).total_cmp(&d(j))); c.into_iter().find(|&i| self.clear(p, self.cell(i))) }
    /// 家具の間を縫って歩いて行けるか
    pub fn reachable(&self, p: Vec2) -> bool { self.free(p) && self.near(p).is_some() }
    pub fn walkable(&self, i: usize) -> bool { self.cells[i] }

    pub fn new(l: &Layout, cast: &Cast) -> World {
        let n = (l.1 * 2. / S).round(); let n = (n.x as usize, n.y as usize); let mut w = World { half: l.1, n, blocks: vec![], cells: vec![false; n.0 * n.1], start: vec2(0.05, 0.45), spots: vec![], lamps: lamps(l), #[cfg(test)] desks: vec![] };
        for p in &l.0 {
            let i = p.info(); let h = i.hi.y - i.lo.y;
            match i.mount {
                Mount::Floor => for r in &i.solid { w.blocks.push(Block { at: p.clone(), r: *r, m: if h > 0.4 { 0.30 } else { 0.25 } }); },
                Mount::Small if p.at.y < 0.05 && h > 0.1 => { let r = i.solid.first().copied().unwrap_or(NO_SOLID); let r = if r == NO_SOLID { [i.lo.x * 0.7, i.hi.x * 0.7, i.lo.z * 0.7, i.hi.z * 0.7] } else { r }; w.blocks.push(Block { at: p.clone(), r, m: 0.17 }); }
                Mount::Wall if i.hole.is_none() && p.at.y + i.lo.y < 1.0 && i.hi.z > 0.1 => w.blocks.push(Block { at: p.clone(), r: [i.lo.x, i.hi.x, 0., i.hi.z], m: 0.25 }),
                _ => {}
            }
        }
        // いちばん広くつながった床で暮らす
        let open: Vec<bool> = (0..w.len()).map(|i| w.free(w.cell(i))).collect(); let mut seen = vec![false; w.len()]; let mut best = vec![];
        for s in 0..w.len() { if !open[s] || seen[s] { continue } let mut q = vec![s]; seen[s] = true; let mut k = 0; while k < q.len() { for j in w.around(q[k]) { if open[j] && !seen[j] && w.clear(w.cell(q[k]), w.cell(j)) { seen[j] = true; q.push(j); } } k += 1; } if q.len() > best.len() { best = q; } }
        for &i in &best { w.cells[i] = true; }
        if let Some(&i) = best.iter().min_by(|&&a, &&b| w.cell(a).distance_squared(w.start).total_cmp(&w.cell(b).distance_squared(w.start))) { w.start = w.cell(i); }
        for p in &l.0 {
            let Some(u) = &p.info().using else { continue }; let rot = p.rot.to_radians(); let me = vec2(p.at.x, p.at.z);
            let exits: Vec<Vec2> = if u.exits.is_empty() { (0..36).map(|i| { let (s, c) = (i as f32 * PI / 6.).sin_cos(); me + vec2(s, c) * (0.50 + 0.14 * (i / 12) as f32) }).collect() } else { u.exits.iter().map(|e| p.out2(*e)).collect() };
            let Some(stand) = exits.into_iter().find(|e| w.reachable(*e)) else { continue }; // 行けないものは使わない
            let seat = u.seat.map(|s| { let pos = p.out2(s.pos); let d = stand - pos; Seat { pos, near: if u.kind == "desk" { pos + d * (0.58 / d.length()).min(1.) } else { stand }, y: s.y + p.at.y, ..s } });
            let yaw = match u.kind { "cat" => { let d = me - stand; d.x.atan2(d.y) } "floor" => 0.78, _ if seat.is_some() => rot, _ => rot + PI };
            let (n, w_, acts) = cast.acts(u.kind); #[cfg(test)] if let Some((r, y)) = u.desk { w.desks.push((w.spots.len(), r, y, p.clone())); } #[cfg(not(test))] let _ = &u.desk;
            w.spots.push(Spot { name: u.kind, stand, yaw, seat, acts, n, w: w_ });
        }
        if !w.spots.iter().any(|s| s.name == "floor") { let (n, w_, acts) = cast.acts("floor"); w.spots.push(Spot { name: "floor", stand: w.start, yaw: 0.78, seat: None, acts, n, w: w_ }); }
        w
    }
}
/// 部屋の明かり。色を変えられるランプは、その色で照らす
pub fn lamps(l: &Layout) -> Vec<Lamp> {
    l.0.iter().flat_map(|p| {
        let i = p.info(); let shine = |c: Vec3| if i.glow > 0 && let Some(c) = p.colors[i.glow - 1] { let c = linear(c); let c = c / c.max_element().max(0.05); c.lerp(Vec3::ONE, 0.12) } else { c };
        if i.id == "string_lights" { return shell::light_lamps(l.1, shine(vec3(1., 0.62, 0.30))) } i.lamps.iter().map(|(q, w, r, c)| Lamp { at: p.out(*q), power: *w, radius: *r, color: shine(*c) }).collect()
    }).collect()
}
