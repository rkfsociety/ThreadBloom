"""Build disposable Android renderer probes and measure them on the CI emulator.

The production APK is built before this script and is never modified. The
instrumented libraries are only for a separately re-signed emulator package.
"""
from pathlib import Path
import os
import select
import subprocess
import sys
import time

ROOT = Path("crates/thread-game/src")
BASELINE = "0fb3d709720488fde962952cb82ce352e25b0bfa"
FILES = ("renderer.rs", "spool.rs", "spool.wgsl", "stitches.wgsl")

# The same scene and timing are used for both implementations. This is a
# renderer fixture, not a gameplay replay. No probe code is in the shipped APK.
PROBE = r"""
#[derive(Clone, Copy, PartialEq)]
enum ProbeMode { Clear, Backdrop, Board, Hidden, Bare, Filled, Animated, Video }

struct Probe {
    start: std::time::Instant,
    last: Option<std::time::Instant>,
    phase: usize,
    intervals: Vec<f64>,
    cpu: Vec<f64>,
    done: bool,
}
impl Probe {
    fn new() -> Self {
        Self { start: std::time::Instant::now(), last: None, phase: 0,
            intervals: Vec::new(), cpu: Vec::new(), done: false }
    }
}
const PROBE_PHASES: [(ProbeMode, usize, &str, f64); 14] = [
    (ProbeMode::Clear, 0, "clear", 10.),
    (ProbeMode::Backdrop, 0, "backdrop", 10.),
    (ProbeMode::Board, 0, "board", 10.),
    (ProbeMode::Hidden, 0, "hidden", 10.),
    (ProbeMode::Bare, 1, "bare-1", 10.),
    (ProbeMode::Bare, 5, "bare-5", 10.),
    (ProbeMode::Bare, 8, "bare-8", 10.),
    (ProbeMode::Filled, 1, "filled-1", 10.),
    (ProbeMode::Filled, 5, "filled-5", 10.),
    (ProbeMode::Filled, 8, "filled-8", 10.),
    (ProbeMode::Animated, 1, "animated-1", 10.),
    (ProbeMode::Animated, 5, "animated-5", 10.),
    (ProbeMode::Animated, 8, "animated-8", 10.),
    (ProbeMode::Video, 8, "video-8", 16.),
];
thread_local! {
    static PROBE: std::cell::RefCell<Probe> = std::cell::RefCell::new(Probe::new());
}
fn probe_scene(out: &mut Vec<Instance>, ui: &mut Vec<Instance>, level: &Level, aspect: f32) {
    PROBE.with(|cell| {
        let mut p = cell.borrow_mut();
        let now = std::time::Instant::now();
        let mut elapsed = (now - p.start).as_secs_f64();
        while p.phase < PROBE_PHASES.len() && elapsed >= PROBE_PHASES[p.phase].3 {
            let (_, _, name, duration) = PROBE_PHASES[p.phase];
            if !p.intervals.is_empty() {
                let n = p.intervals.len();
                let mean = p.intervals.iter().sum::<f64>() / n as f64;
                let cpu = p.cpu.iter().sum::<f64>() / p.cpu.len().max(1) as f64;
                p.intervals.sort_by(f64::total_cmp);
                let p95 = p.intervals[((n * 95).div_ceil(100) - 1).min(n - 1)];
                eprintln!("ThreadBloomProbe result={name} frames={n} fps={:.3} mean_ms={:.3} p95_ms={p95:.3} cpu_render_ms={cpu:.3}", 1000. / mean, mean);
            }
            p.intervals.clear();
            p.cpu.clear();
            p.last = None;
            p.phase += 1;
            p.start += std::time::Duration::from_secs_f64(duration);
            elapsed = (now - p.start).as_secs_f64();
        }
        if p.phase == PROBE_PHASES.len() {
            if !p.done { eprintln!("ThreadBloomProbe done"); p.done = true; }
            return;
        }
        let (mode, count, name, _) = PROBE_PHASES[p.phase];
        if p.last.is_none() {
            eprintln!("ThreadBloomProbe phase={name}");
        }
        if let Some(last) = p.last {
            if elapsed >= 2. && mode != ProbeMode::Video {
                p.intervals.push((now - last).as_secs_f64() * 1000.);
            }
        }
        p.last = Some(now);
        out.clear();
        let scale = play::spool_scale(level, aspect);
        for i in 0..count {
            let fill = match mode {
                ProbeMode::Clear | ProbeMode::Backdrop | ProbeMode::Board
                | ProbeMode::Hidden | ProbeMode::Bare => 0.,
                ProbeMode::Filled => 0.63,
                ProbeMode::Animated | ProbeMode::Video =>
                    0.02 + 0.96 * ((elapsed as f32 / 4. + i as f32 / 8.).fract()),
            };
            let id = (i % level.palette.len()) as u32;
            out.push(Instance {
                position: [(i as f32 + 0.5 - count as f32 * 0.5) * 1.86 / count as f32, -0.033],
                color: art_rgb(level.palette[id as usize]),
                shape: play::spool_shape(id, scale, aspect, fill),
            });
            if mode == ProbeMode::Video {
                // Diagnostic strands use the same UI segment shader as the
                // game. The fixture keeps eight tips visible for recording.
                let (center, size) = play::layout(aspect);
                let from = [center[0] + size[0] * (i as f32 / 4. - 0.875),
                            center[1] - size[1]];
                let to = out.last().unwrap().position;
                let point = |t: f32| [
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t - 0.023 * (std::f32::consts::PI * t).sin(),
                ];
                for segment in 0..12 {
                    let a = point(segment as f32 / 12.);
                    let b = point((segment + 1) as f32 / 12.);
                    let dx = (b[0] - a[0]) * aspect;
                    let dy = b[1] - a[1];
                    let len = (dx * dx + dy * dy).sqrt();
                    if len > 0.0001 {
                        ui.push(Instance {
                            position: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
                            color: art_rgb(level.palette[id as usize]),
                            shape: [4., len * 0.5 + 0.0015, aspect, dy.atan2(dx)],
                        });
                    }
                }
            }
        }
    });
}
#[derive(Clone, Copy, PartialEq)]
enum ProbeLayer { All, Clear, Backdrop, Board }
fn probe_layer() -> ProbeLayer {
    PROBE.with(|cell| {
        let p = cell.borrow();
        match PROBE_PHASES.get(p.phase).map(|phase| phase.0) {
            Some(ProbeMode::Clear) => ProbeLayer::Clear,
            Some(ProbeMode::Backdrop) => ProbeLayer::Backdrop,
            Some(ProbeMode::Board) => ProbeLayer::Board,
            _ => ProbeLayer::All,
        }
    })
}
fn probe_end(start: std::time::Instant) {
    PROBE.with(|cell| {
        let mut p = cell.borrow_mut();
        if p.phase < PROBE_PHASES.len() && p.start.elapsed().as_secs_f64() >= 2.
            && PROBE_PHASES[p.phase].0 != ProbeMode::Video {
            p.cpu.push(start.elapsed().as_secs_f64() * 1000.);
        }
    });
}
"""


