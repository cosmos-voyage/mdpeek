//! Embedded static assets served over the custom `mdpeek://` protocol.

macro_rules! font {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../assets/fonts/", $name)) as &'static [u8],
        )
    };
}

static FONTS: &[(&str, &[u8])] = &[
    font!("KaTeX_AMS-Regular.woff2"),
    font!("KaTeX_Caligraphic-Bold.woff2"),
    font!("KaTeX_Caligraphic-Regular.woff2"),
    font!("KaTeX_Fraktur-Bold.woff2"),
    font!("KaTeX_Fraktur-Regular.woff2"),
    font!("KaTeX_Main-Bold.woff2"),
    font!("KaTeX_Main-BoldItalic.woff2"),
    font!("KaTeX_Main-Italic.woff2"),
    font!("KaTeX_Main-Regular.woff2"),
    font!("KaTeX_Math-BoldItalic.woff2"),
    font!("KaTeX_Math-Italic.woff2"),
    font!("KaTeX_SansSerif-Bold.woff2"),
    font!("KaTeX_SansSerif-Italic.woff2"),
    font!("KaTeX_SansSerif-Regular.woff2"),
    font!("KaTeX_Script-Regular.woff2"),
    font!("KaTeX_Size1-Regular.woff2"),
    font!("KaTeX_Size2-Regular.woff2"),
    font!("KaTeX_Size3-Regular.woff2"),
    font!("KaTeX_Size4-Regular.woff2"),
    font!("KaTeX_Typewriter-Regular.woff2"),
];

/// Look up an embedded asset by URL path. Returns `(mime, bytes)`.
pub fn lookup(path: &str) -> Option<(&'static str, &'static [u8])> {
    let (mime, bytes): (&str, &[u8]) = match path {
        "/" | "/index.html" => ("text/html", include_bytes!("../assets/index.html")),
        "/app.css" => ("text/css", include_bytes!("../assets/app.css")),
        "/app.js" => ("text/javascript", include_bytes!("../assets/app.js")),
        "/katex.min.css" => ("text/css", include_bytes!("../assets/katex.min.css")),
        "/katex.min.js" => ("text/javascript", include_bytes!("../assets/katex.min.js")),
        "/auto-render.min.js" => (
            "text/javascript",
            include_bytes!("../assets/auto-render.min.js"),
        ),
        "/mermaid.min.js" => (
            "text/javascript",
            include_bytes!("../assets/mermaid.min.js"),
        ),
        _ => {
            let name = path.strip_prefix("/fonts/")?;
            let bytes = FONTS.iter().find(|(n, _)| *n == name)?.1;
            ("font/woff2", bytes)
        }
    };
    Some((mime, bytes))
}

/// Return true only for supported image extensions.
pub fn is_allowed_image(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp" | "ico" | "avif")
    )
}

/// Guess a MIME type for an image file read from disk.
pub fn image_mime(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}
