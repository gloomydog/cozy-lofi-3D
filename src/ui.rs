//! 編集画面の部品。文字と丸の絵1枚から切り出した四角形だけで描く。大きさの単位はウィンドウの画素 (拡大率を掛ける前)
use crate::render::Fx;
use glam::{Mat4, Vec2, vec2, vec3};
use std::sync::OnceLock;

pub static ATLAS: &[u8] = include_bytes!("../assets/ui.png"); // tools/build_ui.sh が作る
pub type Rect = [f32; 4]; // x, y, 幅, 高さ
pub type Color = [f32; 4];
pub const fn rgb(n: u32) -> Color { [(n >> 16 & 255) as f32 / 255., (n >> 8 & 255) as f32 / 255., (n & 255) as f32 / 255., 1.] }
pub const PAPER: Color = rgb(0xfbf4e6); pub const CARD: Color = rgb(0xffffff); pub const LINE: Color = rgb(0xe6d8bf); pub const INK: Color = rgb(0x4a2f25); pub const SOFT: Color = rgb(0x9a8470); pub const ACCENT: Color = rgb(0xd9663a);

fn widths() -> &'static [f32] { static W: OnceLock<Vec<f32>> = OnceLock::new(); W.get_or_init(|| serde_json::from_str(include_str!("../assets/ui.json")).unwrap()) }
fn index(c: char) -> usize { let i = c as usize; if (32..127).contains(&i) { i - 32 } else { 31 } }
pub fn width(s: &str, size: f32) -> f32 { s.chars().map(|c| widths()[index(c)]).sum::<f32>() * size / 26. }
pub fn contains(r: Rect, p: Vec2) -> bool { p.x >= r[0] && p.x < r[0] + r[2] && p.y >= r[1] && p.y < r[1] + r[3] }

/// 家具の見本: 描く場所、向き、見本の番号
pub struct Thumb { pub rect: Rect, pub clip: Rect, pub vp: Mat4, pub part: usize }
/// 毎回描き直す画面。A は押したときにすること
pub struct Ui<A> { pub under: Fx, pub over: Fx, pub thumbs: Vec<Thumb>, hits: Vec<(Rect, A)>, pub mouse: Vec2, top: bool }
impl<A: Clone> Ui<A> {
    pub fn new(mouse: Option<Vec2>) -> Self { Ui { under: Fx::default(), over: Fx::default(), thumbs: vec![], hits: vec![], mouse: mouse.unwrap_or(vec2(-1e4, -1e4)), top: false } }
    /// ここから後は、見本より手前に描く
    pub fn front(&mut self) { self.top = true; }
    pub fn at(&self, p: Vec2) -> Option<A> { self.hits.iter().rev().find(|h| contains(h.0, p)).map(|h| h.1.clone()) }
    pub fn hot(&self, r: Rect) -> bool { contains(r, self.mouse) }
    pub fn hit(&mut self, r: Rect, a: A) { self.hits.push((r, a)); }
    fn quad(&mut self, r: Rect, uv: Rect, c: Color) {
        const W: f32 = 512.; const H: f32 = 352.; let (x0, y0, x1, y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]); let (u0, v0, u1, v1) = (uv[0] / W, uv[1] / H, (uv[0] + uv[2]) / W, (uv[1] + uv[3]) / H);
        (if self.top { &mut self.over } else { &mut self.under }).quad([vec3(x0, y1, 0.), vec3(x1, y1, 0.), vec3(x1, y0, 0.), vec3(x0, y0, 0.)], [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], c);
    }
    pub fn rect(&mut self, r: Rect, radius: f32, c: Color) {
        let k = radius.min(r[2] / 2.).min(r[3] / 2.); if k <= 0. { return self.quad(r, [100., 308., 20., 20.], c) }
        let (xs, us) = ([r[0], r[0] + k, r[0] + r[2] - k, r[0] + r[2]], [0., 32., 32., 64.]); let ys = [r[1], r[1] + k, r[1] + r[3] - k, r[1] + r[3]];
        for j in 0..3 { for i in 0..3 { let (w, h) = (xs[i + 1] - xs[i], ys[j + 1] - ys[j]); if w > 0. && h > 0. { self.quad([xs[i], ys[j], w, h], [us[i], 288. + us[j], us[i + 1] - us[i], us[j + 1] - us[j]], c); } } }
    }
    pub fn frame(&mut self, r: Rect, radius: f32, edge: Color, fill: Color, w: f32) { self.rect(r, radius, edge); self.rect([r[0] + w, r[1] + w, r[2] - 2. * w, r[3] - 2. * w], radius - w, fill); }
    /// 左端 x、上下の中心 y
    pub fn text(&mut self, x: f32, y: f32, size: f32, s: &str, c: Color) { let k = size / 26.; let mut x = x; for ch in s.chars() { let i = index(ch); if ch != ' ' { self.quad([x - 2. * k, y - 20. * k, 32. * k, 40. * k], [(i % 16) as f32 * 32., (i / 16) as f32 * 48. + 4., 32., 40.], c); } x += widths()[i] * k; } }
    pub fn center(&mut self, r: Rect, size: f32, s: &str, c: Color) { let size = size.min(size * (r[2] - 4.) / width(s, size).max(1.)); self.text((r[0] + (r[2] - width(s, size)) / 2.).round(), r[1] + r[3] / 2., size, s, c); }
    pub fn button(&mut self, r: Rect, s: &str, on: bool, live: bool, a: A) {
        let hot = live && self.hot(r); let (bg, fg) = if on { (ACCENT, CARD) } else if hot { (LINE, INK) } else { (CARD, if live { INK } else { LINE }) };
        self.frame(r, 8., if on { ACCENT } else { LINE }, bg, 1.); self.center(r, 13., s, fg); if live { self.hit(r, a); }
    }
}

pub fn to_hsv(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|c| c as f32 / 255.); let (m, n) = (r.max(g).max(b), r.min(g).min(b)); let d = m - n;
    let h = if d == 0. { 0. } else if m == r { ((g - b) / d).rem_euclid(6.) } else if m == g { (b - r) / d + 2. } else { (r - g) / d + 4. }; [h / 6., if m == 0. { 0. } else { d / m }, m]
}
pub fn from_hsv([h, s, v]: [f32; 3]) -> [u8; 3] { let f = |n: f32| { let k = (n + h * 6.).rem_euclid(6.); ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u8 }; [f(5.), f(3.), f(1.)] }
#[cfg(test)]
mod tests { #[test] fn hsv_round_trip() { for c in [[0, 0, 0], [255, 255, 255], [201, 86, 47], [77, 117, 174], [9, 200, 30], [120, 120, 120]] { let d = super::from_hsv(super::to_hsv(c)); assert!(c.iter().zip(d).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?} {d:?}"); } } }
