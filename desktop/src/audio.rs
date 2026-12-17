//! Procedural sound: every effect and the music are synthesized at startup or live,
//! so the game ships without audio files. The output device is opened at runtime
//! (ALSA through dlopen on Linux, WinMM on Windows); without one the game stays silent.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Mutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::thread;

const RATE: u32 = 44100;
const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub enum Sfx {
    Click,
    March,
    Victory,
    Fall,
    Alarm,
    Build,
    Coin,
    Defeat,
    Cannon,
    Discovery,
}

pub static MUSIC: AtomicBool = AtomicBool::new(true);
pub static EFFECTS: AtomicBool = AtomicBool::new(true);
static INTENSITY: AtomicU32 = AtomicU32::new(0);
static OUT: OnceLock<Mutex<mpsc::Sender<Sfx>>> = OnceLock::new();

pub fn play(s: Sfx) {
    if EFFECTS.load(Relaxed) {
        if let Some(tx) = OUT.get() {
            let _ = tx.lock().map(|t| t.send(s));
        }
    }
}
/// 0 = calm, 1 = heavy fighting; the music adds war drums as it rises.
pub fn intensity(v: f32) {
    INTENSITY.store(v.clamp(0., 1.).to_bits(), Relaxed)
}

fn drain(rx: &mpsc::Receiver<Sfx>, bank: &Bank, mixer: &mut Mixer) {
    while let Ok(s) = rx.try_recv() {
        let clip = bank.get(s);
        if mixer.voices.len() < 16
            && !mixer
                .voices
                .iter()
                .any(|(v, pos)| std::sync::Arc::ptr_eq(v, &clip) && *pos < 2205)
        {
            mixer.voices.push((clip, 0));
        }
    }
}
#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn front_settings(value: i32) -> i32;
    }
    pub fn load() {
        let bits = unsafe { front_settings(-1) };
        MUSIC.store(bits & 1 != 0, Relaxed);
        EFFECTS.store(bits & 2 != 0, Relaxed);
    }
    pub fn save() {
        unsafe {
            front_settings(MUSIC.load(Relaxed) as i32 + 2 * EFFECTS.load(Relaxed) as i32);
        }
    }
    struct Output {
        bank: Bank,
        mixer: Mixer,
        rx: mpsc::Receiver<Sfx>,
        samples: [i16; 4096],
    }
    thread_local! {static AUDIO:std::cell::RefCell<Option<Output>>=const{std::cell::RefCell::new(None)};}
    pub fn start() {
        let (tx, rx) = mpsc::channel();
        let _ = OUT.set(Mutex::new(tx));
        AUDIO.with(|cell| {
            *cell.borrow_mut() = Some(Output {
                bank: Bank::new(),
                mixer: Mixer::new(),
                rx,
                samples: [0; 4096],
            })
        });
    }
    // Web Audio copies each stereo block before asking for another.
    #[no_mangle]
    pub extern "C" fn front_audio() -> *const i16 {
        AUDIO.with(|cell| {
            let mut state = cell.borrow_mut();
            let output = state.as_mut().unwrap();
            drain(&output.rx, &output.bank, &mut output.mixer);
            output.mixer.render(&mut output.samples);
            output.samples.as_ptr()
        })
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::{load, save, start};
#[cfg(not(target_arch = "wasm32"))]
pub fn start() {
    let (tx, rx) = mpsc::channel();
    if OUT.set(Mutex::new(tx)).is_err() {
        return;
    }
    thread::spawn(move || {
        let Some(mut device) = backend::open() else {
            return;
        };
        let bank = Bank::new();
        let mut mixer = Mixer::new();
        let mut buf = vec![0i16; 1024];
        loop {
            drain(&rx, &bank, &mut mixer);
            mixer.render(&mut buf);
            if !device(&buf) {
                return;
            }
        }
    });
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn noise(&mut self) -> f32 {
        self.next() * 2. - 1.
    }
}

fn brass(f: f32, t: f32) -> f32 {
    // Band-limited saw with soft vibrato: reads as a distant horn.
    // Phase vibrato (about ±0.4% in pitch) fading in over the first third of a second.
    let ph = t * TAU * f + 0.13 * (t * TAU * 5.2).sin() * (t * 3.).min(1.);
    (1..=7)
        .map(|n| (ph * n as f32).sin() / n as f32 * (1. - n as f32 * 0.09))
        .sum::<f32>()
        * 0.55
}

struct Bank(Vec<std::sync::Arc<Vec<f32>>>);
impl Bank {
    fn get(&self, s: Sfx) -> std::sync::Arc<Vec<f32>> {
        self.0[s as usize].clone()
    }
    fn new() -> Self {
        let synth = |secs: f32, f: &mut dyn FnMut(f32) -> f32| -> std::sync::Arc<Vec<f32>> {
            let n = (secs * RATE as f32) as usize;
            let mut v: Vec<f32> = (0..n).map(|i| f(i as f32 / RATE as f32)).collect();
            let fade = (RATE as usize / 100).min(n);
            for k in 0..fade {
                v[n - 1 - k] *= k as f32 / fade as f32
            }
            std::sync::Arc::new(v)
        };
        let mut r = Rng(0x9e3779b9);
        let mut lp = 0f32;
        let drum = |t: f32, r: &mut Rng, lp: &mut f32| {
            if t < 0. {
                return 0.;
            }
            let f = 52. + 70. * (-t * 28.).exp();
            *lp += (r.noise() - *lp) * 0.08;
            ((t * TAU * f).sin() * 1.1 + *lp * 2.2) * (-t * 9.).exp()
        };
        let horn = |f: f32, t: f32, len: f32| {
            if t < 0. || t > len {
                return 0.;
            }
            brass(f, t) * (t / 0.06).min(1.) * ((len - t) / 0.12).min(1.)
        };
        let bell = |f: f32, t: f32| {
            if t < 0. {
                return 0.;
            }
            ((t * TAU * f).sin()
                + 0.5 * (t * TAU * f * 2.76).sin()
                + 0.25 * (t * TAU * f * 5.4).sin())
                * (-t * 5.).exp()
        };
        let click = synth(0.05, &mut |t| {
            (t * TAU * 1900.).sin() * (-t * 95.).exp() * 0.32 + r.noise() * (-t * 400.).exp() * 0.12
        });
        let march = synth(1.0, &mut |t| {
            (drum(t, &mut r, &mut lp) + drum(t - 0.19, &mut r, &mut lp) * 0.8) * 0.45
                + horn(146.8, t - 0.12, 0.42) * 0.22
                + horn(220., t - 0.12, 0.42) * 0.16
        });
        let victory = synth(1.9, &mut |t| {
            [293.66, 369.99, 440., 587.33]
                .iter()
                .enumerate()
                .map(|(k, &f)| horn(f, t - k as f32 * 0.13, if k == 3 { 1.3 } else { 0.24 }) * 0.2)
                .sum::<f32>()
                + drum(t - 0.39, &mut r, &mut lp) * 0.3
        });
        let fall = synth(2.8, &mut |t| {
            ((t * TAU * 87.).sin()
                + 0.6 * (t * TAU * 87. * 2.76).sin()
                + 0.3 * (t * TAU * 87. * 5.4).sin())
                * (-t * 1.6).exp()
                * (t / 0.01).min(1.)
                * 0.28
        });
        let alarm = synth(1.0, &mut |t| {
            (horn(196., t, 0.4) + horn(185., t - 0.45, 0.5)) * 0.3
        });
        let build = synth(0.6, &mut |t| {
            [0., 0.17, 0.34]
                .iter()
                .map(|&o| {
                    let t = t - o;
                    if t < 0. {
                        0.
                    } else {
                        ((t * TAU * 410.).sin() * 0.6 + r.noise() * 0.5) * (-t * 38.).exp()
                    }
                })
                .sum::<f32>()
                * 0.35
        });
        let coin = synth(0.9, &mut |t| {
            (bell(1320., t) + bell(1760., t - 0.09)) * 0.16
        });
        let defeat = synth(2.2, &mut |t| {
            [293.66, 277.18, 233.08, 146.83]
                .iter()
                .enumerate()
                .map(|(k, &f)| horn(f, t - k as f32 * 0.3, if k == 3 { 1.1 } else { 0.32 }) * 0.22)
                .sum::<f32>()
        });
        // A ragged broadside: three low booms over a rumble of filtered noise.
        let mut rumble = 0f32;
        let cannon = synth(1.6, &mut |t| {
            rumble += (r.noise() - rumble) * 0.04;
            [0., 0.14, 0.31]
                .iter()
                .enumerate()
                .map(|(k, &o)| {
                    let t = t - o;
                    if t < 0. {
                        0.
                    } else {
                        let f = 46. + 60. * (-t * 22.).exp();
                        ((t * TAU * f).sin() * 0.9 + rumble * 3.2) * (-t * (5. + k as f32)).exp()
                    }
                })
                .sum::<f32>()
                * 0.4
        });
        Bank(vec![
            click,
            march,
            victory,
            fall,
            alarm,
            build,
            coin,
            defeat,
            cannon,
            synth(3., &mut |t| {
                [440., 587.33, 659.25, 880., 1174.66]
                    .iter()
                    .enumerate()
                    .map(|(i, &f)| bell(f, t - i as f32 * 0.15) * 0.095)
                    .sum::<f32>()
            }),
        ])
    }
}

struct Mixer {
    voices: Vec<(std::sync::Arc<Vec<f32>>, usize)>,
    n: u64,
    rng: Rng,
    phase: [[f32; 4]; 2],
    room: Vec<[f32; 2]>,
    volume: f32,
    duck: f32,
    sea: f32,
    plucks: Vec<(f32, f32, f32)>,
    level: f32,
    drum_lp: f32,
}
impl Mixer {
    fn new() -> Self {
        Self {
            voices: vec![],
            n: 0,
            rng: Rng(0x1234567),
            phase: [[0.; 4]; 2],
            room: vec![[0.; 2]; 13231],
            volume: 0.,
            duck: 0.,
            sea: 0.,
            plucks: vec![],
            level: 0.,
            drum_lp: 0.,
        }
    }
    // A lilting 6/8 score. Four sections share a motif but use different
    // bass motion, voicings and rests. Accumulate phase rather than changing
    // pitch against the absolute clock (which caused late-game chirps).
    fn music(&mut self) -> [f32; 2] {
        const PULSE: u64 = RATE as u64 / 3;
        const NOTES: [f32; 14] = [
            110., 130.81, 146.83, 164.81, 174.61, 196., 220., 246.94, 261.63, 293.66, 329.63,
            349.23, 392., 440.,
        ];
        const HARMONY: [[usize; 4]; 6] = [
            [2, 4, 6, 9],
            [1, 5, 8, 10],
            [0, 3, 6, 8],
            [5, 7, 9, 12],
            [4, 6, 8, 11],
            [3, 5, 7, 10],
        ];
        const PARTS: [[usize; 8]; 4] = [
            [0, 0, 1, 3, 4, 1, 2, 0],
            [4, 1, 3, 0, 5, 3, 2, 2],
            [0, 3, 0, 4, 1, 5, 3, 0],
            [2, 4, 1, 1, 3, 5, 0, 0],
        ];
        let pulse = self.n / PULSE;
        let bar = pulse / 6;
        let part = (bar / 8 % 4) as usize;
        let chord = HARMONY[PARTS[part][bar as usize % 8]];
        let beat = (self.n % PULSE) as f32 / PULSE as f32;
        let local = (pulse % 6) as f32 + beat;
        let swell = (local * TAU / 12.).sin().max(0.).sqrt();
        let mut mix = [0.; 2];
        self.level += (f32::from_bits(INTENSITY.load(Relaxed)) - self.level) * 0.000013;
        for side in 0..2 {
            for (v, &note) in chord.iter().enumerate() {
                let freq = NOTES[note] * if v == 0 { 0.5 } else { 1. };
                let phase = &mut self.phase[side][v];
                *phase =
                    (*phase + freq * (if side == 0 { 0.999 } else { 1.001 }) / RATE as f32).fract();
                let p = *phase * TAU;
                let bow = p.sin() + 0.26 * (2. * p).sin() + 0.11 * (3. * p).sin();
                mix[side] += bow * swell * if v == 0 { 0.065 } else { 0.028 };
            }
        }
        if self.n % PULSE == 0 {
            let k = (pulse % 6) as usize;
            let melody = [
                [1, 2, 3, 2, 1, 2],
                [3, 2, 1, 3, 2, 1],
                [1, 3, 2, 1, 2, 3],
                [2, 1, 2, 3, 2, 1],
            ][part];
            if k == 0 || (bar % 8 != 7 && self.rng.next() < 0.38 + 0.32 * self.level) {
                let f = NOTES[chord[melody[k]]] * if part == 1 || k == 3 { 2. } else { 1. };
                self.plucks.push((f, 0., self.rng.next() * 0.7 - 0.35));
            }
        }
        for (f, t, pan) in &mut self.plucks {
            let p = *f * TAU * *t;
            let env = (-3.6 * *t).exp() * (*t * 180.).min(1.);
            let harp =
                0.13 * env * (p.sin() + env * (0.33 * (2.003 * p).sin() + 0.15 * (3.01 * p).sin()));
            mix[0] += harp * (0.5 - *pan);
            mix[1] += harp * (0.5 + *pan);
            *t += 1. / RATE as f32;
        }
        self.plucks.retain(|p| p.1 < 2.);
        let noise = self.rng.noise();
        self.sea += (noise - self.sea) * 0.009;
        self.drum_lp += (noise - self.drum_lp) * 0.09;
        let t = beat / 3.;
        let drum = (TAU * (54. * t + 1.9 * (1. - (-33. * t).exp()))).sin() * (-13. * t).exp();
        let accent = [1., 0., 0.16, 0.64, 0., 0.3][pulse as usize % 6];
        let rhythm = accent * (drum * 0.19 + self.drum_lp * 0.32 * (-27. * t).exp());
        let wind = self.sea
            * 0.1
            * (1. + ((self.n % (RATE as u64 * 14)) as f32 * TAU / (RATE * 14) as f32).sin());
        mix.map(|v| v + wind + self.level * rhythm)
    }
    fn render(&mut self, out: &mut [i16]) {
        let music = MUSIC.load(Relaxed) as u8 as f32;
        for frame in out.chunks_exact_mut(2) {
            self.volume += (music - self.volume) * 0.00025;
            let busy = !self.voices.is_empty();
            self.duck += ((busy as u8 as f32) - self.duck) * if busy { 0.002 } else { 0.00006 };
            let mut mix = self
                .music()
                .map(|x| x * self.volume * (1. - 0.55 * self.duck));
            for (v, pos) in &mut self.voices {
                if *pos < v.len() {
                    mix[0] += v[*pos] * 0.62;
                    mix[1] += v[*pos] * 0.62;
                    *pos += 1
                }
            }
            // Unequal stereo reflections with a short cross-fed tail.
            let n = self.room.len();
            let i = self.n as usize % n;
            let wet = [
                self.room[(i + n - 7537) % n][1],
                self.room[(i + n - 10949) % n][0],
            ];
            for k in 0..2 {
                self.room[i][k] = mix[k] + wet[k] * 0.29;
                mix[k] += wet[k] * 0.21;
            }
            for (o, m) in frame.iter_mut().zip(mix) {
                // Gentle limiter so overlapping effects never clip harshly.
                *o = ((m * 0.9).tanh() * 30000.) as i16
            }
            self.n += 1;
        }
        self.voices.retain(|(v, p)| *p < v.len());
    }
}

#[cfg(target_os = "linux")]
mod backend {
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    extern "C" {
        fn dlopen(name: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type Params =
        unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type Write = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
    pub fn open() -> Option<Box<dyn FnMut(&[i16]) -> bool>> {
        unsafe {
            let lib = dlopen(c"libasound.so.2".as_ptr(), 2);
            if lib.is_null() {
                return None;
            }
            let sym = |n: &std::ffi::CStr| {
                let p = dlsym(lib, n.as_ptr());
                (!p.is_null()).then_some(p)
            };
            let open: Open = std::mem::transmute(sym(c"snd_pcm_open")?);
            let params: Params = std::mem::transmute(sym(c"snd_pcm_set_params")?);
            let write: Write = std::mem::transmute(sym(c"snd_pcm_writei")?);
            let recover: Recover = std::mem::transmute(sym(c"snd_pcm_recover")?);
            let mut pcm = std::ptr::null_mut();
            if open(&mut pcm, c"default".as_ptr(), 0, 0) < 0 {
                return None;
            }
            // S16_LE, interleaved, stereo, 44.1 kHz, 70 ms latency.
            if params(pcm, 2, 3, 2, super::RATE, 1, 70_000) < 0 {
                return None;
            }
            let pcm = pcm as usize;
            Some(Box::new(move |buf: &[i16]| {
                let pcm = pcm as *mut c_void;
                let mut off = 0;
                while off < buf.len() / 2 {
                    let n = write(
                        pcm,
                        buf[off * 2..].as_ptr() as *const c_void,
                        (buf.len() / 2 - off) as c_ulong,
                    );
                    if n < 0 {
                        if recover(pcm, n as c_int, 1) < 0 {
                            return false;
                        }
                    } else {
                        off += n as usize
                    }
                }
                true
            }))
        }
    }
}

#[cfg(target_os = "windows")]
mod backend {
    #[repr(C)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_per_sec: u32,
        align: u16,
        bits: u16,
        extra: u16,
    }
    #[repr(C)]
    struct Header {
        data: *mut i16,
        len: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut Header,
        reserved: usize,
    }
    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            h: *mut isize,
            dev: u32,
            f: *const Format,
            cb: usize,
            inst: usize,
            flags: u32,
        ) -> u32;
        fn waveOutPrepareHeader(h: isize, hdr: *mut Header, size: u32) -> u32;
        fn waveOutWrite(h: isize, hdr: *mut Header, size: u32) -> u32;
    }
    const BUFFERS: usize = 4;
    pub fn open() -> Option<Box<dyn FnMut(&[i16]) -> bool>> {
        let rate = super::RATE;
        let f = Format {
            tag: 1,
            channels: 2,
            rate,
            bytes_per_sec: rate * 4,
            align: 4,
            bits: 16,
            extra: 0,
        };
        let mut h = 0isize;
        if unsafe { waveOutOpen(&mut h, u32::MAX, &f, 0, 0, 0) } != 0 {
            return None;
        }
        let mut store: Vec<Vec<i16>> = (0..BUFFERS).map(|_| vec![0i16; 1024]).collect();
        let mut headers: Vec<Box<Header>> = store
            .iter_mut()
            .map(|b| {
                Box::new(Header {
                    data: b.as_mut_ptr(),
                    len: (b.len() * 2) as u32,
                    recorded: 0,
                    user: 0,
                    flags: 1, // WHDR_DONE: free for the first fill.
                    loops: 0,
                    next: std::ptr::null_mut(),
                    reserved: 0,
                })
            })
            .collect();
        let size = std::mem::size_of::<Header>() as u32;
        let mut prepared = [false; BUFFERS];
        let mut k = 0;
        Some(Box::new(move |buf: &[i16]| {
            let hdr = &mut *headers[k];
            while unsafe { std::ptr::read_volatile(&hdr.flags) } & 1 == 0 {
                std::thread::sleep(std::time::Duration::from_millis(2))
            }
            let n = buf.len().min(store[k].len());
            store[k][..n].copy_from_slice(&buf[..n]);
            hdr.len = (n * 2) as u32;
            unsafe {
                if !prepared[k] {
                    hdr.flags = 0;
                    if waveOutPrepareHeader(h, hdr, size) != 0 {
                        return false;
                    }
                    prepared[k] = true;
                } else {
                    hdr.flags &= !1;
                }
                if waveOutWrite(h, hdr, size) != 0 {
                    return false;
                }
            }
            k = (k + 1) % BUFFERS;
            true
        }))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_arch = "wasm32")))]
