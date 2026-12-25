#![cfg(windows)]

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

use nzn_trim::{
    media::{
        Tools,
        playback::{HEIGHT, Playback, WIDTH},
    },
    models::Range,
};
use serde_json::Value;

fn bin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bin")
}

fn fixture(path: &Path) {
    let result = Command::new(bin().join("ffmpeg.exe"))
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=384x216:r=30",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
            "-t",
            "5",
            "-c:v",
            "libopenh264",
            "-g",
            "60",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-metadata",
            "title=NZN fixture",
        ])
        .arg(path)
        .output()
        .expect("Run FFmpeg from bin/");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "requires a Windows audio output device"]
fn previews_video_and_audio_from_a_seek_position() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("พรีวิว พร้อมเสียง.mp4");
    fixture(&path);
    let tools = Tools::from_directory(&bin());
    let video = tools.probe(&path, &AtomicBool::new(false)).unwrap();
    assert!(video.has_audio());

    let start = 3.75;
    let mut player = Playback::start(tools.clone(), &video, start);
    let mut previous_position = start;
    let mut frames = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let update = player.poll().unwrap();
        assert!(update.warning.is_none(), "{:?}", update.warning);
        assert!(update.position >= previous_position);
        previous_position = update.position;
        if let Some(frame) = update.frame {
            assert_eq!(frame.len(), WIDTH * HEIGHT * 3);
            frames += 1;
        }
        if update.finished {
            assert_eq!(update.position, video.duration);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "preview timed out at {previous_position}"
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert!(frames >= 15, "only {frames} frames were displayed");

    let mut player = Playback::start(tools, &video, 0.0);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let update = player.poll().unwrap();
        assert!(update.warning.is_none(), "{:?}", update.warning);
        assert!(
            !update.finished,
            "playback ended before it could be stopped"
        );
        if update.frame.is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "no frame before stopping");
        thread::sleep(Duration::from_millis(10));
    }
    let started = Instant::now();
    let stopping = player.stop();
    let returned = started.elapsed();
    while !stopping.is_finished() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "workers did not stop"
        );
        thread::sleep(Duration::from_millis(5));
    }
    println!(
        "Playback stop returned in {returned:?}; cleanup finished in {:?}",
        started.elapsed()
    );
}

fn ffprobe(path: &Path) -> Value {
    let result = Command::new(bin().join("ffprobe.exe"))
        .args([
            "-v",
            "error",
            "-show_packets",
            "-show_streams",
            "-show_format",
            "-show_data_hash",
            "sha256",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn unicode_probe_preview_and_packet_copy() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("วิดีโอ ต้นฉบับ.mp4");
    let output = dir.path().join("วิดีโอ ตัดแล้ว.mp4");
    fixture(&input);
    let original = fs::read(&input).unwrap();
    let tools = Tools::from_directory(&bin());
    let stop = AtomicBool::new(false);
    let info = tools.probe(&input, &stop).unwrap();
    let preview = tools.preview(&info, 1.4, &stop).unwrap();
    assert_eq!(preview.dimensions(), (384, 216));
    assert_eq!(info.codec, "h264");
    assert_eq!(info.fps, 30.0);

    let selection = Range {
        start: 2.5,
        end: 4.2,
    };
    let progress = AtomicU64::new(0);
    let exported = tools
        .export(&info, selection, &output, &stop, &progress)
        .unwrap();
    assert!(exported.duration >= selection.duration() - 0.1);
    assert!(exported.duration <= selection.duration() + 2.1);
    assert!(progress.load(Ordering::Relaxed) > 0);
    assert_eq!(fs::read(&input).unwrap(), original);
    let a = ffprobe(&input);
    let b = ffprobe(&output);
    let streams = b["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 2);
    for (index, stream) in streams.iter().enumerate() {
        for key in ["codec_name", "width", "height", "r_frame_rate"] {
            assert_eq!(
                a["streams"][index][key], stream[key],
                "stream {index}, {key}"
            );
        }
    }
    assert_eq!(b["format"]["tags"]["title"], "NZN fixture");
    let packets = a["packets"].as_array().unwrap();
    let mut copied = [0, 0];
    let hashes: HashSet<_> = packets
        .iter()
        .map(|packet| {
            (
                packet["stream_index"].as_u64().unwrap(),
                packet["data_hash"].as_str().unwrap(),
            )
        })
        .collect();
    for packet in b["packets"].as_array().unwrap() {
        let index = packet["stream_index"].as_u64().unwrap();
        assert!(hashes.contains(&(index, packet["data_hash"].as_str().unwrap())));
        if index == 0 && copied[0] == 0 {
            assert!(packet["flags"].as_str().unwrap().starts_with('K'));
            let source_packet = packets
                .iter()
                .find(|p| p["data_hash"] == packet["data_hash"])
                .unwrap();
            let start: f64 = source_packet["pts_time"].as_str().unwrap().parse().unwrap();
            assert!((start - 2.0).abs() < 0.1, "first keyframe was {start}");
        }
        copied[index as usize] += 1;
    }
    assert!(copied.iter().all(|count| *count > 0));
}

#[test]
fn errors_leave_source_and_destination_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.mov");
    let bad = dir.path().join("broken.mp4");
    let output = dir.path().join("cancelled.mov");
    fixture(&input);
    fs::write(&bad, b"not a movie").unwrap();
    let tools = Tools::from_directory(&bin());
    let stop = AtomicBool::new(false);
    let progress = AtomicU64::new(0);
    let video = tools.probe(&input, &stop).unwrap();
    assert!(tools.probe(&bad, &stop).is_err());
    assert!(
        Tools::from_directory(dir.path())
            .check()
            .unwrap_err()
            .contains("Missing")
    );
    let selection = Range {
        start: 1.0,
        end: 4.0,
    };
    assert!(
        tools
            .export(&video, selection, &input, &stop, &progress)
            .is_err()
    );
    assert!(
        tools
            .export(
                &video,
                Range {
                    start: 5.0,
                    end: 2.0
                },
                &output,
                &stop,
                &progress
            )
            .is_err()
    );
    assert!(
        tools
            .export(
                &video,
                selection,
                &dir.path().join("missing/output.mov"),
                &stop,
                &progress
            )
            .is_err()
    );
    thread::scope(|scope| {
        let job = scope.spawn(|| tools.export(&video, selection, &output, &stop, &progress));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !fs::read_dir(dir.path()).unwrap().flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".nzn-trim-")
        }) {
            assert!(
                Instant::now() < deadline,
                "export did not create a staging file"
            );
            thread::sleep(Duration::from_millis(1));
        }
        stop.store(true, Ordering::Relaxed);
        assert_eq!(job.join().unwrap().unwrap_err(), "Cancelled.");
    });
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    assert!(input.is_file());
}

