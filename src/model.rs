//! GLB読み込み・スケルタルアニメーション・表情モーフ (claude-chan/pet の model.rs を元に、上半身と下半身で別の動きを重ねられるようにしたもの)
use crate::cast::Cast;
use crate::spring::{Collider, Joint, Springs};
use glam::{Mat4, Quat, Vec2, Vec3, vec3};
use std::{collections::HashMap, rc::Rc};

/// シェーダーの base/shade 配列の大きさ (render.rs と合わせる)
const MAX_MATERIALS: usize = 64;
pub const VSIZE: usize = 36; // pos f32x3 | normal i8x4 | uv f32x2 | joints u8x4 | weights u8x4 | mat,輪郭線の太さ u8x4
/// 輪郭線の太さ 255 が何mか (render.rs の頂点シェーダーと合わせる)
pub const LINE_MAX: f32 = 0.005;

pub struct Image { pub w: u32, pub h: u32, pub rgba: Vec<u8> }

pub struct Model {
    pub vertices: Vec<u8>,
    /// unload で捨てた、vertices の先頭のバイト数
    pub skip: usize,
    pub indices: Vec<u32>,
    /// (テクスチャ番号, indices内の開始, 数)。None は単色
    pub ranges: Vec<(Option<usize>, usize, usize)>,
    /// 輪郭線を描く部分は indices の先頭からこの数まで
    pub outlined: usize,
    /// xyz=sRGB色, w=影になる明るさ
    pub base: Vec<[f32; 4]>,
    /// xyz=影の掛け色, w=影がなくなる明るさ
    pub shade: Vec<[f32; 4]>,
    pub outline: [f32; 3],
    pub textures: Vec<Image>,
    /// 顔のテクスチャ番号と、そこへ重ねる瞳。顔の透明なところ (白目) にだけ重ね、視線に合わせてずらす
    pub eyes: (usize, Image),
    pub morph_names: Vec<String>,
    face: Vec<FacePart>,
    nodes: Vec<Node>,
    order: Vec<usize>,
    joints: Vec<(usize, Mat4)>,
    clips: HashMap<String, Clip>,
    head: usize,
    springs: Springs,
    spine: usize,
    /// 左右の (上腕, 前腕, 手) と、胸についている小道具
    arms: [[usize; 3]; 2], props: Vec<usize>,
    /// 背骨から先 (上半身の動きを当てる骨)
    upper: Vec<bool>,
    /// 直前の姿勢と、切り替わり始めの姿勢
    last: Vec<Trs>,
    from: Vec<Trs>,
}
/// deltas は (morph_names の番号, 動く頂点とその差分)。last は最後に反映したウェイト
struct FacePart { first: usize, base: Vec<Vec3>, deltas: Vec<(usize, Vec<(u32, Vec3)>)>, last: Vec<f32> }

#[derive(Clone, Copy)]
struct Trs { t: Vec3, r: Quat, s: Vec3 }
impl Trs { fn mat(&self) -> Mat4 { Mat4::from_scale_rotation_translation(self.s, self.r, self.t) } }
struct Node { parent: Option<usize>, rest: Trs }
enum Track { T(Vec<Vec3>), R(Vec<Quat>), S(Vec<Vec3>) }
struct Channel { node: usize, times: Rc<Vec<f32>>, step: bool, track: Track }
struct Clip { len: f32, channels: Vec<Channel> }

fn srgb(c: f32) -> f32 { if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 } }

pub fn decode_png(data: &[u8]) -> Image {
    let mut d = png::Decoder::new(std::io::Cursor::new(data));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().expect("PNG");
    let mut buf = vec![0; r.output_buffer_size().expect("PNG size")];
    let i = r.next_frame(&mut buf).expect("PNG frame");
    buf.truncate(i.buffer_size());
    let rgba = match i.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        c => panic!("未対応のPNG形式 {c:?}"),
    };
    Image { w: i.width, h: i.height, rgba }
}

/// 縦横を半分にする。GPU が作る縮小版 (ミップマップ) と同じ平均なので、小さく表示する限り見た目は変わらない
fn halve(m: Image) -> Image {
    let (w, h) = (m.w as usize / 2, m.h as usize / 2);
    let rgba = (0..w * h * 4).map(|i| { let o = (i / 4 / w * 2 * m.w as usize + i / 4 % w * 2) * 4 + i % 4; let r = m.w as usize * 4; ((m.rgba[o] as u32 + m.rgba[o + 4] as u32 + m.rgba[o + r] as u32 + m.rgba[o + r + 4] as u32 + 2) / 4) as u8 }).collect();
    Image { w: w as u32, h: h as u32, rgba }
}

