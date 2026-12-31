//! The sound studio of the built-in player: the level of each instrument,
//! and light effects.
//!
//! Spotify streams a finished mix, so the instruments are told apart by how
//! they sound, not by separate tracks: what is low and held is the bass,
//! what strikes is the drums, what is held in the middle of the stereo image
//! is the voice, and the rest is the rest. The four parts always add up to
//! the whole, so with every level at its middle nothing changes. It is an
//! estimate: some of an instrument stays in its neighbours.
//!
//! Every stage at rest costs nothing: its samples pass untouched.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

/// The parts of a song, in the order they are kept and shown.
pub const PARTS: usize = 4;
pub const VOICE: usize = 0;
pub const BASS: usize = 1;
pub const DRUMS: usize = 2;
pub const OTHER: usize = 3;
/// The loudest a part goes: half as loud again.
pub const MOST_LEVEL: f32 = 1.5;
/// How far the shelves go, in decibels.
pub const MOST_DB: f32 = 12.0;
/// How far the pitch moves either way, in semitones.
pub const MOST_SEMITONES: i8 = 6;

/// What the sound studio does, as kept in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// Off, the song plays as it is and every choice is kept.
    pub on: bool,
    /// The level of each part, 1 being its own.
    pub levels: [f32; PARTS],
    pub muted: [bool; PARTS],
    /// While any part is soloed, only the soloed ones play.
    pub solo: [bool; PARTS],
    /// More bass, in decibels.
    pub bass_db: f32,
    /// More treble, in decibels.
    pub clarity_db: f32,
    /// The stereo width: 0 is mono, 1 the song's own, 2 twice as wide.
    pub width: f32,
    /// How much of a room is heard, 0 to 1.
    pub room: f32,
    /// How far loud and quiet are brought together, 0 to 1.
    pub night: f32,
    /// A soft saturation, 0 to 1.
    pub warmth: f32,
    /// How muffled the sound is, 0 to 1.
    pub muffle: f32,
    /// How far the sound turns around the head, 0 to 1.
    pub spin: f32,
    /// How much of each side the other ear hears, as from speakers, 0 to 1.
    pub crossfeed: f32,
    /// The pitch, in semitones, the speed staying as it is.
    pub semitones: i8,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            on: true,
            levels: [1.0; PARTS],
            muted: [false; PARTS],
            solo: [false; PARTS],
            bass_db: 0.0,
            clarity_db: 0.0,
            width: 1.0,
            room: 0.0,
            night: 0.0,
            warmth: 0.0,
            muffle: 0.0,
            spin: 0.0,
            crossfeed: 0.0,
            semitones: 0,
        }
    }
}

impl Sound {
    /// The same within what the studio can do, whatever a file held.
    pub fn clamped(mut self) -> Self {
        let within = |value: f32, least: f32, most: f32, usual: f32| {
            if value.is_finite() {
                value.clamp(least, most)
            } else {
                usual
            }
        };
        for level in &mut self.levels {
            *level = within(*level, 0.0, MOST_LEVEL, 1.0);
        }
        self.bass_db = within(self.bass_db, 0.0, MOST_DB, 0.0);
        self.clarity_db = within(self.clarity_db, 0.0, MOST_DB, 0.0);
        self.width = within(self.width, 0.0, 2.0, 1.0);
        for amount in [
            &mut self.room,
            &mut self.night,
            &mut self.warmth,
            &mut self.muffle,
            &mut self.spin,
            &mut self.crossfeed,
        ] {
            *amount = within(*amount, 0.0, 1.0, 0.0);
        }
        self.semitones = self.semitones.clamp(-MOST_SEMITONES, MOST_SEMITONES);
        self
    }

    /// How loud each part plays once mutes and solos have spoken.
    pub fn heard(&self) -> [f32; PARTS] {
        let soloed = self.solo.contains(&true);
        std::array::from_fn(|part| {
            if self.muted[part] || (soloed && !self.solo[part]) {
                0.0
            } else {
                self.levels[part]
            }
        })
    }

    /// Whether the instruments play other than as they are.
    pub fn mixes(&self) -> bool {
        self.on && self.heard().iter().any(|level| (level - 1.0).abs() > 0.005)
    }

    /// Whether an effect is at work.
    pub fn shapes(&self) -> bool {
        self.on
            && (self.bass_db > 0.05
                || self.clarity_db > 0.05
                || (self.width - 1.0).abs() > 0.01
                || [
                    self.room,
                    self.night,
                    self.warmth,
                    self.muffle,
                    self.spin,
                    self.crossfeed,
                ]
                .iter()
                .any(|amount| *amount > 0.005))
    }

    /// Whether anything at all is changed.
    pub fn works(&self) -> bool {
        self.mixes() || self.shapes() || self.pitch() != 1.0
    }

    /// How much higher the sound is, 2 being an octave.
    pub fn pitch(&self) -> f32 {
        if self.on {
            2f32.powf(f32::from(self.semitones) / 12.0)
        } else {
            1.0
        }
    }

    /// Whether the voice is all that is silenced.
    pub fn is_karaoke(&self) -> bool {
        self.on && self.heard()[VOICE] == 0.0 && self.heard()[1..].iter().all(|level| *level > 0.0)
    }

    /// Without the voice, or with it again.
    pub fn toggle_karaoke(&mut self) {
        let was = self.is_karaoke();
        self.on = true;
        self.solo = [false; PARTS];
        self.muted[VOICE] = !was;
        if was && self.levels[VOICE] == 0.0 {
            self.levels[VOICE] = 1.0;
        }
    }

