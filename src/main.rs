#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod native;
mod sampler;

use eframe::egui;
use std::path::{Path, PathBuf};

const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 280.0;
const MARGIN: f32 = 24.0;
const MOVE_STEP: f32 = 40.0;
const FONT_SIZE: f32 = 11.0;
const DEFAULT_OPACITY: f32 = 0.12;
const OPACITY_STEP: f32 = 0.03;
const ALT_LETTER: f32 = 0.35;

const NOTES_FILE: &str = "notes.md";
const VISIBLE_FLAG: &str = "--visible";
const FOREGROUND_FLAG: &str = "--foreground";

fn default_notes_path() -> PathBuf {
    let here = PathBuf::from(NOTES_FILE);
    if here.exists() {
        return here;
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(NOTES_FILE)))
        .filter(|path| path.exists())
        .unwrap_or(here)
}

#[cfg(unix)]
fn detach(path: &Path, visible: bool) -> bool {
    use std::io::IsTerminal;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    const DETACHED_ENV: &str = "OVERLAYER_DETACHED";

    if std::env::var_os(DETACHED_ENV).is_some() || !std::io::stdin().is_terminal() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let log_path = std::env::temp_dir().join("overlayer.log");
    let Ok(log) = std::fs::File::create(&log_path) else { return false };
    let Ok(log_err) = log.try_clone() else { return false };

    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut cmd = Command::new(exe);
    cmd.arg(&path)
        .env(DETACHED_ENV, "1")
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log_err);
    if visible {
        cmd.arg(VISIBLE_FLAG);
    }
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    match cmd.spawn() {
        Ok(child) => {
            println!(
                "overlayer is running in the background (PID {}). You can close the terminal.",
                child.id()
            );
            println!("Quit: Ctrl+Alt+Q (⌃⌥Q on macOS). Log: {}", log_path.display());
            true
        }
        Err(e) => {
            eprintln!("Could not detach from the terminal ({e}), staying in the foreground.");
            false
        }
    }
}

#[cfg(not(unix))]
fn detach(_path: &Path, _visible: bool) -> bool {
    false
}

fn main() -> eframe::Result {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let visible = args.iter().any(|a| a == VISIBLE_FLAG);
    let foreground = args.iter().any(|a| a == FOREGROUND_FLAG);
    args.retain(|a| a != VISIBLE_FLAG && a != FOREGROUND_FLAG);
    let path = args.first().map(PathBuf::from).unwrap_or_else(default_notes_path);

    if !foreground && detach(&path, visible) {
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("overlayer")
            .with_inner_size([WIDTH, HEIGHT])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_has_shadow(false)
            .with_taskbar(false)
            .with_active(false)
            .with_mouse_passthrough(true)
            .with_window_level(egui::WindowLevel::AlwaysOnTop),
        ..Default::default()
    };
    eframe::run_native(
        "overlayer",
        options,
        Box::new(move |cc| Ok(Box::new(app::Overlay::new(&cc.egui_ctx, path, visible)))),
    )
}
