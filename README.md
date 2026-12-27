# ThreadBloom

An original Android embroidery puzzle. Unravel stitches, wind colored threads onto spools and unlock gates. The game uses a custom Rust engine with wgpu and WGSL. Android is the sole game target.

## Android build

Install JDK 17, Gradle 8.9, Android SDK 35 and NDK 27.2.12479018. Set ANDROID_HOME and ANDROID_NDK_HOME to the installed directories.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p thread-game --release --lib --locked
cd android
gradle :app:assembleDebug
```

The debug APK is under android/app/build/outputs/apk/debug. GitHub Actions also builds a release APK. It is unsigned unless the Android signing secrets are configured as described in android/README.md.

## Play

Tap a bright stitch to unravel it. Full spools leave their slots automatically. Dim stitches are blocked by prerequisites or spool capacity. Use the top controls for reset, undo, levels and RU/EN. Complete levels to unlock the next one. Progress and language are saved on the device.

## Level tools

The CLI and browser editor are development tools. GitHub Pages hosts the editor.

```sh
cargo run -p thread-tools -- validate assets/levels/bloom.json
cargo run -p thread-tools -- solve assets/levels/bloom.json
cargo run -p thread-tools -- generate picture.png level.json 12
cargo run -p thread-tools -- generate picture.png level.json 12 4 3
cargo run -p thread-tools -- analyze level.json 100000
cargo run -p thread-tools -- edit level.json edited.json link 2 1
python3 -m http.server
```

The optional generator arguments set the maximum palette size (1–6) and layer count (1–size). Analyze reports solved, unsolvable or budget_exceeded with a path when available.

Open /web/editor.html when serving the repository locally. The editor imports and exports JSON. CLI editing supports add ID X Y COLOR, remove ID, link ID REQUIRED and unlink ID REQUIRED.

For a debug installation, a validated custom level can be copied into the app's internal data directory as custom-level.json using adb and run-as. Remove that file to return to the bundled levels on the next launch. See android/README.md.

See [Architecture](ARCHITECTURE.md) and [Roadmap](ROADMAP.md). Code and original level data use the MIT license.
