//! WormHole's own Windows installer: the program file installs itself.
//!
//! `WormHole-Setup-<version>.exe` is the app under another name. Run under that name (or
//! with `--setup`) it shows the installer window; the installed copy run with
//! `--uninstall` removes itself. `--silent` does either without a window. The install is
//! for the current user and needs no administrator rights. macOS and Linux package the
//! app their own way, so everything here is Windows only.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

use crate::theme::{self, icon};

const NAME: &str = "WormHole";
const EXE: &str = "wormhole.exe";
/// Beside the installed exe: says this copy was installed (see `update::installed`).
const MARKER: &str = "install.txt";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\WormHole";
const DOCS: [(&str, &str); 3] = [("LICENSE", include_str!("../LICENSE")), ("README.md", include_str!("../README.md")), ("PRIVACY.md", include_str!("../PRIVACY.md"))];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Install,
    Uninstall,
}

/// Run the installer if that's what this launch is for; `true` when it did.
pub fn run_if_asked() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let named_setup = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.to_str()?.to_ascii_lowercase().contains("-setup"))).unwrap_or(false);
    let mode = if has("--uninstall") {
        Mode::Uninstall
    } else if has("--setup") || named_setup {
        Mode::Install
    } else {
        return false;
    };
    if has("--silent") {
        let done = match mode {
            Mode::Install => install(has("--desktop-shortcut"), &|_| {}).map(drop),
            Mode::Uninstall => uninstall(&|_| {}),
        };
        if let Err(e) = done {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
    } else if let Err(e) = window(mode) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    true
}

// ------------------------------------------------------------------ the work

fn install_dir() -> anyhow::Result<PathBuf> {
    let base = directories::BaseDirs::new().ok_or_else(|| anyhow::anyhow!("no home folder"))?;
    Ok(base.data_local_dir().join("Programs").join(NAME))
}

/// The Start menu shortcut (in its own folder, which `appicon` keeps in step with the
/// chosen icon), and the desktop one.
fn shortcuts() -> (Option<PathBuf>, Option<PathBuf>) {
    let start = directories::BaseDirs::new().map(|b| b.data_dir().join(r"Microsoft\Windows\Start Menu\Programs").join(NAME).join(format!("{NAME}.lnk")));
    let desktop = directories::UserDirs::new().and_then(|u| Some(u.desktop_dir()?.join(format!("{NAME}.lnk"))));
    (start, desktop)
}

fn make_shortcut(at: &Path, target: &Path) -> anyhow::Result<()> {
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // SAFETY: COM on this thread (already set up is fine), on an object it owns.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)?;
    }
    Ok(())
}

fn set_text(name: &str, value: &str) -> windows::core::Result<()> {
    let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    // SAFETY: `data` outlives the call and its length is given in bytes.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL_KEY), &HSTRING::from(name), REG_SZ.0, Some(data.as_ptr().cast()), (data.len() * 2) as u32) }.ok()
}

fn set_number(name: &str, value: u32) -> windows::core::Result<()> {
    // SAFETY: four bytes from a value that outlives the call.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL_KEY), &HSTRING::from(name), REG_DWORD.0, Some((&raw const value).cast()), 4) }.ok()
}

