# Roadmap

Android is the only shipping platform. Checkboxes represent implemented work. Device acceptance requires physical testing.

## 1. Engine and rules

- [x] Rust workspace with independent rules and original levels.
- [x] Spools, prerequisites, obstacles, bounded solver and Verlet thread simulation.
- [x] Deterministic rule tests and validation of all bundled levels.
- Acceptance — workspace tests pass and every shipped level has a solution.

- [x] Fixed racks from 8×8 to 10×10, five active slots, permanent orthogonal unlocks and terminal loss.
- [x] Bottom-only winding, one thread per pixel, column gravity and quotas computed on activation.
- [x] Host replay compares every completed animation sequence with the solver.
- [x] Solver hardening pass in thread-core: stitch-id to index map precomputed once per state replaces linear scans in exposed/obstacle_open; activation quota saturates instead of underflowing when slots over-reserve pixels (edge-case unit test added); a guard unit test now fails if assets/levels JSON files drift from LEVEL_COUNT or a level is unreachable through builtin_level. fmt/test/clippy green on host; solver semantics unchanged.
- [x] Deterministic frame-rate independent wind animation in thread-game: WIND_STEP=1/60 with a time accumulator and MAX_WIND_SUBSTEPS=5 caps consumption per frame; thread-core gained three Thread::step unit tests covering convergence, sag and stability. fmt/test/clippy green on host, workspace tests pass 26.
- [x] Fix clippy::extend_with_drain in crates/thread-game/src/renderer.rs:544 (instances.append instead of extend+drain); the CI clippy -D warnings gate on rust 1.101 in the Android build and publish workflow no longer blocks. fmt/test/clippy green, workspace tests pass 26.

## 2. Android interaction

- [x] NativeActivity client with portrait orientation and RU/EN interface.
- [x] Single-pointer taps, drag cancellation and 8,559 hit-test samples across three portrait dimensions.
- [x] Undo, reset, tutorial, level selection, unlocks and local progress.
- [x] Completion screen with next-level and replay actions.
- [x] Guide the first three actual taps with highlighted cells. Save settled moves per campaign level and restore them when switching or restarting. The two-column picker shows previews and the current level.
- [ ] Verify touch accuracy, system bars, back navigation and suspend/resume on physical devices.
- Acceptance — finish every bundled level on at least two Android GPU families without unintended taps or lost progress.

## 3. Mobile rendering

- [x] Instanced WGSL stitches, board and thread segments.
- [x] Rigid lathed spools with uniform screen-space scaling. Only shading changes with availability and winding.
- [x] Low-power adapter preference, column stacks and on-demand redraw.
- [x] Surface reconfiguration and device-loss recovery.
- [x] Reuse frame instance buffers in the thread-game renderer: frame_instances (initial capacity 1024) and spool_scratch (capacity 128) are taken, cleared and swapped back on every render() exit path, removing per-frame heap allocations. fmt/test/clippy green.
- [ ] Measure frame pacing, memory and thermal behavior on low- and midrange devices.
- [x] Switch between 24- and 12-sided meshes with frame-time hysteresis. Thresholds still need physical-device tuning.
- Acceptance — document sustained frame times and memory on named devices and verify recovery after backgrounding.

## 4. Content production

- [x] CLI image quantization, bottom-up layers, JSON editing and solver diagnostics.
- [x] Eight original levels with replayed solver solutions of 64, 72, 81 and five sets of 100 taps. Harbor, Lantern, Koi and Garden use procedural illustrations from the thread-tools original generator. Their gate counts increase from four to seven.
- [x] Add Butterfly with three gates and a 10×10 rack.
- [ ] Playtest the tutorial and tune difficulty from observed failures.
- Acceptance — every shipped level validates and solves, with documented playtest results.

## 5. Android delivery

- [x] GitHub Actions tests, Android cross-build and signature verification.
- [x] Automatic semantic versioning and a single APK release asset.
- [x] Keep the offline browser editor separate from the Android build. No Pages deployment.
- [x] Configure a persistent production keystore in GitHub Actions secrets.
- [x] Android 14 emulator retained tutorial completion on an in-place upgrade from v0.3.0 to build 1015. That candidate was withheld after a separate Android 15 GPU limit failure.
- Acceptance — the latest release contains one installable production-signed APK, and an upgrade preserves progress. Only the current verified release and version tag remain.

