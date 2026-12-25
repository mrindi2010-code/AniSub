//! ¿Habla una mujer o un hombre? El subtítulo casi nunca lo dice, pero la voz sí, y de ello
//! depende "cansado" o "cansada". Se mira el tono y el timbre de cada línea; si no está
//! claro, no se dice nada: es mejor callar que confundir al traductor.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use anyhow::Result;
use rustfft::{num_complex::Complex32, Fft, FftPlanner};

use crate::document::Item;
use crate::lang::Voice;
use crate::media::{quiet_command, run, Tools};
use crate::voice_model::{BIAS, WEIGHTS};

const RATE: usize = 16_000;
const FRAME: usize = 1024;
const PITCH_FFT: usize = 4096;
const BANDS: usize = WEIGHTS.len() / 2;

/// El audio de una pista, en mono y a 16 kHz.
pub fn decode(tools: &Tools, video: &Path, audio: u32, cancel: &AtomicBool) -> Result<Vec<f32>> {
    let mut c = quiet_command(&tools.ffmpeg);
    c.args(["-loglevel", "error", "-nostdin", "-i"]).arg(video);
    c.args(["-map", &format!("0:{audio}"), "-ac", "1", "-ar", "16000", "-f", "s16le", "-"]);
    let raw = run(c, cancel)?;
    Ok(raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect())
}

pub struct Ear {
    short: Arc<dyn Fft<f32>>,
    long: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// Autocorrelación de la propia ventana, para descontarla.
    bias: Vec<f32>,
    mel: Vec<Vec<(usize, f32)>>,
}

impl Default for Ear {
    fn default() -> Self {
        let mut p = FftPlanner::new();
        let (short, long) = (p.plan_fft_forward(FRAME), p.plan_fft_forward(PITCH_FFT));
        let window: Vec<f32> = (0..FRAME)
            .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / (FRAME - 1) as f32).cos())
            .collect();
        let mut bias = autocorrelation(long.as_ref(), &window, |_| true);
        let floor = 1e-6 * bias[0];
        bias.iter_mut().for_each(|v| *v = v.max(floor));
        Ear { short, long, window, bias, mel: mel_bank() }
    }
}

/// Filtros triangulares repartidos como oye el oído, de 150 a 6500 Hz.
fn mel_bank() -> Vec<Vec<(usize, f32)>> {
    let mel = |f: f32| 2595.0 * (1.0 + f / 700.0).log10();
    let (lo, hi) = (mel(150.0), mel(6500.0));
    let at = |k: usize| {
        let m = lo + (hi - lo) * k as f32 / (BANDS + 1) as f32;
        700.0 * (10f32.powf(m / 2595.0) - 1.0) / (RATE as f32 / 2.0) * (FRAME / 2) as f32
    };
    (0..BANDS)
        .map(|b| {
            let (l, c, r) = (at(b), at(b + 1), at(b + 2));
            (0..=FRAME / 2)
                .map(|k| (k, ((k as f32 - l) / (c - l)).min((r - k as f32) / (r - c))))
                .filter(|(_, w)| *w > 0.0)
                .collect()
        })
        .collect()
}

fn autocorrelation(fft: &dyn Fft<f32>, frame: &[f32], band: impl Fn(f32) -> bool) -> Vec<f32> {
    let n = fft.len();
    let mut b: Vec<Complex32> = frame.iter().map(|v| Complex32::new(*v, 0.0)).collect();
    b.resize(n, Complex32::default());
    fft.process(&mut b);
    for (k, v) in b.iter_mut().enumerate() {
        let hz = k.min(n - k) as f32 * RATE as f32 / n as f32;
        *v = Complex32::new(if band(hz) { v.norm_sqr() } else { 0.0 }, 0.0);
    }
    // La potencia es real y simétrica: la transformada directa vale como inversa.
    fft.process(&mut b);
    b[..frame.len()].iter().map(|c| c.re / n as f32).collect()
}

fn percentile(v: &[f32], p: f32) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    s.get(((s.len().max(1) - 1) as f32 * p).round() as usize).copied().unwrap_or(0.0)
}

impl Ear {
    fn frames<'a>(&'a self, x: &'a [f32], hop: usize) -> impl Iterator<Item = Vec<f32>> + 'a {
        x.windows(FRAME).step_by(hop).map(|w| w.iter().zip(&self.window).map(|(a, b)| a * b).collect())
    }

