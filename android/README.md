# Jabr for Android

This directory is a minimal Android wrapper around the WebAssembly build of
the Rust interface.

- `MainActivity.java` hosts a `WebView` that serves the bundled files in
  `app/src/main/assets/web/` on a private `https://jabr.local/` origin through
  `shouldInterceptRequest`. That gives the page a secure origin (so WebAssembly
  streaming and the clipboard work) without ever touching the network.
- The app declares **no `INTERNET` permission** and blocks every host other
  than `jabr.local`.
- `window.AndroidClipboard.copy(text)` is a small JavaScript bridge used by the
  copy button in the answer card.
- The layout adapts to the viewport width: on phones the history rail turns
  into a full-screen history view and a touch math keypad is shown.

## Building

From the repository root:

```bash
scripts/build-android.sh
```

The script builds the web bundle with `scripts/build-web.sh`, copies it into
`app/src/main/assets/web/`, and runs `./gradlew assembleRelease`. The APK is
written to `dist/android/jabr-v<version>-android.apk`.

Requirements:

- JDK 17+
- Android SDK with `platforms;android-35` and `build-tools;35.0.0`
- `ANDROID_HOME` set, or `android/local.properties` containing
  `sdk.dir=/path/to/sdk`
- Rust with the `wasm32-unknown-unknown` target

The Android version name and code are derived from the root `Cargo.toml`, so
they always match the desktop release.

## Signing

`keystore/jabr-release.keystore` is a self-signed PKCS#12 key for this offline
open-source app. It is committed on purpose so GitHub Actions and contributors
produce APKs with the same signature and installed copies can update in place.
The passwords and alias are in `keystore/keystore.properties`. This key does not
protect any service or secret.
