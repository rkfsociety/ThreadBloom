# Roadmap

Android is the only shipping platform. Checkboxes represent implemented work. Device acceptance requires physical testing.

## 1. Engine and rules

- [x] Rust workspace with independent rules and original levels.
- [x] Spools, prerequisites, obstacles, bounded solver and Verlet thread simulation.
- [x] Deterministic rule tests and validation of all bundled levels.
- Acceptance — workspace tests pass and every shipped level has a solution.

## 2. Android interaction

- [x] NativeActivity client with portrait orientation and RU/EN interface.
- [x] Single-pointer taps, drag cancellation and density-aware stitch selection.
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
- [ ] Add adaptive rendering quality based on measured frame times.
- Acceptance — document sustained frame times and memory on named devices and verify recovery after backgrounding.

## 4. Content production

- [x] CLI image quantization, region layers, JSON editing and solver diagnostics.
- [x] Three original bundled levels with verified solutions.
- [ ] Create additional original artwork with distinct obstacle patterns.
- [ ] Playtest the tutorial and tune difficulty from observed failures.
- Acceptance — every shipped level validates and solves, with documented playtest results.

## 5. Android delivery

- [x] GitHub Actions tests, Android cross-build and signature verification.
- [x] Automatic semantic versioning and a single APK release asset.
- [x] Remove Pages deployment and browser editor.
- [ ] Configure a persistent production keystore in GitHub Actions secrets.
- [ ] Verify an in-place upgrade between two production-signed APKs.
- Acceptance — the latest release contains one installable production-signed APK, and an upgrade preserves progress. Older releases and version tags are removed only after successful publication.

## 6. Next game iteration

- [ ] Add an Android document picker for user-imported validated levels.
- [ ] Improve accessibility with larger controls and non-color cues.
- [ ] Add automated tests for completion navigation and save migration.
- Acceptance — imported invalid levels show a localized error and leave existing progress intact.
