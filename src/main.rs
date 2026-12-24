// Release builds are pure GUI: no console window pops up on Windows.
// Debug builds keep the console for log output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod render;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use wry::http::{header, Request, Response, StatusCode};
use wry::{DragDropEvent, NewWindowResponse, WebView, WebViewBuilder};

use render::Renderer;

const RELOAD_DEBOUNCE: Duration = Duration::from_millis(200);

#[derive(Debug)]
enum UserEvent {
    /// Message from the page: "ready" | "open"
    Ipc(String),
    /// Files dropped onto the window.
    Drop(Vec<PathBuf>),
    /// The watched file (or its directory) changed.
    Watch,
}

struct App {
    window: Window,
    webview: WebView,
    renderer: Renderer,
    current: Option<PathBuf>,
    allowed_base: Arc<Mutex<Option<PathBuf>>>,
    _watcher: Option<RecommendedWatcher>,
    pending_reload: Option<Instant>,
    proxy: EventLoopProxy<UserEvent>,
}

impl App {
    fn load_file(&mut self, path: &Path, preserve_scroll: bool) {
        let path = match path.canonicalize() {
            Ok(p) => p,
            Err(_) => path.to_path_buf(),
        };
        let markdown = match std::fs::read_to_string(&path) {
            Ok(m) => m,
            Err(e) => {
                let msg = format!("无法读取 {}：{e}", path.display());
                let _ = self
                    .webview
                    .evaluate_script(&format!("window.MDPEEK.showError({})", js_string(&msg)));
                return;
            }
        };
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        if let Ok(mut guard) = self.allowed_base.lock() {
            *guard = Some(base.canonicalize().unwrap_or_else(|_| base.clone()));
        }
        let html = self.renderer.render(&markdown, &base);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "mdpeek".into());
        self.window.set_title(&format!("{name} — mdpeek"));
        let _ = self.webview.evaluate_script(&format!(
            "window.MDPEEK.setContent({title}, {html}, {preserve_scroll})",
            title = js_string(&name),
            html = js_string(&html),
            preserve_scroll = if preserve_scroll { "true" } else { "false" },
        ));
        if self.current.as_deref() != Some(path.as_path()) || self._watcher.is_none() {
            self.watch(&path);
        }
        self.current = Some(path);
    }

    fn watch(&mut self, path: &Path) {
        let dir = match path.parent() {
            Some(d) => d.to_path_buf(),
            None => return,
        };
        let target_name = path.file_name().map(std::ffi::OsStr::to_os_string);
        let proxy = self.proxy.clone();
        let mut watcher = match notify::recommended_watcher(
            move |res: Result<notify::Event, notify::Error>| {
            if let Ok(event) = res {
                let dominated = matches!(
                    event.kind,
                    notify::EventKind::Modify(_) | notify::EventKind::Create(_) | notify::EventKind::Remove(_)
                );
                let matches_target = event.paths.is_empty()
                    || event
                        .paths
                        .iter()
                        .any(|p| p.file_name() == target_name.as_deref());
                if dominated && matches_target {
                    let _ = proxy.send_event(UserEvent::Watch);
                }
            }
        }) {
            Ok(w) => w,
            Err(_) => return,
        };
        // Watch the parent directory: many editors save via rename-swap,
        // which a direct file watch would miss.
        if watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
            self._watcher = Some(watcher);
        }
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown", "mdown", "mkd"])
            .pick_file()
        {
            self.load_file(&path, false);
        }
    }

    fn tick(&mut self) {
        if let Some(t) = self.pending_reload {
            if t.elapsed() >= RELOAD_DEBOUNCE {
                self.pending_reload = None;
                if let Some(path) = self.current.clone() {
                    if path.exists() {
                        self.load_file(&path, true);
                    }
                }
            }
        }
    }
}

