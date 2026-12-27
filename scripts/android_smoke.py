"""Exercise the actual release APK on a clean portrait Android emulator."""
from pathlib import Path
import struct
import subprocess
import time

PACKAGE = "io.github.rkfsociety.threadbloom"
OUT = Path("screens")


def adb(*args):
    return subprocess.check_output(["adb", *args], timeout=30)


def tap(x, y, delay=1):
    adb("shell", "input", "tap", str(x), str(y))
    time.sleep(delay)


def screen(name):
    adb("shell", "pidof", PACKAGE)
    (OUT / f"{name}.png").write_bytes(adb("exec-out", "screencap", "-p"))
    raw = adb("exec-out", "screencap")
    w, h, fmt = struct.unpack_from("<III", raw)
    if (w, h) != (720, 1440) or fmt not in (1, 2):
        raise RuntimeError(f"Unexpected screen {w}x{h} format {fmt}")
    pixels = raw[-w*h*4:]
    # A modal has a flat opaque backdrop across the center. The gameplay
    # view spans woven fabric, background and slots in this same rectangle.
    samples = [pixels[i:i+3] for y in range(500, 930, 8)
               for x in range(150, 570, 8) for i in [4*(y*w+x)]]
    return samples


def check(name, modal):
    samples = screen(name)
    flat = max(samples.count(c) for c in set(samples)) / len(samples)
    print(name, flat, flush=True)
    if (flat > 0.85) != modal:
        raise RuntimeError(f"Unexpected board or dialog at {name}")
    return samples


def main():
    OUT.mkdir(exist_ok=True)
    adb("shell", "wm", "size", "720x1440")
    adb("shell", "wm", "density", "280")
    adb("shell", "am", "start", "-W", "-n", PACKAGE + "/android.app.NativeActivity")
    time.sleep(6)
    check("tutorial", True)
    for _ in range(3):
        tap(360, 750)
    board = check("bloom", False)
    tap(360, 460)
    tap(195, 1190)
    if screen("locked") != board:
        raise RuntimeError("Picture or locked spool changed the board")
    tap(195, 1020, 2)
    tap(525, 1020, 3)
    tap(195, 1190, 3)
    tap(525, 1190, 2)
    check("won", True)
    tap(360, 735)
    check("leaf", False)
    # Choose the two colors waiting on the first stitch.
    tap(140, 1020)
    tap(580, 1020)
    check("lost", True)
    tap(360, 735)
    check("undo", False)
    adb("shell", "input", "keyevent", "KEYCODE_HOME")
    time.sleep(1)
    adb("shell", "am", "start", "-W", "-n", PACKAGE + "/android.app.NativeActivity")
    time.sleep(3)
    check("resumed", False)


if __name__ == "__main__":
    main()