/// 使い終わったメモリを OS へ返す
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))] { unsafe extern "C" { fn malloc_trim(pad: usize) -> i32; } unsafe { malloc_trim(0); } }
    #[cfg(windows)] { use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize}; unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); } }
}

impl Model {
    /// GPU へ送り終えたものを手放す
    pub fn unload(&mut self) {
        // 頂点は、表情で動く範囲だけ残す
        let a = self.face.iter().map(|f| f.first).min().unwrap_or(0) * VSIZE;
        let b = self.face.iter().map(|f| f.first + f.base.len()).max().unwrap_or(0) * VSIZE;
        self.vertices = self.vertices[a..b].to_vec(); self.skip = a;
        self.textures = vec![]; self.indices = vec![]; self.eyes.1.rgba = vec![];
        trim();
    }

    pub fn load(cast: &Cast) -> Self {
        let glb = cast.glb;
        let g = gltf::Gltf::from_slice(glb).expect("GLBを読めません");
        let blob = g.blob.as_deref().expect("GLB buffer");
        let buf = |_: gltf::Buffer| Some(blob);

        let (mut base, mut shade, mut mats, mut textures, mut eyes) = (vec![], vec![], HashMap::new(), vec![], None);
        for m in g.materials() {
            let pbr = m.pbr_metallic_roughness();
            let c = pbr.base_color_factor();
            let ex: serde_json::Value = m.extras().as_ref().and_then(|e| serde_json::from_str(e.get()).ok()).unwrap_or_default();
            let num = |k: &str, i: usize| ex[k][i].as_f64().unwrap_or_else(|| panic!("材質 {:?} に {k} がありません", m.name())) as f32;
            let load = |t: gltf::texture::Info| {
                let gltf::image::Source::View { view, .. } = t.texture().source().source() else { panic!("外部画像は未対応") };
                let mut im = decode_png(&blob[view.offset()..view.offset() + view.length()]);
                while im.w * im.h >= 1 << 19 { im = halve(im); }
                im
            };
            let tex = pbr.base_color_texture().map(|t| { textures.push(load(t)); textures.len() - 1 });
            if let (Some(i), Some(t)) = (tex, m.emissive_texture()) { eyes = Some((i, load(t))); }
            mats.insert(m.index(), (base.len(), tex));
            base.push([srgb(c[0]), srgb(c[1]), srgb(c[2]), num("edge", 0)]);
            shade.push([srgb(num("shade", 0)), srgb(num("shade", 1)), srgb(num("shade", 2)), num("edge", 1)]);
        }

        assert!(base.len() <= MAX_MATERIALS, "材質が多すぎます: {}", base.len());

        let mut nodes: Vec<Node> = g.nodes().map(|n| {
            let (t, r, s) = n.transform().decomposed();
            Node { parent: None, rest: Trs { t: t.into(), r: Quat::from_array(r), s: s.into() } }
        }).collect();
        let mut order = vec![];
        let mut stack: Vec<_> = g.scenes().flat_map(|s| s.nodes()).collect();
        while let Some(n) = stack.pop() {
            order.push(n.index());
            for c in n.children() { nodes[c.index()].parent = Some(n.index()); stack.push(c); }
        }
        let head = g.nodes().find(|n| n.name() == Some("head")).expect("headボーン").index();
        let skin = g.skins().next().expect("スキン");
        let ibm: Vec<Mat4> = skin.reader(buf).read_inverse_bind_matrices().expect("IBM").map(|m| Mat4::from_cols_array_2d(&m)).collect();
        let joints: Vec<_> = skin.joints().map(|n| n.index()).zip(ibm).collect();

        let mut vertices = vec![];
        // (輪郭線なし, テクスチャ番号) ごとの三角形
        let mut groups: std::collections::BTreeMap<(bool, Option<usize>), Vec<u32>> = Default::default();
        let (mut morph_names, mut face): (Vec<String>, Vec<FacePart>) = (vec![], vec![]);
        for mesh in g.meshes() {
            let mut line = 0.; // 輪郭線の太さ(m)
            let mut ids = vec![]; // このメッシュの変形 → morph_names の番号
            if let Some(e) = mesh.extras() {
                let v: serde_json::Value = serde_json::from_str(e.get()).unwrap_or_default();
                line = v["ol"].as_f64().unwrap_or(0.) as f32;
                if let Some(a) = v["targetNames"].as_array() {
                    for n in a.iter().map(|x| x.as_str().unwrap_or("")) {
                        ids.push(morph_names.iter().position(|m| m == n).unwrap_or_else(|| { morph_names.push(n.to_string()); morph_names.len() - 1 }));
                    }
                }
            }
            for p in mesh.primitives() {
                let first = vertices.len() / VSIZE;
                let r = p.reader(buf);
                let pos: Vec<[f32; 3]> = r.read_positions().expect("POSITION").collect();
                let nrm: Vec<[f32; 3]> = r.read_normals().expect("NORMAL").collect();
                let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or(vec![[0.; 2]; pos.len()]);
                let jt: Vec<[u16; 4]> = r.read_joints(0).expect("JOINTS").into_u16().collect();
                let wt: Vec<[f32; 4]> = r.read_weights(0).expect("WEIGHTS").into_f32().collect();
                let (mi, tex) = mats[&p.material().index()];
                for i in 0..pos.len() {
                    for c in pos[i] { vertices.extend(c.to_le_bytes()); }
                    vertices.extend(nrm[i].map(|c| (c * 127.).round() as i8 as u8)); vertices.push(0);
                    for c in uv[i] { vertices.extend(c.to_le_bytes()); }
                    vertices.extend(jt[i].map(|j| j as u8));
                    let mut w = wt[i].map(|w| (w * 255.).round() as i32);
                    let big = (0..4).max_by_key(|&k| w[k]).unwrap();
                    w[big] += 255 - w.iter().sum::<i32>();
                    vertices.extend(w.map(|w| w as u8));
                    vertices.extend([mi as u8, (line / LINE_MAX * 255.).round().min(255.) as u8, 0, 0]);
                }
                groups.entry((line == 0., tex)).or_default().extend(r.read_indices().expect("indices").into_u32().map(|i| i + first as u32));
                let deltas: Vec<(usize, Vec<(u32, Vec3)>)> = r.read_morph_targets().zip(&ids)
                    .map(|((d, _, _), &id)| (id, d.into_iter().flatten().map(Vec3::from).enumerate().filter(|d| d.1 != Vec3::ZERO).map(|(i, d)| (i as u32, d)).collect())).collect();
                if !deltas.is_empty() { face.push(FacePart { first, base: pos.iter().map(|&p| p.into()).collect(), last: vec![0.; deltas.len()], deltas }); }
            }
        }

        let mut tables: Vec<Rc<Vec<f32>>> = vec![];
        let clips = g.animations().filter(|a| a.name().is_some_and(|n| cast.clips.contains(&n))).map(|an| {
            let mut len = 0f32;
            let channels = an.channels().filter_map(|c| {
                use gltf::animation::util::ReadOutputs as O;
                let r = c.reader(buf);
                let mut times: Vec<f32> = r.read_inputs()?.collect();
                len = len.max(*times.last()?);
                let mut track = match r.read_outputs()? {
                    O::Translations(t) => Track::T(t.map(Vec3::from).collect()),
                    O::Rotations(q) => Track::R(q.into_f32().map(Quat::from_array).collect()),
                    O::Scales(s) => Track::S(s.map(Vec3::from).collect()),
                    _ => return None,
                };
                // ずっと同じ値なら1コマだけ残す
                fn still<T: PartialEq + Copy>(v: &mut Vec<T>) -> bool { let s = v.iter().all(|x| *x == v[0]); if s { v.truncate(1); } v.shrink_to_fit(); s }
                if match &mut track { Track::T(v) | Track::S(v) => still(v), Track::R(v) => still(v) } { times = vec![0.]; }
                let times = tables.iter().find(|t| ***t == times).cloned().unwrap_or_else(|| { let t = Rc::new(times); tables.push(t.clone()); t });
                Some(Channel { node: c.target().node().index(), times, step: c.sampler().interpolation() == gltf::animation::Interpolation::Step, track })
            }).collect();
            (an.name().unwrap_or("").to_string(), Clip { len, channels })
        }).collect();

        // 髪ボーン(hair*)は付け根から毛先の順に揺れもの登録。ボーン軸はローカル+Y
        let names: Vec<String> = g.nodes().map(|n| n.name().unwrap_or("").to_string()).collect();
        let find = |n: &str| names.iter().position(|x| x == n).unwrap_or_else(|| panic!("ボーン {n} がありません"));
        let mut rest = vec![Mat4::IDENTITY; nodes.len()];
        for &i in &order { rest[i] = nodes[i].parent.map_or(nodes[i].rest.mat(), |q| rest[q] * nodes[i].rest.mat()); }
        let mut hair: Vec<Joint> = vec![];
        for &i in order.iter().filter(|&&i| names[i].starts_with("hair")) {
            let parent = nodes[i].parent.unwrap();
            let seg = (0..3).find(|k| names[i].trim_end_matches(".L").trim_end_matches(".R").ends_with(char::from(b'1' + k))).unwrap_or(0);
            let child = (0..nodes.len()).find(|&c| nodes[c].parent == Some(i));
            let (mut n, mut c) = (seg + 1, child); // この毛束の節の数
            while let Some(k) = c { n += 1; c = (0..nodes.len()).find(|&c| nodes[c].parent == Some(k)); }
            let len = child.map_or_else(|| nodes[i].rest.t.length(), |c| nodes[c].rest.t.length());
            let phase = rest[i].w_axis.x * 14. + rest[i].w_axis.z * 9. - seg as f32 * 0.7;
            hair.push(Joint { node: i, parent, len, depth: (seg + 1) as f32 / n as f32, phase, bang: names[i].starts_with("hairBang") });
        }
        // 当たり判定: 初期姿勢(モデル座標)のカプセルを各ボーンのローカルへ
        let cap = |n: &str, a: Vec3, b: Vec3, r: f32| { let node = find(n); let inv = rest[node].inverse(); Collider { node, a: inv.transform_point3(a), b: inv.transform_point3(b), r } };
        let mut cols = vec![
            cap("head", vec3(0., 1.16, -0.01), vec3(0., 1.06, 0.), 0.185),
            cap("chest", vec3(-0.03, 0.75, 0.03), vec3(0.03, 0.75, 0.03), 0.10),
            cap("hips", vec3(0., 0.60, 0.02), vec3(0., 0.46, 0.), 0.17),
        ];
        for s in [".L", ".R"] {
            let p = |x: &str| rest[find(&format!("{x}{s}"))].w_axis.truncate();
            cols.push(cap(&format!("upperArm{s}"), p("upperArm"), p("lowerArm"), 0.070)); // 袖の厚みを含む
            cols.push(cap(&format!("lowerArm{s}"), p("lowerArm"), p("hand"), 0.055));
        }
        let springs = Springs::new(hair, cols, &rest);
        let spine = find("spine");
        let mut upper = vec![false; nodes.len()];
        for &i in &order { upper[i] = i == spine || nodes[i].parent.is_some_and(|p| upper[p]); }
        let arms = [".L", ".R"].map(|s| ["upperArm", "lowerArm", "hand"].map(|n| find(&format!("{n}{s}"))));
        let chest = find("chest"); let props = (0..nodes.len()).filter(|&i| names[i].starts_with("prop") && nodes[i].parent == Some(chest)).collect();
        let last: Vec<Trs> = nodes.iter().map(|n| n.rest).collect();

        let (mut indices, mut ranges, mut outlined) = (vec![], vec![], 0);
        for ((bare, tex), v) in groups {
            ranges.push((tex, indices.len(), v.len())); indices.extend(v);
            if !bare { outlined = indices.len(); }
        }
        let outline = cast.outline.map(|c| c as f32 / 255.);
        Model { vertices, skip: 0, indices, ranges, outlined, base, shade, outline, textures, eyes: eyes.expect("瞳のテクスチャ"), morph_names, face, nodes, order, joints, clips, head, springs, spine, arms, props, upper, from: last.clone(), last }
    }

