//! "Sign in with Google" (and with Spotify): a small window on the service's own sign-in
//! page in the WebView2 Windows already has. Once the flow lands on the service's site
//! signed in, its session cookies go to the app and the window closes.
//!
//! The window runs in a child process (`wormhole --login <dir>`), so everything the web
//! view took goes back to Windows when it ends, and the app itself never loads it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, GetAvailableCoreWebView2BrowserVersionString, ICoreWebView2, ICoreWebView2_2, ICoreWebView2Controller, ICoreWebView2CookieList,
    ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, GetCookiesCompletedHandler, NavigationCompletedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{E_POINTER, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, GetSystemMetrics, IDC_ARROW, LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN,
    SW_SHOW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use crate::login::{Outcome, Site};

/// Command-line flags that make the binary run only a sign-in window.
pub const FLAG: &str = "--login";
pub const SPOTIFY_FLAG: &str = "--login-spotify";

/// Whether this PC has the WebView2 runtime.
pub fn available() -> bool {
    let mut version = PWSTR::null();
    // SAFETY: an out pointer, whose string is ours to free (`take_pwstr`).
    let ok = unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) }.is_ok();
    ok && !version.is_null() && !take_pwstr(version).is_empty()
}

fn start(site: Site) -> &'static str {
    match site {
        Site::Google => "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F",
        Site::Spotify => "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
    }
}

/// Show the sign-in window in a child process; `done` is called exactly once.
pub fn spawn(site: Site, profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
    let started = std::thread::Builder::new().name("login".into()).spawn(move || {
        let result = std::env::current_exe().and_then(|exe| {
            let mut cmd = std::process::Command::new(exe);
            crate::proxy::pass_to(&mut cmd);
            cmd.arg(if site == Site::Spotify { SPOTIFY_FLAG } else { FLAG })
                .arg(&profile_dir)
                .arg(crate::i18n::current())
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
        });
        let outcome = match result {
            Err(e) => Outcome::Failed(format!("could not start the sign-in window: {e}")),
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout);
                parse_answer(text.lines().last().unwrap_or_default()).unwrap_or_else(|| Outcome::Failed(format!("the sign-in window closed unexpectedly ({})", out.status)))
            }
        };
        // Signed in or not, the web view's profile isn't kept: the app has the cookie.
        crate::login::forget(&profile_dir);
        done(outcome);
    });
    if let Err(e) = started {
        log::error!("couldn't start the sign-in thread: {e}");
    }
}

/// The child's one line of output.
fn parse_answer(line: &str) -> Option<Outcome> {
    if let Some(c) = line.strip_prefix("cookie ") {
        Some(Outcome::Cookie(c.to_owned()))
    } else if let Some(e) = line.strip_prefix("failed ") {
        Some(Outcome::Failed(e.to_owned()))
    } else {
        (line == "cancelled").then_some(Outcome::Cancelled)
    }
}

/// Entry point of the child process: run the window and report on stdout.
pub fn child_main(site: Site, profile_dir: &Path) {
    match run(site, profile_dir) {
        Ok(Some(cookie)) => println!("cookie {cookie}"),
        Ok(None) => println!("cancelled"),
        Err(e) => println!("failed {}", e.to_string().replace('\n', " ")),
    }
}

thread_local! {
    static CONTROLLER: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
}

