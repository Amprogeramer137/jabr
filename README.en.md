# Jabr

[راهنمای فارسی](README.md) · [Download the latest release](https://github.com/amirHosseinM-7/jabr/releases/latest)

Jabr is a small app for solving equations and inverting functions. It works offline and needs nothing installed. The interface is Persian by default; `--en` switches it to English. Prebuilt binaries cover Windows, macOS, Linux and Android. On phones the history rail becomes an on-demand full-screen view and a built-in math keypad makes touch input easy.

## What it does

- Exact solutions for linear, quadratic, cubic and quartic equations; higher degrees use factoring with a numerical fallback.
- Radical and rational equations, plus systems of linear equations.
- Logarithmic and exponential equations: `log(x) = 2`, `ln(x) + ln(x-1) = ln(2)`, `2^x = 8`, `e^(2x-1) = 7`, `e^x + e^(-x) = 2`.
- Trigonometric equations with general solutions: `sin(x) = 1/2`, `tan(x) = sqrt(3)`, `sin(2x) = 1/2`, `2sin^2(x) - 3sin(x) + 1 = 0`, `sin(x) + cos(x) = 1`.
- Function inversion: linear, quadratic (both branches with domain and range), fractional, power, reciprocal-power, radical and degree-two rational functions.
- Graphs of equations and systems with a grid, axis labels, solution dots and a cursor readout.
- Step-by-step working, history, copy to clipboard, and embedded Persian and math fonts.

## Download

Get your file from the [latest release](https://github.com/amirHosseinM-7/jabr/releases/latest):

| OS | Asset |
| --- | --- |
| Android 8.0+ | `jabr-v…-android.apk` |
| Windows 10/11 (x64) | `jabr-v…-windows-x86_64.zip` |
| macOS Apple Silicon | `jabr-v…-macos-aarch64.tar.gz` |
| macOS Intel | `jabr-v…-macos-x86_64.tar.gz` |
| Linux x86_64 | `jabr-v…-linux-x86_64.tar.gz` |
| Linux aarch64 | `jabr-v…-linux-aarch64.tar.gz` |

`checksums.txt` in the same release has the SHA-256 of every archive.

**Android:** copy `jabr-v…-android.apk` to your phone and open it; allow installation from unknown sources if prompted. The app is fully offline, requests no network permission, and supports Android 8.0 and newer (including Android 15).

**Windows:** extract the ZIP and double-click `jabr.exe`. If SmartScreen complains, choose **More info → Run anyway**. From PowerShell, run `.\jabr.exe` (the `.\` matters).

**macOS:**

```bash
tar -xzf jabr-v…-macos-aarch64.tar.gz
cd jabr-v…-macos-aarch64
xattr -d com.apple.quarantine jabr   # only if Gatekeeper blocks it
./jabr
```

**Linux:**

```bash
tar -xzf jabr-v…-linux-x86_64.tar.gz
cd jabr-v…-linux-x86_64
chmod +x jabr
./jabr
```

A graphical session (X11 or Wayland) is required. Minimal systems may need `libxkbcommon`, `libwayland` and `libx11`.

## Usage

Use the switch at the top of the window to move between **Solve** and **Invert**.

```text
2x + 3 = 11
x^2 - 5x + 6 = 0
sqrt(x + 3) = x - 3
(2x + 1)/(x - 3) = 4
log(x) = 2
e^(2x - 1) = 7
sin(x) = 1/2
sin(x)^2 + cos(x)^2 = 1
x + y = 5; x - y = 1

f(x) = 2x + 3
f(x) = x^2 - 5x + 6
f(x) = sqrt(x + 3)
```

Use `^` or `**` for powers, implicit multiplication (`2x`, `3(x+1)`), and `√` / `²` if you like. Decimals become exact fractions.

Flags: `--en` for English, `--fa` for Persian, `--version`, `--help`.

## Build from source

Stable Rust is all you need:

```bash
git clone https://github.com/amirHosseinM-7/jabr.git
cd jabr
cargo test --locked
cargo run --release
```

### Building the web bundle and Android APK

The same Iced interface also compiles to WebAssembly; the Android build is an offline WebView shell around that bundle (`web/` and `android/`).

```bash
rustup target add wasm32-unknown-unknown

# Web bundle (the script downloads the matching wasm-bindgen automatically)
scripts/build-web.sh

# APK; needs JDK 17, Android SDK (platform 35 and build-tools 35.0.0) and
# ANDROID_HOME or android/local.properties
scripts/build-android.sh
```

Outputs go to `dist/web` and `dist/android`. The layout follows the window width: below 900 px the history rail is replaced by a full-screen history view and a touch math keypad.

Pushing a `v…` tag makes GitHub Actions build all five desktop targets plus the Android APK and attach the archives and `checksums.txt` to the release.
