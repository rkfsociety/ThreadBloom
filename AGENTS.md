# ThreadBloom development

- Android is the only supported game platform. Ship one APK through GitHub Releases and preserve older releases.
- Keep gameplay rules and the solver in thread-core independent of Android and rendering.
- Keep the Android client in thread-game. Use Rust, wgpu and WGSL without a game engine.
- Design for portrait touch input, low-power mobile GPUs and lifecycle interruptions.
- Keep level authoring and validation in thread-tools and web/editor.html as a development tool. Never ship a web game or generate player content at runtime.
- Use original assets and record the provenance of additions.
- Run cargo fmt --all --check, cargo test --workspace --locked and cargo clippy --workspace --all-targets --locked -- -D warnings.
- Validate and solve every file in assets/levels after content changes. Replay rack indices using the same winding rules as Android. Keep the picture passive. One pixel is one thread, wound from the bottom with column gravity. New levels use 5–8 slots, fixed equal spool capacity of at least 30, and at most 10 queues of 10 spools. Legacy saves retain their original rules and layouts. Keep spools rigid with a uniform pixel scale. No ads or notifications.
- Never commit signing keys or passwords. Production signing uses GitHub Actions secrets.
- Dense pictures support up to 128×128 cells. Verify authored witnesses with parallel winding rounds and preserve each published layout revision for started saves. Check opening risk and thread counts across the authored difficulty sequence.
- Record verified work in ROADMAP.md. Physical-device checks remain open until performed.
- Work on main without force-pushing or overwriting unrelated changes.
