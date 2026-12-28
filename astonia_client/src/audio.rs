//! Pure-Rust WASAPI audio engine (via cpal + hound) replacing SDL2 audio.
//! Features:
//!   - 32-voice stereo linear-interpolated mixer (DirectSound volume/pan curve)
//!   - Pure-Rust Schroeder stereo reverb DSP (indoor/dungeon spatial acoustics)
//!   - Automatic HD WAV SFX overrides (assets/sfx_hd/%03d.wav) with assets/sound.pak fallback
//!   - Looping per-area ambient music (assets/music/area_<id>.wav -> default.wav) with smooth crossfade

use crate::app::APP;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};

const MAX_CACHED_SOUNDS: usize = 256;
const MAX_VOICES: usize = 32;

// ============================================================================
// Pure-Rust Schroeder Stereo Reverb DSP (zero allocations in audio callback)
// ============================================================================

struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    feedback: f32,
    damp1: f32,
    damp2: f32,
    filter_store: f32,
}

impl CombFilter {
    fn new(len: usize, feedback: f32, damp: f32) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            feedback,
            damp1: damp,
            damp2: 1.0 - damp,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filter_store = out * self.damp2 + self.filter_store * self.damp1;
        self.buf[self.idx] = input + self.filter_store * self.feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct AllPassFilter {
    buf: Vec<f32>,
    idx: usize,
    feedback: f32,
}

impl AllPassFilter {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], idx: 0, feedback: 0.5 }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * self.feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    ap_l: [AllPassFilter; 2],
    ap_r: [AllPassFilter; 2],
    current_wet: f32,
}

impl StereoReverb {
    fn new(sample_rate: u32) -> Self {
        let scale = sample_rate as f32 / 44100.0;
        let s = |n: usize| ((n as f32 * scale) as usize).max(16);
        let fb = 0.78;
        let damp = 0.32;
        Self {
            combs_l: [
                CombFilter::new(s(1116), fb, damp),
                CombFilter::new(s(1188), fb, damp),
                CombFilter::new(s(1277), fb, damp),
                CombFilter::new(s(1356), fb, damp),
            ],
            combs_r: [
                CombFilter::new(s(1139), fb, damp),
                CombFilter::new(s(1211), fb, damp),
                CombFilter::new(s(1300), fb, damp),
                CombFilter::new(s(1379), fb, damp),
            ],
            ap_l: [AllPassFilter::new(s(556)), AllPassFilter::new(s(441))],
            ap_r: [AllPassFilter::new(s(579)), AllPassFilter::new(s(464))],
            current_wet: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, target_wet: f32) -> (f32, f32) {
        // Smoothly ramp wet mix to avoid zipper noise when walking through doors
        self.current_wet += (target_wet - self.current_wet) * 0.0005;
        if self.current_wet < 0.001 && target_wet < 0.001 {
            return (l, r);
        }
        let mono_in = (l + r) * 0.25;
        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;
        for c in &mut self.combs_l {
            out_l += c.process(mono_in);
        }
        for c in &mut self.combs_r {
            out_r += c.process(mono_in);
        }
        for ap in &mut self.ap_l {
            out_l = ap.process(out_l);
        }
        for ap in &mut self.ap_r {
            out_r = ap.process(out_r);
        }
        let wet = self.current_wet;
        (l + out_l * wet * 0.35, r + out_r * wet * 0.35)
    }
}

// ============================================================================
// Mixer State
// ============================================================================

struct CachedSound {
    loaded: bool,
    loading: bool,
    failed: bool,
    freq: u32,
    samples: Arc<Vec<f32>>, // mono -1.0..1.0
}

impl Default for CachedSound {
    fn default() -> Self {
        Self {
            loaded: false,
            loading: false,
            failed: false,
            freq: 22050,
            samples: Arc::new(Vec::new()),
        }
    }
}

enum AudioLoadReq {
    Sfx { nr: usize, vol: i32, pan: i32 },
    Music { area_id: i32 },
}

enum AudioLoadResp {
    Sfx { nr: usize, vol: i32, pan: i32, loaded: Option<(u32, Arc<Vec<f32>>)> },
    Music { area_id: i32, loaded: Option<(u32, Vec<f32>)> },
}

struct ActiveVoice {
    active: bool,
    nr: i32,
    samples: Arc<Vec<f32>>,
    pos: f64,
    step: f64,
    gain_l: f32,
    gain_r: f32,
    lpf_state: f32,
    lpf_alpha: f32,
}

impl Default for ActiveVoice {
    fn default() -> Self {
        Self {
            active: false,
            nr: 0,
            samples: Arc::new(Vec::new()),
            pos: 0.0,
            step: 1.0,
            gain_l: 0.0,
            gain_r: 0.0,
            lpf_state: 0.0,
            lpf_alpha: 1.0,
        }
    }
}

const ACOUSTIC_GRID_DIM: usize = crate::net::server_map::MAPDX;

struct AcousticGrid {
    occ: Vec<u8>,
    ready: bool,
    enabled: bool,
}

impl Default for AcousticGrid {
    fn default() -> Self {
        Self { occ: vec![0u8; ACOUSTIC_GRID_DIM * ACOUSTIC_GRID_DIM], ready: false, enabled: true }
    }
}

static ACOUSTIC_GRID: OnceLock<Mutex<AcousticGrid>> = OnceLock::new();

fn acoustic_cell() -> &'static Mutex<AcousticGrid> {
    ACOUSTIC_GRID.get_or_init(|| Mutex::new(AcousticGrid::default()))
}

pub fn update_rt_occlusion_grid(rgba: &[u8], enabled: bool) {
    let n = ACOUSTIC_GRID_DIM * ACOUSTIC_GRID_DIM;
    if rgba.len() < n * 4 {
        return;
    }
    if let Ok(mut g) = acoustic_cell().try_lock() {
        for i in 0..n {
            g.occ[i] = rgba[i * 4 + 3];
        }
        g.ready = true;
        g.enabled = enabled;
    }
}

/// Ray-trace acoustic wall occlusion through the live 73x73 tile-space occluder grid.
/// Returns (direct_gain_mult, lowpass_alpha).
fn trace_acoustic_occlusion(vol: i32, pan: i32) -> (f32, f32) {
    // Player's own immediate actions (vol >= -180) are never wall-occluded
    if vol >= -180 {
        return (1.0, 1.0);
    }
    let Ok(g) = acoustic_cell().try_lock() else {
        return (1.0, 1.0);
    };
    if !g.ready || !g.enabled {
        return (1.0, 1.0);
    }

    // Estimate tile distance & horizontal direction from Astonia's dB attenuation & stereo pan
    let dist_tiles = ((-vol as f32) / 170.0).clamp(2.0, 16.0);
    let pan_x = (pan as f32 / 2600.0).clamp(-1.0, 1.0);
    // In Astonia isometric space, screen +X maps to tile (+1, -1) and screen +Y to tile (+1, +1)
    let dir_y_iso = (1.0 - pan_x * pan_x).max(0.0).sqrt();

    let center = crate::net::server_map::DIST as f32 + 0.5;
    let dirs = [(pan_x + dir_y_iso, -pan_x + dir_y_iso), (pan_x - dir_y_iso, -pan_x - dir_y_iso)];

    let mut min_walls = 100u32;
    for (raw_dx, raw_dy) in dirs {
        let len = (raw_dx * raw_dx + raw_dy * raw_dy).sqrt().max(0.001);
        let dx = raw_dx / len;
        let dy = raw_dy / len;
        let steps = (dist_tiles as i32).clamp(2, 16);
        let mut wall_hits = 0u32;
        for s in 1..steps {
            let x = (center + dx * s as f32) as i32;
            let y = (center + dy * s as f32) as i32;
            if x >= 0
                && x < ACOUSTIC_GRID_DIM as i32
                && y >= 0
                && y < ACOUSTIC_GRID_DIM as i32
                && g.occ[y as usize * ACOUSTIC_GRID_DIM + x as usize] > 128
            {
                wall_hits += 1;
            }
        }
        if wall_hits < min_walls {
            min_walls = wall_hits;
        }
    }

    if min_walls == 0 {
        (1.0, 1.0)
    } else {
        // Each wall tile smoothly muffles high frequencies (low-pass filter) and softens direct gain
        let occ = (min_walls as f32 / 3.5).clamp(0.0, 1.0);
        let gain_mult = 1.0 - occ * 0.42;
        let lpf_alpha = 1.0 - occ * 0.80; // 1.0 (open air) -> 0.20 (muffled behind stone wall)
        (gain_mult, lpf_alpha)
    }
}

