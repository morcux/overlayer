use crate::sampler::{self, Sampler};
use crate::{ALT_LETTER, DEFAULT_OPACITY, FONT_SIZE, HEIGHT, MARGIN, MOVE_STEP, OPACITY_STEP, WIDTH};
use crate::native;
use eframe::egui;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PAGE_SEPARATOR: &str = "---";
const BOTTOM_CLEARANCE: f32 = 60.0;
const TOP_CLEARANCE: f32 = 30.0;
const MIN_ON_SCREEN: f32 = 40.0;
const PADDING_X: i8 = 10;
const PADDING_Y: i8 = 7;
const COUNTER_FONT_SIZE: f32 = 8.0;
const COUNTER_OPACITY: f32 = 0.6;
const LIGHT_TEXT: [f32; 3] = [1.0; 3];
const DARK_TEXT: [f32; 3] = [0.08; 3];
const COLOR_EASING: f32 = 0.2;
const POLL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy)]
enum Action {
    Next,
    Prev,
    Brighter,
    Dimmer,
    Toggle,
    Corner,
    Reload,
    Theme,
    Stagger,
    Down,
    Up,
    Quit,
}

const BINDINGS: [(Code, Action); 14] = [
    (Code::ArrowRight, Action::Next),
    (Code::ArrowLeft, Action::Prev),
    (Code::KeyL, Action::Next),
    (Code::KeyH, Action::Prev),
    (Code::KeyJ, Action::Down),
    (Code::KeyK, Action::Up),
    (Code::ArrowUp, Action::Brighter),
    (Code::ArrowDown, Action::Dimmer),
    (Code::KeyX, Action::Toggle),
    (Code::KeyM, Action::Corner),
    (Code::KeyR, Action::Reload),
    (Code::KeyT, Action::Theme),
    (Code::KeyS, Action::Stagger),
    (Code::KeyQ, Action::Quit),
];

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Auto,
    Dark,
    Light,
}

#[derive(Clone, Copy)]
enum Corner {
    BottomRight,
    BottomLeft,
    TopLeft,
    TopRight,
}

impl Corner {
    fn next(self) -> Self {
        match self {
            Self::BottomRight => Self::BottomLeft,
            Self::BottomLeft => Self::TopLeft,
            Self::TopLeft => Self::TopRight,
            Self::TopRight => Self::BottomRight,
        }
    }

    fn is_right(self) -> bool {
        matches!(self, Self::BottomRight | Self::TopRight)
    }

    fn is_bottom(self) -> bool {
        matches!(self, Self::BottomRight | Self::BottomLeft)
    }
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn rgba(color: [f32; 3], alpha: f32) -> egui::Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    egui::Color32::from_rgba_unmultiplied(byte(color[0]), byte(color[1]), byte(color[2]), byte(alpha))
}

fn luma(color: [f32; 3]) -> f32 {
    0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2]
}

