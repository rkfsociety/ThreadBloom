"""Build small, tileable textile and maple material maps for the Android renderer.

All material pixels are authored here from deterministic periodic functions.
No captures, reference art, or runtime-generated player content are used.
"""
from __future__ import annotations

import argparse
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MATERIALS = ROOT / "assets/materials"
TILE_SIDE = 128
MAPLE_WIDTH = 64
MAPLE_HEIGHT = 96


def periodic(x: int, y: int, width: int, height: int, a: int, b: int, phase: float) -> float:
    angle = math.tau * (a * x / width + b * y / height) + phase
    return math.sin(angle)


def tile(name: str) -> bytes:
    """Return a grayscale, repeat-safe multiplier texture."""
    data = bytearray(TILE_SIDE * TILE_SIDE)
    for y in range(TILE_SIDE):
        for x in range(TILE_SIDE):
            if name == "wine-velvet":
                # Soft directional nap and broad pressure marks, with no grid.
                shade = (
                    0.96
                    + 0.030 * periodic(x, y, TILE_SIDE, TILE_SIDE, 1, 0, 0.4)
                    + 0.022 * periodic(x, y, TILE_SIDE, TILE_SIDE, 2, 1, 1.7)
                    + 0.014 * periodic(x, y, TILE_SIDE, TILE_SIDE, 3, 2, 3.1)
                    + 0.010 * periodic(x, y, TILE_SIDE, TILE_SIDE, 17, 3, 0.8)
                    + 0.006 * periodic(x, y, TILE_SIDE, TILE_SIDE, 25, 7, 2.2)
                )
            elif name == "linen-weave":
                # A tiny warp/weft relief. The color pass supplies the flax dye.
                warp_phase = math.tau * 30 * x / TILE_SIDE
                weft_phase = math.tau * 27 * y / TILE_SIDE
                warp = math.cos(warp_phase + 0.15 * math.sin(weft_phase))
                weft = math.cos(weft_phase + 0.12 * math.sin(warp_phase))
                crossing = math.cos(warp_phase + 0.55) * math.cos(weft_phase - 0.35)
                shade = (
                    0.985
                    + 0.027 * warp
                    + 0.024 * weft
                    + 0.010 * crossing
                    + 0.009 * periodic(x, y, TILE_SIDE, TILE_SIDE, 3, 2, 0.7)
                )
            else:
                raise ValueError(f"unknown material: {name}")
            # Store a normalized intensity; the shader expands it back to a
            # 0.82–1.09 multiplier without relying on an HDR texture format.
            normalized = (max(0.82, min(1.09, shade)) - 0.75) / 0.5
            data[y * TILE_SIDE + x] = round(normalized * 255)
    return bytes(data)


def maple() -> bytes:
    """Return restrained longitudinal maple grain for the cylindrical shaft."""
    data = bytearray(MAPLE_WIDTH * MAPLE_HEIGHT)
    for y in range(MAPLE_HEIGHT):
        for x in range(MAPLE_WIDTH):
            u = x / MAPLE_WIDTH
            v = y / MAPLE_HEIGHT
            broad = math.sin(math.tau * (3 * u + 0.08 * math.sin(math.tau * (v + u))))
            fine = math.sin(math.tau * (8 * u + 0.20 * math.sin(math.tau * (2 * v + u))))
            ray = math.sin(math.tau * (15 * u + 0.07 * math.sin(math.tau * (v * 2 + u))))
            streak = math.sin(math.tau * (2 * v + 1.5 * u))
            value = 0.68 + 0.085 * broad + 0.042 * fine + 0.020 * ray + 0.014 * streak
            data[y * MAPLE_WIDTH + x] = round(max(0.42, min(0.90, value)) * 255)
    return bytes(data)


def outputs() -> dict[Path, bytes]:
    return {
        MATERIALS / "wine-velvet.r8": tile("wine-velvet"),
        MATERIALS / "linen-weave.r8": tile("linen-weave"),
        ROOT / "crates/thread-game/src/maple.r8": maple(),
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="fail if checked-in files differ")
    args = parser.parse_args()
    for path, content in outputs().items():
        if args.check:
            if not path.exists() or path.read_bytes() != content:
                raise SystemExit(f"generated material is stale: {path.relative_to(ROOT)}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
            print(f"wrote {path.relative_to(ROOT)} ({len(content)} bytes)")


if __name__ == "__main__":
    main()
