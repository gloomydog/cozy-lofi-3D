//! 立方体の中の部屋で claude-chan か big-fat-fish が暮らす、軽い置物アプリ (Wayland + EGL/OpenGL ES)
mod audio;
mod bake;
mod brain;
mod cast;
mod edit;
mod items;
mod model;
mod render;
mod sky;
mod spring;
mod store;
mod ui;

use brain::Brain;
use cast::{CAST, Cast};
use edit::{Act, Editor, PANEL, Tab};
use items::{Layout, World};
use store::Store;
use calloop::{EventLoop, signals::{Signal, Signals}};
use glam::{Mat4, Vec2, Vec3, vec2, vec3, vec4};
use khronos_egl as egl;
use model::Model;
use render::{Body, Frame, Fx, Over, Renderer};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::calloop_wayland_source::WaylandSource,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{WaylandSurface, xdg::{XdgShell, XdgSurface, window::{Window, WindowConfigure, WindowDecorations, WindowHandler}}},
};
use std::{rc::Rc, sync::mpsc::{Receiver, channel}, time::{Duration, Instant}};
use wayland_client::{Connection, Proxy, QueueHandle, globals::registry_queue_init, protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface}};

static PICK: &[u8] = include_bytes!("../assets/pick.png"); // tools/build_pick.sh が作る
const BTN_L: u32 = 0x110;
const BTN_R: u32 = 0x111;
const BTN_M: u32 = 0x112;
const ASPECT: f32 = 0.94; // 幅/高さ

/// 埋め込みデータは読み終えたら使わないので、メモリから追い出す (要るときはファイルから読み直される)
fn evict(d: &'static [u8]) {
    unsafe extern "C" { fn madvise(p: *const u8, n: usize, advice: i32) -> i32; }
    let a = (d.as_ptr() as usize).next_multiple_of(4096); let e = (d.as_ptr() as usize + d.len()) & !4095;
    if e > a { unsafe { madvise(a as *const u8, e - a, 4); } } // MADV_DONTNEED
}

struct Gl { egl: egl::Instance<egl::Static>, dpy: egl::Display, cfg: egl::Config, ctx: egl::Context }
impl Gl {
    fn new(conn: &Connection) -> Self {
        let e = egl::Instance::new(egl::Static);
        let dpy = unsafe { e.get_display(conn.backend().display_ptr() as egl::NativeDisplayType) }.expect("EGL display");
        e.initialize(dpy).expect("EGL init"); e.bind_api(egl::OPENGL_ES_API).expect("GLES");
        let cfg = e.choose_first_config(dpy, &[egl::SURFACE_TYPE, egl::WINDOW_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT, egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8,
            egl::ALPHA_SIZE, 8, egl::DEPTH_SIZE, 24, egl::SAMPLE_BUFFERS, 1, egl::SAMPLES, 4, egl::NONE]).unwrap().expect("EGL config");
        let ctx = e.create_context(dpy, cfg, None, &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE]).expect("GLES3 context");
        Gl { egl: e, dpy, cfg, ctx }
    }
    fn current(&self, s: Option<egl::Surface>) { self.egl.make_current(self.dpy, s, s, Some(self.ctx)).expect("make_current"); }
    fn renderer(&self) -> Renderer { Renderer::new(unsafe { glow::Context::from_loader_function(|n| self.egl.get_proc_address(n).map_or(std::ptr::null(), |f| f as *const _)) }) }
}

/// 部屋を見る向き。壁の裏やスカートの下へは回り込めない
#[derive(Clone, Copy)]
struct Camera { yaw: f32, pitch: f32, center: Vec3, /** 上下に映る範囲の半分 (m) */ half: f32 }
const CAM: Camera = Camera { yaw: 0.76, pitch: 0.42, center: vec3(0., 1.56, 0.), half: 2.78 }; // 部屋全体が収まる
impl Camera {
    fn drag(&mut self, dx: f32, dy: f32) { self.yaw = (self.yaw - dx * 0.006).clamp(0.12, 1.45); self.pitch = (self.pitch + dy * 0.005).clamp(0.12, 0.95); }
    /// (view, proj, 1画素が何mか)
    fn matrices(&self, w: f32, h: f32) -> (Mat4, Mat4, f32) {
        const DIST: f32 = 19.;
        let (sy, cy) = self.yaw.sin_cos(); let (sp, cp) = self.pitch.sin_cos(); let c = self.center;
        let half = self.half * (ASPECT * h / w).max(1.);
        // 部屋の中心 c を向き、DIST 離れた所から見る
        let back = vec3(cp * sy, sp, cp * cy); let right = Vec3::Y.cross(back).normalize(); let up = back.cross(right); let eye = c + back * DIST;
        let look = Mat4::from_cols(vec4(right.x, up.x, back.x, 0.), vec4(right.y, up.y, back.y, 0.), vec4(right.z, up.z, back.z, 0.), vec4(-right.dot(eye), -up.dot(eye), -back.dot(eye), 1.));
        let (f, near, far) = (DIST / half, DIST - 5., DIST + 6.);
        let proj = Mat4::from_cols(vec4(f * h / w, 0., 0., 0.), vec4(0., f, 0., 0.), vec4(0., 0., (far + near) / (near - far), -1.), vec4(0., 0., 2. * far * near / (near - far), 0.));
        (look, proj, 2. * half / h)
    }
}