    pub fn joint_count(&self) -> usize { self.joints.len() }


    fn sample(&self, name: &str, t: f32) -> Vec<Trs> {
        let mut out: Vec<Trs> = self.nodes.iter().map(|n| n.rest).collect();
        let c = &self.clips[name];
        let t = t.rem_euclid(c.len.max(1e-3));
        for ch in &c.channels {
            let i = ch.times.partition_point(|&x| x <= t).max(1) - 1;
            let j = (i + 1).min(ch.times.len() - 1);
            let k = if ch.step || i == j { 0. } else { ((t - ch.times[i]) / (ch.times[j] - ch.times[i])).clamp(0., 1.) };
            let o = &mut out[ch.node];
            match &ch.track {
                Track::T(v) => o.t = v[i].lerp(v[j], k),
                Track::R(v) => o.r = v[i].slerp(v[j], k),
                Track::S(v) => o.s = v[i].lerp(v[j], k),
            }
        }
        out
    }

    /// 髪の揺れを止めて、立ち姿に戻す (別の場所へ移したとき)
    pub fn rest(&mut self) { self.last = self.nodes.iter().map(|n| n.rest).collect(); self.from.clone_from(&self.last); self.springs.reset(); }

    /// 今の姿勢から、次の動きへなめらかに移り始める
    pub fn cut(&mut self) { self.from.clone_from(&self.last); }

