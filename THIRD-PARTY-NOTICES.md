# Third-party notices

## FFmpeg

NZN-TRIM invokes FFmpeg and FFprobe as separate programs. The supplied Windows x64 executables are from the static LGPL build by FFmpeg-Builds. FFmpeg is copyright the FFmpeg developers and contributors. This variant enables LGPL version 3 or later.

- Build version `n8.1.4-43-gfc652537fd-20261221`. [Upstream release](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/autobuild-2026-12-21-12-44)
- Exact FFmpeg source revision `fc652537fd46691a7f29c9dcd2de4aaca45cec6f`. [Source snapshot](https://github.com/FFmpeg/FFmpeg/archive/fc652537fd46691a7f29c9dcd2de4aaca45cec6f.tar.gz)
- The upstream build recipes, dependency revisions and patches are recorded at `ffcad35d070bd4931eca7d11357d5bf17a106f5a`. [Build scripts and source references](https://github.com/FFmpeg-Builds/FFmpeg-Builds/tree/ffcad35d070bd4931eca7d11357d5bf17a106f5a)
- [License text](bin/LICENSE.txt), [GPL v3 text incorporated by LGPL v3](bin/GPL-3.0.txt), and [recorded FFmpeg configuration](docs/FFmpeg-buildconf.txt). [FFmpeg licensing information](https://ffmpeg.org/legal.html)

| Binary | SHA-256 |
| --- | --- |
| `ffmpeg.exe` | `aba2cc7ecccc3adca53d95c0efa8085d05ec9e34c7741a202da8265271b2037e` |
| `ffprobe.exe` | `f0085d59f972789879d0827be2df93d4d1dd842d37a814520dbd6732bcaea971` |

## Rust libraries and fonts

See the [Windows x64 runtime dependency notices](docs/Rust-Licenses.html) for licenses and crate versions, the [Rust toolchain notices](docs/Rust-Std-Licenses/) for the standard library, and [Font-Licenses](docs/Font-Licenses/) for the egui font assets. The app uses Segoe UI and Leelawadee UI from the host Windows fonts folder when available.

The app header, Windows icon and installer use the new NZN-TRIM owl mark. The original NZN profile artwork supplied by the project owner served as a visual reference.

## Installer

The Windows installer was built with Inno Setup 6.4.3. [Inno Setup license](docs/Inno-Setup-LICENSE.txt)
