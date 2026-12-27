# Architecture

## Workspace

| Component | Responsibility |
| --- | --- |
| thread-core | Serializable level model, dependency and gate validation, spool rules, breadth-first solver, Verlet chain |
| thread-game | winit lifecycle and input, wgpu surface and instanced WGSL rendering, RU/EN controls |
| thread-tools | Image quantization and level generation, validation, solving and command-line editing |
| assets/levels | Original level data shared by the client and tools |
| web | Browser entry point and visual level editor |
| android | NativeActivity packaging |

## Rules

A stitch has a stable ID, normalized position, palette index, length and optional prerequisite IDs. A stitch can be removed after its prerequisites and any covering obstacle keys have been removed. The first compatible partial spool is filled, otherwise the first empty slot is used. A full spool leaves its slot immediately. Partial spools occupy slots until filled. Removing every stitch wins.

Obstacle rectangles use normalized coordinates and unlock when all their key stitches are removed. Validation checks references, bounds and cycles including obstacle dependencies. The solver searches the same transitions used by the game and has an explicit expansion budget.

## Rendering and lifecycle

An instance buffer contains board, stitch, obstacle, thread segment, interface rectangles and spool transforms. A WGSL shader generates six vertices per flat instance. Spools use a separate depth-tested pipeline with an original lathed mesh and a lit WGSL material. Thread motion uses a constrained Verlet chain. Window coordinates are converted to normalized board coordinates for picking. The client handles desktop, touch and browser events through winit. The instance buffer is reused and idle rendering stops until input or animation requests a frame.

The browser requires WebGPU. Android uses a native activity and a shared library. Rendering is intentionally a stylized 2.5D prototype. Spools are rendered in a separate depth-tested pass.

## Level pipeline

The generator resizes an input image, quantizes its palette and creates column dependencies. It assigns one slot per color to keep generated levels solvable under the current rules. Designers can edit JSON using the CLI or browser editor, then validate and solve. Larger searches can exceed the solver budget.
