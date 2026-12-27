//! Short original cues, synthesised at run time. Off by default.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

#[derive(Clone, Copy)]
pub enum Cue {
    Start,
    Stop,
}

pub fn play(cue: Cue) {
    std::thread::spawn(move || {
        if let Err(error) = run(cue) {
            log::warn!("sound: {error}");
        }
    });
}

fn run(cue: Cue) -> Result<(), String> {
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Ok(());
    }
    let (rate, channels) = (config.sample_rate() as f32, usize::from(config.channels()));
    let (first, second) = match cue {
        Cue::Start => (587.3, 880.0),
        Cue::Stop => (880.0, 587.3),
    };
    let mut n = 0u32;
    let stream = device
        .build_output_stream(
            config.config(),
            move |out: &mut [f32], _: &_| {
                for frame in out.chunks_mut(channels) {
                    let t = n as f32 / rate;
                    n += 1;
                    let note = |start: f32, freq: f32| {
                        let t = t - start;
                        if t < 0.0 {
                            return 0.0;
                        }
                        (std::f32::consts::TAU * freq * t).sin() * (t * 400.0).min(1.0) * (-t * 32.0).exp()
                    };
                    frame.fill(0.09 * (note(0.0, first) + note(0.07, second)));
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(320));
    Ok(())
}
