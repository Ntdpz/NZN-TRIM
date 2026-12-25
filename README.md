<div align="center">
  <p><strong>English</strong> · <a href="README.th.md" lang="th">ภาษาไทย</a></p>
  <img src="assets/cover.png" alt="NZN-TRIM owl logo beside the app's video preview and trim timeline" width="100%">
  <h1>NZN-TRIM</h1>
  <p><strong>Trim MP4 and MOV files offline on Windows without re-encoding.</strong></p>
  <p>
    <a href="https://github.com/Ntdpz/NZN-TRIM/releases/latest"><img src="https://img.shields.io/github/v/release/Ntdpz/NZN-TRIM?style=for-the-badge&amp;label=Version&amp;color=ff6b6b" alt="Latest version"></a>
    <a href="https://github.com/Ntdpz/NZN-TRIM/releases"><img src="https://img.shields.io/github/downloads/Ntdpz/NZN-TRIM/total?style=for-the-badge&amp;label=Downloads&amp;color=1dd1a1" alt="Total downloads"></a>
    <img src="https://img.shields.io/badge/Free-100%25_Open_Source-48dbfb?style=for-the-badge" alt="Free and open source">
  </p>
  <br>
  <a href="https://github.com/Ntdpz/NZN-TRIM/releases/latest"><img src="assets/btn-download-nzn.png" height="80" alt="Download the latest version"></a>
  <p><sub>Windows 10/11 x64 · <a href="https://github.com/Ntdpz/NZN-TRIM/releases">All releases</a></sub></p>
</div>

---

## Screenshots

<div align="center">
  <a href="assets/screen-1.png"><img src="assets/screen-1.png" width="240" alt="Start screen with the drop area and Open video button"></a>
  <a href="assets/screen-2.png"><img src="assets/screen-2.png" width="240" alt="Video preview with the selected trim range on the timeline"></a>
  <a href="assets/screen-3.png"><img src="assets/screen-3.png" width="240" alt="Completed lossless export showing the measured clip duration"></a>
</div>

---

## Features

- **Preview and trim large recordings.** Open H.264 or HEVC video in MP4 or MOV, including large GoPro files. Preview with sound and set the range with timeline handles or timestamps.
- **Preserve encoded quality.** FFmpeg copies the original video and compatible audio streams. The app reports export progress, supports cancellation, and saves the result to a new file.
- **Work offline.** Import, preview, and export run locally. The app contacts GitHub when you request an update check.

---

## Download and install

