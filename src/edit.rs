//! 部屋の編集。家具を選んで置き、動かし、色を塗り、自分の部屋として登録する。画面の言葉は英語
use crate::{bake, cast::CAST, items::{self, Built, HALF, HOLE, Layout, Light, MAX, Mount, Placed, ROOMS, Rgb, TOP, WIDE, build, catalog, encode, guess, unhex}, render::Fx, store::Store, ui::*};
use glam::{Mat4, Vec2, Vec3, vec2, vec3, vec4};
use std::{cell::Cell, collections::HashMap};
use xkeysym::Keysym;

/// 右の操作盤の幅
pub const PANEL: f32 = 304.;
const CATS: [&str; 11] = ["Comfy", "Tables", "Storage", "Kitchen", "Lights", "Decor", "PC", "Wall", "Windows", "Washitsu", "Manor"];
/// 部屋の様式: 部屋の箱の名前と、ボタンの言葉
const STYLES: [(&str, &str); 3] = [("shell", "Cozy"), ("shell_washitsu", "Washitsu"), ("shell_manor", "Manor")];
const PALETTE: [u32; 40] = [
    0xfffaf0, 0xf3e6cf, 0xd8c3a5, 0xb98a5e, 0x9a6238, 0x6e4226, 0x4a3226, 0x2e2a2c, 0xf0cf6a, 0xe0b65c, 0xee9440, 0xd9764a, 0xc9562f, 0xa8442f, 0xb5566a, 0xe79aa8,
    0xcfe0b8, 0xa8c686, 0x7d9a5c, 0x5d8a4a, 0x4f7a6c, 0x6f9488, 0xa7c4b8, 0x2f5a4e, 0xeef4fa, 0xcfe2f5, 0x8fb7e0, 0x5c8bd0, 0x4a78bd, 0x3d5684, 0x2c4478, 0x1f2a44,
    0xe6dcf0, 0xb9a3d6, 0x8d74b8, 0x5f4b8b, 0x9aa7bb, 0x6b7686, 0x3a4152, 0xffffff];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Furniture, Colors, Size, Rooms }
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Open(Tab), Tab(Tab), Cat(usize), Item(usize), Slot(usize), Paint(Rgb), Slide(usize, Rect), /** 部屋の広さの倍率 */ Area(f32), /** 窓をもとの大きさに */ Unsize, Unpaint, Turn, Copy, Swap, Delete, Undo, Redo, Save, SaveNew, Done, Load(String), Rename(String), Remove(String), Keep, Discard, Cancel, None }
/// 保存していない変更があるときに、聞いてからすること
#[derive(Clone, PartialEq, Debug)]
enum Next { Leave, Load(String) }
struct Drag { i: usize, /** つかんだ点から見た位置 */ grab: Vec3, start: Vec2, kids: Vec<usize>, before: Layout, moved: bool }

pub struct Editor {
    pub layout: Layout, light: Vec<Vec<Light>>, /** 部屋の箱の形と、焼けている箱の光 (窓を動かしたり広げたりしている間、近くの光で埋める) */ shape: Vec<f32>, glow: HashMap<Key, Light>, pub sel: Option<usize>, pub tab: Tab, cat: usize, scroll: f32, /** 送れる限り */ depth: Cell<f32>, slot: usize, hsv: [f32; 3], swap: bool,
    undo: Vec<Layout>, redo: Vec<Layout>, /** 開いている部屋 */ pub room: String, saved: Layout, ask: Option<Next>, naming: Option<(String, String)>, remove: Option<String>, toast: (String, f32),
    drag: Option<Drag>, slide: Option<(usize, Rect)>, /** カタログから部屋へ引き出している途中 */ pull: Option<(usize, Vec2)>,
    /** 焼き直しの番号: 今の並べ方と、焼けた並べ方 */ rev: u64, lit: u64, /** light が合っている並べ方 (さしあたりの光も含む) */ near: Layout, job: Option<Task>, wait: f32, /** 頂点を送り直す */ pub dirty: bool, /** 見本を作り直す */ pub shelf: bool, pub done: bool,
}
/// 裏で焼いている並べ方。full でなければ、動いた所だけのさしあたりの光
struct Task { rev: u64, full: bool, layout: Layout, job: bake::Job<Vec<Light>> }
pub type Ray = (Vec3, Vec3);
/// 奥の隅から見た位置 (10cm刻み) と面の向き
type Key = ([i32; 3], [i32; 3]);
fn key(b: &Built, i: usize) -> Key { let v = &b.verts[i]; (((v.p + vec3(b.half.x, 0., b.half.y)) * 10.).round().as_ivec3().to_array(), v.n.round().as_ivec3().to_array()) }

impl Editor {
    pub fn new(room: &str, layout: Layout, tab: Tab) -> Self {
        let mut e = Editor { saved: layout.clone(), near: layout.clone(), layout, light: vec![], shape: vec![], glow: HashMap::new(), sel: None, tab, cat: 0, scroll: 0., depth: Cell::new(0.), slot: 0, hsv: [0.; 3], swap: false, undo: vec![], redo: vec![], room: room.into(), ask: None, naming: None, remove: None, toast: (String::new(), 0.),
            drag: None, slide: None, pull: None, rev: 1, lit: 0, job: None, wait: 0., dirty: true, shelf: true, done: false };
        // 焼いた光を覚えていれば、引き継いで始める
        if let Some(g) = bake::light(&e.layout) { let b = build(&e.layout); if g.len() == b.verts.len() { e.shape = e.layout.shape(); e.light = b.parts.iter().map(|p| g[p.0.clone()].to_vec()).collect(); e.lit = e.rev; e.keep(&b); } } e.pick(None); e
    }
    /// 今の並べ方の頂点。まだ焼けていない所は、おおよその明るさで描く
    fn built(&mut self) -> Built {
        let b = build(&self.layout); self.light.resize(b.parts.len(), vec![]); let shape = self.layout.shape();
        if shape != self.shape { self.shape = shape; let near = |i: usize| { let (p, n) = key(&b, i); (0..3).find_map(|r: i32| (-r..=r).flat_map(|x| (-r..=r).flat_map(move |y| (-r..=r).map(move |z| [x, y, z]))).find_map(|d| self.glow.get(&([p[0] + d[0], p[1] + d[1], p[2] + d[2]], n)))).copied() }; self.light[0] = b.parts[0].0.clone().map(|i| near(i).unwrap_or_else(|| guess(b.verts[i].n))).collect(); }
        for (l, (v, _)) in self.light.iter_mut().zip(&b.parts) { if l.len() != v.len() { *l = b.verts[v.clone()].iter().map(|v| guess(v.n)).collect(); } } b
    }
    pub fn mesh(&mut self) -> Vec<u8> { let b = self.built(); let all = self.light.concat(); encode(&b, |i| all[i]) }
    /// 今の並べ方が焼き上がっているか
    pub fn ready(&self) -> bool { self.lit == self.rev }
    pub fn changed(&self) -> bool { self.layout != self.saved }
    pub fn busy(&self) -> bool { self.drag.as_ref().is_some_and(|d| d.moved) || self.slide.is_some() || self.pull.is_some() }
    /// 選んだ部屋の見本 (大きさの違う家具を、同じ枠に収める)
    pub fn samples(&self) -> (Vec<u8>, Vec<(usize, usize)>) { let l: Vec<Placed> = self.goods().into_iter().map(|i| Placed::new(i, Vec3::ZERO, 0.)).collect(); let b = build(&Layout(l, HALF)); (encode(&b, |i| { let [d, l] = guess(b.verts[i].n); [d * 1.25, l] }), b.parts.iter().map(|p| (p.1.start, p.1.len())).collect()) }
    fn goods(&self) -> Vec<usize> { (0..catalog().len()).filter(|&i| catalog()[i].cat == CATS[self.cat]).collect() }

