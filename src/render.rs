//! Markdown -> HTML rendering: comrak (GFM) + syntect highlighting,
//! with mermaid blocks and TeX math passed through for client-side rendering.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use comrak::adapters::SyntaxHighlighterAdapter;
use comrak::nodes::{AstNode, NodeValue};
use comrak::{format_html_with_plugins, parse_document, Arena, Options, Plugins};
use syntect::highlighting::ThemeSet;
use syntect::html::{css_for_theme_with_class_style, ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

pub struct Renderer {
    theme_set: ThemeSet,
    highlighter: SyntectAdapter,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();
        Self {
            highlighter: SyntectAdapter { syntax_set },
            theme_set,
        }
    }

    /// CSS for the light code theme, generated once and served to the webview.
    pub fn highlight_css_light(&self) -> String {
        self.highlight_css("InspiredGitHub")
    }

    /// CSS for the dark code theme.
    pub fn highlight_css_dark(&self) -> String {
        self.highlight_css("base16-ocean.dark")
    }

    fn highlight_css(&self, theme: &str) -> String {
        match self.theme_set.themes.get(theme) {
            Some(t) => css_for_theme_with_class_style(t, ClassStyle::Spaced)
                .unwrap_or_default(),
            None => String::new(),
        }
    }

    /// Render `markdown` to an HTML fragment. `base_dir` is used to resolve
    /// relative image paths so the webview can fetch them via `mdpeek://img`.
    pub fn render(&self, markdown: &str, base_dir: &Path) -> String {
        let mut options = Options::default();
        options.extension.strikethrough = true;
        options.extension.table = true;
        options.extension.tasklist = true;
        options.extension.autolink = true;
        options.extension.footnotes = true;
        options.extension.superscript = true;
        options.extension.header_ids = Some(String::new());
        // Allow raw HTML blocks (needed for the mermaid placeholder divs and
        // real-world documents that embed HTML).
        options.render.unsafe_ = true;

        // Pre-pass 1: hoist mermaid fenced blocks into raw HTML divs so the
        // highlighter and comrak leave them alone.
        let markdown = hoist_mermaid_blocks(markdown);

        // Pre-pass 2: shield TeX math spans from the markdown parser (which
        // would otherwise eat `_` and `*` inside formulas). Restored below.
        let (markdown, math_spans) = shield_math(&markdown);

        let arena = Arena::new();
        let root = parse_document(&arena, &markdown, &options);
        rewrite_image_urls(root, base_dir);

        let mut plugins = Plugins::default();
        plugins.render.codefence_syntax_highlighter = Some(&self.highlighter);

        let mut buf: Vec<u8> = Vec::new();
        if format_html_with_plugins(root, &options, &mut buf, &plugins).is_err() {
            return String::from("<p><em>failed to render document</em></p>");
        }
        let mut html = String::from_utf8_lossy(&buf).into_owned();

        // Restore math spans. Escaped for HTML; KaTeX reads textContent.
        for (i, span) in math_spans.iter().enumerate() {
            html = html.replace(&math_placeholder(i), &html_escape(span));
        }
        html
    }
}

struct SyntectAdapter {
    syntax_set: SyntaxSet,
}

impl SyntaxHighlighterAdapter for SyntectAdapter {
    fn write_highlighted(
        &self,
        output: &mut dyn Write,
        lang: Option<&str>,
        code: &str,
    ) -> std::io::Result<()> {
        let syntax = lang
            .and_then(|l| {
                let l = l.trim();
                (!l.is_empty()).then(|| self.syntax_set.find_syntax_by_token(l))
            })
            .flatten()
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());
        let mut gen = ClassedHTMLGenerator::new_with_class_style(
            syntax,
            &self.syntax_set,
            ClassStyle::Spaced,
        );
        for line in LinesWithEndings::from(code) {
            let _ = gen.parse_html_for_line_which_includes_newline(line);
        }
        write!(output, "{}", gen.finalize())
    }

    fn write_pre_tag(
        &self,
        output: &mut dyn Write,
        _attributes: HashMap<String, String>,
    ) -> std::io::Result<()> {
        write!(output, "<pre>")
    }

    fn write_code_tag(
        &self,
        output: &mut dyn Write,
        _attributes: HashMap<String, String>,
    ) -> std::io::Result<()> {
        write!(output, "<code>")
    }
}

/// Replace ```mermaid fenced blocks with `<div class="mermaid">` raw HTML.
fn hoist_mermaid_blocks(markdown: &str) -> Cow<'_, str> {
    if !markdown.contains("mermaid") {
        return Cow::Borrowed(markdown);
    }
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    loop {
        // Find an opening fence like ```mermaid or ~~~mermaid
        let Some(open) = find_mermaid_fence(rest) else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..open.start]);
        let fence = open.fence_char;
        let body_start = open.body_start;
        // Closing fence: a line consisting of >= fence_len fence chars.
        let body = &rest[body_start..];
        let mut close_end = body.len();
        let mut block_body_end = body.len();
        let mut line_start = 0;
        for line in body.split_inclusive('\n') {
            let trimmed = line.trim_end();
            if !trimmed.is_empty()
                && trimmed.chars().all(|c| c == fence)
                && trimmed.len() >= open.fence_len
            {
                block_body_end = line_start;
                close_end = line_start + line.len();
                break;
            }
            line_start += line.len();
        }
        let code = &body[..block_body_end];
        out.push_str("<div class=\"mermaid\">");
        out.push_str(&html_escape(code));
        out.push_str("</div>\n");
        rest = &body[close_end..];
    }
    Cow::Owned(out)
}

