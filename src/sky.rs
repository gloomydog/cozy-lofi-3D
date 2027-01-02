//! 時刻から、日差し・ランプ・空・キャラの明るさを決める
use glam::{Vec3, vec3};

#[derive(Clone, Copy)]
pub struct Light { pub day: Vec3, pub lamp: f32, pub top: Vec3, pub bot: Vec3, pub night: f32, pub body: Vec3 }
const fn k(h: f32, day: [f32; 3], lamp: f32, top: [f32; 3], bot: [f32; 3], night: f32, body: [f32; 3]) -> (f32, Light) {
    (h, Light { day: v2(day), lamp, top: v2(top), bot: v2(bot), night, body: v2(body) })
}
const fn v2(a: [f32; 3]) -> Vec3 { vec3(a[0], a[1], a[2]) }
static KEYS: [(f32, Light); 8] = [
    k(0., [0.15, 0.20, 0.36], 1.7, [0.05, 0.07, 0.18], [0.16, 0.20, 0.36], 1., [0.72, 0.66, 0.70]),
    k(5., [0.15, 0.20, 0.36], 1.7, [0.05, 0.07, 0.18], [0.16, 0.20, 0.36], 1., [0.72, 0.66, 0.70]),
    k(6.5, [0.62, 0.52, 0.52], 0.7, [0.45, 0.55, 0.78], [0.98, 0.76, 0.62], 0.1, [0.93, 0.86, 0.84]),
    k(8.5, [1., 1., 1.], 0.12, [0.42, 0.68, 0.90], [0.86, 0.94, 0.95], 0., [1., 0.99, 0.97]),
    k(15., [1., 1., 1.], 0.12, [0.42, 0.68, 0.90], [0.86, 0.94, 0.95], 0., [1., 0.99, 0.97]),
    k(17., [0.95, 0.62, 0.36], 0.85, [0.46, 0.42, 0.66], [1., 0.66, 0.40], 0., [1., 0.87, 0.76]),
    k(19., [0.15, 0.20, 0.36], 1.7, [0.05, 0.07, 0.18], [0.16, 0.20, 0.36], 1., [0.72, 0.66, 0.70]),
    k(24., [0.15, 0.20, 0.36], 1.7, [0.05, 0.07, 0.18], [0.16, 0.20, 0.36], 1., [0.72, 0.66, 0.70]),
];

pub fn light(hour: f32) -> Light {
    let h = hour.rem_euclid(24.); let i = KEYS.iter().rposition(|k| k.0 <= h).unwrap_or(0).min(KEYS.len() - 2);
    let ((h0, a), (h1, b)) = (KEYS[i], KEYS[i + 1]); let t = (h - h0) / (h1 - h0); let t = t * t * (3. - 2. * t); let f = |x: f32, y: f32| x + (y - x) * t;
    Light { day: a.day.lerp(b.day, t), lamp: f(a.lamp, b.lamp), top: a.top.lerp(b.top, t), bot: a.bot.lerp(b.bot, t), night: f(a.night, b.night), body: a.body.lerp(b.body, t) }
}

/// 今の時刻 (0〜24、端末の時間帯)
#[cfg(unix)]
pub fn now() -> f32 {
    #[repr(C)] struct Tm { sec: i32, min: i32, hour: i32, rest: [i32; 6], off: std::ffi::c_long, zone: *const u8 }
    unsafe extern "C" { fn time(t: *mut i64) -> i64; fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm; }
    let mut tm = Tm { sec: 0, min: 0, hour: 12, rest: [0; 6], off: 0, zone: std::ptr::null() };
    unsafe { let t = time(std::ptr::null_mut()); localtime_r(&t, &mut tm); }
    let _ = (tm.rest, tm.off, tm.zone);
    tm.hour as f32 + tm.min as f32 / 60. + tm.sec as f32 / 3600.
}
#[cfg(windows)]
pub fn now() -> f32 { let mut t = unsafe { std::mem::zeroed() }; unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); } t.wHour as f32 + t.wMinute as f32 / 60. + t.wSecond as f32 / 3600. }
