//! Streaming mono resampler: windowed-sinc low-pass evaluated at fractional positions.

const HALF: usize = 24;

pub struct Resampler {
    step: f64,
    cutoff: f64,
    /// Reading position relative to the start of `buffer`.
    position: f64,
    buffer: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let ratio = f64::from(to) / f64::from(from);
        Self {
            step: 1.0 / ratio,
            cutoff: ratio.min(1.0) * 0.94,
            position: HALF as f64,
            buffer: vec![0.0; HALF],
        }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < f64::EPSILON {
            out.extend_from_slice(input);
            return;
        }
        self.buffer.extend_from_slice(input);
        while self.position + (HALF as f64) < self.buffer.len() as f64 {
            out.push(self.sample());
            self.position += self.step;
        }
        let used = (self.position as usize).saturating_sub(HALF).min(self.buffer.len());
        self.buffer.drain(..used);
        self.position -= used as f64;
    }

    fn sample(&self) -> f32 {
        use std::f64::consts::PI;
        let base = self.position.floor() as usize;
        let (mut sum, mut weight) = (0.0, 0.0);
        for i in (base + 1).saturating_sub(HALF)..(base + HALF).min(self.buffer.len()) {
            let t = i as f64 - self.position;
            let x = PI * t * self.cutoff;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
            let window = 0.5 + 0.5 * (PI * t / HALF as f64).cos();
            sum += f64::from(self.buffer[i]) * sinc * window;
            weight += sinc * window;
        }
        (sum / weight) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rate: u32, freq: f64) -> (usize, f64) {
        let input: Vec<f32> = (0..rate)
            .map(|i| (std::f64::consts::TAU * freq * f64::from(i) / f64::from(rate)).sin() as f32)
            .collect();
        let (mut r, mut out) = (Resampler::new(rate, 16_000), vec![]);
        for chunk in input.chunks(441) {
            r.push(chunk, &mut out);
        }
        let mid = &out[1000..15_000];
        let rms = (mid.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / mid.len() as f64).sqrt();
        (out.len(), rms)
    }

    #[test]
    fn keeps_speech_and_removes_aliases_at_common_rates() {
        for rate in [44_100, 48_000, 96_000, 24_000, 8_000, 16_000] {
            let (n, rms) = run(rate, 1000.0);
            assert!((n as i64 - 16_000).abs() < 80, "{rate}: {n}");
            assert!((rms - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.02, "{rate}: {rms}");
        }
        assert!(run(48_000, 12_000.0).1 < 0.02, "12 kHz must not fold into speech");
    }
}
