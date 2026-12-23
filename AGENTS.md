# NZN-TRIM

- Read [REQUIREMENTS.md](REQUIREMENTS.md) for the V1 scope.
- Target Windows 10/11 x64 with Rust, egui/eframe and the bundled FFmpeg CLI tools.
- Run decoding, probing and export on background workers. Keep frame buffering bounded.
- Export only with stream copy. Preserve the source and publish the staged export without replacing any existing path.
- Before packaging, run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. Run the fixture-backed tests relevant to any change to media processing.
