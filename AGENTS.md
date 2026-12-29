# ThreadBloom development

- Android is the only supported game platform. Ship one production-signed APK through GitHub Releases. After the new public release and its APK digest are verified, remove older semantic-version releases and their tags; never prune on a failed or superseded build.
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
- Owner instruction for v0.18: do not spend time on synthetic emulator FPS probes. Keep the signed Android functional smoke, in-place upgrade check, screenshots and live winding capture. Do not treat prior physical-device performance feedback as validation of the revised rendering.
- Work directly on main without force-pushing or overwriting unrelated changes. Never create pull requests or temporary branches unless the user explicitly requests them. Validate before publication; do not strip the previous release on failure.

- Current campaign winding scans the exposed bottom row from left to right, skipping unsuitable colors and respecting dependencies, one target per eligible slot per round. Use the same target selector in the solver and client; preserve historical tap-only replay and immutable older layouts.
- Keep soft cotton stitches, identical rigid spool geometry/material/physical scale in rack, flight and slots, and a single compact gameplay menu. No board markers, hint labels, slot counts or rack dashes. Only queued holes show a small remaining count.
- A visual change requires Android screenshots at portrait sizes and a sequence of actual flight/winding frames. Green tests alone do not certify visual quality. Do not expand the campaign without an explicit request.

## Current campaign and presentation

- Scan the exposed bottom row from the last consumed column toward the right.
  Skip unmatched colors, wrap at the edge, and reserve each stitch only once.
  The solver and client share the selector in thread-core.
- Keep the 12 hand-composed illustrations in scripts/author_campaign.py.
  Regenerate with Pillow using --write, then regenerate level previews and
  validate every witness. Preserve revision-three layouts for existing saves.
- Cold starts open Home. Keep the current screen and game state on Android
  pause/resume. Settings and pause use the antialiased Noto Sans
  atlas. Keep its SIL Open Font License with the Android package.
- Inspect actual Android home, gameplay, fixed level display and winding frames from
  the smoke artifact. Record device and emulator evidence separately.

## Material, locale and frame pacing

- Treat palettes as game data. Apply presentation-only chroma/lighting, never
  blanch locked yarn, and keep the rigid rim, cotton wraps and spool scale
  identical between rack, flight, active slot and retirement.
- Keep the art provenance and atlas layout documented in ARCHITECTURE.md. The offline preview fixtures are development-only.
- Resolve System language from Android configuration (RU, otherwise EN).
  Persist the explicit System/Russian/English preference independently of the
  resolved UI language; preserve the old boolean on migration.
- Keep the CPU board cache equivalent to a full rebuild after winds, undo,
  reset, dependency opening and victory; benchmark CPU and Android wall-clock
  frame pacing separately. Never turn emulator data into physical-device FPS.


## ThreadBloom v0.15.0

- Home shows only a large current tile and at most one locked successor above it. No scrolling or tile selection. Pulse Play to resume the first
  unfinished campaign level. Preserve the system locale and started saves.
- Keep revision-four assets immutable for existing runs. New campaign data
  must use the shared global scan, distributed holes, and an OKLab minimum
  distance of 0.095; certify all 12 witnesses and keep original pixel indices.
- Empty rigid spools have stitch-colored flanges and a natural maple spindle. Yarn
  grows only during active winding. Availability is shown by cell depth and
  light or dark sockets. No tap highlight. Keep equal cell and spool sizes across queues, rack and active slots.
- Keep Android free of custom picture loading. Validate fixed Home and square canvas on 720×1600 Android screenshots, the actual winding frames, locked/available
  cells and queue counters before publishing. Retain the prior signed release
  until the new APK and digest are verified.

- v0.14.0 was published after the signed APK and Android smoke passed in
  run 52253933341. Keep physical-device performance acceptance separate from
  emulator results. Verify all 12 campaign levels in regression tests.

- Ship one signed universal APK with arm64-v8a and armeabi-v7a native
  libraries. Keep x86_64 for emulator smoke. Verify native ELF and ZIP
  alignment in CI before release.

## v0.15.1 · independent interface artwork

- Follow [the UI catalogue](assets/ui/README.md). Never ship a reference
  screen or crops of one. Record provenance for each approved replacement.
- Reuse ui.rs components across Home, gameplay, settings, pause and results.
  Typeset every label and number separately. Transform button face, shadow and
  glyphs together. Keep the backdrop outside the animated instance range.
- Keep material preparation offline and reuse GPU resources. Check RU/EN,
  pulse extremes and static surroundings. Preserve square canvas geometry,
  uniform spool scale and all current campaign data and mechanics.

## ThreadBloom v0.15.4 · art direction

- All visual work must follow [ART_STYLE.md](ART_STYLE.md), [ART_ASSETS.md](ART_ASSETS.md) and [ART_PROMPTS.md](ART_PROMPTS.md). These supersede earlier conflicting material and palette guidance. Use original artwork only, never existing references or fragments.
- Owner decision: Cotton 01 is cancelled. Never use art/review/0.15.4 as source material. Premium Embroidery / Handmade Atelier is the only active proposal. The owner approved integration of the maple spool and continuous winding only. Keep other trials offline. Preserve gameplay and campaign.
- Only the project owner's explicit consent permits changing the approved style, including its base prompt, palette, materials and geometry. Record the decision and scope before making changes.

## Automatic Android releases from 0.16.0

Publish automatically after successful main CI, including Android smoke and upgrade checks. No manual approval or PR is required. For 0.16.0 use the exact signed APK from run 88, verified by SHA-256. For subsequent versions use the current successful build. Verify the public release and its sole production-signed asset ThreadBloom.apk before deleting older releases and their tags. Keep only the current release, its tag and that APK. Never prune on failure or when main has advanced.
