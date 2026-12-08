//! WhatsTauri — WhatsApp Web in WebKitGTK (no Chromium), made to feel like a native app on
//! Hyprland + Noctalia: no white flash on start, remembers its size, real notifications,
//! drag-and-drop of files, spell checking, a clean right-click menu, and a layout that fits
//! any tile size. WhatsApp's own look is left as it is.
//!
//! Security model: the remote page gets NO Tauri IPC at all (withGlobalTauri=false, no
//! capabilities). Everything native is done from Rust by listening to WebKit signals.

use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Mutex,
    },
    time::Duration,
};

use notify::{RecursiveMode, Watcher};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent},
    window::Color,
    AppHandle, Manager, Theme, Url, UserAttentionType, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

const APP_ID: &str = "io.github.omarmaarouf18.WhatsTauri";
const WA_URL: &str = "https://web.whatsapp.com/";
// WhatsApp officially supports Safari, which is WebKit too, so this is the honest UA to send.
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15";
const BASE_CSS: &str = include_str!("../inject/base.css");
const LAYOUT_JS: &str = include_str!("../inject/layout.js");
// Dev builds only: Ctrl+Shift+F12 saves the page structure (no message text) for layout work.
const INSPECT_JS: &str = include_str!("../inject/inspect.js");
const ICON: &[u8] = include_bytes!("../icons/256x256.png");
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");
const TRAY_UNREAD: &[u8] = include_bytes!("../icons/tray-unread.png");

// WhatsApp Web's own loading-screen colors, so the window never flashes white or black.
const BG_DARK: Color = Color(0x0b, 0x14, 0x1a, 0xff);
const BG_LIGHT: Color = Color(0xfc, 0xf5, 0xeb, 0xff);

thread_local! {
    // WebKit notification objects are GTK-main-thread only; keep them here until clicked/closed.
    static PENDING: RefCell<HashMap<u32, webkit2gtk::Notification>> = RefCell::new(HashMap::new());
}
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static SHOWN_ONCE: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct AppState {
    tray: Mutex<Option<TrayIcon>>,
    unread: Mutex<u32>,
    icon_path: Mutex<Option<PathBuf>>,
    /// Chat title → id of its notification on screen, so a new message replaces it.
    shown: Mutex<HashMap<String, u32>>,
}

// ---------- helpers ----------

fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("whatstauri")
}

/// Yours: never written by the app or the package. Loaded last, so it wins.
fn user_css_path() -> PathBuf {
    config_dir().join("user.css")
}

fn current_css() -> String {
    let user = fs::read_to_string(user_css_path()).unwrap_or_default();
    format!("{BASE_CSS}\n/* ---- user.css ---- */\n{user}")
}

fn apply_css(win: &WebviewWindow) {
    let css = serde_json::to_string(&current_css()).unwrap_or_else(|_| "\"\"".into());
    let js = format!(
        r#"(function(){{
  var s = document.getElementById('whatstauri-style');
  if (!s) {{ s = document.createElement('style'); s.id = 'whatstauri-style';
            (document.head || document.documentElement).appendChild(s); }}
  s.textContent = {css};
}})();"#
    );
    let _ = win.eval(&js);
}

fn is_whatsapp(url: &Url) -> bool {
    match url.scheme() {
        "about" | "blob" | "data" => true,
        "https" | "wss" => url.host_str().is_some_and(|h| {
            h == "whatsapp.com"
                || h.ends_with(".whatsapp.com")
                || h == "whatsapp.net"
                || h.ends_with(".whatsapp.net")
        }),
        _ => false,
    }
}

fn open_external(url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
        let u = url.to_string();
        std::thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(u).stdout(Stdio::null()).stderr(Stdio::null()).status();
        });
    }
}

fn hyprctl(args: &'static [&'static str]) {
    std::thread::spawn(move || {
        let _ = Command::new("hyprctl").args(args).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        SHOWN_ONCE.store(true, Ordering::Relaxed);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    // Hyprland 0.55+ (Lua): focus it even when it is on another workspace. Best effort;
    // GTK's own focus request above covers the usual case.
    hyprctl(&[
        "eval",
        r#"hl.dispatch(hl.dsp.focus({ window = "class:^(io\\.github\\.omarmaarouf18\\.WhatsTauri)$" }))"#,
    ]);
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_main(app);
        }
    }
}

