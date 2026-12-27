# Roadmap

Android is the only shipping platform. Checkboxes represent implemented work. Device acceptance requires physical testing.

## 1. Engine and rules

- [x] Rust workspace with independent rules and original levels.
- [x] Spools, prerequisites, obstacles, bounded solver and Verlet thread simulation.
- [x] Deterministic rule tests and validation of all bundled levels.
- Acceptance — workspace tests pass and every shipped level has a solution.

- [x] Fixed rack with permanent orthogonal unlocks, forced winding and terminal loss.
- [x] Host replay compares every completed animation sequence with the solver.

## 2. Android interaction

- [x] NativeActivity client with portrait orientation and RU/EN interface.
- [x] Single-pointer taps, drag cancellation and fixed rack hit testing.
- [x] Undo, reset, tutorial, level selection, unlocks and local progress.
- [x] Completion screen with next-level and replay actions.
- [ ] Verify touch accuracy, system bars, back navigation and suspend/resume on physical devices.
- Acceptance — finish every bundled level on at least two Android GPU families without unintended taps or lost progress.

## 3. Mobile rendering

- [x] Instanced WGSL stitches, board and thread segments.
- [x] Shared lathed spool meshes with depth testing and fill indicators.
- [x] Low-power adapter preference, cached rule availability and on-demand redraw.
- [x] Surface reconfiguration and device-loss recovery.
- [ ] Measure frame pacing, memory and thermal behavior on low- and midrange devices.
- [x] Switch between 24- and 12-sided meshes with frame-time hysteresis. Thresholds still need physical-device tuning.
- Acceptance — document sustained frame times and memory on named devices and verify recovery after backgrounding.

## 4. Content production

- [x] CLI image quantization, region layers, JSON editing and solver diagnostics.
- [x] Four original levels with replayed solutions of 4, 5, 9 and 15 taps.
- [x] Add Butterfly with layered colors and a gated lower wing region.
- [ ] Playtest the tutorial and tune difficulty from observed failures.
- Acceptance — every shipped level validates and solves, with documented playtest results.

## 5. Android delivery

- [x] GitHub Actions tests, Android cross-build and signature verification.
- [x] Automatic semantic versioning and a single APK release asset.
- [x] Keep the offline browser editor separate from the Android build. No Pages deployment.
- [x] Configure a persistent production keystore in GitHub Actions secrets.
- [ ] Verify an in-place upgrade between two production-signed APKs.
- Acceptance — the latest release contains one installable production-signed APK, and an upgrade preserves progress. Older releases and version tags are removed only after successful publication.

- [x] Add an Android emulator release gate for tutorial, blocked taps, win, loss, undo and resume. Inspect android-screens in the run for runtime evidence.

## 6. Next game iteration

- [x] Add an Android launcher shortcut to open the system document picker. Host tests reject invalid, oversized and unsolvable imports.
- [x] Enlarge toolbar labels and match the band count on spools and stitches.
- [x] Test campaign completion, replay and legacy save defaults.
- Acceptance — imported invalid levels show a localized error and leave existing progress intact.