struct FenceMatch {
    start: usize,
    body_start: usize,
    fence_char: char,
    fence_len: usize,
}

fn find_mermaid_fence(s: &str) -> Option<FenceMatch> {
    let mut offset = 0;
    for line in s.split_inclusive('\n') {
        let trimmed = line.trim_end();
        let (fence_char, fence_len) = if let Some(rest) = trimmed.strip_prefix("```") {
            ('`', 3 + rest.chars().take_while(|&c| c == '`').count())
        } else if let Some(rest) = trimmed.strip_prefix("~~~") {
            ('~', 3 + rest.chars().take_while(|&c| c == '~').count())
        } else {
            offset += line.len();
            continue;
        };
        let info = trimmed[fence_len..].trim();
        if info.eq_ignore_ascii_case("mermaid") {
            return Some(FenceMatch {
                start: offset,
                body_start: offset + line.len(),
                fence_char,
                fence_len,
            });
        }
        offset += line.len();
    }
    None
}

const MATH_PLACEHOLDER: &str = "mdpeekmath";

fn math_placeholder(i: usize) -> String {
    format!("{MATH_PLACEHOLDER}{i}x")
}

/// Pull `$...$`, `$$...$$`, `\(...\)`, and `\[...\]` spans out of the source
/// so comrak cannot mangle them; placeholders are plain alphanumerics and
/// survive parsing.
fn shield_math(markdown: &str) -> (Cow<'_, str>, Vec<String>) {
    if !markdown.contains('$') && !markdown.contains("\\(") && !markdown.contains("\\[") {
        return (Cow::Borrowed(markdown), Vec::new());
    }
    let bytes = markdown.as_bytes();
    let mut spans: Vec<String> = Vec::new();
    let mut out = String::with_capacity(markdown.len());
    let mut i = 0;
    let mut in_fence = false;
    let mut fence_len = 0usize;
    while i < bytes.len() {
        // Track fenced code blocks and inline code spans; math inside must not be touched.
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if run >= 3 && line_start(bytes, i) {
                if !in_fence {
                    in_fence = true;
                    fence_len = run;
                } else if run >= fence_len {
                    in_fence = false;
                    fence_len = 0;
                }
                out.push_str(&markdown[i..i + run]);
                i += run;
                continue;
            }
            if !in_fence {
                if let Some(end) = find_inline_code_end(bytes, i, run) {
                    out.push_str(&markdown[i..end]);
                    i = end;
                    continue;
                }
                out.push_str(&markdown[i..i + run]);
                i += run;
                continue;
            }
            out.push_str(&markdown[i..i + run]);
            i += run;
            continue;
        }
        if !in_fence && bytes[i] == b'\\' {
            match bytes.get(i + 1) {
                Some(b'$') => {
                    out.push_str("\\$");
                    i += 2;
                    continue;
                }
                Some(b'(') => {
                    if let Some(end) = find_latex_end(markdown, i + 2, b')', false) {
                        spans.push(markdown[i..end].to_string());
                        out.push_str(&math_placeholder(spans.len() - 1));
                        i = end;
                        continue;
                    }
                }
                Some(b'[') => {
                    if let Some(end) = find_latex_end(markdown, i + 2, b']', true) {
                        spans.push(markdown[i..end].to_string());
                        out.push_str(&math_placeholder(spans.len() - 1));
                        i = end;
                        continue;
                    }
                }
                _ => {}
            }
        }
        if bytes[i] == b'$' && !in_fence {
            let display = bytes.get(i + 1) == Some(&b'$');
            let start = i;
            let mut j = i + if display { 2 } else { 1 };
            let mut closed = false;
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    j += 1;
                    if let Some(ch) = markdown[j..].chars().next() {
                        j += ch.len_utf8();
                    }
                    continue;
                }
                if bytes[j] == b'$' {
                    if display {
                        if bytes.get(j + 1) == Some(&b'$') {
                            j += 2;
                            closed = true;
                            break;
                        }
                    } else {
                        // Inline math: no newline allowed before closing.
                        if !markdown[start + 1..j].contains('\n') {
                            j += 1;
                            closed = true;
                        }
                        break;
                    }
                }
                j += 1;
            }
            if closed {
                spans.push(markdown[start..j].to_string());
                out.push_str(&math_placeholder(spans.len() - 1));
                i = j;
                continue;
            }
        }
        // Copy one full char (may be multi-byte UTF-8).
        let c = markdown[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    if spans.is_empty() {
        (Cow::Borrowed(markdown), spans)
    } else {
        (Cow::Owned(out), spans)
    }
}

