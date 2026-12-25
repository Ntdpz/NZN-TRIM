mod audio;

use std::{
    io::{self, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{core::Worker, models::Video};

use super::{Tools, process};

pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 360;
const FRAMES_PER_SECOND: f64 = 24.0;
const FRAME_BYTES: usize = WIDTH * HEIGHT * 3;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
const VIDEO_FILTER: &str = "fps=24:start_time=0,scale=640:360:force_original_aspect_ratio=decrease:force_divisible_by=2:reset_sar=1,pad=640:360:(ow-iw)/2:(oh-ih)/2";

pub struct Playback {
    origin: f64,
    duration: f64,
    preparing_since: Instant,
    video_worker: Option<Worker<()>>,
    frames: Receiver<Frame>,
    next_frame: Option<Frame>,
    audio: Option<audio::Output>,
    stopping_audio: Option<Worker<()>>,
    warning: Option<String>,
    started: bool,
    silent_clock: Option<(Instant, f64)>,
    elapsed: f64,
}

struct Frame {
    index: usize,
    rgb: Vec<u8>,
}

pub struct Update {
    pub position: f64,
    pub frame: Option<Vec<u8>>,
    pub warning: Option<String>,
    pub finished: bool,
}

pub struct StoppingPlayback {
    workers: [Option<Worker<()>>; 2],
}

impl StoppingPlayback {
    pub fn is_finished(&self) -> bool {
        self.workers.iter().flatten().all(Worker::is_finished)
    }
}

impl Playback {
    pub fn start(tools: Tools, video: &Video, position: f64) -> Self {
        let origin = if position >= video.duration - 1.0 / FRAMES_PER_SECOND {
            0.0
        } else {
            position
        };
        let mut command = tools.preview_input(video, origin, "2");
        command.args([
            "-map",
            &format!("0:{}", video.stream),
            "-an",
            "-filter_threads",
            "1",
            "-vf",
            VIDEO_FILTER,
            "-c:v",
            "rawvideo",
            "-threads",
            "1",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "pipe:1",
        ]);

        let (sender, frames) = sync_channel(4);
        let (audio, warning) = if video.has_audio() {
            match audio::Output::open(&tools, video, origin) {
                Ok(output) => (Some(output), None),
                Err(error) => (None, Some(error)),
            }
        } else {
            (None, None)
        };
        let video_worker = Worker::start(
            move |stop| {
                // Retain the standalone tools until both the child and its reader stop.
                let _tools = tools;
                process::run(command, stop, None, |mut stdout| {
                    let mut index = 0;
                    loop {
                        let mut rgb = vec![0; FRAME_BYTES];
                        let count = read_block(&mut stdout, &mut rgb)?;
                        if count == 0 {
                            return Ok(());
                        }
                        if count != rgb.len() {
                            return Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                "Incomplete preview frame",
                            ));
                        }
                        if !send_bounded(&sender, Frame { index, rgb }, stop) {
                            return Ok(());
                        }
                        index += 1;
                    }
                })
            },
            || {},
        );

        Self {
            origin,
            duration: video.duration,
            preparing_since: Instant::now(),
            video_worker: Some(video_worker),
            frames,
            next_frame: None,
            audio,
            stopping_audio: None,
            warning,
            started: false,
            silent_clock: None,
            elapsed: 0.0,
        }
    }

    /// Cancel decoding and return the workers so the UI can poll for cleanup.
    pub fn stop(mut self) -> StoppingPlayback {
        if let Some(worker) = &self.video_worker {
            worker.cancel();
        }
        StoppingPlayback {
            workers: [
                self.video_worker.take(),
                self.audio
                    .take()
                    .and_then(audio::Output::stop)
                    .or_else(|| self.stopping_audio.take()),
            ],
        }
    }

    pub fn poll(&mut self) -> Result<Update, String> {
        if let Some(result) = self.video_worker.as_ref().and_then(Worker::poll) {
            self.video_worker = None;
            result?;
        }
        if self.next_frame.is_none() {
            self.next_frame = self.frames.try_recv().ok();
        }
        if let Some(error) = self.audio.as_mut().and_then(audio::Output::failure) {
            self.use_silent_clock(Some(error));
        }

        let now = Instant::now();
        if !self.started {
            if self.next_frame.is_none() && self.video_worker.is_none() {
                return Err("No preview frames were found. Seek earlier and try again.".into());
            }
            if now.duration_since(self.preparing_since) >= STARTUP_TIMEOUT {
                return Err(
                    "Playback could not buffer in time. Seek to another position and try again."
                        .into(),
                );
            }
            if self.next_frame.is_none() || self.audio.as_ref().is_some_and(|audio| !audio.ready())
            {
                return Ok(self.update(None, false));
            }
            if let Some(audio) = &self.audio {
                if let Err(error) = audio.play() {
                    self.use_silent_clock(Some(error));
                }
            } else {
                self.use_silent_clock(None);
            }
            self.started = true;
        }

        if let Some(audio) = &self.audio {
            let (elapsed, ended) = audio.position(now);
            self.elapsed = self.elapsed.max(elapsed);
            if ended {
                self.use_silent_clock(None);
            }
        }
        if let Some((anchor, elapsed)) = self.silent_clock {
            self.elapsed = elapsed + now.saturating_duration_since(anchor).as_secs_f64();
        }
        let due = (self.elapsed * FRAMES_PER_SECOND) as usize;
        let mut frame = None;
        // Bound the work in one paint even when the window resumes after being minimized.
        for _ in 0..5 {
            if self
                .next_frame
                .as_ref()
                .is_none_or(|frame| frame.index > due)
            {
                break;
            }
            frame = self.next_frame.take().map(|frame| frame.rgb);
            self.next_frame = self.frames.try_recv().ok();
        }
        Ok(self.update(frame, self.origin + self.elapsed >= self.duration))
    }

    fn update(&mut self, frame: Option<Vec<u8>>, finished: bool) -> Update {
        Update {
            position: (self.origin + self.elapsed).min(self.duration),
            frame,
            warning: self.warning.take(),
            finished,
        }
    }

    fn use_silent_clock(&mut self, warning: Option<String>) {
        if let Some(audio) = self.audio.take() {
            self.stopping_audio = audio.stop();
        }
        self.silent_clock = Some((Instant::now(), self.elapsed));
        if warning.is_some() {
            self.warning = warning;
        }
    }
}