Open the [latest stable release](https://github.com/Ntdpz/NZN-TRIM/releases/latest), expand **Assets**, and choose a build for Windows 10/11 x64. Both downloads include FFmpeg and FFprobe.

| Download | How it runs |
| --- | --- |
| [NZN-TRIM.exe](https://github.com/Ntdpz/NZN-TRIM/releases/download/v1.2.0/NZN-TRIM.exe) | Single-file portable build. Open it directly. The embedded media tools unpack to a temporary folder and are removed on normal exit. |
| [NZN-TRIM-Setup.exe](https://github.com/Ntdpz/NZN-TRIM/releases/download/v1.2.0/NZN-TRIM-Setup.exe) | Per-user installer with a Start menu shortcut and uninstall support in Windows Settings. |

See the [v1.2.0 release notes](https://github.com/Ntdpz/NZN-TRIM/releases/tag/v1.2.0) or check the [latest release](https://github.com/Ntdpz/NZN-TRIM/releases/latest).

### Updating from the app

Choose **Check for updates → Update & restart**. NZN-TRIM downloads and verifies the stable GitHub Release, waits for any active import or export, then updates the current installation and reopens. Save any trim work first. Portable updates need write access to the folder containing the executable.

If your version has no **Check for updates** button, install a release that includes it once to enable future in-app updates.

## Quick start

1. Open the portable EXE or install NZN-TRIM and launch it from the Start menu.
2. Click **Open video**, press **Ctrl+O**, or drop an MP4 or MOV onto the window.
3. Click **Play** or press **Space** to preview with sound. Pause to inspect a frame, then drag the orange handles or enter the Start and End times in seconds, `MM:SS.mmm`, or `HH:MM:SS.mmm`.
4. Click **Export lossless** and choose a new destination. The app shows progress and elapsed time. Use **Cancel** to stop the export.

The playhead shows the requested preview time. The timeline endpoints show original duration and the **Selected** field shows the requested duration. The final status shows the measured duration of the exported file. Use **Light theme** or **Dark theme** in the header. The app starts in the dark NZN profile palette.

### Frame preview and video playback

**Play** starts from the playhead and uses the default Windows sound output. **Pause** keeps the playhead at its current position. Clicking the timeline, dragging a trim handle or seeking with the keyboard pauses playback and shows the selected frame. Press Play again to resume. At the end of the source, Play starts over. The app plays the first audio track when the source has one.

The preview streams downscaled frames and audio through small buffers. The exported segment uses the original encoded video and audio streams.

### Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Ctrl+O` | Open a video |
| `Space` | Play or pause the preview |
| `←` / `→` | Move the playhead by 1 second |
| `Shift+←` / `Shift+→` | Move the playhead by 5 seconds |
| `Home` / `End` | Jump to the beginning or end of the source |
| `I` / `O` | Set the trim start or end to the playhead |
| `Ctrl+E` | Open the export dialog for a valid selection |
| `Esc` | Cancel an active export |

Click outside the Start or End field to use playback, timeline and export shortcuts. Inside the fields, the arrow keys still edit the timestamp.

The desktop icon and header feature a geometric owl designed for NZN-TRIM. Its orange and amber brackets evoke the start and end handles on the trim timeline. The dark theme uses amber `#FFB454` on charcoal `#17191C`. The light theme uses burnt orange `#9A4315` on soft gray `#F5F5F4`.

Stream copy starts from a usable keyframe near the requested start and may retain footage immediately before it. GOP structure, packet boundaries and track timing can change the exported duration. Average FPS in variable-frame-rate footage can differ when measured over a shorter segment because cadence is measured over the packets in that segment. [FFmpeg seeking and stream copy](https://ffmpeg.org/ffmpeg.html)

Export retains GoPro `gpmd` telemetry when the selected container supports it. GoPro `fdsc` scene data is omitted and reported on success. For MP4, FFmpeg uses the source timecode tag to write the timecode track when present. Keep the original camera file if its native metadata structure is needed.

## Build on Windows

Install Rust stable with the `x86_64-pc-windows-msvc` toolchain and Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. The SDK builds the Windows icon resource. The executable uses the static C runtime. The target machine needs a Windows-compatible graphics driver for the native OpenGL UI.

```powershell
git clone https://github.com/Ntdpz/NZN-TRIM.git
cd NZN-TRIM
pwsh -File scripts/fetch-ffmpeg.ps1
cargo build --release --locked
```

The fetch script verifies the pinned Windows x64 FFmpeg and FFprobe builds before placing them in `bin/`. The two release downloads already include both tools and run offline. See [third-party notices](THIRD-PARTY-NOTICES.md) for the builds and source references.

Copy `target\release\nzn-trim.exe` to the portable folder as `NZN-TRIM.exe` and place `bin\ffmpeg.exe` and `bin\ffprobe.exe` in its sibling `bin` folder. See [packaging](docs/PACKAGING.md) for the single-file build, installer and ZIP commands. For development, `cargo run --locked` uses the project's `bin` as a fallback.

## Verify

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The default tests generate short H.264 and AAC fixtures locally. They exercise Thai paths, preview, metadata, validation, keyframe cuts, packet identity, missing tools, corrupt input, cancellation and cleanup.

Run the playback test on a PC with an active Windows sound output.

```powershell
cargo test --locked --test media previews_video_and_audio_from_a_seek_position -- --ignored
```

```powershell
$env:NZN_GOPRO_SAMPLE = 'D:\Videos\original-gopro.mp4'
cargo test --locked --test media original_gopro_tracks -- --ignored --nocapture
$env:NZN_HEVC_SAMPLE = 'D:\Videos\hevc-with-audio.mov'
cargo test --locked --test media hevc_mov -- --ignored --nocapture
$env:NZN_LARGE_VIDEO = 'D:\Videos\large-gopro.mp4'
cargo test --locked --test media large_gopro -- --ignored --nocapture
```

The GoPro track test expects H.264, AAC, `gpmd`, `tmcd` and `fdsc` in the original clip. The large-file test writes an output beside the input and cleans it up. Allow enough free space for the selected portion of the input.

## Architecture

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Native window, application icon and entry point |
| `src/ui/` | Timeline, branding, dialogs and editing state |
| `src/core/` | Cancellable background workers |
| `src/media/` | FFprobe, bounded frame preview and playback, stream copy and staged output |
| `src/models/`, `src/utils/` | Video and trim data, timestamp and size formatting |
| `tests/`, `docs/` | Integration tests, packaging and benchmarks |

FFmpeg writes to a staged file in the destination folder. The app verifies media streams with FFprobe and then commits the file without replacing any existing destination. The staged file is removed on normal failure, cancellation or app close.

## Troubleshooting

| Message or symptom | Action |
| --- | --- |
| Missing FFmpeg/FFprobe | Extract the entire ZIP. Check for both executables in the `bin` folder beside the app. |
| Video metadata cannot be read | Test the source in a trusted player. Recopy it from the camera or storage card if the recording is incomplete. |
| No frame at this time | Move the playhead earlier. Some files end with an audio or metadata tail. |
| Audio output unavailable | Check the default sound output in Windows, then pause and resume the preview. |
| Output already exists | Choose a new file name. |
| Output drive full or cannot write | Free space, use a writable folder, or use a drive that supports large files, such as NTFS or exFAT. |
| FFmpeg reports a stream is incompatible with the container | Try the source container type. Export uses stream copy in both modes. |

See the [performance report](docs/BENCHMARKS.md) for measured results.

## Contributing

Report bugs and feature requests in [GitHub Issues](https://github.com/Ntdpz/NZN-TRIM/issues). For a media issue, include the NZN-TRIM version, Windows version, container and codec, and the steps to reproduce it.

To submit a pull request, build from source, run the checks in [Verify](#verify), and describe the change and how you tested it.

## License

NZN-TRIM's source code is available under the [MIT License](LICENSE). Bundled tools, dependencies and fonts are covered by their respective licenses. [Third-party notices](THIRD-PARTY-NOTICES.md)

---

<div align="center">
  <br>
  <a href="https://github.com/Ntdpz"><img src="assets/signature-nzn.png" height="65" alt="Created by NZN"></a>
  <p>
    <strong>Developed by NZN</strong><br>
    <sub><a href="https://github.com/Ntdpz?tab=repositories">More NZN projects</a> · <a href="LICENSE">MIT License</a></sub>
  </p>
</div>
