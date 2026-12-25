pub mod playback;
mod process;
#[cfg(feature = "standalone")]
mod standalone;

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

use serde::Deserialize;

use crate::{
    core::CANCELLED,
    models::{Exported, Range, Video},
};

#[derive(Clone)]
pub struct Tools {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    #[cfg(feature = "standalone")]
    _temporary: Option<std::sync::Arc<tempfile::TempDir>>,
}

impl Tools {
    #[cfg(feature = "standalone")]
    pub fn bundled() -> Result<Self, String> {
        standalone::unpack().map_err(|error| {
            format!("Could not prepare the media tools. Check that your temporary folder is writable and has at least 300 MB free. {error}")
        })
    }

    #[cfg(not(feature = "standalone"))]
    pub fn bundled() -> Result<Self, String> {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let beside = executable
            .parent()
            .ok_or("Could not locate the application folder.")?
            .join("bin");
        let tools = Self::from_directory(&beside);
        if tools.check().is_ok() {
            return Ok(tools);
        }
        #[cfg(debug_assertions)]
        {
            let workspace =
                Self::from_directory(&Path::new(env!("CARGO_MANIFEST_DIR")).join("bin"));
            if workspace.check().is_ok() {
                return Ok(workspace);
            }
        }
        tools.check()?;
        Ok(tools)
    }

    pub fn from_directory(folder: &Path) -> Self {
        Self {
            ffmpeg: folder.join("ffmpeg.exe"),
            ffprobe: folder.join("ffprobe.exe"),
            #[cfg(feature = "standalone")]
            _temporary: None,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        for path in [&self.ffmpeg, &self.ffprobe] {
            if !path.is_file() {
                return Err(format!(
                    "Missing {}. Reinstall the app or extract the full portable ZIP, then reopen the app.",
                    path.display()
                ));
            }
        }
        Ok(())
    }

    #[cfg(feature = "standalone")]
    pub fn verify_embedded_tools() -> Result<(), String> {
        let tools = Self::bundled()?;
        for (name, path) in [("ffmpeg", &tools.ffmpeg), ("ffprobe", &tools.ffprobe)] {
            let mut command = process::command(path);
            command.arg("-version");
            let version = process::capture(
                command,
                &AtomicBool::new(false),
                Duration::from_secs(10),
                64 * 1024,
            )?;
            if !version.starts_with(format!("{name} version ").as_bytes()) {
                return Err(format!(
                    "Unexpected version output from the embedded {name}."
                ));
            }
        }
        Ok(())
    }

    fn preview_input(&self, video: &Video, timestamp: f64, threads: &str) -> Command {
        let mut command = process::command(&self.ffmpeg);
        command
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-protocol_whitelist",
                "file,pipe",
                "-threads",
                threads,
                "-ss",
                &format!("{timestamp:.6}"),
                "-f",
                "mov",
                "-i",
            ])
            .arg(&video.path);
        command
    }

    pub fn probe(&self, path: &Path, stop: &AtomicBool) -> Result<Video, String> {
        extension(path)?;
        let path = path
            .canonicalize()
            .map_err(|e| format!("Cannot open this video. {e}"))?;
        let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("Choose a video file.".into());
        }
        let mut command = process::command(&self.ffprobe);
        command.args([
            "-v", "error", "-protocol_whitelist", "file", "-f", "mov",
            "-show_entries", "format=duration:stream=index,codec_type,codec_name,codec_tag_string,width,height,avg_frame_rate,r_frame_rate:stream_disposition=attached_pic",
            "-of", "json", "-i",
        ]).arg(&path);
        let bytes = process::capture(command, stop, Duration::from_secs(25), 1024 * 1024)?;
        let probe: Probe = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Invalid video metadata. {error}"))?;
        let duration = probe
            .format
            .duration
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|d| d.is_finite() && *d > 0.0)
            .ok_or("This video has no readable duration.")?;
        let stream = probe
            .streams
            .iter()
            .find(|stream| {
                stream.codec_type.as_deref() == Some("video")
                    && stream.disposition.attached_pic == 0
            })
            .ok_or("This file has no video stream.")?;
        let fps = rate(stream.avg_frame_rate.as_deref())
            .or_else(|| rate(stream.r_frame_rate.as_deref()))
            .unwrap_or(0.0);
        Ok(Video {
            path,
            bytes: metadata.len(),
            duration,
            width: stream.width.unwrap_or(0),
            height: stream.height.unwrap_or(0),
            fps,
            codec: stream.codec_name.clone().unwrap_or_default(),
            stream: stream.index,
            data_tags: probe
                .streams
                .iter()
                .filter(|stream| stream.codec_type.as_deref() == Some("data"))
                .filter_map(|stream| Some((stream.index, stream.codec_tag_string.clone()?)))
                .collect(),
            audio_codecs: probe
                .streams
                .into_iter()
                .filter(|stream| stream.codec_type.as_deref() == Some("audio"))
                .map(|stream| stream.codec_name.unwrap_or_default())
                .collect(),
        })
    }

    pub fn preview(
        &self,
        video: &Video,
        timestamp: f64,
        stop: &AtomicBool,
    ) -> Result<image::RgbaImage, String> {
        let tail = (1.0 / video.fps.max(1.0)).min(video.duration * 0.5);
        let timestamp = timestamp.clamp(0.0, video.duration - tail);
        let mut command = self.preview_input(video, timestamp, "2");
        command.args([
            "-map",
            &format!("0:{}", video.stream),
            "-frames:v",
            "1",
            "-filter_threads",
            "1",
            "-vf",
            "scale=w='min(640,iw)':h='min(360,ih)':force_original_aspect_ratio=decrease",
            "-threads",
            "1",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ]);
        let bytes = process::capture(command, stop, Duration::from_secs(20), 2 * 1024 * 1024)?;
        if bytes.is_empty() {
            return Err("No frame at this time. Move the playhead slightly earlier.".into());
        }
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map(|frame| frame.into_rgba8())
            .map_err(|error| format!("Could not show preview. {error}"))
    }

    pub fn export(
        &self,
        video: &Video,
        range: Range,
        output: &Path,
        stop: &AtomicBool,
        progress: &AtomicU64,
    ) -> Result<Exported, String> {
        let range = range.validate(video.duration)?;
        let suffix = extension(output)?;
        let output = ExportOutput::prepare(output, suffix)?;
        // Only the owned staging file is passed to FFmpeg, even if the destination appears mid-export.
        let mut command = process::command(&self.ffmpeg);
        command
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-y",
                "-xerror",
                "-nostats",
                "-progress",
                "pipe:1",
                "-protocol_whitelist",
                "file,pipe",
                "-ss",
                &format!("{:.6}", range.start),
                "-f",
                "mov",
                "-i",
            ])
            .arg(&video.path)
            .args(["-t", &format!("{:.6}", range.duration()), "-map", "0"]);
        let mut omitted_scene_data = false;
        for (index, tag) in &video.data_tags {
            // FFmpeg cannot mux GoPro's fdsc format. In MP4 the muxer writes
            // tmcd from the stream timecode tag instead of accepting its raw track.
            if tag == "fdsc" || (suffix == "mp4" && tag == "tmcd") {
                command.args(["-map", &format!("-0:{index}")]);
                omitted_scene_data |= tag == "fdsc";
            }
        }
        command
            .args([
                "-map_metadata",
                "0",
                "-copy_unknown",
                "-c",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "-movflags",
                "use_metadata_tags",
            ])
            .arg(output.staging.path());
        process::run(command, stop, None, |reader| {
            for line in BufReader::new(reader).lines() {
                let line = line?;
                if let Some(micros) = line
                    .strip_prefix("out_time_us=")
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    progress.fetch_max(micros, Ordering::Relaxed);
                }
            }
            Ok(())
        })?;
        let exported = self.probe(output.staging.path(), stop)?;
        if exported.codec != video.codec
            || exported.width != video.width
            || exported.height != video.height
            || exported.audio_codecs != video.audio_codecs
        {
            return Err(
                "The exported video or audio streams do not match the source. No output was saved."
                    .into(),
            );
        }
        if stop.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        Ok(Exported {
            path: output.publish()?,
            duration: exported.duration,
            omitted_scene_data,
        })
    }
}