    /// Takes the levels of `preset`, leaving the effects.
    pub fn mix(&mut self, preset: &Mix) {
        self.on = true;
        self.levels = preset.levels;
        self.muted = [false; PARTS];
        self.solo = [false; PARTS];
    }

    /// Whether the levels are those of `preset`.
    pub fn is_mix(&self, preset: &Mix) -> bool {
        self.heard()
            .iter()
            .zip(preset.levels)
            .all(|(heard, level)| (heard - level).abs() < 0.005)
    }
}

/// Ready-made levels for the instruments.
pub struct Mix {
    pub name: &'static str,
    pub levels: [f32; PARTS],
}

/// Voice, bass, drums, the rest.
pub const MIXES: [Mix; 8] = [
    // Translators: a preset that plays every instrument as it is.
    Mix { name: "Original", levels: [1.0, 1.0, 1.0, 1.0] },
    Mix { name: "Karaoke", levels: [0.0, 1.0, 1.0, 1.0] },
    Mix { name: "Voice only", levels: [1.0, 0.0, 0.0, 0.0] },
    Mix { name: "Clear voice", levels: [1.4, 0.8, 0.75, 0.7] },
    Mix { name: "No drums", levels: [1.0, 1.0, 0.0, 1.0] },
    Mix { name: "No bass", levels: [1.0, 0.0, 1.0, 1.0] },
    Mix { name: "Drums and bass", levels: [0.0, 1.2, 1.2, 0.0] },
    Mix { name: "Big beat", levels: [0.9, 1.4, 1.4, 0.8] },
];

/// Ready-made effects, with the speed that goes with them.
pub struct Mood {
    pub name: &'static str,
    pub speed: f32,
    sound: fn(&mut Sound),
}

impl Mood {
    /// Replaces the effects by this mood's, leaving the instruments.
    pub fn apply(&self, sound: &mut Sound) {
        *sound = Sound {
            on: true,
            levels: sound.levels,
            muted: sound.muted,
            solo: sound.solo,
            ..Sound::default()
        };
        (self.sound)(sound);
    }

    /// Whether `sound` at `speed` has this mood's effects.
    pub fn is(&self, sound: &Sound, speed: f32) -> bool {
        let mut wanted = *sound;
        self.apply(&mut wanted);
        wanted == *sound && (speed - self.speed).abs() < 0.01
    }
}

pub const MOODS: [Mood; 9] = [
    // Translators: a preset without any sound effect.
    Mood { name: "No effect", speed: 1.0, sound: |_| {} },
    Mood { name: "Slowed and reverb", speed: 0.85, sound: |sound| {
        sound.semitones = -3;
        sound.room = 0.5;
        sound.muffle = 0.15;
    } },
    Mood { name: "Nightcore", speed: 1.2, sound: |sound| {
        sound.semitones = 3;
        sound.clarity_db = 2.0;
    } },
    Mood { name: "Concert", speed: 1.0, sound: |sound| {
        sound.room = 0.4;
        sound.width = 1.3;
        sound.bass_db = 3.0;
    } },
    Mood { name: "Night", speed: 1.0, sound: |sound| {
        sound.night = 0.8;
    } },
    Mood { name: "Lo-fi", speed: 1.0, sound: |sound| {
        sound.muffle = 0.55;
        sound.warmth = 0.5;
        sound.width = 0.7;
    } },
    Mood { name: "Sound that turns", speed: 1.0, sound: |sound| {
        sound.spin = 0.85;
        sound.room = 0.25;
    } },
    Mood { name: "Headphones", speed: 1.0, sound: |sound| {
        sound.crossfeed = 0.6;
        sound.bass_db = 1.5;
    } },
    Mood { name: "Big bass", speed: 1.0, sound: |sound| {
        sound.bass_db = 8.0;
        sound.warmth = 0.2;
    } },
];

/// How loud each part of the song is right now, for the studio's meters.
#[derive(Debug, Default)]
pub struct Meters([AtomicU32; PARTS]);

pub type SharedMeters = Arc<Meters>;

impl Meters {
    pub fn read(&self) -> [f32; PARTS] {
        std::array::from_fn(|part| f32::from_bits(self.0[part].load(Ordering::Relaxed)))
    }

    fn write(&self, levels: [f32; PARTS]) {
        for (slot, level) in self.0.iter().zip(levels) {
            slot.store(level.to_bits(), Ordering::Relaxed);
        }
    }
}

const WINDOW: usize = 2048;
const HOP: usize = WINDOW / 4;
const BINS: usize = WINDOW / 2 + 1;
/// How many windows the held part of a sound is looked for in, and how many
/// of them are still to be heard: a strike is only told from the start of a
/// note by what follows.
const HELD: usize = 19;
const AHEAD: usize = 7;
/// How many frames later the separated sound comes out.
const LATE: usize = WINDOW + AHEAD * HOP;
/// How many neighbouring bins a strike is looked for in.
const SPREAD: usize = 15;

/// A radix-2 transform of [`WINDOW`] complex values, its turns worked out
/// once.
struct Fourier {
    order: Vec<u16>,
    turns: Vec<(f32, f32)>,
}

impl Fourier {
    fn new() -> Self {
        let bits = WINDOW.trailing_zeros();
        Self {
            order: (0..WINDOW)
                .map(|at| ((at as u32).reverse_bits() >> (32 - bits)) as u16)
                .collect(),
            turns: (0..WINDOW / 2)
                .map(|at| {
                    let angle = -std::f64::consts::TAU * at as f64 / WINDOW as f64;
                    (angle.cos() as f32, angle.sin() as f32)
                })
                .collect(),
        }
    }