    /// 下半身 lower と上半身 upper の (クリップ,時刻) を重ね、cut したときの姿勢から mix で移り、頭に look(yaw,pitch) を加え、背中を lean だけ倒し、手と小道具を reach だけ動かし、髪の物理を適用したスキン行列
    pub fn pose(&mut self, lower: (&str, f32), upper: (&str, f32), mix: f32, look: (f32, f32), lean: f32, reach: Vec2, world: Mat4, dt: f32) -> Vec<Mat4> {
        let mut p = self.sample(lower.0, lower.1);
        if upper.0 != lower.0 { for (i, u) in self.sample(upper.0, upper.1).into_iter().enumerate() { if self.upper[i] { p[i] = u; } } }
        if mix < 1. { for (b, a) in p.iter_mut().zip(&self.from) { *b = Trs { t: a.t.lerp(b.t, mix), r: a.r.slerp(b.r, mix), s: a.s.lerp(b.s, mix) }; } }
        self.last.clone_from(&p);
        // headボーンのローカル軸はほぼ Y=上。親の回転を挟まず首振りだけ足す
        p[self.head].r *= Quat::from_rotation_y(look.0) * Quat::from_rotation_x(look.1);
        for j in &self.springs.joints { p[j.node] = self.nodes[j.node].rest; } // 髪はクリップを使わず物理に任せる
        let locals: Vec<Mat4> = p.iter().map(Trs::mat).collect();
        let mut g = vec![Mat4::IDENTITY; p.len()];
        for &i in &self.order { g[i] = self.nodes[i].parent.map_or(locals[i], |q| g[q] * locals[i]); }
        if lean.abs() > 1e-3 { let c = g[self.spine].w_axis.truncate(); let m = Mat4::from_translation(c) * Mat4::from_rotation_x(-lean) * Mat4::from_translation(-c); for i in 0..g.len() { if self.upper[i] { g[i] = m * g[i]; } } }
        if reach.length_squared() > 1e-8 { self.reach(&locals, &mut g, vec3(0., reach.x, reach.y)); }
        self.springs.update(&locals, &mut g, world, dt);
        self.joints.iter().map(|&(n, ibm)| g[n] * ibm).collect()
    }

