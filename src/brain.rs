//! キャラの行動。部屋の決まった場所へ歩き、そこに合うことをする。座標は床の (x, z)、向きは手前 (+z) が 0 で +x 側が正
use crate::cast::{Cast, Do, Seat, Spot};
use crate::items::World;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

const SPEED: f32 = 0.55; // 歩く速さ m/s
const TURN: f32 = 5.5; // 向きを変える速さ rad/s
const SIP: f32 = 7.; // お茶を飲む動きの長さ。tools/motions.py と合わせる

/// 10cm の升目で最短の道を探し、まっすぐ行ける所は間引く。行けなければ空
pub fn route(w: &World, a: Vec2, b: Vec2) -> Vec<Vec2> {
    if w.clear(a, b) { return vec![b] }
    let (Some(s), Some(g)) = (w.near(a), w.near(b)) else { return vec![] };
    let cell = |i| w.cell(i); let mut from = vec![u16::MAX; w.len()]; let mut q = std::collections::VecDeque::from([g]); from[g] = g as u16; // 目的地から広げる
    while let Some(i) = q.pop_front() { if i == s { break } for j in w.around(i) { if w.walkable(j) && from[j] == u16::MAX && w.clear(cell(i), cell(j)) { from[j] = i as u16; q.push_back(j); } } }
    let (mut path, mut i) = (vec![a, cell(s)], s);
    while i != g { if from[i] == u16::MAX { return vec![] } i = from[i] as usize; path.push(cell(i)); }
    path.push(b);
    let (mut out, mut i) = (vec![], 0);
    while i + 1 < path.len() { let j = (i + 1..path.len()).rev().find(|&j| w.clear(path[i], path[j])).unwrap_or(i + 1); out.push(path[j]); i = j; }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Stand, Walk, On, Sit, Off }

pub struct Brain {
    pub pos: Vec2, pub y: f32, pub yaw: f32, pub phase: Phase,
    pub lower: (&'static str, f32), pub upper: (&'static str, f32),
    /// 直前の姿勢からの移り変わり 0→1。cut が立ったらモデル側で今の姿勢を控える
    pub mix: f32, pub cut: bool,
    pub look: (f32, f32), pub gaze: (f32, f32),
    /// カーソルの向き (顔から見た右, 上)。±1
    pub cursor: Option<(f32, f32)>,
    /// 曲が鳴っている。踊ったり、揺れながら聴いたりしやすくなる
    pub playing: bool,
    pub hour: f32,
    /// 背中を倒している角度と、手と小道具を机の上へ持ち上げている量 (上, 前)
    pub lean: f32, pub reach: Vec2,
    pub cast: &'static Cast, pub world: std::rc::Rc<World>,
    spot: usize, path: Vec<Vec2>, goal: Option<usize>, want: f32, act: &'static str, t: f32, dur: f32, left: u32, seat: Seat,
    react: f32, blink: f32, time: f32, rng: u64,
}

const NOWHERE: usize = usize::MAX;
fn ease(t: f32) -> f32 { let t = t.clamp(0., 1.); t * t * (3. - 2. * t) }
fn wrap(a: f32) -> f32 { (a + PI).rem_euclid(TAU) - PI }