struct ExportOutput {
    destination: PathBuf,
    staging: tempfile::NamedTempFile,
}

impl ExportOutput {
    fn prepare(destination: &Path, suffix: &str) -> Result<Self, String> {
        if destination
            .try_exists()
            .map_err(|error| error.to_string())?
        {
            return Err("That file already exists. Choose a new output filename.".into());
        }
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|error| format!("Choose an existing output folder. {error}"))?;
        let destination = parent.join(
            destination
                .file_name()
                .ok_or("Choose an output filename.")?,
        );
        let staging = tempfile::Builder::new()
            .prefix(".nzn-trim-")
            .suffix(&format!(".{suffix}"))
            .tempfile_in(parent)
            .map_err(|error| format!("Cannot write to the output folder. {error}"))?;
        Ok(Self {
            destination,
            staging,
        })
    }

    fn publish(self) -> Result<PathBuf, String> {
        self.staging
            .persist_noclobber(&self.destination)
            .map_err(|error| {
                format!(
                    "Could not save the output. Use a new name in a writable folder. {}",
                    error.error
                )
            })?;
        Ok(self.destination)
    }
}

pub fn extension(path: &Path) -> Result<&'static str, String> {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mp4") => Ok("mp4"),
        Some("mov") => Ok("mov"),
        _ => Err("Choose an MP4 or MOV file.".into()),
    }
}

#[derive(Deserialize)]
struct Probe {
    format: Format,
    streams: Vec<Stream>,
}

#[derive(Deserialize)]
struct Format {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct Stream {
    index: u32,
    codec_type: Option<String>,
    codec_name: Option<String>,
    codec_tag_string: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

fn rate(value: Option<&str>) -> Option<f64> {
    let (num, den) = value?.split_once('/')?;
    let rate = num.parse::<f64>().ok()? / den.parse::<f64>().ok()?;
    (rate.is_finite() && rate > 0.0).then_some(rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_preserves_a_destination_created_after_staging() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("trim.mp4");
        let output = ExportOutput::prepare(&destination, "mp4").unwrap();
        let staged_path = output.staging.path().to_owned();
        fs::write(&staged_path, b"staged export").unwrap();

        fs::write(&destination, b"another process's file").unwrap();

        assert!(output.publish().is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"another process's file");
        assert!(!staged_path.exists());
    }
}