    /// Tono mediano en hercios y qué parte del tiempo hay voz clara.
    pub fn pitch(&self, x: &[f32]) -> Option<(f32, f32)> {
        let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
        // Resta graves de la música.
        let y: Vec<f32> = (0..x.len()).map(|i| x[i] - mean - if i > 0 { 0.95 * (x[i - 1] - mean) } else { 0.0 }).collect();
        let frames: Vec<Vec<f32>> = self.frames(&y, 320).collect();
        let energy: Vec<f32> = frames.iter().map(|f| f.iter().map(|v| v * v).sum()).collect();
        let floor = percentile(&energy, 0.95) * 0.03;
        let (lo, hi) = (RATE / 450, RATE / 75);
        let (mut found, mut all) = (Vec::new(), 0);
        for f in frames.iter().zip(&energy).filter(|(_, e)| **e > floor).map(|(f, _)| f) {
            all += 1;
            let mut r = autocorrelation(self.long.as_ref(), f, |hz| (80.0..=1800.0).contains(&hz));
            r.iter_mut().zip(&self.bias).for_each(|(v, b)| *v /= b);
            let zero = r[0];
            let peaks: Vec<(usize, f32)> = (lo + 1..hi - 1)
                .filter(|&k| r[k] > r[k - 1] && r[k] >= r[k + 1])
                .map(|k| (k, r[k] / zero))
                .collect();
            let top = peaks.iter().map(|p| p.1).fold(0.0, f32::max);
            if top < 0.55 {
                continue;
            }
            // El primer pico casi tan alto como el mayor evita equivocarse de octava.
            found.extend(peaks.iter().find(|p| p.1 > 0.86 * top).map(|p| RATE as f32 / p.0 as f32));
        }
        (all >= 5 && found.len() >= 4).then(|| (percentile(&found, 0.5), found.len() as f32 / all as f32))
    }

    /// Positivo suena a mujer y negativo a hombre, sin mirar el tono.
    pub fn timbre(&self, x: &[f32]) -> Option<f32> {
        let mut power: Vec<Vec<f32>> = Vec::new();
        for f in self.frames(x, 256) {
            let mut b: Vec<Complex32> = f.into_iter().map(|v| Complex32::new(v, 0.0)).collect();
            self.short.process(&mut b);
            power.push(b[..=FRAME / 2].iter().map(|c| c.norm_sqr()).collect());
        }
        let voiced: Vec<f32> = power.iter().map(|p| p[10..220].iter().sum()).collect();
        let floor = percentile(&voiced, 0.95) * 0.1;
        let mut n = 0.0f32;
        let (mut sum, mut sq) = ([0f32; BANDS], [0f32; BANDS]);
        for p in power.iter().zip(&voiced).filter(|(_, v)| **v > floor).map(|(p, _)| p) {
            let mut l = [0f32; BANDS];
            for (v, bank) in l.iter_mut().zip(&self.mel) {
                *v = (bank.iter().map(|(k, w)| p[*k] * w).sum::<f32>() + 1e-9).ln();
            }
            let mean = l.iter().sum::<f32>() / BANDS as f32;
            for b in 0..BANDS {
                sum[b] += l[b] - mean;
                sq[b] += (l[b] - mean).powi(2);
            }
            n += 1.0;
        }
        (n >= 4.0).then(|| {
            (0..BANDS)
                .map(|b| {
                    let m = sum[b] / n;
                    m * WEIGHTS[b] + (sq[b] / n - m * m).max(0.0).sqrt() * WEIGHTS[BANDS + b]
                })
                .sum::<f32>()
                + BIAS
        })
    }

    pub fn measure(&self, x: &[f32]) -> Option<Sound> {
        let (hz, voiced) = self.pitch(x)?;
        Some(Sound { hz, voiced, timbre: self.timbre(x)? })
    }
}

/// Lo que se mide de una voz.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sound {
    pub hz: f32,
    /// Parte del tiempo con voz clara, de 0 a 1.
    pub voiced: f32,
    pub timbre: f32,
}