- [x] Add an Android emulator release gate for tutorial, blocked taps, win, loss, undo and resume. Inspect android-screens in the run for runtime evidence.
- [x] Verify release digests and refuse to replace conflicting existing release or draft assets; mocked gh CLI tests cover publication and conflict handling.
- [x] Poll for asynchronously computed asset digests and retain a tolerant CI previous-APK step that warns when the upgrade test is unavailable.
- [x] Normalize digest case/prefix, use bounded polling and publish with explicit release notes. The publisher preserves conflicting assets for the candidate release; release retention policy is superseded by section 14.

## 6. Next game iteration

- [x] Add an Android launcher shortcut to open the system document picker. Host tests reject invalid, oversized and unsolvable imports.
- [x] Enlarge toolbar labels and match the band count on spools and stitches.
- [x] Test campaign completion, replay and legacy save defaults.
- [x] Unit-test host-independent thread-game logic: tutorial, undo, reset and level selection, vertex/instance strides, gamma rgb and bitmap glyphs. fmt, workspace tests and clippy pass; aarch64-linux-android compiles and passes clippy.
- [x] Android 15 Pixel 7 emulator (x86_64, 1080×2400) ran the NDK-built thread-game test executable at 32de124. All 19 passed, including Android-only game, mesh and renderer tests.
- Acceptance — imported invalid levels show a localized error and leave existing progress intact.

## Android launch verification

- [x] Resolve and explicitly launch the installed MAIN/LAUNCHER component for fresh starts, upgrades and resume. A package-only intent failed even with a correctly installed APK.
- [x] Keep the rack visible under the compact tutorial. Android 15 Pixel 7 emulator build 1016 opened the campaign and imported Butterfly after the mobile GPU limit correction.

## 7. Mobile visual refinement

- [x] Refine spool lighting, wood grain, yarn highlights and stitch twist. Use a shared dark teal and warm brass palette for the board and controls.
- [x] Distinguish locked rack cells with subdued materials and a visible mark. Preserve the existing shared touch geometry and rigid spool scale.
- [x] Add a short deterministic completion effect and Android system click and haptic feedback on touch release. Feedback follows system settings and currently also occurs on rejected taps.
- [x] Skip the spool render pass when no spools are visible. Collect mean and worst wall-clock intervals over 120 consecutive animated frames for pacing diagnostics.
- [x] Audit the portrait screen on the Android 15 x86_64 emulator at 360×640, 720×1440 and 1080×2400. Enlarge the picture, retain the full fixed rack and five slots, brighten locked spool colors, and correct Cyrillic picker label alignment. Emulator screenshots cover layout and touch flow.
- [x] Run the updated local Android smoke on an optimized x86_64 build. Guided Bloom completed all 64 taps, and Leaf loss, undo and resume passed. The local APK used a debug certificate for emulator testing.
- [x] Handle NativeActivity window and Destroy events directly through android-activity. The previous winit loop could hang on destruction and could not be recreated in the same process. Android 15 emulator smoke now covers a 360×640 resize, restoration to 720×1440, and Activity recreation. All 23 Android-target game tests passed.
- [ ] Inspect release emulator screenshots and measure sustained frame pacing, memory and thermal behavior on physical low- and midrange devices. The 60 FPS target remains unverified on hardware.

## 8. Gameplay feedback and motion