fn fill(window: HWND) {
    CONTROLLER.with_borrow(|c| {
        if let Some(c) = c {
            let mut r = RECT::default();
            // SAFETY: our own window and controller, on the thread that made both.
            unsafe {
                if GetClientRect(window, &mut r).is_ok() {
                    let _ = c.SetBounds(r);
                }
            }
        }
    });
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_SIZE => fill(window),
        WM_CLOSE => {
            // SAFETY: ends this thread's message loop; the process exits after it.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: passing the message on as it came.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The session in `list`: for Google the `Cookie` header value, for Spotify `sp_dc`'s.
/// `None` while signed out.
fn session(site: Site, list: &ICoreWebView2CookieList) -> windows::core::Result<Option<String>> {
    let mut count = 0;
    let mut pairs = Vec::new();
    // SAFETY: indices below the count, and strings that are ours to free.
    unsafe {
        list.Count(&mut count)?;
        for i in 0..count {
            let cookie = list.GetValueAtIndex(i)?;
            let (mut name, mut value) = (PWSTR::null(), PWSTR::null());
            cookie.Name(&mut name)?;
            cookie.Value(&mut value)?;
            pairs.push(format!("{}={}", take_pwstr(name), take_pwstr(value)));
        }
    }
    Ok(crate::login::parse_pasted(site, &pairs.join("; ")))
}

fn run(site: Site, profile_dir: &Path) -> Result<Option<String>, Box<dyn std::error::Error>> {
    // SAFETY: standard Win32 set-up on this process's only thread.
    let window = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance = GetModuleHandleW(None)?;
        let class = w!("WormHoleSignIn");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: instance.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let scale = GetDpiForSystem() as i32;
        let (w, h) = (500 * scale / 96, 720 * scale / 96);
        let h = h.min(GetSystemMetrics(SM_CYSCREEN) - 60);
        let (mut x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, ((GetSystemMetrics(SM_CYSCREEN) - h) / 2).max(0));
        // Dev hook: off the screen, for a test run that mustn't get in the way.
        if std::env::var_os("YTM_LOGIN_TEST").is_some() {
            x = -3000;
        }
        let title = HSTRING::from(match site {
            Site::Google => crate::tr!("login-youtube"),
            Site::Spotify => crate::tr!("transfer-sign-in-spotify"),
        });
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), class, &title, WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, Some(instance.into()), None)?;
        let _ = ShowWindow(window, SW_SHOW);
        window
    };

    let options = CoreWebView2EnvironmentOptions::default();
    // Google binds a sign-in from a browser that offers device-bound sessions to a key
    // only that browser holds, so a copied cookie stops working after some hours.
    // SAFETY: set before the options are handed to anything.
    unsafe { options.set_additional_browser_arguments(crate::proxy::browser_args()) };
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let folder = HSTRING::from(profile_dir.as_os_str());

    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: strings and options live across the call.
            unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler) }.map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, environment| {
            status?;
            let _ = tx.send(environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )?;
    let environment = rx.recv()??;

    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        // SAFETY: our own window.
        Box::new(move |handler| unsafe { environment.CreateCoreWebView2Controller(window, &handler) }.map_err(webview2_com::Error::WindowsError)),
        Box::new(move |status, controller| {
            status?;
            let _ = tx.send(controller.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )?;
    let controller = rx.recv()??;
    // SAFETY: the controller was just made on this thread.
    let webview: ICoreWebView2 = unsafe { controller.CoreWebView2()? };
    CONTROLLER.set(Some(controller));
    fill(window);

    let found: Rc<RefCell<Option<String>>> = Rc::default();
    let result = found.clone();
    let on_page = NavigationCompletedEventHandler::create(Box::new(move |view, _| {
        let Some(view) = view else { return Ok(()) };
        let mut source = PWSTR::null();
        // SAFETY: an out string that's ours to free.
        unsafe { view.Source(&mut source)? };
        let source = take_pwstr(source);
        if std::env::var_os("YTM_LOGIN_TEST").is_some() {
            // The address alone, without what's in its query.
            eprintln!("loaded {}", source.split('?').next().unwrap_or_default());
            log::info!("sign-in window loaded {}", source.split('?').next().unwrap_or_default());
        }
        if !source.starts_with(site.page()) {
            return Ok(());
        }
        // Landing there signed out also gets here: only a session has the cookie.
        // SAFETY: calls on this thread's web view.
        let cookies = unsafe { view.cast::<ICoreWebView2_2>()?.CookieManager()? };
        let result = result.clone();
        let handler = GetCookiesCompletedHandler::create(Box::new(move |status, list| {
            status?;
            if let Some(list) = list
                && let Some(c) = session(site, &list)?
            {
                *result.borrow_mut() = Some(c);
                // SAFETY: ends this thread's message loop.
                unsafe { PostQuitMessage(0) };
            }
            Ok(())
        }));
        let address = HSTRING::from(site.page());
        // SAFETY: the address lives across the call.
        unsafe { cookies.GetCookies(&address, &handler)? };
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: the handler outlives the registration, which ends with the process.
    unsafe {
        webview.add_NavigationCompleted(&on_page, &mut token)?;
        webview.Navigate(&HSTRING::from(start(site)))?;
    }

    // Dev hook: close after these many seconds.
    if let Some(secs) = std::env::var("YTM_LOGIN_TEST").ok().and_then(|v| v.parse::<u64>().ok()) {
        // SAFETY: only reads this thread's id.
        let thread = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            // SAFETY: posts a quit to the window's thread.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(thread, windows::Win32::UI::WindowsAndMessaging::WM_QUIT, WPARAM(0), LPARAM(0));
            }
        });
    }

    let mut message = MSG::default();
    // SAFETY: the ordinary message loop.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if let Some(c) = CONTROLLER.take() {
            let _ = c.Close();
        }
    }
    Ok(found.take())
}

#[cfg(test)]
mod tests {
    use super::parse_answer;
    use crate::login::Outcome;

    #[test]
    fn the_windows_answers_are_read_and_anything_else_refused() {
        assert!(matches!(parse_answer("cookie SAPISID=x"), Some(Outcome::Cookie(c)) if c == "SAPISID=x"));
        assert!(matches!(parse_answer("cancelled"), Some(Outcome::Cancelled)));
        assert!(matches!(parse_answer("failed no runtime"), Some(Outcome::Failed(e)) if e == "no runtime"));
        assert!(parse_answer("panic").is_none());
    }
}
