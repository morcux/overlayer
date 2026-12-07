use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SUPPORTED: bool = cfg!(any(target_os = "macos", windows));

const INTERVAL: Duration = Duration::from_millis(500);
const RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Sampler {
    pub region: Option<[f32; 4]>,
    pub color: Option<[f32; 3]>,
}

pub fn spawn(ctx: egui::Context, shared: Arc<Mutex<Sampler>>) {
    std::thread::spawn(move || {
        let debug = std::env::var_os("OVERLAYER_DEBUG").is_some();
        let mut warned = false;
        loop {
            std::thread::sleep(INTERVAL);
            let Some(region) = shared.lock().unwrap().region else { continue };
            match sample(region) {
                Ok(color) => {
                    if debug {
                        eprintln!("background: {:.2} {:.2} {:.2}", color[0], color[1], color[2]);
                    }
                    shared.lock().unwrap().color = Some(color);
                    ctx.request_repaint();
                }
                Err(e) => {
                    if !warned {
                        eprintln!(
                            "Could not read the background ({e}). On macOS, allow screen recording \
                             for your terminal or overlayer: System Settings → Privacy & Security → \
                             Screen Recording. Using the dark theme for now (T switches it manually)."
                        );
                        warned = true;
                    }
                    std::thread::sleep(RETRY_DELAY);
                }
            }
        }
    });
}

#[cfg(any(target_os = "macos", windows))]
fn sample([fx, fy, fw, fh]: [f32; 4]) -> Result<[f32; 3], String> {
    const PIXEL_STRIDE: usize = 7;

    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let monitor = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or(monitors.first())
        .ok_or("no monitors found")?;
    let mw = monitor.width().map_err(|e| e.to_string())? as f32;
    let mh = monitor.height().map_err(|e| e.to_string())? as f32;

    let x = (fx * mw).clamp(0.0, mw - 2.0) as u32;
    let y = (fy * mh).clamp(0.0, mh - 2.0) as u32;
    let w = ((fw * mw) as u32).clamp(1, mw as u32 - x);
    let h = ((fh * mh) as u32).clamp(1, mh as u32 - y);
    let image = monitor.capture_region(x, y, w, h).map_err(|e| e.to_string())?;

    let (mut r, mut g, mut b, mut count) = (0u64, 0u64, 0u64, 0u64);
    for pixel in image.pixels().step_by(PIXEL_STRIDE) {
        r += pixel[0] as u64;
        g += pixel[1] as u64;
        b += pixel[2] as u64;
        count += 1;
    }
    if count == 0 {
        return Err("empty capture".into());
    }
    let scale = 255.0 * count as f32;
    Ok([r as f32 / scale, g as f32 / scale, b as f32 / scale])
}

#[cfg(not(any(target_os = "macos", windows)))]
fn sample(_region: [f32; 4]) -> Result<[f32; 3], String> {
    Err("not supported on this platform".into())
}
