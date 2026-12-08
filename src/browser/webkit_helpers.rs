//! Pure, cross-platform helpers for the WKWebView browser engine:
//! download filename sanitization, non-clobbering download paths, JS dialog
//! and media-permission formatting, `browser.find` argument parsing, and
//! person-only capability gating.

#![cfg_attr(not(feature = "browser-webkit"), allow(dead_code))]

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Maximum UTF-8 byte length of a sanitized download filename (leaves room for
/// `" (9999)"` collision suffixes well within macOS/APFS's 255-byte name limit).
pub const MAX_DOWNLOAD_FILENAME_BYTES: usize = 200;

/// Maximum character count shown in a JS alert/confirm/prompt message before
/// truncating with an ellipsis so a malicious page cannot blow up `NSAlert`.
pub const MAX_DIALOG_MESSAGE_CHARS: usize = 2000;

/// Fallback filename when a server's suggested filename is empty or unsafe.
pub const FALLBACK_DOWNLOAD_FILENAME: &str = "download";

/// Whether a person-only browser capability (file upload picker, downloads,
/// JS dialogs, media capture prompts, video fullscreen) is allowed for this
/// page. Agent-profile pages MUST always fail closed.
#[inline]
pub const fn allow_person_capability(agent_profile: bool) -> bool {
    !agent_profile
}

/// Whether HTML element fullscreen (`WKPreferences.elementFullscreenEnabled`)
/// should be enabled for this page: `true` on person profile, `false` on agent
/// profile.
#[inline]
pub const fn fullscreen_enabled(agent_profile: bool) -> bool {
    !agent_profile
}

/// Returns true if a `Content-Disposition` header value requests an attachment
/// download (e.g. `"attachment"`, `"Attachment; filename=\"report.csv\""`),
/// without matching unrelated disposition types like `"inline"` or `"attachment-x"`.
pub fn is_attachment_disposition(value: &str) -> bool {
    let trimmed = value.trim();
    let Some(rest) = trimmed
        .get(..10)
        .filter(|prefix| prefix.eq_ignore_ascii_case("attachment"))
        .map(|_| &trimmed[10..])
    else {
        return false;
    };
    rest.is_empty() || rest.starts_with(';') || rest.starts_with(|c: char| c.is_ascii_whitespace())
}

/// Returns true for characters that should never appear in a downloaded
/// filename or dialog origin: ASCII/Unicode control characters (including NUL)
/// and Unicode bidirectional override/isolate format characters.
fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

/// Truncates `s` to at most `max_bytes` UTF-8 bytes without splitting a scalar
/// value.
fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Splits a sanitized filename into `(stem, Some(ext))` when it has a
/// non-empty stem and a reasonable extension, or `(name, None)` otherwise.
fn split_stem_ext(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => (stem, Some(ext)),
        _ => (name, None),
    }
}

/// Sanitizes an untrusted server-suggested download filename into a single
/// safe path component:
/// - strips control/NUL and bidi-override characters
/// - strips path separators (`/` and `\`)
/// - strips leading dots (preventing hidden dotfiles and `.`/`..`) and trims
///   surrounding whitespace
/// - rejects empty, `.`, and `..` with `"download"`
/// - caps byte length to [`MAX_DOWNLOAD_FILENAME_BYTES`] while preserving a
///   short file extension when possible.
pub fn sanitize_download_filename(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .filter(|&c| !is_unsafe_char(c) && c != '/' && c != '\\')
        .collect();

    loop {
        let trimmed = cleaned.trim().trim_start_matches('.').trim();
        if trimmed.len() == cleaned.len() {
            break;
        }
        cleaned = trimmed.to_owned();
    }

    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return FALLBACK_DOWNLOAD_FILENAME.to_owned();
    }

    if cleaned.len() > MAX_DOWNLOAD_FILENAME_BYTES {
        let (stem, ext) = split_stem_ext(&cleaned);
        cleaned = match ext {
            Some(ext) if ext.len() <= 32 && ext.len() + 2 <= MAX_DOWNLOAD_FILENAME_BYTES => {
                let stem_budget = MAX_DOWNLOAD_FILENAME_BYTES - ext.len() - 1;
                let kept_stem = truncate_utf8_bytes(stem, stem_budget).trim_end();
                if kept_stem.is_empty() {
                    format!("{FALLBACK_DOWNLOAD_FILENAME}.{ext}")
                } else {
                    format!("{kept_stem}.{ext}")
                }
            }
            _ => truncate_utf8_bytes(&cleaned, MAX_DOWNLOAD_FILENAME_BYTES).trim_end().to_owned(),
        };
    }

    let final_trimmed = cleaned.trim().trim_start_matches('.').trim();
    if final_trimmed.is_empty() || final_trimmed == "." || final_trimmed == ".." {
        FALLBACK_DOWNLOAD_FILENAME.to_owned()
    } else if final_trimmed.len() != cleaned.len() {
        final_trimmed.to_owned()
    } else {
        cleaned
    }
}