fn is_in_front(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

/// "(3) WhatsApp" -> 3
fn parse_unread(title: &str) -> u32 {
    title
        .trim()
        .strip_prefix('(')
        .and_then(|r| r.split(')').next())
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
}

fn update_unread(app: &AppHandle, n: u32) {
    let state = app.state::<AppState>();
    {
        let mut cur = state.unread.lock().unwrap();
        if *cur == n {
            return;
        }
        *cur = n;
    }
    let tray = state.tray.lock().unwrap().clone();
    if let Some(tray) = tray {
        let bytes = if n > 0 { TRAY_UNREAD } else { TRAY_ICON };
        if let Ok(img) = Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = if n > 0 { format!("WhatsApp — {n} unread") } else { "WhatsApp".into() };
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// Spell-check in the languages the user actually uses: the system language, plus English
/// and Arabic. Languages without an installed dictionary are simply skipped by WebKit.
fn spell_languages() -> Vec<String> {
    let mut langs: Vec<String> = Vec::new();
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let code = v.split(['.', '@']).next().unwrap_or("").to_string();
            if !code.is_empty() && code != "C" && code != "POSIX" {
                langs.push(code);
                break;
            }
        }
    }
    for l in ["en_US", "ar"] {
        if !langs.iter().any(|x| x == l) {
            langs.push(l.into());
        }
    }
    langs
}

// ---------- WebKit wiring ----------

fn wire_webkit(win: &WebviewWindow, app: AppHandle) {
    let _ = win.with_webview(move |pv| {
        use webkit2gtk::{
            CacheModel, ContextMenuAction, ContextMenuExt, ContextMenuItemExt, NotificationExt,
            PermissionRequestExt, SecurityOrigin, SettingsExt, WebContextExt, WebViewExt,
        };
        let wv: webkit2gtk::WebView = pv.inner();

        if let Some(s) = WebViewExt::settings(&wv) {
            s.set_enable_media_stream(true); // mic / camera for calls
            s.set_enable_webrtc(true); // calls
            s.set_enable_mediasource(true); // video playback
            s.set_enable_encrypted_media(true);
            s.set_media_playback_requires_user_gesture(false); // voice notes, ringtones
            s.set_enable_smooth_scrolling(true);
            s.set_enable_back_forward_navigation_gestures(false); // no accidental swipe-back
            s.set_enable_developer_extras(cfg!(debug_assertions)); // right-click → Inspect in dev builds
        }

        if let Some(ctx) = wv.context() {
            // Smaller in-memory caches: we only ever show one site.
            ctx.set_cache_model(CacheModel::DocumentViewer);
            ctx.set_spell_checking_enabled(true);
            let langs = spell_languages();
            let refs: Vec<&str> = langs.iter().map(String::as_str).collect();
            ctx.set_spell_checking_languages(&refs);
            let wa = SecurityOrigin::new("https", "web.whatsapp.com", 0);
            ctx.initialize_notification_permissions(&[&wa], &[]);
            ctx.connect_initialize_notification_permissions(|c| {
                let wa = SecurityOrigin::new("https", "web.whatsapp.com", 0);
                c.initialize_notification_permissions(&[&wa], &[]);
            });
        }

        // Right-click: keep text actions (copy, paste, spelling, copy link/image), drop the
        // browser ones (back, reload, open in new window…) so it feels like an app.
        wv.connect_context_menu(|_, menu, _, _| {
            use ContextMenuAction::*;
            for item in menu.items() {
                let browser_only = matches!(
                    item.stock_action(),
                    GoBack | GoForward | Stop | Reload | OpenLink | OpenLinkInNewWindow
                        | OpenFrameInNewWindow | OpenImageInNewWindow | OpenVideoInNewWindow
                        | OpenAudioInNewWindow | DownloadLinkToDisk | DownloadImageToDisk
                        | DownloadVideoToDisk | DownloadAudioToDisk | EnterVideoFullscreen
                        | MediaPlay | MediaPause | MediaMute | ToggleMediaControls | ToggleMediaLoop
                );
                let inspect = item.stock_action() == InspectElement && !cfg!(debug_assertions);
                if browser_only || inspect {
                    menu.remove(&item);
                }
            }
            menu.n_items() == 0 // nothing left → show no menu at all
        });

        // Grant notifications / mic / camera / screen share — but only to WhatsApp itself.
        wv.connect_permission_request(|wv, req| {
            let ok = wv
                .uri()
                .and_then(|u| Url::parse(u.as_str()).ok())
                .is_some_and(|u| is_whatsapp(&u));
            if ok {
                req.allow();
            } else {
                req.deny();
            }
            true
        });

        // Native notifications via org.freedesktop.Notifications (Noctalia shows them).
        let app_n = app.clone();
        wv.connect_show_notification(move |_, n| {
            // Like any chat app: no popup for the conversation you're looking at.
            if is_in_front(&app_n) {
                n.close();
                return true;
            }
            if let Some(w) = app_n.get_webview_window("main") {
                let _ = w.request_user_attention(Some(UserAttentionType::Informational));
            }
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let title = n.title().map(|s| s.to_string()).unwrap_or_else(|| "WhatsApp".into());
            let body = n.body().map(|s| s.to_string()).unwrap_or_default();
            PENDING.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() > 100 {
                    p.clear();
                }
                p.insert(id, n.clone());
            });
            let state = app_n.state::<AppState>();
            let icon = state
                .icon_path
                .lock()
                .unwrap()
                .clone()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| APP_ID.into());
            let replaces = state.shown.lock().unwrap().get(&title).copied();
            let app_t = app_n.clone();
            std::thread::spawn(move || {
                let mut note = notify_rust::Notification::new();
                note.appname("WhatsApp")
                    .summary(&title)
                    .body(&body)
                    .icon(&icon)
                    .hint(notify_rust::Hint::DesktopEntry(APP_ID.into()))
                    .hint(notify_rust::Hint::Category("im.received".into()))
                    .action("default", "Open");
                if let Some(old) = replaces {
                    note.id(old); // same chat → update the popup instead of stacking a new one
                }
                let Ok(handle) = note.show() else { return };
                app_t.state::<AppState>().shown.lock().unwrap().insert(title.clone(), handle.id());
                let app_w = app_t.clone();
                handle.wait_for_action(move |action| {
                    let clicked = action == "default";
                    if let Ok(mut m) = app_w.state::<AppState>().shown.lock() {
                        m.remove(&title);
                    }
                    let app_m = app_w.clone();
                    let _ = app_w.run_on_main_thread(move || {
                        let n = PENDING.with(|p| p.borrow_mut().remove(&id));
                        if clicked {
                            if let Some(n) = n {
                                n.clicked(); // WhatsApp opens the right chat
                            }
                            show_main(&app_m);
                        }
                    });
                });
            });
            true // handled; don't let WebKit show its own
        });
    });
}