    /// In place; exchanging the two parts before and after goes back, times
    /// [`WINDOW`].
    fn run(&self, re: &mut [f32], im: &mut [f32]) {
        for (at, &to) in self.order.iter().enumerate() {
            let to = usize::from(to);
            if at < to {
                re.swap(at, to);
                im.swap(at, to);
            }
        }
        let mut half = 1;
        while half < WINDOW {
            let stride = WINDOW / (2 * half);
            let blocks = re
                .chunks_exact_mut(2 * half)
                .zip(im.chunks_exact_mut(2 * half));
            for (re, im) in blocks {
                let (re_low, re_high) = re.split_at_mut(half);
                let (im_low, im_high) = im.split_at_mut(half);
                for at in 0..half {
                    let (cos, sin) = self.turns[at * stride];
                    let turned_re = re_high[at] * cos - im_high[at] * sin;
                    let turned_im = re_high[at] * sin + im_high[at] * cos;
                    re_high[at] = re_low[at] - turned_re;
                    im_high[at] = im_low[at] - turned_im;
                    re_low[at] += turned_re;
                    im_low[at] += turned_im;
                }
            }
            half *= 2;
        }
    }
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn middle<const N: usize>(mut values: [f32; N]) -> f32 {
    *values.select_nth_unstable_by(N / 2, f32::total_cmp).1
}

/// How much later the instruments come out than they went in.
pub const DELAY_MS: f64 = LATE as f64 * 1_000.0 / 44_100.0;

/// Tells the parts of a song apart and plays each at its level, [`LATE`]
/// frames late.
struct Separator {
    fourier: Fourier,
    hann: Vec<f32>,
    /// How much of each bin is low enough to be the bass, and how much can
    /// be a voice.
    low: Vec<f32>,
    vocal: Vec<f32>,
    /// The last [`WINDOW`] frames, the oldest at `at`.
    left: Vec<f32>,
    right: Vec<f32>,
    at: usize,
    /// Frames since the last window.
    fresh: usize,
    /// The windows added up so far, the next frame out at `at`.
    out_left: Vec<f32>,
    out_right: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    /// The windows that wait for what follows them.
    waiting: VecDeque<(Vec<f32>, Vec<f32>)>,
    /// The loudness of each bin over the last windows, and now.
    held: Vec<[f32; HELD]>,
    turn: usize,
    loud: Vec<f32>,
    /// Each bin's level, eased from one window to the next.
    gains: Vec<f32>,
    meters: SharedMeters,
    shown: [f32; PARTS],
}

impl Separator {
    fn new(meters: SharedMeters, rate: f32) -> Self {
        let hertz = |bin: usize| bin as f32 * rate / WINDOW as f32;
        Self {
            fourier: Fourier::new(),
            hann: (0..WINDOW)
                .map(|at| {
                    let angle = std::f32::consts::TAU * at as f32 / WINDOW as f32;
                    0.5 - 0.5 * angle.cos()
                })
                .collect(),
            low: (0..BINS).map(|bin| 1.0 - smooth(140.0, 300.0, hertz(bin))).collect(),
            vocal: (0..BINS)
                .map(|bin| {
                    smooth(110.0, 220.0, hertz(bin)) * (1.0 - smooth(9_000.0, 14_000.0, hertz(bin)))
                })
                .collect(),
            left: vec![0.0; WINDOW],
            right: vec![0.0; WINDOW],
            at: 0,
            fresh: 0,
            out_left: vec![0.0; WINDOW],
            out_right: vec![0.0; WINDOW],
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
            waiting: (0..AHEAD).map(|_| (vec![0.0; WINDOW], vec![0.0; WINDOW])).collect(),
            held: vec![[0.0; HELD]; BINS],
            turn: 0,
            loud: vec![0.0; BINS],
            gains: vec![1.0; BINS],
            meters,
            shown: [0.0; PARTS],
        }
    }

    fn frame(&mut self, frame: &mut [f64], levels: &[f32; PARTS]) {
        self.left[self.at] = frame[0] as f32;
        self.right[self.at] = frame[1] as f32;
        frame[0] = f64::from(std::mem::take(&mut self.out_left[self.at]));
        frame[1] = f64::from(std::mem::take(&mut self.out_right[self.at]));
        self.at = (self.at + 1) % WINDOW;
        self.fresh += 1;
        if self.fresh == HOP {
            self.fresh = 0;
            self.window(levels);
        }
    }

