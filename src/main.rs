//! Entry point of the Jabr desktop app.
//!
//! Jabr is a Persian-first equation solver and inverse-function tool.  This
//! binary only parses the command-line flags (language selection, version and
//! help) and hands control to the Iced interface in [`jabr::gui`].

#[cfg(not(target_arch = "wasm32"))]
use std::process::ExitCode;

use jabr::gui;
use jabr::i18n::Lang;

/// Web / Android build: there is no command line, so start straight in the
/// Persian-first interface.  The language can still be switched in the app.
#[cfg(target_arch = "wasm32")]
fn main() {
    // Surface Rust panics in the browser / WebView console instead of an
    // opaque `unreachable` trap.
    console_error_panic_hook::set_once();
    let _ = gui::run(Lang::Fa);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("jabr {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    // Persian is the default; --en (or --lang=en) switches the whole app to
    // English, --fa forces Persian back on.
    let mut lang = Lang::Fa;
    for argument in &args {
        if argument == "--en" || argument == "--english" {
            lang = Lang::En;
        } else if argument == "--fa" || argument == "--persian" {
            lang = Lang::Fa;
        } else if let Some(tag) = argument.strip_prefix("--lang=") {
            match Lang::from_tag(tag) {
                Some(parsed) => lang = parsed,
                None => {
                    eprintln!("Unsupported language tag: {tag} (use fa or en)");
                    return ExitCode::FAILURE;
                }
            }
        }
    }

    // On Windows a double-clicked Rust binary also opens a console window.
    // Detach it so users see just the app.
    #[cfg(windows)]
    detach_console();

    match gui::run(lang) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("GUI error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn print_help() {
    println!(
        "Jabr \u{2014} equation & inverse-function solver for Windows, macOS, Linux and Android

Usage:
  jabr                   launch the app in Persian (default)
  jabr --en              launch the app in English
  jabr --fa              force Persian
  jabr --lang=fa|en      pick the language explicitly
  jabr --version         print version
  jabr --help            show this help

Two tools share the window:
  Solve equation   equations, systems and expressions (e.g. x^2 - 5x + 6 = 0)
  Invert function  f(x) = ..., y = ..., inverse(...) or a bare expression
                   (e.g. f(x) = 2x + 3, f(x) = x^2 - 5x + 6, f(x) = 1/x^2)

Running from source: cargo run -- [options]"
    );
}

/// Windows GUI mode: drop the console window that Windows creates for .exe
/// files, so double-clicking the app does not leave a black terminal behind.
#[cfg(windows)]
fn detach_console() {
    unsafe extern "system" {
        fn FreeConsole() -> i32;
    }
    unsafe {
        let _ = FreeConsole();
    }
}
