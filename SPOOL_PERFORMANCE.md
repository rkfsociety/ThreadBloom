# Dynamic spool rendering audit

## Baseline

The v0.16.0 renderer already reused its lathed vertex and index buffers and
instanced spool bodies. It used one indexed draw for all bodies and one for
all filled spools. The yarn mesh contained 20 turns at 24 segments per turn,
with four triangles per segment. The vertex shader collapsed future segments
to the tip after processing them, so even a nearly empty spool submitted all
1,920 yarn triangles. Each vertex also evaluated rotation and helix
trigonometry. The detailed wooden body contains 768 triangles.

The earlier CI run 52472299091 reported 2.90, 2.92 and 2.89 FPS for 1, 5 and 8
filled spools on SwiftShader. That fixture retained the rest of the scene and
did not isolate the cost of the board, presentation or static bodies. Similar
frame rates therefore do not establish the spool shader as the sole cause.

## Changes

- Store the helix radial direction in the reusable mesh. Evaluate the live
  fractional tip in the shader. Compute spool rotation once per instance.
- Submit only segments up to the live tip. Spools with equal segment counts
  share a draw. Empty spools submit no yarn geometry. The existing detailed and
  reduced body meshes and their material shading remain in use.
- Keep a separate reusable spool instance buffer. Upload it only when spool
  position, color, shape or fill changes. Grow it only when capacity is exceeded.
- Retain the depth-tested spool pass and the existing transparency behavior.
  The board, UI and thread passes still have their own overdraw and cost.
- Draw the opaque full-screen backdrop with a dedicated fragment entry point.
  Its lighting and weave equations are unchanged.

At full fill the detailed yarn still has 1,920 triangles per spool. At half
fill it submits 960. The reduced mesh still has 320 yarn segments and 352 body
triangles. Grouping by segment count can add draw calls when fills differ.
The general UI instance buffer is still uploaded each rendered frame. The
surface acquisition, queue submission and presentation may block in the
driver. There is no explicit per-frame GPU wait in the client.

## Measurement

The disposable CI probes build the pinned baseline and current renderer with
the same scene, detailed geometry and timing. They isolate surface clear,
backdrop and board draws, then compare the scene without spools with 1, 5 and
8 bare, filled and animated spools. The reported CPU render
time includes surface acquisition, submission and presentation. Frame intervals
are wall-clock measurements, and no GPU timestamp is collected. The video
fixture renders eight animated spools and diagnostic strands. The signed
production APK contains no probe code.

The CI artifacts include frame interval reports, emulator process memory
snapshots, thermal service and battery output, and a video. Emulator thermal
output cannot establish handset temperature or sustained 60 FPS. Physical
device frame pacing, memory and temperature remain to be verified.