    /// 手と小道具を、向きも互いの位置も変えずに off だけ動かし、ひじを合わせる
    fn reach(&self, locals: &[Mat4], g: &mut [Mat4], off: Vec3) {
        let pos = |m: &Mat4| m.w_axis.truncate(); let turn = |m: Mat4, at: Vec3, to: Vec3, q: Quat| Mat4::from_translation(to) * Mat4::from_quat(q) * Mat4::from_translation(-at) * m;
        let mut moved = vec![false; g.len()];
        for [a, b, c] in self.arms {
            let (s, e, h) = (pos(&g[a]), pos(&g[b]), pos(&g[c])); let (l1, l2) = (s.distance(e), e.distance(h));
            let d = h + off - s; let len = d.length().min((l1 + l2) * 0.999); let n = d.normalize(); let h2 = s + n * len;
            let x = (l1 * l1 - l2 * l2 + len * len) / (2. * len); let e2 = s + n * x + (e - s).reject_from(n).normalize_or(Vec3::NEG_Y) * (l1 * l1 - x * x).max(0.).sqrt();
            g[a] = turn(g[a], s, s, Quat::from_rotation_arc((e - s).normalize(), (e2 - s).normalize()));
            g[b] = turn(g[b], e, e2, Quat::from_rotation_arc((h - e).normalize(), (h2 - e2).normalize()));
            g[c] = Mat4::from_translation(h2 - h) * g[c]; moved[c] = true;
        }
        for &i in &self.props { g[i] = Mat4::from_translation(off) * g[i]; moved[i] = true; }
        for &i in &self.order { if let Some(p) = self.nodes[i].parent && moved[p] && !moved[i] { g[i] = g[p] * locals[i]; moved[i] = true; } }
    }

