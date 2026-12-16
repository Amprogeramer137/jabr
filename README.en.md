# Jabr

[راهنمای فارسی](README.md) · [Download the latest release](https://github.com/amirHosseinM-7/jabr/releases/latest)

Jabr is a small desktop app for solving equations and inverting functions. It works offline and needs nothing installed. The interface is Persian by default; `--en` switches it to English. Prebuilt binaries cover Windows, macOS and Linux.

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
| Windows 10/11 (x64) | `jabr-v…-windows-x86_64.zip` |
| macOS Apple Silicon | `jabr-v…-macos-aarch64.tar.gz` |
| macOS Intel | `jabr-v…-macos-x86_64.tar.gz` |
| Linux x86_64 | `jabr-v…-linux-x86_64.tar.gz` |
| Linux aarch64 | `jabr-v…-linux-aarch64.tar.gz` |

`checksums.txt` in the same release has the SHA-256 of every archive.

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

Pushing a `v…` tag makes GitHub Actions build all five targets and attach the archives plus `checksums.txt` to the release.
