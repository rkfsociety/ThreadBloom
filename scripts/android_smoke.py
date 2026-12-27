"""Exercise the actual release APK on a clean portrait Android emulator."""
from pathlib import Path
import struct
import subprocess
import time
import zipfile

PACKAGE = "io.github.rkfsociety.threadbloom"
OUT = Path("screens")
# Cold start on the swiftshader x86_64 emulator can take well over a minute.
# This budget is only consumed when the process never appears (a failing
# run), so it stays far inside the 15-minute smoke job limit.
PROCESS_TIMEOUT = 90
LAST_LAUNCH = b""


def adb(*args):
    return subprocess.check_output(["adb", *args], timeout=30)


def install(apk, replace=False):
    # Some adb builds exit 0 even when PackageManager refuses the APK
    # (e.g. INSTALL_FAILED_NO_MATCHING_ABIS on an emulator whose ABI the
    # APK does not carry), so require both "Success" and a visible package
    # path before trusting any install.
    args = ["install"]
    if replace:
        args.append("-r")
    args.append(str(apk))
    output = adb(*args).decode("utf-8", "replace").strip()
    paths = adb("shell", "pm", "path", PACKAGE).decode("utf-8", "replace").strip()
    if "Success" not in output or not paths:
        raise RuntimeError(
            f"{apk} was not installed: {output}; pm path: {paths or '(none)'}")


def supports(machine, apk):
    # Without this device's native libraries the launcher activity can never
    # resolve; the workflow likewise limits the upgrade test to arm64-path
    # releases, so keep both sides of that rule in agreement.
    with zipfile.ZipFile(apk) as bundle:
        return any(name.startswith(f"lib/{machine}/") for name in bundle.namelist())


def tap(x, y, delay=1):
    adb("shell", "input", "tap", str(x), str(y))
    time.sleep(delay)


def capture():
    raw = adb("exec-out", "screencap")
    w, h, fmt = struct.unpack_from("<III", raw)
    if (w, h) != (720, 1440) or fmt not in (1, 2):
        raise RuntimeError(f"Unexpected screen {w}x{h} format {fmt}")
    return raw[-w*h*4:]


def _report(label, fn):
    # Diagnostics must never mask the main failure.
    try:
        print(label, fn().decode("utf-8", "replace"), flush=True)
    except Exception as exc:
        print(f"{label} failed: {exc}", flush=True)


def _dump_diagnostics():
    _report("am start output:", lambda: LAST_LAUNCH)
    _report("pm path:", lambda: adb("shell", "pm", "path", PACKAGE))
    _report("pidof:", lambda: adb("shell", "pidof", PACKAGE))

    def activities_hits():
        lines = adb("shell", "dumpsys", "activity", "activities")
        return "\n".join(ln for ln in lines.decode("utf-8", "replace").splitlines()
                         if PACKAGE in ln)[:4000] or b"(no threadbloom activities)"

    _report("dumpsys threadbloom activities:", activities_hits)
    _report("logcat:", lambda: adb("logcat", "-d", "-t", "200"))


def wait_for_process(timeout=PROCESS_TIMEOUT):
    # `am start -W` can return while the process is still dying or starting;
    # a bare pidof right after start races that window. Poll until a PID
    # shows up, dumping diagnostics if it never does.
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            pid = adb("shell", "pidof", PACKAGE)
        except subprocess.CalledProcessError:
            pid = b""
        if pid.strip():
            return pid.strip()
        time.sleep(1)
    _dump_diagnostics()
    raise RuntimeError(f"process {PACKAGE} did not appear within {timeout}s; diagnostics follow")


def screen(name):
    wait_for_process()
    (OUT / f"{name}.png").write_bytes(adb("exec-out", "screencap", "-p"))
    pixels = capture()
    w = 720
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


def start():
    global LAST_LAUNCH
    LAST_LAUNCH = adb("shell", "am", "start", "-W", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER", "-p", PACKAGE)
    time.sleep(4)


def play_bloom():
    # The introductory rack has a certified row-major path. Wait for the
    # actual rendered surface to settle after each tap, excluding system bars.
    for i in range(64):
        x = round(14.4 + (i % 8 + 0.5) * 86.4)
        y = round(856.8 + (i // 8 + 0.5) * 68.22)
        before = capture()[120*2880:1390*2880]
        tap(x, y, 0.35)
        if i in (0, 7, 31, 55):
            screen(f"move-{i+1}")
        last = None
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            frame = capture()[120*2880:1390*2880]
            if frame != before and frame == last:
                break
            last = frame
            time.sleep(0.25)
        else:
            screen(f"stalled-{i}")
            raise RuntimeError(f"Tap {i} did not change and settle the game")
        print("Played", i+1, flush=True)


def main():
    OUT.mkdir(exist_ok=True)
    adb("shell", "wm", "size", "720x1440")
    adb("shell", "wm", "density", "280")
    machine = adb("shell", "getprop", "ro.product.cpu.abi").decode().strip()
    previous = Path("previous/ThreadBloom.apk")
    if previous.exists() and not supports(machine, previous):
        # The published release predates x86_64 JNI libs, so it cannot ever
        # install here; the workflow marks this run "arm64 path" as well.
        print(f"Previous APK lacks {machine} native libs; skipping upgrade test", flush=True)
        previous = None
    if previous is not None:
        install(previous)
        start()
        check("before-upgrade-tutorial", True)
        for _ in range(3):
            tap(360, 750)
        check("before-upgrade", False)
        install("ThreadBloom.apk", replace=True)
        start()
        check("after-upgrade", False)
        # Clear only the disposable emulator fixture for a new player.
        adb("shell", "pm", "clear", PACKAGE)
    else:
        install("ThreadBloom.apk")
    start()
    check("tutorial", True)
    for _ in range(3):
        tap(360, 750)
    board = check("bloom", False)
    tap(360, 460)
    tap(195, 1190)
    if screen("locked") != board:
        raise RuntimeError("Picture or locked spool changed the board")
    play_bloom()
    check("won", True)
    tap(360, 735)
    check("leaf", False)
    # All five spools wait on the golden key at the left of the bottom row.
    for i in [1, 2, 3, 5, 6]:
        tap(round(14.4 + (i + 0.5) * 86.4), 887)
    check("lost", True)
    tap(360, 735)
    check("undo", False)
    adb("shell", "input", "keyevent", "KEYCODE_HOME")
    time.sleep(1)
    adb("shell", "am", "start", "-W", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER", "-p", PACKAGE)
    time.sleep(3)
    check("resumed", False)


if __name__ == "__main__":
    main()