//! Windows のウィンドウ。見えない窓の OpenGL で描き、できた絵を透明度ごとレイヤードウィンドウへ渡す (透明な所のクリックは、Windows が下の窓へ通す)
use crate::{Opts, Stage, render::{Canvas, Renderer}};
use glam::{Vec2, vec2};
use std::{cell::RefCell, ptr::{null, null_mut}, time::Duration};
use windows_sys::{Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::{Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, Gdi::*, OpenGL::*},
    System::{Console::{ATTACH_PARENT_PROCESS, AttachConsole}, LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW}},
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
}, core::{PCSTR, w}};
use xkeysym::Keysym;

/// 窓に届いた知らせ。窓の手続きの中では控えるだけにして、描く側がまとめて処理する
enum Ev { Down(Vec2), Up(Vec2), Move(Vec2), Leave, Grab, Drop, Middle, Wheel(f32), Key(u32, bool), Char(u32), Dpi, Close }
thread_local! { static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) }; }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || vec2((lp & 0xffff) as i16 as f32, (lp >> 16 & 0xffff) as i16 as f32); let held = lp >> 30 & 1 == 1;
    let e = match m {
        WM_LBUTTONDOWN => Ev::Down(at()), WM_LBUTTONUP => Ev::Up(at()), WM_MOUSEMOVE => Ev::Move(at()), WM_MOUSELEAVE => Ev::Leave, WM_RBUTTONDOWN => Ev::Grab, WM_RBUTTONUP | WM_CAPTURECHANGED => Ev::Drop, WM_MBUTTONDOWN => Ev::Middle,
        WM_MOUSEWHEEL => Ev::Wheel(-((wp >> 16) as i16 as f32) / 120.), WM_KEYDOWN => Ev::Key(wp as u32, held), WM_CHAR => Ev::Char(if held { wp as u32 | HELD } else { wp as u32 }), WM_DPICHANGED | WM_DISPLAYCHANGE => Ev::Dpi, WM_CLOSE => Ev::Close,
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    };
    EVENTS.with_borrow_mut(|v| v.push(e)); 0
}
const HELD: u32 = 1 << 31; // 押しっぱなしで繰り返された文字

fn tell(s: &str) { let t: Vec<u16> = s.encode_utf16().chain([0]).collect(); unsafe { MessageBoxW(null_mut(), t.as_ptr(), w!("cozy-room"), MB_OK | MB_ICONERROR); } }
/// 始める前の用意: 文字はコマンドの画面があればそこへ、困ったことは小窓で知らせる
pub fn prepare() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS); SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    std::panic::set_hook(Box::new(|p| { eprintln!("{p}"); if std::env::args().nth(1).as_deref() != Some("--shot") { tell(&format!("Sorry, cozy-room stopped because of a problem.\n\n{p}")); } }));
}
fn class() -> *const u16 {
    static ONCE: std::sync::Once = std::sync::Once::new(); let name = w!("cozy-room");
    ONCE.call_once(|| unsafe { let i = GetModuleHandleW(null()); let icon = LoadIconW(i, 1 as _); let c = WNDCLASSW { style: CS_OWNDC, lpfnWndProc: Some(proc), hInstance: i, lpszClassName: name, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: if icon.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { icon }, ..std::mem::zeroed() }; RegisterClassW(&c); }); name
}

