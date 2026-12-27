# ThreadBloom

An original embroidery-unravelling puzzle built with Rust, wgpu and WGSL. Remove stitches in dependency order, fill colored spools and unlock gates. The project includes an original geometric flower level.

## Run

Install Rust with rustup, then run

```sh
cargo run -p thread-game --locked
```

Tap or click a stitch to unravel it. Use the top controls to reset, undo or switch RU/EN. Desktop also supports R, Z and L.

To play an edited level on desktop, pass its path after `--` in the cargo run command. A spool must have enough space for the whole stitch.

## Tools

```sh
cargo run -p thread-tools -- validate assets/levels/bloom.json
cargo run -p thread-tools -- solve assets/levels/bloom.json
cargo run -p thread-tools -- generate picture.png level.json 12
cargo run -p thread-tools -- edit level.json edited.json link 2 1
```

Editing supports add ID X Y COLOR, remove ID, link ID REQUIRED and unlink ID REQUIRED. The browser editor is in web/editor.html. Serve the repository with `python3 -m http.server` and open /web/editor.html.

## Platforms

Windows runs with the desktop command above. For WebAssembly install the wasm32-unknown-unknown target and wasm-bindgen-cli matching Cargo.lock, then run

```sh
cargo build -p thread-game --release --lib --target wasm32-unknown-unknown --locked
wasm-bindgen --target web --out-dir web/pkg target/wasm32-unknown-unknown/release/thread_game.wasm
python3 -m http.server
```

Open /web/ in a WebGPU-capable browser on localhost. GitHub Pages builds the same entry point.

For Android install the Android SDK, NDK, JDK 17 and Gradle 8.9, then follow android/README.md. CI produces platform artifacts. Version tags matching v* publish release artifacts.

See [Architecture](ARCHITECTURE.md) and [Roadmap](ROADMAP.md). All project code and original level data use the MIT license.
