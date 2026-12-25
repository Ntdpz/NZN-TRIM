use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, sync_channel},
    },
    time::Instant,
};

use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{
    core::Worker,
    media::{Tools, process},
    models::Video,
};

use super::{read_block, send_bounded};

pub(super) struct Output {
    stream: cpal::Stream,
    worker: Option<Worker<()>>,
    startup_ready: Arc<AtomicBool>,
    timing: Arc<Timing>,
    stream_errors: Receiver<String>,
}

#[derive(Default)]
struct Timing {
    scheduled: Mutex<Option<Scheduled>>,
    drained: AtomicBool,
}

#[derive(Clone, Copy)]
struct Scheduled {
    starts: Instant,
    first: f64,
    end: f64,
}

impl Output {
    pub(super) fn open(tools: &Tools, video: &Video, origin: f64) -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No audio output device. Video preview will play silently.")?;
        let supported = device
            .default_output_config()
            .map_err(|error| format!("Cannot configure audio output. {error}"))?;
        let config = supported.config();
        let rate = config.sample_rate.0;
        let channels = usize::from(config.channels);
        let (sender, samples) = sync_channel(8);
        let (errors, stream_errors) = sync_channel(1);
        let timing = Arc::new(Timing::default());
        let clock = timing.clone();

        let error_callback = move |error| {
            let _ = errors.try_send(format!("Audio output stopped. {error}"));
        };
        let stream = match supported.sample_format() {
            SampleFormat::F32 => device.build_output_stream(
                &config,
                callback::<f32>(samples, clock, rate, channels),
                error_callback,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &config,
                callback::<i16>(samples, clock, rate, channels),
                error_callback,
                None,
            ),
            SampleFormat::I32 => device.build_output_stream(
                &config,
                callback::<i32>(samples, clock, rate, channels),
                error_callback,
                None,
            ),
            SampleFormat::U16 => device.build_output_stream(
                &config,
                callback::<u16>(samples, clock, rate, channels),
                error_callback,
                None,
            ),
            format => {
                return Err(format!(
                    "This audio output format is unsupported ({format})."
                ));
            }
        }
        .map_err(|error| format!("Cannot open the audio device. {error}"))?;

        let stop_after = video.duration - origin;
        let mut command = tools.preview_input(video, origin, "1");
        command.args([
            "-map",
            "0:a:0",
            "-vn",
            "-af",
            "aresample=async=1:first_pts=0",
            "-t",
            &format!("{stop_after:.6}"),
            "-ac",
            &channels.to_string(),
            "-ar",
            &rate.to_string(),
            "-c:a",
            "pcm_f32le",
            "-f",
            "f32le",
            "pipe:1",
        ]);
        let keep_alive = tools.clone();
        let startup_ready = Arc::new(AtomicBool::new(false));
        let reader_ready = startup_ready.clone();
        let worker = Worker::start(
            move |stop| {
                let _tools = keep_alive;
                process::run(command, stop, None, |mut stdout| {
                    let mut bytes = vec![0; 1024 * channels * size_of::<f32>()];
                    loop {
                        let count = read_block(&mut stdout, &mut bytes)?;
                        if count == 0 {
                            return Ok(());
                        }
                        if count % (channels * size_of::<f32>()) != 0 {
                            return Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                "Incomplete preview audio",
                            ));
                        }
                        let block = bytes[..count]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|value| f32::from_le_bytes(*value))
                            .collect();
                        if !send_bounded(&sender, block, stop) {
                            return Ok(());
                        }
                        reader_ready.store(true, Ordering::Release);
                    }
                })
            },
            || {},
        );
        Ok(Self {
            stream,
            worker: Some(worker),
            startup_ready,
            timing,
            stream_errors,
        })
    }

    pub(super) fn stop(mut self) -> Option<Worker<()>> {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
        self.worker.take()
    }

    pub(super) fn ready(&self) -> bool {
        self.startup_ready.load(Ordering::Acquire)
    }

    pub(super) fn play(&self) -> Result<(), String> {
        self.stream
            .play()
            .map_err(|error| format!("Cannot start audio playback. {error}"))
    }

    pub(super) fn failure(&mut self) -> Option<String> {
        if let Some(result) = self.worker.as_ref().and_then(Worker::poll) {
            self.worker = None;
            self.startup_ready.store(true, Ordering::Release);
            if let Err(error) = result {
                return Some(format!("Could not decode preview audio. {error}"));
            }
        }
        self.stream_errors.try_recv().ok()
    }

    pub(super) fn position(&self, now: Instant) -> (f64, bool) {
        let schedule = *self
            .timing
            .scheduled
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let elapsed = schedule.map_or(0.0, |schedule| {
            let in_block = now.saturating_duration_since(schedule.starts).as_secs_f64();
            let until_start = schedule.starts.saturating_duration_since(now).as_secs_f64();
            (schedule.first + in_block - until_start).clamp(0.0, schedule.end)
        });
        let drained = self.timing.drained.load(Ordering::Acquire)
            && schedule.is_none_or(|schedule| elapsed >= schedule.end);
        (elapsed, drained)
    }
}

fn callback<T>(
    samples: Receiver<Vec<f32>>,
    timing: Arc<Timing>,
    rate: u32,
    channels: usize,
) -> impl FnMut(&mut [T], &cpal::OutputCallbackInfo) + Send + 'static
where
    T: SizedSample + FromSample<f32>,
{
    let mut block = Vec::new().into_iter();
    let mut frames: u64 = 0;
    move |output, info| {
        let mut written = 0;
        let mut drained = false;
        while written < output.len() {
            if let Some(sample) = block.next() {
                output[written] = T::from_sample(sample);
                written += 1;
                continue;
            }
            match samples.try_recv() {
                Ok(samples) => block = samples.into_iter(),
                Err(TryRecvError::Disconnected) => {
                    drained = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        output[written..].fill(T::EQUILIBRIUM);
        if written != 0 {
            let first = frames;
            frames += (written / channels) as u64;
            let timestamp = info.timestamp();
            let latency = timestamp
                .playback
                .duration_since(&timestamp.callback)
                .unwrap_or_default();
            if let Ok(mut scheduled) = timing.scheduled.try_lock() {
                *scheduled = Some(Scheduled {
                    starts: Instant::now() + latency,
                    first: first as f64 / f64::from(rate),
                    end: frames as f64 / f64::from(rate),
                });
            }
        }
        if drained {
            timing.drained.store(true, Ordering::Release);
        }
    }
}