/// Returns true if `candidate` collides with any path in `reserved`, comparing
/// filenames case-insensitively so concurrent downloads on case-insensitive
/// filesystems (APFS/HFS+, Windows) cannot race onto the same destination.
fn is_reserved_path(candidate: &Path, reserved: &[PathBuf]) -> bool {
    let cand_parent = candidate.parent();
    let cand_name = candidate.file_name().and_then(|n| n.to_str()).map(str::to_lowercase);
    reserved.iter().any(|r| {
        if r == candidate {
            return true;
        }
        if r.parent() == cand_parent
            && let (Some(cn), Some(rn)) = (&cand_name, r.file_name().and_then(|n| n.to_str()))
        {
            return *cn == rn.to_lowercase();
        }
        false
    })
}

/// Computes a non-clobbering destination path inside `dir` for `filename`,
/// avoiding both existing filesystem entries (via `symlink_metadata`) and any
/// in-flight `reserved` destinations: `name.ext`, then `name (1).ext`,
/// `name (2).ext`, etc.
pub fn unique_download_path_excluding(dir: &Path, filename: &str, reserved: &[PathBuf]) -> PathBuf {
    let safe = sanitize_download_filename(filename);
    let candidate = dir.join(&safe);
    if !is_reserved_path(&candidate, reserved) && std::fs::symlink_metadata(&candidate).is_err() {
        return candidate;
    }

    let (stem, ext) = split_stem_ext(&safe);
    for n in 1u32..=10_000 {
        let next = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let path = dir.join(next);
        if !is_reserved_path(&path, reserved) && std::fs::symlink_metadata(&path).is_err() {
            return path;
        }
    }

    // Extreme fallback if 10,000 identically named files already exist.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let fallback = match ext {
        Some(e) => format!("{stem} ({nanos}).{e}"),
        None => format!("{stem} ({nanos})"),
    };
    dir.join(fallback)
}

/// Computes a non-clobbering destination path inside `dir` for `filename`:
/// `name.ext`, then `name (1).ext`, `name (2).ext`, etc. Uses
/// `symlink_metadata` so existing files, directories, and dangling symlinks
/// are never overwritten.
#[allow(dead_code)]
pub fn unique_download_path(dir: &Path, filename: &str) -> PathBuf {
    unique_download_path_excluding(dir, filename, &[])
}

/// Strips control/bidi characters from a single-line origin component.
fn clean_origin_piece(s: &str) -> String {
    s.chars().filter(|&c| !is_unsafe_char(c)).collect()
}

/// Formats a `WKSecurityOrigin`'s `(protocol, host, port)` for JS dialog
/// headers (`"<origin> says"`), omitting default HTTP/HTTPS ports.
pub fn format_dialog_origin(protocol: &str, host: &str, port: isize) -> String {
    let proto = clean_origin_piece(protocol).to_ascii_lowercase();
    let host = clean_origin_piece(host);
    if !host.is_empty() {
        let is_default_port =
            port <= 0 || (proto == "http" && port == 80) || (proto == "https" && port == 443);
        if is_default_port {
            host
        } else {
            format!("{host}:{port}")
        }
    } else if !proto.is_empty() {
        format!("{proto}:")
    } else {
        "This page".to_owned()
    }
}

