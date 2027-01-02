//! 部屋で暮らすキャラ。見た目 (モデル) と、どこで何をするか
use glam::Vec2;

/// することひとつ: 上半身の動き、向き (その場所の向きからの差)、続ける秒数、選ばれやすさ
pub struct Do { pub clip: &'static str, pub turn: f32, pub dur: (f32, f32), pub w: f32 }
const fn d(clip: &'static str, turn: f32, a: f32, b: f32, w: f32) -> Do { Do { clip, turn, dur: (a, b), w } }
/// 座る所。near から pos へ跳び乗る。y: 体の高さ (椅子の座面 0.34 が 0)、hop: 跳ぶ高さ、lean: 背中を倒す角度
#[derive(Clone, Copy)]
pub struct Seat { pub pos: Vec2, pub near: Vec2, pub y: f32, pub hop: f32, pub lean: f32 }
/// 家具の前か上。どこにあるかは、部屋の並べ方から決まる (items.rs の World)。n: 続けてする数。w: 選ばれやすさ
pub struct Spot { pub name: &'static str, pub stand: Vec2, pub yaw: f32, pub seat: Option<Seat>, pub acts: &'static [Do], pub n: (u32, u32), pub w: f32 }
type Way = (&'static str, (u32, u32), f32, &'static [Do]);
const CAT: Way = ("cat", (1, 1), 0.6, &[d("bored", 0., 6., 9., 1.)]); // 眠る猫を眺める

/// ways: 家具の種類ごとの過ごし方。reach: 膝の上ですることを机の上でするために、手と小道具を (上, 前) へ動かす量
pub struct Cast { pub key: &'static str, pub name: &'static str, pub glb: &'static [u8], pub outline: [u8; 3], /** 使う動き。ほかは読み込まない */ pub clips: &'static [&'static str], pub ways: &'static [Way], pub reach: &'static [(&'static str, f32, f32)], pub fish: bool }
impl Cast { pub fn acts(&self, kind: &str) -> ((u32, u32), f32, &'static [Do]) { let w = self.ways.iter().find(|w| w.0 == kind).expect("過ごし方"); (w.1, w.2, w.3) } }
pub static CAST: [Cast; 2] = [
    Cast {
        key: "claude", name: "Claude", glb: include_bytes!("../assets/claude.glb"), outline: [0x5B, 0x2A, 0x1A], fish: false,
        clips: &["idle", "walk", "wave", "bow", "bored", "yawn", "stretch", "sit", "leap", "search", "write", "read", "sorry", "think", "type", "sip", "dance", "nod", "clap"],
        reach: &[("read", 0.125, 0.07), ("write", 0.125, 0.07), ("type", 0.055, 0.06)],
        ways: &[
            ("bed", (2, 4), 1.8, &[d("read", 0., 25., 60., 4.), d("sleep", 0., 40., 100., 2.), d("sit", 0., 10., 22., 1.), d("yawn", 0., 4.2, 4.2, 0.6), d("nod", 0., 12.8, 25., 0.4)]),
            ("bag", (2, 4), 1.6, &[d("read", 0., 25., 60., 4.), d("type", 0., 15., 40., 2.), d("sit", 0., 8., 18., 1.5), d("sleep", 0., 30., 70., 0.7), d("sip", 0., 14., 28., 1.5), d("nod", 0., 12.8, 25., 0.5)]),
            ("soft", (2, 4), 1.8, &[d("read", 0., 25., 60., 4.), d("type", 0., 15., 40., 1.2), d("sit", 0., 10., 22., 2.), d("think", 0., 6., 12., 1.), d("sleep", 0., 30., 80., 0.7), d("sip", 0., 14., 28., 2.2), d("nod", 0., 12.8, 25., 0.5)]),
            ("desk", (2, 5), 1.8, &[d("write", 0., 25., 60., 4.), d("type", 0., 25., 60., 3.), d("think", 0., 6., 12., 1.5), d("read", 0., 12., 30., 1.5), d("sip", 0., 14., 28., 1.5)]),
            ("shelf", (1, 3), 1.2, &[d("search", 0., 7., 14., 3.), d("read", -2.2, 10., 24., 2.5), d("think", -2.4, 5., 9., 1.)]),
            ("counter", (1, 1), 0.5, &[d("think", 0., 5., 9., 2.), d("idle", 0., 4., 8., 1.), d("sip", 0., 14., 28., 1.2)]),
            ("fridge", (1, 1), 0.5, &[d("think", 0., 5., 9., 2.), d("idle", 0., 4., 8., 1.)]),
            ("floor", (1, 3), 0.8, &[d("stretch", 0., 5., 5., 2.), d("yawn", 0., 4.2, 4.2, 1.), d("bored", 0., 6., 12., 1.5), d("idle", 0., 4., 9., 2.), d("read", 0., 10., 24., 1.5), d("bow", 0., 3.2, 3.2, 0.7), d("dance", 0., 9.6, 19., 0.5), d("sip", 0., 14., 28., 0.6)]),
            CAT,
        ],
    },
    // クジラのメイド。小道具はごはん: read=炊飯器をのぞく type=おにぎりを握る write=おひつを混ぜる search=おひつを抱えて見回す eat=食べる (続けて dizzy)
    // ほとんどベッドかこたつかクッションの上にいて、立つのは食べ物のため
    Cast {
        key: "fish", name: "Deepseek", glb: include_bytes!("../assets/fish.glb"), outline: [0x23, 0x2C, 0x55], fish: true,
        clips: &["idle", "walk", "wave", "bow", "bored", "yawn", "stretch", "sit", "leap", "search", "write", "read", "sorry", "think", "type", "laugh", "eat", "dizzy", "sip", "dance", "nod", "clap"],
        reach: &[("type", 0.165, 0.05), ("write", 0.14, 0.10)],
        ways: &[
            ("bed", (2, 5), 4., &[d("sleep", 0., 40., 100., 4.), d("sit", 0., 15., 35., 2.), d("type", 0., 15., 35., 2.), d("yawn", 0., 4.2, 4.2, 1.), d("think", 0., 6., 12., 0.7), d("nod", 0., 12.8, 25., 0.6)]),
            ("bag", (2, 4), 2.2, &[d("type", 0., 20., 45., 3.), d("sit", 0., 12., 30., 2.5), d("write", 0., 15., 35., 1.5), d("sleep", 0., 30., 70., 1.5), d("sip", 0., 14., 28., 1.2), d("nod", 0., 12.8, 25., 0.6)]),
            ("soft", (2, 4), 2., &[d("type", 0., 20., 45., 3.), d("sit", 0., 12., 30., 2.5), d("write", 0., 15., 35., 1.), d("sleep", 0., 30., 70., 1.5), d("sip", 0., 14., 28., 1.5), d("nod", 0., 12.8, 25., 0.6)]),
            ("desk", (2, 4), 2.2, &[d("type", 0., 24., 50., 3.), d("write", 0., 20., 45., 3.), d("think", 0., 6., 12., 1.), d("sleep", 0., 30., 60., 1.5), d("sip", 0., 14., 28., 1.5)]),
            ("shelf", (1, 2), 0.7, &[d("search", 0., 7., 14., 3.), d("think", 0.5, 5., 9., 1.)]),
            ("counter", (1, 2), 1.6, &[d("think", 0., 5., 9., 2.), d("search", 0.5, 6., 11., 2.), d("eat", 2.4, 6.65, 6.65, 2.), d("sip", 0., 14., 28., 1.0)]),
            ("fridge", (1, 2), 1., &[d("search", 0., 6., 12., 3.), d("think", 0.6, 5., 9., 1.)]),
            ("floor", (1, 2), 1.2, &[d("read", 0., 12., 24., 3.), d("eat", 0., 6.65, 6.65, 2.), d("laugh", 0., 2.95, 2.95, 1.2), d("yawn", 0., 4.2, 4.2, 1.5), d("bored", 0., 6., 12., 1.), d("dance", 0., 9.6, 19., 0.6)]),
            CAT,
        ],
    },
];
