"""Exercise the actual release APK on a clean portrait Android emulator."""
from pathlib import Path
import json
import re
import struct
import xml.etree.ElementTree as ET
import subprocess
import time
import zipfile
import zlib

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
    # An installed package must include the emulator ABI to run its native game.
    with zipfile.ZipFile(apk) as bundle:
        return any(name.startswith(f"lib/{machine}/") for name in bundle.namelist())


def tap(x, y, delay=1):
    adb("shell", "input", "tap", str(x), str(y))
    time.sleep(delay)


def capture(width=720, height=1440):
    raw = adb("exec-out", "screencap")
    w, h, fmt = struct.unpack_from("<III", raw)
    if (w, h) != (width, height) or fmt not in (1, 2):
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
        return b"\n".join(ln for ln in lines.splitlines() if PACKAGE.encode() in ln)[:4000] or b"(no threadbloom activities)"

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
    return capture()

def picker_node(labels, timeout=30):
    """Find a visible system picker control by its text or description."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            adb("shell", "uiautomator", "dump", "/sdcard/threadbloom-picker.xml")
            root = ET.fromstring(adb("exec-out", "cat", "/sdcard/threadbloom-picker.xml"))
            for node in root.iter("node"):
                if any(node.get(key, "") in labels for key in ("text", "content-desc")):
                    bounds = re.findall(r"\d+", node.get("bounds", ""))
                    if len(bounds) == 4:
                        x1,y1,x2,y2 = map(int, bounds)
                        if x2 > x1 and y2 > y1:
                            return (x1+x2)//2, (y1+y2)//2
        except (ET.ParseError, subprocess.CalledProcessError):
            pass
        time.sleep(1)
    return None


def smoke_dense_import():
    """Exercise the actual signed client with a 128×128 authored picture."""
    name = "ThreadBloomDenseSmoke.json"
    remote = "/sdcard/Download/" + name
    adb("push", "assets/levels/butterfly.json", remote)
    try:
        adb("shell", "am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE",
            "-d", "file://" + remote)
        adb("shell", "am", "start", "-W", "-n", PACKAGE + "/.ImportActivity")
        # The file may appear in Recents immediately after the push.
        point = picker_node({name}, timeout=5)
        if point is None:
            roots = picker_node({"Show roots", "Show roots and locations"}, timeout=10)
            if roots is None:
                raise RuntimeError("Cannot locate the document picker roots")
            tap(*roots)
            downloads = picker_node({"Downloads"}, timeout=10)
            if downloads is None:
                raise RuntimeError("Cannot locate Downloads in the picker")
            tap(*downloads)
            point = picker_node({name}, timeout=8)
            if point is None:
                # Files pushed over adb may not yet be indexed by Downloads.
                roots = picker_node({"Show roots", "Show roots and locations"}, timeout=10)
                if roots is not None:
                    tap(*roots)
                    model = adb("shell", "getprop", "ro.product.model").decode().strip()
                    storage = picker_node({model, "Internal storage", "This device"}, timeout=8)
                    if storage is not None:
                        tap(*storage)
                        folder = picker_node({"Download", "Downloads"}, timeout=8)
                        if folder is not None:
                            tap(*folder)
                            point = picker_node({name}, timeout=10)
        if point is None:
            raise RuntimeError("Dense smoke document is missing from the picker")
        tap(*point, delay=1)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            activities = adb("shell", "dumpsys", "activity", "activities")
            if any(b"topResumedActivity" in line and (PACKAGE + "/.BloomActivity").encode() in line
                   for line in activities.splitlines()):
                break
            time.sleep(1)
        else:
            raise RuntimeError("Dense import did not return to the game")
        time.sleep(5)
        screen("dense-128")
        try:
            for width, height, density, label in [
                (360, 640, 140, "dense-small"),
                (1080, 1920, 420, "dense-large"),
            ]:
                adb("shell", "wm", "size", f"{width}x{height}")
                adb("shell", "wm", "density", str(density))
                time.sleep(5)
                capture(width, height)
                (OUT / f"{label}.png").write_bytes(adb("exec-out", "screencap", "-p"))
        finally:
            adb("shell", "wm", "size", "720x1440")
            adb("shell", "wm", "density", "280")
            time.sleep(5)
        def pacing_lines():
            logs = adb("logcat", "-d", "-s", "RustStdoutStderr:I").decode("utf-8", "replace")
            return [line for line in logs.splitlines() if "ThreadBloom animation pacing:" in line]
        previous_pacing = pacing_lines()
        for cell in (0, 1, 2):
            tap(round(14.4 + (cell + 0.5) * 86.4), 891, 0)
        time.sleep(4)
        screen("dense-128-parallel")
        # Wait for the dense board's winding to settle, then collect its
        # measured frame intervals from the native client.
        last, stable_since = None, None
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            frame = capture()[120*2880:1390*2880]
            now = time.monotonic()
            if frame == last:
                if stable_since is not None and now - stable_since >= 2:
                    break
            else:
                stable_since = now
            last = frame
            time.sleep(0.5)
        else:
            raise RuntimeError("Dense winding did not settle")
        pacing = pacing_lines()
        if not pacing or (previous_pacing and pacing[-1] == previous_pacing[-1]):
            raise RuntimeError("No native animation pacing measurement")
        print("Dense picture", pacing[-1], flush=True)
        memory = adb("shell", "dumpsys", "meminfo", PACKAGE).decode("utf-8", "replace")
        print("Dense picture memory:", " | ".join(
            line.strip() for line in memory.splitlines()
            if "TOTAL PSS" in line or "TOTAL:" in line), flush=True)
    finally:
        adb("shell", "rm", "-f", remote, "/sdcard/threadbloom-picker.xml")


def check(name, modal):
    pixels = screen(name)
    # Result controls occupy the lower panel, leaving the embroidery visible.
    ys = range(828, 848, 4) if modal else range(368, 560, 4)
    samples = [pixels[i:i+3] for y in ys for x in range(150, 570, 4)
               for i in [4*(y*720+x)]]
    flat = max(samples.count(c) for c in set(samples)) / len(samples)
    print(name, flat, flush=True)
    if (flat > 0.85) != modal:
        raise RuntimeError(f"Unexpected board or dialog at {name}")
    return samples


def finished_art_fraction(pixels):
    colorful = 0
    total = 0
    for y in range(200, 600, 4):
        for x in range(150, 570, 4):
            i = (y * 720 + x) * 4
            rgb = pixels[i:i+3]
            colorful += max(rgb) - min(rgb) > 45
            total += 1
    return colorful / total


def victory_visible(pixels):
    # The gap above an empty rack is also flat. Require the reconstructed
    # embroidery AND the result panel in the same frame.
    if finished_art_fraction(pixels) < 0.10:
        return False
    samples = [pixels[i:i+3] for y in range(828, 848, 4)
               for x in range(150, 570, 4) for i in [4*(y*720+x)]]
    button = [pixels[i:i+3] for y in range(1050, 1090, 4)
              for x in range(160, 265, 3) for i in [4*(y*720+x)]]
    return (max(samples.count(c) for c in set(samples)) / len(samples) > 0.85
            and sum(r-g > 18 and b > g for r, g, b in button) / len(button) > 0.85)


def save_rgba_frame(name, pixels, width=720, height=1440):
    # Save the exact sampled frame, not a second screencap that can race the
    # automatic return to the progress map.
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(
            ">I", zlib.crc32(tag + data))
    stride = width * 4
    rows = b"".join(b"\0" + pixels[i:i+stride] for i in range(0, len(pixels), stride))
    png = (b"\x89PNG\r\n\x1a\n"
           + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(rows))
           + chunk(b"IEND", b""))
    (OUT / f"{name}.png").write_bytes(png)


def map_visible(pixels):
    # Title text occupies the centre-left of the header only on the map.
    samples = [pixels[4*(y*720+x):4*(y*720+x)+3]
               for y in range(65, 120, 3) for x in range(150, 440, 3)]
    return sum(max(c) < 160 for c in samples) > 30


def wait_for_map(timeout=25):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        pixels = capture()
        if map_visible(pixels):
            save_rgba_frame("map-transition-start", pixels)
            time.sleep(2)
            centered = capture()
            if not map_visible(centered):
                raise RuntimeError("Progress map did not remain visible")
            save_rgba_frame("map-next-level", centered)
            print("Automatic return to progress map", flush=True)
            return
        time.sleep(0.25)
    screen("map-transition-timeout")
    raise RuntimeError("Victory did not automatically return to progress map")


def unchanged_board_and_slots(before, after):
    # Mesh detail may change on slow GPUs. The picture and empty slot labels
    # must stay unchanged when a picture or rejected rack cell is tapped.
    return all(before[a*2880:b*2880] == after[a*2880:b*2880]
               for a, b in [(120, 665), (710, 810), (1410, 1440)])


def start():
    global LAST_LAUNCH
    # MAIN/LAUNCHER filters do not require CATEGORY_DEFAULT. Resolve the
    # installed component so an upgrade may change the activity class.
    intent = ("-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER")
    resolved = adb("shell", "cmd", "package", "resolve-activity", "--brief",
                   *intent, "-p", PACKAGE).decode().splitlines()
    if not resolved or not resolved[-1].startswith(PACKAGE + "/"):
        raise RuntimeError(f"No ThreadBloom launcher: {resolved}")
    LAST_LAUNCH = adb("shell", "am", "start", "-W", *intent, "-f", "0x10200000",
                      "-n", resolved[-1])
    if b"Status: ok" not in LAST_LAUNCH or b"Error:" in LAST_LAUNCH:
        raise RuntimeError(f"Launcher failed: {LAST_LAUNCH!r}")
    time.sleep(4)
    if any(b"mCurrentFocus" in line and b"ImmersiveModeConfirmation" in line
           for line in adb("shell", "dumpsys", "window").splitlines()):
        # A first launch can show Android's own full-screen tutorial.
        adb("shell", "uiautomator", "dump", "/sdcard/immersive.xml")
        root = ET.fromstring(adb("exec-out", "cat", "/sdcard/immersive.xml"))
        button = root.find(".//node[@text='Got it']")
        if button is None:
            raise RuntimeError("Cannot locate Android full-screen confirmation")
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", button.attrib["bounds"]))
        tap((x1+x2)//2, (y1+y2)//2)


def continue_from_home():
    """A cold process start always opens the title screen."""
    home = screen("home")
    tap(630, 79)  # Settings
    settings = screen("settings")
    if home == settings:
        raise RuntimeError("Settings did not open from the title screen")
    tap(360, 1260)  # Back
    tap(360, 1296)   # Play
    check("continued", False)


def smoke_language():
    """Exercise all three modes and verify a manual choice survives restart."""
    tap(630, 79)  # Settings
    system = screen("settings-system")
    tap(360, 677)   # Russian
    russian = screen("settings-russian")
    tap(360, 864)   # English
    english = screen("settings-english")
    if russian == english or system == english or system == russian:
        raise RuntimeError("Language selection or selected-state styling did not change")
    tap(360, 677)
    adb("shell", "am", "force-stop", PACKAGE)
    start()
    tap(630, 79)
    persisted = screen("settings-russian-restarted")
    # Ignore pixels outside the sheet; compare the selected state and labels.
    if persisted[200*2880:1200*2880] != russian[200*2880:1200*2880]:
        raise RuntimeError("Manual language did not survive process restart")
    tap(360, 490)  # System
    restored = screen("settings-system-restored")
    if restored[200*2880:1200*2880] != system[200*2880:1200*2880]:
        raise RuntimeError("System language did not restore")
    tap(360, 1260)


def tap_and_settle(x, y, timeout=30):
    """Wait for a changed frame to remain stable through the flight animation."""
    before = capture()[120*2880:1390*2880]
    tap(x, y, 0.3)
    deadline = time.monotonic() + timeout
    last = None
    stable_since = None
    while time.monotonic() < deadline:
        frame = capture()[120*2880:1390*2880]
        now = time.monotonic()
        if frame != before and frame == last:
            if stable_since is not None and now - stable_since >= 2:
                return
        else:
            stable_since = now
        last = frame
        time.sleep(0.5)
    screen("tap-timeout")
    raise RuntimeError(f"Tap at {x},{y} did not settle")


def play_bloom():
    # Use the winning path produced by the engine's solver in this exact CI run.
    # Row-major extraction is no longer guaranteed under spatial winding.
    level = json.loads(Path("assets/levels/bloom.json").read_text(encoding="utf-8"))
    order = json.loads(Path("bloom-solution.json").read_text(encoding="utf-8"))
    queues = level.get("queues", [])
    expected = [1 + (len(queues[i]) if i < len(queues) else 0)
                for i in range(len(level["rack"]))]
    if (any(type(i) is not int or not 0 <= i < len(expected) for i in order)
            or [order.count(i) for i in range(len(expected))] != expected):
        raise RuntimeError("Invalid solver path for the introductory rack")
    for move, i in enumerate(order):
        x = round(14.4 + (i % 8 + 0.5) * 86.4)
        y = round(856.8 + (i // 8 + 0.5) * 68.22)
        before = capture()[120*2880:1390*2880]
        tap(x, y, 0.35)
        if move in (0, 7, 31, 55):
            screen(f"move-{move+1}")
        last = None
        stable_since = None
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            pixels = capture()
            # Victory now automatically returns to the progress map. Capture
            # the result as soon as the modal is visible, before it transitions.
            if move + 1 == len(order):
                if victory_visible(pixels):
                    save_rgba_frame("won", pixels)
                    print("Won with restored embroidery", finished_art_fraction(pixels), flush=True)
                    break
                time.sleep(0.25)
                continue
            frame = pixels[120*2880:1390*2880]
            now = time.monotonic()
            if frame != before and frame == last:
                if stable_since is not None and now - stable_since >= 2:
                    break
            else:
                stable_since = now
            last = frame
            time.sleep(0.25)
        else:
            screen(f"stalled-{i}")
            raise RuntimeError(f"Tap {i} did not change and settle the game")
        print("Played", move+1, flush=True)


def failure_events():
    """Return timestamped ANR and crash events for this app only."""
    log = adb("logcat", "-b", "events", "-d", "-v", "epoch").decode("utf-8", "replace")
    return {line for line in log.splitlines()
            if PACKAGE in line and ("am_anr" in line or "am_crash" in line)}


def check_no_failures(baseline):
    failures = failure_events() - baseline
    if failures:
        raise RuntimeError("Android reported ANR or crash: " + "\n".join(sorted(failures)))


def main():
    OUT.mkdir(exist_ok=True)
    baseline = failure_events()
    adb("shell", "wm", "size", "720x1440")
    adb("shell", "wm", "density", "280")
    machine = adb("shell", "getprop", "ro.product.cpu.abi").decode().strip()
    previous = Path("previous/ThreadBloom.apk")
    if not previous.exists():
        previous = None
    elif not supports(machine, previous):
        print(f"Previous APK lacks {machine} native libs; skipping upgrade test", flush=True)
        previous = None
    if previous is not None:
        install(previous)
        start()
        screen("before-upgrade-tutorial")
        # Older releases used three dialog taps. Guided releases accept
        # highlighted rack cells instead.
        for _ in range(3):
            tap(360, 750)
        for i in (0, 1, 8):
            tap(round(14.4 + (i % 8 + 0.5) * 86.4),
                round(856.8 + (i // 8 + 0.5) * 68.22))
        check("before-upgrade", False)
        install("ThreadBloom.apk", replace=True)
        start()
        continue_from_home()
        check("after-upgrade", False)
        # Clear only the disposable emulator fixture for a new player.
        adb("shell", "pm", "clear", PACKAGE)
    else:
        install("ThreadBloom.apk")
    start()
    smoke_language()
    continue_from_home()
    check("tutorial", False)
    board = capture()
    tap(360, 460)
    tap(195, 1190, 0.1)
    screen("locked")
    time.sleep(2)
    screen("rejection-after")
    if not unchanged_board_and_slots(board, capture()):
        raise RuntimeError("Picture or slots changed after a rejected tap")
    # Three taps can enter separate slots before their flights finish.
    for cell in (0, 1, 2):
        tap(round(14.4 + (cell + 0.5) * 86.4), 891, 0)
    screen("parallel-flight")
    for frame in range(10):
        (OUT / f"winding-{frame:02d}.png").write_bytes(adb("exec-out", "screencap", "-p"))
        time.sleep(0.06)
    tap(634, 62)
    screen("pause")
    tap(360, 1238)  # Restart
    check("reset", False)
    play_bloom()
    wait_for_map()
    tap(360, 1296)
    check("leaf", False)
    tap_and_settle(round(14.4 + 0.5 * 86.4), 891)
    tap(634, 62)
    tap(360, 1066)  # Undo
    check("undo", False)
    adb("shell", "input", "keyevent", "KEYCODE_HOME")
    time.sleep(1)
    start()
    check("resumed", False)
    # Exercise native window resizing and Activity destruction/recreation.
    # The game must still render and retain its settled campaign moves.
    try:
        adb("shell", "wm", "size", "360x640")
        adb("shell", "wm", "density", "140")
        time.sleep(5)
        small = capture(360, 640)
        if len(set(small[::4096])) < 10:
            raise RuntimeError("Small surface did not render")
        (OUT / "small.png").write_bytes(adb("exec-out", "screencap", "-p"))
        adb("shell", "wm", "size", "1080x1920")
        adb("shell", "wm", "density", "420")
        time.sleep(5)
        capture(1080, 1920)
        (OUT / "large.png").write_bytes(adb("exec-out", "screencap", "-p"))
    finally:
        adb("shell", "wm", "size", "720x1440")
        adb("shell", "wm", "density", "280")
        time.sleep(5)
    check("resized", False)
    # Restart the process from the background. CLEAR_TASK on a live
    # SwiftShader activity can crash the host emulator during GPU teardown.
    adb("shell", "input", "keyevent", "KEYCODE_HOME")
    time.sleep(2)
    adb("shell", "am", "force-stop", PACKAGE)
    start()
    continue_from_home()
    check("recreated", False)
    # Map browsing must not start another level; Play resumes only the
    # current uncompleted level regardless of the visible map position.
    tap(634, 62)
    tap(360, 893)  # Main menu
    screen("map-centered")
    adb("shell", "input", "swipe", "360", "370", "360", "930", "500")
    screen("map-future")
    tap(360, 550)  # A visible cube is not interactive.
    screen("map-browse-only")
    tap(360, 1296)
    check("map-resume", False)
    smoke_dense_import()
    check_no_failures(baseline)


if __name__ == "__main__":
    main()