struct MusicTrack {
    active: bool,
    area_id: i32,
    samples: Vec<f32>, // interleaved stereo L,R
    frames: usize,
    pos: f64,
    step: f64,
    fade: f32,
}

impl Default for MusicTrack {
    fn default() -> Self {
        Self {
            active: false,
            area_id: -1,
            samples: Vec::new(),
            frames: 0,
            pos: 0.0,
            step: 1.0,
            fade: 0.0,
        }
    }
}

impl MusicTrack {
    #[inline]
    fn sample_stereo(&mut self) -> (f32, f32) {
        if !self.active || self.frames == 0 {
            return (0.0, 0.0);
        }
        let idx = (self.pos as usize) % self.frames;
        let idx2 = (idx + 1) % self.frames;
        let frac = (self.pos - self.pos.floor()) as f32;

        let s0l = self.samples[idx * 2];
        let s0r = self.samples[idx * 2 + 1];
        let s1l = self.samples[idx2 * 2];
        let s1r = self.samples[idx2 * 2 + 1];

        self.pos += self.step;
        if self.pos >= self.frames as f64 {
            self.pos -= self.frames as f64;
        }
        (s0l + (s1l - s0l) * frac, s0r + (s1r - s0r) * frac)
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ScoreMood {
    DayTown,
    NightWilds,
    Dungeon,
    DeepRealm,
}

/// Single chord bank of 4 bowed-string voices (zero pitch sliding — always concert-pitch in tune).
#[derive(Copy, Clone)]
struct PadBank {
    freqs: [f64; 4],
    phase_a: [f64; 4],
    phase_b: [f64; 4],
    phase_c: [f64; 4],
}

impl Default for PadBank {
    fn default() -> Self {
        Self {
            freqs: [73.42, 110.00, 174.61, 220.00],
            phase_a: [0.0, 0.9, 1.8, 2.7],
            phase_b: [0.4, 1.3, 2.2, 3.1],
            phase_c: [0.8, 1.7, 2.6, 3.5],
        }
    }
}

impl PadBank {
    #[inline]
    fn sample_stereo(&mut self, sr: f64) -> (f32, f32) {
        let tau = std::f64::consts::TAU;
        // Cello sub-bass heavier than inner viola/violin voices for warm bottom end
        const WEIGHTS: [f32; 4] = [0.42, 0.28, 0.19, 0.13];
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        for (i, &w) in WEIGHTS.iter().enumerate() {
            let f = self.freqs[i];
            // Detuned 3-voice ensemble (-3.5 cents, 0, +3.5 cents) for rich chorus shimmer
            self.phase_a[i] = (self.phase_a[i] + tau * f * 0.99798 / sr) % tau;
            self.phase_b[i] = (self.phase_b[i] + tau * f / sr) % tau;
            self.phase_c[i] = (self.phase_c[i] + tau * f * 1.00202 / sr) % tau;

            let pa = self.phase_a[i];
            let pb = self.phase_b[i];
            let pc = self.phase_c[i];

            // Soft chamber-string harmonic spectrum (richer than bare sines, never harsh)
            let sa = (pa.sin()
                + 0.30 * (pa * 2.0).sin()
                + 0.12 * (pa * 3.0).sin()
                + 0.04 * (pa * 4.0).sin()) as f32;
            let sb = (pb.sin() + 0.28 * (pb * 2.0).sin() + 0.10 * (pb * 3.0).sin()) as f32;
            let sc = (pc.sin()
                + 0.30 * (pc * 2.0).sin()
                + 0.12 * (pc * 3.0).sin()
                + 0.04 * (pc * 4.0).sin()) as f32;

            l += (sa * 0.58 + sb * 0.32 + sc * 0.10) * w;
            r += (sc * 0.58 + sb * 0.32 + sa * 0.10) * w;
        }
        (l, r)
    }
}

/// True Karplus-Strong plucked acoustic lute/harp voice with preallocated ring buffer.
struct HarpVoice {
    active: bool,
    buf: Vec<f32>,
    write_pos: usize,
    period: f32,
    damp: f32,
    last_out: f32,
    age: u32,
    max_age: u32,
    pan_l: f32,
    pan_r: f32,
    gain: f32,
}

impl HarpVoice {
    fn new(max_buf: usize) -> Self {
        Self {
            active: false,
            buf: vec![0.0; max_buf.max(64)],
            write_pos: 0,
            period: 120.0,
            damp: 0.996,
            last_out: 0.0,
            age: 0,
            max_age: 48000,
            pan_l: 0.707,
            pan_r: 0.707,
            gain: 0.15,
        }
    }

    fn trigger(&mut self, sr: f32, freq: f64, pan: f32, gain: f32, damp: f32, rng: &mut u32) {
        let period = (sr / freq.max(60.0) as f32).clamp(8.0, (self.buf.len() - 4) as f32);
        let plen = period.ceil() as usize;
        self.period = period;
        self.damp = damp;
        self.last_out = 0.0;
        self.age = 0;
        self.max_age = (sr * 6.0) as u32;
        self.pan_l = (1.0 - pan).clamp(0.0, 1.0).sqrt();
        self.pan_r = pan.clamp(0.0, 1.0).sqrt();
        self.gain = gain;
        self.write_pos = 0;
        self.buf.fill(0.0);

        // Warm plucked excitation: soft shaped noise mixed with one smooth sine half-cycle
        let mut lp = 0.0f32;
        for (i, slot) in self.buf.iter_mut().enumerate().take(plen) {
            let mut x = *rng;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *rng = x;
            let n = ((x & 0xFFFF) as f32 / 32768.0) - 1.0;
            lp += (n - lp) * 0.42;
            let t = i as f32 / plen as f32;
            let body = (t * std::f32::consts::TAU).sin() * 0.55;
            let env = (1.0 - t * 0.35).clamp(0.0, 1.0);
            *slot = (lp * 0.72 + body) * env;
        }
        self.active = true;
    }

    #[inline]
    fn sample_stereo(&mut self) -> (f32, f32) {
        if !self.active {
            return (0.0, 0.0);
        }
        self.age += 1;
        if self.age >= self.max_age {
            self.active = false;
            return (0.0, 0.0);
        }

        let len = self.buf.len();
        let read_f = self.write_pos as f32 - self.period + len as f32;
        let idx0 = (read_f as usize) % len;
        let idx1 = (idx0 + 1) % len;
        let frac = read_f - read_f.floor();
        let out = self.buf[idx0] + (self.buf[idx1] - self.buf[idx0]) * frac;

        // One-zero averaging filter emulates real nylon/gut string high-frequency decay
        let fb = 0.5 * (out + self.last_out) * self.damp;
        self.last_out = out;
        self.buf[self.write_pos] = fb;
        self.write_pos = (self.write_pos + 1) % len;

        // Gentle fadeout at tail to prevent any abrupt cutoff
        let tail = if self.age > self.max_age.saturating_sub(4000) {
            (self.max_age - self.age) as f32 / 4000.0
        } else {
            1.0
        };
        let s = out * self.gain * tail;
        (s * self.pan_l, s * self.pan_r)
    }
}

/// Composed procedural dark-fantasy chamber soundtrack synthesizer.
/// Plays automatically when no custom WAV track is loaded in `music/`.
/// Uses dual crossfading string-pad banks (never sliding out of tune),
/// 6 polyphonic Karplus-Strong acoustic harp/lute voices, 8-bar A/B harmonic
/// progressions, breathing stereo filtering, and golden-ratio shimmer echo.
struct AmbientScore {
    sr: f32,
    mood: ScoreMood,
    area_id: i32,
    time_sec: f64,
    chord_timer: f32,
    chord_idx: usize,
    xfade: f32, // 0.0 = pad_a active, 1.0 = pad_b active
    active_is_b: bool,
    pad_a: PadBank,
    pad_b: PadBank,
    arp_timer: f32,
    arp_step: usize,
    harps: Vec<HarpVoice>,
    next_harp: usize,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_idx_l: usize,
    delay_idx_r: usize,
    d_lp_l: f32,
    d_lp_r: f32,
    pad_lp1_l: f32,
    pad_lp2_l: f32,
    pad_lp1_r: f32,
    pad_lp2_r: f32,
    air_lp_l: f32,
    air_lp_r: f32,
    synth_fade: f32,
    rng: u32,
}

impl AmbientScore {
    fn new(sr: u32) -> Self {
        let srf = sr.max(8000) as f32;
        let dl = ((srf * 0.43) as usize).max(64);
        let dr = ((srf * 0.67) as usize).max(64);
        let max_harp_buf = ((srf / 60.0) as usize + 16).max(512);
        let mut harps = Vec::with_capacity(6);
        for _ in 0..6 {
            harps.push(HarpVoice::new(max_harp_buf));
        }
        let mut pad_a = PadBank::default();
        let mut pad_b = PadBank::default();
        pad_a.freqs = [73.42, 110.00, 174.61, 220.00]; // Dm
        pad_b.freqs = [73.42, 110.00, 174.61, 220.00];
        Self {
            sr: srf,
            mood: ScoreMood::DayTown,
            area_id: 1,
            time_sec: 0.0,
            chord_timer: 0.0,
            chord_idx: 0,
            xfade: 0.0,
            active_is_b: false,
            pad_a,
            pad_b,
            arp_timer: 0.9,
            arp_step: 0,
            harps,
            next_harp: 0,
            delay_l: vec![0.0; dl],
            delay_r: vec![0.0; dr],
            delay_idx_l: 0,
            delay_idx_r: 0,
            d_lp_l: 0.0,
            d_lp_r: 0.0,
            pad_lp1_l: 0.0,
            pad_lp2_l: 0.0,
            pad_lp1_r: 0.0,
            pad_lp2_r: 0.0,
            air_lp_l: 0.0,
            air_lp_r: 0.0,
            synth_fade: 0.0,
            rng: 0x5A17_9C31,
        }
    }

    fn set_mood(&mut self, indoor: bool, is_night: bool, area_id: i32) {
        let next = if indoor {
            if area_id >= 12 { ScoreMood::DeepRealm } else { ScoreMood::Dungeon }
        } else if is_night {
            ScoreMood::NightWilds
        } else if area_id >= 12 {
            ScoreMood::DeepRealm
        } else {
            ScoreMood::DayTown
        };
        if next != self.mood {
            self.mood = next;
            self.chord_idx = 0;
            self.chord_timer = 0.0;
            self.arp_step = 0;
            self.trigger_chord_xfade();
        }
        self.area_id = area_id;
    }

    #[inline]
    fn rand_u32(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// 8-bar A/B medieval harmonic progressions (each chord voiced cleanly with root in cello bass).
    fn chord_at(&self, idx: usize) -> [f64; 4] {
        match self.mood {
            // D Dorian noble town theme: Dm9 -> Cmaj7 -> Gm7 -> A7sus4 | Dm9 -> Fmaj7 -> Cmaj7 -> A7sus4
            ScoreMood::DayTown => match idx % 8 {
                0 | 4 => [73.42, 110.00, 174.61, 220.00], // Dm
                1 | 6 => [65.41, 130.81, 196.00, 246.94], // Cmaj7
                2 => [98.00, 146.83, 196.00, 233.08],     // Gm7
                5 => [87.31, 130.81, 174.61, 220.00],     // Fmaj7
                _ => [110.00, 146.83, 196.00, 220.00],    // A7sus4
            },
            // A Minor moonlit nocturne: Am -> Fmaj7 -> Dm9 -> Em7 | Am -> G6 -> Fmaj7 -> E7sus4
            ScoreMood::NightWilds => match idx % 8 {
                0 | 4 => [55.00, 110.00, 164.81, 261.63], // Am
                1 | 6 => [87.31, 130.81, 174.61, 220.00], // Fmaj7
                2 => [73.42, 110.00, 174.61, 261.63],     // Dm7
                3 => [82.41, 123.47, 164.81, 196.00],     // Em7
                5 => [98.00, 123.47, 164.81, 196.00],     // G6
                _ => [82.41, 123.47, 146.83, 220.00],     // E7sus4
            },
            // D Phrygian cavernous dungeon: Dm -> Ebmaj7 -> Cm7 -> Dm | Bbmaj7 -> Ebmaj7 -> A7sus4 -> Dm
            ScoreMood::Dungeon => match idx % 8 {
                0 | 3 | 7 => [73.42, 110.00, 146.83, 174.61], // Dm
                1 | 5 => [77.78, 116.54, 155.56, 233.08],     // Ebmaj7
                2 => [65.41, 98.00, 155.56, 196.00],          // Cm7
                4 => [58.27, 116.54, 174.61, 220.00],         // Bbmaj7
                _ => [55.00, 110.00, 146.83, 196.00],         // A7sus4
            },
            // E Minor brooding deep realm: Em -> Cmaj7 -> G -> D | Em -> Am -> Bm7 -> Em
            ScoreMood::DeepRealm => match idx % 8 {
                0 | 4 | 7 => [82.41, 123.47, 164.81, 196.00], // Em
                1 => [65.41, 130.81, 196.00, 246.94],         // Cmaj7
                2 => [98.00, 146.83, 196.00, 246.94],         // G
                3 => [73.42, 146.83, 220.00, 293.66],         // D
                5 => [55.00, 110.00, 164.81, 261.63],         // Am
                _ => [61.74, 123.47, 185.00, 293.66],         // Bm7
            },
        }
    }

    fn trigger_chord_xfade(&mut self) {
        let next_freqs = self.chord_at(self.chord_idx);
        self.active_is_b = !self.active_is_b;
        if self.active_is_b {
            self.pad_b.freqs = next_freqs;
        } else {
            self.pad_a.freqs = next_freqs;
        }
    }

    /// Plays curated arpeggiated chord tones (root-fifth-octave-color) so notes always agree harmonically.
    fn trigger_harp_note(&mut self) {
        let chord = self.chord_at(self.chord_idx);
        // Gentle medieval harp arpeggio contour over the active chord
        let pattern: &[usize] = match self.mood {
            ScoreMood::DayTown => &[0, 2, 1, 3, 2, 1, 0, 3],
            ScoreMood::NightWilds => &[0, 3, 2, 1, 3, 2],
            ScoreMood::Dungeon => &[0, 1, 2, 0, 3],
            ScoreMood::DeepRealm => &[0, 2, 3, 1, 2, 0, 3, 1],
        };
        let step_idx = self.arp_step % pattern.len();
        // Breathe naturally with occasional rests at phrase boundaries
        if step_idx == pattern.len() - 1 && (self.rand_u32() & 3) == 0 {
            self.arp_step = self.arp_step.wrapping_add(1);
            return;
        }
        let voice = pattern[step_idx];
        let oct = if self.mood == ScoreMood::Dungeon {
            2.0
        } else if step_idx >= 3 && voice >= 2 {
            4.0
        } else {
            2.0
        };
        let freq = (chord[voice] * oct).clamp(130.0, 880.0);
        self.arp_step = self.arp_step.wrapping_add(1);

        let pan = match step_idx % 4 {
            0 => 0.30,
            1 => 0.68,
            2 => 0.42,
            _ => 0.58,
        };
        let (gain, damp) = match self.mood {
            ScoreMood::DayTown => (0.14, 0.9968),
            ScoreMood::NightWilds => (0.12, 0.9974),
            ScoreMood::Dungeon => (0.11, 0.9978),
            ScoreMood::DeepRealm => (0.13, 0.9970),
        };
        let slot = self.next_harp % self.harps.len();
        self.next_harp = self.next_harp.wrapping_add(1);
        self.harps[slot].trigger(self.sr, freq, pan, gain, damp, &mut self.rng);
    }

    #[inline]
    fn next_stereo(&mut self, custom_music_active: bool) -> (f32, f32) {
        let dt = 1.0 / self.sr;
        let fade_rate = dt / 2.2;
        if custom_music_active {
            self.synth_fade = (self.synth_fade - fade_rate).max(0.0);
            if self.synth_fade <= 0.0001 {
                return (0.0, 0.0);
            }
        } else {
            self.synth_fade = (self.synth_fade + fade_rate).min(1.0);
        }

        self.time_sec += dt as f64;
        self.chord_timer += dt;
        let chord_dur = match self.mood {
            ScoreMood::Dungeon => 9.0,
            ScoreMood::NightWilds => 7.8,
            ScoreMood::DeepRealm => 7.2,
            ScoreMood::DayTown => 6.8,
        };
        if self.chord_timer >= chord_dur {
            self.chord_timer = 0.0;
            self.chord_idx = (self.chord_idx + 1) % 8;
            self.trigger_chord_xfade();
        }

        // Equal-power crossfade over ~2.6 seconds between in-tune string banks
        let xfade_target = if self.active_is_b { 1.0 } else { 0.0 };
        let xfade_step = dt / 2.6;
        if self.xfade < xfade_target {
            self.xfade = (self.xfade + xfade_step).min(xfade_target);
        } else if self.xfade > xfade_target {
            self.xfade = (self.xfade - xfade_step).max(xfade_target);
        }
        let angle = self.xfade * std::f32::consts::FRAC_PI_2;
        let ga = angle.cos();
        let gb = angle.sin();

        // Trigger harmonic harp/lute arpeggio notes
        self.arp_timer -= dt;
        if self.arp_timer <= 0.0 {
            self.trigger_harp_note();
            let base_gap = match self.mood {
                ScoreMood::DayTown => 0.85,
                ScoreMood::NightWilds => 1.35,
                ScoreMood::Dungeon => 2.10,
                ScoreMood::DeepRealm => 1.05,
            };
            let rubato = ((self.rand_u32() & 255) as f32 / 255.0) * 0.22;
            self.arp_timer = base_gap + rubato;
        }

        // 1. Crossfaded warm bowed string ensemble
        let (al, ar) = self.pad_a.sample_stereo(self.sr as f64);
        let (bl, br) = self.pad_b.sample_stereo(self.sr as f64);
        let breath = 0.84 + 0.16 * (self.time_sec * 0.42).sin() as f32;
        let pad_gain = match self.mood {
            ScoreMood::Dungeon => 0.16,
            ScoreMood::NightWilds => 0.14,
            ScoreMood::DeepRealm => 0.15,
            ScoreMood::DayTown => 0.14,
        } * breath;
        let raw_pad_l = (al * ga + bl * gb) * pad_gain;
        let raw_pad_r = (ar * ga + br * gb) * pad_gain;

        // Breathing 2-pole low-pass filter softens upper harmonics into velvet chamber strings
        let lfo = 0.5 + 0.5 * (self.time_sec * 0.44).sin() as f32;
        let cut = match self.mood {
            ScoreMood::Dungeon => 0.045 + lfo * 0.040,
            ScoreMood::NightWilds => 0.055 + lfo * 0.050,
            _ => 0.070 + lfo * 0.065,
        };
        self.pad_lp1_l += (raw_pad_l - self.pad_lp1_l) * cut;
        self.pad_lp2_l += (self.pad_lp1_l - self.pad_lp2_l) * cut;
        self.pad_lp1_r += (raw_pad_r - self.pad_lp1_r) * cut;
        self.pad_lp2_r += (self.pad_lp1_r - self.pad_lp2_r) * cut;

        // 2. Polyphonic Karplus-Strong acoustic harp/lute notes
        let mut harp_l = 0.0f32;
        let mut harp_r = 0.0f32;
        for h in &mut self.harps {
            let (hl, hr) = h.sample_stereo();
            harp_l += hl;
            harp_r += hr;
        }

        // 3. Golden-ratio stereo shimmer delay with dark damped feedback
        let dl_out = self.delay_l[self.delay_idx_l];
        let dr_out = self.delay_r[self.delay_idx_r];
        let d_cut = 0.16f32;
        self.d_lp_l += (dl_out - self.d_lp_l) * d_cut;
        self.d_lp_r += (dr_out - self.d_lp_r) * d_cut;
        let fb = if self.mood == ScoreMood::Dungeon { 0.46 } else { 0.36 };
        self.delay_l[self.delay_idx_l] = harp_l + self.d_lp_r * fb;
        self.delay_r[self.delay_idx_r] = harp_r + self.d_lp_l * fb;
        self.delay_idx_l = (self.delay_idx_l + 1) % self.delay_l.len();
        self.delay_idx_r = (self.delay_idx_r + 1) % self.delay_r.len();

        // 4. Whisper-quiet filtered breeze bed so rests feel natural & atmospheric
        let nl = ((self.rand_u32() & 0xFFFF) as f32 / 32768.0) - 1.0;
        let nr = ((self.rand_u32() & 0xFFFF) as f32 / 32768.0) - 1.0;
        self.air_lp_l += (nl - self.air_lp_l) * 0.008;
        self.air_lp_r += (nr - self.air_lp_r) * 0.008;
        let air_gain = match self.mood {
            ScoreMood::Dungeon => 0.022,
            ScoreMood::NightWilds => 0.028,
            _ => 0.015,
        };

        let out_l = self.pad_lp2_l + harp_l + self.d_lp_l * 0.38 + self.air_lp_l * air_gain;
        let out_r = self.pad_lp2_r + harp_r + self.d_lp_r * 0.38 + self.air_lp_r * air_gain;
        (out_l * self.synth_fade, out_r * self.synth_fade)
    }
}
struct MixerState {
    mix_freq: u32,
    channels: usize,
    sfx_vol_pct: i32,
    music_vol_pct: i32,
    reverb_pct: i32, // 0..100 user reverb scaling
    is_indoor: bool, // automatic indoor/dungeon acoustic sensing
    is_night: bool,  // automatic day/night soundtrack mood sensing
    voices: Vec<ActiveVoice>,
    music: MusicTrack,
    music_prev: MusicTrack, // fading-out previous track for smooth crossfading
    ambient_score: AmbientScore,
    reverb: StereoReverb,
}

impl MixerState {
    fn new(mix_freq: u32, channels: usize) -> Self {
        let mut voices = Vec::with_capacity(MAX_VOICES);
        for _ in 0..MAX_VOICES {
            voices.push(ActiveVoice::default());
        }
        Self {
            mix_freq,
            channels,
            sfx_vol_pct: 100,
            music_vol_pct: 55,
            reverb_pct: 45,
            is_indoor: false,
            is_night: false,
            voices,
            music: MusicTrack::default(),
            music_prev: MusicTrack::default(),
            ambient_score: AmbientScore::new(mix_freq),
            reverb: StereoReverb::new(mix_freq),
        }
    }

    fn mix_into_f32(&mut self, out: &mut [f32]) {
        let ch = self.channels.max(1);
        let frames = out.len() / ch;
        let sfx_master = self.sfx_vol_pct as f32 / 100.0;
        let mus_master = self.music_vol_pct as f32 / 100.0;
        let fade_step = 1.0 / (self.mix_freq.max(1) as f32 * 1.8);
        let base_reverb = self.reverb_pct as f32 / 100.0;
        let target_wet = if self.is_indoor { base_reverb * 0.72 } else { base_reverb * 0.14 };

        for f in 0..frames {
            let mut sfx_l = 0.0f32;
            let mut sfx_r = 0.0f32;

            // Active SFX voices (sent through spatial reverb)
            if sfx_master > 0.0 {
                for v in &mut self.voices {
                    if !v.active {
                        continue;
                    }
                    let idx = v.pos as usize;
                    if idx >= v.samples.len() {
                        v.active = false;
                        continue;
                    }
                    let s0 = v.samples[idx];
                    let s1 = if idx + 1 < v.samples.len() { v.samples[idx + 1] } else { 0.0 };
                    let frac = (v.pos - idx as f64) as f32;
                    let mut s = s0 + (s1 - s0) * frac;
                    if v.lpf_alpha < 0.99 {
                        v.lpf_state += v.lpf_alpha * (s - v.lpf_state);
                        s = v.lpf_state;
                    }

                    sfx_l += s * v.gain_l * sfx_master;
                    sfx_r += s * v.gain_r * sfx_master;

                    v.pos += v.step;
                    if v.pos >= v.samples.len() as f64 {
                        v.active = false;
                    }
                }
            }

            let (mut l, mut r) = self.reverb.process(sfx_l, sfx_r, target_wet);

            // Crossfaded ambient music (custom WAV tracks override built-in dark-fantasy score)
            if mus_master > 0.0 {
                let has_custom = self.music.active;
                if has_custom {
                    let (ml, mr) = self.music.sample_stereo();
                    let g = mus_master * self.music.fade;
                    l += ml * g;
                    r += mr * g;
                    if self.music.fade < 1.0 {
                        self.music.fade = (self.music.fade + fade_step).min(1.0);
                    }
                }
                if self.music_prev.active {
                    let (ml, mr) = self.music_prev.sample_stereo();
                    let g = mus_master * self.music_prev.fade;
                    l += ml * g;
                    r += mr * g;
                    self.music_prev.fade -= fade_step;
                    if self.music_prev.fade <= 0.0 {
                        self.music_prev.active = false;
                        self.music_prev.samples.clear();
                        self.music_prev.frames = 0;
                    }
                }
                let (al, ar) = self.ambient_score.next_stereo(has_custom);
                l += al * mus_master;
                r += ar * mus_master;
            }

            l = l.clamp(-1.0, 1.0);
            r = r.clamp(-1.0, 1.0);

            let base = f * ch;
            if ch == 1 {
                out[base] = (l + r) * 0.5;
            } else {
                out[base] = l;
                out[base + 1] = r;
                for extra in 2..ch {
                    out[base + extra] = 0.0;
                }
            }
        }
    }
}

struct AudioEngine {
    _stream: Option<Stream>,
    mixer: Arc<Mutex<MixerState>>,
    cache: Vec<CachedSound>,
    mix_freq: u32,
    next_mood_at: std::time::Instant,
    mood_rng: u32,
    ui_click_buf: Arc<Vec<f32>>,
    step_stone_buf: Arc<Vec<f32>>,
    step_earth_buf: Arc<Vec<f32>>,
    last_step_at: std::time::Instant,
    step_parity: bool,
    load_tx: Option<Sender<AudioLoadReq>>,
    load_rx: Option<Receiver<AudioLoadResp>>,
    pending_music_area: Option<i32>,
}

impl AudioEngine {
    fn start_voice(&mut self, nr: i32, vol: i32, p: i32, freq: u32, samples: Arc<Vec<f32>>) {
        let base_gain = if vol <= -9999 { 0.0f32 } else { 10.0f32.powf(vol as f32 / 2000.0) };
        let mut gain_l = base_gain;
        let mut gain_r = base_gain;
        if p < 0 {
            gain_r *= 10.0f32.powf(p as f32 / 2000.0);
        } else if p > 0 {
            gain_l *= 10.0f32.powf((-p) as f32 / 2000.0);
        }

        let (occ_gain, occ_lpf) = trace_acoustic_occlusion(vol, p);
        gain_l *= occ_gain;
        gain_r *= occ_gain;

        let jitter = pitch_jitter_factor(nr, &mut self.mood_rng);
        let step = (freq as f64 / self.mix_freq as f64) * jitter;

        if let Ok(mut m) = self.mixer.lock() {
            let mut target_idx: Option<usize> = None;
            let mut quietest_idx = 0usize;
            let mut quietest_gain = f32::MAX;
            for (i, v) in m.voices.iter().enumerate() {
                if !v.active {
                    target_idx = Some(i);
                    break;
                }
                let g = v.gain_l + v.gain_r;
                if g < quietest_gain {
                    quietest_gain = g;
                    quietest_idx = i;
                }
            }
            let idx = target_idx.unwrap_or(quietest_idx);
            let v = &mut m.voices[idx];
            v.nr = nr;
            v.samples = samples;
            v.pos = 0.0;
            v.step = step;
            v.gain_l = gain_l;
            v.gain_r = gain_r;
            v.lpf_state = 0.0;
            v.lpf_alpha = occ_lpf;
            v.active = true;
        }
    }

    fn drain_loaded(&mut self) {
        let mut ready = Vec::new();
        if let Some(rx) = self.load_rx.as_ref() {
            while let Ok(resp) = rx.try_recv() {
                ready.push(resp);
            }
        }
        for resp in ready {
            match resp {
                AudioLoadResp::Sfx { nr, vol, pan, loaded } => {
                    if nr < self.cache.len() {
                        self.cache[nr].loading = false;
                        if let Some((freq, samples)) = loaded {
                            self.cache[nr].freq = freq;
                            self.cache[nr].samples = Arc::clone(&samples);
                            self.cache[nr].loaded = true;
                            self.start_voice(nr as i32, vol, pan, freq, samples);
                        } else {
                            self.cache[nr].failed = true;
                        }
                    }
                }
                AudioLoadResp::Music { area_id, loaded } => {
                    if self.pending_music_area == Some(area_id) {
                        self.pending_music_area = None;
                    }
                    if let Some((freq, samples)) = loaded {
                        let frames = samples.len() / 2;
                        if frames > 0
                            && let Ok(mut m) = self.mixer.lock()
                            && !(m.music.active && m.music.area_id == area_id)
                        {
                            if m.music.active {
                                m.music_prev = std::mem::take(&mut m.music);
                            }
                            m.music.samples = samples;
                            m.music.frames = frames;
                            m.music.pos = 0.0;
                            m.music.step = freq as f64 / self.mix_freq as f64;
                            m.music.fade = 0.0;
                            m.music.area_id = area_id;
                            m.music.active = true;
                        }
                    }
                }
            }
        }
    }
}

/// Apply subtle ±4.5% organic pitch variation to repeated combat, hit, door, pickup, and potion SFX
/// so rapid exchanges sound natural rather than mechanical.
pub(crate) fn pitch_jitter_factor(nr: i32, rng: &mut u32) -> f64 {
    let vary = matches!(nr, 2 | 3 | 5..=9 | 14..=16 | 30 | 31 | 34 | 35 | 44..=46);
    if !vary {
        return 1.0;
    }
    let mut x = *rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *rng = x;
    let u = ((x & 0xFFFF) as f64 / 65535.0) * 2.0 - 1.0; // -1.0..1.0
    1.0 + u * 0.045
}

/// Synthesize a crisp 28ms warm wooden/brass tactile UI click at 22050 Hz.
pub(crate) fn synth_ui_click() -> Vec<f32> {
    const SR: f32 = 22050.0;
    let n = (SR * 0.028) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR;
        let env = (-t * 155.0).exp();
        let body = (t * std::f32::consts::TAU * 620.0).sin() * 0.55;
        let tick = (t * std::f32::consts::TAU * 1840.0).sin() * 0.30 * (-t * 320.0).exp();
        out.push((body + tick) * env * 0.34);
    }
    out
}

/// Synthesize a damped 68ms medieval boot footstep at 22050 Hz (crisp stone tap vs earthy crunch).
pub(crate) fn synth_footstep(indoor: bool) -> Vec<f32> {
    const SR: f32 = 22050.0;
    let n = (SR * 0.068) as usize;
    let mut out = Vec::with_capacity(n);
    let mut rng: u32 = if indoor { 0x91A3_55D1 } else { 0x4F27_C819 };
    let mut lp = 0.0f32;
    let alpha = if indoor { 0.30 } else { 0.19 };
    let thud_hz = if indoor { 148.0 } else { 96.0 };
    let decay = if indoor { 62.0 } else { 44.0 };
    for i in 0..n {
        let t = i as f32 / SR;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = ((rng & 0xFFFF) as f32 / 32768.0) - 1.0;
        lp += (white - lp) * alpha;
        let attack = (t / 0.004).min(1.0);
        let env = attack * (-t * decay).exp();
        let thud = (t * std::f32::consts::TAU * thud_hz).sin() * 0.50 * (-t * 70.0).exp();
        out.push((lp * 0.72 + thud) * env * 0.28);
    }
    out
}

unsafe impl Send for AudioEngine {}

static AUDIO: OnceLock<Mutex<Option<AudioEngine>>> = OnceLock::new();

fn audio_cell() -> &'static Mutex<Option<AudioEngine>> {
    AUDIO.get_or_init(|| Mutex::new(None))
}

fn load_wav_f32(path: &str, want_stereo: bool) -> Option<(u32, Vec<f32>)> {
    let mut reader = hound::WavReader::open(path).ok()?;
    let spec = reader.spec();
    let src_ch = spec.channels.max(1) as usize;

    let raw_f32: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, _) => reader.samples::<f32>().filter_map(Result::ok).collect(),
        (hound::SampleFormat::Int, 8) => {
            reader.samples::<i8>().filter_map(Result::ok).map(|s| s as f32 / 128.0).collect()
        }
        (hound::SampleFormat::Int, 16) => {
            reader.samples::<i16>().filter_map(Result::ok).map(|s| s as f32 / 32768.0).collect()
        }
        (hound::SampleFormat::Int, 24) => {
            reader.samples::<i32>().filter_map(Result::ok).map(|s| s as f32 / 8_388_608.0).collect()
        }
        (hound::SampleFormat::Int, 32) => reader
            .samples::<i32>()
            .filter_map(Result::ok)
            .map(|s| s as f32 / 2_147_483_648.0)
            .collect(),
        _ => return None,
    };

    if raw_f32.is_empty() {
        return None;
    }

    let frames = raw_f32.len() / src_ch;
    let out = if want_stereo {
        let mut v = Vec::with_capacity(frames * 2);
        for f in 0..frames {
            let l = raw_f32[f * src_ch];
            let r = if src_ch >= 2 { raw_f32[f * src_ch + 1] } else { l };
            v.push(l);
            v.push(r);
        }
        v
    } else {
        let mut v = Vec::with_capacity(frames);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..src_ch {
                sum += raw_f32[f * src_ch + c];
            }
            v.push(sum / src_ch as f32);
        }
        v
    };

    Some((spec.sample_rate.max(1), out))
}

