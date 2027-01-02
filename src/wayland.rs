//! Wayland のウィンドウ (EGL/OpenGL ES)
use crate::{Opts, Stage, render::Renderer};
use calloop::{EventLoop, signals::{Signal, Signals}};
use glam::{Vec2, vec2, vec3};
use khronos_egl as egl;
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
use std::time::Duration;
use wayland_client::{Connection, Proxy, QueueHandle, globals::registry_queue_init, protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface}};

const BTN_L: u32 = 0x110;
const BTN_R: u32 = 0x111;
const BTN_M: u32 = 0x112;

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
    fn renderer(&self) -> Renderer { Renderer::new(unsafe { glow::Context::from_loader_function(|n| self.egl.get_proc_address(n).map_or(std::ptr::null(), |f| f as *const _)) }, true) }
}

struct App {
    registry: RegistryState, seats: SeatState, outputs: OutputState, compositor: CompositorState, win: Window,
    pointer: Option<(wl_pointer::WlPointer, wl_seat::WlSeat)>, keyboard: Option<wl_keyboard::WlKeyboard>, stage: Stage, gl: Gl,
    // surface→window の順に使う。window は surface より長生きさせる
    surface: Option<egl::Surface>, window: Option<wayland_egl::WlEglSurface>, scale: i32, frame_pending: bool,
}
impl App {
    /// 部屋の外側の透明なところは、クリックを下のウィンドウへ通す
    fn clip_input(&mut self) {
        if self.stage.wide { return self.win.wl_surface().set_input_region(None) }
        let (w, h) = (self.stage.size.0 as f32, self.stage.size.1 as f32); let (v, p, _) = self.stage.scene.cam.matrices(w, h); let vp = p * v;
        let room = self.stage.scene.cam_room(); let pts: Vec<Vec2> = (0..8).map(|i| { let s = |b: i32, a: f32, z: f32| if i >> b & 1 == 1 { a } else { z }; let q = vp.project_point3(vec3(s(0, room.x + 0.05, -room.x - 0.12), s(1, 3.44, -0.18), s(2, room.y + 0.05, -room.y - 0.12))); vec2((q.x + 1.) * w / 2., (1. - q.y) * h / 2.) }).collect();
        let Ok(r) = Region::new(&self.compositor) else { return };
        const STEP: i32 = 12;
        for y in (0..self.stage.size.1).step_by(STEP as usize) { // 8つの角を結ぶ線と各段の交わりから、横の範囲を出す
            let m = y as f32 + STEP as f32 / 2.; let (mut a, mut b) = (f32::MAX, f32::MIN);
            for p in &pts { for q in &pts { if (p.y <= m) != (q.y <= m) { let x = p.x + (q.x - p.x) * (m - p.y) / (q.y - p.y); a = a.min(x); b = b.max(x); } } }
            if b > a { r.add(a as i32, y, (b - a) as i32 + 1, STEP); }
        }
        self.win.wl_surface().set_input_region(Some(r.wl_region()));
    }
    fn tick(&mut self, qh: &QueueHandle<Self>, dt: f32) {
        let Some(surface) = self.surface else { return };
        self.stage.fit(); let (w, h) = self.stage.size;
        if std::mem::take(&mut self.stage.resized) {
            self.win.wl_surface().set_buffer_scale(self.scale); self.window.as_ref().unwrap().resize(w * self.scale, h * self.scale, 0, 0);
            self.win.xdg_surface().set_window_geometry(0, 0, w, h);
        }
        if std::mem::take(&mut self.stage.region) { self.clip_input(); }
        self.stage.paint(dt, self.scale as f32);
        let s = self.win.wl_surface(); s.frame(qh, FrameCallbackData(s.clone())); self.frame_pending = true;
        self.gl.egl.swap_buffers(self.gl.dpy, surface).expect("swap_buffers");
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, f: i32) { if f != self.scale { self.scale = f; self.stage.resized = true; } }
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
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) { self.stage.exit = true; }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, c: WindowConfigure, _: u32) {
        if let (Some(w), Some(h)) = c.new_size { let s = (w.get() as i32, h.get() as i32); if s != self.stage.size { self.stage.size = s; self.stage.resized = true; } }
        if self.surface.is_some() { return }
        let win = wayland_egl::WlEglSurface::new(self.win.wl_surface().id(), self.stage.size.0 * self.scale, self.stage.size.1 * self.scale).expect("wl_egl_window");
        let s = unsafe { self.gl.egl.create_window_surface(self.gl.dpy, self.gl.cfg, win.ptr() as egl::NativeWindowType, None) }.expect("EGL surface");
        self.gl.current(Some(s)); self.gl.egl.swap_interval(self.gl.dpy, 0).ok(); // 待ちはフレームコールバック側で行う
        self.stage.begin(self.gl.renderer());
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
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) { self.stage.key(e.keysym, e.utf8.as_deref()); }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) { if self.stage.scene.edit.is_some() { self.stage.key(e.keysym, e.utf8.as_deref()); } }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: RawModifiers, _: u32) {}
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for e in events {
            let p = vec2(e.position.0 as f32, e.position.1 as f32);
            match e.kind {
                PointerEventKind::Enter { .. } => self.stage.scene.mouse = Some(p),
                PointerEventKind::Motion { .. } => self.stage.moved(p),
                PointerEventKind::Leave { .. } => self.stage.scene.mouse = None,
                PointerEventKind::Press { button: BTN_L, .. } => self.stage.down(p),
                PointerEventKind::Press { button: BTN_R, serial, .. } => if let Some((_, seat)) = &self.pointer { self.win.move_(seat, serial); },
                PointerEventKind::Press { button: BTN_M, .. } if self.stage.scene.edit.is_none() => self.stage.exit = true,
                PointerEventKind::Release { button: BTN_L, .. } => self.stage.up(p),
                PointerEventKind::Axis { ref vertical, .. } => self.stage.wheel(p, vertical.absolute as f32 / 15.), // マウスのホイールは1目盛り 15
                _ => {}
            }
        }
    }
}
impl ProvidesRegistryState for App { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } registry_handlers![OutputState, SeatState]; }
delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);

