//! 家具のカタログと、部屋の並べ方。部屋の頂点を組み立て、どこを歩けて何ができるかも、並べ方から決める
use crate::{bake::Lamp, cast::{Cast, Seat, Spot}};
use glam::{Vec2, Vec3, vec2, vec3};
use serde_json::{Value, json};
use std::{f32::consts::PI, sync::OnceLock};

pub static DATA: &[u8] = include_bytes!("../assets/items.bin"); // tools/build_items.sh が作る
const VS: usize = 16; // pos i16x3 (9000/m) | normal i8x3 | 色の平方根 u8x3 | slot | そよぎ | 寝息 | 発光 (100分の1)
/// 部屋の内側の半分
pub const H: f32 = 1.7;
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
    steam: Vec<(Vec3, f32)>, clock: Option<Vec3>, using: Option<Use>,
}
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
            let b = fs(&v["box"]); let u = &v["use"];
            Item { id: s(&v["id"]), name: s(&v["name"]), cat: s(&v["cat"]), mount: match v["mount"].as_str() { Some("small") => Mount::Small, Some("wall") => Mount::Wall, Some("fixed") => Mount::Fixed, _ => Mount::Floor },
                slots: v["slots"].as_array().unwrap().iter().map(|x| (s(&x[0]), hex(x[1].as_str().unwrap()).unwrap())).collect(),
                lo: vec3(b[0], b[1], b[2]), hi: vec3(b[3], b[4], b[5]), v: pair(&v["v"]), i: pair(&v["i"]),
                solid: all(&v["solid"]).iter().map(|a| rect(a).0).collect(), tops: all(&v["tops"]).iter().map(|a| rect(a)).collect(),
                lamps: all(&v["lamps"]).iter().map(|a| (vec3(a[0], a[1], a[2]), a[3], a[4], vec3(a[5], a[6], a[7]))).collect(), glow: v["glow"].as_u64().unwrap_or(0) as usize,
                steam: all(&v["steam"]).iter().map(|a| (vec3(a[0], a[1], a[2]), a[3])).collect(), clock: v.get("clock").map(|c| Vec3::from_slice(&fs(c))),
                using: u.is_object().then(|| Use { kind: KINDS.iter().find(|k| **k == u["kind"]).expect("kind"),
                    seat: u.get("seat").map(|p| { let p = fs(p); Seat { pos: vec2(p[0], p[1]), near: Vec2::ZERO, y: f(&u["y"]), hop: f(&u["hop"]), lean: f(&u["lean"]) } }),
                    exits: all(&u["exits"]).iter().map(|p| vec2(p[0], p[1])).collect(), desk: u.get("desk").map(|d| rect(&fs(d))) }) }
        }).collect()
    })
}
fn word(o: usize) -> usize { u32::from_le_bytes(DATA[o..o + 4].try_into().unwrap()) as usize }
pub fn find(id: &str) -> Option<usize> { catalog().iter().position(|c| c.id == id) }

