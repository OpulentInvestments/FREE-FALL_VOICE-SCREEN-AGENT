//! Native capture stays on its owning thread. The webview only gets completed text.
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use xenode_desktop_core::{
    AppError, ErrorCode,
    voice::{MAX_SECONDS, SAMPLE_RATE},
};

fn microphone_error() -> AppError {
    AppError::new(
        ErrorCode::Unavailable,
        "The microphone is unavailable. Check the input device and microphone permission.",
    )
}

#[derive(Default)]
pub struct Microphone(Mutex<CaptureState>);

#[derive(Default)]
struct CaptureState {
    revision: u64,
    recording: Option<Recording>,
}

struct Recording {
    end: mpsc::Sender<()>,
    samples: mpsc::Receiver<Result<Vec<i16>, AppError>>,
}

impl Microphone {
    pub fn reserve(&self) -> Result<u64, AppError> {
        let mut state = self.0.lock().expect("microphone lock poisoned");
        if state.recording.is_some() {
            return Err(AppError::new(
                ErrorCode::Busy,
                "A recording is already in progress.",
            ));
        }
        state.revision = state.revision.wrapping_add(1);
        Ok(state.revision)
    }

    pub fn start(&self, revision: u64) -> Result<(), AppError> {
        let mut state = self.0.lock().expect("microphone lock poisoned");
        if state.revision != revision {
            return Err(AppError::new(ErrorCode::Cancelled, "Stopped."));
        }
        let (end, stopped) = mpsc::channel();
        let (started, ready) = mpsc::sync_channel(1);
        let (finished, samples) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("xenode-microphone".to_owned())
            .spawn(move || {
                let _ = finished.send(record(started, stopped));
            })
            .map_err(|_| microphone_error())?;
        state.recording = Some(Recording { end, samples });
        drop(state);
        let ready = ready.recv_timeout(Duration::from_secs(8));
        let mut state = self.0.lock().expect("microphone lock poisoned");
        if state.revision != revision {
            return Err(AppError::new(ErrorCode::Cancelled, "Stopped."));
        }
        if ready.is_ok() {
            Ok(())
        } else {
            state.recording = None;
            Err(microphone_error())
        }
    }

    pub fn finish(&self) -> Result<Vec<i16>, AppError> {
        let recording = self
            .0
            .lock()
            .expect("microphone lock poisoned")
            .recording
            .take()
            .ok_or_else(|| AppError::new(ErrorCode::InvalidInput, "Start a recording first."))?;
        let _ = recording.end.send(());
        recording
            .samples
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| microphone_error())?
    }

    pub fn stop(&self) {
        let mut state = self.0.lock().expect("microphone lock poisoned");
        state.revision = state.revision.wrapping_add(1);
        // Dropping the control sender wakes the capture worker.
        state.recording = None;
    }
}

fn record(
    started: mpsc::SyncSender<bool>,
    stopped: mpsc::Receiver<()>,
) -> Result<Vec<i16>, AppError> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or_else(microphone_error)?;
    let supported = device
        .default_input_config()
        .map_err(|_| microphone_error())?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    if !(8000..=384_000).contains(&rate) || config.channels == 0 {
        return Err(microphone_error());
    }
    let samples = Arc::new(Mutex::new(Vec::<i16>::with_capacity(
        rate as usize * MAX_SECONDS,
    )));
    let failed = Arc::new(AtomicBool::new(false));
    let capture = || Capture {
        samples: Arc::clone(&samples),
        failed: Arc::clone(&failed),
    };
    let stream = match format {
        SampleFormat::F32 => stream::<f32>(&device, &config, capture()),
        SampleFormat::F64 => stream::<f64>(&device, &config, capture()),
        SampleFormat::I8 => stream::<i8>(&device, &config, capture()),
        SampleFormat::I16 => stream::<i16>(&device, &config, capture()),
        SampleFormat::I24 => stream::<cpal::I24>(&device, &config, capture()),
        SampleFormat::I32 => stream::<i32>(&device, &config, capture()),
        SampleFormat::U8 => stream::<u8>(&device, &config, capture()),
        SampleFormat::U16 => stream::<u16>(&device, &config, capture()),
        SampleFormat::U32 => stream::<u32>(&device, &config, capture()),
        _ => Err(microphone_error()),
    }?;
    if !matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        return Err(AppError::new(ErrorCode::Cancelled, "Stopped."));
    }
    stream.play().map_err(|_| microphone_error())?;
    if started.send(true).is_err() {
        return Err(microphone_error());
    }
    let _ = stopped.recv_timeout(Duration::from_secs(MAX_SECONDS as u64));
    drop(stream);
    if failed.load(Ordering::Relaxed) {
        return Err(microphone_error());
    }
    let samples = std::mem::take(&mut *samples.lock().expect("sample lock poisoned"));
    Ok(resample(&samples, rate))
}

struct Capture {
    samples: Arc<Mutex<Vec<i16>>>,
    failed: Arc<AtomicBool>,
}

fn stream<T: SizedSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    capture: Capture,
) -> Result<Stream, AppError>
where
    f64: FromSample<T>,
{
    let channels = config.channels as usize;
    let max = config.sample_rate as usize * MAX_SECONDS;
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let Ok(mut samples) = capture.samples.try_lock() else {
                    return;
                };
                let count = max.saturating_sub(samples.len());
                samples.extend(data.chunks_exact(channels).take(count).map(|frame| {
                    let average =
                        frame.iter().copied().map(f64::from_sample).sum::<f64>() / channels as f64;
                    (average.clamp(-1.0, 1.0) * f64::from(i16::MAX)).round() as i16
                }));
            },
            move |_| capture.failed.store(true, Ordering::Relaxed),
            None,
        )
        .map_err(|_| microphone_error())
}

fn resample(input: &[i16], input_rate: u32) -> Vec<i16> {
    let input_rate = input_rate as usize;
    let target = SAMPLE_RATE as usize;
    let count = input.len() * target / input_rate;
    (0..count)
        .map(|index| {
            let start = index * input_rate / target;
            if input_rate >= target {
                let end = (index + 1) * input_rate / target;
                let total: i64 = input[start..end].iter().copied().map(i64::from).sum();
                (total / (end - start) as i64) as i16
            } else {
                let part = (index * input_rate % target) as i32;
                let next = input.get(start + 1).copied().unwrap_or(input[start]);
                ((i32::from(input[start]) * (target as i32 - part) + i32::from(next) * part)
                    / target as i32) as i16
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Microphone, resample};
    use xenode_desktop_core::ErrorCode;

    #[test]
    fn preserves_duration_and_averages_frames_at_48khz() {
        assert_eq!(
            resample(&[300, 600, 900, -600, -900, -300], 48000),
            [600, -600]
        );
        assert_eq!(resample(&[10, 20], 8000), [10, 15, 20, 20]);
        assert!(resample(&[], 44100).is_empty());
        assert_eq!(resample(&[0, 500], 16000), [0, 500]);
    }

    #[test]
    fn a_stopped_recording_cannot_open_the_microphone_late() {
        let microphone = Microphone::default();
        let revision = microphone.reserve().unwrap();
        microphone.stop();
        assert_eq!(
            microphone.start(revision).unwrap_err().code,
            ErrorCode::Cancelled
        );
    }
}
