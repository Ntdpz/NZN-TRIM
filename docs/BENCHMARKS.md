# NZN-TRIM 1.0.0 performance report

## Test environment

Windows 11 Pro x64 (build 26300), Intel Core Ultra 9 275HX, Intel Graphics and NVIDIA RTX 5090 Laptop GPU. Release compiled for `x86_64-pc-windows-msvc` with Rust 1.100.1. FFmpeg build `n8.1.4-43-gfc652537fd-20261221`.

## Results

| Measure | Target | Observed |
| --- | --- | --- |
| First process launch to window handle | Under 2 s | 0.774 s |
| Two subsequent process launches | Under 2 s | 0.289 s, 0.216 s |
| Idle process working set | Under 80 MB | 84.06–87.18 MiB (about 88.1–91.4 MB), above target |
| Idle process private commit | Recorded separately | 60.72–61.35 MiB |
| Application executable | Under 20 MB | 5,483,008 bytes (5.48 MB), excluding FFmpeg |
| Large GoPro-profile input | Over 4 GB | 4,551,512,712 bytes read, 3,184,307,056 bytes exported |
| 4.55 GB fixture elapsed | Measured | 19.35 s for probe, seek preview, export and output verification |
| Very large GoPro-profile input | Over 50 GB | 51,403,261,706 bytes read, 6,168,443,501 bytes exported |
| 51.40 GB fixture elapsed | Measured | 49.20 s for probe, seek preview, export and output verification |

Fresh process startup was measured from the extracted portable ZIP until a visible main window handle existed. The first process launch measurement did not flush the OS page cache. Memory was sampled after three idle seconds with no media loaded and no child FFmpeg processes. Reproduce using [benchmark.ps1](benchmark.ps1). The screenshot shows version 1.1.0 running with the GoPro HERO8 sample.

## Compare idle performance

From the repository root in an interactive PowerShell session, compare two builds of the same package type on the same Windows machine:

```powershell
pwsh -File tests/idle-performance.ps1 -BaselineExe 'D:\baseline\NZN-TRIM.exe' -Exe 'D:\candidate\NZN-TRIM.exe' -MeasureGraphics -ReportOnly
```

The test alternates launch order and records the executable hashes. Omit `-BaselineExe` to check one build. Omit `-ReportOnly` to fail when any candidate run reaches 80,000,000 bytes of idle working set or 2,000 milliseconds of startup time. `-MeasureGraphics` counts resident pages in recognized graphics DLLs through [QueryWorkingSetEx](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-queryworkingsetex). The DLL figures exclude driver heap allocations and GPU memory.

## Media verification

- The original HERO5 sample trimmed successfully with video, audio, `gpmd` telemetry and timecode. V1 omits the unsupported `fdsc` scene track and reports it after export.
- The 4.55 GB test fixture was assembled by stream-copying the HERO5 sample repeatedly. H.264, dimensions and FPS were checked with FFprobe. Source size and modification time were recorded before and after export.
- The 51.40 GB fixture used the same sample. The export started at 65% of the input and FFprobe confirmed the output codec, dimensions and FPS. Source size and modification time were unchanged. During fixture assembly, FFmpeg raised an assertion while finishing the generated timecode track. The fixture retained readable H.264, AAC and `gpmd` tracks, and a frame near the end decoded successfully. The NZN-TRIM export finished successfully.
- The H.264 and AAC integration test compares encoded packet hashes with the input and verifies that the exported video begins at the preceding keyframe for a non-keyframe start. It also checks Thai paths and the retained title tag.
- The HEVC test used a 384 × 216, 30 FPS MOV fixture with AAC. It confirmed preview, stream copy, output codec, dimensions and frame rate.
- The failure tests check missing tools, corrupt files, existing output, invalid ranges and cancellation cleanup. A subprocess generates the disk-full error message for the error-path test.

GoPro test clips were from [GoPro's sample repository at revision 40a3826](https://github.com/gopro/gpmf-parser/tree/40a3826be167b7683a1500d68ef8faad560e7148/samples). The large fixture is an expanded test file assembled from the sample. Its timing and telemetry are suitable for media I/O tests.

## Platform verification limits

The Windows 11 host was also used to develop the app. PE imports for the app are Windows system DLLs. A clean Windows 10 or clean Windows 11 installation was unavailable for a separate smoke test. The disk-full path was simulated without filling a disk.
