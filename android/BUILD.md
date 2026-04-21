# Android Build

## Prerequisites

1. Install Android NDK (via Android Studio or sdkmanager)
2. Install cargo-ndk:
   ```
   cargo install cargo-ndk
   ```
3. Add Android targets:
   ```
   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
   ```

## Build .so libraries

From the repo root:

```bash
cd resonant
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release
```

## Package APK

```bash
cd android
./gradlew assembleRelease
```

The APK will be at `android/app/build/outputs/apk/release/app-release-unsigned.apk`.

## Sign and install

```bash
# Sign (create keystore first if needed)
apksigner sign --ks my-release.jks app-release-unsigned.apk

# Install on connected device
adb install app-release-unsigned.apk
```

## Notes

- Audio files on Android must be in accessible storage. Grant READ_MEDIA_AUDIO permission when prompted.
- The folder picker on Android is not yet implemented — music must be placed in a default path.
- Minimum Android version: 8.0 (API 26).