/// 置いてある家具ひとつ。rot は度
#[derive(Clone, PartialEq, Debug)]
pub struct Placed { pub item: usize, pub at: Vec3, pub rot: f32, pub colors: Vec<Option<Rgb>> }
impl Placed {
    pub fn new(item: usize, at: Vec3, rot: f32) -> Self { Placed { item, at, rot, colors: vec![None; catalog()[item].slots.len()] } }
    pub fn info(&self) -> &'static Item { &catalog()[self.item] }
    pub fn out(&self, p: Vec3) -> Vec3 { let (s, c) = self.rot.to_radians().sin_cos(); self.at + vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s) }
    fn out2(&self, p: Vec2) -> Vec2 { let q = self.out(vec3(p.x, 0., p.y)); vec2(q.x, q.z) }
    pub fn inside(&self, p: Vec2) -> Vec2 { let (s, c) = self.rot.to_radians().sin_cos(); let d = p - vec2(self.at.x, self.at.z); vec2(d.x * c - d.y * s, d.x * s + d.y * c) }
    pub fn color(&self, slot: usize) -> Rgb { self.colors[slot].unwrap_or(self.info().slots[slot].1) }
    /// 上の面の高さ (その点に小物を置けるなら)
    pub fn top_at(&self, p: Vec2) -> Option<f32> { let q = self.inside(p); self.info().tops.iter().find(|(r, _)| (r[0]..=r[1]).contains(&q.x) && (r[2]..=r[3]).contains(&q.y)).map(|t| self.at.y + t.1) }
    /// 床での四隅
    pub fn corners(&self) -> [Vec3; 4] { let (a, b) = (self.info().lo, self.info().hi); [(a.x, b.z), (b.x, b.z), (b.x, a.z), (a.x, a.z)].map(|(x, z)| self.out(vec3(x, 0., z))) }
    /// 部屋からはみ出さない位置へ
    pub fn clamp(&mut self) {
        let i = self.info(); if i.mount == Mount::Fixed { return }
        if i.mount == Mount::Wall {
            self.at.y = self.at.y.clamp(0.12 - i.lo.y, TOP - 0.10 - i.hi.y);
            if self.rot == 90. { self.at.x = -H; self.at.z = self.at.z.clamp(-H + i.hi.x, H + i.lo.x); } else { self.rot = 0.; self.at.z = -H; self.at.x = self.at.x.clamp(-H - i.lo.x, H - i.hi.x); }
            return
        }
        let c = self.corners().map(|c| c - self.at); let m = 0.004; let lo = c.iter().fold(Vec3::MAX, |a, b| a.min(*b)); let hi = c.iter().fold(Vec3::MIN, |a, b| a.max(*b));
        let fit = |v: f32, lo: f32, hi: f32| if hi - lo > 2. * H { v } else { v.clamp(-H - lo + m, H - hi - m) }; self.at.x = fit(self.at.x, lo.x, hi.x); self.at.z = fit(self.at.z, lo.z, hi.z);
    }
}

/// 部屋の並べ方。先頭はいつも部屋の箱
#[derive(Clone, PartialEq, Debug)]
pub struct Layout(pub Vec<Placed>);
impl Layout {
    pub fn parse(v: &Value) -> Option<Layout> {
        let mut out = vec![];
        for v in v.as_array()? {
            let Some(item) = v[0].as_str().and_then(find) else { continue }; // なくなった家具は飛ばす
            let n = |i: usize| v[i].as_f64().map(|x| x as f32).filter(|x| x.is_finite() && x.abs() < 1e4); let mut p = Placed::new(item, vec3(n(1)?, n(2)?.clamp(0., TOP), n(3)?), n(4)?);
            for (c, v) in p.colors.iter_mut().zip(v[5].as_array().into_iter().flatten()) { *c = v.as_str().and_then(hex); }
            if p.info().mount == Mount::Fixed { (p.at, p.rot) = (Vec3::ZERO, 0.); if out.iter().any(|q: &Placed| q.item == item) { continue } }
            p.clamp(); out.push(p);
        }
        let shell = find("shell").unwrap(); match out.iter().position(|p| p.item == shell) { Some(i) => { let s = out.remove(i); out.insert(0, s); } None => out.insert(0, Placed::new(shell, Vec3::ZERO, 0.)) }
        out.truncate(MAX); Some(Layout(out))
    }
    pub fn save(&self) -> Value {
        let r = |x: f32| (x as f64 * 1000.).round() / 1000.;
        Value::Array(self.0.iter().map(|p| { let mut v = json!([p.info().id, r(p.at.x), r(p.at.y), r(p.at.z), r(p.rot)]); if p.colors.iter().any(|c| c.is_some()) { v.as_array_mut().unwrap().push(Value::Array(p.colors.iter().map(|c| c.map_or(Value::Null, |c| Value::String(unhex(c)))).collect())); } v }).collect())
    }
    /// はじめから用意してある部屋
    pub fn builtin(key: &str) -> Layout { Self::parse(&serde_json::from_str(if key == "fish" { include_str!("../assets/rooms/fish.json") } else { include_str!("../assets/rooms/claude.json") }).unwrap()).unwrap() }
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
    /// ほかの家具と重なっているか
    pub fn overlaps(&self, i: usize) -> bool {
        let rects = |p: &Placed| -> Vec<[Vec2; 4]> { p.info().solid.iter().map(|r| [(r[0], r[3]), (r[1], r[3]), (r[1], r[2]), (r[0], r[2])].map(|(x, z)| p.out2(vec2(x, z)))).collect() };
        let apart = |a: &[Vec2; 4], b: &[Vec2; 4]| (0..4).any(|k| { let n = (a[(k + 1) % 4] - a[k]).perp().normalize_or_zero(); let r = |q: &[Vec2; 4]| q.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.dot(n)), m.1.max(p.dot(n)))); let ((a0, a1), (b0, b1)) = (r(a), r(b)); a1 < b0 + 0.02 || b1 < a0 + 0.02 });
        let p = &self.0[i]; if !matches!(p.info().mount, Mount::Floor) { return false } let mine = rects(p);
        self.0.iter().enumerate().any(|(j, q)| j != i && q.info().mount == Mount::Floor && rects(q).iter().any(|b| mine.iter().any(|a| !apart(a, b) && !apart(b, a))))
    }
}
/// 置ける数の上限
pub const MAX: usize = 120;