def instrument(renderer):
    start = "    pub(crate) fn render(&mut self, scene: Scene<'_>) {"
    anchor = "        let bare = self"
    present = "        frame.present();"
    assert renderer.count(start) == renderer.count(anchor) == renderer.count(present) == 1
    renderer = renderer.replace(start, start + "\n        let probe_start = std::time::Instant::now();")
    renderer = renderer.replace(anchor, """
        if screen == play::Screen::Playing {
            self.quality.reduced = false;
            probe_scene(&mut self.spool_scratch, &mut instances, level, aspect);
            self.spool_scratch.sort_unstable_by(|a, b| a.shape[3].total_cmp(&b.shape[3]));
        }
""" + anchor)
    layer_anchor = "        let Some(surface) = &self.surface else {\n"
    assert renderer.count(layer_anchor) == 1
    renderer = renderer.replace(layer_anchor, """
        let layer = if screen == play::Screen::Playing { probe_layer() } else { ProbeLayer::All };
""" + layer_anchor)
    # Isolate the clear, backdrop and board passes on the disposable build.
    # Baseline uses the original combined UI draw.
    if "self.backdrop_pipeline" in renderer:
        draw = "            pass.draw(0..6, 0..1);"
        assert renderer.count(draw) == 1
        renderer = renderer.replace(draw, """
            if matches!(layer, ProbeLayer::All | ProbeLayer::Backdrop) {
                pass.draw(0..6, 0..1);
            }""")
        draw = "                pass.draw(0..6, 1..index);"
        assert renderer.count(draw) == 1
        renderer = renderer.replace(draw, """
                if layer == ProbeLayer::All { pass.draw(0..6, 1..index); }""")
    else:
        draw = "                pass.draw(0..6, 0..index);"
        assert renderer.count(draw) == 1
        renderer = renderer.replace(draw, """
                if layer == ProbeLayer::All { pass.draw(0..6, 0..index); }
                else if layer == ProbeLayer::Backdrop { pass.draw(0..6, 0..1); }""")
    for draw in (
        "                pass.draw(0..6, index..index + 1);",
        "                pass.draw(0..6, index + 1..spool_start);",
    ):
        assert renderer.count(draw) == 1
        condition = ("matches!(layer, ProbeLayer::All | ProbeLayer::Board)"
                     if "index..index" in draw else "layer == ProbeLayer::All")
        renderer = renderer.replace(draw, f"                if {condition} {{ {draw.strip()} }}")
    renderer = renderer.replace(present, present + """
        if screen == play::Screen::Playing { probe_end(probe_start); }
""")
    return renderer + "\n" + PROBE