fn parse_pages(text: &str) -> Vec<String> {
    let mut pages = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.trim() == PAGE_SEPARATOR {
            pages.push(std::mem::take(&mut current));
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    pages.push(current);
    pages
        .into_iter()
        .map(|page| page.trim().to_string())
        .filter(|page| !page.is_empty())
        .collect()
}

pub struct Overlay {
    notes_path: PathBuf,
    visible_in_capture: bool,
    auto_theme: bool,
    pages: Vec<String>,
    index: usize,
    opacity: f32,
    hidden: bool,
    corner: Corner,
    offset_y: f32,
    hotkeys: Vec<(u32, Action)>,
    _manager: GlobalHotKeyManager,
    hardened: bool,
    placed: bool,
    theme: Theme,
    stagger: bool,
    sampler: Arc<Mutex<Sampler>>,
    text_color: [f32; 3],
}

impl Overlay {
    pub fn new(ctx: &egui::Context, notes_path: PathBuf, visible_in_capture: bool) -> Self {
        let manager = GlobalHotKeyManager::new().expect("failed to initialize global hotkeys");
        let modifiers = Some(Modifiers::CONTROL | Modifiers::ALT);
        let mut hotkeys = Vec::new();
        for (code, action) in BINDINGS {
            let hotkey = HotKey::new(modifiers, code);
            match manager.register(hotkey) {
                Ok(()) => hotkeys.push((hotkey.id(), action)),
                Err(e) => eprintln!("Hotkey {code:?} was not registered: {e}"),
            }
        }

        let auto_theme = sampler::SUPPORTED && !visible_in_capture;
        let mut overlay = Self {
            notes_path,
            visible_in_capture,
            auto_theme,
            pages: Vec::new(),
            index: 0,
            opacity: DEFAULT_OPACITY,
            hidden: false,
            corner: Corner::BottomRight,
            offset_y: 0.0,
            hotkeys,
            _manager: manager,
            hardened: false,
            placed: false,
            theme: if auto_theme { Theme::Auto } else { Theme::Dark },
            stagger: true,
            sampler: Arc::new(Mutex::new(Sampler::default())),
            text_color: LIGHT_TEXT,
        };
        if auto_theme {
            native::ensure_capture_permission();
            sampler::spawn(ctx.clone(), overlay.sampler.clone());
        }
        overlay.load();
        overlay
    }

    fn load(&mut self) {
        self.pages = match std::fs::read_to_string(&self.notes_path) {
            Ok(text) => parse_pages(&text),
            Err(e) => vec![format!("Could not read {}:\n{e}", self.notes_path.display())],
        };
        if self.pages.is_empty() {
            self.pages.push("(the file is empty)".into());
        }
        self.index = self.index.min(self.pages.len() - 1);
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Next => self.index = (self.index + 1).min(self.pages.len() - 1),
            Action::Prev => self.index = self.index.saturating_sub(1),
            Action::Brighter => self.opacity = (self.opacity + OPACITY_STEP).min(1.0),
            Action::Dimmer => self.opacity = (self.opacity - OPACITY_STEP).max(OPACITY_STEP),
            Action::Toggle => self.hidden = !self.hidden,
            Action::Corner => {
                self.corner = self.corner.next();
                self.offset_y = 0.0;
                self.placed = false;
            }
            Action::Down => self.shift(MOVE_STEP),
            Action::Up => self.shift(-MOVE_STEP),
            Action::Reload => self.load(),
            Action::Stagger => self.stagger = !self.stagger,
            Action::Theme => {
                self.theme = match self.theme {
                    Theme::Auto => Theme::Dark,
                    Theme::Dark => Theme::Light,
                    Theme::Light if self.auto_theme => Theme::Auto,
                    Theme::Light => Theme::Dark,
                }
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    fn shift(&mut self, delta: f32) {
        self.offset_y += delta;
        self.placed = false;
    }

    fn place(&mut self, ctx: &egui::Context) {
        let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) else {
            return;
        };
        let x = if self.corner.is_right() { monitor.x - WIDTH - MARGIN } else { MARGIN };
        let base = if self.corner.is_bottom() {
            monitor.y - HEIGHT - MARGIN - BOTTOM_CLEARANCE
        } else {
            MARGIN + TOP_CLEARANCE
        };
        let y = (base + self.offset_y).clamp(MIN_ON_SCREEN - HEIGHT, monitor.y - MIN_ON_SCREEN);
        self.offset_y = y - base;
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        self.placed = true;
    }

    fn handle_hotkeys(&mut self, ctx: &egui::Context) {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            if let Some(&(_, action)) = self.hotkeys.iter().find(|(id, _)| *id == event.id) {
                self.perform(ctx, action);
            }
        }
    }

    fn report_region(&self, ctx: &egui::Context) {
        let (rect, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        if let (Some(r), Some(m)) = (rect, monitor) {
            self.sampler.lock().unwrap().region =
                Some([r.min.x / m.x, r.min.y / m.y, r.width() / m.x, r.height() / m.y]);
        }
    }

    fn target_text_color(&self) -> [f32; 3] {
        match self.theme {
            Theme::Dark => LIGHT_TEXT,
            Theme::Light => DARK_TEXT,
            Theme::Auto => {
                let background = self.sampler.lock().unwrap().color.unwrap_or([0.0; 3]);
                if luma(background) > 0.5 { DARK_TEXT } else { LIGHT_TEXT }
            }
        }
    }

    fn text_job(&self) -> egui::text::LayoutJob {
        let font = egui::FontId::proportional(FONT_SIZE);
        let bright = rgba(self.text_color, self.opacity);
        let dim = rgba(self.text_color, self.opacity * ALT_LETTER);
        let format = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
        let page = &self.pages[self.index];

        let mut job = egui::text::LayoutJob::default();
        if !self.stagger {
            job.append(page, 0.0, format(bright));
            return job;
        }
        let mut letter = 0usize;
        let mut buf = [0u8; 4];
        for ch in page.chars() {
            let color = if ch.is_alphanumeric() {
                letter += 1;
                if letter % 2 == 0 { dim } else { bright }
            } else {
                letter = 0;
                bright
            };
            job.append(ch.encode_utf8(&mut buf), 0.0, format(color));
        }
        job
    }
}

impl eframe::App for Overlay {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.hardened {
            native::harden(frame, self.visible_in_capture);
            self.hardened = true;
        }
        self.handle_hotkeys(ctx);
        if !self.placed {
            self.place(ctx);
        }
        self.report_region(ctx);
        self.text_color = lerp(self.text_color, self.target_text_color(), COLOR_EASING);
        ctx.request_repaint_after(POLL_INTERVAL);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.hidden {
            return;
        }
        let layout = if self.corner.is_bottom() {
            egui::Layout::bottom_up(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(PADDING_X, PADDING_Y))
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 2.0 * PADDING_X as f32);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.label(self.text_job());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            let counter = format!("{}/{}", self.index + 1, self.pages.len());
                            ui.label(
                                egui::RichText::new(counter)
                                    .size(COUNTER_FONT_SIZE)
                                    .color(rgba(self.text_color, self.opacity * COUNTER_OPACITY)),
                            );
                        });
                    });
                });
        });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}