/// Copy the app in, add its shortcuts and its Installed apps entry. Returns the exe.
fn install(desktop_shortcut: bool, progress: &dyn Fn(f32)) -> anyhow::Result<PathBuf> {
    let source = std::env::current_exe()?;
    let dir = install_dir()?;
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(EXE);
    progress(0.1);
    let same = std::fs::canonicalize(&source).ok().zip(std::fs::canonicalize(&target).ok()).is_some_and(|(a, b)| a == b);
    if !same {
        let fresh = dir.join("wormhole.new.exe");
        std::fs::copy(&source, &fresh)?;
        progress(0.55);
        // A running copy can't be overwritten, but it can be moved aside.
        let old = dir.join("wormhole.old.exe");
        let _ = std::fs::remove_file(&old);
        if target.exists() {
            std::fs::rename(&target, &old)?;
        }
        std::fs::rename(&fresh, &target)?;
        let _ = std::fs::remove_file(&old);
    }
    for (name, text) in DOCS {
        std::fs::write(dir.join(name), text)?;
    }
    std::fs::write(dir.join(MARKER), env!("CARGO_PKG_VERSION"))?;
    progress(0.7);
    let (start, desktop) = shortcuts();
    if let Some(at) = &start {
        make_shortcut(at, &target)?;
    }
    if desktop_shortcut && let Some(at) = &desktop {
        make_shortcut(at, &target)?;
    }
    progress(0.85);
    let exe = target.display().to_string();
    set_text("DisplayName", NAME)?;
    set_text("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    set_text("Publisher", NAME)?;
    set_text("DisplayIcon", &format!("{exe},0"))?;
    set_text("InstallLocation", &dir.display().to_string())?;
    set_text("UninstallString", &format!("\"{exe}\" --uninstall"))?;
    set_text("QuietUninstallString", &format!("\"{exe}\" --uninstall --silent"))?;
    set_number("EstimatedSize", (std::fs::metadata(&target)?.len() / 1024) as u32)?;
    set_number("NoModify", 1)?;
    set_number("NoRepair", 1)?;
    progress(1.0);
    Ok(target)
}

/// Remove the program, its shortcuts and registry entries. Settings, downloads and
/// sign-ins stay.
fn uninstall(progress: &dyn Fn(f32)) -> anyhow::Result<()> {
    let dir = install_dir()?;
    // Only ever the folder this installer made.
    anyhow::ensure!(dir.join(MARKER).exists(), "WormHole isn't installed in {}", dir.display());
    let (start, desktop) = shortcuts();
    for link in [&start, &desktop].into_iter().flatten() {
        let _ = std::fs::remove_file(link);
    }
    if let Some(folder) = start.as_deref().and_then(Path::parent) {
        let _ = std::fs::remove_dir(folder);
    }
    progress(0.4);
    for key in [UNINSTALL_KEY, r"Software\Classes\wormhole"] {
        // The link protocol only if it opens this copy.
        if key.ends_with("wormhole") && !protocol_is_ours(&dir) {
            continue;
        }
        // SAFETY: deletes one named key of this app's under the current user.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
    }
    progress(0.7);
    for (name, _) in DOCS {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let _ = std::fs::remove_file(dir.join("wormhole.old.exe"));
    let _ = std::fs::remove_file(dir.join(MARKER));
    let exe = dir.join(EXE);
    if std::fs::remove_file(&exe).is_err() && exe.exists() {
        // The running uninstaller: a hidden shell removes it, and the folder if that
        // leaves it empty, a moment after this process has gone.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .raw_arg(format!("/c ping -n 4 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"", exe.display(), dir.display()))
            .creation_flags(CREATE_NO_WINDOW)
            .current_dir(std::env::temp_dir())
            .spawn()?;
    } else {
        let _ = std::fs::remove_dir(&dir);
    }
    progress(1.0);
    Ok(())
}

fn protocol_is_ours(dir: &Path) -> bool {
    use windows::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes.
    let read = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(r"Software\Classes\wormhole\shell\open\command"), None, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len))
    };
    read.is_ok() && String::from_utf16_lossy(&buf).to_lowercase().contains(&dir.display().to_string().to_lowercase())
}

// ------------------------------------------------------------------ the window

enum Step {
    Progress(f32),
    Done(Result<Option<PathBuf>, String>),
}

enum Page {
    Ready,
    Working,
    Done(Option<PathBuf>),
    Failed(String),
}

struct Setup {
    mode: Mode,
    page: Page,
    /// When the page came up, for its entrance.
    since: f64,
    desktop_shortcut: bool,
    progress: f32,
    steps: Option<mpsc::Receiver<Step>>,
}

const SIZE: [f32; 2] = [520.0, 600.0];

fn window(mode: Mode) -> eframe::Result {
    let icon = crate::appicon::get(crate::appicon::CLASSIC).icon_data();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(if mode == Mode::Install { "Install WormHole" } else { "Uninstall WormHole" })
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_decorations(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, persist_window: false, multisampling: 0, depth_buffer: 0, stencil_buffer: 0, ..Default::default() };
    eframe::run_native(
        "wormhole-setup",
        options,
        Box::new(move |cc| {
            theme::install_style(&cc.egui_ctx);
            theme::install_fonts(&cc.egui_ctx, "inter", &[]);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(cc)
                && let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw()
            {
                round_corners(h.hwnd.get() as *mut std::ffi::c_void);
            }
            Ok(Box::new(Setup { mode, page: Page::Ready, since: -1.0, desktop_shortcut: false, progress: 0.0, steps: None }))
        }),
    )
}