fn read_block(reader: &mut impl Read, bytes: &mut [u8]) -> io::Result<usize> {
    let mut offset = 0;
    while offset < bytes.len() {
        match reader.read(&mut bytes[offset..]) {
            Ok(0) => break,
            Ok(count) => offset += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(offset)
}

fn send_bounded<T>(sender: &SyncSender<T>, mut item: T, stop: &AtomicBool) -> bool {
    while !stop.load(Ordering::Relaxed) {
        match sender.try_send(item) {
            Ok(()) => return true,
            Err(TrySendError::Full(pending)) => {
                item = pending;
                thread::sleep(Duration::from_millis(4));
            }
            Err(TrySendError::Disconnected(_)) => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_returns_before_the_decoder_finishes_cleanup() {
        let (cancelled, observe_cancel) = sync_channel(1);
        let (release, wait_for_release) = sync_channel(1);
        let worker = Worker::start(
            move |stop| {
                while !stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(1));
                }
                let _ = cancelled.send(());
                let _ = wait_for_release.recv_timeout(Duration::from_secs(5));
                Ok(())
            },
            || {},
        );
        let playback = Playback {
            origin: 0.0,
            duration: 1.0,
            preparing_since: Instant::now(),
            video_worker: Some(worker),
            frames: sync_channel(1).1,
            next_frame: None,
            audio: None,
            stopping_audio: None,
            warning: None,
            started: false,
            silent_clock: None,
            elapsed: 0.0,
        };

        let stopping = playback.stop();
        observe_cancel.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!stopping.is_finished());
        release.send(()).unwrap();
    }
}