/// 部屋で暮らしているキャラ
struct Actor { model: Model, brain: Brain, weights: Vec<f32> }
impl Actor {
    fn new(cast: &'static Cast, world: Rc<World>, hour: f32, seed: u64) -> Self { let model = Model::load(cast); evict(cast.glb); Actor { weights: vec![0.; model.morph_names.len()], model, brain: Brain::new(cast, world, hour, seed) } }
    fn world(&self) -> Mat4 { Mat4::from_translation(vec3(self.brain.pos.x, self.brain.y, self.brain.pos.y)) * Mat4::from_rotation_y(self.brain.yaw) }
    /// 時間を進め、変わった顔の頂点を送り、スキン行列を返す
    fn step(&mut self, dt: f32, r: &Renderer) -> Vec<Mat4> {
        self.brain.update(dt);
        let mut changed = false;
        for (w, n) in self.weights.iter_mut().zip(&self.model.morph_names) {
            let t = self.brain.expression(n); let v = if n == "blink" && !self.brain.asleep() { t } else { *w + (t - *w) * (1. - (-dt * 12.).exp()) }; let v = if (v - t).abs() < 0.004 { t } else { v };
            if v != *w { *w = v; changed = true; }
        }
        if changed { for x in self.model.apply_morphs(&self.weights) { r.update_vertices(&self.model, x); } }
        if std::mem::take(&mut self.brain.cut) { self.model.cut(); }
        let b = &self.brain; let m = b.mix * b.mix * (3. - 2. * b.mix); let world = self.world();
        self.model.pose(b.lower, b.upper, m, b.look, b.lean, b.reach, world, dt)
    }
}

/// 部屋の状態。actor がいない間は、だれと過ごすかを選ぶ画面になる。ウィンドウがなくても動く
struct Scene { actor: Option<Actor>, /** 部屋にいるキャラ */ who: usize, pub store: Store, edit: Option<Editor>, /** 見本ごとの三角形の範囲 */ parts: Vec<(usize, usize)>, world: Rc<World>, /** 部屋の光を裏で焼いている途中 */ job: Option<Receiver<Vec<u8>>>, /** 押している所と、部屋を回し始めたか */ press: Option<(Vec2, bool)>, mouse: Option<Vec2>, /** ウィンドウの大きさ */ size: (f32, f32), /** 終わる */ quit: bool, /** 短い知らせと残り秒数 */ toast: (&'static str, f32), /** 選ぶ画面で、指しているキャラと、その大きさ */ hot: Option<usize>, grow: [f32; 2], time: f32, seed: u64, cam: Camera, /** None なら実際の時刻 */ hour: Option<f32>, /** 今映している部屋 */ shown: Option<Layout>, room: bool, back: Fx, front: Fx, cards: Fx }
impl Scene {
    fn new(hour: Option<f32>, seed: u64, store: Store) -> Self { let world = Rc::new(World::new(&store.layout(store.using(0)), &CAST[0])); Scene { actor: None, who: 0, store, edit: None, parts: vec![], world, job: None, press: None, mouse: None, size: (0., 0.), quit: false, toast: ("", 0.), hot: None, grow: [0.; 2], time: 0., seed, cam: CAM, hour, shown: None, room: true, back: Fx::default(), front: Fx::default(), cards: Fx::default() } }
    fn now(&self) -> f32 { self.hour.unwrap_or_else(sky::now) }
    fn enter(&mut self, i: usize, r: &mut Renderer) { self.who = i; let l = self.furnish(i, r); self.world = Rc::new(World::new(&l, &CAST[i])); let mut a = Actor::new(&CAST[i], self.world.clone(), self.now(), self.seed); r.set_pick(None); r.set_actor(Some(&a.model)); a.model.unload(); self.actor = Some(a); }
    /// 部屋を i の人のものにする
    fn furnish(&mut self, i: usize, r: &mut Renderer) -> Layout { let l = self.store.layout(self.store.using(i)); self.show(&l, r); l }
    /// 部屋を映す。初めての並べ方なら、おおよその明るさで出しておき、裏で光を焼く
    fn show(&mut self, l: &Layout, r: &mut Renderer) {
        if self.shown.as_ref() == Some(l) { return } self.shown = Some(l.clone()); self.job = None;
        let old = bake::load(l); evict(items::DATA); if let Some(d) = old { return r.set_mesh(0, &d) }
        let b = items::build(&l.0); r.set_mesh(0, &items::encode(&b, |i| items::guess(b.verts[i].n))); evict(items::DATA);
        let (tx, rx) = channel(); let l = l.clone(); std::thread::spawn(move || { tx.send(bake::room(&l)).ok(); evict(items::DATA); model::trim(); }); self.job = Some(rx);
    }
    fn say(&mut self, s: &'static str) { self.toast = (s, 2.5); }
    /// 部屋の右の、編集画面の幅
    fn panel(&self) -> f32 { if self.edit.is_some() { PANEL } else { 0. } }
    /// 部屋を映す幅
    fn area(&self) -> f32 { (self.size.0 - self.panel()).max(1.) }
    fn open(&mut self, tab: Tab, r: &mut Renderer) { if self.actor.is_none() || self.edit.is_some() { return } let id = self.store.using(self.who).to_string(); let l = self.store.layout(&id); self.edit = Some(Editor::new(&id, l, tab)); self.job = None; self.atlas(true, r); }
    fn atlas(&mut self, on: bool, r: &mut Renderer) { if on && !r.has_atlas() { let mut im = model::decode_png(ui::ATLAS); for p in im.rgba.chunks_mut(4) { p[0] = p[3]; p[1] = p[3]; p[2] = p[3]; } r.set_atlas(Some(&im)); } else if !on && r.has_atlas() { r.set_atlas(None); } }
    /// 編集を終え、キャラを新しい部屋へ入れる
    fn close(&mut self, r: &mut Renderer) {
        let Some(mut e) = self.edit.take() else { return }; self.store.set_using(self.who, &e.room); let l = self.store.layout(self.store.using(self.who));
        if e.ready() && e.layout == l { let d = e.mesh(); bake::store(&l, &d); r.set_mesh(0, &d); self.shown = Some(l.clone()); } else { self.shown = None; self.show(&l, r); }
        r.set_mesh(1, &items::encode(&items::Built::default(), |_| [Vec3::ZERO; 2])); self.parts = vec![]; self.world = Rc::new(World::new(&l, &CAST[self.who])); let hour = self.now(); if let Some(a) = &mut self.actor { a.brain = Brain::new(&CAST[self.who], self.world.clone(), hour, self.seed ^ (self.time * 1000.) as u64); a.model.rest(); }
        evict(items::DATA); model::trim();
    }
    /// キャラを帰して、選ぶ画面へ
    fn choose(&mut self, r: &mut Renderer) { self.actor = None; r.set_actor(None); let mut im = model::decode_png(PICK); for p in im.rgba.chunks_mut(4) { for k in 0..3 { p[k] = (p[k] as u32 * p[3] as u32 / 255) as u8; } } r.set_pick(Some(&im)); drop(im); self.furnish(self.who, r); model::trim(); }
    fn step(&mut self, dt: f32, r: &mut Renderer) -> Vec<Mat4> {
        if let (None, Some(i)) = (&self.actor, self.hot) && i != self.who { self.who = i; self.furnish(i, r); } // 選ぶ画面では、指している人の部屋を見せる
        self.time += dt; let hour = self.now();
        if let Some(j) = &self.job && let Ok(d) = j.try_recv() { r.set_mesh(0, &d); self.job = None; }
        if let Some(e) = &mut self.edit { e.update(dt); if e.done { self.close(r); } else { if std::mem::take(&mut e.dirty) { r.set_mesh(0, &e.mesh()); } if std::mem::take(&mut e.shelf) { let (d, p) = e.samples(); r.set_mesh(1, &d); self.parts = p; } return vec![] } }
        let near = self.actor.is_some() && self.mouse.is_some_and(|m| m.y > self.size.1 * 0.74); self.toast.1 -= dt; self.atlas(near || self.toast.1 > 0., r);
        for (i, g) in self.grow.iter_mut().enumerate() { let t = if self.hot == Some(i) { 1. } else { 0. }; *g += (t - *g) * (1. - (-dt * 12.).exp()); }
        self.actor.as_mut().map_or(vec![], |a| { a.brain.hour = hour; a.step(dt, r) })
    }
    /// 選ぶ画面の並べ方 (左下x, 左下y, 幅, 高さ)。ウィンドウを -1〜1 とする。2人は 384x512、見出しは 768x96
    fn card(i: usize, w: f32, h: f32, grow: f32) -> [f32; 4] { let (ch, cx) = (1.16 * (1. + 0.07 * grow), if i == 0 { -0.40 } else { 0.40 }); let ch = ch.min(0.92 * w / h / 0.75); let cw = ch * 0.75 * h / w; [cx - cw / 2., -0.66, cw, ch] }
    fn pointed(&self, p: Vec2, w: f32, h: f32) -> Option<usize> { let (x, y) = (p.x / w * 2. - 1., 1. - p.y / h * 2.); (0..2).find(|&i| { let [a, b, cw, ch] = Self::card(i, w, h, 0.); (a..a + cw).contains(&x) && (b..b + ch).contains(&y) }) }
    fn lay_cards(&mut self, w: f32, h: f32) {
        self.cards = Fx::default(); if self.actor.is_some() || !self.room { return }
        let mut put = |[x, y, cw, ch]: [f32; 4], u: [f32; 4], c: f32| self.cards.quad([vec3(x, y, 0.), vec3(x + cw, y, 0.), vec3(x + cw, y + ch, 0.), vec3(x, y + ch, 0.)], [[u[0], u[3]], [u[2], u[3]], [u[2], u[1]], [u[0], u[1]]], [c, c, c, 1.]);
        const V: f32 = 512. / 608.; let any = self.hot.is_some();
        for i in 0..2 { let g = self.grow[i]; put(Self::card(i, w, h, g), [i as f32 * 0.5, 0., i as f32 * 0.5 + 0.5, V], if any { 0.62 + 0.38 * g } else { 0.94 }); }
        let tw = 1.3f32; let th = tw * w / h * 96. / 768.; put([-tw / 2., 0.60, tw, th], [0., V, 1., 1.], 1.);
    }
    /// 部屋のほかに毎回変わるもの: 窓の外・時計の針・影・湯気・光の粒・寝息
    fn effects(&mut self, l: &sky::Light, view: Mat4) {
        let (b, f, t) = (&mut self.back, &mut self.front, self.time); *b = Fx::default(); *f = Fx::default();
        let (right, up) = (view.row(0).truncate(), view.row(1).truncate());
        let s = |y: f32, z: f32| vec3(-1.79, y, z);
        b.quad([s(0.7, 0.66), s(0.7, -0.76), s(2.36, -0.76), s(2.36, 0.66)], [[10., 0.], [11., 0.], [11., 1.], [10., 1.]], [1.; 4]);
        let world = match &self.edit { Some(e) => Rc::new(World::new(&e.layout, &CAST[self.who])), None => self.world.clone() };
        if let Some(e) = &self.edit { e.marks(f); }
        let h = self.hour.unwrap_or_else(sky::now); let k = 0.35 + 0.45 * l.body.x; let ink = [0.26 * k, 0.15 * k, 0.10 * k, 1.];
        for (c, x) in &world.clocks { let n = x.cross(Vec3::Y); let c = *c + n * 0.004; for (turn, len, w) in [(h / 12., 0.050, 0.0055), (h.fract(), 0.080, 0.0038)] { let (s, co) = (turn * std::f32::consts::TAU).sin_cos(); let d = *x * s + Vec3::Y * co; b.line(c - d * 0.012, c + d * len, n, w, ink); } }
        let brain = self.actor.as_ref().filter(|_| self.edit.is_none()).map(|a| &a.brain); let p = brain.map_or(Vec2::ZERO, |b| b.pos);
        if let Some(b) = brain {
            let (r, y, a) = if b.phase == brain::Phase::Sit { (0.17, 0.345 + b.y, if b.lean > 0.5 { 0. } else { 0.35 }) } else { (0.30 - b.y * 0.5, 0.017, 0.42 - b.y) };
            f.disc(vec3(p.x, y, p.y), Vec3::X * r, Vec3::Z * r, [0.12, 0.05, 0.03, a]);
        }
        for (at, k) in &world.steam { for i in 0..5 { // 湯気
            let u = (t * 0.22 + i as f32 / 5. + at.x).fract(); let q = *at + vec3(0.012 * (u * 9. + i as f32).sin(), 0.17 * u, 0.) * *k; let r = (0.012 + 0.024 * u) * k;
            f.disc(q, right * r, up * r * 1.3, [1., 0.97, 0.92, 0.20 * (std::f32::consts::PI * u).sin()]);
        } }
        let sun = l.day.x * (1. - l.night); // 日差しの中のほこり
        if sun > 0.3 { for i in 0..16 { let i = i as f32; let u = (i * 0.618 + t * 0.012).fract(); let q = vec3(-1.5 + 2.3 * u, 1.75 - 1.4 * u + 0.35 * ((i * 2.4 + t * 0.10).sin()), -0.05 + 0.5 * (i * 1.7 + t * 0.07).sin() + 0.25 * u); let r = 0.007 + 0.004 * (i * 5.).sin(); f.disc(q, right * r, up * r, [1., 0.93, 0.74, 0.55 * sun * (0.6 + 0.4 * (t * 0.7 + i).sin())]); } }
        if brain.is_some_and(|b| b.asleep()) { for i in 0..3 { // z z z
            let u = (t * 0.16 + i as f32 / 3.).fract(); let e = 0.022 + 0.030 * u; let q = brain.unwrap().head() + vec3(0.10, 0.355 + 0.42 * u, 0.) + right * (0.14 + 0.10 * u + 0.02 * (u * 12.).sin()); let c = [1., 0.95, 0.85, (std::f32::consts::PI * u).sin()]; let n = right.cross(up);
            let at = |x: f32, y: f32| q + right * x * e + up * y * e; f.line(at(-1., 1.), at(1., 1.), n, 0.005, c); f.line(at(1., 1.), at(-1., -1.), n, 0.005, c); f.line(at(-1., -1.), at(1., -1.), n, 0.005, c);
        } }
    }
    /// s: 拡大率
    fn draw(&mut self, s: f32, r: &Renderer, joints: &[Mat4], shot: bool) -> Option<Vec<u8>> {
        let (full, w, h) = ((self.size.0 * s).round() as i32, (self.area() * s).round() as i32, (self.size.1 * s).round() as i32);
        let mut l = sky::light(self.now()); let (view, proj, px) = self.cam.matrices(w as f32, h as f32); self.effects(&l, view); self.lay_cards(w as f32, h as f32);
        if self.actor.is_none() { l.day *= 0.42; l.lamp *= 0.42; l.top *= 0.6; l.bot *= 0.6; } // 選ぶ画面では、部屋を暗くして2人を目立たせる
        let body = self.actor.as_ref().filter(|_| self.edit.is_none()).map(|a| Body { world: a.world(), joints, gaze: a.brain.gaze, tint: if self.room { render::tint(&l, &self.world.lamps, vec3(a.brain.pos.x, 0.8, a.brain.pos.y)) } else { Vec3::ONE } });
        let f = Frame { view, proj, light: &l, time: self.time, px, room: self.room, body };
        let ui = match (&self.edit, self.mouse) { (Some(e), m) => Some(e.panel(self.area(), self.size.1, m, &self.store)), (None, m) if self.room => { let mut u = edit::pills(self.size.0, self.size.1, m.filter(|_| self.actor.is_some()).unwrap_or(vec2(-1., -1.))); if self.toast.1 > 0. { edit::notice(&mut u, self.size.0, self.size.1, self.toast.0, self.toast.1); } Some(u) }, _ => None }; let over = ui.as_ref().map(|ui| Over { ui, scale: s, parts: &self.parts });
        if shot { Some(r.shot(w, full, h, &f, &self.back, &self.front, &self.cards, over)) } else { r.draw(w, full, h, &f, &self.back, &self.front, &self.cards, over); None }
    }
    /// 画面の点 (ウィンドウの画素) を通る視線
    fn ray(&self, x: f32, y: f32, w: f32, h: f32) -> (Vec3, Vec3) {
        let (v, p, _) = self.cam.matrices(w, h); let inv = (p * v).inverse(); let at = |z: f32| inv.project_point3(vec3(x / w * 2. - 1., 1. - y / h * 2., z)); let a = at(-1.); (a, (at(1.) - a).normalize())
    }
    fn click(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (o, d) = self.ray(x, y, w, h); let Some(a) = &mut self.actor else { return }; let top = a.brain.head(); let b = vec3(top.x, 0.25, top.z);
        let near = |p: Vec3| (p - o).cross(d).length(); // 視線と体の近さ
        if near(top) < 0.33 || (0..5).any(|i| near(b.lerp(top, i as f32 / 5.)) < 0.27) { return a.brain.click() }
        if d.y < 0. { let p = o - d * (o.y / d.y); a.brain.walk_to(vec2(p.x, p.z)); }
    }
    // ── 操作 (座標はウィンドウの左上から)
    fn down(&mut self, p: Vec2, r: &mut Renderer) {
        self.mouse = Some(p); let (a, h) = (self.area(), self.size.1); let ray = self.ray(p.x, p.y, a, h);
        if let Some(e) = &mut self.edit { if !e.press(p, a, h, ray, &mut self.store) { self.press = Some((p, false)); } return }
        if self.actor.is_some() && let Some(Act::Open(t)) = edit::pills(self.size.0, h, p).at(p) { return self.open(t, r) }
        self.press = Some((p, false));
    }
    /// 部屋を回したら true
    fn moved(&mut self, p: Vec2) -> bool {
        self.mouse = Some(p); let (a, h) = (self.area(), self.size.1); let ray = self.ray(p.x, p.y, a, h); if let Some(e) = &mut self.edit { e.motion(p, a, ray); }
        if let Some((from, moved)) = &mut self.press && (*moved || p.distance(*from) > 5.) { let d = p - *from; (*from, *moved) = (p, true); self.cam.drag(d.x, d.y); return true } false
    }
    fn up(&mut self, p: Vec2, r: &mut Renderer) {
        let still = matches!(self.press.take(), Some((_, false))); let (w, h) = self.size; if let Some(e) = &mut self.edit { e.release(p); if still { e.pick(None); } return }
        if still { if self.actor.is_some() { self.click(p.x, p.y, w, h) } else if let Some(i) = self.pointed(p, w, h) { self.enter(i, r) } }
    }
    fn turning(&self) -> bool { self.press.is_some_and(|p| p.1) || self.edit.as_ref().is_some_and(|e| e.busy()) }
    fn key(&mut self, k: Keysym, text: Option<&str>, r: &mut Renderer) {
        if let Some(e) = &mut self.edit { return e.key(k, text, &mut self.store) }
        match k {
            Keysym::Escape | Keysym::q => self.quit = true, Keysym::e => self.open(Tab::Furniture, r), Keysym::r => self.open(Tab::Rooms, r),
            Keysym::t => self.hour = match self.hour { None => Some(11.), Some(h) if h < 12. => Some(17.), Some(h) if h < 18. => Some(21.), _ => None },
            Keysym::space => if let Some(a) = &mut self.actor { a.brain.skip() },
            Keysym::c => if self.actor.is_some() { self.choose(r) },
            Keysym::Left | Keysym::Right if self.actor.is_none() => self.hot = Some((k == Keysym::Right) as usize),
            Keysym::_1 | Keysym::KP_1 | Keysym::_2 | Keysym::KP_2 | Keysym::Return | Keysym::KP_Enter if self.actor.is_none() => if let Some(i) = match k { Keysym::_1 | Keysym::KP_1 => Some(0), Keysym::_2 | Keysym::KP_2 => Some(1), _ => self.hot } { self.enter(i, r) },
            _ => {}
        }
    }
    /// カーソルの向き。キャラがこちらを向いているときだけ追う
    fn hover(&mut self, at: Option<Vec2>, w: f32, h: f32) {
        if self.actor.is_none() { if let Some(p) = at { self.hot = self.pointed(p, w, h); } return }
        let (v, p, _) = self.cam.matrices(w, h); let yaw = self.cam.yaw; let a = self.actor.as_mut().unwrap();
        a.brain.cursor = at.and_then(|c| {
            let s = (p * v).project_point3(a.brain.head()); let d = vec2(c.x / w * 2. - 1. - s.x, 1. - c.y / h * 2. - s.y);
            let off = a.brain.yaw - yaw; if off.cos() < 0.4 { return None } // 横や後ろを向いている
            Some(((d.x * 2. - off.sin()).clamp(-1., 1.), (d.y * 2.).clamp(-1., 1.)))
        });
    }
}

struct App {
    registry: RegistryState, seats: SeatState, outputs: OutputState, compositor: CompositorState, win: Window,
    pointer: Option<(wl_pointer::WlPointer, wl_seat::WlSeat)>, keyboard: Option<wl_keyboard::WlKeyboard>,
    scene: Scene, gl: Gl,
    // renderer→surface→window の順に使う。window は surface より長生きさせる
    renderer: Option<Renderer>, surface: Option<egl::Surface>, window: Option<wayland_egl::WlEglSurface>,
    size: (i32, i32), scale: i32, resized: bool, region: bool, /** 編集画面を開いている */ wide: bool, /** 開く前の高さと、開いたときの高さ */ before: f32, raised: i32,
    music: Option<audio::Music>, /** 曲の番号 */ track: usize, volume: f32, frame_pending: bool, exit: bool, frames: u32, /** 選ぶ画面を出さずに始めるキャラ */ first: Option<usize>, edit: bool,
}
impl App {
    fn set_height(&mut self, h: f32) { let h = h.clamp(if self.wide { 640. } else { 260. }, 1600.); self.size = ((h * ASPECT + self.scene.panel()).round() as i32, h.round() as i32); self.resized = true; }
    /// 部屋の外側の透明なところは、クリックを下のウィンドウへ通す
    fn clip_input(&mut self) {
        if self.wide { return self.win.wl_surface().set_input_region(None) }
        let (w, h) = (self.size.0 as f32, self.size.1 as f32); let (v, p, _) = self.scene.cam.matrices(w, h); let vp = p * v;
        let pts: Vec<Vec2> = (0..8).map(|i| { let s = |b: i32, a: f32, z: f32| if i >> b & 1 == 1 { a } else { z }; let q = vp.project_point3(vec3(s(0, 1.75, -1.82), s(1, 3.44, -0.18), s(2, 1.75, -1.82))); vec2((q.x + 1.) * w / 2., (1. - q.y) * h / 2.) }).collect();
        let Ok(r) = Region::new(&self.compositor) else { return };
        const STEP: i32 = 12;
        for y in (0..self.size.1).step_by(STEP as usize) { // 8つの角を結ぶ線と各段の交わりから、横の範囲を出す
            let m = y as f32 + STEP as f32 / 2.; let (mut a, mut b) = (f32::MAX, f32::MIN);
            for p in &pts { for q in &pts { if (p.y <= m) != (q.y <= m) { let x = p.x + (q.x - p.x) * (m - p.y) / (q.y - p.y); a = a.min(x); b = b.max(x); } } }
            if b > a { r.add(a as i32, y, (b - a) as i32 + 1, STEP); }
        }
        self.win.wl_surface().set_input_region(Some(r.wl_region()));
    }
    fn tick(&mut self, qh: &QueueHandle<Self>, dt: f32) {
        let Some(surface) = self.surface else { return };
        if self.frame_pending { return } // 隠れている間は、動かしも描きもしない
        if self.scene.edit.is_some() != self.wide { self.wide = !self.wide; let h = self.size.1 as f32; if self.wide { self.before = h; self.set_height(h); self.raised = self.size.1; } else { self.set_height(if self.size.1 == self.raised { self.before } else { h }); } }
        let (w, h) = self.size; self.scene.size = (w as f32, h as f32);
        if std::mem::take(&mut self.resized) {
            self.region = true; self.win.wl_surface().set_buffer_scale(self.scale); self.window.as_ref().unwrap().resize(w * self.scale, h * self.scale, 0, 0);
            self.win.xdg_surface().set_window_geometry(0, 0, w, h);
        }
        if std::mem::take(&mut self.region) { self.clip_input(); }
        if self.scene.edit.is_none() { self.scene.hover(self.scene.mouse, w as f32, h as f32); }
        let r = self.renderer.as_mut().unwrap(); let joints = self.scene.step(dt, r); self.scene.draw(self.scale as f32, r, &joints, false);
        let s = self.win.wl_surface(); s.frame(qh, FrameCallbackData(s.clone())); self.frame_pending = true;
        self.gl.egl.swap_buffers(self.gl.dpy, surface).expect("swap_buffers"); self.frames += 1;
    }
    fn toggle_music(&mut self) { if self.music.take().is_some() { self.scene.say("Music off"); } else { self.music = Some(audio::Music::start(self.track, self.volume)); self.scene.say(audio::TRACKS[self.track].name); } }
    /// 次の曲へ。止まっていれば、今の曲から鳴らし始める
    fn next_track(&mut self) { let Some(m) = &self.music else { return self.toggle_music() }; self.track = (self.track + 1) % audio::TRACKS.len(); m.set(self.track); self.scene.say(audio::TRACKS[self.track].name); }
    fn key(&mut self, k: Keysym, text: Option<&str>) { if k == Keysym::m && self.scene.edit.is_none() { return self.toggle_music() } if k == Keysym::n && self.scene.edit.is_none() { return self.next_track() } if let Some(r) = &mut self.renderer { self.scene.key(k, text, r); } }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, f: i32) { if f != self.scale { self.scale = f; self.resized = true; } }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) { self.frame_pending = false; }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState { &mut self.outputs }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) { self.exit = true; }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, c: WindowConfigure, _: u32) {
        if let (Some(w), Some(h)) = c.new_size { let s = (w.get() as i32, h.get() as i32); if s != self.size { self.size = s; self.resized = true; } }
        if self.surface.is_some() { return }
        let win = wayland_egl::WlEglSurface::new(self.win.wl_surface().id(), self.size.0 * self.scale, self.size.1 * self.scale).expect("wl_egl_window");
        let s = unsafe { self.gl.egl.create_window_surface(self.gl.dpy, self.gl.cfg, win.ptr() as egl::NativeWindowType, None) }.expect("EGL surface");
        self.gl.current(Some(s)); self.gl.egl.swap_interval(self.gl.dpy, 0).ok(); // 待ちはフレームコールバック側で行う
        let mut r = self.gl.renderer(); 
        match self.first.take() { Some(i) => { self.scene.enter(i, &mut r); if self.edit { self.scene.open(Tab::Furniture, &mut r); } } None => self.scene.choose(&mut r) }
        self.renderer = Some(r);
        (self.window, self.surface) = (Some(win), Some(s));
    }
}
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seats }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Pointer && self.pointer.is_none() { self.pointer = self.seats.get_pointer(qh, &seat).ok().map(|p| (p, seat)); }
        else if c == Capability::Keyboard && self.keyboard.is_none() { self.keyboard = self.seats.get_keyboard(qh, &seat, None).ok(); }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Pointer { if let Some(p) = self.pointer.take() { p.0.release(); } }
        if c == Capability::Keyboard { if let Some(k) = self.keyboard.take() { k.release(); } }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) { self.key(e.keysym, e.utf8.as_deref()); }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) { if self.scene.edit.is_some() { self.key(e.keysym, e.utf8.as_deref()); } }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: RawModifiers, _: u32) {}
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for e in events {
            let p = vec2(e.position.0 as f32, e.position.1 as f32);
            match e.kind {
                PointerEventKind::Enter { .. } => self.scene.mouse = Some(p),
                PointerEventKind::Motion { .. } => {
                    if self.scene.moved(p) { self.region = true; }
                }
                PointerEventKind::Leave { .. } => self.scene.mouse = None,
                PointerEventKind::Press { button: BTN_L, .. } => if let Some(r) = &mut self.renderer { self.scene.down(p, r) },
                PointerEventKind::Press { button: BTN_R, serial, .. } => if let Some((_, seat)) = &self.pointer { self.win.move_(seat, serial); },
                PointerEventKind::Press { button: BTN_M, .. } if self.scene.edit.is_none() => self.exit = true,
                PointerEventKind::Release { button: BTN_L, .. } => if let Some(r) = &mut self.renderer { self.scene.up(p, r) },
                PointerEventKind::Axis { ref vertical, .. } if vertical.absolute != 0. => if let Some(ed) = &mut self.scene.edit { let a = self.scene.size.0 - PANEL; ed.wheel(p, a, vertical.absolute.signum() as f32) } else { self.set_height(self.size.1 as f32 * if vertical.absolute < 0. { 1.06 } else { 1. / 1.06 }) },
                _ => {}
            }
        }
    }
}
impl ProvidesRegistryState for App { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } registry_handlers![OutputState, SeatState]; }
delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);

