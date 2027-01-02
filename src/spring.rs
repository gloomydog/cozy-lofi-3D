//! 髪の揺れもの物理。ボーン先端をVerlet積分し、慣性・重力・形状復元・体との衝突を扱う
use glam::{Mat4, Quat, Vec3, vec3};

const STEP: f32 = 1. / 60.;

pub struct Joint {
    pub node: usize,
    pub parent: usize,
    pub len: f32,
    /// 付け根0 → 毛先1
    pub depth: f32,
    pub phase: f32,
    /// 前髪: 短く横へ流れているので、重さで垂れ下がらないようにして軽やかに揺らす
    pub bang: bool,
}
/// 体の当たり判定 (ノードのローカル座標のカプセル)
pub struct Collider { pub node: usize, pub a: Vec3, pub b: Vec3, pub r: f32 }

pub struct Springs {
    pub joints: Vec<Joint>,
    pub colliders: Vec<Collider>,
    /// 先端の現在/直前位置 (ワールド, m)
    tail: Vec<(Vec3, Vec3)>,
    /// 初期姿勢で既に近い組は、押し出しすぎないよう半径を縮める [joint][collider]
    radius: Vec<Vec<f32>>,
    time: f32,
    acc: f32,
    root: Vec3,
    head: Vec3,
    ready: bool,
}

pub fn closest(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0., 1.)
}

impl Springs {
    /// rest: 初期姿勢のグローバル行列
    pub fn new(joints: Vec<Joint>, colliders: Vec<Collider>, rest: &[Mat4]) -> Self {
        let radius = joints.iter().map(|j| {
            let p = rest[j.node].transform_point3(Vec3::Y * j.len);
            colliders.iter().map(|c| {
                let q = closest(p, rest[c.node].transform_point3(c.a), rest[c.node].transform_point3(c.b));
                c.r.min(p.distance(q) - 0.002).max(0.)
            }).collect()
        }).collect();
        Springs { tail: vec![(Vec3::ZERO, Vec3::ZERO); joints.len()], joints, colliders, radius, time: 0., acc: 0., root: Vec3::ZERO, head: Vec3::ZERO, ready: false }
    }

    /// 次の update で、その場の姿勢から揺れ始める
    pub fn reset(&mut self) { self.ready = false; }

    /// locals: 髪は初期姿勢のローカル行列。globals: 計算済みの全身。world: モデル→ワールド
    pub fn update(&mut self, locals: &[Mat4], globals: &mut [Mat4], world: Mat4, dt: f32) {
        let origin = world.w_axis.truncate();
        // 掴んで素早く動かしたときに暴れすぎないよう、移動の一部だけを慣性として伝える
        let moved = origin - self.root;
        let carry = moved - (moved * 0.2).clamp_length_max(0.06);
        self.root = origin;
        // しゃがむ・跳ぶなど、姿勢で頭が急に動くときも同じ
        let head = self.joints.first().map_or(Vec3::ZERO, |j| world.transform_vector3(globals[j.parent].w_axis.truncate()));
        let bob = if self.ready { head - self.head } else { Vec3::ZERO };
        self.head = head;
        let carry = carry + bob - bob.clamp_length_max(0.35 * dt);
        for t in &mut self.tail { t.0 += carry; t.1 += carry; }

        self.acc = (self.acc + dt).min(0.1);
        let steps = (self.acc / STEP) as u32;
        self.acc -= steps as f32 * STEP;
        for _ in 0..steps { self.time = (self.time + STEP) % crate::DAY; self.pass(locals, globals, world, true); }
        self.pass(locals, globals, world, false);
    }

    fn pass(&mut self, locals: &[Mat4], g: &mut [Mat4], world: Mat4, step: bool) {
        let caps: Vec<(Vec3, Vec3)> = self.colliders.iter().map(|c| { let m = world * g[c.node]; (m.transform_point3(c.a), m.transform_point3(c.b)) }).collect();
        let inv = world.inverse();
        for (i, j) in self.joints.iter().enumerate() {
            let rest = world * g[j.parent] * locals[j.node];
            let head = rest.w_axis.truncate();
            let axis = rest.transform_vector3(Vec3::Y).normalize();
            let target = head + axis * j.len;
            if !self.ready { self.tail[i] = (target, target); }
            if step {
                let (cur, prev) = self.tail[i];
                // 根元は硬く毛先は柔らかく。弱い風で静止中もわずかに揺れる
                let (stiff, weight, gust) = if j.bang { (190. - 80. * j.depth, 0.10, 0.20) } else { (150. - 105. * j.depth, 1.2, 0.28) };
                let t = self.time;
                let wind = vec3((t * 1.1 + j.phase).sin() + 0.5 * (t * 2.3 + j.phase * 1.7).sin(), 0., 0.6 * (t * 0.8 + j.phase * 1.3).sin()) * gust * j.depth;
                let force = (target - cur) * stiff + vec3(0., -weight, 0.) * j.depth + wind;
                let mut p = cur + (cur - prev) * 0.90 + force * STEP * STEP;
                for (k, &(a, b)) in caps.iter().enumerate() {
                    let q = closest(p, a, b);
                    let (d, r) = (p - q, self.radius[i][k]);
                    if d.length_squared() < r * r { p = q + d.normalize_or(axis) * r; }
                }
                let p = head + (p - head).normalize_or(axis) * j.len;
                self.tail[i] = (p, cur);
            }
            let dir = (self.tail[i].0 - head).normalize_or(axis);
            // 曲がりすぎ防止 (約50度、前髪は目や額が乱れない1節あたり約4度)
            let q = Quat::from_rotation_arc(axis, dir);
            let (ax, an) = q.to_axis_angle();
            let q = Quat::from_axis_angle(ax, an.min(if j.bang { 0.065 } else { 0.9 }));
            let (s, r, t) = rest.to_scale_rotation_translation();
            g[j.node] = inv * Mat4::from_scale_rotation_translation(s, q * r, t);
        }
        self.ready = true;
    }
}