/// 見えない窓に作った OpenGL 3.3
struct Gl { dc: HDC, lib: *mut core::ffi::c_void }
impl Gl {
    fn new() -> Result<Gl, &'static str> { unsafe {
        let i = GetModuleHandleW(null()); let win = CreateWindowExW(0, class(), w!(""), WS_POPUP, 0, 0, 8, 8, null_mut(), null_mut(), i, null()); let dc = GetDC(win); if dc.is_null() { return Err("no window") }
        let f = PIXELFORMATDESCRIPTOR { nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16, nVersion: 1, dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, iPixelType: PFD_TYPE_RGBA, cColorBits: 32, cDepthBits: 24, ..std::mem::zeroed() };
        let n = ChoosePixelFormat(dc, &f); if n == 0 || SetPixelFormat(dc, n, &f) == 0 { return Err("no pixel format") }
        let old = wglCreateContext(dc); if old.is_null() || wglMakeCurrent(dc, old) == 0 { return Err("no OpenGL") }
        type Make = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC; let Some(f) = wglGetProcAddress(c"wglCreateContextAttribsARB".as_ptr() as PCSTR) else { return Err("OpenGL is too old") };
        let ctx = std::mem::transmute::<unsafe extern "system" fn() -> isize, Make>(f)(dc, null_mut(), [0x2091, 3, 0x2092, 3, 0x9126, 1, 0].as_ptr()); // 3.3 core
        if ctx.is_null() || wglMakeCurrent(dc, ctx) == 0 { return Err("OpenGL 3.3 is not available") } wglDeleteContext(old);
        Ok(Gl { dc, lib: LoadLibraryW(w!("opengl32.dll")) })
    } }
    fn renderer(&self) -> Renderer { Renderer::new(unsafe { glow::Context::from_loader_function(|n| { let n = std::ffi::CString::new(n).unwrap(); let p = wglGetProcAddress(n.as_ptr() as PCSTR).map_or(0, |f| f as usize as isize); if (-1..=3).contains(&p) { GetProcAddress(self.lib, n.as_ptr() as PCSTR).map_or(null(), |f| f as *const _) } else { p as *const _ } }) }, false) }
}
fn gl() -> Gl { Gl::new().unwrap_or_else(|e| { let s = format!("cozy-room needs a graphics driver with OpenGL 3.3 or newer ({e})."); eprintln!("{s}"); tell(&s); std::process::exit(1) }) }
/// 画面に出さずに描く (確認用)
pub fn offscreen(f: impl FnOnce(Renderer)) { let g = gl(); f(g.renderer()); }

/// 窓に渡す絵の置き場
struct Sheet { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, px: *mut u8, size: (i32, i32), canvas: Canvas }
impl Sheet {
    fn new(r: &Renderer, w: i32, h: i32) -> Option<Sheet> { unsafe {
        let dc = CreateCompatibleDC(null_mut()); let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; // 下の行から。OpenGL と同じ
        let mut px = null_mut(); let bmp = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut px, null_mut(), 0); if bmp.is_null() || px.is_null() { DeleteDC(dc); return None }
        Some(Sheet { dc, bmp, old: SelectObject(dc, bmp), px: px as *mut u8, size: (w, h), canvas: Canvas::new(r, w, h) })
    } }
    /// 描いた絵を、窓の位置と大きさと一緒に一度で見せる
    fn show(&self, r: &Renderer, win: HWND, at: (i32, i32)) { unsafe {
        let (w, h) = self.size; GdiFlush(); self.canvas.read(r, std::slice::from_raw_parts_mut(self.px, (w * h * 4) as usize), true);
        let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 }; UpdateLayeredWindow(win, null_mut(), &POINT { x: at.0, y: at.1 }, &SIZE { cx: w, cy: h }, self.dc, &POINT { x: 0, y: 0 }, 0, &b, ULW_ALPHA);
    } }
    fn free(self, r: &Renderer) { unsafe { SelectObject(self.dc, self.old); DeleteObject(self.bmp); DeleteDC(self.dc); } self.canvas.free(r); }
}

fn cursor() -> (i32, i32) { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); } (p.x, p.y) }
/// 窓のある画面の、使える範囲
fn desk(win: HWND) -> RECT { unsafe { let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &mut i); i.rcWork } }
fn scale(win: HWND) -> f32 { unsafe { GetDpiForWindow(win) }.max(96) as f32 / 96. }
/// 最小化しているか、別の仮想デスクトップにある
fn hidden(win: HWND) -> bool { unsafe { let mut c = 0u32; DwmGetWindowAttribute(win, DWMWA_CLOAKED as u32, &mut c as *mut u32 as _, 4); IsIconic(win) != 0 || c != 0 } }
fn special(vk: u32) -> Option<Keysym> { Some(match vk as u16 { VK_ESCAPE => Keysym::Escape, VK_RETURN => Keysym::Return, VK_DELETE => Keysym::Delete, VK_BACK => Keysym::BackSpace, VK_LEFT => Keysym::Left, VK_RIGHT => Keysym::Right, VK_UP => Keysym::Up, VK_DOWN => Keysym::Down, _ => return None }) }