fn main() {
    let initial_file = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty());

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("mdpeek")
        .with_inner_size(tao::dpi::LogicalSize::new(1024.0, 768.0))
        .build(&event_loop)
        .expect("failed to create window");

    let renderer = Renderer::new();
    let hl_light = renderer.highlight_css_light();
    let hl_dark = renderer.highlight_css_dark();
    let allowed_base: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let serve_allowed = Arc::clone(&allowed_base);

    let ipc_proxy = proxy.clone();
    let drop_proxy = proxy.clone();

    let builder = WebViewBuilder::new()
        .with_custom_protocol("mdpeek".into(), move |_id, request| {
            serve(request, &hl_light, &hl_dark, &serve_allowed)
        })
        .with_url("mdpeek://localhost/index.html")
        .with_ipc_handler(move |request: Request<String>| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(request.body().clone()));
        })
        .with_drag_drop_handler(move |event| {
            if let DragDropEvent::Drop { paths, .. } = event {
                let _ = drop_proxy.send_event(UserEvent::Drop(paths));
            }
            true
        })
        .with_navigation_handler(|url| {
            if url.starts_with("mdpeek://")
                || url.starts_with("http://mdpeek.localhost")
                || url.starts_with("https://mdpeek.localhost")
                || url.starts_with("about:")
            {
                true
            } else {
                if is_allowed_external_url(&url) {
                    let _ = webbrowser::open(&url);
                }
                false
            }
        })
        .with_new_window_req_handler(|url, _| {
            if is_allowed_external_url(&url) {
                let _ = webbrowser::open(&url);
            }
            NewWindowResponse::Deny
        });

    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window).expect("failed to create webview");
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().expect("no default vbox");
        builder
            .build_gtk(vbox)
            .expect("failed to create webview (is webkit2gtk installed?)")
    };

    let app = Rc::new(RefCell::new(App {
        window,
        webview,
        renderer,
        current: initial_file,
        allowed_base,
        _watcher: None,
        pending_reload: None,
        proxy: proxy.clone(),
    }));

    event_loop.run(move |event, _, control_flow| {
        let mut app = app.borrow_mut();
        match event {
            Event::NewEvents(StartCause::Init) => {
                // If a file was passed on the command line it is loaded as
                // soon as the page signals "ready".
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                app.tick();
                *control_flow = next_flow(&app);
            }
            Event::UserEvent(UserEvent::Ipc(msg)) => match msg.trim() {
                "ready" => {
                    if let Some(path) = app.current.clone() {
                        app.load_file(&path, false);
                    }
                }
                "open" => app.open_dialog(),
                _ => {}
            },
            Event::UserEvent(UserEvent::Drop(paths)) => {
                if let Some(path) = paths.into_iter().find(|p| is_markdown_path(p)) {
                    app.load_file(&path, false);
                }
            }
            Event::UserEvent(UserEvent::Watch) => {
                app.pending_reload = Some(Instant::now());
                *control_flow = ControlFlow::WaitUntil(Instant::now() + RELOAD_DEBOUNCE);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

fn is_allowed_external_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

fn is_markdown_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case("md")
            || e.eq_ignore_ascii_case("markdown")
            || e.eq_ignore_ascii_case("mdown")
            || e.eq_ignore_ascii_case("mkd")
    })
}

fn next_flow(app: &App) -> ControlFlow {
    match app.pending_reload {
        Some(t) => ControlFlow::WaitUntil(t + RELOAD_DEBOUNCE),
        None => ControlFlow::Wait,
    }
}

/// Serve the embedded assets and on-disk images over `mdpeek://`.
fn serve(
    request: Request<Vec<u8>>,
    hl_light: &str,
    hl_dark: &str,
    allowed_base: &Arc<Mutex<Option<PathBuf>>>,
) -> Response<std::borrow::Cow<'static, [u8]>> {
    let path = request.uri().path().to_string();
    let respond = |status: StatusCode, mime: &str, bytes: Vec<u8>| {
        Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, mime)
            .body(bytes)
            .unwrap()
            .map(Into::into)
    };

    if path == "/highlight-light.css" {
        return respond(StatusCode::OK, "text/css", hl_light.as_bytes().to_vec());
    }
    if path == "/highlight-dark.css" {
        return respond(StatusCode::OK, "text/css", hl_dark.as_bytes().to_vec());
    }
    if path == "/img" {
        if let Some(query) = request.uri().query() {
            if let Some(encoded) = query.strip_prefix("p=") {
                if let Ok(decoded) = urlencoding::decode(encoded) {
                    let file = PathBuf::from(decoded.as_ref());
                    if !assets::is_allowed_image(&file) {
                        return respond(StatusCode::FORBIDDEN, "text/plain", b"forbidden".to_vec());
                    }
                    let Ok(canonical_file) = file.canonicalize() else {
                        return respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec());
                    };
                    let allowed = allowed_base.lock().ok().is_some_and(|guard| {
                        guard
                            .as_ref()
                            .is_some_and(|base| canonical_file.starts_with(base))
                    });
                    if !allowed {
                        return respond(StatusCode::FORBIDDEN, "text/plain", b"forbidden".to_vec());
                    }
                    if let Ok(bytes) = std::fs::read(&canonical_file) {
                        return respond(
                            StatusCode::OK,
                            assets::image_mime(&canonical_file),
                            bytes,
                        );
                    }
                }
            }
        }
        return respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec());
    }
    match assets::lookup(&path) {
        Some((mime, bytes)) => respond(StatusCode::OK, mime, bytes.to_vec()),
        None => respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec()),
    }
}

/// Quote a Rust string as a JS string literal (JSON-compatible escaping).
fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_external_url_allowlist() {
        assert!(is_allowed_external_url("https://example.com"));
        assert!(is_allowed_external_url("HTTP://example.com/a"));
        assert!(is_allowed_external_url("mailto:hi@example.com"));
        assert!(!is_allowed_external_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_allowed_external_url("ms-msdt:/id PCWDiagnostic"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
    }

    #[test]
    fn markdown_path_extensions() {
        assert!(is_markdown_path(Path::new("README.md")));
        assert!(is_markdown_path(Path::new("note.MARKDOWN")));
        assert!(is_markdown_path(Path::new("doc.mdown")));
        assert!(is_markdown_path(Path::new("doc.mkd")));
        assert!(!is_markdown_path(Path::new("image.png")));
        assert!(!is_markdown_path(Path::new("noext")));
    }
}