/// Formats a `WKSecurityOrigin` for a media-capture permission prompt
/// (`"https://example.com"` or `"https://localhost:8443"`).
pub fn format_permission_origin(protocol: &str, host: &str, port: isize) -> String {
    let proto = clean_origin_piece(protocol).to_ascii_lowercase();
    let host = clean_origin_piece(host);
    if !proto.is_empty() && !host.is_empty() {
        let is_default_port =
            port <= 0 || (proto == "http" && port == 80) || (proto == "https" && port == 443);
        if is_default_port {
            format!("{proto}://{host}")
        } else {
            format!("{proto}://{host}:{port}")
        }
    } else {
        format_dialog_origin(protocol, host.as_str(), port)
    }
}

/// Truncates a JS dialog message to [`MAX_DIALOG_MESSAGE_CHARS`] characters,
/// appending `"…"` when shortened.
pub fn truncate_dialog_message(msg: &str) -> String {
    let mut chars = msg.chars();
    let prefix: String = chars.by_ref().take(MAX_DIALOG_MESSAGE_CHARS).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Media capture device kind requested by a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCaptureKind {
    Camera,
    Microphone,
    CameraAndMicrophone,
}

/// Human-readable device description for media capture permission prompts.
pub const fn media_capture_label(kind: MediaCaptureKind) -> &'static str {
    match kind {
        MediaCaptureKind::Camera => "camera",
        MediaCaptureKind::Microphone => "microphone",
        MediaCaptureKind::CameraAndMicrophone => "camera and microphone",
    }
}

/// Parsed arguments for `browser.find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindRequest {
    pub query: String,
    pub backwards: bool,
    pub case_sensitive: bool,
    pub clear: bool,
}

impl FindRequest {
    /// Whether this request clears the active find highlight instead of
    /// searching for a query.
    pub fn is_clear(&self) -> bool {
        self.clear || self.query.is_empty()
    }
}

