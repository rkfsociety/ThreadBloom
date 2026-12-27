# Architecture

| Component | Responsibility |
| --- | --- |
| thread-core | Level model, dependency and gate validation, spool rules, solver and Verlet chain |
| thread-game | Android NativeActivity client, winit lifecycle, wgpu rendering, touch controls and local progress |
| thread-tools | Image quantization, generation, validation, solving and command-line editing |
| assets/levels | Original bundled levels |
| web/editor.html | Standalone level editing tool hosted on GitHub Pages |
| android | Android APK packaging |

## Rules

A stitch has a stable ID, normalized position, palette index, length and prerequisite IDs. A stitch can be removed after its prerequisites and any covering obstacle keys have been removed. The first compatible partial spool is filled, otherwise the first empty slot is used. A full spool leaves its slot immediately. Partial spools occupy slots until filled. Removing every stitch wins.

Obstacle rectangles unlock when all their key stitches are removed. Validation checks references, bounds and cycles including obstacle dependencies. The solver tries a deterministic greedy path before bounded breadth-first search.

## Rendering and lifecycle

A reusable instance buffer contains board, stitch, obstacle, thread segment, interface and spool transforms. WGSL generates six vertices per flat instance. Spools use a separate depth-tested pipeline with an original lathed mesh and lit material. Thread motion uses a constrained Verlet chain. Touch coordinates are mapped to normalized board coordinates. The GPU surface is released when the Android activity is suspended.

## Content

The generator resizes an input image, quantizes its palette and floods connected color regions inward from their boundaries to create configurable layers. The solver reports solved, unsolvable or budget exceeded. It assigns one slot per color. Designers can edit JSON using the CLI or browser editor, then validate and solve. Larger searches can exceed the solver budget. Built-in levels are compiled into the Android library.