mod backend {
    pub fn open() -> Option<Box<dyn FnMut(&[i16]) -> bool>> {
        None
    }
}

/// Persist the two toggles between sessions.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn settings_path() -> Option<std::path::PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|p| std::path::PathBuf::from(p).join("OffensiveFront"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .map(|p| p.join("offensive-front"))
    };
    base.map(|b| b.join("settings.txt"))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load() {
    if let Some(s) = settings_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        for line in s.lines() {
            match line.trim() {
                "music=off" => MUSIC.store(false, Relaxed),
                "effects=off" => EFFECTS.store(false, Relaxed),
                _ => {}
            }
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub fn save() {
    let on = |b: bool| if b { "on" } else { "off" };
    save_lines(&format!(
        "music={}\neffects={}\n",
        on(MUSIC.load(Relaxed)),
        on(EFFECTS.load(Relaxed))
    ));
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save_lines(lines: &str) {
    if let Some(p) = settings_path() {
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let mut text = String::new();
        for line in old.lines() {
            if !lines
                .lines()
                .any(|new| new.split('=').next() == line.split('=').next())
            {
                text.push_str(line);
                text.push('\n');
            }
        }
        text.push_str(lines);
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wav(path: &str, data: &[i16]) {
        let mut b = Vec::new();
        let len = (data.len() * 2) as u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32] {
            b.extend_from_slice(&v.to_le_bytes())
        }
        for v in [1u16, 2] {
            b.extend_from_slice(&v.to_le_bytes())
        }
        b.extend_from_slice(&RATE.to_le_bytes());
        b.extend_from_slice(&(RATE * 4).to_le_bytes());
        for v in [4u16, 16] {
            b.extend_from_slice(&v.to_le_bytes())
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&len.to_le_bytes());
        for s in data {
            b.extend_from_slice(&s.to_le_bytes())
        }
        std::fs::write(path, b).unwrap()
    }
    #[test]
    fn effects_and_music_are_sane() {
        let bank = Bank::new();
        for (k, v) in bank.0.iter().enumerate() {
            let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(v.iter().all(|x| x.is_finite()), "sfx {k} has NaN");
            assert!(peak > 0.05 && peak < 1.6, "sfx {k} peak {peak}");
        }
        MUSIC.store(true, Relaxed);
        intensity(1.);
        let mut m = Mixer::new();
        for s in [Sfx::March, Sfx::Victory, Sfx::Alarm] {
            m.voices.push((bank.get(s), 0));
        }
        let mut all = vec![];
        let mut buf = vec![0i16; 1024];
        for _ in 0..(RATE as usize * 20 / 512) {
            m.render(&mut buf);
            all.extend_from_slice(&buf);
        }
        let rms = (all.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / all.len() as f64).sqrt();
        assert!(all.chunks_exact(2).any(|f| f[0].abs_diff(f[1]) > 500));
        let clipped = all.iter().filter(|s| s.abs() > 29000).count();
        println!("music rms {rms:.0}, clipped samples {clipped}");
        assert!(rms > 300. && rms < 12000.);
        assert!(clipped < all.len() / 1000);
        if let Ok(dir) = std::env::var("FRONT_WAV") {
            wav(&format!("{dir}/mix.wav"), &all);
            for (k, v) in bank.0.iter().enumerate() {
                let d: Vec<i16> = v.iter().flat_map(|x| [(x * 30000.) as i16; 2]).collect();
                wav(&format!("{dir}/sfx{k}.wav"), &d)
            }
        }
    }
}
