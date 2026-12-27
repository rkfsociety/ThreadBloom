# ThreadBloom

An original Android embroidery puzzle. Tap a lit spool in the lower rack. Only the top row starts unlocked. Empty cells expose their four neighbors. Five slots sit between the picture and the fixed rack. Only the bottom row feeds them. One pixel winds one thread, then its column falls. A spool gets its share of unreserved matching threads when selected and disappears when full. Clear the picture before the slots jam. Undo or reset to recover. The game runs on a custom Rust, wgpu and WGSL engine in portrait orientation.

The first level guides three taps using highlighted cells. The level picker
shows previews and unlocks levels in campaign order. Settled taps, unlocked
levels and language are saved locally. Switching levels preserves each
campaign run. Imported levels remain session-only.

## Install

Download [ThreadBloom.apk from the latest release](https://github.com/rkfsociety/ThreadBloom/releases/latest/download/ThreadBloom.apk).

Main releases require the persistent signing key. Android may require uninstalling an earlier development build before installing a new one. Uninstalling removes local progress.

## Custom pictures

Long-press the launcher icon and choose **Import level** on an Android launcher with app shortcuts. Select a JSON file in the system picker. The game reads only that document and plays it for this session. Open Levels to return to the campaign. Imports never unlock campaign levels.

Imports must fit 512 KiB, 1,024 pixels, six colors, 16 gates and 16 prerequisites per stitch or gate. The solver must find a path within 4,096 expanded states. Check with `thread-tools analyze FILE 4096`. Matching bands on the spools and stitches distinguish colors.

## Develop

Install Rust, JDK 17, Gradle 8.9, Android SDK 35 and NDK 27.2.12479018. Set ANDROID_HOME and ANDROID_NDK_HOME.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p thread-game --release --lib --locked
cd android
gradle :app:assembleDebug
```

The debug APK is under android/app/build/outputs/apk/debug. See [Android signing](android/README.md) for release configuration.

## Level tools

From the repository root run `python -m http.server 8000 --bind 127.0.0.1` and open [the editor](http://127.0.0.1:8000/web/editor.html). Edit the rack as comma-separated palette indices or click a cell to paint it. Export JSON and verify it with the CLI. The browser checks structure only. Solver output is a list of zero-based rack positions, counted left to right from the top. Use five slots, at least eight full rows and eight columns, and one thread per pixel. The editor uses cell_size = 1 / picture width. The game assigns spool capacity automatically.

```sh
cargo run -p thread-tools -- validate assets/levels/bloom.json
cargo run -p thread-tools -- solve assets/levels/bloom.json
cargo run -p thread-tools -- generate picture.png level.json 12 4 3
cargo run -p thread-tools -- analyze level.json 100000
cargo run -p thread-tools -- edit level.json edited.json link 2 1
cargo run -p thread-tools -- original harbor harbor.json
cargo run --release -p thread-tools -- stress 100
```

The procedural illustrations and gate layouts are original work in
`crates/thread-tools/src/original.rs`. The rack constructor rejects candidates
without a waiting move or with fewer than one color transition per four cells;
procedural candidates also need a proven immediately losing alternative, while
image candidates must show an immediate loss or pressure on four slots;
it gives up after 64 attempts rather than exporting an uncertified candidate.
Image generation uses the same filter and may reject a simple image or layer
configuration; add colors or dependencies and try again. A verified path is a
constructive witness, not a proof that every move succeeds.

The current campaign artwork is reproducible with `thread-tools original DESIGN
OUTPUT SEED`. In campaign order, the design and seed pairs are harbor/14,
lantern/5, koi/72, garden/19, moonrise/15, mushroom/11, sailfish/7 and
orchid/33. Existing started runs retain their previous layout using the
snapshots under `assets/legacy-levels`; new runs use the revised campaign.
The gold underline marks an exposed key for a still-locked stitch or gate;
pale teal marks another exposed stitch and violet marks a blocked bottom stitch.

See [Architecture](ARCHITECTURE.md) and [Roadmap](ROADMAP.md). Code and original level data use the MIT license.

The `analyze` command reports legal and forced choices, immediately losing
alternatives, slot pressure and waiting steps on a verified solution. Bounded
search also counts winning alternatives, proven dead ends and unexplored
alternatives separately. A forced-planning decision is counted only when every
alternative tap at that particular solution state is proven losing; a state
with any unexplored alternative cannot qualify. The shared budget is consumed
in path and rack order;
unknown alternatives are never counted as safe or dead. The easy/moderate/hard
label is an uncalibrated heuristic based on these path signals, not a prediction
of player performance or proof that a level has no deeper dead ends. The report
marks a solution as trivial when it has no waiting, slot pressure or immediately
losing alternatives. Rack color transitions are a separate diversity signal.
