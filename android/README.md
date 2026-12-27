# Android packaging and signing

CI builds a universal APK for ARM64 and x86_64 with JDK 17, Gradle 8.9, SDK 35 and NDK 27.2.12479018. The workflow verifies the APK using apksigner.

## Production signing

Create and securely back up a release keystore. Keep the same key for all updates. Never commit the keystore or passwords. Configure these repository Actions secrets

- ANDROID_KEYSTORE_BASE64
- ANDROID_KEYSTORE_PASSWORD
- ANDROID_KEY_ALIAS
- ANDROID_KEY_PASSWORD

The first secret contains the base64-encoded keystore. CI removes the temporary keystore after building. Pull requests use a temporary debug key. Main builds require all four secrets. The Android emulator checks in-place installation over the latest public APK with a matching certificate, then runs a fresh tutorial, all 64 Bloom taps, a Leaf deadlock, undo and resume before release. Screenshots are retained in the android-screens workflow artifact.

For a local signed release, set THREADBLOOM_KEYSTORE, THREADBLOOM_STORE_PASSWORD, THREADBLOOM_KEY_ALIAS and THREADBLOOM_KEY_PASSWORD before running gradle :app:assembleRelease in android. Set THREADBLOOM_VERSION and THREADBLOOM_VERSION_CODE to override local version defaults.

## Versioning

Main builds use the latest stable version tag. Conventional feat commits increment minor, breaking changes increment major, and other changes increment patch. Android versionCode uses the Actions run number plus 1000. The release contains only ThreadBloom.apk. Old stable releases and tags are removed after the new APK is public and its SHA-256 digest matches the local artifact.

## Development levels

For a session-only import use the launcher shortcut and system picker. For a debug installation, validate the level with thread-tools, then copy it into internal storage and restart the app.

```sh
adb shell "run-as io.github.rkfsociety.threadbloom sh -c 'cat > files/custom-level.json'" < level.json
```

Remove custom-level.json with run-as to return to bundled levels.
