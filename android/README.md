# Android build

Install JDK 17, Gradle 8.9, Android SDK 35 and an NDK. Set ANDROID_HOME and ANDROID_NDK_HOME to the installed directories.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build -p thread-game --release --lib --locked
cd android
gradle :app:assembleDebug
```

The debug APK is under app/build/outputs/apk/debug. Release builds require a separately configured signing key for distribution through Google Play. CI creates an unsigned release APK.
