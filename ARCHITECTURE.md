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

The manifest locks the game to portrait. BloomActivity hides system bars on focus and inherits NativeActivity. The client polls android-activity directly, handles native window changes synchronously, and returns on Destroy so Android can recreate the Activity. The game accepts one pointer at a time, ignores additional fingers and cancels taps after a drag or suspension. Drag tolerance uses device scale. The rack and hit tests share portrait coordinates. No picture taps select stitches.

Game state owns undo history, tutorial, level selection, completion and progress. The renderer reads settled column stacks and interpolates only the column in flight. Progress is stored in the app's internal data directory. The renderer owns the surface, device, pipelines and reusable instance buffer. Suspension releases the surface and resumption recreates it.

The launcher shortcut opens a Java activity using the Android document picker. A worker transfers the selected descriptor to Rust, which closes it after a bounded read. Only a validated, solver-confirmed level reaches the running game on focus or resume. It stays in memory and leaves the campaign save intact.

## Mobile rendering

wgpu selects a low-power Vulkan or GLES adapter compatible with the Android surface. The device request uses the GLES 3 minimum shader profile with adapter-specific resolution and alignment. WGSL draws the board, stitches, thread segments and interface using instancing. A separate depth-tested pipeline draws original lathed spool meshes. Spools keep the same proportions in rack cells, in flight and in slots. Shading indicates lock and fill without changing geometry. Sustained slow animation frames select the smaller of two prebuilt meshes. A longer recovery window prevents rapid toggling. The adaptive launcher icon is original vector artwork in the Android resources. Android native libraries are linked with 16 KiB page alignment. The interface displays spool fill and uses localized RU/EN labels.

Rendering is requested on input, resize, recovery and during thread animation. Idle scenes do not continuously redraw. Device loss and outdated surfaces trigger reconfiguration or recreation. Physical-device profiling is still required to establish frame time, thermal behavior and battery use.

## Rules and content

One picture pixel is one thread. The normalized cell size is the reciprocal of the picture width. Each column stacks pixels in their original vertical order at the bottom. Only its lowest pixel can wind. A gate applies to the pixels inside its original rectangle and follows those pixels as they fall. Validation includes gravity edges, explicit prerequisites and gate keys in the cycle check.

The fixed rack is a row-major array with 8–16 columns and 8–16 full rows. Untaken cells are selectable in the first row or next to a taken cell along an axis. A tap reserves the first free one of five slots. Only then is its capacity computed. Subtract outstanding reservations of that color from the remaining matching pixels and divide by the number of unselected matching spools including this one, rounding up.

After flight, choose the first eligible bottom pixel in file order and the lowest matching slot. Wind one thread, remove a full spool and drop that pixel's column one row. Repeat until stable. No input is needed for winding or falling. Empty artwork wins. Otherwise a settled state without a legal move loses. Undo restores one pre-tap snapshot.

The CLI quantizes images onto an 8–16 pixel square, upsampling smaller requests to the minimum. Layer boundaries add dependencies on the row below. Generated racks mirror the bottom-up traversal. A replay verifies this constructive solution. Bounded depth-first search handles other layouts. Campaign artwork uses independent picture and rack sizes. All art is original.

## Delivery

GitHub Actions tests the workspace, validates and solves all bundled levels, cross-compiles Android ARM64 and x86_64 libraries and packages one universal APK. The workflow verifies its signature with apksigner. Production signing uses a persistent keystore stored in Actions secrets. Pull requests use development signing. Publication requires a signed APK that passed the Android emulator smoke test.

A successful main build publishes one ThreadBloom.apk asset. Semantic versions follow conventional commits. After publication and asset verification, older stable releases and version tags are removed. Failed or superseded builds do not remove the current release.
