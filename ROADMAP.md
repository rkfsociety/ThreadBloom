# Roadmap

## 1. Foundation
- [x] Cargo workspace, shared level format and original demo.
- [x] Deterministic spool rules, prerequisite and obstacle validation.
- [x] Bounded solver and Verlet chain.
- [x] Core tests and bundled level solutions.
- Acceptance requires passing core tests and solvable bundled levels.

## 2. Android client
- [x] Instanced WGSL board and stitches, depth-tested spool meshes.
- [x] Touch picking, reset, undo and RU/EN controls.
- [x] Level selection, unlocks, local progress and first-run tutorial.
- [ ] Verify on physical Android devices and test suspend/resume.
- Acceptance requires a complete level on a physical Android device.

## 3. Content pipeline
- [x] Image quantization, CLI validation and editing.
- [x] Standalone browser editor with import, export and dependencies.
- [x] Three original geometric levels with solver tests.
- [x] Add color-region segmentation, configurable layers, palette size and solver diagnostics.
- [ ] Add playtest-based difficulty tuning.
- Acceptance requires deterministic generation and verified solutions for shipped levels.

## 4. Rendering
- [x] Lathed spool meshes, reusable instance buffer and elapsed-time animation.
- [x] Add device-loss recovery and surface reconfiguration.
- [ ] Add texture atlas and frame pacing benchmarks.
- Acceptance requires stable frame pacing on a documented midrange Android device.

## 5. Delivery
- [x] CI formatting, tests, lint and Android build definitions.
- [x] Pages deployment for the editor and tagged Android release workflow.
- [ ] Verify hosted APK builds and configure signed distribution.
- Acceptance requires an installable signed APK and working editor site.

## 6. Game production
- [ ] Add more original artwork and playtest the tutorial.
- [x] Add deterministic randomized rule tests and save compatibility tests.
- [ ] Add continuous fuzzing.
- [ ] Tune difficulty using observed failures.
- Acceptance requires documented playtesting and solvability checks for every shipped level.