    fn window(&mut self, levels: &[f32; PARTS]) {
        // Both channels at once: the left as the real part, the right as the
        // imaginary one. A gain that is the same for a bin and its mirror
        // applies to both.
        for at in 0..WINDOW {
            let from = (self.at + at) % WINDOW;
            self.re[at] = self.left[from] * self.hann[at];
            self.im[at] = self.right[from] * self.hann[at];
        }
        self.fourier.run(&mut self.re, &mut self.im);

        // How loud each bin is.
        for (bin, held) in self.held.iter_mut().enumerate() {
            let mirror = (WINDOW - bin) % WINDOW;
            let (a, b) = (self.re[bin], self.im[bin]);
            let (c, d) = (self.re[mirror], self.im[mirror]);
            held[self.turn] = (0.5 * (a * a + b * b + c * c + d * d)).sqrt();
        }
        self.turn = (self.turn + 1) % HELD;
        // The window to hear now is one from a moment ago.
        self.waiting.push_back((std::mem::take(&mut self.re), std::mem::take(&mut self.im)));
        (self.re, self.im) = self.waiting.pop_front().unwrap_or_default();
        let current = (self.turn + HELD - 1 - AHEAD) % HELD;

        // How far both sides agree on each bin.
        let mut centred = [0.0f32; BINS];
        for bin in 0..BINS {
            let mirror = (WINDOW - bin) % WINDOW;
            let (a, b) = (self.re[bin], self.im[bin]);
            let (c, d) = (self.re[mirror], -self.im[mirror]);
            let (left_re, left_im) = (0.5 * (a + c), 0.5 * (b + d));
            let (right_re, right_im) = (0.5 * (b - d), 0.5 * (c - a));
            let power = left_re * left_re + left_im * left_im + right_re * right_re + right_im * right_im;
            let shared = 2.0 * (left_re * right_re + left_im * right_im);
            self.loud[bin] = self.held[bin][current];
            centred[bin] = smooth(0.85, 0.99, shared / (power + 1e-9));
        }

        let mut heard = [0.0f32; PARTS];
        for bin in 0..BINS {
            // Held sounds are a level line over time, strikes over pitch.
            let held = middle(self.held[bin]);
            let first = bin.saturating_sub(SPREAD / 2).min(BINS - SPREAD);
            let struck = middle::<SPREAD>(std::array::from_fn(|near| self.loud[first + near]));
            // Low strikes stand on too few bins to be told by their neighbours,
            // only by how soon they are gone.
            let gone = (self.loud[bin] - held).max(0.0) * self.low[bin] * 1.4;
            let struck = struck * (1.0 - self.low[bin]) + gone;
            let (held, struck) = (held * held, struck * struck);
            let strike = struck / (held + struck + 1e-9);
            // A drum rings on under the bass, so less is asked of low ones.
            let low = self.low[bin];
            let drums = smooth(0.4 - 0.3 * low, 0.85 - 0.25 * low, strike);
            let bass = self.low[bin] * (1.0 - drums);
            let left = 1.0 - drums - bass;
            let voice = left * centred[bin] * self.vocal[bin];
            let parts = [voice, bass, drums, left - voice];
            let gain: f32 = parts.iter().zip(levels).map(|(part, level)| part * level).sum();
            // Quick to rise, slower to fall, or lone bins twitter.
            let ease = if gain > self.gains[bin] { 0.7 } else { 0.45 + 0.25 * low };
            self.gains[bin] += (gain - self.gains[bin]) * ease;
            let power = self.loud[bin] * self.loud[bin];
            for ((heard, part), level) in heard.iter_mut().zip(parts).zip(levels) {
                *heard += power * part * level * level;
            }
        }
        for (shown, heard) in self.shown.iter_mut().zip(heard) {
            let level = (heard.sqrt() / WINDOW as f32 * 6.0).min(1.0).sqrt();
            *shown = level.max(*shown * 0.88);
        }
        self.meters.write(self.shown);

        for bin in 0..BINS {
            let gain = self.gains[bin];
            self.re[bin] *= gain;
            self.im[bin] *= gain;
            if bin > 0 && bin < WINDOW / 2 {
                self.re[WINDOW - bin] *= gain;
                self.im[WINDOW - bin] *= gain;
            }
        }
        // Back again, by the same transform with the parts exchanged. Four
        // squared Hann windows a quarter apart add up to 1.5.
        self.fourier.run(&mut self.im, &mut self.re);
        let scale = 1.0 / (WINDOW as f32 * 1.5);
        for at in 0..WINDOW {
            let to = (self.at + at) % WINDOW;
            self.out_left[to] += self.re[at] * self.hann[at] * scale;
            self.out_right[to] += self.im[at] * self.hann[at] * scale;
        }
    }
}

/// A second-order filter for one channel.
#[derive(Clone, Copy, Debug, Default)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Filter {
    /// Takes the shape of `other` without forgetting the sound.
    fn reshape(&mut self, other: Self) {
        self.b = other.b;
        self.a = other.a;
    }