/// Windows 11 rounds a window without a frame only when asked.
fn round_corners(hwnd: *mut std::ffi::c_void) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
    let preference = DWMWCP_ROUND;
    // SAFETY: this process's own window; the value and its size.
    let _ = unsafe { DwmSetWindowAttribute(HWND(hwnd), DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const preference).cast(), size_of_val(&preference) as u32) };
}

impl Setup {
    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (mode, desktop, ctx) = (self.mode, self.desktop_shortcut, ctx.clone());
        std::thread::spawn(move || {
            let report = |p: f32| {
                let _ = tx.send(Step::Progress(p));
                ctx.request_repaint();
            };
            let done = match mode {
                Mode::Install => install(desktop, &report).map(Some),
                Mode::Uninstall => uninstall(&report).map(|()| None),
            };
            let _ = tx.send(Step::Done(done.map_err(|e| format!("{e:#}"))));
            ctx.request_repaint();
        });
        self.steps = Some(rx);
        self.page = Page::Working;
        self.since = -1.0;
    }
}

fn button(ui: &mut Ui, rect: Rect, label: &str, enabled: bool) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(("setup", label)), if enabled { Sense::click() } else { Sense::hover() }).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.15);
    let r = rect.shrink(if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 });
    ui.painter().rect_filled(r, r.height() / 2.0, theme::lerp_color(ACCENT, Color32::WHITE, 0.12 * h));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, theme::semibold(15.0), Color32::WHITE);
    resp.clicked()
}