fn load_sound_from_pak(nr: usize) -> Option<(u32, Vec<f32>)> {
    let mut f = File::open("assets/sound.pak").ok()?;
    let hdr_off = (nr as u64) * 12;
    f.seek(SeekFrom::Start(hdr_off)).ok()?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).ok()?;

    let start = u32::from_le_bytes(hdr[0..4].try_into().ok()?);
    let size = u32::from_le_bytes(hdr[4..8].try_into().ok()?);
    let freq = u32::from_le_bytes(hdr[8..12].try_into().ok()?);

    if size == 0 || size > 4 * 1024 * 1024 || freq == 0 {
        return None;
    }

    f.seek(SeekFrom::Start(start as u64)).ok()?;
    let mut raw = vec![0u8; size as usize];
    f.read_exact(&mut raw).ok()?;

    let samples: Vec<f32> = raw.into_iter().map(|b| (b as f32 - 128.0) / 128.0).collect();
    Some((freq, samples))
}

fn load_sound_blocking(nr: usize) -> Option<(u32, Arc<Vec<f32>>)> {
    let hd_path = format!("assets/sfx_hd/{nr:03}.wav");
    if let Some((freq, samples)) = load_wav_f32(&hd_path, false) {
        return Some((freq, Arc::new(samples)));
    }
    load_sound_from_pak(nr).map(|(freq, samples)| (freq, Arc::new(samples)))
}

