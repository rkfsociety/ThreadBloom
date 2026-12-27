# ThreadBloom

An original Android embroidery puzzle. Unravel stitches, wind colored threads onto spools and unlock gates. The game runs on a custom Rust, wgpu and WGSL engine in portrait orientation.

## Install

Download [ThreadBloom.apk from the latest release](https://github.com/rkfsociety/ThreadBloom/releases/latest/download/ThreadBloom.apk).

Release notes identify the signing mode. Production builds use the configured release keystore. Until those secrets are configured, CI uses a temporary development signature. Android may require uninstalling an earlier development build before installing a new one. Uninstalling removes local progress.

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

The CLI is an offline development tool.

```sh
cargo run -p thread-tools -- validate assets/levels/bloom.json
cargo run -p thread-tools -- solve assets/levels/bloom.json
cargo run -p thread-tools -- generate picture.png level.json 12 4 3
cargo run -p thread-tools -- analyze level.json 100000
cargo run -p thread-tools -- edit level.json edited.json link 2 1
```

See [Architecture](ARCHITECTURE.md) and [Roadmap](ROADMAP.md). Code and original level data use the MIT license.
