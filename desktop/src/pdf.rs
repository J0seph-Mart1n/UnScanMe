//! HTML -> PDF conversion using headless Chromium / Chrome / Edge.

use crate::page_setup::{self, PageSetup};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Locate an installed Chromium-based browser on Linux, macOS, or Windows.
pub fn detect_chromium() -> String {
    if cfg!(target_os = "windows") {
        let mut roots = Vec::new();
        for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Ok(val) = std::env::var(var) {
                roots.push(PathBuf::from(val));
            }
        }
        if roots.is_empty() {
            roots.push(PathBuf::from(r"C:\Program Files"));
            roots.push(PathBuf::from(r"C:\Program Files (x86)"));
        }

        let rel_candidates = [
            r"Google\Chrome\Application\chrome.exe",
            r"Chromium\Application\chrome.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Microsoft\Edge\Application\msedge.exe",
        ];

        for rel in rel_candidates {
            for root in &roots {
                let candidate = root.join(rel);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
            }
        }
        return "msedge".into();
    }

    if cfg!(target_os = "macos") {
        let candidates = [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ];
        for c in candidates {
            if Path::new(c).is_file() {
                return c.into();
            }
        }
        return candidates[0].into();
    }

    // Linux / other Unix
    let candidates = [
        "chromium",
        "chromium-browser",
        "google-chrome-stable",
        "google-chrome",
        "brave",
        "microsoft-edge-stable",
        "microsoft-edge",
    ];
    if let Some(path_var) = std::env::var_os("PATH") {
        for name in candidates {
            for dir in std::env::split_paths(&path_var) {
                if dir.join(name).is_file() {
                    return name.into();
                }
            }
        }
    }
    for dir in ["/usr/bin", "/usr/local/bin", "/snap/bin"] {
        for name in candidates {
            let p = Path::new(dir).join(name);
            if p.is_file() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    "chromium".into()
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Convert a local filesystem path into a cross-platform `file://` URL.
fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if cfg!(windows) {
        let cleaned = raw.trim_start_matches(r"\\?\").replace('\\', "/");
        format!("file:///{}", cleaned.trim_start_matches('/'))
    } else {
        format!("file://{raw}")
    }
}

/// Render `html` to a PDF file at `output` using the given Chromium executable.
pub async fn html_to_pdf(chromium: &str, html: &str, output: &Path) -> Result<()> {
    let browser = if chromium.trim().is_empty() {
        detect_chromium()
    } else {
        chromium.trim().to_string()
    };

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let work_dir = std::env::temp_dir().join(format!("unscanme-{}-{stamp}", std::process::id()));
    let _guard = TempDirGuard(work_dir.clone());
    tokio::fs::create_dir_all(&work_dir).await?;
    let html_path = work_dir.join("document.html");
    tokio::fs::write(&html_path, html).await?;

    let file_url = path_to_file_url(&html_path);

    let out = tokio::time::timeout(
        std::time::Duration::from_secs(90),
        tokio::process::Command::new(&browser)
            .kill_on_drop(true)
            .arg("--headless")
            .arg("--disable-gpu")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-extensions")
            .arg("--disable-background-networking")
            .arg("--disable-sync")
            .arg("--disable-default-apps")
            .arg("--disable-component-update")
            .arg("--metrics-recording-only")
            .arg("--no-pdf-header-footer")
            // Separate profile so it never collides with a running browser instance.
            .arg(format!("--user-data-dir={}", work_dir.join("profile").display()))
            .arg(format!("--print-to-pdf={}", output.display()))
            .arg(&file_url)
            .output(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Chromium PDF export timed out after 90s"))?
    .with_context(|| {
        format!("failed to start `{browser}`. Check the Chromium / Chrome path in Settings")
    })?;

    if !out.status.success() || !output.exists() {
        bail!(
            "Chromium failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

fn escape_html_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
}

fn extract_tag_inner(doc: &str, tag: &str) -> Option<String> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let start = find_ci(doc, &open_pat)?;
    let gt_rel = doc[start..].find('>')?;
    let content_start = start + gt_rel + 1;
    let lower_rest = doc[content_start..].to_ascii_lowercase();
    let content = match lower_rest.rfind(&close_pat.to_ascii_lowercase()) {
        Some(end) => &doc[content_start..content_start + end],
        None => &doc[content_start..],
    };
    Some(content.trim().to_string())
}

fn extract_all_styles(doc: &str) -> Vec<String> {
    let mut styles = Vec::new();
    let mut rest = doc;
    while let Some(start) = find_ci(rest, "<style") {
        let after = &rest[start..];
        let Some(gt_rel) = after.find('>') else {
            break;
        };
        let open_tag = &after[..gt_rel];
        let body_start = start + gt_rel + 1;
        let Some(close_rel) = find_ci(&rest[body_start..], "</style>") else {
            break;
        };
        if !open_tag.contains(page_setup::PAGE_SETUP_STYLE_ID)
            && !open_tag.contains("__df_multipage_layout__")
        {
            let css = rest[body_start..body_start + close_rel].trim();
            if !css.is_empty() {
                styles.push(css.to_string());
            }
        }
        rest = &rest[body_start + close_rel + "</style>".len()..];
    }
    styles
}

fn is_void_html_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

/// Balance open/close HTML tags inside a single page's body fragment so an unclosed
/// `<table>`, `<tbody>`, `<tr>`, `<td>`, `<div>`, or stray `</section>` in Page 1 can
/// NEVER swallow or corrupt Page 2 when multiple pages are combined in one document.
/// Also strips inline `<style>` / `<script>` tags inside `<body>` (styles are extracted and scoped in `<head>`).
pub fn balance_page_fragment(fragment: &str) -> String {
    let mut out = String::with_capacity(fragment.len() + 64);
    let mut stack: Vec<String> = Vec::new();
    let bytes = fragment.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    let close_top = |out: &mut String, stack: &mut Vec<String>| {
        if let Some(tag) = stack.pop() {
            out.push_str("</");
            out.push_str(&tag);
            out.push('>');
        }
    };

    while i < len {
        let Some(rel_lt) = fragment[i..].find('<') else {
            out.push_str(&fragment[i..]);
            break;
        };
        out.push_str(&fragment[i..i + rel_lt]);
        let tag_start = i + rel_lt;

        if fragment[tag_start..].starts_with("<!--") {
            if let Some(end_rel) = fragment[tag_start + 4..].find("-->") {
                let end = tag_start + 4 + end_rel + 3;
                out.push_str(&fragment[tag_start..end]);
                i = end;
            } else {
                out.push_str(&fragment[tag_start..]);
                out.push_str("-->");
                break;
            }
            continue;
        }

        let mut j = tag_start + 1;
        let mut quote: Option<u8> = None;
        while j < len {
            let b = bytes[j];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
            } else if b == b'"' || b == b'\'' {
                quote = Some(b);
            } else if b == b'>' {
                break;
            }
            j += 1;
        }
        if j >= len {
            break;
        }

        let raw_tag = &fragment[tag_start..=j];
        let inner = fragment[tag_start + 1..j].trim();
        i = j + 1;

        if inner.is_empty() || inner.starts_with('!') || inner.starts_with('?') {
            out.push_str(raw_tag);
            continue;
        }

        if let Some(after_slash) = inner.strip_prefix('/') {
            let name = after_slash
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.is_empty() {
                continue;
            }
            if let Some(pos) = stack.iter().rposition(|t| t == &name) {
                while stack.len() > pos {
                    close_top(&mut out, &mut stack);
                }
            }
            continue;
        }

        let self_closing = inner.ends_with('/');
        let name = inner
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.is_empty() {
            out.push_str(raw_tag);
            continue;
        }

        if !self_closing && (name == "style" || name == "script") {
            let close_pat = format!("</{name}>");
            if let Some(close_rel) = find_ci(&fragment[i..], &close_pat) {
                i += close_rel + close_pat.len();
            } else {
                break;
            }
            continue;
        }

        if self_closing || is_void_html_tag(&name) {
            out.push_str(raw_tag);
            continue;
        }

        match name.as_str() {
            "td" | "th" => {
                while let Some(top) = stack.last() {
                    if matches!(top.as_str(), "table" | "thead" | "tbody" | "tfoot" | "tr") {
                        break;
                    }
                    let stop_after = matches!(top.as_str(), "td" | "th");
                    close_top(&mut out, &mut stack);
                    if stop_after {
                        break;
                    }
                }
            }
            "tr" => {
                while let Some(top) = stack.last() {
                    if matches!(top.as_str(), "table" | "thead" | "tbody" | "tfoot") {
                        break;
                    }
                    let stop_after = top == "tr";
                    close_top(&mut out, &mut stack);
                    if stop_after {
                        break;
                    }
                }
            }
            "thead" | "tbody" | "tfoot" => {
                while let Some(top) = stack.last() {
                    if top == "table" {
                        break;
                    }
                    close_top(&mut out, &mut stack);
                }
            }
            "li" if stack.last().is_some_and(|t| t == "li") => {
                close_top(&mut out, &mut stack);
            }
            "p" if stack.last().is_some_and(|t| t == "p") => {
                close_top(&mut out, &mut stack);
            }
            _ => {}
        }

        out.push_str(raw_tag);
        stack.push(name);
    }

    while !stack.is_empty() {
        close_top(&mut out, &mut stack);
    }

    out
}

fn scope_selector_list(selectors: &str, scope_id: &str) -> String {
    let prefix = format!("#{scope_id}");
    selectors
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|sel| {
            if sel.starts_with(&prefix) {
                return sel.to_string();
            }
            let lower = sel.to_ascii_lowercase();
            if lower == "html" || lower == "body" || lower == ":root" || lower == "html body" {
                return prefix.clone();
            }
            if let Some(rest) = sel
                .strip_prefix("html ")
                .or_else(|| sel.strip_prefix("HTML "))
            {
                let rest = rest.trim();
                let rest_low = rest.to_ascii_lowercase();
                if rest_low == "body" {
                    return prefix.clone();
                }
                if let Some(after_body) = rest
                    .strip_prefix("body ")
                    .or_else(|| rest.strip_prefix("BODY "))
                {
                    return format!("{prefix} {}", after_body.trim());
                }
                return format!("{prefix} {rest}");
            }
            if let Some(rest) = sel
                .strip_prefix("body ")
                .or_else(|| sel.strip_prefix("BODY "))
            {
                return format!("{prefix} {}", rest.trim());
            }
            format!("{prefix} {sel}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Scope every CSS selector in `css` to `#{scope_id}` so one page's styles (`body`, `table`,
/// `section`, `.header`, etc.) can never leak into or overlap another page.
/// Drops `@page` rules since unified `PageSetup` controls PDF pagination.
pub fn scope_css_to_page(css: &str, scope_id: &str) -> String {
    let mut out = String::with_capacity(css.len() + 64);
    let bytes = css.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }

        if css[i..].starts_with("/*") {
            if let Some(end_rel) = css[i + 2..].find("*/") {
                i += 2 + end_rel + 2;
            } else {
                break;
            }
            continue;
        }

        let start = i;
        let mut quote: Option<u8> = None;
        while i < len {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b == q {
                    quote = None;
                }
            } else if b == b'"' || b == b'\'' {
                quote = Some(b);
            } else if css[i..].starts_with("/*") {
                if let Some(end_rel) = css[i + 2..].find("*/") {
                    i += 2 + end_rel + 2;
                    continue;
                }
                i = len;
                break;
            } else if b == b'{' || b == b';' {
                break;
            }
            i += 1;
        }

        if i >= len {
            break;
        }

        let prelude = css[start..i].trim();
        if bytes[i] == b';' {
            if !prelude.is_empty() {
                out.push_str(prelude);
                out.push_str(";\n");
            }
            i += 1;
            continue;
        }

        let block_start = i + 1;
        let mut depth = 1usize;
        i += 1;
        let mut quote: Option<u8> = None;
        while i < len && depth > 0 {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b == q {
                    quote = None;
                }
            } else if b == b'"' || b == b'\'' {
                quote = Some(b);
            } else if css[i..].starts_with("/*") {
                if let Some(end_rel) = css[i + 2..].find("*/") {
                    i += 2 + end_rel + 2;
                    continue;
                }
                i = len;
                break;
            } else if b == b'{' {
                depth += 1;
            } else if b == b'}' {
                depth -= 1;
            }
            i += 1;
        }

        let block_end = if depth == 0 { i - 1 } else { len };
        let inner = css[block_start..block_end].trim();
        let prelude_low = prelude.to_ascii_lowercase();

        if prelude_low.starts_with("@page") {
            continue;
        } else if prelude_low.starts_with("@media") || prelude_low.starts_with("@supports") {
            let scoped_inner = scope_css_to_page(inner, scope_id);
            if !scoped_inner.trim().is_empty() {
                out.push_str(prelude);
                out.push_str(" {\n");
                out.push_str(&scoped_inner);
                out.push_str("}\n");
            }
        } else if prelude_low.starts_with('@') {
            out.push_str(prelude);
            out.push_str(" { ");
            out.push_str(inner);
            out.push_str(" }\n");
        } else if !prelude.is_empty() {
            let scoped_sel = scope_selector_list(prelude, scope_id);
            if !scoped_sel.is_empty() {
                out.push_str(&scoped_sel);
                out.push_str(" { ");
                out.push_str(inner);
                out.push_str(" }\n");
            }
        }
    }

    out
}

fn parse_u64_attr(tag: &str, attr: &str) -> Option<u64> {
    let pat = format!(r#"{attr}=""#);
    let pos = tag.find(&pat)?;
    let rest = &tag[pos + pat.len()..];
    let end = rest.find('"')?;
    rest[..end].parse::<u64>().ok()
}

/// Extract per-page edited HTML back out of a combined multi-page document (e.g. after Visual Edit
/// or HTML Source edits), keyed by `data-df-page-id`.
pub fn extract_edited_pages_from_doc(doc_html: &str) -> Vec<(u64, String)> {
    let mut style_map: Vec<(u64, String)> = Vec::new();
    let mut rest = doc_html;
    while let Some(start) = find_ci(rest, "<style") {
        let after = &rest[start..];
        let Some(gt_rel) = after.find('>') else {
            break;
        };
        let open_tag = &after[..gt_rel];
        let body_start = start + gt_rel + 1;
        let Some(close_rel) = find_ci(&rest[body_start..], "</style>") else {
            break;
        };
        if let Some(pid) = parse_u64_attr(open_tag, "data-df-page-style") {
            let css = rest[body_start..body_start + close_rel].trim().to_string();
            if !css.is_empty() {
                if let Some((_, existing)) = style_map.iter_mut().find(|(id, _)| *id == pid) {
                    existing.push('\n');
                    existing.push_str(&css);
                } else {
                    style_map.push((pid, css));
                }
            }
        }
        rest = &rest[body_start + close_rel + "</style>".len()..];
    }

    let mut extracted = Vec::new();
    let mut scan = doc_html;
    while let Some(sec_start) = find_ci(scan, "<section") {
        let after = &scan[sec_start..];
        let Some(gt_rel) = after.find('>') else {
            break;
        };
        let open_tag = &after[..gt_rel];
        let inner_start = sec_start + gt_rel + 1;

        let mut depth = 1usize;
        let mut pos = inner_start;
        let mut inner_end = scan.len();
        while pos < scan.len() && depth > 0 {
            let next_open = find_ci(&scan[pos..], "<section").map(|p| pos + p);
            let next_close = find_ci(&scan[pos..], "</section>").map(|p| pos + p);
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    depth += 1;
                    pos = o + "<section".len();
                }
                (_, Some(c)) => {
                    depth -= 1;
                    if depth == 0 {
                        inner_end = c;
                    }
                    pos = c + "</section>".len();
                }
                _ => break,
            }
        }

        if let Some(pid) = parse_u64_attr(open_tag, "data-df-page-id") {
            let inner_html = scan[inner_start..inner_end].trim();
            let is_html_page = open_tag.contains("html-pdf-page");
            let is_modified_img_page = open_tag.contains("img-pdf-page")
                && (inner_html.contains("data-df-placed=")
                    || inner_html.contains("style=")
                    || inner_html.matches('<').count() > 2);

            if is_html_page || is_modified_img_page {
                let page_css = style_map
                    .iter()
                    .find(|(id, _)| *id == pid)
                    .map(|(_, c)| c.as_str())
                    .unwrap_or("");
                let style_tag = if page_css.is_empty() {
                    String::new()
                } else {
                    format!("<style>\n{page_css}\n</style>\n")
                };
                let standalone = format!(
                    "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n{style_tag}</head>\n<body>\n{inner_html}\n</body>\n</html>"
                );
                extracted.push((pid, standalone));
            }
        }

        if pos > inner_start {
            scan = &scan[pos..];
        } else {
            break;
        }
    }

    extracted
}

/// One page in a mixed multi-page PDF document: either an image page or a custom/AI-edited HTML page.
pub enum MultiPageItem<'a> {
    Image {
        id: u64,
        data_url: &'a str,
        title: &'a str,
    },
    Html {
        id: u64,
        html: &'a str,
    },
}

/// Build a self-contained multi-page HTML5 document from any mix of image pages and
/// individually edited HTML pages. Each page gets balanced HTML tags, page-scoped CSS,
/// a stable `data-df-page-id`, and reliable print page breaks.
pub fn build_multi_page_html(pages: &[MultiPageItem<'_>], setup: &PageSetup) -> String {
    if pages.is_empty() {
        return String::new();
    }

    let mut scoped_style_tags = String::new();
    let mut sections = String::new();

    for (idx, item) in pages.iter().enumerate() {
        let page_num = idx + 1;
        match item {
            MultiPageItem::Image {
                id,
                data_url,
                title,
            } => {
                let alt = escape_html_attr(title);
                sections.push_str(&format!(
                    "  <section id=\"df-page-{id}\" class=\"pdf-page img-pdf-page\" data-page=\"{page_num}\" data-df-page-id=\"{id}\">\n    <img class=\"page-img\" data-df-kind=\"image\" src=\"{data_url}\" alt=\"{alt}\" />\n  </section>\n"
                ));
            }
            MultiPageItem::Html { id, html } => {
                let scope_id = format!("df-page-{id}");
                let trimmed = html.trim();
                let mut page_css_parts = Vec::new();
                let raw_body =
                    if find_ci(trimmed, "<html").is_some() || find_ci(trimmed, "<body").is_some() {
                        for css in extract_all_styles(trimmed) {
                            let scoped = scope_css_to_page(&css, &scope_id);
                            if !scoped.trim().is_empty() && !page_css_parts.contains(&scoped) {
                                page_css_parts.push(scoped);
                            }
                        }
                        extract_tag_inner(trimmed, "body").unwrap_or_default()
                    } else {
                        for css in extract_all_styles(trimmed) {
                            let scoped = scope_css_to_page(&css, &scope_id);
                            if !scoped.trim().is_empty() && !page_css_parts.contains(&scoped) {
                                page_css_parts.push(scoped);
                            }
                        }
                        trimmed.to_string()
                    };

                if !page_css_parts.is_empty() {
                    scoped_style_tags.push_str(&format!(
                        "\n<style data-df-page-style=\"{id}\">\n{}</style>",
                        page_css_parts.join("\n")
                    ));
                }

                let safe_body = balance_page_fragment(&raw_body);
                sections.push_str(&format!(
                    "  <section id=\"{scope_id}\" class=\"pdf-page html-pdf-page\" data-page=\"{page_num}\" data-df-page-id=\"{id}\">\n{safe_body}\n  </section>\n"
                ));
            }
        }
    }

    let raw = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>UnScanMe Multi-Page Document</title>{scoped_style_tags}
<style id="__df_multipage_layout__">
  * {{ box-sizing: border-box; }}
  html, body {{
    margin: 0;
    padding: 0;
    background: #eef2f0;
    font-family: system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
  }}
  body {{
    padding: 20px 16px;
  }}
  section.pdf-page {{
    display: block !important;
    position: relative !important;
    float: none !important;
    clear: both !important;
    width: auto !important;
    max-width: 794px !important;
    min-height: 0 !important;
    height: auto !important;
    margin: 0 auto 20px auto !important;
    padding: 20px;
    background: #ffffff;
    border-radius: 6px;
    box-shadow: 0 4px 18px rgba(15, 23, 42, 0.12);
    overflow-x: auto;
    contain: layout style;
  }}
  section.pdf-page.img-pdf-page {{
    display: flex !important;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }}
  section.pdf-page::before {{
    content: "Page " attr(data-page);
    display: block;
    align-self: flex-start;
    margin-bottom: 10px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: #64748b;
  }}
  section.pdf-page.img-pdf-page img.page-img {{
    display: block;
    max-width: 100%;
    height: auto;
    object-fit: contain;
  }}
  @media print {{
    html, body {{
      background: #ffffff;
      padding: 0;
      margin: 0;
    }}
    section.pdf-page {{
      max-width: none !important;
      width: 100% !important;
      margin: 0 !important;
      padding: 0 !important;
      border-radius: 0 !important;
      box-shadow: none !important;
      overflow: visible !important;
    }}
    section.pdf-page.img-pdf-page {{
      height: 99.4vh !important;
      overflow: hidden !important;
      page-break-inside: avoid;
      break-inside: avoid;
    }}
    section.pdf-page:not(:last-of-type) {{
      page-break-after: always;
      break-after: page;
    }}
    section.pdf-page:last-of-type {{
      page-break-after: auto;
      break-after: auto;
    }}
    section.pdf-page::before {{
      display: none !important;
    }}
    section.pdf-page.img-pdf-page img.page-img {{
      max-width: 100%;
      max-height: 100%;
      width: auto;
      height: auto;
      object-fit: contain;
    }}
  }}
</style>
</head>
<body>
{sections}</body>
</html>"#
    );

    page_setup::apply_page_setup(&raw, setup)
}

/// Build a self-contained multi-page HTML5 document from one or more image `(data_url, title)` pairs.
#[cfg(test)]
pub fn build_images_html(pages: &[(&str, &str)], setup: &PageSetup) -> String {
    let items: Vec<MultiPageItem<'_>> = pages
        .iter()
        .enumerate()
        .map(|(idx, (data_url, title))| MultiPageItem::Image {
            id: (idx + 1) as u64,
            data_url,
            title,
        })
        .collect();
    build_multi_page_html(&items, setup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_dir_guard_cleans_up_on_drop() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("unscanme_guard_{}_{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("probe.txt"), b"ok").unwrap();
        assert!(dir.exists());
        {
            let _guard = TempDirGuard(dir.clone());
        }
        assert!(!dir.exists());
    }

    #[test]
    fn build_images_html_empty_returns_empty() {
        assert_eq!(build_images_html(&[], &PageSetup::default()), "");
    }

    #[test]
    fn build_images_html_emits_one_section_per_page_with_page_setup_and_escaping() {
        let setup = PageSetup {
            paper: page_setup::PaperSize::Letter,
            orientation: page_setup::Orientation::Landscape,
            margin_mm: 8,
        };
        let html = build_images_html(
            &[
                ("data:image/png;base64,AAA", "Scan <1> & \"Front\""),
                ("data:image/png;base64,BBB", "Page 2"),
            ],
            &setup,
        );
        assert!(html.contains("@page { size: letter landscape; margin: 8mm; }"));
        assert!(html.contains(r#"data-page="1""#));
        assert!(html.contains(r#"data-page="2""#));
        assert!(html.contains(r#"alt="Scan &lt;1&gt; &amp; &quot;Front&quot;""#));
        assert!(html.contains(r#"src="data:image/png;base64,AAA""#));
        assert!(html.contains(r#"src="data:image/png;base64,BBB""#));
        assert!(html.contains("break-after: page;"));
    }

    #[test]
    fn build_multi_page_html_mixes_image_and_edited_html_pages() {
        let custom_page = "<!DOCTYPE html><html><head><style>h1{color:#16a34a;}</style></head><body><h1>Edited Invoice</h1><p>Total: $42</p></body></html>";
        let html = build_multi_page_html(
            &[
                MultiPageItem::Image {
                    id: 10,
                    data_url: "data:image/png;base64,COVER",
                    title: "cover.png",
                },
                MultiPageItem::Html {
                    id: 20,
                    html: custom_page,
                },
                MultiPageItem::Image {
                    id: 30,
                    data_url: "data:image/png;base64,BACK",
                    title: "back.png",
                },
            ],
            &PageSetup::default(),
        );
        assert!(html.contains(r#"id="df-page-10" class="pdf-page img-pdf-page" data-page="1" data-df-page-id="10""#));
        assert!(html.contains(r#"id="df-page-20" class="pdf-page html-pdf-page" data-page="2" data-df-page-id="20""#));
        assert!(html.contains(r#"id="df-page-30" class="pdf-page img-pdf-page" data-page="3" data-df-page-id="30""#));
        assert!(html.contains("#df-page-20 h1 { color:#16a34a; }"));
        assert!(html.contains("<h1>Edited Invoice</h1>"));
        assert!(html.contains("data:image/png;base64,COVER"));
        assert!(html.contains("data:image/png;base64,BACK"));
    }

    #[test]
    fn balance_page_fragment_closes_unclosed_table_before_next_page() {
        let broken_p1 = "<!DOCTYPE html><html><head><style>body { display: flex; } table { width: 100%; }</style></head><body><table><tbody><tr><td>Row 1 Cell 1</td><td>Unclosed cell</body></html>";
        let p2 = "<!DOCTYPE html><html><head><style>table { border: 2px solid red; }</style></head><body><h1>Page 2</h1><table><tr><td>P2 Cell</td></tr></table></body></html>";

        let combined = build_multi_page_html(
            &[
                MultiPageItem::Html {
                    id: 1,
                    html: broken_p1,
                },
                MultiPageItem::Html { id: 2, html: p2 },
            ],
            &PageSetup::default(),
        );

        let sec1_start = combined.find(r#"id="df-page-1""#).unwrap();
        let sec2_start = combined.find(r#"id="df-page-2""#).unwrap();
        let sec1_slice = &combined[sec1_start..sec2_start];
        assert!(sec1_slice.contains("</td></tr></tbody></table>"));
        assert!(sec1_slice.contains("</section>"));
        assert!(combined.contains("#df-page-1 { display: flex; }"));
        assert!(combined.contains("#df-page-1 table { width: 100%; }"));
        assert!(combined.contains("#df-page-2 table { border: 2px solid red; }"));
    }

    #[test]
    fn extract_edited_pages_round_trips_html_pages_without_corrupting_untouched_images() {
        let p1 = "<!DOCTYPE html><html><head><style>.tot { font-weight: 700; }</style></head><body><p class=\"tot\">Updated $150</p></body></html>";
        let combined = build_multi_page_html(
            &[
                MultiPageItem::Html { id: 11, html: p1 },
                MultiPageItem::Image {
                    id: 22,
                    data_url: "data:image/png;base64,IMG2",
                    title: "page2.png",
                },
            ],
            &PageSetup::default(),
        );
        let extracted = extract_edited_pages_from_doc(&combined);
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].0, 11);
        assert!(extracted[0].1.contains("Updated $150"));
        assert!(extracted[0].1.contains("#df-page-11 .tot"));
    }
}