/// 確認用。--shot 高さpx 出力.png [char=claude|fish (なければ選ぶ画面)] [hot=0|1 (指しているほう)] [solo=1 (キャラだけ)] [hour=時] [seed=数] [yaw=度] [pitch=度] [near=m (キャラに寄る。上下に映る範囲の半分)] [go=場所の種類 (着くまで進める)] [send=場所 (向かわせるだけ)] [act=動き] [t=秒]
/// 編集: [mouse=x:y] [click=x:y] [drag=x:y:x:y] [wheel=x:y:回] [key=文字か名前] [type=文字列] (書いた順に行う)。`,` 区切りで複数枚 (状態は前の絵から続く)。自分の部屋は環境変数 COZY_ROOM_FILE のファイルに置く (なければ保存しない)
fn shots(conn: &Connection, args: &[String]) {
    let gl = Gl::new(conn); gl.current(None); let mut s = Scene::new(Some(12.), 3, Store::open(std::env::var_os("COZY_ROOM_FILE").map(Into::into))); let mut r = gl.renderer(); let mut joints = vec![];
    let h: f32 = args[0].parse().expect("高さ"); s.size = ((h * ASPECT).round(), h); s.choose(&mut r);
    // 光が焼けるまで待つ
    fn settle(s: &mut Scene, r: &mut Renderer) -> Vec<Mat4> { let mut j = s.step(0., r); for _ in 0..4000 { if s.job.is_none() && s.edit.as_ref().is_none_or(|e| e.ready()) { break } std::thread::sleep(Duration::from_millis(5)); j = s.step(if s.edit.is_some() { 0.005 } else { 0. }, r); } j }
    for job in args[1..].split(|a| a == ",").filter(|j| !j.is_empty()) {
        let (mut secs, mut go, mut act, mut near) = (0., None, None, None);
        for e in &job[1..] {
            let (k, v) = e.split_once('=').expect("名前=値"); let n = v.parse::<f32>(); let xy: Vec<f32> = v.split(':').filter_map(|x| x.parse().ok()).collect(); s.size.0 = (h * ASPECT + s.panel()).round();
            match k { "hour" => s.hour = Some(n.unwrap()), "seed" => s.seed = n.unwrap() as u64, "char" => { s.choose(&mut r); if let Some(i) = CAST.iter().position(|c| c.key == v) { s.enter(i, &mut r); for _ in 0..120 { joints = s.step(1. / 30., &mut r); } } }
                "hot" => s.hot = Some(n.unwrap() as usize), "solo" => { s.room = false; let p = s.actor.as_ref().unwrap().brain.pos; s.cam = Camera { yaw: 0.78, pitch: 0.12, center: vec3(p.x, 0.80, p.y), half: 0.89 }; }
                "say" => { s.say(audio::TRACKS[n.unwrap() as usize].name); joints = s.step(0.02, &mut r); } "mouse" => { s.moved(vec2(xy[0], xy[1])); } "click" => { let p = vec2(xy[0], xy[1]); s.down(p, &mut r); s.up(p, &mut r); joints = s.step(0.02, &mut r); }
                "drag" => { let (a, b) = (vec2(xy[0], xy[1]), vec2(xy[2], xy[3])); s.down(a, &mut r); for i in 1..=8 { s.moved(a.lerp(b, i as f32 / 8.)); joints = s.step(0.02, &mut r); } s.up(b, &mut r); }
                "wheel" => if let Some(e) = &mut s.edit { for _ in 0..xy[2].abs() as i32 { e.wheel(vec2(xy[0], xy[1]), s.size.0 - PANEL, xy[2].signum()); } },
                "key" => { let (k, t) = match v { "Escape" => (Keysym::Escape, None), "Return" => (Keysym::Return, None), "Delete" => (Keysym::Delete, None), "BackSpace" => (Keysym::BackSpace, None), _ => (Keysym::from_char(v.chars().next().unwrap()), Some(v)) }; s.key(k, t, &mut r); joints = s.step(0.02, &mut r); }
                "type" => for c in v.chars() { s.key(Keysym::from_char(c), Some(&c.to_string()), &mut r); },
                "near" => near = Some(n.unwrap()), "yaw" => s.cam.yaw = n.unwrap().to_radians(), "pitch" => s.cam.pitch = n.unwrap().to_radians(), "t" => secs = n.unwrap(), "go" => go = Some(v), "send" => assert!(s.actor.as_mut().unwrap().brain.go(v), "{v}"), "act" => act = Some(v), _ => panic!("{k}") }
        }
        if let Some(g) = go { assert!(s.actor.as_mut().unwrap().brain.go(g), "{g}"); let mut n = 0; while { joints = s.step(1. / 30., &mut r); n += 1; !s.actor.as_mut().unwrap().brain.arrived() } { assert!(n < 1200, "着かない"); } }
        if let Some(v) = act { s.actor.as_mut().unwrap().brain.force(v); }
        for _ in 0..(secs * 30.) as u32 { joints = s.step(1. / 30., &mut r); }
        if let (Some(n), Some(a)) = (near, &s.actor) { (s.cam.center, s.cam.half) = (a.brain.head() - Vec3::Y * 0.3, n); }
        let j = settle(&mut s, &mut r); if !j.is_empty() { joints = j; } s.size.0 = (h * ASPECT + s.panel()).round(); let (w, h) = (s.size.0 as u32, h as u32);
        let px = s.draw(1., &r, &joints, true).unwrap(); match (&s.edit, &s.actor) { (Some(e), _) => eprintln!("{} 編集中 {:?} {} 点, {:?}", job[0], e.tab, e.layout.0.len(), e.sel.map(|i| (e.layout.0[i].info().name.clone(), e.layout.0[i].at, e.layout.0[i].rot))), (_, Some(a)) => eprintln!("{} {:?} {:?}", job[0], a.brain.label(), a.brain.pos), _ => {} }
        let mut e = png::Encoder::new(std::fs::File::create(&job[0]).expect("出力先"), w, h); e.set_color(png::ColorType::Rgba);
        // 乗算済み α を戻して保存
        let px: Vec<u8> = px.chunks(4).flat_map(|p| { let a = p[3].max(1) as u32; [0, 1, 2].map(|i| (p[i] as u32 * 255 / a).min(255) as u8).into_iter().chain([p[3]]) }).collect(); e.write_header().unwrap().write_image_data(&px).unwrap();
    }
}