    pub fn update(&mut self, dt: f32) {
        self.toast.1 -= dt; self.wait -= dt;
        if let Some(t) = &self.job && let Some(l) = t.job.poll() {
            let t = self.job.take().unwrap(); let same = t.layout.shape() == self.layout.shape() && t.layout.0.len() == self.layout.0.len() && t.layout.0.iter().zip(&self.layout.0).all(|(a, b)| a.item == b.item); // 家具の数や壁の形が変わっていたら、使えない
            if same { let mut o = 0; for p in &mut self.light { let n = p.len(); if o + n <= l.len() { p.copy_from_slice(&l[o..o + n]); } o += n; } self.near = t.layout; self.dirty = true; if t.full && t.rev == self.rev { self.lit = self.rev; let b = build(&self.layout); self.keep(&b); crate::model::trim(); } }
        }
        if self.job.is_none() && self.lit != self.rev {
            let (boxes, moved) = self.near.changes(&self.layout); let quick = !boxes.is_empty() || self.near.1 != self.layout.1; if !quick && (self.busy() || self.wait > 0.) { return }
            let b = self.built(); let lamps = items::lamps(&self.layout); let layout = self.layout.clone(); let light = if quick { self.light.concat() } else { vec![] }; let boxes = if self.near.1 == self.layout.1 { boxes } else { vec![(Vec3::splat(-9.), Vec3::splat(9.))] };
            self.job = Some(Task { rev: self.rev, full: !quick, layout, job: bake::Job::start(move |stop| if quick { bake::relight(&b, &lamps, &moved, &boxes, &light, stop) } else { bake::bake(&b, &lamps, stop) }) });
        }
    }
    /// 部屋の箱の光を、位置ごとに控える
    fn keep(&mut self, b: &Built) { if let Some(l) = self.light.first() { self.glow = l.iter().enumerate().map(|(i, l)| (key(b, i), *l)).collect(); } }
    /// 今の並べ方と、その光。編集を終えるときに渡す
    pub fn finish(&mut self) -> (Vec<u8>, Vec<Light>) { let b = self.built(); let all = self.light.concat(); (encode(&b, |i| all[i]), all) }
    fn touch(&mut self) { self.rev += 1; self.wait = 0.25; self.dirty = true; if self.job.as_ref().is_some_and(|t| t.full) { self.job = None; } } // 全体を焼いている途中なら、打ち切る
    fn say(&mut self, s: impl Into<String>) { self.toast = (s.into(), 2.6); }
    fn mark(&mut self) { self.undo.push(self.layout.clone()); if self.undo.len() > 60 { self.undo.remove(0); } self.redo.clear(); }
    /// 並べ方を入れ替える。同じ所にある同じ家具は、焼いた光を引き継ぐ
    fn replace(&mut self, l: Layout) {
        let old = std::mem::replace(&mut self.layout, l); let mut light: Vec<Option<Vec<Light>>> = std::mem::take(&mut self.light).into_iter().map(Some).collect();
        self.light = self.layout.0.iter().map(|p| old.0.iter().enumerate().position(|(i, q)| light.get(i).is_some_and(|l| l.is_some()) && q.item == p.item && q.at.distance(p.at) < 0.01).and_then(|i| light[i].take()).unwrap_or_default()).collect(); self.touch();
    }
    fn back(&mut self, redo: bool) { let l = if redo { self.redo.pop() } else { self.undo.pop() }; if let Some(l) = l { let now = self.layout.clone(); if redo { self.undo.push(now) } else { self.redo.push(now) } self.replace(l); self.pick(None); } }
    pub fn pick(&mut self, i: Option<usize>) { self.sel = i; self.slot = 0; self.swap = false; self.sync(); }
    /// 色を塗る相手。何も選んでいなければ、部屋の壁と床
    fn target(&self) -> usize { self.sel.unwrap_or(0) }
    fn sync(&mut self) { let p = &self.layout.0[self.target()]; if self.slot < p.colors.len() { self.hsv = to_hsv(p.color(self.slot)); } }
    fn paint(&mut self, c: Option<Rgb>) { let (t, s) = (self.target(), self.slot); let p = &mut self.layout.0[t]; if s >= p.colors.len() { return } let d = p.info().slots[s].1; p.colors[s] = c.filter(|c| *c != d); self.touch(); }

