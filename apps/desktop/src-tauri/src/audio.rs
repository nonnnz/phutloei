//! Microphone capture. A stream exists only between `Recorder::start` and `stop`.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::resample::Resampler;

pub const RATE: u32 = 16_000;
/// Sound still in flight when the user presses the shortcut to stop.
const TAIL: Duration = Duration::from_millis(180);

pub struct Packet {
    pub pcm: Vec<u8>,
    /// Loudness from 0 to 1 for the waveform.
    pub level: f32,
}

pub struct Recorder {
    stop: Sender<()>,
    capture: Option<JoinHandle<()>>,
    pump: Option<JoinHandle<()>>,
}

impl Recorder {
    /// Opens the microphone. `on_packet` runs on its own thread, never in the audio callback.
    pub fn start(
        device: &str,
        mut on_packet: impl FnMut(Packet) + Send + 'static,
        on_lost: impl Fn(String) + Send + 'static,
    ) -> Result<Self, String> {
        let (samples, incoming) = channel::<Vec<f32>>();
        let (stop, stopped) = channel::<()>();
        let (ready, opened) = channel::<Result<u32, String>>();
        let device = device.to_owned();
        let capture = std::thread::Builder::new()
            .name("microphone".into())
            .spawn(move || capture(&device, samples, &ready, &stopped, on_lost))
            .map_err(|e| e.to_string())?;
        let rate = opened
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "the microphone did not respond".to_owned())??;
        let pump = std::thread::spawn(move || {
            let (mut resampler, mut out) = (Resampler::new(rate, RATE), Vec::new());
            for block in incoming {
                out.clear();
                resampler.push(&block, &mut out);
                if !out.is_empty() {
                    on_packet(packet(&out));
                }
            }
        });
        Ok(Self { stop, capture: Some(capture), pump: Some(pump) })
    }

    /// Closes the microphone and returns once every captured sample was delivered.
    pub fn stop(mut self) {
        std::thread::sleep(TAIL);
        self.close();
    }

    fn close(&mut self) {
        let _ = self.stop.send(());
        for thread in [self.capture.take(), self.pump.take()].into_iter().flatten() {
            let _ = thread.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.close();
    }
}

fn packet(samples: &[f32]) -> Packet {
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    let db = 20.0 * rms.max(1e-6).log10();
    let pcm = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    Packet { pcm, level: ((db + 55.0) / 45.0).clamp(0.0, 1.0) }
}

fn capture(
    device: &str,
    samples: Sender<Vec<f32>>,
    ready: &Sender<Result<u32, String>>,
    stopped: &Receiver<()>,
    on_lost: impl Fn(String) + Send + 'static,
) {
    #[cfg(debug_assertions)]
    if let Ok(path) = std::env::var("PHUTLOEI_TEST_AUDIO") {
        return replay(&path, &samples, ready, stopped);
    }
    match open(device, samples, on_lost) {
        Ok((stream, rate)) => {
            let _ = ready.send(Ok(rate));
            let _ = stopped.recv();
            drop(stream);
        }
        Err(error) => {
            let _ = ready.send(Err(error));
        }
    }
}

/// Test aid for debug builds: plays raw s16le 16 kHz mono in real time instead of a microphone.
#[cfg(debug_assertions)]
fn replay(
    path: &str,
    samples: &Sender<Vec<f32>>,
    ready: &Sender<Result<u32, String>>,
    stopped: &Receiver<()>,
) {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(error) => return drop(ready.send(Err(error.to_string()))),
    };
    let _ = ready.send(Ok(RATE));
    let start = std::time::Instant::now();
    for (i, block) in data.chunks(1280).enumerate() {
        let block = block.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0);
        let _ = samples.send(block.collect());
        let due = Duration::from_millis(40) * (i as u32 + 1);
        if stopped.recv_timeout(due.saturating_sub(start.elapsed())).is_ok() {
            return;
        }
    }
    let _ = stopped.recv();
}

fn open(
    wanted: &str,
    samples: Sender<Vec<f32>>,
    on_lost: impl Fn(String) + Send + 'static,
) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let chosen = (!wanted.is_empty())
        .then(|| host.input_devices().ok()?.find(|d| device_id(d).as_deref() == Some(wanted)))
        .flatten();
    let device = chosen.or_else(|| host.default_input_device()).ok_or("no microphone was found")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate();
    let format = config.sample_format();
    let lost = move |error: cpal::Error| match error.kind() {
        cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied => {
            log::warn!("microphone: {error}");
        }
        _ => on_lost(error.to_string()),
    };
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config.config(), samples, lost),
        SampleFormat::I16 => build::<i16>(&device, config.config(), samples, lost),
        SampleFormat::I32 => build::<i32>(&device, config.config(), samples, lost),
        SampleFormat::U16 => build::<u16>(&device, config.config(), samples, lost),
        other => return Err(format!("unsupported microphone format: {other}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

fn build<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: Sender<Vec<f32>>,
    lost: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mono = data
                .chunks_exact(channels)
                .map(|f| f.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32);
            let _ = samples.send(mono.collect());
        },
        lost,
        None,
    )
}

fn device_id(device: &cpal::Device) -> Option<String> {
    device.id().ok().map(|id| id.to_string())
}

#[derive(serde::Serialize)]
pub struct Microphone {
    id: String,
    name: String,
}

pub fn microphones() -> Vec<Microphone> {
    let Ok(devices) = cpal::default_host().input_devices() else { return vec![] };
    devices
        .filter_map(|d| {
            Some(Microphone { id: device_id(&d)?, name: d.description().ok()?.name().to_owned() })
        })
        .collect()
}