    /// A shelf after the Audio EQ Cookbook, its slope 1.
    fn shelf(hertz: f64, gain_db: f64, rate: f64, high: bool) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let (sin, cos) = (std::f64::consts::TAU * hertz / rate).sin_cos();
        let slope = 2.0 * a.sqrt() * sin / 2.0 * std::f64::consts::SQRT_2;
        // The high shelf is the low one with the cosine's sign turned.
        let sign = if high { -1.0 } else { 1.0 };
        let cos = cos * sign;
        let a0 = (a + 1.0) + (a - 1.0) * cos + slope;
        Self {
            b: [
                a * ((a + 1.0) - (a - 1.0) * cos + slope) / a0,
                sign * 2.0 * a * ((a - 1.0) - (a + 1.0) * cos) / a0,
                a * ((a + 1.0) - (a - 1.0) * cos - slope) / a0,
            ],
            a: [
                sign * -2.0 * ((a - 1.0) + (a + 1.0) * cos) / a0,
                ((a + 1.0) + (a - 1.0) * cos - slope) / a0,
            ],
            ..Self::default()
        }
    }

    fn low_pass(hertz: f64, rate: f64) -> Self {
        let (sin, cos) = (std::f64::consts::TAU * hertz.min(rate * 0.45) / rate).sin_cos();
        let alpha = sin / std::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        Self {
            b: [(1.0 - cos) / 2.0 / a0, (1.0 - cos) / a0, (1.0 - cos) / 2.0 / a0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            ..Self::default()
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// A line of samples that come back after its length.
struct Delay {
    kept: Vec<f64>,
    at: usize,
}

impl Delay {
    fn new(length: usize) -> Self {
        Self { kept: vec![0.0; length.max(1)], at: 0 }
    }

    fn oldest(&self) -> f64 {
        self.kept[self.at]
    }

    fn push(&mut self, sample: f64) {
        self.kept[self.at] = sample;
        self.at = (self.at + 1) % self.kept.len();
    }
}

/// A small room after Schroeder and Moorer: echoes that dull as they repeat,
/// then two stages that blur them.
struct Room {
    combs: Vec<(Delay, f64)>,
    blurs: Vec<Delay>,
}

impl Room {
    fn new(rate: f64, apart: f64) -> Self {
        let length = |samples: f64| ((samples + apart) * rate / 44_100.0) as usize;
        Self {
            combs: [1116.0, 1277.0, 1422.0, 1617.0]
                .map(|samples| (Delay::new(length(samples)), 0.0))
                .into(),
            blurs: [556.0, 225.0].map(|samples| Delay::new(length(samples))).into(),
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        const BACK: f64 = 0.84;
        const DULL: f64 = 0.25;
        let mut out = 0.0;
        for (delay, dulled) in &mut self.combs {
            let echo = delay.oldest();
            // The tiny offset keeps a fading tail out of the slow subnormals.
            *dulled = echo * (1.0 - DULL) + *dulled * DULL + 1e-20;
            delay.push(x + *dulled * BACK);
            out += echo;
        }
        for blur in &mut self.blurs {
            let echo = blur.oldest();
            blur.push(out + echo * 0.5);
            out = echo - out * 0.5;
        }
        out
    }
}

/// The effects, one after the other, on the player's thread.
struct Effects {
    rate: f64,
    bass: [Filter; 2],
    clarity: [Filter; 2],
    muffle: [Filter; 2],
    /// What the other ear hears of each side.
    shadow: [Filter; 2],
    late: [Delay; 2],
    rooms: Option<[Room; 2]>,
    loudness: f64,
    phase: f64,
}

impl Effects {
    fn new(rate: f64) -> Self {
        let late = || Delay::new((rate * 0.000_3) as usize);
        Self {
            rate,
            bass: Default::default(),
            clarity: Default::default(),
            muffle: Default::default(),
            shadow: [Filter::low_pass(700.0, rate); 2],
            late: [late(), late()],
            rooms: None,
            loudness: 0.0,
            phase: 0.0,
        }
    }

    fn shape(&mut self, sound: &Sound) {
        let muffled = 18_000.0 * (1_400.0f64 / 18_000.0).powf(f64::from(sound.muffle));
        for side in 0..2 {
            self.bass[side].reshape(Filter::shelf(110.0, sound.bass_db.into(), self.rate, false));
            self.clarity[side]
                .reshape(Filter::shelf(6_500.0, sound.clarity_db.into(), self.rate, true));
            self.muffle[side].reshape(Filter::low_pass(muffled, self.rate));
        }
        if sound.room <= 0.005 {
            self.rooms = None;
        } else if self.rooms.is_none() {
            self.rooms = Some([Room::new(self.rate, 0.0), Room::new(self.rate, 23.0)]);
        }
    }

    fn run(&mut self, samples: &mut [f64], sound: &Sound) {
        let amount = f64::from;
        let (attack, release) = (
            (-1.0 / (0.004 * self.rate)).exp(),
            (-1.0 / (0.25 * self.rate)).exp(),
        );
        for frame in samples.as_chunks_mut::<2>().0 {
            let mut sides = *frame;
            for (side, sample) in sides.iter_mut().enumerate() {
                if sound.bass_db > 0.05 {
                    *sample = self.bass[side].run(*sample);
                }
                if sound.clarity_db > 0.05 {
                    *sample = self.clarity[side].run(*sample);
                }
                if sound.warmth > 0.005 {
                    // Rounds the peaks and leaves the quiet as it is.
                    let drive = 1.0 + 2.0 * amount(sound.warmth);
                    *sample = (*sample * drive).tanh() / drive.sqrt();
                }
                if sound.muffle > 0.005 {
                    *sample = self.muffle[side].run(*sample);
                }
            }
            if (sound.width - 1.0).abs() > 0.01 {
                let middle = (sides[0] + sides[1]) / 2.0;
                let apart = (sides[0] - sides[1]) / 2.0 * amount(sound.width);
                sides = [middle + apart, middle - apart];
            }
            if sound.crossfeed > 0.005 {
                let share = 0.5 * amount(sound.crossfeed);
                let across = [
                    self.shadow[0].run(self.late[1].oldest()),
                    self.shadow[1].run(self.late[0].oldest()),
                ];
                self.late[0].push(sides[0]);
                self.late[1].push(sides[1]);
                for (sample, across) in sides.iter_mut().zip(across) {
                    *sample = (*sample + across * share) / (1.0 + share * 0.5);
                }
            }
            if let Some(rooms) = &mut self.rooms {
                let share = amount(sound.room);
                let into = (sides[0] + sides[1]) * 0.12;
                for (sample, room) in sides.iter_mut().zip(rooms) {
                    *sample = *sample * (1.0 - share * 0.35) + room.run(into) * share;
                }
            }
            if sound.spin > 0.005 {
                // Once around in ten seconds.
                self.phase = (self.phase + 0.1 / self.rate).fract();
                let turn = (self.phase * std::f64::consts::TAU).sin() * amount(sound.spin);
                let middle = (sides[0] + sides[1]) / 2.0;
                let near = amount(sound.spin) * 0.6;
                for (sample, sign) in sides.iter_mut().zip([-1.0, 1.0]) {
                    let gain = ((1.0 + sign * turn) / 2.0).sqrt() * std::f64::consts::SQRT_2;
                    *sample = (*sample * (1.0 - near) + middle * near) * gain;
                }
            }
            if sound.night > 0.005 {
                let loud = sides[0].abs().max(sides[1].abs());
                let ease = if loud > self.loudness { attack } else { release };
                self.loudness = loud + (self.loudness - loud) * ease;
                // Everything moves towards one loudness, silence excepted.
                const TARGET: f64 = 0.25;
                let gain = (TARGET / self.loudness.max(0.02)).powf(0.6 * amount(sound.night));
                for sample in &mut sides {
                    *sample *= gain;
                }
            }
            *frame = sides;
        }
    }
}

/// The whole studio on the player's thread.
pub struct Processor {
    rate: u32,
    meters: SharedMeters,
    applied: Sound,
    separator: Option<Separator>,
    effects: Option<Effects>,
    /// Whether nothing has played yet, so there is nothing to blend with.
    fresh: bool,
    /// The frames since the separator came. The song goes on without it until
    /// it has something to play, then turns into its sound.
    joined: usize,
    /// The frames left before it goes, while its sound turns back.
    leaving: usize,
}

/// How long one sound takes to turn into the other.
const BLEND: usize = 1_800;

impl Processor {
    pub fn new(meters: SharedMeters, rate: u32) -> Self {
        Self {
            rate,
            meters,
            applied: Sound::default(),
            separator: None,
            effects: None,
            fresh: true,
            joined: 0,
            leaving: 0,
        }
    }

    /// Forgets the sound so far, as after a jump in the song.
    pub fn reset(&mut self) {
        self.separator = None;
        self.effects = None;
        self.applied = Sound::default();
        self.fresh = true;
        self.leaving = 0;
        self.meters.write([0.0; PARTS]);
    }

    /// Runs interleaved stereo samples through the studio, in place.
    pub fn process(&mut self, samples: &mut [f64], sound: &Sound) {
        if *sound != self.applied || (sound.shapes() && self.effects.is_none()) {
            self.take_up(sound);
        }
        self.fresh = false;
        if let Some(separator) = &mut self.separator {
            let levels = sound.heard();
            let goes = !sound.mixes();
            for frame in samples.as_chunks_mut::<2>().0 {
                let song = *frame;
                separator.frame(frame, &levels);
                let share = if goes {
                    self.leaving = self.leaving.saturating_sub(1);
                    self.leaving as f64 / BLEND as f64
                } else if self.joined < LATE + BLEND {
                    self.joined += 1;
                    self.joined.saturating_sub(LATE) as f64 / BLEND as f64
                } else {
                    1.0
                };
                if share < 1.0 {
                    for (heard, song) in frame.iter_mut().zip(song) {
                        *heard = *heard * share + song * (1.0 - share);
                    }
                }
            }
            if goes && self.leaving == 0 {
                self.separator = None;
                self.meters.write([0.0; PARTS]);
            }
        }
        if let Some(effects) = &mut self.effects {
            effects.run(samples, sound);
        }
    }

    fn take_up(&mut self, sound: &Sound) {
        self.applied = *sound;
        if !sound.mixes() {
            if self.separator.is_some() && self.leaving == 0 {
                self.leaving = self.joined.saturating_sub(LATE).min(BLEND);
            }
        } else if self.separator.is_none() {
            self.separator = Some(Separator::new(Arc::clone(&self.meters), self.rate as f32));
            self.joined = if self.fresh { LATE + BLEND } else { 0 };
        } else if self.leaving > 0 {
            // Back before it was gone.
            self.joined = LATE + self.leaving;
            self.leaving = 0;
        }
        if sound.shapes() {
            self.effects
                .get_or_insert_with(|| Effects::new(f64::from(self.rate)))
                .shape(sound);
        } else {
            self.effects = None;
        }
    }
}

/// Moves the pitch of what a time stretcher has made longer or shorter, by
/// reading it faster or slower.
pub struct Reader {
    kept: VecDeque<[f32; 2]>,
    /// Where the next frame is read, from the second one kept.
    at: f64,
}

impl Reader {
    pub fn new() -> Self {
        Self {
            kept: VecDeque::from([[0.0; 2]; 3]),
            at: 0.0,
        }
    }

    /// Reads stereo `samples` `step` frames at a time, along a curve through
    /// each four neighbours.
    pub fn process(&mut self, samples: &[f32], step: f64) -> Vec<f32> {
        self.kept.extend(samples.as_chunks::<2>().0);
        let mut out = Vec::with_capacity((samples.len() as f64 / step) as usize + 8);
        while self.at as usize + 3 < self.kept.len() {
            let first = self.at as usize;
            let t = (self.at - first as f64) as f32;
            for side in 0..2 {
                let [a, b, c, d] =
                    std::array::from_fn(|near| self.kept[first + near][side]);
                let curve = 0.5
                    * (2.0 * b
                        + (c - a) * t
                        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                        + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                out.push(curve);
            }
            self.at += step;
        }
        let read = (self.at as usize).min(self.kept.len());
        self.kept.drain(..read);
        self.at -= read as f64;
        out
    }
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;

    fn play(sound: Sound, frames: usize, make: impl Fn(f64, usize) -> [f64; 2]) -> Vec<[f64; 2]> {
        let mut processor = Processor::new(Arc::default(), RATE as u32);
        let mut samples: Vec<f64> = (0..frames)
            .flat_map(|at| make(at as f64 / RATE, at))
            .collect();
        for packet in samples.chunks_mut(1_000) {
            processor.process(packet, &sound);
        }
        samples.as_chunks::<2>().0.to_vec()
    }

    fn sine(hertz: f64, time: f64) -> f64 {
        (std::f64::consts::TAU * hertz * time).sin() * 0.3
    }

    fn loudness(frames: &[[f64; 2]]) -> f64 {
        let steady = &frames[frames.len() / 2..];
        (steady.iter().map(|[l, r]| l * l + r * r).sum::<f64>() / steady.len() as f64).sqrt()
    }

    fn mix(levels: [f32; PARTS]) -> Sound {
        Sound { levels, ..Sound::default() }
    }

    #[test]
    fn at_rest_every_sample_passes_untouched() {
        let made = |time: f64, _| [sine(440.0, time), sine(660.0, time)];
        for sound in [Sound::default(), Sound { on: false, room: 1.0, levels: [0.0; 4], ..Sound::default() }] {
            assert!(!sound.works());
            for (at, frame) in play(sound, 5_000, made).iter().enumerate() {
                assert_eq!(*frame, made(at as f64 / RATE, at));
            }
        }
    }

    #[test]
    fn the_parts_add_up_to_the_song() {
        // All parts at the same level is that level, whatever goes where.
        let made = |time: f64, at: usize| {
            let click = if at % 11_025 < 60 { 0.4 } else { 0.0 };
            [
                sine(70.0, time) + sine(500.0, time) + click,
                sine(70.0, time) + sine(900.0, time) + click,
            ]
        };
        let out = play(mix([0.5; 4]), 40_000, made);
        for at in 12_000..39_000 {
            let was = made((at - LATE) as f64 / RATE, at - LATE);
            assert!((out[at][0] - was[0] * 0.5).abs() < 0.002, "{at}");
            assert!((out[at][1] - was[1] * 0.5).abs() < 0.002, "{at}");
        }
    }

    #[test]
    fn each_level_reaches_its_own_kind_of_sound() {
        let voice = |time: f64, _: usize| [sine(700.0, time); 2];
        let bass = |time: f64, _: usize| [sine(80.0, time); 2];
        let aside = |time: f64, _: usize| [sine(700.0, time), 0.0];
        let whole = loudness(&play(Sound::default(), 60_000, voice));
        let without = |part: usize| {
            let mut levels = [1.0; PARTS];
            levels[part] = 0.0;
            mix(levels)
        };
        assert!(loudness(&play(without(VOICE), 60_000, voice)) < whole * 0.1);
        assert!(loudness(&play(without(BASS), 60_000, voice)) > whole * 0.9);
        assert!(loudness(&play(without(BASS), 60_000, bass)) < whole * 0.1);
        assert!(loudness(&play(without(VOICE), 60_000, bass)) > whole * 0.9);
        let beside = loudness(&play(Sound::default(), 60_000, aside));
        assert!(loudness(&play(without(VOICE), 60_000, aside)) > beside * 0.9);
        assert!(loudness(&play(without(OTHER), 60_000, aside)) < beside * 0.1);
    }

    #[test]
    fn strikes_follow_the_drums() {
        // Short bursts of noise twice a second.
        let strikes = |_: f64, at: usize| {
            let since = at % 22_050;
            let noise = ((at as u32).wrapping_mul(2_654_435_761) >> 16) as f64 / 32_768.0 - 1.0;
            [if since < 900 { noise * 0.5 } else { 0.0 }; 2]
        };
        let whole = loudness(&play(Sound::default(), 120_000, strikes));
        let without = loudness(&play(mix([1.0, 1.0, 0.0, 1.0]), 120_000, strikes));
        let alone = loudness(&play(mix([0.0, 0.0, 1.0, 0.0]), 120_000, strikes));
        assert!(without < whole * 0.5, "{without} of {whole}");
        assert!(alone > whole * 0.7, "{alone} of {whole}");
    }

    #[test]
    fn coming_and_going_leaves_no_hole() {
        let mut processor = Processor::new(Arc::default(), RATE as u32);
        let noise = |at: usize| f64::from((at as u32).wrapping_mul(2_654_435_761) >> 16) / 32_768.0 - 1.0;
        let mut heard = Vec::new();
        for packet in 0..120 {
            // On, off, and on again before it is gone.
            let on = (30..60).contains(&packet) || packet >= 61;
            let sound = if on { mix([1.0, 1.0, 1.0, 0.9]) } else { Sound::default() };
            let mut samples: Vec<f64> =
                (0..1_000).map(|at| noise(packet * 500 + at / 2) * 0.3).collect();
            processor.process(&mut samples, &sound);
            heard.extend(samples.as_chunks::<2>().0.to_vec());
        }
        let usual = loudness(&heard[..14_000]);
        for (block, frames) in heard.chunks(441).enumerate() {
            let level = loudness(frames);
            assert!(level > usual * 0.5 && level < usual * 1.4, "block {block}: {level} of {usual}");
        }
    }

    #[test]
    fn mute_and_solo_decide_what_is_heard() {
        let mut sound = mix([1.0, 0.8, 1.2, 1.0]);
        sound.muted[DRUMS] = true;
        assert_eq!(sound.heard(), [1.0, 0.8, 0.0, 1.0]);
        sound.solo[BASS] = true;
        sound.solo[DRUMS] = true;
        assert_eq!(sound.heard(), [0.0, 0.8, 0.0, 0.0]);
    }

    #[test]
    fn karaoke_comes_and_goes_and_keeps_the_other_levels() {
        let mut sound = mix([1.0, 1.2, 1.0, 0.7]);
        sound.toggle_karaoke();
        assert!(sound.is_karaoke());
        sound.toggle_karaoke();
        assert_eq!(sound, mix([1.0, 1.2, 1.0, 0.7]));
        sound.mix(&MIXES[1]);
        assert!(sound.is_karaoke() && sound.is_mix(&MIXES[1]));
        sound.toggle_karaoke();
        assert_eq!(sound.heard()[VOICE], 1.0);
    }

    #[test]
    fn a_mood_leaves_the_instruments_and_is_recognised() {
        for mood in &MOODS {
            let mut sound = mix([0.0, 1.0, 1.0, 1.0]);
            mood.apply(&mut sound);
            assert_eq!(sound.levels[VOICE], 0.0, "{}", mood.name);
            assert_eq!(sound, sound.clamped(), "{}", mood.name);
            assert_eq!(
                MOODS.iter().position(|other| other.is(&sound, mood.speed)),
                MOODS.iter().position(|other| other.name == mood.name)
            );
        }
    }

    #[test]
    fn every_effect_stays_finite_and_of_a_sane_loudness() {
        let made = |time: f64, _| [sine(90.0, time) * 2.0 + sine(3_000.0, time), sine(440.0, time) * 2.0];
        let whole = loudness(&play(Sound::default(), 90_000, made));
        let full = Sound {
            bass_db: MOST_DB,
            clarity_db: MOST_DB,
            width: 2.0,
            room: 1.0,
            night: 1.0,
            warmth: 1.0,
            muffle: 0.5,
            spin: 1.0,
            crossfeed: 1.0,
            ..Sound::default()
        };
        let one = |change: fn(&mut Sound)| {
            let mut sound = Sound::default();
            change(&mut sound);
            sound
        };
        for sound in [
            full,
            one(|sound| sound.room = 1.0),
            one(|sound| sound.night = 1.0),
            one(|sound| sound.warmth = 1.0),
            one(|sound| sound.muffle = 1.0),
            one(|sound| sound.spin = 1.0),
            one(|sound| sound.crossfeed = 1.0),
        ] {
            assert!(sound.shapes());
            let out = play(sound, 90_000, made);
            assert!(out.iter().flatten().all(|sample| sample.is_finite()));
            let heard = loudness(&out);
            assert!(heard > whole * 0.2 && heard < whole * 5.0, "{sound:?}: {heard} of {whole}");
        }
    }

    #[test]
    fn the_shelves_lift_their_own_end() {
        let lift = |sound: Sound, hertz: f64| {
            let made = move |time: f64, _: usize| [sine(hertz, time); 2];
            loudness(&play(sound, 60_000, made)) / loudness(&play(Sound::default(), 60_000, made))
        };
        let bass = Sound { bass_db: 12.0, ..Sound::default() };
        assert!((3.5..4.2).contains(&lift(bass, 35.0)));
        assert!((0.97..1.05).contains(&lift(bass, 3_000.0)));
        let clarity = Sound { clarity_db: 12.0, ..Sound::default() };
        assert!((3.4..4.2).contains(&lift(clarity, 15_000.0)));
        assert!((0.97..1.05).contains(&lift(clarity, 300.0)));
    }

    #[test]
    fn night_brings_loud_and_quiet_together() {
        let night = Sound { night: 1.0, ..Sound::default() };
        let quiet = |time: f64, _: usize| [sine(440.0, time) * 0.2; 2];
        let loud = |time: f64, _: usize| [sine(440.0, time) * 3.0; 2];
        let apart = loudness(&play(night, 60_000, loud)) / loudness(&play(night, 60_000, quiet));
        assert!(apart < 5.0, "15 times apart before, {apart} after");
    }

    #[test]
    fn a_file_out_of_range_is_brought_back() {
        let read: Sound = serde_json::from_str(r#"{"levels":[9,-1,1,1],"room":7,"semitones":50}"#).unwrap();
        let sound = read.clamped();
        assert_eq!(sound.levels, [MOST_LEVEL, 0.0, 1.0, 1.0]);
        assert_eq!((sound.room, sound.semitones, sound.width), (1.0, MOST_SEMITONES, 1.0));
    }

    #[test]
    fn reading_faster_raises_the_pitch_and_shortens() {
        let made: Vec<f32> = (0..44_100)
            .flat_map(|at| [sine(400.0, f64::from(at) / RATE) as f32; 2])
            .collect();
        let mut reader = Reader::new();
        let out: Vec<f32> = made
            .chunks(700)
            .flat_map(|packet| reader.process(packet, 1.5))
            .collect();
        let frames = out.as_chunks::<2>().0;
        assert!((frames.len() as i64 - 29_400).abs() < 8);
        let rises = frames.windows(2).filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0).count();
        assert!((398..=402).contains(&rises), "{rises} waves over the same count");
    }

    /// Prints what the studio costs, for `cargo test --release -- --ignored`.
    #[test]
    #[ignore = "a measurement"]
    fn cost() {
        let made = |time: f64, _| [sine(90.0, time), sine(440.0, time)];
        for (name, sound) in [
            ("instruments", mix([0.0, 1.0, 1.0, 1.0])),
            ("effects", Sound { room: 0.5, bass_db: 6.0, spin: 0.5, night: 0.5, ..Sound::default() }),
        ] {
            let started = std::time::Instant::now();
            play(sound, 44_100 * 60, made);
            println!("{name}: {:.2}% of a core", started.elapsed().as_secs_f64() / 60.0 * 100.0);
        }
    }
}
