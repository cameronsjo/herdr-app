//! FORK(mermaid): Mermaid diagrams drawn natively, for mods.
//!
//! `mermaidSvg(source, colors?)` in `defaults/herdr.d.ts` reaches [`svg_future`]
//! through one seam in `src/mods.rs`. The Doc pane swaps each ```mermaid block in
//! Read for the SVG this returns, as a `data:image/svg+xml` image, which the
//! markdown view already draws. Drawing runs on its own thread
//! (`mermaid-rs-renderer`: pure Rust, no browser or Node), so a large diagram
//! never holds the window.

use herdr_shell::{HostError, HostValue};
use mermaid_rs_renderer::{LayoutConfig, RenderOptions, Theme};

/// The longest diagram text drawn; longer text is refused with a note.
pub const MAX_SOURCE: usize = 64 * 1024;

/// Colors a caller may set: each a CSS color, as the mod's theme gives it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Colors {
    pub dark: bool,
    pub fill: Option<String>,
    pub border: Option<String>,
    pub line: Option<String>,
    pub text: Option<String>,
    pub background: Option<String>,
    pub font: Option<String>,
}

impl Colors {
    /// Reads `{dark, fill, border, line, text, background, font}`; anything else is ignored.
    pub fn from_host(v: Option<&HostValue>) -> Self {
        let s = |key: &str| v.and_then(|o| o.get(key)).and_then(HostValue::as_str).filter(|c| is_color(c) || key == "font").map(str::to_owned);
        Colors {
            dark: v.and_then(|o| o.get("dark")).and_then(HostValue::as_bool).unwrap_or(false),
            fill: s("fill"),
            border: s("border"),
            line: s("line"),
            text: s("text"),
            background: s("background"),
            font: s("font").filter(|f| f.len() <= 120 && !f.contains(['<', '>', '"', '&'])),
        }
    }

    fn theme(&self) -> Theme {
        let mut t = if self.dark { Theme::dark() } else { Theme::modern() };
        if let Some(c) = &self.fill {
            t.primary_color = c.clone();
            t.secondary_color = c.clone();
            t.sequence_actor_fill = c.clone();
            t.sequence_note_fill = c.clone();
        }
        if let Some(c) = &self.border {
            t.primary_border_color = c.clone();
            t.sequence_actor_border = c.clone();
            t.sequence_note_border = c.clone();
            t.cluster_border = c.clone();
        }
        if let Some(c) = &self.line {
            t.line_color = c.clone();
            t.sequence_actor_line = c.clone();
        }
        if let Some(c) = &self.text {
            t.primary_text_color = c.clone();
            t.text_color = c.clone();
        }
        if let Some(c) = &self.background {
            t.background = c.clone();
            t.edge_label_background = c.clone();
            t.cluster_background = c.clone();
        }
        if let Some(f) = &self.font {
            t.font_family = f.clone();
        }
        t
    }
}

/// A CSS color the theme may carry into SVG attributes: `#rgb`, `#rrggbb`, `#rrggbbaa`,
/// `transparent`, or a plain color name. Anything else (quotes, brackets, `url(`) is dropped.
fn is_color(c: &str) -> bool {
    match c.strip_prefix('#') {
        Some(hex) => matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()),
        None => !c.is_empty() && c.len() <= 32 && c.bytes().all(|b| b.is_ascii_alphabetic()),
    }
}

/// Draws `source` as an SVG document, or says why it can't (the parser's message).
pub fn svg(source: &str, colors: &Colors) -> Result<String, String> {
    if source.len() > MAX_SOURCE {
        return Err(format!("the diagram is over {} KB", MAX_SOURCE / 1024));
    }
    let options = RenderOptions { theme: colors.theme(), layout: LayoutConfig::default() };
    // A panic in a parser or layout corner is a failed diagram, not a lost mod.
    match std::panic::catch_unwind(|| mermaid_rs_renderer::render_with_options(source, options)) {
        Ok(Ok(svg)) => Ok(svg),
        Ok(Err(e)) => Err(first_line(&e.to_string())),
        Err(_) => Err("the diagram couldn't be drawn".to_owned()),
    }
}

fn first_line(message: &str) -> String {
    let line = message.lines().find(|l| !l.trim().is_empty()).unwrap_or("the diagram couldn't be drawn").trim();
    line.chars().take(200).collect()
}

/// [`svg`] on its own thread, for the `mermaidSvg` host call.
pub fn svg_future(source: String, colors: Colors) -> impl std::future::Future<Output = Result<HostValue, HostError>> + Send {
    let (tx, rx) = async_channel::bounded(1);
    let run = move || {
        let _ = tx.send_blocking(svg(&source, &colors));
    };
    #[cfg(not(test))]
    std::thread::spawn(run);
    // GPUI tests cannot be woken from a foreign thread (as `exec_future` in `src/mods.rs`).
    #[cfg(test)]
    run();
    async move {
        let svg = rx.recv().await.map_err(|_| HostError::new("the diagram was lost"))?.map_err(HostError::new)?;
        Ok(HostValue::from(svg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flowchart_draws_with_the_given_colors() {
        let colors = Colors { dark: true, fill: Some("#343843".into()), border: Some("#dbbb6f".into()), ..Default::default() };
        let svg = svg("flowchart TD\n  A[Refresh token] --> B{401?}\n  B -- no --> C[Continue]\n", &colors).unwrap();
        assert!(svg.starts_with("<svg") || svg.contains("<svg"), "{svg}");
        assert!(svg.contains("Refresh token") && svg.contains("#dbbb6f"), "{svg}");
    }

    #[test]
    fn a_broken_diagram_says_why_in_one_line() {
        let err = svg("flowchart TD\n  A[open --> B\n", &Colors::default()).unwrap_err();
        assert!(!err.is_empty() && !err.contains('\n'), "{err}");
        let err = svg("not a diagram at all", &Colors::default()).unwrap_err();
        assert!(!err.contains('\n'), "{err}");
    }

    #[test]
    fn oversized_text_is_refused() {
        let big = format!("flowchart TD\n{}", "  A --> B\n".repeat(MAX_SOURCE / 8));
        assert!(svg(&big, &Colors::default()).unwrap_err().contains("KB"));
    }

    #[test]
    fn only_plain_colors_reach_the_svg() {
        assert!(is_color("#fff") && is_color("#1f2020") && is_color("#ffffff17") && is_color("transparent") && is_color("red"));
        for bad in ["", "#ggg", "red\"/><script>", "url(#x)", "rgb(1,2,3)", "#12345"] {
            assert!(!is_color(bad), "{bad}");
        }
    }
}