def build():
    game = ROOT / "game.rs"
    paths = [ROOT / name for name in FILES] + [game]
    originals = {p: p.read_text() for p in paths}
    try:
        # A shallow Actions checkout may not contain the pinned baseline.
        if subprocess.run(["git", "cat-file", "-e", BASELINE + "^{commit}"],
                          capture_output=True).returncode:
            subprocess.run(["git", "fetch", "--depth=1", "origin", BASELINE], check=True)
        for version in ("baseline", "optimized"):
            for name in FILES:
                path = ROOT / name
                content = (subprocess.check_output(
                    ["git", "show", f"{BASELINE}:{path.as_posix()}"], text=True)
                    if version == "baseline" else originals[path])
                if name == "renderer.rs":
                    content = instrument(content)
                path.write_text(content)
            source = originals[game]
            start = source.index("    fn transient(&self)")
            end = source.index("\n    }", start)
            game.write_text(source[:start] + "    fn transient(&self) -> bool { true" + source[end:])
            subprocess.run(["cargo", "ndk", "-t", "x86_64", "-o",
                            f"probe/{version}/lib", "build", "-p", "thread-game",
                            "--release", "--lib", "--locked"], check=True)
    finally:
        for path, content in originals.items():
            path.write_text(content)


def measure(version):
    from android_smoke import adb, install, start, tap, PACKAGE, OUT
    assert adb("shell", "getprop", "ro.kernel.qemu").strip() == b"1"
    if version not in ("baseline", "optimized"):
        raise ValueError(version)
    OUT.mkdir(exist_ok=True)
    subprocess.run(["adb", "uninstall", PACKAGE], check=False, capture_output=True)
    install(f"probe-{version}.apk")
    adb("logcat", "-c")
    log = subprocess.Popen(["adb", "logcat", "-v", "raw", "-s", "RustStdoutStderr:I", "*:S"],
                           stdout=subprocess.PIPE)
    recorder = None
    lines = []
    pending = b""
    begin = time.monotonic()
    report = OUT / f"render-{version}.txt"
    try:
        start()
        tap(360, 1296, 0)
        while time.monotonic() - begin < 210:
            ready, _, _ = select.select([log.stdout], [], [], 1)
            if not ready:
                if log.poll() is not None:
                    raise RuntimeError("logcat stopped")
                continue
            data = os.read(log.stdout.fileno(), 65536)
            if not data:
                raise RuntimeError("logcat closed")
            pending += data
            while b"\n" in pending:
                line, pending = pending.split(b"\n", 1)
                text = line.decode(errors="replace")
                if "ThreadBloomProbe" not in text:
                    continue
                lines.append(text)
                print(text, flush=True)
                if any(f"phase={phase}" in text for phase in ("hidden", "filled-8", "video-8")):
                    try:
                        phase = text.split("phase=", 1)[1].strip()
                        (OUT / f"{version}-{phase}-memory.txt").write_bytes(
                            adb("shell", "dumpsys", "meminfo", PACKAGE))
                    except Exception as exc:
                        print(f"Memory sample failed: {exc}", flush=True)
                if "phase=video-8" in text and version == "optimized":
                    recorder = subprocess.Popen(["adb", "shell", "screenrecord",
                        "--time-limit", "12", "--bit-rate", "4000000",
                        "/sdcard/threadbloom-probe-8.mp4"])
                if "ThreadBloomProbe done" in text:
                    break
            else:
                continue
            break
        else:
            raise RuntimeError("Renderer probe timed out")
        if sum("result=" in line for line in lines) != 13:
            raise RuntimeError("Incomplete renderer measurements")
        if recorder:
            if recorder.wait(timeout=30) != 0:
                raise RuntimeError("screenrecord failed")
            adb("pull", "/sdcard/threadbloom-probe-8.mp4", str(OUT / "winding-8.mp4"))
        report.write_text("SwiftShader emulator, synthetic renderer fixture. "
                          "CPU time includes surface acquisition, submit and present. "
                          "GPU time is not measured. Video phase is excluded.\n"
                          + "\n".join(lines) + "\n")
    finally:
        log.terminate()
        log.wait(timeout=10)
        for label, args in (
            ("memory", ("shell", "dumpsys", "meminfo", PACKAGE)),
            ("thermal", ("shell", "dumpsys", "thermalservice")),
            ("battery", ("shell", "dumpsys", "battery")),
        ):
            try:
                (OUT / f"{version}-{label}.txt").write_bytes(adb(*args))
            except Exception as exc:
                print(f"{label} collection failed: {exc}", flush=True)
        adb("shell", "am", "force-stop", PACKAGE)


if __name__ == "__main__":
    if sys.argv[1] == "build":
        build()
    elif sys.argv[1] == "measure":
        measure(sys.argv[2])
    else:
        raise SystemExit("Expected build or measure <baseline|optimized>")