#[test]
#[ignore = "Provide an original GoPro clip in NZN_GOPRO_SAMPLE"]
fn original_gopro_tracks() {
    let input = PathBuf::from(std::env::var_os("NZN_GOPRO_SAMPLE").expect("NZN_GOPRO_SAMPLE"));
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("GoPro trim.mp4");
    let tools = Tools::from_directory(&bin());
    let stop = AtomicBool::new(false);
    let video = tools.probe(&input, &stop).unwrap();
    let selection = Range {
        start: 0.4,
        end: video.duration.min(5.0),
    };
    let export = tools
        .export(&video, selection, &output, &stop, &AtomicU64::new(0))
        .unwrap();
    assert!(export.omitted_scene_data);
    let after = ffprobe(&output);
    let streams = after["streams"].as_array().unwrap();
    for tag in ["avc1", "mp4a", "gpmd", "tmcd"] {
        assert!(
            streams.iter().any(|s| s["codec_tag_string"] == tag),
            "missing {tag}"
        );
    }
    assert!(!streams.iter().any(|s| s["codec_tag_string"] == "fdsc"));
}

#[test]
#[ignore = "Provide a HEVC MOV fixture with audio in NZN_HEVC_SAMPLE"]
fn hevc_mov() {
    let input = PathBuf::from(std::env::var_os("NZN_HEVC_SAMPLE").expect("NZN_HEVC_SAMPLE"));
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("HEVC trim.mov");
    let tools = Tools::from_directory(&bin());
    let stop = AtomicBool::new(false);
    let source = tools.probe(&input, &stop).unwrap();
    assert_eq!(source.codec, "hevc");
    assert!(tools.preview(&source, source.duration / 2.0, &stop).is_ok());
    let range = Range {
        start: source.duration * 0.1,
        end: source.duration * 0.8,
    };
    tools
        .export(&source, range, &output, &stop, &AtomicU64::new(0))
        .unwrap();
    let after = ffprobe(&output);
    let before = ffprobe(&input);
    for index in 0..2 {
        for attribute in ["codec_name", "width", "height", "r_frame_rate"] {
            assert_eq!(
                after["streams"][index][attribute],
                before["streams"][index][attribute]
            );
        }
    }
}

#[test]
#[ignore = "Provide a GoPro MP4 larger than 4 GB in NZN_LARGE_VIDEO"]
fn large_gopro() {
    let input = PathBuf::from(std::env::var_os("NZN_LARGE_VIDEO").expect("NZN_LARGE_VIDEO"));
    let directory = tempfile::tempdir_in(input.parent().unwrap()).unwrap();
    let output = directory.path().join("GoPro trim.mp4");
    let tools = Tools::from_directory(&bin());
    let stop = AtomicBool::new(false);
    let started = Instant::now();
    let metadata = fs::metadata(&input).unwrap();
    let video = tools.probe(&input, &stop).unwrap();
    assert!(video.bytes > 4_000_000_000);
    let preview = tools.preview(&video, video.duration * 0.55, &stop).unwrap();
    let (start, end) = if video.bytes >= 50_000_000_000 {
        (0.65, 0.77)
    } else {
        (0.15, 0.85)
    };
    let selection = Range {
        start: video.duration * start,
        end: video.duration * end,
    };
    let progress = AtomicU64::new(0);
    let exported = tools
        .export(&video, selection, &output, &stop, &progress)
        .unwrap();
    let checked = tools.probe(&output, &stop).unwrap();
    assert_eq!(
        (checked.codec, checked.width, checked.height),
        (video.codec, video.width, video.height)
    );
    assert!((checked.fps - video.fps).abs() < 0.05);
    assert_eq!(
        fs::metadata(&input).unwrap().modified().unwrap(),
        metadata.modified().unwrap()
    );
    assert_eq!(fs::metadata(&input).unwrap().len(), metadata.len());
    println!(
        "Input {} bytes, output {} bytes, preview {:?}, output {:.3}s, elapsed {:.2}s",
        video.bytes,
        checked.bytes,
        preview.dimensions(),
        exported.duration,
        started.elapsed().as_secs_f64()
    );
}