impl Sound {
    /// Los márgenes son anchos a propósito. Entre 185 y 245 Hz caben un hombre alterado y una
    /// mujer de voz grave: ahí solo se decide si el timbre no deja dudas.
    pub fn who(self) -> Option<Voice> {
        let Sound { hz, voiced, timbre } = self;
        let male = voiced >= 0.45 && ((hz <= 185.0 && timbre < -0.5) || (hz < 215.0 && timbre < -4.2));
        let female = voiced >= 0.3
            && match hz {
                h if h <= 185.0 => false,
                h if h < 245.0 => timbre > 1.7,
                _ => timbre > 1.0,
            };
        if male {
            Some(Voice::Male)
        } else {
            female.then_some(Voice::Female)
        }
    }
}

/// La voz de cada línea. Las que continúan una frase ("...") se juzgan juntas, porque son de
/// la misma persona y así hay más audio para decidir.
pub fn listen(pcm: &[f32], items: &[Item], cancel: &AtomicBool) -> Vec<Option<Voice>> {
    let ear = Ear::default();
    let at = |ms: u64| (ms as usize * RATE / 1000).min(pcm.len());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(6);
    let mut scores: Vec<Option<(Sound, f32)>> = vec![None; items.len()];
    let chunk = items.len().div_ceil(workers).max(1);
    std::thread::scope(|s| {
        for (out, part) in scores.chunks_mut(chunk).zip(items.chunks(chunk)) {
            let ear = &ear;
            s.spawn(move || {
                for (o, it) in out.iter_mut().zip(part) {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    let x = &pcm[at(it.start_ms)..at(it.end_ms.min(it.start_ms + 9000)).max(at(it.start_ms))];
                    if x.len() > RATE / 4 {
                        *o = ear.measure(x).map(|v| (v, x.len() as f32));
                    }
                }
            });
        }
    });
    let mut voices = vec![None; items.len()];
    let mut from = 0;
    while from < items.len() {
        let mut to = from + 1;
        while to < items.len() && continues(&items[to - 1], &items[to]) {
            to += 1;
        }
        let len: f32 = scores[from..to].iter().flatten().map(|s| s.1).sum();
        let mean = |f: fn(&Sound) -> f32| scores[from..to].iter().flatten().map(|(s, n)| f(s) * n).sum::<f32>() / len;
        let voice = (len > 0.0).then(|| Sound { hz: mean(|s| s.hz), voiced: mean(|s| s.voiced), timbre: mean(|s| s.timbre) }.who()).flatten();
        voices[from..to].fill(voice);
        from = to;
    }
    voices
}

fn continues(a: &Item, b: &Item) -> bool {
    let (x, y) = (a.plain_source(), b.plain_source());
    let dots = |s: &str| s.ends_with("...") || s.ends_with('…');
    dots(&x) && (y.starts_with("...") || y.starts_with('…')) && b.start_ms < a.end_ms + 1500 && b.start_ms >= a.start_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una voz de juguete: pulsos al tono pedido.
    fn hum(hz: f32) -> Vec<f32> {
        (0..RATE).map(|i| {
            let t = i as f32 / RATE as f32;
            (1..12).map(|k| (std::f32::consts::TAU * hz * k as f32 * t).sin() / k as f32).sum::<f32>() * 0.1
        }).collect()
    }

    #[test]
    fn mide_el_tono() {
        let ear = Ear::default();
        for hz in [110.0, 180.0, 260.0, 340.0] {
            let (got, voiced) = ear.pitch(&hum(hz)).unwrap();
            assert!((got - hz).abs() < hz * 0.03 && voiced > 0.9, "{hz} -> {got} ({voiced})");
        }
        assert!(ear.pitch(&vec![0.0; RATE]).is_none());
        assert!(ear.pitch(&[]).is_none());
    }

    #[test]
    fn calla_cuando_duda() {
        let who = |hz, voiced, timbre| Sound { hz, voiced, timbre }.who();
        assert_eq!(who(142.0, 0.7, -2.7), Some(Voice::Male));
        assert_eq!(who(320.0, 0.8, 4.9), Some(Voice::Female));
        // Rika adulta, de voz grave: medida en Kai 2x1.
        assert_eq!(who(206.0, 0.71, -2.7), None);
        // Un detective sorprendido.
        assert_eq!(who(276.0, 0.68, -0.7), None);
        assert_eq!(who(300.0, 0.1, 5.0), None);
    }
}