fn connect() -> Connection { Connection::connect_to_env().unwrap_or_else(|e| { eprintln!("cozy-room needs a Wayland session: {e}"); std::process::exit(1) }) }
/// 画面に出さずに描く (確認用)
pub fn offscreen(f: impl FnOnce(Renderer)) { let conn = connect(); let gl = Gl::new(&conn); gl.current(None); f(gl.renderer()); }
pub fn run(opts: Opts) {
    let conn = connect(); let (globals, queue) = registry_queue_init(&conn).expect("registry"); let qh: QueueHandle<App> = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor"); let shell = XdgShell::bind(&globals, &qh).expect("xdg-shell");
    let win = shell.create_window(compositor.create_surface(&qh), WindowDecorations::RequestClient, &qh); win.set_title("cozy-room"); win.set_app_id("cozy-room"); win.commit();
    let mut app = App { registry: RegistryState::new(&globals), seats: SeatState::new(&globals, &qh), outputs: OutputState::new(&globals, &qh), compositor, win, pointer: None, keyboard: None, stage: Stage::new(opts), gl: Gl::new(&conn), surface: None, window: None, scale: 1, frame_pending: false };
    let mut el: EventLoop<App> = EventLoop::try_new().expect("event loop");
    WaylandSource::new(conn.clone(), queue).insert(el.handle()).expect("wayland source");
    if let Ok(s) = Signals::new(&[Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP]) { el.handle().insert_source(s, |_, _, app: &mut App| app.stage.exit = true).ok(); }
    while app.stage.running() {
        // 隠れている間は描く合図が来ないので、動かしも描きもせず、ときどき起きるだけにする
        let wait = if app.frame_pending { Duration::from_millis(500) } else { app.stage.step().saturating_sub(app.stage.last.elapsed()) };
        el.dispatch(Some(wait), &mut app).expect("Wayland 接続が切れました");
        if !app.frame_pending && let Some(dt) = app.stage.due() { app.tick(&qh, dt); }
    }
    app.stage.end();
    if let Some(s) = app.surface.take() { app.gl.egl.make_current(app.gl.dpy, None, None, None).ok(); app.gl.egl.destroy_surface(app.gl.dpy, s).ok(); }
}
