# ThreadBloom development

- Android is the only supported game platform. Ship one APK through GitHub Releases.
- Keep gameplay rules and the solver in thread-core independent of Android and rendering.
- Keep the Android client in thread-game. Use Rust, wgpu and WGSL without a game engine.
- Design for portrait touch input, low-power mobile GPUs and lifecycle interruptions.
- Keep level generation and validation in the thread-tools CLI. Preserve web/editor.html as a development tool only. Never ship a web game.
- Use original assets and record the provenance of any additions.
- Run cargo fmt --all --check, cargo test --workspace --locked and cargo clippy --workspace --all-targets --locked -- -D warnings.
- Validate and solve every file in assets/levels after content changes. Replay rack indices using the same forced winding order as Android. Keep the picture passive. One pixel is one thread. Wind from the bottom only and drop the column after each pixel. Keep racks at least 8×8 with five active slots and compute each quota on placement. Keep spools rigid with a uniform pixel scale in all states. No ads or notifications.
- Never commit signing keys or passwords. Production signing uses GitHub Actions secrets.
- Record verified work in ROADMAP.md. Physical-device checks remain open until performed.
- Work on main without force-pushing or overwriting unrelated changes.
