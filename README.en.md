# Jabr

[راهنمای فارسی](README.md) · [Latest release and downloads](https://github.com/amirHosseinM-7/jabr/releases/latest)

**Jabr** is a native desktop app for **exact equation solving** and **function inversion** on **Windows, macOS and Linux**. The interface is Persian by default; pass `--en` for English.

## Features

- Exact solutions for linear, quadratic, cubic and quartic equations, with simplified radicals and decimal approximations
- Higher-degree equations via exact factoring with a high-precision numerical fallback
- Radical and rational equations, plus systems of linear equations
- **Function inversion**: linear, quadratic (two branches with exact domain and range), fractional (Möbius), power functions `a(x-h)^n + k`, reciprocal powers `a/(x-h)^n + k`, simple radicals and degree-two rational functions
- Desktop UI with a **Solve / Invert** mode switch, separate domain and range tiles, and a graph of the function together with its reflection across `y = x`
- Step-by-step working, plots, history (tagged with the mode of each calculation) and copy-to-clipboard
- Persian and mathematical fonts are embedded in the binary — nothing to install
- Proper right-to-left shaping for Persian text
- Fully offline; collects no data

## Downloads

Grab the right archive from the [latest release](https://github.com/amirHosseinM-7/jabr/releases/latest):

| OS | Asset | Notes |
| --- | --- | --- |
| Windows 10/11 (x64) | `jabr-v…-windows-x86_64.zip` | contains `jabr.exe` |
| macOS Apple Silicon | `jabr-v…-macos-aarch64.tar.gz` | M1/M2/M3/M4/M5 |
| macOS Intel | `jabr-v…-macos-x86_64.tar.gz` | or Rosetta 2 on Apple Silicon |
| Linux x86_64 | `jabr-v…-linux-x86_64.tar.gz` | most distributions |
| Linux aarch64 | `jabr-v…-linux-aarch64.tar.gz` | ARM64 boards |

Verify a download with the `checksums.txt` file in the same release.

## Windows guide (detailed)

The Windows build is a single self-contained executable. **You do not need Rust, Python or extra libraries.**

1. Download `jabr-v…-windows-x86_64.zip` from the release page.
2. Right-click it → **Extract All…**, or run
   `Expand-Archive .\jabr-v0.2.0-windows-x86_64.zip -DestinationPath .\jabr` in PowerShell.
3. Open the extracted folder and double-click `jabr.exe`. No console window stays open.

Run it from PowerShell or CMD with:

```powershell
.\jabr.exe              # Persian GUI
.\jabr.exe --en         # English GUI
.\jabr.exe --version
```

Always include the `.\` prefix in PowerShell — otherwise it looks for a command on `PATH` and prints `'jabr.exe' is not recognized`. A full path such as `C:\Users\You\Desktop\jabr\jabr.exe` works too.

| Symptom | Fix |
| --- | --- |
| **Windows protected your PC** (SmartScreen) | The binary is unsigned. Click **More info → Run anyway**. Check its SHA-256 with `Get-FileHash jabr.exe -Algorithm SHA256` and compare with `checksums.txt`. |
| Antivirus quarantine | Unsigned Rust binaries occasionally trigger false positives. After verifying the hash, choose **Allow on device** in Protection history. |
| A black window closes immediately | Run from inside the extracted folder, not directly from the ZIP; avoid very long paths. |
| Missing DLL message | Extract the whole ZIP. The x64 build needs 64-bit Windows 10/11. |

To uninstall, delete the extracted folder — nothing is written to the registry and no service is installed.

## macOS

```bash
tar -xzf jabr-v…-macos-aarch64.tar.gz
cd jabr-v…-macos-aarch64
xattr -d com.apple.quarantine jabr   # if Gatekeeper blocks it
./jabr                               # Persian GUI
./jabr --en                          # English GUI
```

Intel Macs should use the `macos-x86_64` archive.

## Linux

```bash
tar -xzf jabr-v…-linux-x86_64.tar.gz
cd jabr-v…-linux-x86_64
chmod +x jabr
./jabr              # Persian GUI
./jabr --en         # English GUI
```

A graphical session (X11 or Wayland) is needed. Minimal systems may need `libxkbcommon`, `libwayland` and `libx11` packages.

## Build from source

Install stable Rust from [rustup.rs](https://rustup.rs), then:

```bash
git clone https://github.com/amirHosseinM-7/jabr.git
cd jabr
cargo test --locked
cargo run --release
cargo run --release -- --en
```

To cross-build locally:

```bash
rustup target add x86_64-pc-windows-gnu      # needs mingw-w64 linker
cargo build --release --locked --target x86_64-pc-windows-gnu
rustup target add x86_64-unknown-linux-gnu   # needs a Linux cross linker
cargo build --release --locked --target x86_64-unknown-linux-gnu
```

The workflow in `.github/workflows/release.yml` builds natively on all five targets whenever a `v…` tag is pushed.

## Usage

| Flag | Effect |
| --- | --- |
| none | Persian GUI |
| `--en` / `--english` | English GUI |
| `--fa` / `--persian` | Persian (default) |
| `--lang=fa` / `--lang=en` | explicit language |
| `--version`, `-V` | print version |
| `--help`, `-h` | help |

Examples:

```text
# solve an equation
2 + 3 * 4
2x + 3 = 11
x^2 - 5x + 6 = 0
x^3 - 6x^2 + 11x - 6 = 0
x^4 - 5x^2 + 4 = 0
sqrt(x + 3) = x - 3
(2x + 1)/(x - 3) = 4
x + y = 5; x - y = 1

# invert a function
f(x) = 2x + 3
f(x) = x^2 - 5x + 6
f(x) = (2x + 1)/(x - 3)
f(x) = sqrt(x + 3)
f(x) = x^3 + 1
f(x) = 1/x^2
inverse(2x + 3)
y = 3x - 4
```

Syntax: `^` or `**` for powers, implicit multiplication (`2x`, `3(x+1)`), unicode `√` and `²`, and decimals converted to exact fractions.

Use the mode switch at the top of the window to move between **Solve** and **Invert**. Each mode has its own examples, input hint and action button, and the history tags every entry with its mode. In invert mode, `f(x) = …`, `y = …`, `inverse(…)` and even a bare expression such as `2x + 3` are all accepted.

## Project layout

```text
src/
  main.rs          language selection and command-line flags
  gui/
    mod.rs         application state, messages, event loop and main layout
    theme.rs       palette, fonts, styles and RTL layout helpers
    widgets.rs     history rail, input card, answer card and steps
    chart.rs       graph canvas, axes, y = x line and legend
  solver/
    mod.rs         `solve` and `invert` entry points
    engine.rs      step-by-step equation solving engine
    inverse.rs     function inversion engine
    parser.rs      input parsing
    poly.rs        polynomials
    rational.rs    exact rational arithmetic
    surd.rs        radicals
    numeric.rs     numerical fallback
    math.rs        display math tree
  plot.rs          sampling for equation, system, function and inverse graphs
  i18n.rs          Persian/English strings
  mathfmt.rs       typographic math rendering
  metrics.rs       exact text measurement for RTL layout
assets/fonts/      Vazirmatn, JetBrains Mono, STIX Two Math
tests/             integration tests (solver_tests.rs, inverse_tests.rs)
```

## Releases

Pushing a `v…` tag triggers GitHub Actions to build natively on all five targets (Windows x64, macOS ARM/Intel, Linux x64/ARM64), run the tests, and attach the archives plus `checksums.txt` to the tag's release.

---

Jabr is fully offline and collects no data.