impl Brain {
    pub fn new(cast: &'static Cast, world: std::rc::Rc<World>, hour: f32, seed: u64) -> Self {
        Brain { pos: world.start, y: 0., yaw: 0.78, phase: Phase::Stand, lower: ("idle", 0.), upper: ("idle", 0.), mix: 1., cut: false, look: (0., 0.), gaze: (0., 0.), cursor: None, playing: false, hour, lean: 0., reach: Vec2::ZERO, cast, world,
            spot: NOWHERE, path: vec![], goal: None, want: 0.78, act: "wave", t: 0., dur: 2.6, left: 0, seat: Seat { pos: Vec2::ZERO, near: Vec2::ZERO, y: 0., hop: 0., lean: 0. }, react: 2.6, blink: 2., time: 0., rng: seed | 1 }
    }
    fn at(&self, i: usize) -> Option<&Spot> { self.world.spots.get(i) }
    fn spot_is(&self, name: &str) -> bool { self.at(self.spot).is_some_and(|s| s.name == name) }
    fn by_cat(&self) -> bool { self.spot_is("cat") }
    fn rand(&mut self, a: f32, b: f32) -> f32 { self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17; a + (b - a) * ((self.rng >> 40) as f32 / (1u64 << 24) as f32) }
    fn clips(&mut self, lower: &'static str, upper: &'static str) {
        if (self.lower.0, self.upper.0) == (lower, upper) { return }
        if self.lower.0 != lower { self.lower = (lower, 0.); }
        self.upper = (upper, if upper == lower { self.lower.1 } else { 0. });
        self.mix = 0.; self.cut = true;
    }
    fn night(&self) -> bool { self.hour >= 22. || self.hour < 6. }
    fn seated(&self) -> bool { self.phase == Phase::Sit }
    pub fn asleep(&self) -> bool { self.seated() && self.act == "sleep" && self.react <= 0. }
    pub fn moving(&self) -> bool { matches!(self.phase, Phase::Walk | Phase::On | Phase::Off) || self.mix < 1. || matches!(self.upper.0, "dance" | "clap") }
    pub fn label(&self) -> (Phase, &'static str) { (self.phase, self.act) }

    fn begin(&mut self, clip: &'static str, turn: f32, dur: f32) { self.act = clip; self.t = 0.; self.dur = dur; self.want = self.at(self.spot).map_or(self.yaw, |s| s.yaw) + turn; }
    /// その場所ですることを選ぶ。直前と同じものは避ける
    fn next_act(&mut self) {
        if self.act == "eat" { return self.begin("dizzy", 0., 6.65) } // 食べ終わると、空のおひつをかぶって目を回す
        let world = self.world.clone(); let Some(s) = world.spots.get(self.spot) else { return };
        let (night, playing) = (self.night(), self.playing); let w = |a: &Do, last: &str| if a.clip == last && s.acts.len() > 1 { 0. } else if a.clip == "sleep" && night { a.w * 5. } else if playing && matches!(a.clip, "dance" | "nod") { a.w * 8. } else { a.w };
        let mut r = { let total = s.acts.iter().map(|a| w(a, self.act)).sum(); self.rand(0., total) };
        let last = self.act; let a = s.acts.iter().find(|a| { r -= w(a, last); r < 0. }).unwrap_or(&s.acts[0]);
        let dur = self.rand(a.dur.0, a.dur.1); self.begin(a.clip, a.turn, dur);
    }
    fn choose(&mut self) {
        // 今いる場所と同じ種類は避ける (ほかになければ、同じ場所だけ避ける)
        let world = self.world.clone(); let spots = &world.spots; let here = self.at(self.spot).map(|s| s.name); let only = spots.iter().all(|s| Some(s.name) == here); let (now, playing) = (self.spot, self.playing);
        let w = |i: usize| if if only { i == now } else { Some(spots[i].name) == here } { 0. } else { let same = spots.iter().filter(|s| s.name == spots[i].name).count(); spots[i].w * if playing && spots[i].name == "floor" { 2.5 } else { 1. } / (same as f32).sqrt() }; // 同じ家具がいくつあっても、入り浸らない
        let total: f32 = (0..spots.len()).map(w).sum(); if total <= 0. { return self.next_act() }
        let mut r = self.rand(0., total); let i = (0..spots.len()).find(|&i| { r -= w(i); r < 0. }).unwrap_or(spots.len() - 1); self.travel(i)
    }
    /// 名前の場所へ行く (確認用)
    pub fn go(&mut self, name: &str) -> bool { let i = self.world.spots.iter().position(|s| s.name == name); if let Some(i) = i { self.travel(i); } i.is_some() }
    /// 着いて、することを始めたか (確認用)
    pub fn arrived(&self) -> bool { self.goal.is_none() && (self.phase == Phase::Stand || self.seated() && self.t > 0.5) }
    /// 今いる場所ですることを決め打ちする (確認用)
    pub fn force(&mut self, clip: &str) { if let Some(a) = self.cast.clips.iter().chain(&["sleep"]).find(|a| **a == clip) { self.act = a; (self.t, self.dur, self.react) = (0., 60., 0.); } }
    /// すぐに次のことを始める
    pub fn skip(&mut self) { if matches!(self.phase, Phase::Stand | Phase::Sit) { self.react = 0.; self.choose(); } }
    /// 指示された床の場所へ行く
    pub fn walk_to(&mut self, p: Vec2) {
        if matches!(self.phase, Phase::On | Phase::Off) || !self.world.reachable(p) { return }
        self.goal = Some(NOWHERE); self.path = vec![p]; self.react = 0.;
        if self.seated() { self.leave() } else { self.path = self.route(self.pos, p); self.phase = Phase::Walk; }
    }
    fn travel(&mut self, i: usize) {
        self.goal = Some(i); if self.act == "eat" { self.act = "walk"; } // 途中でやめたら、目は回さない
        if self.seated() { return self.leave() }
        self.path = self.route(self.pos, self.at(i).unwrap().stand);
        if let Some(s) = self.at(i).unwrap().seat { self.path.push(s.near); }
        self.phase = Phase::Walk;
    }
    fn leave(&mut self) { self.phase = Phase::Off; self.t = if self.lean.abs() > 0.2 { -0.7 } else { 0. }; } // 寝ていたら、起き上がってから
    fn route(&self, a: Vec2, b: Vec2) -> Vec<Vec2> { route(&self.world, a, b) }
    /// 頭の位置
    pub fn head(&self) -> Vec3 { let (s, c) = self.lean.sin_cos(); let back = -0.48 * s; vec3(self.pos.x + back * self.yaw.sin(), self.y + if self.seated() { 0.465 + 0.48 * c } else { 1.10 }, self.pos.y + back * self.yaw.cos()) }

    pub fn click(&mut self) {
        if self.react > 0. || matches!(self.phase, Phase::On | Phase::Off) || matches!(self.act, "eat" | "dizzy") && self.phase == Phase::Stand { return }
        let (r, seated) = (self.rand(0., 1.), self.seated());
        let (c, d) = if self.act == "sleep" || r < 0.3 { ("sorry", 4.) } else if self.cast.fish && r < 0.6 { ("laugh", 2.95) } else if r < 0.72 { ("clap", 2.75) } else if r < 0.86 || seated { ("wave", 2.6) } else { ("bow", 3.2) };
        if self.asleep() { self.begin("sit", 0., 12.); }
        self.react = d; let lower = if seated { "sit" } else { c }; self.clips(lower, c); self.upper.1 = 0.; if !seated { self.lower.1 = 0.; }
    }

    pub fn update(&mut self, dt: f32) {
        let lean = if !self.seated() || self.t < 0. { 0. } else if self.asleep() && self.spot_is("desk") { -0.85 } else if self.asleep() || self.act == "sit" { self.seat.lean } else { self.seat.lean * 0.72 };
        self.lean += (lean - self.lean) * (1. - (-dt * if lean != 0. { 2.6 } else { 5. }).exp());
        let up = self.upper.0; let reach = if self.seated() && self.spot_is("desk") { self.cast.reach.iter().find(|r| r.0 == up).map_or(Vec2::ZERO, |r| vec2(r.1, r.2)) } else { Vec2::ZERO };
        self.reach = self.reach.lerp(reach, 1. - (-dt * 9.).exp());
        self.time = (self.time + dt) % crate::DAY; self.t += dt; self.lower.1 += dt; self.upper.1 += dt; self.mix = (self.mix + dt / 0.38).min(1.);
        self.blink -= dt; if self.blink < -0.16 { self.blink = self.rand(1.8, 6.); }
        if self.react > 0. {
            self.react -= dt; self.t -= dt; // していたことの残り時間は止めておく
            self.turn(if self.seated() { self.want } else { 0.78 }, dt); self.eyes(dt); return
        }
        match self.phase {
            Phase::Stand => {
                self.clips(self.act, self.act); self.turn(self.want, dt);
                if self.t >= self.dur { if self.act == "eat" { self.next_act() } else if self.left > 0 { self.left -= 1; self.next_act() } else { self.choose() } }
            }
            Phase::Walk => match self.path.first().copied() {
                Some(p) => {
                    let v = p - self.pos; let step = SPEED * dt;
                    self.want = v.x.atan2(v.y); self.turn(self.want, dt);
                    let ahead = wrap(self.want - self.yaw).cos().max(0.); // 向きが合うまでは進まない
                    if v.length() <= step { self.pos = p; self.path.remove(0); } else { self.pos += v.normalize() * step * ahead * ahead; }
                    self.clips("walk", "walk"); self.t = 0.;
                }
                None => {
                    let i = self.goal.take().unwrap_or(NOWHERE); self.spot = i; let world = self.world.clone();
                    let Some(s) = world.spots.get(i) else { self.phase = Phase::Stand; self.begin("idle", 0., 6.); self.want = 0.78; self.left = 0; return };
                    self.left = self.rand(s.n.0 as f32, s.n.1 as f32 + 0.99) as u32 - 1;
                    if let Some(seat) = s.seat { self.seat = seat; self.want = s.yaw; self.act = "idle"; self.phase = Phase::On; self.t = -0.45; } else { self.phase = Phase::Stand; self.next_act(); }
                }
            },
            Phase::On => {
                self.turn(self.want, dt);
                if self.t < 0. { self.clips("idle", "idle"); } // 向き直ってから跳ぶ
                else {
                    self.clips("leap", "leap"); let t = self.t.min(0.995); (self.lower.1, self.upper.1) = (t, t);
                    let u = ease((t - 0.22) / 0.70); self.pos = self.seat.near.lerp(self.seat.pos, u); self.y = self.seat.y * u + self.seat.hop * (PI * u).sin();
                    if self.t >= 1. { self.phase = Phase::Sit; self.y = self.seat.y; self.pos = self.seat.pos; self.act = ""; self.next_act(); self.clips("sit", "sit"); self.t = -0.8; }
                }
            }
            Phase::Sit => {
                self.turn(self.want, dt);
                if self.t >= 0. { self.clips("sit", if self.act == "sleep" { "sit" } else { self.act }); }
                if self.t >= self.dur { if self.left > 0 { self.left -= 1; self.next_act() } else { self.choose() } }
            }
            Phase::Off => {
                let c = if self.t < 0. { "sit" } else { "idle" }; self.clips(c, c); let u = ease(self.t / 0.7);
                self.pos = self.seat.pos.lerp(self.seat.near, u); self.y = self.seat.y * (1. - u) + self.seat.hop * (PI * u).sin();
                if self.t >= 0.7 {
                    self.y = 0.; self.pos = self.seat.near; let stand = self.at(self.spot).map_or(self.pos, |s| s.stand);
                    match self.goal { Some(NOWHERE) => { let p = self.path[0]; self.path = self.route(stand, p); } Some(i) => { self.pos = stand; self.travel(i); self.pos = self.seat.near; } None => {} }
                    if stand != self.pos { self.path.insert(0, stand); }
                    self.phase = Phase::Walk;
                }
            }
        }
        self.eyes(dt);
    }
    fn turn(&mut self, to: f32, dt: f32) { let a = wrap(to - self.yaw); self.yaw = wrap(self.yaw + a * (1. - (-dt * TURN).exp()) + a.signum() * (0.6 * dt).min(a.abs() * 0.2)); }
    /// 首と目の向き。手が空いているときはカーソルを追い、そうでなければ時々あちこちを見る
    fn eyes(&mut self, dt: f32) {
        let s = (self.time * 0.55).sin(); let idle = (if s.abs() > 0.75 { s.signum() * 0.5 } else { 0. }, 0.);
        let (look, gaze) = if self.asleep() && self.lean > 0.3 { ((0.55, 0.03 * (self.time * 1.4).sin()), (0., 0.)) } // 枕に頬をつける
            else if self.asleep() && self.lean < -0.3 { ((0.75, 0.05 + 0.02 * (self.time * 1.4).sin()), (0., 0.)) } // 机に突っ伏す
            else if self.asleep() { ((0.10, 0.34 + 0.03 * (self.time * 1.4).sin()), (0., 0.)) }
            else if self.react > 0. { ((0., 0.), self.cursor.unwrap_or((0., 0.))) }
            else { match self.act {
                "read" | "write" if self.phase != Phase::Walk => ((0., 0.10), ((self.time * 0.9).sin() * 0.45, -0.8)),
                "type" if self.phase != Phase::Walk => ((0., 0.08), ((self.time * 1.3).sin() * 0.3, -0.7)),
                _ if self.phase == Phase::Stand && self.by_cat() => ((0., 0.22), (0., -0.7)),
                "sit" | "idle" | "bored" if self.phase != Phase::Walk => self.cursor.map_or(((idle.0 * 0.4, 0.), idle), |c| ((c.0 * 0.35, -c.1 * 0.2), c)),
                _ => ((0., 0.), idle),
            } };
        let (a, b) = (1. - (-dt * 4.).exp(), 1. - (-dt * 12.).exp());
        self.look.0 += (look.0 - self.look.0) * a; self.look.1 += (look.1 - self.look.1) * a; self.gaze.0 += (gaze.0 - self.gaze.0) * b; self.gaze.1 += (gaze.1 - self.gaze.1) * b;
    }
    /// 食べる・目を回す・笑う間の (口を開ける, 目を細める, 口をすぼめる, 照れる, まぶたの下がり)。1口の時刻は元の anim.py の a_eat に合わせてある
    fn feast(&self) -> Option<(f32, bool, bool, bool, f32)> {
        let (up, t) = self.upper; let q = (t - 0.35) / 1.4;
        Some(match up {
            "eat" if (0. ..4.).contains(&q) => { let q = q % 1.; (((q - 0.28) / 0.12).min((0.56 - q) / 0.06).clamp(0., 1.), (0.56..0.96).contains(&q), false, true, 0.) }
            "eat" => (0., false, t > 5.95, false, 0.),
            "dizzy" if (1.2..5.4).contains(&t) => (0., false, true, false, 0.25),
            "dizzy" => (0., t > 6., false, t > 6., 0.),
            "laugh" => (if t < 2.6 { 1. } else { 0. }, true, false, true, 0.),
            _ => return None,
        })
    }
    pub fn expression(&self, name: &str) -> f32 {
        if let Some((open, happy, o, shy, lid)) = self.feast() {
            let on = |b: bool| if b { 1. } else { 0. };
            return match name { "mouth_open" => if self.upper.0 == "laugh" { 0. } else { open }, "happy" => on(happy), "mouth_o" => on(o), "blush" => on(shy), "smile" => if o { 0. } else { 1. - open }, "blink" => if happy { 0. } else { lid.max(on(self.blink < 0.)) }, _ => 0. }
        }
        let (up, t) = self.upper; let on = |b: bool| if b { 1. } else { 0. };
        let happy = self.react > 0. && matches!(up, "bow" | "sorry") || up == "sorry" || self.phase == Phase::Stand && self.by_cat() && self.t > 1.5;
        let sip = if up == "sip" { (t % SIP) / SIP } else { 0. }; let drink = (0.28..0.50).contains(&sip) || (0.69..0.88).contains(&sip); let happy = happy || up == "nod" || up == "clap" || up == "dance" && (t * 0.3).sin() > 0. || drink; // 飲むときは目を細める
        let yawn = up == "yawn" && (0.8..3.0).contains(&t); let stretch = up == "stretch" && (1.2..3.4).contains(&t);
        match name {
            "blink" => if self.asleep() || yawn || stretch { 1. } else if happy { 0. } else if self.blink < 0. { 1. - (self.blink + 0.08).abs() / 0.08 } else { 0. },
            "happy" => on(happy && !self.asleep()),
            "blush" => on(happy && up != "nod") * 0.8,
            "mouth_open" => on(yawn),
            "mouth_o" => if (0.06..0.18).contains(&sip) { 0.8 } else { on(up == "search") * 0.6 }, // ふうっと冷ます
            "smile" if self.cast.fish => on(!yawn && up != "search"), // 素の顔は口を開けて笑っているので、普段は閉じておく
            "smile" => on(!yawn && up != "search" && (happy || up == "wave" || self.act == "sit" || self.asleep() || self.act == "read" && (self.time * 0.13).sin() > 0.5)),
            _ => 0.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cast::CAST, items::{Layout, Mount, Placed, catalog}};
    use std::rc::Rc;
    fn home(c: &'static Cast) -> Layout { Layout::builtin(c.key) }
    #[test]
    fn every_spot_is_reachable_without_crossing_furniture() {
        for c in &CAST { let w = World::new(&home(c), c); let kinds: std::collections::BTreeSet<_> = w.spots.iter().map(|s| s.name).collect();
            let want: &[&str] = if c.fish { &["bag", "bed", "cat", "counter", "desk", "floor", "fridge"] } else { &["cat", "desk", "floor", "shelf", "soft"] }; assert_eq!(kinds.into_iter().collect::<Vec<_>>(), want, "{}", c.key);
            for a in &w.spots { assert!(w.free(a.stand), "{}", a.name); for b in &w.spots { let mut p = a.stand; let r = route(&w, p, b.stand); assert!(!r.is_empty(), "{}→{}", a.name, b.name); for q in r { for i in 0..=50 { assert!(w.free(p.lerp(q, i as f32 / 50.)), "{}→{}", a.name, b.name); } p = q; } assert_eq!(p, b.stand); } } }
    }
    /// 和室と貴族の部屋: 名前の間違いも重なりもなく、どちらのキャラも、座る所すべてへ行けて暮らせる。様式は保存しても残る
    #[test]
    fn themed_rooms_work_for_everyone() {
        for (key, _, text) in crate::items::ROOMS.iter().skip(2) {
            let l = Layout::builtin(key); let v: serde_json::Value = serde_json::from_str(text).unwrap(); assert_eq!(l.0.len(), v.as_array().unwrap().len(), "{key}"); assert_eq!(l.0[0].info().id, format!("shell_{key}")); assert_eq!(Layout::parse(&l.save()).unwrap().save(), l.save());
            for i in 1..l.0.len() { assert!(!l.overlaps(i), "{key} {} が重なる", l.0[i].info().name); let p = &l.0[i]; if p.info().mount == Mount::Small { let y = l.support(i, vec2(p.at.x, p.at.z), p.at.y + 0.02); assert!((p.at.y - y).abs() < 0.02, "{key} {} が浮いている {y}", p.info().name); } }
            for (k, c) in CAST.iter().enumerate() {
                let w = World::new(&l, c); let kinds: std::collections::BTreeSet<_> = w.spots.iter().map(|s| s.name).collect(); let want: &[&str] = if *key == "washitsu" { &["bed", "cat", "counter", "desk", "floor", "soft"] } else { &["cat", "desk", "floor", "shelf", "soft"] }; assert_eq!(kinds.into_iter().collect::<Vec<_>>(), want, "{key} {}", c.key);
                if *key == "manor" { assert_eq!(w.spots.iter().filter(|s| s.name == "soft").count(), 2); } let seen = live(c, w, 0.5, k as u64 + 1); assert!(seen.keys().any(|s| s.starts_with("Sit")), "{key} {seen:?}");
            }
        }
    }
    #[test]
    fn uses_only_loaded_clips() { for c in &CAST { for a in c.ways.iter().flat_map(|s| s.3) { assert!(a.clip == "sleep" || c.clips.contains(&a.clip), "{} {}", c.key, a.clip); } } }
    /// 5分で1日が過ぎる速さで暮らす
    fn live(c: &'static Cast, w: World, hours: f32, seed: u64) -> std::collections::BTreeMap<String, f32> {
        let dt = 1. / 30.; let mut b = Brain::new(c, Rc::new(w), 12., seed * 7919); let mut seen = std::collections::BTreeMap::<String, f32>::new(); let mut stuck = 0.;
        for i in 0..(hours * 108000.) as u32 {
            let p = (b.pos, b.y, b.phase, b.lower.0, b.act); b.hour = (i as f32 * dt / 300.) % 24.; b.playing = b.hour > 12.;
            b.update(dt); if i % 9973 == 0 { b.click(); } if i % 20011 == 0 { b.walk_to(vec2(0.2, 1.0)); }
            assert!(b.pos.distance(p.0) < 0.075 && (b.y - p.1).abs() < 0.09, "跳んだ {p:?} → {:?} {:?}", b.pos, b.phase); assert!(b.pos.is_finite() && b.yaw.is_finite());
            assert!(b.lower.0 == "sit" || b.phase != Phase::Sit || b.t < 0.); if p.4 == "eat" && b.act != "eat" && b.phase == Phase::Stand && b.act != "idle" { assert_eq!(b.act, "dizzy"); }
            stuck = if b.phase == Phase::Walk && b.react <= 0. { stuck + dt } else { 0. }; assert!(stuck < 25., "歩き続け {:?} {:?}", b.pos, b.path);
            *seen.entry(format!("{:?} {}", b.phase, b.act)).or_default() += dt;
        }
        seen
    }
    fn lives_well(c: &'static Cast, need: &[&str]) { for seed in 1..3 { let seen = live(c, World::new(&home(c), c), 2., seed); for k in need { assert!(seen.contains_key(*k), "{k}: {seen:?}"); } } }
    #[test] fn claude_lives_well() { lives_well(&CAST[0], &["Sit read", "Sit write", "Sit type", "Sit sleep", "Stand search", "Stand stretch", "Stand dance", "Sit sip", "Sit nod"]); }
    #[test] fn fish_lives_well() { lives_well(&CAST[1], &["Sit type", "Sit write", "Sit sleep", "Stand read", "Stand search", "Stand eat", "Stand dizzy", "Stand laugh", "Stand dance", "Sit sip", "Sit nod"]); }
    /// でたらめに並べた部屋でも (足の踏み場がなくても) 止まらずに暮らす
    #[test]
    fn lives_in_any_room() {
        let mut r = 9u64; let mut rand = |n: f32| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r >> 40) as f32 / (1u64 << 24) as f32 * n }; let mut sat = 0;
        for k in 0..60 { let half = crate::items::room(crate::items::HALF * vec2(1. + (k % 5) as f32 * 0.25, 1. + (k % 3) as f32 * 0.5)); let mut l = Layout(vec![Placed::new(0, Vec3::ZERO, 0.)], half); // 広さもいろいろ
            for _ in 0..(k * 40 / 60) { let i = 1 + rand(catalog().len() as f32 - 1.01) as usize; let mut p = Placed::new(i, vec3((rand(2.) - 1.) * half.x, rand(3.), (rand(2.) - 1.) * half.y), (rand(24.) as i32 * 15) as f32); if p.info().mount == Mount::Fixed { continue } if p.info().mount != Mount::Wall { p.at.y = 0.; } p.clamp(half); l.0.push(p); }
            l.settle(); let again = Layout::parse(&l.save()).unwrap(); assert_eq!((again.0.len(), again.1), (l.0.len(), l.1));
            let c = &CAST[k % 2]; let seen = live(c, World::new(&l, c), 0.12, k as u64 + 1); sat += seen.keys().any(|s| s.starts_with("Sit")) as u32; }
        assert!(sat > 20, "座れた部屋 {sat}");
    }
}
