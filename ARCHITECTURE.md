# Architecture

Android is the sole game target. The host Rust build runs tests and development tools. There is no desktop or browser game or Pages deployment. web/editor.html is a standalone development tool.

## Components

| Component | Responsibility |
| --- | --- |
| thread-core | Level validation, deterministic spool rules, bounded solver and Verlet thread simulation |
| thread-game | Android NativeActivity entry point, game state, touch handling, rendering and local progress |
| thread-tools | Offline image conversion, level editing, validation and solving through the CLI |
| android | Android manifest, Gradle packaging and signing configuration |
| assets/levels | Original levels compiled into the game |
| scripts | Release version calculation and publication |

## Android client

The manifest locks the game to portrait. NativeActivity forwards lifecycle and touch events to winit. The game accepts one pointer at a time, ignores additional fingers and cancels taps after a drag or suspension. Drag tolerance uses device scale. The rack and hit tests share portrait coordinates. No picture taps select stitches.

Game state owns undo history, tutorial, level selection, completion and progress. Availability is recalculated when rules change, then reused while drawing. Progress is stored in the app's internal data directory. The renderer owns the surface, device, pipelines and reusable instance buffer. Suspension releases the surface and resumption recreates it.

The launcher shortcut opens a Java activity using the Android document picker. A worker transfers the selected descriptor to Rust, which closes it after a bounded read. Only a validated, solver-confirmed level reaches the running game on focus or resume. It stays in memory and leaves the campaign save intact.

## Mobile rendering

wgpu selects a low-power Vulkan or GLES adapter compatible with the Android surface. WGSL draws the board, stitches, thread segments and interface using instancing. A separate depth-tested pipeline draws original lathed spool meshes. Spool geometry is shared across instances. Sustained slow animation frames select the smaller of two prebuilt meshes. A longer recovery window prevents rapid toggling. The adaptive launcher icon is original vector artwork in the Android resources. Android native libraries are linked with 16 KiB page alignment. The interface displays spool fill and uses localized RU/EN labels.

Rendering is requested on input, resize, recovery and during thread animation. Idle scenes do not continuously redraw. Device loss and outdated surfaces trigger reconfiguration or recreation. Physical-device profiling is still required to establish frame time, thermal behavior and battery use.

## Rules and content

A stitch has a stable ID, normalized position, color, length and prerequisites. Obstacles unlock after their key stitches are removed. The rack is a row-major list of palette indices with up to six columns and four rows. A cell is selectable if untaken and either in row zero or next to a taken cell along an axis. The first free slot is reserved immediately. After flight, resolve the first exposed stitch in file order that fits a matching active spool, preferring the lowest slot index. Repeat until stable. Each stitch is atomic. Full spools disappear. Empty artwork wins, otherwise no automatic or manual move means loss. Undo restores one pre-tap snapshot. Depth-first search explores only settled states.

The CLI quantizes images into connected color regions and layers. It sizes the rack for up to four spools per color and requires a solver certificate before exporting generated levels. It edits JSON levels and runs the same validation and bounded solver used by tests. Built-in levels are compiled into the Android library.

## Delivery

GitHub Actions tests the workspace, validates and solves all bundled levels, cross-compiles Android ARM64 and x86_64 libraries and packages one universal APK. The workflow verifies its signature with apksigner. Production signing uses a persistent keystore stored in Actions secrets. Pull requests use development signing. Publication requires a signed APK that passed the Android emulator smoke test.

A successful main build publishes one ThreadBloom.apk asset. Semantic versions follow conventional commits. After publication and asset verification, older stable releases and version tags are removed. Failed or superseded builds do not remove the current release.
