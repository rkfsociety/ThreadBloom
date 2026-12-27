# ThreadBloom

An original portrait Android embroidery puzzle built with Rust, wgpu and WGSL.
Tap an available spool to move it to a free slot. Spools wind in parallel from
the bottom of the picture. Each pixel is one thread, and the column drops
after each thread. A full spool leaves its slot. Emptying a rack cell unlocks
its orthogonal neighbors. A cell can hold a queue of spools, with its remaining
count shown beside it. Undo and reset are available from the toolbar.

The campaign contains 12 manually selected pictures with several pastel themes.
New levels use equal-capacity spools of at least 30 threads and 5–8 slots.
Short pictures contain 2,304–4,096 threads and 64–72 spools. Larger
pictures contain 16,384 threads and 128 spools. The campaign moves through
easy, medium, hard and nightmare pictures before returning to easy ones.
Dense boards use a texture-backed WGSL renderer with screen-size filtering.
The level picker preserves progress per level. Existing started runs retain
their previous layouts. Imports are session-only.

## Install

Download [ThreadBloom.apk from the latest release](https://github.com/rkfsociety/ThreadBloom/releases/latest/download/ThreadBloom.apk).
Production releases use the persistent Android signing key. Uninstalling the
app removes local progress.

## Custom pictures

Long-press the launcher icon and choose **Import level** on a launcher that
supports app shortcuts. Select a JSON file in the system picker. Imports are
limited to 16 MiB, 16,384 pixels, six colors, 16 gates and 16 prerequisites per
stitch or gate. The solver must find a solution within 4,096 expanded states.
Use `thread-tools solve FILE` to verify a level before importing it.

## Develop

Install Rust, JDK 17, Gradle 8.9, Android SDK 35 and NDK 27.2.12479018.
Set ANDROID_HOME and ANDROID_NDK_HOME.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p thread-game --release --lib --locked
cd android
gradle :app:assembleDebug
```

See [Android signing](android/README.md) for release configuration.

## Level authoring

Run `python -m http.server 8000 --bind 127.0.0.1` from the repository root and
open [the development editor](http://127.0.0.1:8000/web/editor.html). Load an
image to create a dense picture, or import and edit a JSON level. Set the
palette size, picture resolution, theme, difficulty, capacity, slots and queues.
The editor checks structure and dependencies. Verify the exported file with
the CLI. Difficulty is an author label and does not change picture resolution.

```sh
cargo run -p thread-tools -- author picture.png level.json 64 6 32 6 meadow medium
cargo run -p thread-tools -- author picture.png large.json 128 6 128 5 dawn hard
cargo run -p thread-tools -- validate assets/levels/bloom.json
cargo run -p thread-tools -- solve assets/levels/bloom.json
cargo run -p thread-tools -- profile assets/levels/moonrise.json
cargo run -p thread-tools -- analyze level.json 100000
```

Solver output contains zero-based rack cell indices in tap order. Repeated
indices extract the next spool from the same queue. Authored witnesses are
replayed by the solver before acceptance. The `profile` command reports opening
waiting choices, whether the opening can jam, and pressure along the solution.
A solution certifies one
winning path without boosters. The older `generate` and `original` commands
produce legacy layouts for maintaining earlier content.

The first dense campaign was converted with `scripts/prepare_campaign.py`
from `assets/revision-1-levels`. The larger pictures and revised opening
choices were authored with `scripts/prepare_detailed_campaign.py` from
`assets/revision-2-levels`. This offline script requires Pillow, smooths
artwork boundaries, draws picture-specific details, balances colors to whole
spools and constructs a verified rack order. Neither script runs in the game. Original
illustrations and their source generator are in `crates/thread-tools/src/original.rs`.
After changing campaign art, run `python scripts/prepare_previews.py` to refresh
the compact level-picker previews.
Code and original level data use the MIT license.

See [Architecture](ARCHITECTURE.md) and [Roadmap](ROADMAP.md).