fn spawn_audio_loader() -> (Option<Sender<AudioLoadReq>>, Option<Receiver<AudioLoadResp>>) {
    let (req_tx, req_rx) = mpsc::channel::<AudioLoadReq>();
    let (resp_tx, resp_rx) = mpsc::channel::<AudioLoadResp>();
    let spawned = thread::Builder::new().name("audio-loader".into()).spawn(move || {
        while let Ok(req) = req_rx.recv() {
            match req {
                AudioLoadReq::Sfx { nr, vol, pan } => {
                    let loaded = load_sound_blocking(nr);
                    let _ = resp_tx.send(AudioLoadResp::Sfx { nr, vol, pan, loaded });
                }
                AudioLoadReq::Music { area_id } => {
                    let area_path = format!("assets/music/area_{area_id}.wav");
                    let loaded = load_wav_f32(&area_path, true)
                        .or_else(|| load_wav_f32("assets/music/default.wav", true));
                    let _ = resp_tx.send(AudioLoadResp::Music { area_id, loaded });
                }
            }
        }
    });
    if spawned.is_ok() { (Some(req_tx), Some(resp_rx)) } else { (None, None) }
}

use std::sync::atomic::{AtomicI32, Ordering};

static SAVED_SFX_VOL: AtomicI32 = AtomicI32::new(100);
static SAVED_MUSIC_VOL: AtomicI32 = AtomicI32::new(55);
static SAVED_REVERB_PCT: AtomicI32 = AtomicI32::new(45);
static LAST_ENV_MOOD: AtomicI32 = AtomicI32::new(-1);