/// Parses and validates `browser.find` arguments:
/// `{ pane?, browser?, query?, backwards?, case_sensitive?, clear? }`.
pub fn parse_find_args(args: &Value) -> Result<FindRequest, String> {
    let query = match args.get("query") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err("browser.find: query must be a string".to_owned()),
    };
    let backwards = match args.get("backwards") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("browser.find: backwards must be a boolean".to_owned()),
    };
    let case_sensitive = match args.get("case_sensitive") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("browser.find: case_sensitive must be a boolean".to_owned()),
    };
    let clear = match args.get("clear") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("browser.find: clear must be a boolean".to_owned()),
    };
    Ok(FindRequest {
        query,
        backwards,
        case_sensitive,
        clear,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sanitize_download_filename_blocks_traversal_and_separators() {
        assert_eq!(sanitize_download_filename("../../etc/passwd"), "etcpasswd");
        assert_eq!(sanitize_download_filename("..\\..\\Windows\\System32\\cmd.exe"), "WindowsSystem32cmd.exe");
        assert_eq!(sanitize_download_filename("a/b/c.txt"), "abc.txt");
        assert_eq!(sanitize_download_filename("/"), "download");
        assert_eq!(sanitize_download_filename("///\\\\\\"), "download");
    }

    #[test]
    fn sanitize_download_filename_strips_leading_dots_and_rejects_dot_names() {
        assert_eq!(sanitize_download_filename("."), "download");
        assert_eq!(sanitize_download_filename(".."), "download");
        assert_eq!(sanitize_download_filename("..."), "download");
        assert_eq!(sanitize_download_filename(".bashrc"), "bashrc");
        assert_eq!(sanitize_download_filename("...hidden.txt"), "hidden.txt");
        assert_eq!(sanitize_download_filename("  ..  "), "download");
        assert_eq!(sanitize_download_filename(""), "download");
        assert_eq!(sanitize_download_filename("   "), "download");
    }

    #[test]
    fn sanitize_download_filename_strips_null_control_and_bidi_chars() {
        assert_eq!(sanitize_download_filename("hello\0world.pdf"), "helloworld.pdf");
        assert_eq!(sanitize_download_filename("report\r\n\t.txt"), "report.txt");
        // Right-to-left override attack (spoofing exe as pdf) stripped.
        assert_eq!(sanitize_download_filename("invoice\u{202E}fdp.exe"), "invoicefdp.exe");
        assert_eq!(sanitize_download_filename("\0\x01\x1f"), "download");
    }

    #[test]
    fn sanitize_download_filename_caps_length_preserving_extension_and_unicode() {
        let long = format!("{}.pdf", "a".repeat(300));
        let sanitized = sanitize_download_filename(&long);
        assert!(sanitized.len() <= MAX_DOWNLOAD_FILENAME_BYTES);
        assert!(sanitized.ends_with(".pdf"));

        // Multi-byte UTF-8 characters never split mid-scalar.
        let unicode_long = format!("{}.txt", "日".repeat(120));
        let sanitized_u = sanitize_download_filename(&unicode_long);
        assert!(sanitized_u.len() <= MAX_DOWNLOAD_FILENAME_BYTES);
        assert!(sanitized_u.ends_with(".txt"));

        // Normal unicode filename passes intact.
        assert_eq!(sanitize_download_filename("résumé-日本語.pdf"), "résumé-日本語.pdf");
    }

    #[test]
    fn unique_download_path_increments_without_clobbering() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("herdr-dl-test-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // No collision.
        let p0 = unique_download_path(&dir, "report.pdf");
        assert_eq!(p0, dir.join("report.pdf"));

        // Create report.pdf -> next is report (1).pdf.
        std::fs::write(&p0, b"first").unwrap();
        let p1 = unique_download_path(&dir, "report.pdf");
        assert_eq!(p1, dir.join("report (1).pdf"));

        // Create report (1).pdf -> next is report (2).pdf.
        std::fs::write(&p1, b"second").unwrap();
        let p2 = unique_download_path(&dir, "report.pdf");
        assert_eq!(p2, dir.join("report (2).pdf"));

        // Filename without extension.
        let m0 = unique_download_path(&dir, "README");
        assert_eq!(m0, dir.join("README"));
        std::fs::write(&m0, b"readme").unwrap();
        let m1 = unique_download_path(&dir, "README");
        assert_eq!(m1, dir.join("README (1)"));

        // Traversal input stays strictly inside dir.
        let safe = unique_download_path(&dir, "../../evil.sh");
        assert_eq!(safe.parent(), Some(dir.as_path()));
        assert_eq!(safe.file_name().and_then(|s| s.to_str()), Some("evil.sh"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unique_download_path_excluding_separates_concurrent_downloads() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("herdr-dl-concurrent-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let mut reserved = Vec::new();
        let first = unique_download_path_excluding(&dir, "file.pdf", &reserved);
        assert_eq!(first, dir.join("file.pdf"));
        reserved.push(first);

        // Concurrent download with identical name gets (1) even before first writes to disk.
        let second = unique_download_path_excluding(&dir, "file.pdf", &reserved);
        assert_eq!(second, dir.join("file (1).pdf"));
        reserved.push(second);

        // Case-variant collision on case-insensitive filesystems (APFS) gets (2).
        let third = unique_download_path_excluding(&dir, "FILE.PDF", &reserved);
        assert_eq!(third, dir.join("FILE (2).PDF"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dialog_origin_and_permission_origin_formatting() {
        assert_eq!(format_dialog_origin("https", "example.com", 443), "example.com");
        assert_eq!(format_dialog_origin("https", "example.com", 0), "example.com");
        assert_eq!(format_dialog_origin("http", "example.com", 80), "example.com");
        assert_eq!(format_dialog_origin("http", "localhost", 3000), "localhost:3000");
        assert_eq!(format_dialog_origin("https", "app.test", 8443), "app.test:8443");
        assert_eq!(format_dialog_origin("about", "", 0), "about:");
        assert_eq!(format_dialog_origin("", "", 0), "This page");
        assert_eq!(format_dialog_origin("https", "evil.com\nFake", 443), "evil.comFake");

        assert_eq!(format_permission_origin("https", "meet.example.com", 443), "https://meet.example.com");
        assert_eq!(format_permission_origin("https", "localhost", 8443), "https://localhost:8443");
        assert_eq!(format_permission_origin("http", "127.0.0.1", 80), "http://127.0.0.1");
        assert_eq!(format_permission_origin("", "", 0), "This page");
    }

    #[test]
    fn dialog_message_truncation() {
        assert_eq!(truncate_dialog_message("short"), "short");
        let exact = "x".repeat(MAX_DIALOG_MESSAGE_CHARS);
        assert_eq!(truncate_dialog_message(&exact), exact);
        let over = "x".repeat(MAX_DIALOG_MESSAGE_CHARS + 50);
        let truncated = truncate_dialog_message(&over);
        assert_eq!(truncated.chars().count(), MAX_DIALOG_MESSAGE_CHARS + 1);
        assert!(truncated.ends_with('…'));
    }

    #[test]
    fn media_capture_labels() {
        assert_eq!(media_capture_label(MediaCaptureKind::Camera), "camera");
        assert_eq!(media_capture_label(MediaCaptureKind::Microphone), "microphone");
        assert_eq!(media_capture_label(MediaCaptureKind::CameraAndMicrophone), "camera and microphone");
    }

    #[test]
    fn parse_find_args_validates_fields() {
        let req = parse_find_args(&json!({ "query": "hello" })).unwrap();
        assert_eq!(
            req,
            FindRequest {
                query: "hello".to_owned(),
                backwards: false,
                case_sensitive: false,
                clear: false,
            }
        );
        assert!(!req.is_clear());

        let req2 = parse_find_args(&json!({
            "query": "Test",
            "backwards": true,
            "case_sensitive": true,
            "clear": false
        }))
        .unwrap();
        assert!(req2.backwards);
        assert!(req2.case_sensitive);
        assert!(!req2.is_clear());

        let cleared = parse_find_args(&json!({ "clear": true })).unwrap();
        assert!(cleared.is_clear());

        let empty_query = parse_find_args(&json!({ "query": "" })).unwrap();
        assert!(empty_query.is_clear());

        assert!(parse_find_args(&json!({ "query": 42 })).is_err());
        assert!(parse_find_args(&json!({ "backwards": "yes" })).is_err());
        assert!(parse_find_args(&json!({ "case_sensitive": 1 })).is_err());
        assert!(parse_find_args(&json!({ "clear": "true" })).is_err());
    }

    #[test]
    fn is_attachment_disposition_matches_rfc6266_attachment_header() {
        assert!(is_attachment_disposition("attachment"));
        assert!(is_attachment_disposition("ATTACHMENT"));
        assert!(is_attachment_disposition("  Attachment; filename=\"report.csv\""));
        assert!(is_attachment_disposition("attachment ; filename*=UTF-8''hello.txt"));
        assert!(!is_attachment_disposition(""));
        assert!(!is_attachment_disposition("inline"));
        assert!(!is_attachment_disposition("inline; filename=\"attachment.pdf\""));
        assert!(!is_attachment_disposition("attachment-custom"));
    }

    #[test]
    fn agent_profile_capabilities_are_fail_closed() {
        assert!(allow_person_capability(false));
        assert!(!allow_person_capability(true));
        assert!(fullscreen_enabled(false));
        assert!(!fullscreen_enabled(true));
    }
}
