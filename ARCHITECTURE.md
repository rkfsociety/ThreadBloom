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

Game state owns undo history, level selection, completion and progress. Each
slot owns its flight and winding animation. The renderer interpolates falling
columns independently. Progress records ordered taps and completed wind events
so concurrent runs can be replayed. Older layouts and settled move lists remain
available for existing saves. The renderer owns the surface, device, pipelines
and reusable instance buffer. Suspension releases the surface and resumption
recreates it.

Picture authoring and JSON import are development-only features of the web editor. Android loads bundled campaigns and saved runs.

## Mobile rendering

wgpu selects a low-power Vulkan or GLES adapter compatible with the Android surface. The device request uses the GLES 3 minimum shader profile with adapter-specific resolution and alignment. WGSL draws the board, stitches, thread segments and interface using instancing. A separate depth-tested pipeline draws original lathed spool meshes. Spools keep the same proportions in rack cells, in flight and in slots. Shading indicates lock and fill without changing geometry. Sustained slow animation frames select the smaller of two prebuilt meshes. A longer recovery window prevents rapid toggling. The adaptive launcher icon is original vector artwork in the Android resources. Android native libraries are linked with 16 KiB page alignment. Home uses a fixed current and next level layout with localized Play lettering. The game shows a single menu control and draws counters after the spool meshes.

Boards above 64×64 use one textured quad. The client uploads the color grid
when the settled stitches change and a small control row for column falls and
active winding. The shader draws the stitch relief and reduces fine detail
when a stitch covers only a few screen pixels.

Rendering is requested on input, resize, recovery and during thread animation. Idle scenes do not continuously redraw. Device loss and outdated surfaces trigger reconfiguration or recreation. Physical-device profiling is still required to establish frame time, thermal behavior and battery use.

## Rules and content

One picture pixel is one thread. The normalized cell size is the reciprocal of the picture width. Each column stacks pixels in their original vertical order at the bottom. Only its lowest pixel can wind. A gate applies to the pixels inside its original rectangle and follows those pixels as they fall. Validation includes gravity edges, explicit prerequisites and gate keys in the cycle check.

The rack is a row-major array with 8–16 columns and 8–16 full rows. Untaken
cells are selectable in the first row or next to an extracted cell along an
axis. A cell can contain up to ten spools, with up to ten queued cells per
level. Extraction exposes the next spool immediately. New levels specify one
capacity of at least 30 threads and must have exactly enough spools of each
color to cover the picture. Older levels compute quotas on activation.

A tap reserves the first free slot. Each slot can wind an exposed bottom pixel
in a distinct column. A completed pixel drops its column. The client records
wind events in completion order; the solver uses winding rounds in slot order
for new levels. Optional authored witnesses are replayed before acceptance.
Empty artwork wins. Loss is evaluated
only after available winding has settled. Undo restores the state before a tap.

The offline editor and the CLI author dense levels from images. The CLI
validates and solves them before export. The bundled campaign uses original
artwork converted from snapshots in assets/revision-1-levels and
assets/revision-2-levels by scripts/prepare_campaign.py and
scripts/prepare_detailed_campaign.py. The older illustration generator remains
available for maintaining legacy layouts.

## Delivery

GitHub Actions tests the workspace, validates and solves all bundled levels, cross-compiles Android ARM64 and x86_64 libraries and packages one universal APK. The workflow verifies its signature with apksigner. Production signing uses a persistent keystore stored in Actions secrets. Pull requests use development signing. Publication requires a signed APK that passed the Android emulator smoke test.

A successful main build publishes one ThreadBloom.apk asset. Semantic versions follow conventional commits. Publication preserves existing releases and tags. Failed or superseded builds do not remove the current release.

## Textile art

The two user-supplied ThreadBloom references were adapted with ImageGen to
remove fixed numbers, prior progress, sample artwork and spools. The packed
assets/bloom.bgra texture is 1792×1600, row-major BGRA8 sRGB. Two 720×1600
plates hold gameplay and Home. The last 352 columns store the final-level
cord in RGB and rasterized Georgia Bold digits and Bold Italic RU/EN button
labels in alpha (two columns of 176×240 masks, then two 352×200 labels).
No font software is embedded in this texture. The Android renderer uploads
it once per GPU initialization. The board texture, per-cell stitches, yarn,
slot fills, level digits and queue badges are drawn from live game state.