pub fn get_sfx_vol() -> i32 {
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(m) = eng.mixer.lock()
    {
        return m.sfx_vol_pct;
    }
    SAVED_SFX_VOL.load(Ordering::Relaxed)
}

pub fn get_music_vol() -> i32 {
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(m) = eng.mixer.lock()
    {
        return m.music_vol_pct;
    }
    SAVED_MUSIC_VOL.load(Ordering::Relaxed)
}

pub fn get_reverb_pct() -> i32 {
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(m) = eng.mixer.lock()
    {
        return m.reverb_pct;
    }
    SAVED_REVERB_PCT.load(Ordering::Relaxed)
}

pub fn set_sfx_vol(pct: i32) {
    let v = pct.clamp(0, 100);
    SAVED_SFX_VOL.store(v, Ordering::Relaxed);
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(mut m) = eng.mixer.lock()
    {
        m.sfx_vol_pct = v;
    }
}

pub fn set_music_vol(pct: i32) {
    let v = pct.clamp(0, 100);
    SAVED_MUSIC_VOL.store(v, Ordering::Relaxed);
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(mut m) = eng.mixer.lock()
    {
        m.music_vol_pct = v;
    }
}

pub fn set_reverb_pct(pct: i32) {
    let v = pct.clamp(0, 100);
    SAVED_REVERB_PCT.store(v, Ordering::Relaxed);
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(mut m) = eng.mixer.lock()
    {
        m.reverb_pct = v;
    }
}

