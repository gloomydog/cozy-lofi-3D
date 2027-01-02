//! ローファイ風の BGM。音源ファイルを持たず、その場で合成する。鳴らしている間だけスレッドと ALSA を使う
use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}};

const SR: u32 = 32000;
/// 和音の弾き方: 拍で押さえる / 1音ずつ散らす / ゆっくり重ねる / 箏のように掻き上げる / 3拍子 / ボサノバ
#[derive(Clone, Copy, PartialEq)]
enum Hand { Comp, Arp, Pad, Koto, Waltz, Bossa }
impl Hand { /** 1小節の長さ (16分音符の数) */ fn bar(self) -> u64 { if self == Hand::Waltz { 12 } else { 16 } } }
/// 曲調。chords は8小節分の (左手の低音, 右手の4音)
pub struct Track {
    pub name: &'static str, bpm: f32, chords: [(u8, [u8; 4]); 8], scale: [u8; 8], hand: Hand, swing: f32,
    /** 和音の音量と減り方 */ chord: [f32; 2], /** 旋律の音量、減り方、出やすさ */ mel: [f32; 3], /** 音の立ち上がりの速さ */ attack: f32, /** 音色: 濁り、2倍音、7倍音 */ tone: [f32; 3],
    /** 低音の音量と減り方 */ bass: [f32; 2], drums: f32, /** 音のこもり具合 (小さいほどこもる) */ soft: f32, /** 1秒あたりの針音や雨粒 */ pops: f32, rain: f32, gain: f32,
}
pub static TRACKS: [Track; 7] = [
    // Fmaj7 Em7 Dm7 Cmaj7 / Fmaj7 Em7 Am7 Gm7
    Track { name: "Lofi Beats", bpm: 74., chords: [(41, [57, 60, 64, 67]), (40, [55, 59, 62, 67]), (38, [57, 60, 65, 69]), (36, [55, 59, 64, 67]), (41, [57, 60, 64, 69]), (40, [55, 59, 64, 66]), (45, [55, 60, 64, 71]), (43, [58, 62, 65, 69])], scale: [67, 69, 72, 74, 76, 79, 81, 84],
        hand: Hand::Comp, swing: 0.16, chord: [0.085, 1.1], mel: [0.075, 2., 0.22], attack: 160., tone: [0.10, 0.22, 0.05], bass: [0.20, 2.2], drums: 1., soft: 0.42, pops: 5., rain: 0., gain: 1. },
    // Am9 Fmaj7 Dm9 Em7 / Am9 Fmaj7 Bm7b5 Em7
    Track { name: "Rainy Night", bpm: 60., chords: [(45, [55, 59, 60, 64]), (41, [57, 60, 64, 67]), (38, [57, 60, 64, 65]), (40, [55, 59, 62, 67]), (45, [55, 60, 64, 71]), (41, [55, 57, 60, 64]), (35, [57, 62, 65, 69]), (40, [55, 59, 62, 64])], scale: [64, 67, 69, 72, 74, 76, 79, 81],
        hand: Hand::Comp, swing: 0.10, chord: [0.080, 0.8], mel: [0.070, 1.4, 0.16], attack: 90., tone: [0.06, 0.16, 0.02], bass: [0.17, 1.5], drums: 0.45, soft: 0.34, pops: 26., rain: 1., gain: 1.1 },
    // C G/B Am7 F / C/E Fmaj7 Dm7 Gsus4
    Track { name: "Morning Piano", bpm: 82., chords: [(48, [60, 64, 67, 71]), (47, [59, 62, 67, 74]), (45, [60, 64, 67, 72]), (41, [60, 65, 69, 72]), (40, [60, 64, 67, 72]), (41, [60, 64, 69, 72]), (38, [60, 65, 69, 74]), (43, [60, 62, 67, 74])], scale: [72, 74, 76, 79, 81, 84, 86, 88],
        hand: Hand::Arp, swing: 0.04, chord: [0.095, 1.5], mel: [0.085, 1.7, 0.24], attack: 260., tone: [0.22, 0.34, 0.07], bass: [0.15, 1.1], drums: 0., soft: 0.62, pops: 1., rain: 0., gain: 1.15 },
    // Fmaj9 Cmaj9 Am9 G6
    Track { name: "Sleepy Ambient", bpm: 48., chords: [(41, [60, 64, 67, 69]), (36, [59, 62, 64, 67]), (45, [59, 60, 64, 67]), (43, [59, 62, 64, 69]), (41, [57, 60, 64, 67]), (40, [59, 62, 67, 71]), (38, [57, 60, 64, 65]), (43, [57, 59, 62, 67])], scale: [67, 69, 72, 74, 76, 79, 81, 84],
        hand: Hand::Pad, swing: 0., chord: [0.105, 0.34], mel: [0.050, 0.7, 0.10], attack: 0.9, tone: [0.04, 0.12, 0.], bass: [0.13, 0.35], drums: 0., soft: 0.26, pops: 0., rain: 0.18, gain: 1.2 },
    // 都節の音階 (レ ミ♭ ソ ラ シ♭): Dsus4 Gm9 E♭maj7 Dsus4♭9 / B♭maj7 Gm7 E♭maj7 A7sus4
    Track { name: "Tatami Breeze", bpm: 66., chords: [(38, [57, 62, 67, 69]), (43, [58, 62, 67, 69]), (39, [58, 62, 67, 70]), (38, [57, 62, 63, 67]), (46, [58, 62, 65, 69]), (43, [55, 62, 67, 70]), (39, [55, 58, 62, 67]), (45, [57, 62, 64, 67])], scale: [69, 70, 74, 75, 79, 81, 82, 86],
        hand: Hand::Koto, swing: 0.03, chord: [0.100, 1.5], mel: [0.080, 1.5, 0.20], attack: 420., tone: [0.30, 0.42, 0.10], bass: [0.15, 0.9], drums: 0.35, soft: 0.56, pops: 2., rain: 0.22, gain: 1.1 },
    // Fmaj7 Dm7 Gm9 C13 / Am7 D9 Gm9 C7
    Track { name: "Afternoon Tea", bpm: 92., chords: [(41, [57, 60, 64, 69]), (38, [57, 60, 65, 69]), (43, [58, 62, 65, 69]), (36, [58, 62, 64, 69]), (45, [55, 60, 64, 67]), (38, [54, 60, 64, 69]), (43, [58, 62, 65, 69]), (36, [58, 60, 64, 67])], scale: [69, 72, 74, 77, 79, 81, 84, 86],
        hand: Hand::Waltz, swing: 0.08, chord: [0.070, 2.2], mel: [0.085, 1.5, 0.30], attack: 240., tone: [0.16, 0.30, 0.09], bass: [0.19, 1.6], drums: 0.40, soft: 0.52, pops: 7., rain: 0., gain: 1.1 },
    // Dm9 G13 Cmaj9 A7♭9 / Dm9 Fm6 Em7 A7
    Track { name: "Corner Cafe", bpm: 80., chords: [(38, [57, 60, 64, 65]), (43, [53, 59, 64, 69]), (36, [55, 59, 62, 64]), (45, [55, 61, 64, 70]), (38, [57, 60, 64, 65]), (41, [56, 60, 62, 67]), (40, [55, 59, 62, 67]), (45, [55, 61, 64, 69])], scale: [67, 69, 72, 74, 76, 79, 81, 84],
        hand: Hand::Bossa, swing: 0.06, chord: [0.075, 2.1], mel: [0.070, 1.8, 0.20], attack: 200., tone: [0.08, 0.24, 0.04], bass: [0.20, 1.8], drums: 0.6, soft: 0.44, pops: 5., rain: 0., gain: 1.05 },
];

