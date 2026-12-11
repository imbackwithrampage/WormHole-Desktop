//! Which GPU API draws the window. OpenGL unless the user picks wgpu (Vulkan; Metal on
//! macOS) in Settings › Window. The UI is a few thousand 2D triangles that only redraw
//! when something changes, so wgpu brings no visible speedup here, and it was measured
//! at about three times the memory and five times the video memory (issue #42). It's
//! there for drivers whose OpenGL misdraws, or for whoever prefers it.

use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    OpenGl,
    Wgpu,
}

static MODE: OnceLock<Graphics> = OnceLock::new();
static ADAPTER: OnceLock<String> = OnceLock::new();

/// What draws the window (Settings > Window > Graphics). The first three are the same
/// OpenGL drawing on a different GPU, which Windows' own per-app graphics preference
/// picks (what Settings > System > Display > Graphics sets); the fourth is the CPU,
/// through Windows' software Direct3D 12 (WARP), with the effects that need OpenGL
/// off; the last is Vulkan, for drivers whose OpenGL misdraws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graphics {
    /// Windows decides: the integrated GPU on battery, the dedicated one when it's asked for.
    Auto,
    Integrated,
    Dedicated,
    Vulkan,
}

impl Graphics {
    pub const ALL: [Graphics; 4] = [Graphics::Auto, Graphics::Integrated, Graphics::Dedicated, Graphics::Vulkan];

    fn key(self) -> &'static str {
        match self {
            Graphics::Auto => "opengl",
            Graphics::Integrated => "integrated",
            Graphics::Dedicated => "dedicated",
            Graphics::Vulkan => "wgpu",
        }
    }

    fn from_key(key: &str) -> Graphics {
        Graphics::ALL.into_iter().find(|g| g.key() == key).unwrap_or(Graphics::Auto)
    }

    /// The renderer that carries it out.
    pub fn renderer(self) -> Renderer {
        match self {
            Graphics::Vulkan => Renderer::Wgpu,
            _ => Renderer::OpenGl,
        }
    }
}

/// The saved choice.
pub fn mode(data_dir: &Path) -> Graphics {
    Graphics::from_key(std::fs::read_to_string(data_dir.join("renderer")).unwrap_or_default().trim())
}

/// What this run was started with.
pub fn active_mode() -> Graphics {
    *MODE.get().unwrap_or(&Graphics::Auto)
}

/// Save the choice, and set Windows' preference for this program to match, which takes
/// hold the next time it starts.
pub fn set_mode(data_dir: &Path, g: Graphics) -> std::io::Result<()> {
    std::fs::write(data_dir.join("renderer"), g.key())?;
    gpu_preference(g);
    Ok(())
}

/// The GPU the window is drawn on, as the driver names it, once it's up.
pub fn adapter() -> Option<&'static str> {
    ADAPTER.get().map(String::as_str)
}

pub fn set_adapter(name: &str) {
    // OpenGL names it with its bus and instruction set after: "NVIDIA GeForce GTX 1650 Ti/PCIe/SSE2".
    let _ = ADAPTER.set(name.split('/').next().unwrap_or(name).trim().to_owned());
}

/// Windows' "GPU preference" for this program: 1 the integrated GPU, 2 the dedicated
/// one, and none for it to decide.
#[cfg(windows)]
fn gpu_preference(g: Graphics) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    use windows::core::HSTRING;
    let Ok(exe) = std::env::current_exe() else { return };
    let key = HSTRING::from(r"Software\Microsoft\DirectX\UserGpuPreferences");
    let name = HSTRING::from(exe.to_string_lossy().as_ref());
    // SAFETY: the strings outlive the calls, and the data is a UTF-16 string with its end.
    unsafe {
        let value = match g {
            Graphics::Integrated => Some("GpuPreference=1;"),
            Graphics::Dedicated => Some("GpuPreference=2;"),
            _ => None,
        };
        match value {
            Some(v) => {
                let data: Vec<u16> = v.encode_utf16().chain(std::iter::once(0)).collect();
                let err = RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_SZ.0, Some(data.as_ptr().cast()), (data.len() * 2) as u32);
                if err.0 != 0 {
                    log::warn!("renderer: couldn't set Windows' GPU preference ({err:?})");
                }
            }
            None => {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name);
            }
        }
    }
}

#[cfg(not(windows))]
fn gpu_preference(_: Graphics) {}

/// A one-time relaunch after OpenGL could not create a window.
pub const RETRY_FLAG: &str = "--renderer-retry";

pub fn retrying() -> bool {
    std::env::args_os().skip(1).any(|a| a == RETRY_FLAG)
}

/// The relaunch's arguments: this launch's own (a jam link to join, say), without the
/// predecessor's `--after=`, plus the retry flag.
pub fn retry_args(args: impl Iterator<Item = std::ffi::OsString>) -> Vec<String> {
    let mut out: Vec<String> = args.filter_map(|a| a.into_string().ok()).filter(|a| !a.starts_with("--after=")).collect();
    out.push(RETRY_FLAG.into());
    out
}

/// The saved choice; wgpu falls back to OpenGL when no adapter for it answers, since a
/// window that fails to open can't be switched back from inside the app.
pub fn init(data_dir: &Path) -> Renderer {
    let g = if retrying() { Graphics::Vulkan } else { mode(data_dir) };
    let _ = MODE.set(g);
    gpu_preference(g);
    let mut r = g.renderer();
    if r == Renderer::Wgpu && !available() {
        log::warn!("renderer: no {} adapter; drawing with OpenGL", api_name());
        r = Renderer::OpenGl;
    }
    r
}


pub fn save(data_dir: &Path, r: Renderer) -> std::io::Result<()> {
    // Only the fallbacks save this way: a window that wouldn't open goes back to Auto, or on to Vulkan.
    set_mode(data_dir, if r == Renderer::Wgpu { Graphics::Vulkan } else { Graphics::Auto })
}

/// The API wgpu draws through here.
pub fn api_name() -> &'static str {
    if cfg!(target_os = "macos") { "Metal" } else { "Vulkan" }
}

pub fn backends() -> wgpu::Backends {
    if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::VULKAN
    }
}
/// eframe's wgpu settings: only [`backends`], so "Vulkan" never quietly means DX12 or GL.
/// And memory over speed (#154): wgpu's default sets aside big blocks of video memory up
/// front, and eframe's keeps three window-sized images in flight. At a Retina window's
/// size that was over 1.2 GB of video memory, which a Mac counts as the app's own; the
/// UI needs neither.
pub fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = backends();
    let device = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..device(adapter) });
    eframe::egui_wgpu::WgpuConfiguration {
        surface: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

pub fn available() -> bool {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends();
    let instance = wgpu::Instance::new(desc);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() else { return false };
    let adapter = rt.block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()));
    adapter.is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_args_keep_the_launch_and_add_the_flag() {
        let args = ["--after=42", "wormhole://jam/ABC123"].map(std::ffi::OsString::from);
        assert_eq!(super::retry_args(args.into_iter()), ["wormhole://jam/ABC123", super::RETRY_FLAG]);
        assert_eq!(super::retry_args(std::iter::empty()), [super::RETRY_FLAG]);
    }
}
