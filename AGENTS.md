# ThreadBloom development

- Keep rules and simulation independent of graphics and platform APIs.
- Use Rust, wgpu and WGSL. Do not introduce a game engine.
- Keep assets original or document their license and provenance.
- Add tests for rule changes and validate every bundled level.
- Run cargo fmt --all --check, cargo test --workspace --locked and cargo clippy --workspace --all-targets --locked.
- Update ROADMAP.md with verified progress. Record platform checks separately from runtime tests.
- Work on main for this project. Never overwrite unrelated changes or force-push.