#[derive(Clone, Copy, Default)]
struct Voice { f: f32, t: f32, /** 立ち上がりの速さ */ a: f32, /** 音量と、3つの倍音の残り具合。1標本ごとに k を掛けて減らす */ e: [f32; 4], k: [f32; 4] }
impl Voice { fn new(f: f32, t: f32, a: f32, gain: f32, decay: f32) -> Self { Voice { f, t, a, e: [gain, 1., 1., 1.], k: [decay, 2., 2.5, 14.].map(|d| (-d / SR as f32).exp()) } } /** 極端に小さい数は計算が桁違いに遅いので、0 に切り捨てる */ fn fade(&mut self) { for i in 0..4 { let e = self.e[i] * self.k[i]; self.e[i] = if e < 1e-6 { 0. } else { e }; } } }
pub struct Synth { tr: &'static Track, voices: [Voice; 16], next: usize, bass: Voice, n: u64, step: u64, kick: f32, /** [キックの押さえ, キック, 音程の下がり, スネア, ハット] の残り */ drum: [f32; 5], fall: [f32; 5], snare: f32, rng: u32, lp: [f32; 2], hiss: f32, pop: f32, mel: i32 }
fn hz(m: f32) -> f32 { 440. * 2f32.powf((m - 69.) / 12.) }
/// 速い正弦波 (位相は回転数)
fn sin1(x: f32) -> f32 { let x = x - x.floor() - 0.5; let y = x * (8. - 16. * x.abs()); -y * (0.775 + 0.225 * y.abs()) }

impl Synth {
    pub fn new(track: usize, seed: u32) -> Self { Synth { tr: &TRACKS[track % TRACKS.len()], voices: [Voice::default(); 16], next: 0, bass: Voice::default(), n: 0, step: 0, kick: 9., drum: [0.; 5], fall: [9., 13., 30., 20., 75.].map(|d: f32| (-d / SR as f32).exp()), snare: 9., rng: seed | 1, lp: [0.; 2], hiss: 0., pop: 0., mel: 3 } }
    fn rnd(&mut self) -> f32 { self.rng ^= self.rng << 13; self.rng ^= self.rng >> 17; self.rng ^= self.rng << 5; (self.rng >> 8) as f32 / (1 << 24) as f32 }
    fn note(&mut self, m: f32, attack: f32, gain: f32, decay: f32, late: f32) { self.voices[self.next] = Voice::new(hz(m), -late, attack, gain, decay); self.next = (self.next + 1) % 16; }
    /// 16分音符ごとの譜面
    fn seq(&mut self) {
        let tr = self.tr; let s = self.step; self.step += 1; let len = tr.hand.bar(); let (k, bar) = ((s % len) as usize, (s / len) as usize); let (root, ch) = tr.chords[bar % 8]; let part = bar / 8 % 4; // 8小節ごとに楽器を出し入れする
        let [vol, decay] = tr.chord;
        match tr.hand {
            Hand::Comp => if k == 0 || (k == 10 && self.rnd() < 0.6) { for (i, m) in ch.into_iter().enumerate() { let g = vol * (0.8 + 0.3 * self.rnd()) * if k == 0 { 1. } else { 0.6 }; self.note(m as f32, tr.attack, g, decay, i as f32 * 0.018); } },
            Hand::Arp => if k % 2 == 0 && (k % 8 == 0 || self.rnd() < if part == 0 { 0.55 } else { 0.85 }) { let g = vol * (0.65 + 0.3 * self.rnd()) * if k == 0 { 1.2 } else { 1. }; let late = 0.012 * self.rnd(); self.note(ch[[0, 2, 1, 3, 2, 1, 3, 2][k / 2]] as f32, tr.attack, g, decay, late); },
            Hand::Pad => if k == 0 { for (i, m) in ch.into_iter().enumerate() { let g = vol * (0.8 + 0.3 * self.rnd()); self.note(m as f32, tr.attack, g, decay, i as f32 * 0.35); } },
            // 小節の頭で掻き上げ、あとは間をあけて1音ずつ。8小節の終わりは、高い音から流し爪で降りる
            Hand::Koto => if k == 0 { for (i, m) in ch.into_iter().enumerate() { let g = vol * (0.75 + 0.3 * self.rnd()); self.note(m as f32, tr.attack, g, decay, i as f32 * 0.085); } }
                else if k == 12 && bar % 8 == 7 { for i in 0..8 { self.note(tr.scale[7 - i] as f32, tr.attack, vol * (0.35 + 0.04 * i as f32), decay * 1.4, i as f32 * 0.075); } }
                else if matches!(k, 6 | 8 | 10 | 14) && self.rnd() < 0.5 { let m = ch[(self.rnd() * 4.) as usize % 4] as f32 + if self.rnd() < 0.4 { 12. } else { 0. }; let g = vol * (0.55 + 0.3 * self.rnd()); self.note(m, tr.attack, g, decay, 0.); },
            Hand::Waltz => if matches!(k, 4 | 8) { for (i, m) in ch.into_iter().enumerate() { let g = vol * (0.75 + 0.3 * self.rnd()) * if k == 4 { 1. } else { 0.8 }; self.note(m as f32, tr.attack, g, decay, i as f32 * 0.012); } },
            Hand::Bossa => if if bar % 2 == 0 { matches!(k, 0 | 6 | 12) } else { matches!(k, 4 | 10) } { for (i, m) in ch.into_iter().enumerate() { let g = vol * (0.75 + 0.3 * self.rnd()); self.note(m as f32, tr.attack, g, decay, i as f32 * 0.010); } },
        }
        if tr.drums > 0. && (part > 0 || bar >= 32) {
            let (kick, snare): (&[usize], &[usize]) = match tr.hand { Hand::Koto => (&[0, 10], &[]), Hand::Waltz => (&[0], &[8]), Hand::Bossa => (&[0, 6, 8, 14], if bar % 2 == 0 { &[4, 10] } else { &[2, 8, 14] }), _ => (&[0, 7, 10], &[4, 12]) };
            if kick.contains(&k) { self.kick = 0.; self.drum[..3].fill(1.); }
            if snare.contains(&k) { self.snare = 0.; self.drum[3] = if tr.hand == Hand::Bossa { 0.6 } else { 1. }; }
            if k % 2 == 0 { if self.rnd() > 0.12 { self.drum[4] = 1.; } }
        }
        if match tr.hand { Hand::Comp => matches!(k, 0 | 6 | 10), Hand::Arp => k % 8 == 0, Hand::Pad | Hand::Koto | Hand::Waltz => k == 0, Hand::Bossa => matches!(k, 0 | 6 | 8 | 14) } { self.bass = Voice::new(hz(root as f32 + if k == 6 || (k == 8 && tr.hand == Hand::Bossa) { 7. } else { 0. }), 0., if tr.hand == Hand::Pad { 2. } else { 90. }, tr.bass[0], tr.bass[1]); }
        if part != 0 && k % 2 == 0 && self.rnd() < tr.mel[2] * if part == 3 { 0.34 / 0.22 } else { 1. } { let j = (self.rnd() * 5.) as i32 - 2; self.mel = (self.mel + j).clamp(0, 7); let m = tr.scale[self.mel as usize] as f32; self.note(m, tr.attack.max(12.), tr.mel[0], tr.mel[1], 0.012); }
    }
    pub fn sample(&mut self) -> f32 {
        // 裏拍を少し遅らせて揺らす
        let tr = self.tr; let six = 60. / tr.bpm / 4. * SR as f32; let at = (self.step as f32 + if self.step % 2 == 1 { tr.swing } else { 0. }) as f64 * six as f64;
        if self.n as f64 >= at { self.seq(); }
        let time = (self.n % (SR as u64 * 1000)) as f32 / SR as f32; self.n += 1; let dt = 1. / SR as f32;
        let wow = 1. + 0.0016 * sin1(time * 0.55) + 0.0005 * sin1(time * 5.1); // テープの回転むら
        let mut x = 0.;
        for v in &mut self.voices {
            if v.e[0] == 0. { continue }
            v.t += dt * wow; if v.t < 0. { continue }
            v.fade(); if v.e[0] < 1e-4 { v.e[0] = 0.; continue }
            let [e, a, b, c] = v.e; let e = e * (v.t * v.a).min(1.);
            let p = v.t * v.f; x += e * (sin1(p + tr.tone[0] * sin1(p) * a) + tr.tone[1] * sin1(p * 2.) * b + tr.tone[2] * if c > 1e-3 { sin1(p * 7.) * c } else { 0. });
        }
        x *= 1. + 0.10 * sin1(time * 4.2);
        let dr = self.drum; for i in 0..5 { self.drum[i] = if dr[i] < 1e-6 { 0. } else { dr[i] * self.fall[i] }; }
        let duck = 1. - 0.35 * dr[0]; x *= duck; // キックで少し引っ込む
        let b = &mut self.bass; b.t += dt; b.fade(); x += duck * b.e[0] * (b.t * b.a).min(1.) * (sin1(b.t * b.f) + 0.25 * sin1(b.t * b.f * 2.));
        let noise = self.rnd() * 2. - 1.; let k = self.kick;
        if tr.drums > 0. { x += tr.drums * (0.42 * sin1(k * 48. + 2.2 * (1. - dr[2])) * dr[1] + 0.12 * (noise * 0.8 + sin1(self.snare * 185.)) * dr[3] + 0.035 * noise * dr[4]); }
        self.kick += dt; self.snare += dt;
        // こもった音にして、レコードの針音や雨音を足す
        self.lp[0] += tr.soft * (x - self.lp[0]); self.lp[1] += tr.soft * (self.lp[0] - self.lp[1]);
        if self.rnd() < tr.pops * dt { self.pop = 0.06 * self.rnd(); } self.pop = if self.pop < 1e-6 { 0. } else { self.pop * 0.90 }; self.hiss += 0.25 * (noise - self.hiss);
        let rain = if tr.rain > 0. { tr.rain * (0.9 + 0.3 * sin1(time * 0.07)) * (0.050 * self.hiss + 0.010 * (noise - self.hiss)) } else { 0. };
        tr.gain * (0.85 * self.lp[1] + rain + self.pop * noise + 0.0045 * self.hiss) * (time * 0.5 + (self.n / (SR as u64 * 1000)) as f32).min(1.)
    }
}

/// 曲の切り替えと停止。どちらも音を絞ってから行う
struct Deck { synth: Synth, track: usize, fade: f32, seed: u32 }
impl Deck {
    fn new(track: usize, seed: u32) -> Self { Deck { synth: Synth::new(track, seed), track, fade: 1., seed } }
    /// 次の1標本。want は鳴らしたい曲で、None なら止める。止まり終えたら None
    fn next(&mut self, want: Option<usize>) -> Option<f32> {
        if want == Some(self.track) { self.fade = (self.fade + 1. / 8000.).min(1.); }
        else { self.fade -= 1. / 8000.; if self.fade <= 0. { let t = want?; self.seed = self.seed.wrapping_mul(0x9e3779b1) | 1; *self = Deck::new(t, self.seed); } }
        Some(self.synth.sample() * self.fade)
    }
}

pub struct Music { on: Arc<AtomicBool>, track: Arc<AtomicUsize>, thread: Option<std::thread::JoinHandle<()>> }
impl Music {
    pub fn start(track: usize, volume: f32) -> Self {
        let mut m = Music { on: Arc::new(AtomicBool::new(true)), track: Arc::new(AtomicUsize::new(track)), thread: None }; let (on, track) = (m.on.clone(), m.track.clone());
        m.thread = std::thread::Builder::new().stack_size(256 << 10).spawn(move || if let Err(e) = play(&on, &track, volume) { eprintln!("could not play music: {e}"); }).ok(); m
    }
    /// 音の機器が使えず、止まってしまったか
    pub fn ended(&self) -> bool { self.thread.as_ref().is_none_or(|t| t.is_finished()) }
    pub fn set(&self, track: usize) { self.track.store(track, Relaxed); }
}
impl Drop for Music { fn drop(&mut self) { self.on.store(false, Relaxed); } }

/// 続けて鳴らす標本を buf に詰める。止まり終えたら false
fn fill(deck: &mut Deck, on: &AtomicBool, track: &AtomicUsize, volume: f32, buf: &mut [i16]) -> bool {
    let want = on.load(Relaxed).then(|| track.load(Relaxed)); let mut live = true;
    for b in buf { let x = deck.next(want); live = x.is_some(); *b = ((x.unwrap_or(0.) * volume).tanh() * 32000.) as i16; } live
}
fn deck(track: &AtomicUsize) -> Deck { Deck::new(track.load(Relaxed), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1)) }
#[cfg(not(windows))]
fn play(on: &AtomicBool, track: &AtomicUsize, volume: f32) -> Result<(), alsa::Error> {
    use alsa::{Direction, ValueOr, pcm::{Access, Format, HwParams, PCM}};
    let pcm = PCM::new("default", Direction::Playback, false)?;
    { let h = HwParams::any(&pcm)?; h.set_channels(1)?; h.set_rate(SR, ValueOr::Nearest)?; h.set_format(Format::s16())?; h.set_access(Access::RWInterleaved)?; h.set_period_size_near(2048, ValueOr::Nearest)?; h.set_buffer_size_near(8192)?; pcm.hw_params(&h)?; }
    let io = pcm.io_i16()?; let (mut deck, mut buf, mut live) = (deck(track), [0i16; 1024], true);
    while live { live = fill(&mut deck, on, track, volume, &mut buf); let mut o = 0; while o < buf.len() { match io.writei(&buf[o..]) { Ok(n) => o += n, Err(e) => pcm.try_recover(e, true)? } } }
    pcm.drain()
}
/// waveOut で鳴らす。標本の速さは Windows が機器に合わせて変える
#[cfg(windows)]
fn play(on: &AtomicBool, track: &AtomicUsize, volume: f32) -> Result<(), String> {
    use windows_sys::Win32::{Foundation::CloseHandle, Media::Audio::*, System::Threading::{CreateEventW, WaitForSingleObject}};
    const N: usize = 1024; const HDR: u32 = size_of::<WAVEHDR>() as u32;
    unsafe {
        let ev = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()); let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: SR, nAvgBytesPerSec: SR * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 }; let mut out: HWAVEOUT = std::ptr::null_mut();
        let e = waveOutOpen(&mut out, WAVE_MAPPER, &f, ev as usize, 0, CALLBACK_EVENT); if e != 0 { CloseHandle(ev); return Err(format!("waveOutOpen {e}")) }
        let mut deck = deck(track); let mut bufs = vec![[0i16; N]; 5]; let mut hs: Vec<WAVEHDR> = bufs.iter_mut().map(|b| { let mut h: WAVEHDR = std::mem::zeroed(); h.lpData = b.as_mut_ptr() as _; h.dwBufferLength = (N * 2) as u32; h }).collect();
        let p = hs.as_mut_ptr(); let done = |i: usize| (&raw const (*p.add(i)).dwFlags).read_unaligned() & WHDR_DONE != 0; // 鳴り終えた印は Windows が書くので、参照を作らずに読む
        for i in 0..bufs.len() { waveOutPrepareHeader(out, p.add(i), HDR); } let (mut live, mut err, mut sent) = (true, 0, 0);
        while live && err == 0 {
            for (i, b) in bufs.iter_mut().enumerate() { if live && err == 0 && (sent < 5 || done(i)) { live = fill(&mut deck, on, track, volume, b); sent += 1; err = waveOutWrite(out, p.add(i), HDR); } }
            if live { WaitForSingleObject(ev, 100); }
        }
        for _ in 0..50 { if err != 0 || (0..bufs.len().min(sent)).all(done) { break } WaitForSingleObject(ev, 20); } // 鳴り終えるまで
        waveOutReset(out); for i in 0..bufs.len() { waveOutUnprepareHeader(out, p.add(i), HDR); } waveOutClose(out); CloseHandle(ev); if err != 0 { Err(format!("waveOutWrite {err}")) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plays(track: usize) {
        let mut s = Synth::new(track, 5);
        for block in 0..12 { let (mut peak, mut sum) = (0f32, 0f32); let n = SR * 10; for _ in 0..n { let x = s.sample(); assert!(x.is_finite()); peak = peak.max(x.abs()); sum += x * x; } let rms = (sum / n as f32).sqrt(); println!("{} {block}: 最大 {peak:.2} 実効値 {rms:.3}", TRACKS[track].name); assert!(peak < 1. && rms > 0.01); }
    }
    #[test] fn lofi_keeps_playing() { plays(0); }
    #[test] fn rain_keeps_playing() { plays(1); }
    #[test] fn piano_keeps_playing() { plays(2); }
    #[test] fn ambient_keeps_playing() { plays(3); }
    #[test] fn koto_keeps_playing() { plays(4); }
    #[test] fn waltz_keeps_playing() { plays(5); }
    #[test] fn bossa_keeps_playing() { plays(6); }
    /// 切り替えても音が跳ばず、止めると終わる
    #[test]
    fn switches_and_stops() {
        let mut d = Deck::new(0, 5); let (mut last, mut turns) = (0f32, 0);
        for i in 0..SR as usize * 3 * TRACKS.len() {
            let (was, t) = (d.track, i / (SR as usize * 3)); let x = d.next(Some(t)).unwrap(); if d.track != t { assert!(i % (SR as usize * 3) < 8002, "切り替えが遅い"); }
            if d.track != was { turns += 1; assert!(last.abs() < 1e-3 && x.abs() < 1e-3, "{last} → {x}"); } last = x;
        }
        assert_eq!((turns, d.track), (TRACKS.len() - 1, TRACKS.len() - 1)); assert!((0..8002).any(|_| d.next(None).is_none()));
    }
}