fn find_inline_code_end(bytes: &[u8], start: usize, run: usize) -> Option<usize> {
    let mut j = start + run;
    while j < bytes.len() {
        if bytes[j] == b'`' {
            let close_run = bytes[j..].iter().take_while(|&&b| b == b'`').count();
            if close_run == run {
                return Some(j + close_run);
            }
            j += close_run;
            continue;
        }
        j += 1;
    }
    None
}

fn find_latex_end(markdown: &str, start: usize, close_char: u8, allow_newline: bool) -> Option<usize> {
    let bytes = markdown.as_bytes();
    let mut j = start;
    while j < bytes.len() {
        if !allow_newline && bytes[j] == b'\n' {
            return None;
        }
        if bytes[j] == b'\\' {
            if bytes.get(j + 1) == Some(&close_char) {
                return Some(j + 2);
            }
            j += 1;
            if let Some(ch) = markdown[j..].chars().next() {
                j += ch.len_utf8();
            }
            continue;
        }
        let ch = markdown[j..].chars().next().unwrap();
        j += ch.len_utf8();
    }
    None
}

fn line_start(bytes: &[u8], i: usize) -> bool {
    i == 0 || bytes[i - 1] == b'\n'
}

/// Point relative image URLs at the `img?p=` endpoint so the webview's
/// custom protocol can serve them from disk.
fn rewrite_image_urls<'a>(root: &'a AstNode<'a>, base_dir: &Path) {
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        if let NodeValue::Image(ref mut link) = data.value {
            link.url = rewrite_image_url(&link.url, base_dir);
        }
    }
}

fn rewrite_image_url(url: &str, base_dir: &Path) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:")
        || lower.starts_with("img?")
    {
        return url.to_string();
    }
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    let decoded = urlencoding::decode(clean).unwrap_or(Cow::Borrowed(clean));
    let path = PathBuf::from(decoded.as_ref());
    let abs = if path.is_absolute() {
        path
    } else {
        base_dir.join(path)
    };
    let abs = abs.canonicalize().unwrap_or(abs);
    format!("img?p={}", urlencoding::encode(&abs.to_string_lossy()))
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shield_math_handles_utf8_escape_and_trailing_backslash() {
        let (out1, spans1) = shield_math(r"$a\中文$");
        assert_eq!(spans1, vec![r"$a\中文$"]);
        assert!(out1.contains("mdpeekmath0x"));

        let (out2, spans2) = shield_math("trailing \\$x\\");
        assert!(spans2.is_empty());
        assert_eq!(out2, "trailing \\$x\\");
    }

    #[test]
    fn render_preserves_inline_and_display_math() {
        let renderer = Renderer::new();
        let html = renderer.render("Inline $a_b$ and $$\\sum_{i=1}^n x_i$$", Path::new("."));
        assert!(html.contains("$a_b$"));
        assert!(html.contains("$$\\sum_{i=1}^n x_i$$"));
    }

    #[test]
    fn hoist_mermaid_blocks_escapes_html() {
        let md = "```mermaid\nA[\"x < y\"] --> B\n```\n";
        let hoisted = hoist_mermaid_blocks(md);
        assert!(hoisted.contains("<div class=\"mermaid\">A[\"x &lt; y\"] --&gt; B\n</div>"));
    }

    #[test]
    fn rewrite_image_url_keeps_remote_and_rewrites_relative() {
        assert_eq!(
            rewrite_image_url("https://example.com/a.png", Path::new(".")),
            "https://example.com/a.png"
        );
        let local = rewrite_image_url("img/pic.png", Path::new("."));
        assert!(local.starts_with("img?p="));
    }

    #[test]
    fn shield_math_skips_inline_code_and_handles_latex_delimiters() {
        let (out_code, spans_code) = shield_math("Use `$x$` literally and \\$100 and \\$200");
        assert!(spans_code.is_empty());
        assert_eq!(out_code, "Use `$x$` literally and \\$100 and \\$200");

        let (out_latex, spans_latex) =
            shield_math("Inline \\(a_b\\) and \\[\\sum_{i=1}^n x_i\\]");
        assert_eq!(spans_latex, vec!["\\(a_b\\)", "\\[\\sum_{i=1}^n x_i\\]"]);
        assert!(out_latex.contains("mdpeekmath0x"));
        assert!(out_latex.contains("mdpeekmath1x"));
    }

    #[test]
    fn rewrite_image_url_decodes_spaces_and_strips_query_hash() {
        let local = rewrite_image_url("img/my%20pic.png?v=1#top", Path::new("."));
        let encoded = local.strip_prefix("img?p=").expect("img?p= prefix");
        let decoded = urlencoding::decode(encoded).expect("valid percent-encoding");
        assert!(decoded.ends_with("my pic.png"));
        assert!(!decoded.contains('?'));
        assert!(!decoded.contains('#'));
    }
}
