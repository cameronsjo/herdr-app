//! FORK(mermaid): local SVG drawings in a document.
//!
//! A `data:image/svg+xml` image, such as a Mermaid diagram the Doc pane draws,
//! carries its own bytes: it reaches no network, so it needs no network grant.
//! `decode_image` still refuses an SVG that references a file, so it reaches no
//! file either. Every other `data:` image keeps upstream's rule (refused).

use data_url::DataUrl;
use gpui::ImageCacheError;

/// The largest SVG drawing decoded.
const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;

/// `Some` when `uri` is a `data:image/svg+xml` URL: its bytes, or why they can't
/// be used. `None` for anything else, which takes the normal, policy-checked path.
pub(super) fn svg_bytes(uri: &str) -> Option<Result<Vec<u8>, ImageCacheError>> {
    if !uri.get(..5)?.eq_ignore_ascii_case("data:") {
        return None;
    }
    let url = DataUrl::process(uri).ok()?;
    let mime = url.mime_type();
    if mime.type_ != "image" || mime.subtype != "svg+xml" {
        return None;
    }
    // Percent-encoding at most triples the text, base64 grows it by a third.
    if uri.len() > MAX_SVG_BYTES * 3 {
        return Some(Err(too_large()));
    }
    Some(match url.decode_to_vec() {
        Ok((bytes, _)) if bytes.len() > MAX_SVG_BYTES => Err(too_large()),
        Ok((bytes, _)) => Ok(bytes),
        Err(_) => Err(ImageCacheError::Asset(
            "TextView SVG data URL is malformed".into(),
        )),
    })
}

fn too_large() -> ImageCacheError {
    ImageCacheError::Asset("TextView SVG data URL exceeds the 4 MiB limit".into())
}

#[cfg(test)]
mod tests {
    use super::svg_bytes;

    #[test]
    fn only_svg_data_urls_take_the_local_path() {
        let svg = svg_bytes("data:image/svg+xml;utf8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%2F%3E")
            .expect("an SVG data URL")
            .expect("decodes");
        assert_eq!(svg, br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#);
        assert!(svg_bytes("DATA:image/svg+xml;base64,PHN2Zy8+")
            .unwrap()
            .is_ok());
        for other in [
            "data:image/png;base64,iVBORw0KGgo=",
            "data:text/html,<svg/>",
            "https://example.com/a.svg",
            "file:///a.svg",
            "",
        ] {
            assert!(svg_bytes(other).is_none(), "{other}");
        }
    }

    #[test]
    fn oversized_svg_data_is_refused() {
        let big = format!("data:image/svg+xml,{}", "a".repeat(5 * 1024 * 1024));
        assert!(svg_bytes(&big).unwrap().is_err());
    }
}