- [x] Ease rigid spool travel, show a short movement trail, animate yarn winding and falling fibers, and simulate thread in equal screen-space units.
- [x] Mark legal moves with gold for immediate winding and teal for waiting. Highlight scarce slots, show occupancy and explain rejected rack taps.
- [x] Keep the completed embroidery visible on the result screen, show the thread count, and reveal the board on level changes. Existing rules and save format are unchanged.
- [x] Add host tests for move hints and feedback expiry. Workspace fmt, tests and clippy, Android x86_64 clippy, and Python smoke tests pass locally.
- [x] Extend the release emulator smoke to check Android ANR and crash events. Release publication remains gated on the signed APK smoke run.
- [x] Signed APK emulator smoke passed in [run 52141568442](https://github.com/rkfsociety/ThreadBloom/actions/runs/52141568442). Reviewed the tutorial, in-flight spool, victory artwork and loss screenshots. Upgrade, undo, resume, resize and Activity recreation passed without app ANR or crash events.
- [ ] Verify sustained frame pacing, memory and thermal behavior on physical devices. The 60 FPS target remains unverified on hardware.

## 9. Campaign expansion

- [x] Add Alpine Moon, Forest Toadstool, Sailfish and Orchid, generated from original procedural art in thread-tools. Each bundled rack is replayed by the core solver in workspace tests.
- [x] Add paginated level selection and per-level progress indicators. Existing runs remain available for replay.
- [ ] Inspect the new campaign on Android screenshots and playtest difficulty progression.
- [x] Run 100 seeded generated levels through validation, the solver and forced-winding replay. Android x86_64 check and Clippy pass.
- [ ] Verify physical-device behavior.

## 10. Difficulty and campaign balance

- [x] Analyze legal and forced choices, waiting moves, slot pressure and immediate losses on a verified solution. Bounded alternative search distinguishes proven dead ends from budget exhaustion; its coverage depends on the path, rack order and budget.
- [x] Add an explicitly heuristic easy/moderate/hard classification and reject procedural and image-generated candidates with trivial witness paths or repetitive racks. Original gate geometry and one- or two-key dependencies vary by seed.
- [x] Rebalance the eight later campaign levels using path pressure targets. Their verified solutions have 5, 10, 15, 20, 25, 30, 35 and 40 steps with at most one free slot; the first four introductory levels remain unchanged. Preserve started old runs with immutable legacy layouts and migrate their saved rack indices.
- [x] Add visual markers for accessible bottom stitches, blocked stitches and keys, including a one-pixel minimum underline on small surfaces. A host test covers marker semantics; device acceptance remains open.
- [ ] Calibrate the heuristic and progression against observed player failures; incomplete bounded searches cannot prove an alternative safe or a level nontrivial.
- [x] Android 15 x86_64 emulator smoke passed with a locally debug-signed APK; inspected tutorial/victory and a 32×32 Orchid field at 360×640, including a four-slot state. A legacy-format progress fixture restored two saved levels and accepted the next Harbor tap on the emulator.
- [ ] Verify readability, progression and performance on physical devices; the signed release smoke and in-place production upgrade remain CI gates.

- [x] Protect the candidate release from conflicting assets; older version retention is superseded by section 14.

## 11. Dense campaign and parallel winding

- [x] Add 12 dense versions of the original pictures, each with at least four times the previous thread count. New spools have fixed per-level capacity and exact color totals.
- [x] Add queued rack cells, 5–8 configurable slots, independent flights and winding, and column fall interpolation.
- [x] Save ordered tap and wind events. Retain revision-one and older layouts for started runs.
- [x] Add pastel themes, icon controls and a larger portrait board. Keep the picture passive.
- [x] Add image authoring, palette and queue controls, themes and difficulty labels to the offline editor. Add the CLI author command.
- [x] Validate and solve all 12 bundled levels without boosters. The debug CLI completed validation and solving in 5.76 seconds on the development machine.
- [x] Run workspace tests, formatting and Clippy, Android ARM64 Clippy, Python tests and editor syntax checks.
- [x] Review signed APK emulator screenshots at 360×640 and 720×1440. The full introductory level, undo and resume passed in [run 52168264308](https://github.com/rkfsociety/ThreadBloom/actions/runs/52168264308). The emulator clamps the requested 1080×2400 size to 1080×1920.
- [x] Review the 1080×1920 screenshot. Signed APK smoke and publication passed in [run 52170194858](https://github.com/rkfsociety/ThreadBloom/actions/runs/52170194858). Release [v0.9.0](https://github.com/rkfsociety/ThreadBloom/releases/tag/v0.9.0) retains the prior releases.
- [ ] Playtest the authored difficulty labels and wave progression. Measure sustained frame pacing, memory and thermal behavior on physical devices.

## 12. Detailed campaign and measured opening risk

- [x] Author seven 128×128 pictures with picture-specific details. Keep five short pictures at 48×48 or 64×64, with 64–72 spools.
- [x] Add parallel winding rounds to the solver and replay authored witnesses. Preserve revision-two layouts and in-flight action logs.
- [x] Place at least two waiting opening choices on medium levels, four on hard levels and five on the nightmare level. A test verifies the nightmare opening can jam and every level has a winning path.
- [x] Add the CLI profile command, bounded search memory, compact picker previews and editor support for 96×96 and 128×128 pictures.
- [x] Refine lathed spool rims, yarn shading, queue openings and stitch filtering.
- [ ] Verify bundled 128×128 screenshots and emulator memory in the release workflow.
- [ ] Measure sustained frame pacing, thermal behavior and subjective difficulty on physical devices.

## 13. Dense board rendering

- [x] Add a texture-backed dense board pipeline with per-column fall and winding controls.
- [x] Filter stitch relief at small screen sizes and report animation frame intervals.
- [ ] Inspect signed APK screenshots and measured frame pacing from the release workflow.

## 14. Spatial winding and light visual redesign

- [x] Share one spatial bottom-row selector between current campaign/solver and Android. Commit each round in left-to-right column order. Legacy layouts and tap-only history retain the historical scheduler.
- [x] Correct the dense board winding control to address the bottom texel; anchor each moving thread to its rendered column, including gravity interpolation.
- [x] Re-certify seven existing campaign solutions without altering any picture, palette, rack, queue, capacity, slot count or difficulty label.
- [x] Replace dark gameplay surfaces with warm-white fabric, soft cotton shading, compact queue counts and uniform spool scale. Put reset, undo and language inside the menu, not on the gameplay surface.
- [x] Capture a consecutive winding-frame sequence in the Android smoke workflow. Prune older semantic-version releases and tags only after the new public signed APK is verified.
- [ ] Inspect actual Android screenshots and winding-frame sequence; visual acceptance remains open until reviewed.
- [ ] Verify on physical Android hardware, including progress upgrade and smoothness.

## 15. Continuous winding and mobile presentation

- [x] Add a shared continuous bottom-row scan with a persistent column cursor,
  one reservation per stitch, and gravity after each removal.
- [x] Preserve revision-three layouts and scheduling for started saves.
- [x] Hand-compose 12 pastel illustrations and certify their rack orders.
  Keep equal capacity, orthogonal unlocking, bounded queues and the difficulty
  wave with short levels after the nightmare.
- [x] Add a cold-start title screen, levels, settings and pause screens with
  antialiased RU/EN text. Preserve the active game across pause and resume.
- [x] Add a growing yarn surface, eased flight, fading spool exits and
  position-based thread motion. Keep spool geometry and scale uniform.
- [x] Exercise campaign witnesses, client replay, shader validation and save
  migration in host tests.
- [x] Review Android smoke screenshots and consecutive winding frames from
  [run 52188364938](https://github.com/rkfsociety/ThreadBloom/actions/runs/52188364938).
- [x] Verify the production signature, in-place upgrade and published APK
  digest in the release workflow.
- [x] Refine small-scale yarn contrast, increase UI glyph resolution and draw
  theme-specific margin motifs separately after reviewing the screenshots.
- [x] Batch every board into a textured quad and index the spool meshes to
  reduce vertex work observed during Android emulator animation.
- [ ] Verify smoothness and visual quality on physical Android devices.

## 16. Textile material, locale and rendering cost

- [x] Apply display-only chroma enhancement without changing palette data or
  washing out locked yarn; prefer an sRGB surface, use directional matte cotton
  plies, a linen ground, thin warm frame, inset slots and a closed growing yarn
  cylinder. Original shader artwork: hoop emblem, curved botanical sprig,
  crescent/stars and stitched waves; no external artwork.
- [x] Replace 8×8 picker previews with a single 48×48 atlas tile per picture;
  regenerate old-layout thumbnails from the actual immutable saved level.
- [x] Store System/Russian/English as a separate preference and resolve Android
  configuration changes immediately; old boolean choices are retained because
  their original default and explicit selection cannot be distinguished.
- [x] Reuse unchanged column pixels; resolve obstacle openness once per state,
  skip unchanged controls and hidden playing scenes, avoid temporary rack count
  strings and completed-winding heap allocation; cap event-driven animation
  redraws to the target frame interval without blocking taps.
- [x] In an optimized host test of 512 committed stitches on the 128×128
  Butterfly, incremental CPU texture updates took 3.388 ms total vs 206.185 ms
  for forced full rebuilds of the same pixels (60.9×; this is not GPU FPS).
  The test also compares pixels after undo and victory reconstruction.
- [x] Add locale persistence/migration, thumbnail correspondence, chroma and
  cache-equivalence tests; extend smoke capture for all three language modes.
- [ ] Inspect all new Android portrait screenshots and winding frames from
  the signed release run; record actual emulator frame pacing (mean, p95
  bucket, worst, over-budget count) and memory separately from host timings.
- [ ] Verify sustained 60 FPS, thermal behavior, visual quality and progress
  upgrade on physical Android hardware. Do not mark accepted from CI alone.
- [x] Independently rendered 720×1440 Home, Settings, Levels, Butterfly
  gameplay, and five animation frames using the actual wgpu/WGSL pipelines
  with a temporary offscreen Mesa llvmpipe harness (not Android). Review
  identified missing small-scale yarn ridges, oversized exposed wooden
  spindle, clipped corner decoration and underused picker space. Reduced
  tilt and aperture, increased initial visible cotton coverage, lowered
  wrap spatial frequency, enlarged previews, added lock/completion marks,
  and replaced the emblem with an original embroidered botanical branch.
  Re-rendered the revised screens and checked their alignment and readability.


## v0.14.0 — progress map and winding

- [x] Implement the read-only progress map, first-unfinished Play, RU/EN
  settings, and transition to the next level after the victory display.
- [x] Add empty spools with colored flanges and a neutral core, growing yarn,
  distinct cell depth and distributed queue holes.
- [x] Share the global scan between the solver and client. Preserve revision-four
  geometry and scheduling for started saves.
- [x] Validate and solve all 12 levels. Check authored witnesses and OKLab
  separation (minimum 0.095). Python regression tests cover all 12 levels.
- [x] [Release workflow](https://github.com/rkfsociety/ThreadBloom/actions/runs/52253933341)
  passed Rust formatting, tests, Clippy, Android ARM64 Clippy, signed APK
  verification and Android emulator smoke, including the upgrade and victory.
- [x] Reviewed Android screenshots of the map, locked cells, holes, flights
  and winding. Published v0.14.0 with one verified APK and pruned older
  semantic-version releases and tags.
- [ ] Verify sustained frame pacing, thermal behavior and upgrade on physical
  devices. The software-rendered CI emulator measured 251.41 ms mean over
  32 animated frames and 32,531 KiB PSS for the dense scene. These measurements
  do not establish physical-device performance.

## Android installation compatibility follow-up

- [x] Add an armeabi-v7a build alongside arm64-v8a and x86_64 after a
  report that Android rejected the v0.14.0 package. The reported device ABI
  and package-manager error remain unconfirmed.
- [x] Check each packaged native library's ELF machine, load alignment and
  ZIP alignment before publishing. Retain the production signing key.
- [ ] Confirm installation and gameplay on the reporting device.

## v0.15.0 — embroidery presentation

- [x] Replace map browsing with a fixed current level, optional successor,
  settings and localized pulsing Play. Preserve saved layouts and the campaign.
- [x] Use textile and wood plates, raised cross stitches, empty wooden spindles,
  matching sockets and full-size queue spools with foreground counters.
- [x] Remove Android file import and preserve the development web editor.
- [x] Inspect offscreen wgpu output at 720×1600 including the last level.
  Exercise fixed Home, RU/EN and gameplay at that size in Android smoke.
- [ ] Verify sustained frame pacing and touch comfort on physical hardware.

## v0.15.1 — independent textile interface

- [x] Remove both screen plates and embedded type. Compose the board surround,
  Home, settings, pause and results from reusable procedural components.
- [x] Keep text and counters in the font pass. Test isolated Play scaling in
  RU/EN at three portrait ratios including the final and completed states.
- [x] Document [individual artwork requirements](assets/ui/README.md).
- [ ] Integrate individually approved illustrations as they arrive.
- [ ] Inspect Android captures of both pulse extremes, settings, results,
  flight and winding. Measure frame pacing and memory on a physical device.

## v0.15.2 — gameplay readability

- [x] Verify the signed v0.15.1 release in Actions run 52392417527.
  Detect victory from restored embroidery, linen and the honey button.
- [x] Draw neutral matte gaps and both strands in the board shader. Reduce
  rim width, fibre noise and flange glare. Preserve square geometry.
- [x] Distinguish open sockets, locked spools and empty recesses. Remove
  the unlock flash and its redraw timer. Keep queue counts separate.
- [x] Check 62 Rust tests, 30 Python tests, formatting and Clippy locally.
- [ ] Measure sustained frame pacing and touch comfort on a physical phone.

## v0.15.3 — light and depth

- [x] Use the same palette for all spools. Remove two overlay instances per
  blocked cell and replace angular grain with directional well lighting.
- [x] Shade crossing yarn and soften contact edges in existing shader passes.
- [ ] Inspect portrait winding captures and measure sustained 60 FPS on hardware.

## 0.15.4 · Handmade Atelier review

- [x] Supersede cancelled Cotton 01 with independent wood, textile and thread studies. Check alpha, fixed spool scale, square board and reproducible offline Home and gameplay renders.
- [ ] Owner approval before client changes. Verify Android captures, winding and frame pacing before release.

- [x] Second offline review. Verify 11 PNG alpha channels, light and dark composites, 720×1600 sheets and fill demonstration. Check identical bounds for 8 Bloom colours at 33 fill fractions. Final art approval still pending.

- [x] Prepare five offline spool fills and 63 px exports. Check shared body alignment, connected alpha masks and both review backgrounds. Await owner approval.

- [x] Integrate the approved spool only. Keep APK and gameplay evidence in CI artifacts. Publication follows the automatic release policy below.
- [ ] Verify renderer-only emulator measurements separately from handset thermal and sustained performance tests.

## Dynamic spool performance audit

- [x] Reuse spool geometry, submit only visible yarn segments and cache spool
  instance uploads. Preserve the approved body, winding rules and saves.
- [x] Add an isolated baseline/optimized Android renderer comparison and
  eight-spool video fixture. See [the audit](SPOOL_PERFORMANCE.md).
- [ ] Verify sustained 60 FPS, memory and temperature on physical Android
  hardware. SwiftShader measurements do not certify device performance.

## Automatic Android releases from 0.16.0

Publish automatically after successful main CI, including Android smoke and upgrade checks. No manual approval or PR is required. For 0.16.0 use the exact signed APK from run 88, verified by SHA-256. For subsequent versions use the current successful build. Verify the public release and its sole production-signed asset ThreadBloom.apk before deleting older releases and their tags. Keep only the current release, its tag and that APK. Never prune on failure or when main has advanced.

## Atelier presentation

- [x] Owner confirmed smooth play on physical Android for 0.16.0.
- [x] Trace maple.r8 through spool.rs and spool.wgsl. Update material shading,
  shared controls and the smaller successor cube without changing game state.
- [ ] Recheck sustained performance on a physical handset after this art pass.

## v0.18 · textile and menu refinement

- [x] Record the owner's scope for softer raised stitches, deeper burgundy
  fabric, natural maple, refined type and tighter menu spacing. Keep palette
  data, rules, campaign, layout revisions and saves unchanged.
- [x] Add deterministic independent velvet, linen and maple material maps with
  source and provenance. Pack Noto Sans Bold and Noto Serif Bold in one atlas.
- [x] Keep the board square and make rack hit cells square in physical pixels
  across portrait ratios while preserving shared spool geometry and scale.
- [x] Inspect the signed Android smoke screenshots and all ten consecutive
  live winding frames in [successful CI run 52541400255](https://github.com/rkfsociety/ThreadBloom/actions/runs/52541400255).
  The signed v0.18.0 release passed functional smoke and upgrade validation.
  This visual review is emulator-only; no synthetic emulator FPS probe ran.
- [ ] Verify the art pass on physical Android; the previous build's reported
  smooth performance does not certify the revised rendering.