const HELP: &str = "cozy-room [--char claude|deepseek (skip the picker)] [--size HEIGHT (default 720)] [--hour 0-24 (default: now)] [--music] [--track 1-4] [--volume 0-1 (default 0.6)] [--edit (with --char: start in the editor)]
  Left drag: turn the room      Left click: say hi / walk there
  Right drag: move the window   Wheel: resize    Middle click, Esc, Q: quit
  Picker: click, 1/2, or arrows + Enter
  E: edit room    R: My Rooms    C: change character    M: music on/off    N: next track    T: time of day (now, day, evening, night)    Space: do something else
Editing
  Click a piece in the panel to add it, or drag it into the room. Drag furniture to move it.
  Wheel or R: rotate    Arrows: nudge    D: copy    Delete: remove    Z / Y: undo / redo    S: save to My Rooms    Esc: done";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") { return println!("{HELP}") }
    let conn = Connection::connect_to_env().expect("Wayland に接続できません");
    if args.first().is_some_and(|a| a == "--shot") { return shots(&conn, &args[1..]) }
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()); let flag = |n: &str| args.iter().any(|a| a == n);
    let run_for = opt("--run-for").map(Duration::from_secs_f32); let verbose = flag("--verbose"); // 動作確認用
    let (globals, queue) = registry_queue_init(&conn).expect("registry"); let qh: QueueHandle<App> = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor"); let shell = XdgShell::bind(&globals, &qh).expect("xdg-shell");
    let win = shell.create_window(compositor.create_surface(&qh), WindowDecorations::RequestClient, &qh); win.set_title("cozy-room"); win.set_app_id("cozy-room"); win.commit();
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let first = args.iter().position(|a| a == "--char").map(|i| CAST.iter().position(|c| args.get(i + 1).is_some_and(|a| *a == c.key || *a == c.name.to_lowercase())).unwrap_or_else(|| { eprintln!("--char needs claude or deepseek"); std::process::exit(2) }));
    let scene = Scene::new(opt("--hour"), seed, Store::open(Store::place())); let volume = opt("--volume").unwrap_or(0.6).clamp(0., 1.);
    let mut app = App { registry: RegistryState::new(&globals), seats: SeatState::new(&globals, &qh), outputs: OutputState::new(&globals, &qh), compositor, win, pointer: None, keyboard: None, scene, gl: Gl::new(&conn),
        renderer: None, surface: None, window: None, size: (0, 0), scale: 1, resized: true, region: true, wide: false, before: 0., raised: 0, music: None, track: (opt("--track").unwrap_or(1.) as usize).clamp(1, audio::TRACKS.len()) - 1, volume, frame_pending: false, exit: false, frames: 0, first, edit: flag("--edit") };
    app.set_height(opt("--size").unwrap_or(720.)); if flag("--music") { app.toggle_music(); }
    let mut el: EventLoop<App> = EventLoop::try_new().expect("event loop");
    WaylandSource::new(conn.clone(), queue).insert(el.handle()).expect("wayland source");
    if let Ok(s) = Signals::new(&[Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP]) { el.handle().insert_source(s, |_, _, app: &mut App| app.exit = true).ok(); }
    let (start, mut last, mut report) = (Instant::now(), Instant::now(), Instant::now());
    while !app.exit && !app.scene.quit && run_for.is_none_or(|d| start.elapsed() < d) {
        // 部屋を回している間は 60fps、動いている間は 30fps、読書などの間は 20fps
        let fps = if app.scene.turning() { 60. } else if app.scene.edit.is_some() || app.scene.actor.as_ref().is_none_or(|a| a.brain.moving()) { 30. } else { 20. }; let step = Duration::from_secs_f32(1. / fps);
        // 隠れている間は描く合図が来ないので、ときどき起きるだけにする
        let wait = if app.frame_pending { Duration::from_millis(500) } else { step.saturating_sub(last.elapsed()) };
        el.dispatch(Some(wait), &mut app).expect("Wayland 接続が切れました");
        if last.elapsed() >= step && !app.frame_pending { let dt = last.elapsed().as_secs_f32().min(0.1); last = Instant::now(); app.tick(&qh, dt); }
        if verbose && report.elapsed().as_secs() >= 2 { eprintln!("{:?} {:.0}fps", app.scene.actor.as_ref().map(|a| (a.brain.label(), a.brain.pos)), app.frames as f32 / report.elapsed().as_secs_f32()); app.frames = 0; report = Instant::now(); }
    }
    if let Some(m) = app.music.take() { drop(m); std::thread::sleep(Duration::from_millis(300)); } // 音を絞り終えるまで
    if let Some(s) = app.surface.take() { app.gl.egl.make_current(app.gl.dpy, None, None, None).ok(); app.gl.egl.destroy_surface(app.gl.dpy, s).ok(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_character_under_the_cursor() {
        let s = Scene::new(Some(12.), 1, Store::open(None));
        for (w, h) in [(677., 720.), (400., 720.), (1200., 700.)] {
            assert_eq!(s.pointed(vec2(w * 0.30, h * 0.5), w, h), Some(0)); assert_eq!(s.pointed(vec2(w * 0.70, h * 0.5), w, h), Some(1)); assert_eq!(s.pointed(vec2(w * 0.5, h * 0.98), w, h), None);
        }
    }
    #[test]
    fn click_ray_hits_the_drawn_floor_point() {
        let mut s = Scene::new(Some(12.), 1, Store::open(None)); let (w, h) = (677., 720.);
        for (yaw, pitch) in [(0.12, 0.12), (0.76, 0.42), (1.45, 0.95)] {
            (s.cam.yaw, s.cam.pitch) = (yaw, pitch); let (v, p, _) = s.cam.matrices(w, h); let want = vec3(0.3, 0., 1.);
            let q = (p * v).project_point3(want); let (o, d) = s.ray((q.x + 1.) * w / 2., (1. - q.y) * h / 2., w, h); let hit = o - d * (o.y / d.y); assert!(hit.distance(want) < 0.01, "{hit}");
        }
    }
}