    /// 表情ウェイトを顔の頂点へ反映し、変化した部分のバイト範囲を返す
    pub fn apply_morphs(&mut self, w: &[f32]) -> Vec<std::ops::Range<usize>> {
        let mut out = vec![];
        for f in &mut self.face {
            let now: Vec<f32> = f.deltas.iter().map(|d| w[d.0]).collect();
            if now == f.last { continue }
            f.last = now;
            let mut now = f.base.clone();
            for ((_, d), w) in f.deltas.iter().zip(&f.last).filter(|x| *x.1 != 0.) { for &(i, d) in d { now[i as usize] += d * *w; } }
            for (i, p) in now.iter().enumerate() {
                let o = (f.first + i) * VSIZE - self.skip;
                for (k, c) in p.to_array().iter().enumerate() { self.vertices[o + k * 4..o + k * 4 + 4].copy_from_slice(&c.to_le_bytes()); }
            }
            out.push(f.first * VSIZE - self.skip..(f.first + f.base.len()) * VSIZE - self.skip);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{brain::Brain, cast::CAST, items::{Layout, Placed, World, find}};
    /// どの机でも、手と小道具が天板に沈まず、浮きすぎもしない
    fn stays_on_the_desk(i: usize) {
        let c = &CAST[i]; let mut m = Model::load(c);
        let hold: Vec<bool> = { let mut h = vec![false; m.nodes.len()]; for &n in &m.order { h[n] = m.props.contains(&n) || m.arms.iter().any(|a| a[2] == n) || m.nodes[n].parent.is_some_and(|p| h[p]); } h };
        for id in ["desk", "desk_modern", "kotatsu", "table_round", "chabudai", "tea_table", "library_desk"] { let l = Layout(vec![Placed::new(0, Vec3::ZERO, 0.), Placed::new(find(id).unwrap(), vec3(0.4, 0., -0.3), 30.)], crate::items::HALF); let w = std::rc::Rc::new(World::new(&l, c)); let (_, rect, top, desk) = &w.desks[0];
        for a in c.acts("desk").2.iter().filter(|a| a.clip != "sleep") {
            let mut b = Brain::new(c, w.clone(), 12., 5); b.go("desk"); while !b.arrived() { b.update(1. / 30.); }
            b.force(a.clip); for _ in 0..60 { b.update(1. / 30.); }
            let mut low = f32::MAX;
            for k in 0..24 { for _ in 0..9 { b.update(1. / 30.); }
                let w = Mat4::from_translation(vec3(b.pos.x, b.y, b.pos.y)) * Mat4::from_rotation_y(b.yaw); let j = m.pose(b.lower, b.upper, 1., b.look, b.lean, b.reach, w, 0.03);
                for v in m.vertices.chunks(VSIZE) {
                    let n = m.joints[v[24] as usize].0; if !hold[n] || j[v[24] as usize].x_axis.length() < 0.01 { continue }
                    let f = |o: usize| f32::from_le_bytes(v[o..o + 4].try_into().unwrap()); let p = vec3(f(0), f(4), f(8));
                    let q = w.transform_point3((0..4).map(|i| j[v[24 + i] as usize].transform_point3(p) * (v[28 + i] as f32 / 255.)).sum()); let l = desk.inside(glam::vec2(q.x, q.z));
                    if l.x > rect[0] && l.x < rect[1] && l.y > rect[2] && l.y < rect[3] { low = low.min(q.y); }
                }
                assert!(low > top - 0.004, "{} {id} {} {k}: 天板 {top} に対して {low:.3}", c.key, a.clip);
            }
            assert!(a.clip == "think" || low < top + 0.06, "{} {id} {} 浮いている {low:.3}", c.key, a.clip);
        } }
    }
    #[test] fn claude_stays_on_the_desk() { stays_on_the_desk(0) }
    #[test] fn fish_stays_on_the_desk() { stays_on_the_desk(1) }
}