const ACCENT: Color32 = Color32::from_rgb(0xfa, 0x2d, 0x48);

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let light = ctx.system_theme() == Some(egui::Theme::Light);
        theme::set_mode(&ctx, light);
        let (page_fill, ink, dim) = if light {
            (Color32::from_rgb(0xf6, 0xf6, 0xf8), Color32::from_gray(20), Color32::from_gray(105))
        } else {
            (Color32::from_rgb(0x1c, 0x1c, 0x1e), Color32::from_gray(245), Color32::from_gray(155))
        };
        let mut finished = None;
        if let Some(rx) = &self.steps {
            for step in rx.try_iter() {
                match step {
                    Step::Progress(p) => self.progress = p,
                    Step::Done(result) => finished = Some(result),
                }
            }
        }
        // The bar eases toward the real figure, and is seen to fill before moving on.
        let shown = ctx.animate_value_with_time(egui::Id::unique("setup-progress"), self.progress, 0.5);
        if let Some(result) = finished {
            self.page = match result {
                Ok(exe) => Page::Done(exe),
                Err(e) => Page::Failed(e),
            };
            self.steps = None;
            self.since = -1.0;
        }
        let now = ctx.input(|i| i.time);
        if self.since < 0.0 {
            self.since = now;
        }
        let since = self.since;
        let arrive = |i: usize| {
            let t = ((now - since - i as f64 * 0.08) / 0.55).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                ctx.request_repaint();
            }
            1.0 - (1.0 - t).powi(4)
        };

        let screen = ctx.content_rect();
        ui.painter().rect_filled(screen, 0.0, page_fill);
        // The whole window drags, as it has no title bar.
        if ui.interact(screen, ui.scope_id().with("drag"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        // Close, at the top right as Windows has it.
        let corner = Rect::from_min_max(pos2(screen.right() - 46.0, screen.top()), pos2(screen.right(), screen.top() + 32.0));
        let busy = matches!(self.page, Page::Working);
        let close = ui.interact(corner, ui.scope_id().with("close"), if busy { Sense::hover() } else { Sense::click() });
        let hot = close.hovered() && !busy;
        if hot {
            ui.painter().rect_filled(corner, 0.0, Color32::from_rgb(0xc4, 0x2b, 0x1c));
        }
        let cross = Stroke::new(1.0, if hot { Color32::WHITE } else { dim.gamma_multiply(if busy { 0.4 } else { 1.0 }) });
        let c = corner.center();
        ui.painter().line_segment([c - vec2(5.0, 5.0), c + vec2(5.0, 5.0)], cross);
        ui.painter().line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], cross);
        let quit = |ctx: &egui::Context| ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        if close.clicked() {
            quit(&ctx);
        }

        let mid = screen.center().x;
        let text = |ui: &Ui, y: f32, t: f32, s: &str, font: egui::FontId, color: Color32| {
            let mut job = egui::text::LayoutJob::simple(s.to_owned(), font, color.gamma_multiply(t), screen.width() - 80.0);
            job.halign = egui::Align::Center;
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(pos2(mid, y + 16.0 * (1.0 - t)), galley, color);
        };
        let t = arrive(0);
        let mark = crate::appicon::get(crate::appicon::CLASSIC);
        let png = mark.png((144.0 * ctx.pixels_per_point()).ceil() as u32);
        egui::Image::from_bytes(format!("bytes://app-icon/setup-{}.png", png.len()), png)
            .tint(Color32::WHITE.gamma_multiply(t))
            .paint_at(ui, Rect::from_center_size(pos2(mid, screen.top() + 160.0), Vec2::splat(144.0 * (0.86 + 0.14 * t))));

        let action = Rect::from_center_size(pos2(mid, screen.bottom() - 82.0), vec2(280.0, 46.0));
        let installing = self.mode == Mode::Install;
        match &self.page {
            Page::Ready => {
                let title = if installing { "WormHole" } else { "Uninstall WormHole" };
                text(ui, screen.top() + 258.0, arrive(1), title, theme::bold(if installing { 44.0 } else { 32.0 }), ink);
                let sub = if installing {
                    "Your music, in a fast native app."
                } else {
                    "The app and its shortcuts are removed. Your settings, downloads and sign-in stay on this PC."
                };
                text(ui, screen.top() + 322.0, arrive(2), sub, theme::regular(15.0), dim);
                if installing {
                    let t = arrive(3);
                    let row = Rect::from_center_size(pos2(mid, screen.top() + 400.0), vec2(250.0, 32.0));
                    let resp = ui.interact(row, ui.scope_id().with("desktop"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        self.desktop_shortcut = !self.desktop_shortcut;
                    }
                    let on = ctx.animate_bool_with_time(resp.id.with("on"), self.desktop_shortcut, 0.18);
                    let check: Pos2 = pos2(row.left() + 24.0, row.center().y);
                    let square = Rect::from_center_size(check, Vec2::splat(20.0));
                    ui.painter().rect_filled(square, 6.0, ACCENT.gamma_multiply(on * t));
                    ui.painter().rect_stroke(square, 6.0, Stroke::new(1.2, theme::lerp_color(dim, ACCENT, on).gamma_multiply(t)), StrokeKind::Inside);
                    if on > 0.0 {
                        crate::ui::widgets::icon_at(ui, check, icon::CHECK, 14.0, Color32::WHITE.gamma_multiply(on * t));
                    }
                    ui.painter().text(pos2(row.left() + 44.0, row.center().y), Align2::LEFT_CENTER, "Add a desktop shortcut", theme::regular(14.0), ink.gamma_multiply(t));
                }
                if button(ui, action, if installing { "Install" } else { "Uninstall" }, true) {
                    self.start(&ctx);
                }
                let foot = format!("Version {} · GPL-3.0", env!("CARGO_PKG_VERSION"));
                text(ui, screen.bottom() - 40.0, arrive(4), &foot, theme::regular(11.5), dim);
            }
            Page::Working => {
                let title = if installing { "Installing…" } else { "Uninstalling…" };
                text(ui, screen.top() + 268.0, arrive(1), title, theme::semibold(22.0), ink);
                let track = Rect::from_center_size(pos2(mid, screen.top() + 350.0), vec2(300.0, 6.0));
                ui.painter().rect_filled(track, 3.0, dim.gamma_multiply(0.25));
                let mut fill = track;
                fill.set_width((track.width() * shown).max(6.0));
                ui.painter().rect_filled(fill, 3.0, ACCENT);
            }
            Page::Done(exe) => {
                let title = if installing { "WormHole is ready" } else { "WormHole was removed" };
                text(ui, screen.top() + 268.0, arrive(1), title, theme::bold(30.0), ink);
                let sub = if installing { "You'll find it in the Start menu." } else { "Thanks for listening." };
                text(ui, screen.top() + 324.0, arrive(2), sub, theme::regular(15.0), dim);
                if button(ui, action, if installing { "Open WormHole" } else { "Close" }, true) {
                    if let Some(exe) = exe
                        && let Err(e) = std::process::Command::new(exe).spawn()
                    {
                        self.page = Page::Failed(format!("Couldn't open WormHole: {e}"));
                    } else {
                        quit(&ctx);
                    }
                }
            }
            Page::Failed(e) => {
                text(ui, screen.top() + 268.0, arrive(1), "That didn't work", theme::bold(28.0), ink);
                text(ui, screen.top() + 320.0, arrive(2), e, theme::regular(13.5), dim);
                if button(ui, action, "Try Again", true) {
                    self.start(&ctx);
                }
            }
        }
    }
}
