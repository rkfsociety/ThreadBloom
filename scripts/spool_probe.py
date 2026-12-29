"""CI-only renderer stress fixture. Never place the probe in the signed test APK."""
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path("crates/thread-game/src")
PROBE = """
        if self.spool_scratch.len() >= 8 {
            static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let seconds = START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
            let phase = (seconds / 20.) as usize;
            if phase < 3 {
                let count = [1, 5, 8][phase];
                let t = seconds % 20.;
                for (i, item) in self.spool_scratch.iter_mut().rev().take(count).enumerate() {
                    item.shape[3] = 0.02 + 0.98 * (seconds / 4. + i as f32 / 8.).fract();
                }
                if t >= 3. {
                    let n = FRAMES.fetch_add(1, Ordering::Relaxed);
                    if t >= 18. && n > 0 {
                        let fps = n as f32 / (t - 3.);
                        eprintln!("AtelierProbe count={count} frames={n} fps={fps:.2} mean_ms={:.2}", 1000. / fps);
                    }
                } else {
                    FRAMES.store(0, Ordering::Relaxed);
                }
            }
        }
"""


def build():
    game = ROOT / "game.rs"
    renderer = ROOT / "renderer.rs"
    originals = {p: p.read_text() for p in (game, renderer)}
    try:
        anchor = "        let bare = self"
        assert originals[renderer].count(anchor) == 1
        renderer.write_text(originals[renderer].replace(anchor, PROBE + anchor))
        start = originals[game].index("    fn transient(&self)")
        end = originals[game].index("\n    }", start)
        game.write_text(originals[game][:start] + "    fn transient(&self) -> bool { true" + originals[game][end:])
        subprocess.run(["cargo", "ndk", "-t", "x86_64", "-o", "probe/lib", "build",
                        "-p", "thread-game", "--release", "--lib", "--locked"], check=True)
    finally:
        for path, content in originals.items():
            path.write_text(content)


def measure():
    from android_smoke import adb, install, start, tap, PACKAGE, OUT
    # Called only on the disposable CI emulator after signed upgrade tests.
    assert adb("shell", "getprop", "ro.kernel.qemu").strip() == b"1"
    adb("uninstall", PACKAGE)
    install("probe.apk")
    adb("logcat", "-c")
    start()
    tap(360, 1296, 0)
    with (OUT / "render-probe.txt").open("w") as report:
        report.write("SwiftShader emulator, synthetic rack load, process memory in KiB\n")
        begin = time.monotonic()
        for sample in range(1, 13):
            time.sleep(max(0, begin + 5 * sample - time.monotonic()))
            report.write(f"\n{sample*5}s\n")
            report.write(adb("shell", "dumpsys", "meminfo", PACKAGE).decode(errors="replace"))
        lines = adb("logcat", "-d", "-s", "*:V").decode(errors="replace").splitlines()
        for count in (1, 5, 8):
            matches = [line for line in lines if f"AtelierProbe count={count} " in line]
            if not matches:
                raise RuntimeError(f"No measurements for {count} spools")
            print(matches[-1])
            report.write(matches[-1] + "\n")


if __name__ == "__main__":
    build() if sys.argv[1] == "build" else measure()