fn watch_user_css(app: AppHandle) {
    let path = user_css_path();
    let Some(dir) = path.parent().map(PathBuf::from) else { return };
    let _ = fs::create_dir_all(&dir);
    let name = path.file_name().map(|n| n.to_owned());
    let mut watcher = match notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if ev.paths.iter().any(|p| p.file_name() == name.as_deref()) {
            let app2 = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(w) = app2.get_webview_window("main") {
                    apply_css(&w);
                }
            });
        }
    }) {
        Ok(w) => w,
        Err(_) => return,
    };
    if watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
        Box::leak(Box::new(watcher)); // lives for the whole process
    }
}

fn write_icon_for_notifications(app: &AppHandle) {
    if let Some(dir) = dirs::data_dir().map(|d| d.join("whatstauri")) {
        let path = dir.join("icon.png");
        if fs::create_dir_all(&dir).is_ok() && fs::write(&path, ICON).is_ok() {
            *app.state::<AppState>().icon_path.lock().unwrap() = Some(path);
        }
    }
}

// ---------- main ----------

fn main() {
    let start_hidden = std::env::args().any(|a| a == "--hidden");

    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // `whatstauri --toggle` from a Hyprland keybind toggles the running instance.
            if args.iter().any(|a| a == "--toggle") {
                toggle_main(app);
            } else {
                show_main(app);
            }
        }))
        .plugin(
            // Remember size and maximized state (Wayland doesn't let apps place windows).
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();
            write_icon_for_notifications(&handle);

            let dl_dir = dirs::download_dir().unwrap_or_else(std::env::temp_dir);

            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(WA_URL.parse()?))
                .title("WhatsApp")
                .inner_size(1100.0, 760.0)
                .min_inner_size(320.0, 360.0)
                .decorations(false) // Hyprland draws borders; no GTK title bar
                .user_agent(USER_AGENT)
                .background_color(BG_DARK)
                .visible(false) // shown after the first paint: no flash
                .disable_drag_drop_handler() // let files dropped from the file manager reach the chat
                .initialization_script(LAYOUT_JS) // in-page only, no system access
                .initialization_script(if cfg!(debug_assertions) { INSPECT_JS } else { "" })
                .on_navigation(|url| {
                    if is_whatsapp(url) {
                        true
                    } else {
                        open_external(url);
                        false
                    }
                })
                .on_new_window(|url, _features| {
                    // target=_blank links → default browser
                    if !is_whatsapp(&url) {
                        open_external(&url);
                    }
                    NewWindowResponse::Deny
                })
                .on_download(move |_wv, ev| {
                    if let DownloadEvent::Requested { url, destination } = ev {
                        let name = destination
                            .file_name()
                            .map(|n| n.to_owned())
                            .or_else(|| {
                                url.path_segments()
                                    .and_then(|mut s| s.next_back().map(|x| x.into()))
                            })
                            .unwrap_or_else(|| "whatsapp-download".into());
                        *destination = dl_dir.join(name);
                    }
                    true
                })
                .on_document_title_changed(|w, title| {
                    update_unread(w.app_handle(), parse_unread(&title));
                })
                .on_page_load(move |w, payload| {
                    if payload.event() == PageLoadEvent::Finished {
                        apply_css(&w);
                        if !start_hidden && !SHOWN_ONCE.load(Ordering::Relaxed) {
                            show_main(w.app_handle());
                        }
                    }
                })
                .build()?;

            // Match the system's light/dark so the first frame has the right color.
            if win.theme().map(|t| t == Theme::Light).unwrap_or(false) {
                let _ = win.set_background_color(Some(BG_LIGHT));
            }

            wire_webkit(&win, handle.clone());

            // Safety net: never leave the user with an invisible window on a slow network.
            if !start_hidden {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(4));
                    if !SHOWN_ONCE.load(Ordering::Relaxed) {
                        let h2 = h.clone();
                        let _ = h.run_on_main_thread(move || show_main(&h2));
                    }
                });
            }

            // Close button / killactive → hide, keep receiving notifications.
            {
                let w = win.clone();
                win.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { api, .. } = e {
                        api.prevent_close();
                        let _ = w.hide();
                    }
                });
            }

            // Tray (StatusNotifierItem → Noctalia's tray widget).
            let toggle = MenuItem::with_id(app, "toggle", "Show or Hide", true, None::<&str>)?;
            let reload = MenuItem::with_id(app, "reload", "Reload", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle, &reload, &quit])?;
            let tray = TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(TRAY_ICON)?)
                .tooltip("WhatsApp")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "toggle" => toggle_main(app),
                    "reload" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.eval("location.reload()");
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            *app.state::<AppState>().tray.lock().unwrap() = Some(tray);

            watch_user_css(handle);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build whatstauri")
        .run(|_app, event| {
            // Keep running when the window is hidden.
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_parsing() {
        assert_eq!(parse_unread("(3) WhatsApp"), 3);
        assert_eq!(parse_unread("(120) WhatsApp"), 120);
        assert_eq!(parse_unread("WhatsApp"), 0);
        assert_eq!(parse_unread(""), 0);
    }

    #[test]
    fn navigation_allowlist() {
        let ok = |s: &str| is_whatsapp(&Url::parse(s).unwrap());
        assert!(ok("https://web.whatsapp.com/"));
        assert!(ok("https://mmg.whatsapp.net/x"));
        assert!(ok("blob:https://web.whatsapp.com/abc"));
        assert!(!ok("https://evilwhatsapp.com/"));
        assert!(!ok("https://example.com/"));
        assert!(!ok("http://web.whatsapp.com/"));
    }

    #[test]
    fn spell_languages_always_include_en_and_ar() {
        let l = spell_languages();
        assert!(l.iter().any(|x| x == "en_US"));
        assert!(l.iter().any(|x| x == "ar"));
    }
}
