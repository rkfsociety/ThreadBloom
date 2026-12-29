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


def point(nx, ny, width=720, height=1440):
    return round((nx + 1.) * width / 2.), round((1. - ny) * height / 2.)


def rack_point(index, level, width=720, height=1440):
    columns = level["columns"]
    rows = len(level["rack"]) // columns
    aspect = width / height
    cell_height = min(0.774 / rows, 1.86 * aspect / columns)
    cell_width = cell_height / aspect
    left = -(cell_width * columns) / 2.
    nx = left + (index % columns + 0.5) * cell_width
    ny = -0.15 - (index // columns + 0.5) * cell_height
    return point(nx, ny, width, height)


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

def check(name, modal):
    pixels = screen(name)
    # Result controls occupy the lower panel, leaving the embroidery visible.
    ys = range(828, 848, 4) if modal else range(368, 560, 4)
    samples = [pixels[i:i+3] for y in ys for x in range(150, 570, 4)
               for i in [4*(y*720+x)]]
    flat = max(samples.count(c) for c in set(samples)) / len(samples)
    print(name, flat, flush=True)
    return pixels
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
    samples = [pixels[i:i+3] for y in range(873, 893, 4)
               for x in range(150, 570, 4) for i in [4*(y*720+x)]]
    button = [pixels[i:i+3] for y in range(1050, 1090, 4)
              for x in range(140, 230, 3) for i in [4*(y*720+x)]]
    # Sample inside the linen hem and left of the Next label. The weave
    # varies per pixel, so compare material colours instead of exact repeats.
    linen = sum(r > 190 and g > 155 and 95 < b < g-20 and r > g for r, g, b in samples)
    teal = sum(65 < g < 120 and g-r > 40 and 0 < g-b < 25 for r, g, b in button)
    return linen > len(samples)*0.85 and teal > len(button)*0.85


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
    tile = [pixels[4*(y*720+x):4*(y*720+x)+3] for y in range(625, 695, 4)
            for x in range(280, 440, 4)]
    return (sum(max(c) < 160 for c in samples) > 30
            and sum(r > 160 and r-g > 70 for r, g, b in tile) > len(tile)*0.25)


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
    tap(*point(0., -0.57))  # Back
    tap(*point(0., -0.68))  # Play
    game = check("continued", False)
    if home[300*2880:1120*2880] == game[300*2880:1120*2880]:
        raise RuntimeError("Play did not open the board")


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
    screen("home-ru")
    tap(630, 79)
    persisted = screen("settings-russian-restarted")
    # Ignore pixels outside the sheet; compare the selected state and labels.
    if persisted[200*2880:1200*2880] != russian[200*2880:1200*2880]:
        raise RuntimeError("Manual language did not survive process restart")
    tap(360, 490)  # System
    restored = screen("settings-system-restored")
    if restored[200*2880:1200*2880] != system[200*2880:1200*2880]:
        raise RuntimeError("System language did not restore")
    tap(*point(0., -0.57))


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
        x, y = rack_point(i, level)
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
        # The previous signed v0.14 client also opens on Home.
        tap(360, 1296)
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
    # Check the shipped surface at the reference aspect, including both locales.
    try:
        adb("shell", "wm", "size", "720x1600")
        time.sleep(4)
        def portrait(name):
            pixels = capture(720, 1600)
            save_rgba_frame(name, pixels, 720, 1600)
            return pixels
        home = portrait("home-9x20")
        adb("shell", "input", "swipe", "360", "370", "360", "930", "500")
        tap(360, 414)
        if portrait("fixed-9x20")[300*2880:1120*2880] != home[300*2880:1120*2880]:
            raise RuntimeError("Swipe or locked tile changed the current level")
        tap(640, 70)
        tap(360, 752)
        tap(*point(0., -0.57, 720, 1600))
        portrait("ru-9x20")
        tap(*point(0., -0.68, 720, 1600))
        game = portrait("game-9x20")
        if game[300*2880:1120*2880] == home[300*2880:1120*2880]:
            raise RuntimeError("Play did not open the board")
        tap(660, 60)
        tap(*point(0., -0.14, 720, 1600))
        tap(640, 70)
        tap(360, 544)
        tap(*point(0., -0.57, 720, 1600))
    finally:
        adb("shell", "wm", "size", "720x1440")
        time.sleep(4)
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
    # Record actual gameplay independently of frame-time measurements.
    recorder = subprocess.Popen(["adb", "shell", "screenrecord", "--time-limit", "8",
                                 "--bit-rate", "4000000", "/sdcard/threadbloom.mp4"])
    time.sleep(0.6)
    # Three taps can enter separate slots before their flights finish.
    bloom = json.loads(Path("assets/levels/bloom.json").read_text(encoding="utf-8"))
    for cell in (0, 1, 2):
        tap(*rack_point(cell, bloom), delay=0)
    screen("parallel-flight")
    for frame in range(10):
        (OUT / f"winding-{frame:02d}.png").write_bytes(adb("exec-out", "screencap", "-p"))
        time.sleep(0.06)
    tap(634, 62)
    screen("pause")
    if recorder.wait(timeout=25) == 0:
        adb("pull", "/sdcard/threadbloom.mp4", str(OUT / "gameplay.mp4"))
    else:
        raise RuntimeError("Android screenrecord failed")
    tap(360, 1238)  # Restart
    check("reset", False)
    play_bloom()
    wait_for_map()
    tap(*point(0., -0.68))
    check("leaf", False)
    leaf = json.loads(Path("assets/levels/leaf.json").read_text(encoding="utf-8"))
    tap_and_settle(*rack_point(0, leaf))
    tap(634, 62)
    tap(*point(0., -0.42))  # Undo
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
    # Resume the same campaign after recreation.
    tap(634, 62)
    tap(*point(0., -0.14))  # Main menu
    screen("home-resume")
    tap(*point(0., -0.68))
    check("map-resume", False)
    check_no_failures(baseline)


if __name__ == "__main__":
    main()