pub fn set_env_mood(indoor: bool, is_night: bool) {
    let key = (indoor as i32) | ((is_night as i32) << 1);
    if LAST_ENV_MOOD.swap(key, Ordering::Relaxed) == key {
        return;
    }
    if let Ok(guard) = audio_cell().lock()
        && let Some(eng) = guard.as_ref()
        && let Ok(mut m) = eng.mixer.lock()
    {
        m.is_indoor = indoor;
        m.is_night = is_night;
        let aid = m.ambient_score.area_id;
        m.ambient_score.set_mood(indoor, is_night, aid);
    }
}

pub fn init_sound(_hwnd: *mut std::ffi::c_void) -> i32 {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        eprintln!("NOTE: Rust audio: no default output device found");
        return -1;
    };
    let Ok(default_cfg) = device.default_output_config() else {
        eprintln!("NOTE: Rust audio: failed to query default output config");
        return -1;
    };

    let sample_format = default_cfg.sample_format();
    let cfg: StreamConfig = default_cfg.into();
    let mix_freq = cfg.sample_rate.max(8000);
    let channels = cfg.channels.max(1) as usize;

    let mut initial_mixer = MixerState::new(mix_freq, channels);
    initial_mixer.sfx_vol_pct = SAVED_SFX_VOL.load(Ordering::Relaxed);
    initial_mixer.music_vol_pct = SAVED_MUSIC_VOL.load(Ordering::Relaxed);
    initial_mixer.reverb_pct = SAVED_REVERB_PCT.load(Ordering::Relaxed);
    let mixer = Arc::new(Mutex::new(initial_mixer));
    let mixer_cb = Arc::clone(&mixer);
    let err_fn = |err| eprintln!("Rust audio stream error: {err}");

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            cfg,
            move |data: &mut [f32], _| {
                if let Ok(mut m) = mixer_cb.try_lock() {
                    m.mix_into_f32(data);
                } else {
                    data.fill(0.0);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => {
            let mut tmp = Vec::<f32>::with_capacity(4096);
            device.build_output_stream(
                cfg,
                move |data: &mut [i16], _| {
                    if tmp.len() != data.len() {
                        tmp.resize(data.len(), 0.0);
                    }
                    if let Ok(mut m) = mixer_cb.try_lock() {
                        m.mix_into_f32(&mut tmp);
                        for (d, s) in data.iter_mut().zip(tmp.iter()) {
                            *d = (*s * 32767.0).clamp(-32768.0, 32767.0) as i16;
                        }
                    } else {
                        data.fill(0);
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut tmp = Vec::<f32>::with_capacity(4096);
            device.build_output_stream(
                cfg,
                move |data: &mut [u16], _| {
                    if tmp.len() != data.len() {
                        tmp.resize(data.len(), 0.0);
                    }
                    if let Ok(mut m) = mixer_cb.try_lock() {
                        m.mix_into_f32(&mut tmp);
                        for (d, s) in data.iter_mut().zip(tmp.iter()) {
                            *d = ((*s * 0.5 + 0.5) * 65535.0).clamp(0.0, 65535.0) as u16;
                        }
                    } else {
                        data.fill(32768);
                    }
                },
                err_fn,
                None,
            )
        }
        _ => {
            eprintln!("NOTE: Rust audio: unsupported sample format");
            return -1;
        }
    };

    let Ok(stream) = stream else {
        eprintln!("NOTE: Rust audio: failed to build WASAPI output stream");
        return -1;
    };
    let _ = stream.play();

    println!(
        "NOTE: Rust cpal/WASAPI audio initialized: {mix_freq} Hz, {channels} ch (Schroeder reverb + sfx_hd + crossfade music)"
    );

    let mut cache = Vec::with_capacity(MAX_CACHED_SOUNDS);
    for _ in 0..MAX_CACHED_SOUNDS {
        cache.push(CachedSound::default());
    }

    let (load_tx, load_rx) = spawn_audio_loader();
    LAST_ENV_MOOD.store(-1, Ordering::Relaxed);

    if let Ok(mut guard) = audio_cell().lock() {
        let now = std::time::Instant::now();
        *guard = Some(AudioEngine {
            _stream: Some(stream),
            mixer,
            cache,
            mix_freq,
            next_mood_at: now + std::time::Duration::from_secs(3),
            mood_rng: 0xA357_91D3,
            ui_click_buf: Arc::new(synth_ui_click()),
            step_stone_buf: Arc::new(synth_footstep(true)),
            step_earth_buf: Arc::new(synth_footstep(false)),
            last_step_at: now - std::time::Duration::from_secs(1),
            step_parity: false,
            load_tx,
            load_rx,
            pending_music_area: None,
        });
    }
    0
}

pub fn sound_exit() {
    LAST_ENV_MOOD.store(-1, Ordering::Relaxed);
    if let Ok(mut guard) = audio_cell().lock() {
        *guard = None;
    }
}

pub fn play_pak_sound(nr: i32, vol: i32, p: i32) {
    if APP.with_borrow(|app| app.enable_sound) == 0 || nr < 0 {
        return;
    }
    let vol = vol.clamp(-9999, 0);
    let p = p.clamp(-9999, 9999);
    let idx = nr as usize;

    let Ok(mut guard) = audio_cell().lock() else {
        return;
    };
    let Some(eng) = guard.as_mut() else {
        return;
    };
    eng.drain_loaded();

    if idx >= eng.cache.len() || eng.cache[idx].failed {
        return;
    }
    if eng.cache[idx].loaded {
        let freq = eng.cache[idx].freq;
        let samples = Arc::clone(&eng.cache[idx].samples);
        eng.start_voice(nr, vol, p, freq, samples);
        return;
    }
    if !eng.cache[idx].loading {
        eng.cache[idx].loading = true;
        if let Some(tx) = eng.load_tx.as_ref() {
            let _ = tx.send(AudioLoadReq::Sfx { nr: idx, vol, pan: p });
        }
    }
}

/// Play a subtle tactile medieval UI click when activating HUD buttons, tabs, or drawers.
pub fn play_ui_click() {
    if APP.with_borrow(|app| app.enable_sound) == 0 {
        return;
    }
    let Ok(mut guard) = audio_cell().lock() else {
        return;
    };
    let Some(eng) = guard.as_mut() else {
        return;
    };
    let jitter = pitch_jitter_factor(14, &mut eng.mood_rng);
    let step = (22050.0 / eng.mix_freq as f64) * jitter;
    let buf = Arc::clone(&eng.ui_click_buf);
    if let Ok(mut m) = eng.mixer.lock()
        && let Some(v) = m.voices.iter_mut().find(|v| !v.active)
    {
        v.nr = -1;
        v.samples = buf;
        v.pos = 0.0;
        v.step = step;
        v.gain_l = 0.32;
        v.gain_r = 0.32;
        v.lpf_state = 0.0;
        v.lpf_alpha = 1.0;
        v.active = true;
    };
}

/// Play a subtle grounded boot footstep synced to player walking steps (throttled & alternating L/R).
pub fn play_footstep() {
    if APP.with_borrow(|app| app.enable_sound) == 0 {
        return;
    }
    let Ok(mut guard) = audio_cell().lock() else {
        return;
    };
    let Some(eng) = guard.as_mut() else {
        return;
    };
    let now = std::time::Instant::now();
    if now.duration_since(eng.last_step_at) < std::time::Duration::from_millis(290) {
        return;
    }
    eng.last_step_at = now;
    eng.step_parity = !eng.step_parity;
    let jitter = pitch_jitter_factor(14, &mut eng.mood_rng);
    let step = (22050.0 / eng.mix_freq as f64) * jitter;
    let left_bias = if eng.step_parity { 1.08f32 } else { 0.92f32 };
    let right_bias = if eng.step_parity { 0.92f32 } else { 1.08f32 };

    if let Ok(mut m) = eng.mixer.lock() {
        let buf = if m.is_indoor {
            Arc::clone(&eng.step_stone_buf)
        } else {
            Arc::clone(&eng.step_earth_buf)
        };
        if let Some(v) = m.voices.iter_mut().find(|v| !v.active) {
            v.nr = -2;
            v.samples = buf;
            v.pos = 0.0;
            v.step = step;
            v.gain_l = 0.24 * left_bias;
            v.gain_r = 0.24 * right_bias;
            v.lpf_state = 0.0;
            v.lpf_alpha = 1.0;
            v.active = true;
        }
    };
}

pub fn sound_set_area_music(area_id: i32) {
    let Ok(mut guard) = audio_cell().lock() else {
        return;
    };
    let Some(eng) = guard.as_mut() else {
        return;
    };
    eng.drain_loaded();
    {
        if let Ok(mut m) = eng.mixer.lock() {
            let indoor = m.is_indoor;
            let night = m.is_night;
            m.ambient_score.set_mood(indoor, night, area_id);
            if m.music.active && m.music.area_id == area_id {
                return;
            }
        }
    }
    if eng.pending_music_area == Some(area_id) {
        return;
    }
    eng.pending_music_area = Some(area_id);
    if let Some(tx) = eng.load_tx.as_ref() {
        let _ = tx.send(AudioLoadReq::Music { area_id });
    }
}

pub fn sound_adjust_sfx_volume(delta_pct: i32) {
    set_sfx_vol(get_sfx_vol() + delta_pct);
}

pub fn sound_adjust_music_volume(delta_pct: i32) {
    set_music_vol(get_music_vol() + delta_pct);
}

pub fn sound_mood() {
    if APP.with_borrow(|app| app.enable_sound) == 0 {
        return;
    }
    let now = std::time::Instant::now();
    let (nr, vol, pan) = {
        let Ok(mut guard) = audio_cell().lock() else {
            return;
        };
        let Some(eng) = guard.as_mut() else {
            return;
        };
        eng.drain_loaded();
        if now < eng.next_mood_at {
            return;
        }
        let mut next_u32 = || {
            let mut x = eng.mood_rng;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            eng.mood_rng = x;
            x
        };
        let delay_ms = 5500 + (next_u32() % 8000) as u64;
        eng.next_mood_at = now + std::time::Duration::from_millis(delay_ms);

        let (indoor, is_night, sfx_vol) = eng
            .mixer
            .lock()
            .map(|m| (m.is_indoor, m.is_night, m.sfx_vol_pct))
            .unwrap_or((false, false, 0));
        if sfx_vol <= 0 {
            return;
        }
        // Real `assets/sound.pak` ambient clips (verified directly from archive):
        //   Day outdoor:   19, 20, 21 (birds)
        //   Night outdoor: 17, 18 (wind/owls), 24, 25 (crickets)
        //   Indoor/cave:   17, 18 (wind/howls), 38, 48 (cave rumbles)
        let pool: &[i32] = if indoor {
            &[17, 18, 38, 48]
        } else if is_night {
            &[17, 18, 24, 25]
        } else {
            &[19, 20, 21]
        };
        let sid = pool[(next_u32() as usize) % pool.len()];
        let vol = -1350 - (next_u32() % 500) as i32;
        let pan = ((next_u32() % 4401) as i32) - 2200;
        (sid, vol, pan)
    };
    play_pak_sound(nr, vol, pan);
}

pub fn sound_gc() {}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
