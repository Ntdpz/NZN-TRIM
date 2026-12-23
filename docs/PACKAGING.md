# Package NZN-TRIM for Windows x64

From a fresh checkout, download the pinned media tools before building or testing.

```powershell
pwsh -File scripts/fetch-ffmpeg.ps1
```

## Single-file executable

```powershell
pwsh -File installer/build-standalone.ps1
```

The script appends compressed copies of both tools to the executable at `dist/NZN-TRIM.exe`.

## Per-user installer

Install [Inno Setup 6](https://jrsoftware.org/isinfo.php) on the build machine. Point `$iscc` at `ISCC.exe`. Inno Setup is a build tool and is unnecessary on the user's machine.

```powershell
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Release build failed' }
New-Item -ItemType Directory -Force dist/portable | Out-Null
Copy-Item target/release/nzn-trim.exe dist/portable/NZN-TRIM.exe
& $iscc installer/NZN-TRIM.iss
if ($LASTEXITCODE) { throw 'Installer build failed' }
```

The installer is written to `dist/NZN-TRIM-Setup.exe`.

## Portable ZIP

From the project root, run:

```powershell
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Release build failed' }
New-Item -ItemType Directory -Force dist/portable/bin,dist/portable/docs | Out-Null
Copy-Item target/release/nzn-trim.exe dist/portable/NZN-TRIM.exe
Copy-Item bin/ffmpeg.exe,bin/ffprobe.exe,bin/LICENSE.txt,bin/GPL-3.0.txt dist/portable/bin
Copy-Item README.md,LICENSE,THIRD-PARTY-NOTICES.md dist/portable
Copy-Item docs/BENCHMARKS.md,docs/benchmark.ps1,docs/PACKAGING.md,docs/Rust-Licenses.html,docs/FFmpeg-buildconf.txt,docs/NZN-TRIM-preview.png dist/portable/docs
Copy-Item -Recurse -Force docs/Font-Licenses dist/portable/docs
Copy-Item -Recurse -Force docs/Rust-Std-Licenses dist/portable/docs
tar.exe -a -cf dist/NZN-TRIM-v1.1.2-windows-x64.zip -C dist/portable .
if ($LASTEXITCODE) { throw 'ZIP creation failed' }
```

Extract the ZIP into a fresh folder and launch the executable from there. To measure startup and RAM, run the benchmark script from an interactive PowerShell session and point it at the extracted executable.

```powershell
pwsh -File docs/benchmark.ps1 -Exe 'D:\NZN-TRIM\NZN-TRIM.exe'
```
## In-app update compatibility

Publish a stable GitHub Release with a `vMAJOR.MINOR.PATCH` tag matching the Cargo and installer versions. Attach the standalone `NZN-TRIM.exe` and the per-user `NZN-TRIM-Setup.exe` under those exact names. The updater requires GitHub to report a SHA-256 digest for each asset.

Run `./tests/updater-smoke.ps1` from the repository root on Windows to verify portable replacement, restart, rollback and rejection of a mismatched digest using disposable executables.
