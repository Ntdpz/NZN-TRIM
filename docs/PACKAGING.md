# Package NZN-TRIM for Windows x64

From a fresh checkout, download the pinned media tools before building or testing.

```powershell
pwsh -File scripts/fetch-ffmpeg.ps1
```

## Single-file executable

```powershell
pwsh -File installer/build-standalone.ps1
```

The script appends compressed copies of both tools, then runs the staged executable to verify it can unpack and run FFmpeg and FFprobe before publishing `dist/NZN-TRIM.exe`. Pass `-OutputPath` to check a build at a separate path.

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
tar.exe -a -cf dist/NZN-TRIM-v1.2.1-windows-x64.zip -C dist/portable .
if ($LASTEXITCODE) { throw 'ZIP creation failed' }
```

Extract the ZIP into a fresh folder and launch the executable from there. To measure startup and RAM, run the benchmark script from an interactive PowerShell session and point it at the extracted executable.

```powershell
pwsh -File docs/benchmark.ps1 -Exe 'D:\NZN-TRIM\NZN-TRIM.exe'
```
## In-app update compatibility

**Check for updates** reads the repository's latest stable GitHub Release. Pushing a commit and a version tag alone leaves the updater on the previous Release.

1. Match the version in `Cargo.toml`, the `nzn-trim` entry in `Cargo.lock`, and the installer metadata. Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`, plus the fixture tests relevant to any media changes.
2. Commit and push the source. Push a `vMAJOR.MINOR.PATCH` tag pointing to that commit. Build the standalone and installer from the tagged source using the steps above.
3. Upload `NZN-TRIM.exe` and `NZN-TRIM-Setup.exe` to a draft Release under those exact names. Compare each GitHub asset's SHA-256 digest with `Get-FileHash -Algorithm SHA256` on the local file. When querying a draft through the GitHub API, use its release ID or the releases list.
4. Publish the Release as stable and mark it as latest. Confirm that the latest-release endpoint returns the new tag and the same two asset digests.
5. Run the previous version's updater in check mode against both a portable executable path and the registered per-user installation path. Confirm it returns the new tag and selects `NZN-TRIM.exe` for portable use and `NZN-TRIM-Setup.exe` for the installation. Leave the user's installation in place if they plan to test the update themselves.

Run `./tests/updater-smoke.ps1` from the repository root on Windows to verify offline asset selection for portable and per-user installs, plus portable replacement, restart, rollback and rejection of a mismatched digest using disposable executables.