// ── 頂点の組み立て
#[derive(Clone, Copy)]
pub struct Vert { pub p: Vec3, pub n: Vec3, /** 光に掛ける色 */ pub c: Vec3, pub emit: f32, sway: u8, breath: u8 }
/// 頂点に当たる光: [日差しと空, ランプ]
pub type Light = [Vec3; 2];
#[derive(Default)]
pub struct Built { pub verts: Vec<Vert>, pub idx: Vec<u32>, /** 家具ごとの頂点と三角形の添字の範囲 */ pub parts: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> }
pub fn build(l: &[Placed]) -> Built {
    let mut b = Built::default(); let (n, nv) = (word(4), word(8)); let (v0, i0) = (16 + n, 16 + n + nv * VS);
    for p in l {
        let it = p.info(); let (a, k) = (b.verts.len(), b.idx.len()); let (s, c) = p.rot.to_radians().sin_cos();
        let paint: Vec<Vec3> = std::iter::once(Vec3::ONE).chain(it.slots.iter().zip(&p.colors).map(|((_, d), c)| c.map_or(Vec3::ONE, |c| linear(c) / linear(*d).max(Vec3::splat(0.004))))).collect();
        for v in DATA[v0 + it.v.0 * VS..][..it.v.1 * VS].chunks_exact(VS) {
            let q = |o: usize| i16::from_le_bytes([v[o], v[o + 1]]) as f32 / 9000.; let m = |o: usize| v[o] as i8 as f32 / 127.; let col = |o: usize| { let c = v[o] as f32 / 255.; c * c };
            let nn = vec3(m(6), m(7), m(8)); b.verts.push(Vert { p: p.out(vec3(q(0), q(2), q(4))), n: vec3(nn.x * c + nn.z * s, nn.y, nn.z * c - nn.x * s), c: (vec3(col(9), col(10), col(11)) * paint[v[12] as usize]).min(Vec3::ONE), emit: v[15] as f32 / 100., sway: v[13], breath: v[14] });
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
pub struct World { blocks: Vec<Block>, /** 歩いて行ける升目 */ cells: Vec<bool>, pub start: Vec2, pub spots: Vec<Spot>, pub lamps: Vec<Lamp>, pub steam: Vec<(Vec3, f32)>, /** 時計の針の中心と、壁の右向き */ pub clocks: Vec<(Vec3, Vec3)>, /** 座って使う机: spots の番号、[x0,x1,z0,z1] と高さ、置き方 */ #[cfg(test)] pub desks: Vec<(usize, [f32; 4], f32, Placed)> }
pub const N: usize = 34;
const S: f32 = 0.1;
pub fn cell(i: usize) -> Vec2 { vec2(-1.65 + (i % N) as f32 * S, -1.65 + (i / N) as f32 * S) }
impl World {
    pub fn free(&self, p: Vec2) -> bool {
        p.x.abs() <= 1.36 && (-1.36..=1.34).contains(&p.y) && self.blocks.iter().all(|b| { let q = b.at.inside(p); let r = b.r; let d = vec2((r[0] - q.x).max(q.x - r[1]).max(0.), (r[2] - q.y).max(q.y - r[3]).max(0.)); d.length_squared() > b.m * b.m })
    }
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool { let n = (a.distance(b) / 0.01).ceil().max(1.) as u32; (0..=n).all(|i| self.free(a.lerp(b, i as f32 / n as f32))) }
    /// 近くの、歩いて行ける升目
    pub fn near(&self, p: Vec2) -> Option<usize> { let mut c: Vec<usize> = (0..N * N).filter(|&i| self.cells[i] && cell(i).distance(p) < 0.6).collect(); c.sort_by(|&i, &j| cell(i).distance_squared(p).total_cmp(&cell(j).distance_squared(p))); c.into_iter().find(|&i| self.clear(p, cell(i))) }
    /// 家具の間を縫って歩いて行けるか
    pub fn reachable(&self, p: Vec2) -> bool { self.free(p) && self.near(p).is_some() }
    pub fn walkable(&self, i: usize) -> bool { self.cells[i] }

    pub fn new(l: &Layout, cast: &Cast) -> World {
        let mut w = World { blocks: vec![], cells: vec![false; N * N], start: vec2(0.05, 0.45), spots: vec![], lamps: lamps(l), steam: vec![], clocks: vec![], #[cfg(test)] desks: vec![] };
        for p in &l.0 {
            let i = p.info(); for (q, k) in &i.steam { w.steam.push((p.out(*q), *k)); } if let Some(c) = i.clock { w.clocks.push((p.out(c), p.out(Vec3::X) - p.at)); }
            let h = i.hi.y - i.lo.y;
            match i.mount {
                Mount::Floor => for r in &i.solid { w.blocks.push(Block { at: p.clone(), r: *r, m: if h > 0.4 { 0.30 } else { 0.25 } }); },
                Mount::Small if p.at.y < 0.05 && h > 0.1 => { let r = i.solid.first().copied().unwrap_or(NO_SOLID); let r = if r == NO_SOLID { [i.lo.x * 0.7, i.hi.x * 0.7, i.lo.z * 0.7, i.hi.z * 0.7] } else { r }; w.blocks.push(Block { at: p.clone(), r, m: 0.17 }); }
                Mount::Wall if p.at.y + i.lo.y < 1.0 && i.hi.z > 0.1 => w.blocks.push(Block { at: p.clone(), r: [i.lo.x, i.hi.x, 0., i.hi.z], m: 0.25 }),
                _ => {}
            }
        }
        // いちばん広くつながった床で暮らす
        let open: Vec<bool> = (0..N * N).map(|i| w.free(cell(i))).collect(); let mut seen = vec![false; N * N]; let mut best = vec![];
        for s in 0..N * N { if !open[s] || seen[s] { continue } let mut q = vec![s]; seen[s] = true; let mut k = 0; while k < q.len() { for j in around(q[k]) { if open[j] && !seen[j] && w.clear(cell(q[k]), cell(j)) { seen[j] = true; q.push(j); } } k += 1; } if q.len() > best.len() { best = q; } }
        for &i in &best { w.cells[i] = true; }
        if let Some(&i) = best.iter().min_by(|&&a, &&b| cell(a).distance_squared(w.start).total_cmp(&cell(b).distance_squared(w.start))) { w.start = cell(i); }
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
pub fn around(i: usize) -> impl Iterator<Item = usize> { let (x, y) = (i % N, i / N); [(x > 0).then(|| i - 1), (x + 1 < N).then(|| i + 1), (y > 0).then(|| i - N), (y + 1 < N).then(|| i + N)].into_iter().flatten() }
/// 部屋の明かり。色を変えられるランプは、その色で照らす
pub fn lamps(l: &Layout) -> Vec<Lamp> {
    l.0.iter().flat_map(|p| { let i = p.info(); i.lamps.iter().map(move |(q, w, r, c)| { let color = if i.glow > 0 && let Some(c) = p.colors[i.glow - 1] { let c = linear(c); let c = c / c.max_element().max(0.05); c.lerp(Vec3::ONE, 0.12) } else { *c }; Lamp { at: p.out(*q), power: *w, radius: *r, color } }) }).collect()
}
