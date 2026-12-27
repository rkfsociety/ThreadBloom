# Android build

Install JDK 17, Gradle 8.9, Android SDK 35 and NDK 27.2.12479018. Set ANDROID_HOME and ANDROID_NDK_HOME.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p thread-game --release --lib --locked
cd android
gradle :app:assembleDebug
```

The debug APK is under app/build/outputs/apk/debug. Release builds require a separately configured signing key for distribution.

## Custom levels on a debug installation

Validate level.json with thread-tools first. On a device with adb and a debuggable installation, copy it into the app's internal data directory, then restart the app.

```sh
adb shell "run-as io.github.rkfsociety.threadbloom sh -c 'cat > custom-level.json'" < level.json
```

Remove custom-level.json with run-as to return to bundled levels. Production builds need an Android document picker for user-facing import.