pub fn run(opts: Opts) {
    let g = gl(); let r = g.renderer(); let mut stage = Stage::new(opts);
    let win = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, class(), w!("cozy-room"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, 64, 64, null_mut(), null_mut(), GetModuleHandleW(null()), null()) };
    // 画面に収まる大きさで、右下寄りに出す
    let d = desk(win); let mut k = scale(win); stage.set_height((stage.size.1 as f32).min((d.bottom - d.top) as f32 / k * 0.92)); stage.begin(r);
    stage.fit(); let px = |s: &Stage, k: f32| ((s.size.0 as f32 * k).round().max(1.) as i32, (s.size.1 as f32 * k).round().max(1.) as i32);
    let (w, h) = px(&stage, k); let mut at = (d.left + (d.right - d.left - w) * 3 / 4, d.top + (d.bottom - d.top - h) / 2); let mut sheet: Option<Sheet> = None; let mut grab: Option<(i32, i32)> = None; let (mut shown, mut inside) = (false, false);
    while stage.running() {
        let away = shown && hidden(win); let wait = if away { Duration::from_millis(500) } else { stage.step().saturating_sub(stage.last.elapsed()) };
        unsafe {
            MsgWaitForMultipleObjectsEx(0, null(), wait.as_micros().div_ceil(1000) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m: MSG = std::mem::zeroed(); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_QUIT { stage.exit = true; } TranslateMessage(&m); DispatchMessageW(&m); }
        }
        for e in EVENTS.take() { unsafe { match e {
            Ev::Down(p) => { SetCapture(win); stage.down(p / k) } Ev::Up(p) => { stage.up(p / k); if grab.is_none() { ReleaseCapture(); } }
            Ev::Move(p) => { if !inside { inside = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: win, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } if let Some(g) = grab { let c = cursor(); at = (c.0 - g.0, c.1 - g.1); SetWindowPos(win, null_mut(), at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } else { stage.moved(p / k) } }
            Ev::Leave => { inside = false; stage.scene.mouse = None; } Ev::Grab => { let c = cursor(); grab = Some((c.0 - at.0, c.1 - at.1)); SetCapture(win); } Ev::Drop => if grab.take().is_some() { ReleaseCapture(); },
            Ev::Middle => if stage.scene.edit.is_none() { stage.exit = true; }, Ev::Wheel(n) => if let Some(p) = stage.scene.mouse { stage.wheel(p, n) },
            Ev::Key(vk, held) => if let Some(s) = special(vk) && (!held || stage.scene.edit.is_some()) { stage.key(s, None) },
            Ev::Char(c) => if let Some(ch) = char::from_u32(c & !HELD).filter(|c| !c.is_control()) && (c & HELD == 0 || stage.scene.edit.is_some()) { stage.key(Keysym::from_char(ch), Some(&ch.to_string())) },
            Ev::Dpi => { k = scale(win); stage.resized = true; } Ev::Close => stage.exit = true,
        } } }
        if away { stage.last = std::time::Instant::now(); continue } let Some(dt) = stage.due() else { continue }; let was = px(&stage, k); stage.fit(); let size = px(&stage, k); stage.resized = false; stage.region = false;
        if shown && was != size { // 編集画面を開いたりしてはみ出すときは、画面の中へ寄せる
            let d = desk(win); at.0 = at.0.min(d.right - size.0).max(d.left); at.1 = at.1.min(d.bottom - size.1).max(d.top);
        }
        let r = stage.renderer.as_ref().unwrap(); if sheet.as_ref().is_none_or(|s| s.size != size) { if let Some(s) = sheet.take() { s.free(r); } sheet = Sheet::new(r, size.0, size.1); } let Some(s) = &sheet else { continue };
        s.canvas.bind(r); stage.paint(dt, k); s.show(stage.renderer.as_ref().unwrap(), win, at);
        if !shown { shown = true; unsafe { ShowWindow(win, SW_SHOW); SetForegroundWindow(win); } }
    }
    unsafe { ShowWindow(win, SW_HIDE); } stage.end(); if let (Some(s), Some(r)) = (sheet, &stage.renderer) { s.free(r); } let _ = g.dc;
}