    // ── 置く・動かす
    fn place(&mut self, item: usize, at: Vec3) -> Option<usize> {
        let info = &catalog()[item]; if info.is_shell() { if self.layout.0[0].item != item { self.mark(); self.layout.0[0] = Placed::new(item, Vec3::ZERO, 0.); if let Some(l) = self.light.first_mut() { l.clear(); } self.shape.clear(); self.touch(); self.pick(None); } return None }
        if info.mount == Mount::Fixed && let Some(i) = self.layout.0.iter().position(|p| p.item == item) { self.say(format!("{} already up", info.name)); self.pick(Some(i)); return None }
        if self.layout.0.len() >= MAX { self.say("The room is full"); return None }
        let mut p = Placed::new(item, at, 0.); p.clamp(self.layout.1); self.mark(); self.layout.0.push(p); let i = self.layout.0.len() - 1; let a = self.layout.0[i].at; if info.mount != Mount::Wall { self.layout.0[i].at.y = self.layout.support(i, vec2(a.x, a.z), TOP); } self.light.push(vec![]); self.touch(); self.pick(Some(i)); Some(i)
    }
    /// カタログを押したとき: 空いている所に置く
    fn add(&mut self, item: usize) {
        if self.swap && let Some(i) = self.sel {
            let old = self.layout.0[i].clone(); let m = catalog()[item].mount; self.swap = false;
            if m == Mount::Fixed || old.info().mount == Mount::Fixed || (m == Mount::Wall) != (old.info().mount == Mount::Wall) { return self.say("That does not fit there") }
            self.mark(); let mut p = Placed::new(item, old.at, old.rot); p.clamp(self.layout.1); let mut l = self.layout.clone(); l.0[i] = p; l.settle(); if m == Mount::Floor { l.0[i].at.y = 0.; } self.light[i] = vec![]; self.layout = l; self.touch(); return self.pick(Some(i))
        }
        let info = &catalog()[item]; let half = self.layout.1; if info.mount == Mount::Fixed || info.mount == Mount::Small { self.place(item, vec3(0.2, 0., 0.9)); return }
        if info.mount == Mount::Wall { // 窓とも、ほかの壁のものとも重ならない所を探す。なければ窓だけは避ける
            let mut l = self.layout.clone(); l.0.push(Placed::new(item, Vec3::ZERO, 0.)); let i = l.0.len() - 1; let first = vec3(0.6, 1.6, -half.y); let steps = |h: f32| (0..=(h * 10.) as i32).flat_map(|k| [k as f32 * 0.2 - h, h - k as f32 * 0.2]).filter(move |x| x.abs() <= h).collect::<Vec<_>>();
            let mut spots = vec![(first, 0.)]; for y in [1.6, 2.1, 1.2] { let mut xs = steps(half.x); xs.sort_by(|a, b| (a - 0.6).abs().total_cmp(&(b - 0.6).abs())); spots.extend(xs.into_iter().map(|x| (vec3(x, y, -half.y), 0.))); let mut zs = steps(half.y); zs.sort_by(|a, b| a.abs().total_cmp(&b.abs())); spots.extend(zs.into_iter().map(|z| (vec3(-half.x, y, z), 90.))); }
            let mut fits = |loose: bool| spots.iter().copied().find(|(at, r)| { (l.0[i].at, l.0[i].rot) = (*at, *r); l.0[i].clamp(half); !l.overlaps(i) && (loose || !l.crowded(i)) }); let (at, r) = fits(false).or_else(|| fits(true)).unwrap_or((first, 0.));
            if let Some(j) = self.place(item, at) { let p = &mut self.layout.0[j]; (p.at, p.rot) = (at, r); p.clamp(half); } return
        }
        // 重ならない所を、部屋の真ん中から探す
        let mut spots: Vec<Vec2> = { let (n, m) = ((half.x * 8.) as i32, (half.y * 8.) as i32); (0..n * m).map(|i| vec2((i % n) as f32, (i / n) as f32) * 0.25 - half + 0.2).collect() }; let mid = vec2(0.2, 0.4); spots.sort_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)));
        let mut l = self.layout.clone(); l.0.push(Placed::new(item, Vec3::ZERO, 0.)); let i = l.0.len() - 1;
        let at = spots.into_iter().find(|s| { l.0[i].at = vec3(s.x, 0., s.y); l.0[i].clamp(half); !l.overlaps(i) }).unwrap_or(mid); self.place(item, vec3(at.x, 0., at.y));
    }
    fn delete(&mut self) { if let Some(i) = self.sel { if i == 0 { return } self.mark(); self.layout.0.remove(i); if i < self.light.len() { self.light.remove(i); } self.layout.settle(); self.touch(); self.pick(None); } }
    fn copy(&mut self) { if let Some(i) = self.sel { let p = self.layout.0[i].clone(); if p.info().mount == Mount::Fixed { return } let half = self.layout.1; let by = p.hole().map_or(0.18, |h| h.x * 2. + 0.2); let by = if p.info().mount != Mount::Wall { vec3(by, 0., 0.12) } else if p.rot == 90. { vec3(0., 0., by) } else { vec3(by, 0., 0.) }; if let Some(j) = self.place(p.item, p.at + by) { let q = &mut self.layout.0[j]; (q.at, q.rot, q.colors, q.size) = (vec3(p.at.x + by.x, q.at.y, p.at.z + by.z), p.rot, p.colors, p.size); q.clamp(half); let a = q.at; if q.info().mount != Mount::Wall { let y = self.layout.support(j, vec2(a.x, a.z), p.at.y + 0.02); self.layout.0[j].at.y = y; } self.sync(); } } }
    fn turn(&mut self, deg: f32) {
        let Some(i) = self.sel else { return }; if !matches!(self.layout.0[i].info().mount, Mount::Floor | Mount::Small) { return }
        self.mark(); let kids = self.layout.riders(i); let c = self.layout.0[i].at; let (s, k) = deg.to_radians().sin_cos();
        for j in std::iter::once(i).chain(kids.iter().copied()) { let p = &mut self.layout.0[j]; let d = p.at - c; p.at = c + vec3(d.x * k + d.z * s, d.y, d.z * k - d.x * s); p.rot = (p.rot + deg).rem_euclid(360.); }
        self.shift(i, &kids, c); self.touch();
    }
    /// i を at へ。部屋に収め、載っているものも同じだけ動かす
    fn shift(&mut self, i: usize, kids: &[usize], at: Vec3) { let half = self.layout.1; let was = self.layout.0[i].at; let p = &mut self.layout.0[i]; p.at = at; p.clamp(half); let d = p.at - was; for &j in kids { self.layout.0[j].at += d; } }
    /// 視線の先にある家具
    fn find(&self, (o, d): Ray) -> Option<(usize, Vec3)> {
        let b = build(&self.layout); let mut best = (f32::MAX, None);
        for (i, (_, t)) in b.parts.iter().enumerate() { for t in b.idx[t.clone()].chunks_exact(3) {
            let [a, p, q] = [0, 1, 2].map(|k| b.verts[t[k] as usize].p); let (e, f) = (p - a, q - a); if i == 0 && e.cross(f).dot(d) > 0. { continue } // 壁は裏から透ける
            let h = d.cross(f); let det = e.dot(h); if det.abs() < 1e-12 { continue } let s = o - a; let u = s.dot(h) / det; let g = s.cross(e); let v = d.dot(g) / det; let r = f.dot(g) / det; if u >= 0. && v >= 0. && u + v <= 1. && r > 0. && r < best.0 { best = (r, Some(i)); }
        } }
        for (i, p) in self.layout.0.iter().enumerate() { if let Some(h) = p.hole() { // 窓は、ガラスのあたりを押しても選べる
            let n = p.out(Vec3::Z) - p.at; let r = (p.at - o).dot(n) / d.dot(n); let q = o + d * r - p.at; if r > 0. && r < best.0 && q.dot(p.out(Vec3::X) - p.at).abs() < h.x && q.y.abs() < h.y { best = (r, Some(i)); }
        } }
        best.1.filter(|i| *i > 0).map(|i| (i, o + d * best.0))
    }
    /// 視線が当たる壁の点と、その壁に掛ける向き
    fn wall(&self, (o, d): Ray) -> Option<(Vec3, f32)> { let h = self.layout.1; [(2, 0., h.y), (0, 90., h.x)].into_iter().filter(|(a, ..)| d[*a] < 0.).map(|(a, r, h)| ((-h - o[a]) / d[a], r)).max_by(|a, b| if a.0.min(b.0) > 0. { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) }).map(|(t, r)| (o + d * t, r)) }
    fn level((o, d): Ray, y: f32) -> Vec3 { o + d * ((y - o.y) / d.y.min(-1e-3)) }
    fn grab(&mut self, i: usize, ray: Ray, start: Vec2) {
        let p = &self.layout.0[i]; let on = match p.info().mount { Mount::Fixed => return, Mount::Wall => self.wall(ray).map_or(p.at, |w| if w.1 == p.rot { w.0 } else { p.at }), _ => Self::level(ray, p.at.y) };
        self.drag = Some(Drag { i, grab: p.at - on, start, kids: self.layout.riders(i), before: self.layout.clone(), moved: false });
    }
    fn haul(&mut self, ray: Ray) {
        let Some(d) = &self.drag else { return }; let (i, grab, kids) = (d.i, d.grab, d.kids.clone()); let p = &self.layout.0[i]; let snap = |v: Vec3| (v * 50.).round() / 50.;
        match p.info().mount {
            Mount::Wall => if let Some((at, r)) = self.wall(ray) { let g = if r == p.rot { grab } else { vec3(0., grab.y, 0.) }; self.layout.0[i].rot = r; self.shift(i, &kids, snap(at + g)); },
            Mount::Small => { // 視線の先にある、いちばん高い面に載せる
                let mut best = snap(Self::level(ray, 0.) + vec3(grab.x, 0., grab.z)); best.y = 0.;
                for (j, q) in self.layout.0.iter().enumerate() { if j == i || kids.contains(&j) { continue } for t in &q.info().tops { let y = q.at.y + t.1; let c = Self::level(ray, y) + vec3(grab.x, 0., grab.z); if y > best.y && q.top_at(vec2(c.x, c.z)).is_some_and(|h| (h - y).abs() < 1e-3) { best = vec3(c.x, y, c.z); } } }
                self.shift(i, &kids, best); let a = self.layout.0[i].at; if self.layout.0[i].at.y > 0. && !self.layout.0.iter().enumerate().any(|(j, q)| j != i && q.top_at(vec2(a.x, a.z)).is_some_and(|h| (h - a.y).abs() < 1e-3)) { self.layout.settle(); }
            }
            _ => { let mut at = snap(Self::level(ray, 0.) + grab); at.y = 0.; self.shift(i, &kids, at); }
        }
        self.touch();
    }

    // ── 操作
    pub fn press(&mut self, p: Vec2, area: f32, h: f32, ray: Ray, store: &mut Store) -> bool {
        self.slide = None; self.pull = None; self.drag = None;
        if p.x >= area || self.ask.is_some() {
            let a = self.panel(area, h, Some(p), store).at(p); match a { Some(Act::Item(i)) => self.pull = Some((i, p)), Some(Act::Slide(k, r)) => { self.mark(); self.slide = Some((k, r)); self.slid(p); } Some(a) => self.act(a, store), None => {} } return true
        }
        if self.naming.is_some() { self.named(store); }
        match self.find(ray) { Some((i, _)) => { if self.sel != Some(i) { self.pick(Some(i)); } self.grab(i, ray, p); true } None => false }
    }
    pub fn motion(&mut self, p: Vec2, area: f32, ray: Ray) {
        if self.slide.is_some() { return self.slid(p) }
        if let Some((item, _)) = self.pull && p.x < area - 4. { self.pull = None; self.swap = false; if let Some(i) = self.place(item, Vec3::ZERO) { let before = self.undo.last().unwrap().clone(); self.drag = Some(Drag { i, grab: if catalog()[item].mount == Mount::Wall { Vec3::ZERO } else { vec3(0., 0., 0.05) }, start: p, kids: vec![], before, moved: true }); } }
        if let Some(d) = &mut self.drag { if !d.moved && p.distance(d.start) > 5. { d.moved = true; let b = d.before.clone(); self.undo.push(b); self.redo.clear(); } if self.drag.as_ref().unwrap().moved { self.haul(ray); } }
    }
    pub fn release(&mut self, p: Vec2) {
        if let Some((i, from)) = self.pull.take() && p.distance(from) < 12. { self.add(i); }
        if self.drag.take().is_some_and(|d| d.moved) { self.layout.settle(); self.touch(); } if self.slide.take().is_some() { self.wait = 0.; }
    }
    pub fn wheel(&mut self, p: Vec2, area: f32, d: f32) { if p.x >= area { self.scroll = (self.scroll.min(self.depth.get()) + d * 46.).clamp(0., self.depth.get()); } else if let Some(i) = self.sel && let Some(h) = self.layout.0[i].hole() { self.mark(); self.window(h * if d > 0. { 1. / 1.05 } else { 1.05 }); } else if self.sel.is_some() { self.turn(if d > 0. { -15. } else { 15. }); } }
    /// 選んでいる窓の、穴の半分を変える
    fn window(&mut self, hole: Vec2) { let half = self.layout.1; if let Some(i) = self.sel { let p = &mut self.layout.0[i]; p.resize(hole); p.clamp(half); self.touch(); } }
    fn slid(&mut self, p: Vec2) { let Some((k, r)) = self.slide else { return }; let t = ((p.x - r[0]) / r[2]).clamp(0., 1.);
        if k >= 5 { if let Some(mut h) = self.sel.and_then(|i| self.layout.0[i].hole()) { h[k - 5] = ((HOLE.0[k - 5] + (HOLE.1 - HOLE.0)[k - 5] * t) * 40.).round() / 40.; self.window(h); } return }
        if k >= 3 { let mut h = self.layout.1; h[k - 3] = HALF[k - 3] + (WIDE - HALF[k - 3]) * t; if items::room(h) != self.layout.1 { self.layout = self.undo.last().unwrap().resize(h); self.touch(); } return } // 動かし始めの並べ方から作るので、戻せば家具も戻る
        self.hsv[k] = ((p.x - r[0]) / r[2]).clamp(0., if k == 0 { 0.999 } else { 1. }); self.paint(Some(from_hsv(self.hsv))); }
    fn named(&mut self, store: &mut Store) { if let Some((id, s)) = self.naming.take() && !s.trim().is_empty() { store.rename(&id, s.trim()); } }
    pub fn key(&mut self, k: Keysym, text: Option<&str>, store: &mut Store) {
        if let Some((_, s)) = &mut self.naming { match k { Keysym::Return | Keysym::KP_Enter => self.named(store), Keysym::Escape => self.naming = None, Keysym::BackSpace => { s.pop(); } _ => if let Some(t) = text { s.extend(t.chars().filter(|c| (' '..='~').contains(c))); s.truncate(22); } } return }
        if self.ask.is_some() { match k { Keysym::Escape => self.ask = None, Keysym::Return => self.act(Act::Keep, store), _ => {} } return }
        match k {
            Keysym::Escape => if self.sel.is_some() { self.pick(None) } else { self.act(Act::Done, store) },
            Keysym::Delete | Keysym::BackSpace => self.delete(), Keysym::r => self.turn(15.), Keysym::R => self.turn(-15.), Keysym::d => self.copy(), Keysym::z => self.back(false), Keysym::y | Keysym::Z => self.back(true), Keysym::s => self.act(Act::Save, store), Keysym::e => self.act(Act::Done, store),
            Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down => if let Some(i) = self.sel && self.layout.0[i].info().mount != Mount::Fixed {
                let s = 0.02; let wall = self.layout.0[i].info().mount == Mount::Wall; let (x, y) = match k { Keysym::Left => (-s, 0.), Keysym::Right => (s, 0.), Keysym::Up => (0., -s), _ => (0., s) };
                let d = if wall { if self.layout.0[i].rot == 90. { vec3(0., -y, -x) } else { vec3(x, -y, 0.) } } else { vec3(x, 0., y) }; self.mark(); let kids = self.layout.riders(i); let at = self.layout.0[i].at + d; self.shift(i, &kids, at); self.layout.settle(); self.touch();
            },
            _ => {}
        }
    }
    fn go(&mut self, n: Next, store: &mut Store) {
        match n { Next::Leave => self.done = true, Next::Load(id) => { let l = store.layout(&id); self.undo.clear(); self.redo.clear(); self.saved = l.clone(); self.replace(l); self.room = id; self.pick(None); } }
    }
    fn save(&mut self, new: bool, store: &mut Store) -> bool {
        let ok = if !new && store.mine(&self.room) { store.update(&self.room, &self.layout) } else { match store.add(&self.layout) { Some(id) => { self.room = id; true } None => false } };
        if ok { self.saved = self.layout.clone(); let n = store.name(&self.room); self.say(format!("Saved as {n}")); } else { self.say("Could not save the room"); } ok
    }
    pub fn act(&mut self, a: Act, store: &mut Store) {
        if !matches!(a, Act::Rename(_)) { self.named(store); } if !matches!(a, Act::Remove(_)) { self.remove = None; }
        match a {
            Act::Tab(t) | Act::Open(t) => { self.tab = t; self.scroll = 0.; } Act::Cat(c) => { self.cat = c; self.scroll = 0.; self.shelf = true; } Act::Item(i) => self.add(i),
            Act::Slot(s) => { self.slot = s; self.sync(); } Act::Paint(c) => { self.mark(); self.paint(Some(c)); self.sync(); } Act::Unpaint => { self.mark(); let t = self.target(); self.layout.0[t].colors.fill(None); self.touch(); self.sync(); }
            Act::Area(k) => { let l = self.layout.resize(HALF * k.sqrt()); if l != self.layout { self.mark(); self.layout = l; self.touch(); } } Act::Unsize => if let Some(h) = self.sel.and_then(|i| self.layout.0[i].info().hole) { self.mark(); self.window(h); },
            Act::Turn => self.turn(45.), Act::Copy => self.copy(), Act::Delete => self.delete(), Act::Undo => self.back(false), Act::Redo => self.back(true),
            Act::Swap => { self.swap = !self.swap; if self.swap { if let Some(i) = self.sel && let Some(c) = CATS.iter().position(|c| *c == self.layout.0[i].info().cat) { self.act(Act::Cat(c), store); self.swap = true; } self.tab = Tab::Furniture; } }
            Act::Save => { self.save(false, store); } Act::SaveNew => { if self.save(true, store) { self.tab = Tab::Rooms; self.naming = Some((self.room.clone(), store.name(&self.room))); } }
            Act::Done => if self.changed() { self.ask = Some(Next::Leave) } else { self.done = true },
            Act::Load(id) => if id != self.room || self.changed() { if self.changed() { self.ask = Some(Next::Load(id)) } else { self.go(Next::Load(id), store) } },
            Act::Rename(id) => self.naming = Some((id.clone(), store.name(&id))),
            Act::Remove(id) => if self.remove.as_ref() == Some(&id) { self.remove = None; let here = self.room == id; store.remove(&id); if here { self.room = CAST[0].key.into(); self.saved = Layout(vec![], HALF); } self.say("Room deleted"); } else { self.remove = Some(id); },
            Act::Keep => if let Some(n) = self.ask.take() && self.save(false, store) { self.go(n, store) }, Act::Discard => if let Some(n) = self.ask.take() { self.layout = self.saved.clone(); if self.layout.0.is_empty() { self.layout = store.layout(&self.room); self.saved = self.layout.clone(); } self.light.clear(); self.touch(); self.go(n, store) }, Act::Cancel => self.ask = None,
            Act::Slide(..) | Act::None => {}
        }
    }

    // ── 描く
    /// 選んでいる家具の足もと (重なっていれば赤)
    pub fn marks(&self, f: &mut Fx) {
        let Some(i) = self.sel else { return }; let p = &self.layout.0[i]; let it = p.info(); if it.mount == Mount::Fixed { return }
        let (lo, hi) = p.span(); let c = if self.layout.overlaps(i) { [0.95, 0.25, 0.2, 1.] } else { [1., 0.72, 0.25, 1.] };
        let (q, n) = if it.mount == Mount::Wall { ([(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)].map(|(x, y)| p.out(vec3(x, y, 0.012))), p.out(Vec3::Z) - p.at) } else { (p.corners().map(|c| c + Vec3::Y * 0.02), Vec3::Y) };
        for k in 0..4 { f.line(q[k], q[(k + 1) % 4], n, 0.010, c); }
        if it.mount != Mount::Wall { let (a, b) = (p.out(vec3(-0.05, 0.02, it.hi.z + 0.03)), p.out(vec3(0.05, 0.02, it.hi.z + 0.03))); let t = p.out(vec3(0., 0.02, it.hi.z + 0.09)); f.line(a, t, n, 0.010, c); f.line(b, t, n, 0.010, c); } // 正面
    }
    pub fn panel(&self, x: f32, h: f32, mouse: Option<Vec2>, store: &Store) -> Ui<Act> {
        let mut u = Ui::new(mouse); let (l, w) = (x + 14., PANEL - 28.); u.rect([x, 0., PANEL, h], 14., LINE); u.rect([x + 1., 1., PANEL - 2., h - 2.], 13., PAPER); u.hit([x, 0., PANEL, h], Act::None);
        // 見本は枠からはみ出すことがあるので、上下の帯はその後に描く
        let sel = self.sel.map(|i| &self.layout.0[i]); let foot = h - 56.;
        match self.tab { Tab::Furniture => self.furniture(&mut u, l, w, foot, sel), Tab::Colors => { u.front(); self.colors(&mut u, l, w, sel); } Tab::Size => { u.front(); self.sizes(&mut u, l, w, sel); } Tab::Rooms => { u.front(); self.rooms(&mut u, l, w, foot, store); } }
        u.front(); u.rect([x + 1., 4., PANEL - 2., 82.], 10., PAPER); u.text(l, 25., 17., "Edit Room", INK);
        let name = format!("{}{}", store.name(&self.room), if self.changed() { " *" } else { "" }); u.text(l, 44., 11., &name, SOFT); u.button([l + w - 70., 14., 70., 30.], "Done", true, true, Act::Done);
        let mut tx = l; for (t, s, tw) in [(Tab::Furniture, "Furniture", 78.), (Tab::Colors, "Colors", 58.), (Tab::Size, "Size", 46.), (Tab::Rooms, "My Rooms", w - 197.)] { let r = [tx, 56., tw, 28.]; tx += tw + 5.; u.button(r, s, self.tab == t, true, Act::Tab(t)); }
        u.rect([x + 1., foot, PANEL - 2., 52.], 10., PAPER); u.rect([l, foot, w, 1.], 0., LINE);
        u.button([l, foot + 11., 58., 32.], "Undo", false, !self.undo.is_empty(), Act::Undo); u.button([l + 64., foot + 11., 58., 32.], "Redo", false, !self.redo.is_empty(), Act::Redo);
        u.button([l + 128., foot + 11., w - 128., 32.], if store.mine(&self.room) { "Save" } else { "Save to My Rooms" }, self.changed(), true, Act::Save);
        if self.toast.1 > 0. { let r = [l, foot - 40., w, 32.]; u.rect(r, 10., INK); u.center(r, 13., &self.toast.0, PAPER); }
        if self.ask.is_some() {
            u.rect([x, 0., PANEL, h], 14., [0.12, 0.07, 0.04, 0.55]); u.hit([0., 0., x + PANEL, h], Act::None); let y = h * 0.36; u.rect([l, y, w, 176.], 14., PAPER); u.center([l, y + 10., w, 30.], 16., "Save your changes?", INK);
            u.button([l + 16., y + 48., w - 32., 34.], if store.mine(&self.room) { "Save" } else { "Save to My Rooms" }, true, true, Act::Keep); u.button([l + 16., y + 88., w - 32., 34.], "Don't save", false, true, Act::Discard); u.button([l + 16., y + 128., w - 32., 34.], "Keep editing", false, true, Act::Cancel);
        }
        u
    }
    fn furniture(&self, u: &mut Ui<Act>, l: f32, w: f32, foot: f32, sel: Option<&Placed>) {
        let (y0, bottom) = (196., foot - if sel.is_some() { 84. } else { 26. }); let goods = self.goods(); let (cw, ch) = ((w + 6.) / 3., 98.); let rows = goods.len().div_ceil(3); let over = (rows as f32 * ch - (bottom - y0)).max(0.); let scroll = self.scroll.min(over); self.depth.set(over); let clip = [l - 4., y0, w + 8., bottom - y0];
        for (k, &i) in goods.iter().enumerate() {
            let r = [l + (k % 3) as f32 * cw, y0 + (k / 3) as f32 * ch - scroll, cw - 6., ch - 6.]; if r[1] + r[3] < y0 || r[1] > bottom { continue }
            let it = &catalog()[i]; let hot = u.hot(r) && u.hot(clip); u.frame(r, 10., if hot { ACCENT } else { LINE }, CARD, if hot { 2. } else { 1. }); let t = [r[0] + 3., r[1] + 3., r[2] - 6., r[3] - 23.];
            // 見本を枠いっぱいに収める向き
            let (c, e) = if it.mount == Mount::Fixed { (vec3(-0.9, 3.07, -1.65), vec3(0.42, 0.10, 0.02)) } else { ((it.lo + it.hi) / 2., (it.hi - it.lo) / 2.) }; // 電飾は一部だけ見せる
            let yaw: f32 = if it.mount == Mount::Wall { 0.35 } else { 0.62 } + if hot { 0.5 } else { 0. }; let (sy, cy) = yaw.sin_cos(); let (sp, cp) = 0.42f32.sin_cos();
            let back = vec3(cp * sy, sp, cp * cy); let right = vec3(cy, 0., -sy); let up = back.cross(right); let ext = |a: Vec3| a.abs().dot(e); let k_ = (ext(right) / t[2]).max(ext(up) / t[3]) * 1.06; let (kx, ky, kz) = (1. / (k_ * t[2]), 1. / (k_ * t[3]), 0.9 / ext(back).max(0.01));
            let vp = Mat4::from_cols(vec4(right.x * kx, up.x * ky, -back.x * kz, 0.), vec4(right.y * kx, up.y * ky, -back.y * kz, 0.), vec4(right.z * kx, up.z * ky, -back.z * kz, 0.), vec4(-right.dot(c) * kx, -up.dot(c) * ky, back.dot(c) * kz, 1.)); u.thumbs.push(Thumb { rect: t, clip, vp, part: k });
            u.center([r[0] + 2., r[1] + r[3] - 21., r[2] - 4., 18.], 10.5, &it.name, INK); let (a, b) = (r[1].max(y0), (r[1] + r[3]).min(bottom)); u.hit([r[0], a, r[2], b - a], Act::Item(i));
        }
        u.front(); u.rect([l - 10., 84., w + 20., y0 - 86.], 0., PAPER); u.rect([l - 10., bottom, w + 20., foot - bottom], 0., PAPER);
        for (row, (from, to)) in [(0, 4), (4, 9), (9, CATS.len())].into_iter().enumerate() { // 言葉の長さに合わせて幅を分ける
            let cats = &CATS[from..to]; let pad = (w + 6. - cats.iter().map(|c| width(c, 13.) + 6.).sum::<f32>()) / cats.len() as f32; let mut x = l;
            for (i, c) in cats.iter().enumerate() { let cw = width(c, 13.) + pad; u.button([x, 96. + row as f32 * 32., cw, 27.], c, from + i == self.cat, true, Act::Cat(from + i)); x += cw + 6.; }
        }
        if over > 0. { let hh = bottom - y0; let k = hh / (hh + over); u.rect([l + w + 4., y0 + scroll * k, 4., hh * k], 2., SOFT); }
        match sel {
            Some(p) => { u.rect([l, bottom + 4., w, 1.], 0., LINE); u.text(l, bottom + 21., 14., &p.info().name, INK); if self.swap { u.text(l + width(&p.info().name, 14.) + 8., bottom + 21., 11., "pick a new one above", ACCENT); }
                let free = p.info().mount != Mount::Fixed; for (i, (s, a, on, live)) in [if p.info().hole.is_some() { ("Size", Act::Tab(Tab::Size), false, true) } else { ("Turn", Act::Turn, false, free && p.info().mount != Mount::Wall) }, ("Swap", Act::Swap, self.swap, free), ("Copy", Act::Copy, false, free), ("Color", Act::Tab(Tab::Colors), false, !p.colors.is_empty()), ("Delete", Act::Delete, false, true)].into_iter().enumerate() { let cw = (w + 5.) / 5.; u.button([l + i as f32 * cw, bottom + 38., cw - 5., 32.], s, on, live, a); } }
            None => u.center([l, bottom + 2., w, 22.], 11., "Click to add, or drag into the room", SOFT),
        }
    }
    fn colors(&self, u: &mut Ui<Act>, l: f32, w: f32, sel: Option<&Placed>) {
        let p = sel.unwrap_or(&self.layout.0[0]); u.text(l, 108., 15., if sel.is_some() { &p.info().name } else { "Walls & Floor" }, INK); let mut y = 124.;
        if sel.is_none() { let cw = (w + 6.) / 3.; for (i, (id, n)) in STYLES.iter().enumerate() { u.button([l + i as f32 * cw, y, cw - 6., 30.], n, p.info().id == *id, true, Act::Item(items::find(id).unwrap())); } y += 40.; }
        if p.colors.is_empty() { u.text(l, 140., 12., "Nothing to paint here", SOFT); return }
        for (i, (n, _)) in p.info().slots.iter().enumerate() { let r = [l + (i % 2) as f32 * (w + 6.) / 2., y + (i / 2) as f32 * 40., (w + 6.) / 2. - 6., 34.]; let on = i == self.slot; u.frame(r, 9., if on { ACCENT } else { LINE }, CARD, if on { 2. } else { 1. }); let c = p.color(i); u.frame([r[0] + 6., r[1] + 6., 22., 22.], 11., LINE, tint(c), 1.); u.text(r[0] + 36., r[1] + 17., 12.5, n, INK); u.hit(r, Act::Slot(i)); }
        y += p.info().slots.len().div_ceil(2) as f32 * 40. + 8.; let now = p.color(self.slot); let cw = w / 8.;
        for (i, &c) in PALETTE.iter().enumerate() { let c = [(c >> 16) as u8, (c >> 8) as u8, c as u8]; let r = [l + (i % 8) as f32 * cw, y + (i / 8) as f32 * cw, cw, cw]; let hot = u.hot(r); if c == now || hot { u.rect([r[0] + 1., r[1] + 1., cw - 2., cw - 2.], 10., if c == now { ACCENT } else { SOFT }); } u.frame([r[0] + 3.5, r[1] + 3.5, cw - 7., cw - 7.], 8., LINE, tint(c), 1.); u.hit(r, Act::Paint(c)); }
        y += 5. * cw + 10.;
        for (k, n) in ["Hue", "Vivid", "Light"].iter().enumerate() {
            let r = [l + 46., y + k as f32 * 28., w - 46., 14.]; u.text(l, r[1] + 7., 11.5, n, SOFT); let m = 36; for i in 0..m { let t = i as f32 / (m - 1) as f32; let c = match k { 0 => [t * 0.999, 0.75, 0.92], 1 => [self.hsv[0], t, self.hsv[2].max(0.35)], _ => [self.hsv[0], self.hsv[1], t] }; let bw = r[2] / m as f32; u.rect([r[0] + i as f32 * bw, r[1], bw + 0.6, r[3]], 0., tint(from_hsv(c))); }
            let kx = r[0] + self.hsv[k] * r[2]; u.rect([kx - 5., r[1] - 3., 10., 20.], 5., INK); u.rect([kx - 3., r[1] - 1., 6., 16.], 3., CARD); u.hit([r[0] - 6., r[1] - 7., r[2] + 12., 28.], Act::Slide(k, r));
        }
        y += 90.; u.text(l, y + 14., 12., &format!("#{}", unhex(now)), SOFT); u.button([l + w - 130., y, 130., 30.], "Original colors", false, p.colors.iter().any(|c| c.is_some()), Act::Unpaint);
        if sel.is_none() { u.text(l, y + 50., 11., "Click furniture to paint it instead", SOFT); }
    }
    /// つまみ。k は Act::Slide の番号、t は 0〜1
    fn knob(u: &mut Ui<Act>, l: f32, w: f32, y: f32, k: usize, name: &str, t: f32, value: &str) {
        let r = [l + 52., y, w - 110., 14.]; u.text(l, y + 7., 12., name, INK); u.text(l + w - width(value, 12.), y + 7., 12., value, SOFT); u.rect([r[0], y + 4., r[2], 6.], 3., LINE); u.rect([r[0], y + 4., r[2] * t, 6.], 3., ACCENT);
        let kx = r[0] + t * r[2]; u.rect([kx - 7., y, 14., 14.], 7., INK); u.rect([kx - 4., y + 3., 8., 8.], 4., CARD); u.hit([r[0] - 8., y - 7., r[2] + 16., 28.], Act::Slide(k, r));
    }
    /// 窓を選んでいれば窓の、そうでなければ部屋の大きさ
    fn sizes(&self, u: &mut Ui<Act>, l: f32, w: f32, sel: Option<&Placed>) {
        let mut y = 108.;
        if let Some((p, h)) = sel.and_then(|p| Some((p, p.hole()?))) {
            u.text(l, y, 15., &p.info().name, INK); let t = (h - HOLE.0) / (HOLE.1 - HOLE.0); for (k, n) in ["Width", "Height"].iter().enumerate() { Self::knob(u, l, w, y + 22. + k as f32 * 32., 5 + k, n, t[k].clamp(0., 1.), &format!("{:.0} cm", h[k] * 200.)); }
            u.button([l + w - 130., y + 88., 130., 30.], "Original size", false, p.size != Vec2::ONE, Act::Unsize); u.text(l, y + 140., 11., "Or use the wheel over the room", SOFT); return
        }
        let half = self.layout.1; let area = |h: Vec2| h.x * h.y / (HALF.x * HALF.y); u.text(l, y, 15., "Room Size", INK); let s = format!("{:.1}x", area(half)); u.text(l + w - width(&s, 15.), y, 15., &s, ACCENT);
        let t = (half - HALF) / (Vec2::splat(WIDE) - HALF); for (k, n) in ["Width", "Depth"].iter().enumerate() { Self::knob(u, l, w, y + 22. + k as f32 * 32., 3 + k, n, t[k], &format!("{:.1} m", half[k] * 2.)); }
        y += 90.; for (i, k) in [1., 2., 3., 4.].into_iter().enumerate() { let cw = (w + 6.) / 4.; u.button([l + i as f32 * cw, y, cw - 6., 30.], &format!("{k}x"), items::room(HALF * f32::sqrt(k)) == half, true, Act::Area(k)); }
        // 上から見た図。外の枠がいちばん広いとき
        y += 48.; let s = (w / (2. * WIDE)).min(34.); let side = s * 2. * WIDE; let x0 = l + (w - side) / 2.; u.frame([x0, y, side, side], 4., LINE, PAPER, 1.); let r = [x0, y, half.x * 2. * s, half.y * 2. * s]; u.frame(r, 3., INK, CARD, 2.);
        for p in &self.layout.0 { let i = p.info(); let c = p.corners(); let (a, b) = c.iter().fold((Vec3::MAX, Vec3::MIN), |m, c| (m.0.min(*c), m.1.max(*c))); let c = match i.mount { Mount::Floor if i.hi.y < 0.05 => LINE, Mount::Floor => SOFT, Mount::Wall if i.hole.is_some() => ACCENT, _ => continue }; let (a, b) = ((vec2(a.x, a.z) + half) * s, ((vec2(b.x, b.z) + half) * s).min(half * 2. * s)); let a = a.max(Vec2::ZERO); u.rect([x0 + a.x, y + a.y, (b.x - a.x).max(3.), (b.y - a.y).max(3.)], 2., c); }
        u.text(l, y + side + 16., 11., "Select a window to change its size", SOFT);
    }
    fn rooms(&self, u: &mut Ui<Act>, l: f32, w: f32, foot: f32, store: &Store) {
        let ids: Vec<String> = ROOMS.iter().map(|r| r.0.to_string()).chain(store.rooms.iter().map(|r| r.id.clone())).collect(); let top = 98.; let bottom = foot - 48.; let rh = 46.; let over = (ids.len() as f32 * rh + 22. - (bottom - top)).max(0.); let scroll = self.scroll.min(over); self.depth.set(over);
        for (i, id) in ids.iter().enumerate() {
            let mine = i >= ROOMS.len(); let y = top + i as f32 * rh + if mine { 22. } else { 0. } - scroll; if y + rh < top || y > bottom { continue }
            let r = [l, y, w, rh - 6.]; let here = *id == self.room; let hot = u.hot(r); u.frame(r, 10., if here { ACCENT } else { LINE }, if hot && !here { LINE } else { CARD }, if here { 2. } else { 1. }); u.hit(r, Act::Load(id.clone()));
            match &self.naming { Some((n, s)) if n == id => { u.text(l + 14., y + 20., 14., &format!("{s}|"), ACCENT); u.button([l + w - 56., y + 6., 50., 28.], "OK", true, true, Act::None); }
                _ => { u.text(l + 14., y + 20., 14., &store.name(id), INK); if mine { let sure = self.remove.as_ref() == Some(id); u.button([l + w - 122., y + 6., 58., 28.], "Rename", false, true, Act::Rename(id.clone())); u.button([l + w - 60., y + 6., 54., 28.], if sure { "Sure?" } else { "Delete" }, sure, true, Act::Remove(id.clone())); } } }
        }
        if store.rooms.is_empty() { u.text(l, top + ROOMS.len() as f32 * rh + 24., 11.5, "Rooms you save will show up here.", SOFT); }
        u.rect([l - 10., bottom, w + 20., foot - bottom], 0., PAPER); u.button([l, bottom + 8., w, 32.], "Save as a new room", false, true, Act::SaveNew);
    }
}
fn tint(c: Rgb) -> Color { [c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255., 1.] }
/// 部屋の下のほうに出す短い知らせ (曲名など)。left は残り秒数
pub fn notice(u: &mut Ui<Act>, w: f32, h: f32, s: &str, left: f32) {
    let k = (left * 3.).min(1.); let fade = |c: Color| [c[0], c[1], c[2], c[3] * k]; let n = width(s, 14.) + 36.; let r = [((w - n) / 2.).round(), h * 0.82, n, 32.]; u.front(); u.rect(r, 16., fade(INK)); u.center(r, 14., s, fade(PAPER));
}
/// 編集していないときに、下のほうへカーソルを寄せると出るボタン
pub fn pills(w: f32, h: f32, mouse: Vec2) -> Ui<Act> {
    let mut u = Ui::new(Some(mouse)); u.front(); if mouse.y < h * 0.74 { return u }
    for (i, (s, t)) in [("Edit room", Tab::Furniture), ("My Rooms", Tab::Rooms)].into_iter().enumerate() { let r = [w / 2. - 100. + i as f32 * 102., h * 0.885, 98., 32.]; let hot = u.hot(r); u.frame(r, 16., INK, if hot { ACCENT } else { PAPER }, 1.5); u.center(r, 13.5, s, if hot { CARD } else { INK }); u.hit(r, Act::Open(t)); } u
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(e: &mut Editor, s: &mut Store, acts: &[Act]) { for a in acts { e.act(a.clone(), s); } }
    /// 真上から見下ろす視線
    fn above(x: f32, z: f32) -> Ray { (vec3(x, 10., z), vec3(0., -1., 1e-5).normalize()) }
    #[test]
    fn edits_undo_and_save() {
        let mut s = Store::open(None); let first = Layout::builtin("claude"); let mut e = Editor::new("claude", first.clone(), Tab::Furniture); let id = |n: &str| catalog().iter().position(|i| i.id == n).unwrap(); let n = first.0.len();
        // どの家具も足せて、部屋からはみ出さず、元に戻すと最初と同じになる
        for i in 1..catalog().len() { at(&mut e, &mut s, &[Act::Item(i)]); if catalog()[i].mount != Mount::Fixed { assert_eq!(e.layout.0.last().unwrap().item, i); } assert!(e.layout.0.last().unwrap().corners().iter().all(|c| c.x.abs() < HALF.x + 0.02 && c.z.abs() < HALF.y + 0.02), "{}", catalog()[i].name); at(&mut e, &mut s, &[Act::Swap, Act::Swap, Act::Turn, Act::Paint([9, 8, 7]), Act::Copy, Act::Delete]); assert!(e.mesh().len() > 1000); assert!(e.changed()); while !e.undo.is_empty() { e.back(false); } assert_eq!(e.layout, first, "{}", catalog()[i].name); assert!(!e.changed()); }
        // 机を動かすと、載っている物も同じだけ動く。消すと床に降りる
        let d = first.0.iter().position(|p| p.item == id("desk")).unwrap(); let kids = first.riders(d); assert!(!kids.is_empty()); let p = first.0[d].at;
        e.pick(Some(d)); e.grab(d, above(p.x, p.z), Vec2::ZERO); e.motion(vec2(-9., 0.), 1e4, above(p.x - 0.6, p.z + 0.5)); e.release(Vec2::ZERO);
        let q = e.layout.0[d].at; assert!(q.distance(p) > 0.5); for &k in &kids { assert!((e.layout.0[k].at - first.0[k].at).distance(q - p) < 1e-3); } at(&mut e, &mut s, &[Act::Delete]); assert_eq!(e.layout.0.len(), n - 1); assert!(e.layout.0[kids[0] - (kids[0] > d) as usize].at.y < 0.01);
        // 保存していないときは聞く。登録すると自分の部屋になり、元の部屋は変わらない
        at(&mut e, &mut s, &[Act::Done]); assert!(!e.done && e.ask.is_some()); at(&mut e, &mut s, &[Act::Keep]); assert!(e.done); assert_eq!((e.room.as_str(), s.rooms.len()), ("my-1", 1)); assert_eq!(s.layout("claude"), first); assert_eq!(s.layout("my-1"), e.layout);
        // 開いている部屋を消しても、中身は残っていて保存し直せる。捨てれば最初の部屋に戻る
        at(&mut e, &mut s, &[Act::Remove("my-1".into()), Act::Remove("my-1".into())]); assert!(s.rooms.is_empty() && e.changed()); at(&mut e, &mut s, &[Act::Load("fish".into()), Act::Discard]); assert_eq!((e.room.as_str(), &e.layout), ("fish", &Layout::builtin("fish")));
    }
    /// 部屋を広げると、家具は奥の壁との間合いを保ち、載っているものも一緒に動く。どんな広さでもはみ出さない
    #[test]
    fn resizes_the_room() {
        let mut s = Store::open(None);
        for key in ["claude", "fish"] {
            let first = Layout::builtin(key); let mut e = Editor::new(key, first.clone(), Tab::Size); at(&mut e, &mut s, &[Act::Area(4.)]); assert_eq!(e.layout.1, Vec2::splat(WIDE)); assert_eq!(e.layout.0.len(), first.0.len());
            for (p, q) in first.0.iter().zip(&e.layout.0).filter(|p| p.0.info().mount != Mount::Fixed) { assert!((q.at - p.at).distance(vec3(-1.7, 0., -1.7)) < 1e-3, "{}", p.info().name); }
            assert_eq!(Layout::parse(&e.layout.save()).unwrap().save(), e.layout.save()); at(&mut e, &mut s, &[Act::Area(1.)]); assert!(e.layout.0.iter().zip(&first.0).all(|(p, q)| p.at.distance(q.at) < 0.013));
            // いっぱいに散らかしてから狭めても、壁の外へは出ない。つまみを戻せば家具も戻る
            at(&mut e, &mut s, &[Act::Area(4.)]); for p in &mut e.layout.0 { p.at.x = -p.at.x; p.clamp(Vec2::splat(WIDE)); } e.layout.settle(); let wide = e.layout.clone(); let r = [0., 0., 100., 10.];
            e.mark(); e.slide = Some((3, r)); e.slid(vec2(0., 0.)); assert_eq!(e.layout.1, vec2(1.7, WIDE)); assert!(e.layout.0.iter().skip(1).filter(|p| p.info().mount != Mount::Fixed).all(|p| p.corners().iter().all(|c| c.x.abs() < 1.72 + 0.3 * (p.info().mount == Mount::Small) as u8 as f32))); assert!(e.mesh().len() > 1000);
            e.slid(vec2(100., 0.)); assert!(e.layout.0.iter().zip(&wide.0).all(|(p, q)| p.at.distance(q.at) < 1e-3)); e.release(Vec2::ZERO);
        }
    }
    /// 窓は壁を行き来でき、大きさが変わり、壁の穴も付いてくる。作り付けだったころの部屋にも同じ窓が付く
    #[test]
    fn edits_windows() {
        let mut s = Store::open(None); let first = Layout::builtin("claude"); let mut e = Editor::new("claude", first.clone(), Tab::Furniture); let i = first.0.iter().position(|p| p.info().hole.is_some()).unwrap();
        let ray = |to: Vec3| { let o = vec3(9., 6., 9.); (o, (to - o).normalize()) }; let open = |e: &Editor, left: bool, u: f32, y: f32| { let b = build(&e.layout); let h = e.layout.1; !b.idx[b.parts[0].1.clone()].chunks_exact(3).any(|t| { let p = [0, 1, 2].map(|k| b.verts[t[k] as usize]); if (if left { p[0].n.x } else { p[0].n.z }) < 0.9 || p.iter().any(|v| (if left { v.p.x + h.x } else { v.p.z + h.y }).abs() > 1e-3) { return false } let f = |v: Vec3| if left { vec2(v.z, v.y) } else { vec2(v.x, v.y) }; let q = p.map(|v| f(v.p)); let c = |a: Vec2, b: Vec2| (b - a).perp_dot(vec2(u, y) - a); let k = [c(q[0], q[1]), c(q[1], q[2]), c(q[2], q[0])]; k.iter().all(|x| *x >= 0.) || k.iter().all(|x| *x <= 0.) }) };
        assert!(open(&e, true, 0.213, 1.613) && !open(&e, true, 1.213, 1.613)); let glass = vec3(-1.7, 1.62, 0.2); assert_eq!(e.find(ray(glass)).map(|f| f.0), Some(i)); // ガラスのあたりでも選べる
        e.pick(Some(i)); e.grab(i, ray(glass), Vec2::ZERO); e.motion(vec2(-9., 0.), 1e4, ray(vec3(0.5, 1.7, -1.7))); e.release(Vec2::ZERO); let p = &e.layout.0[i]; assert_eq!((p.rot, p.at.z), (0., -1.7)); let (u, y) = (p.at.x + 0.213, p.at.y + 0.113); assert!(open(&e, false, u, y) && !open(&e, true, 0.213, 1.613));
        // 大きさ: 穴は決めたとおり、枠の太さは変わらない
        let r = [0., 0., 100., 10.]; let edge = |e: &Editor| e.layout.0[i].span().1.x - e.layout.0[i].hole().unwrap().x; let was = edge(&e); e.mark(); e.slide = Some((5, r)); e.slid(vec2(100., 0.)); e.release(Vec2::ZERO); assert!((e.layout.0[i].hole().unwrap().x - HOLE.1.x).abs() < 1e-3 && (edge(&e) - was).abs() < 1e-3); assert_eq!(Layout::parse(&e.layout.save()).unwrap().save(), e.layout.save());
        at(&mut e, &mut s, &[Act::Unsize]); assert_eq!(e.layout.0[i].size, Vec2::ONE); at(&mut e, &mut s, &[Act::Delete]); assert!(!open(&e, false, u, y)); let bare = e.layout.save(); assert!(Layout::parse(&bare).unwrap().0.iter().all(|p| p.info().hole.is_none())); // 窓のない部屋は、読み直しても窓なし
        // どの窓も、押しただけで空いた壁に付く
        for w in (0..catalog().len()).filter(|&w| catalog()[w].hole.is_some()) { e.act(Act::Item(w), &mut s); let j = e.layout.0.len() - 1; assert!(!e.layout.overlaps(j), "{}", catalog()[w].name); at(&mut e, &mut s, &[Act::Undo]); }
        let mut old = Layout::builtin("fish").save(); let a = old.as_array_mut().unwrap(); a.remove(1); a[0] = serde_json::json!(["shell", 0, 0, 0, 0, ["4d75ae", "5a83bb", "7f97b8", "e6eef7", "dbe6f2", "34508c"]]); assert_eq!(Layout::parse(&old).unwrap().save(), Layout::builtin("fish").save());
    }
    /// 動かしている間も照らし直し、古くなった全体の焼き直しは待たない
    #[test]
    fn relights_while_dragging() {
        let mut e = Editor::new("claude", Layout::builtin("claude"), Tab::Furniture); e.mesh(); e.lit = e.rev; // 焼けているものとして始める
        let i = e.layout.0.iter().position(|p| p.info().id == "desk").unwrap(); e.pick(Some(i)); e.turn(90.); e.wait = 0.; e.near = e.layout.clone(); e.update(0.); assert!(e.job.as_ref().unwrap().full);
        let p = e.layout.0[i].at; e.grab(i, above(p.x, p.z), Vec2::ZERO); e.motion(vec2(-9., 0.), 1e4, above(p.x - 0.5, p.z + 0.5)); assert!(e.job.is_none() && e.busy()); e.update(0.); assert!(!e.job.as_ref().unwrap().full);
        let t = std::time::Instant::now(); while e.job.is_some() && e.near != e.layout { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(std::time::Duration::from_millis(5)); e.update(0.005); } assert!(e.busy() && !e.ready() && e.dirty);
    }
}
