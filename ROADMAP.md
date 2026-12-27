# Roadmap

## 1. Foundation
- [x] Cargo workspace, shared level format and original demo.
- [x] Deterministic spool rules, prerequisite and obstacle validation.
- [x] Bounded solver and Verlet chain.
- [x] Acceptance for core tests and demo solution.

## 2. Playable client
- [x] Instanced WGSL board, stitches, thread segments and depth-tested spool meshes.
- [x] Pointer and touch picking, reset and RU/EN controls.
- [ ] Verify on physical Android, Windows and WebGPU devices.
- [ ] Add persistent progression, accessible menus and audio settings.
- Acceptance requires a complete level on each platform with clear feedback for blocked moves.

## 3. Content pipeline
- [x] Image quantization and CLI level validation and editing.
- [x] Browser level editor with import, export and dependency editing.
- [ ] Add layered image segmentation, tunable difficulty and solver diagnostics.
- Acceptance requires deterministic generation and a verified solution for each shipped level.

## 4. Production rendering
- [x] Add depth-tested lathed spool meshes.
- [ ] Add GPU texture atlas, batching benchmarks and device-loss recovery.
- [x] Add elapsed-time animation and spool-target trajectories.
- Acceptance requires stable frame pacing on a documented midrange Android device.

## 5. Delivery
- [x] CI formatting, tests, lint and platform build definitions.
- [x] Pages deployment and tagged release workflow definitions.
- [ ] Verify hosted workflows and signed Android release after repository publication.
- Acceptance requires downloadable artifacts and a functioning hosted WebGPU build.

## 6. Game production
- [x] Add undo and original geometric demo artwork.
- [ ] Add more original artwork, level selection and tutorial.
- [ ] Add randomized property tests, fuzzing and save migration tests.
- [ ] Conduct playtesting and tune difficulty using observed failures.
- Acceptance requires a documented set of original levels, solvability checks and usability tests.
