use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const EQ_FREQS: [f64; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_LABELS: [&str; 10] = ["31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];

pub struct SharedAudioState {
    pub eq_enabled: AtomicBool,
    pub preamp_cd_db: AtomicI32,
    pub bass_cd_db: AtomicI32,
    pub treble_cd_db: AtomicI32,
    pub bands_cd_db: [AtomicI32; 10],
    pub version: AtomicU64,
    pub peak_level: AtomicU32,
}

impl SharedAudioState {
    pub fn new() -> Self {
        Self {
            eq_enabled: AtomicBool::new(true),
            preamp_cd_db: AtomicI32::new(0),
            bass_cd_db: AtomicI32::new(0),
            treble_cd_db: AtomicI32::new(0),
            bands_cd_db: std::array::from_fn(|_| AtomicI32::new(0)),
            version: AtomicU64::new(1),
            peak_level: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    pub fn bump(&self) {
        self.version.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 }
    }
}

impl BiquadCoeffs {
    fn peaking(freq: f64, sr: f64, q: f64, db_gain: f64) -> Self {
        if db_gain.abs() < 0.05 || freq >= sr * 0.48 {
            return Self::default();
        }
        let a = 10.0_f64.powf(db_gain / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let alpha = w0.sin() / (2.0 * q);
        let cos_w0 = w0.cos();

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }

    fn low_shelf(freq: f64, sr: f64, db_gain: f64) -> Self {
        if db_gain.abs() < 0.05 {
            return Self::default();
        }
        let a = 10.0_f64.powf(db_gain / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }

    fn high_shelf(freq: f64, sr: f64, db_gain: f64) -> Self {
        if db_gain.abs() < 0.05 {
            return Self::default();
        }
        let a = 10.0_f64.powf(db_gain / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub struct PowerampDsp<S> {
    inner: S,
    shared: Arc<SharedAudioState>,
    coeffs: [BiquadCoeffs; 12],
    states: Vec<[BiquadState; 12]>,
    preamp_gain: f64,
    eq_enabled: bool,
    last_version: u64,
    last_sr: u32,
    sample_counter: u32,
    channel_idx: usize,
    peak_acc: f64,
}

impl<S: Source<Item = Sample>> PowerampDsp<S> {
    pub fn new(inner: S, shared: Arc<SharedAudioState>) -> Self {
        let ch = inner.channels().get() as usize;
        let sr = inner.sample_rate().get();
        let mut dsp = Self {
            inner,
            shared,
            coeffs: [BiquadCoeffs::default(); 12],
            states: vec![[BiquadState::default(); 12]; ch.max(1)],
            preamp_gain: 1.0,
            eq_enabled: true,
            last_version: 0,
            last_sr: 0,
            sample_counter: 0,
            channel_idx: 0,
            peak_acc: 0.0,
        };
        dsp.update_params(sr);
        dsp
    }

    fn update_params(&mut self, sr: u32) {
        let sr_f = sr as f64;
        self.eq_enabled = self.shared.eq_enabled.load(Ordering::Relaxed);
        let preamp_db = self.shared.preamp_cd_db.load(Ordering::Relaxed) as f64 / 100.0;
        self.preamp_gain = 10.0_f64.powf(preamp_db / 20.0);

        for i in 0..10 {
            let db = self.shared.bands_cd_db[i].load(Ordering::Relaxed) as f64 / 100.0;
            self.coeffs[i] = BiquadCoeffs::peaking(EQ_FREQS[i], sr_f, 1.41, db);
        }
        let bass_db = self.shared.bass_cd_db.load(Ordering::Relaxed) as f64 / 100.0;
        let treble_db = self.shared.treble_cd_db.load(Ordering::Relaxed) as f64 / 100.0;
        self.coeffs[10] = BiquadCoeffs::low_shelf(100.0, sr_f, bass_db);
        self.coeffs[11] = BiquadCoeffs::high_shelf(8000.0, sr_f, treble_db);
        self.last_sr = sr;
        self.last_version = self.shared.version.load(Ordering::Relaxed);
    }
}

impl<S: Source<Item = Sample>> Iterator for PowerampDsp<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Sample> {
        let raw = self.inner.next()?;

        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.sample_counter & 255 == 0 {
            let ver = self.shared.version.load(Ordering::Relaxed);
            let sr = self.inner.sample_rate().get();
            if ver != self.last_version || sr != self.last_sr {
                self.update_params(sr);
            }
            self.shared.peak_level.store((self.peak_acc as f32).to_bits(), Ordering::Relaxed);
            self.peak_acc *= 0.8;
        }

        let n_ch = self.inner.channels().get() as usize;
        if self.states.len() != n_ch {
            self.states.resize(n_ch, [BiquadState::default(); 12]);
        }
        let ch = self.channel_idx % n_ch;
        self.channel_idx = (ch + 1) % n_ch;

        let mut x = raw as f64;
        if self.eq_enabled {
            x *= self.preamp_gain;
            let st = &mut self.states[ch];
            for i in 0..12 {
                x = st[i].process(x, &self.coeffs[i]);
            }
            if x.abs() > 0.95 {
                x = x.signum() * (0.95 + 0.05 * ((x.abs() - 0.95) * 10.0).tanh());
            }
        }
        self.peak_acc = self.peak_acc.max(x.abs());
        Some(x as Sample)
    }
}

impl<S: Source<Item = Sample>> Source for PowerampDsp<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        for ch in &mut self.states {
            for b in ch {
                b.reset();
            }
        }
        self.inner.try_seek(pos)
    }
}