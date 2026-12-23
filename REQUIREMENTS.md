# NZN-TRIM V1 requirements

## Scope

Build a portable, offline Windows 10/11 x64 application to remove the head and tail of large GoPro and other MP4/MOV files using stream copy. Use Rust, Cargo, egui/eframe, FFmpeg and FFprobe.

## Features

| ID | Requirement |
| --- | --- |
| FR-01 | Native file picker and drag and drop. MP4/MOV with H.264 or HEVC. Unicode paths including Thai. Read inputs larger than 4 GB. |
| FR-02 | Display name, size, duration, resolution, FPS and codec from file metadata and FFprobe. |
| FR-03 | Seek and show a downscaled preview frame on demand. Support continuous preview with sound and Play/Pause on Space. Decode on background workers with bounded buffers. |
| FR-04 | Change start and end with timeline handles or timestamp fields. Show duration and validate the range. Warn about keyframe alignment. |
| FR-05 | Select destination. Export video and audio with FFmpeg `-c copy`. Preserve source resolution, codec, cadence and encoded quality, with compatible audio, metadata and additional streams. Preserve the original file. |
| FR-06 | Display progress and elapsed time. Allow cancellation. Keep the window responsive, clean incomplete outputs on failure or cancellation, and show actionable errors. |
| FR-07 | On user request, check GitHub Releases for a newer stable version. Verify the downloaded asset against its release SHA-256 digest before installing it in place and restarting. Wait for active imports and exports before restarting. |

Use a single native window with light and dark themes. Import, playback and export work without installation, administrator access, telemetry, analytics, a background service or internet access. Updates contact GitHub only when requested. Use bounded caching and no generated proxy video or temporary full-resolution input copy. Keep idle CPU and RAM low. Keep media tools in `bin/` and isolate media processing from GUI state.

## Acceptance and delivery

- Import and trim a GoPro MP4 larger than 4 GB. Verify codec, dimensions and FPS with FFprobe and check that the source is unchanged.
- Verify stream copy, keyframe timing, responsive export, cancellation and failure cleanup. Check missing tools, corrupt input and insufficient disk space.
- Verify that the portable ZIP opens on a clean Windows machine with no development environment.
- Measure cold startup against 2 s, idle RAM against 80 MB excluding FFmpeg, and executable size against 20 MB excluding FFmpeg. Test inputs larger than 50 GB.
- Deliver Rust source, Windows x64 release, single-file portable executable, per-user installer, portable ZIP, tests, build and usage documentation, license notices and benchmark results.

## V1 exclusions

Multi-track editing, filters, transitions, compression, frame-accurate re-encoding, batch processing, merging, cloud integration and AI features.
