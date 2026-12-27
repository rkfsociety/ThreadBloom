# ThreadBloom development

- Android is the sole game platform. The browser editor is a separate development tool.
- Keep rules and simulation independent of graphics and platform APIs.
- Use Rust, wgpu and WGSL without a game engine.
- Keep assets original or document their license and provenance.
- Add tests for rule changes and validate every bundled level.
- Run cargo fmt --all --check, cargo test --workspace --locked and cargo clippy --workspace --all-targets --locked -- -D warnings.
- Update ROADMAP.md with verified progress. Record Android runtime checks separately from host tests.
- Work on main for this project. Never overwrite unrelated changes or force-push.
