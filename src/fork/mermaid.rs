//! FORK(mermaid): Mermaid diagrams drawn natively, for mods.
//!
//! `mermaidSvg(source, colors?)` in `defaults/herdr.d.ts` reaches [`svg_future`]
//! through one seam in `src/mods.rs`. It is made for the Doc pane, which shows
//! each ```mermaid block in Read as the SVG this returns. Drawing runs on one worker thread
//! (`mermaid-rs-renderer`: pure Rust, no browser or Node), so a large diagram
//! never holds the window and at most one core is ever busy with diagrams.
//!
//! Diagram text comes from documents, and the renderer copies `style`/`linkStyle`
//! values into the SVG raw, so [`check_markup`] parses the output and refuses any
//! that carries elements or links an image should not (`<image>`, `<script>`,
//! `on*=`, outside `href`s, `url(` that isn't `#`). GPUI's SVG loader reads local
//! files for `<image href>`, which is why this check exists. (It also refuses the
//! C4 Person shape, which the renderer draws as an `<image>`.)

use herdr_shell::{HostError, HostValue};
use mermaid_rs_renderer::{LayoutConfig, Theme, compute_layout, parse_mermaid_strict, render_svg};

/// The longest diagram text drawn; longer text is refused with a note.
pub const MAX_SOURCE: usize = 16 * 1024;
/// The most lines drawn.
pub const MAX_LINES: usize = 200;
/// The most shapes and links drawn. Layout time grows fast with links: a dense
/// 100-link graph takes about 3 s, 150 links about 7 s, and a drawing can't be
/// cancelled once started. Under all the caps here typical diagrams draw in
/// 1-3 s; the worst found (a hub with a very long label and 80 links) takes
/// about 15 s, on the one worker.
pub const MAX_NODES: usize = 300;
pub const MAX_EDGES: usize = 80;
/// The most label text across all shapes and links (other text, such as notes and
/// titles, is bounded by [`MAX_SOURCE`] and drew fast in testing). Long labels slow layout as
/// much as links do.
pub const MAX_LABEL_BYTES: usize = 4 * 1024;
/// The most `&` on one line. `a & b --> c & d` makes every pairing a link, each
/// with its own copy of the label, while parsing: unchecked, one line can ask
/// for gigabytes before any count after parsing runs.
pub const MAX_FANOUT: usize = 8;
/// The most columns (and widest span) in a block diagram.
pub const MAX_COLUMNS: usize = 64;
/// The largest SVG handed back.
const MAX_SVG: usize = 2 * 1024 * 1024;
/// Diagrams waiting for the worker; more are refused rather than queued forever.
#[cfg(not(test))]
const QUEUE: usize = 16;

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
        let s = |key: &str| {
            v.and_then(|o| o.get(key))
                .and_then(HostValue::as_str)
                .filter(|c| is_color(c) || key == "font")
                .map(str::to_owned)
        };
        Colors {
            dark: v
                .and_then(|o| o.get("dark"))
                .and_then(HostValue::as_bool)
                .unwrap_or(false),
            fill: s("fill"),
            border: s("border"),
            line: s("line"),
            text: s("text"),
            background: s("background"),
            font: s("font").filter(|f| is_font(f)),
        }
    }

    fn theme(&self) -> Theme {
        let mut t = if self.dark {
            Theme::dark()
        } else {
            Theme::modern()
        };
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
        Some(hex) => {
            matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
        }
        None => !c.is_empty() && c.len() <= 32 && c.bytes().all(|b| b.is_ascii_alphabetic()),
    }
}

/// A font list for the SVG's `<style>`: names, spaces, commas and quotes only, so it
/// can't close the CSS rule it lands in.
fn is_font(f: &str) -> bool {
    !f.is_empty()
        && f.len() <= 120
        && f.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ,'_-".contains(&b))
}

/// Draws `source` as an SVG document, or says why it can't (the parser's message).
/// Nothing in here can take the worker down: a panic anywhere is a failed diagram.
pub fn svg(source: &str, colors: &Colors) -> Result<String, String> {
    if source.len() > MAX_SOURCE {
        return Err(format!("the diagram is over {} KB", MAX_SOURCE / 1024));
    }
    if source.lines().count() > MAX_LINES {
        return Err(format!("the diagram is over {MAX_LINES} lines"));
    }
    if source
        .lines()
        .any(|line| line.matches('&').count() > MAX_FANOUT)
    {
        return Err(format!("a line joins over {MAX_FANOUT} shapes with &"));
    }
    let theme = colors.theme();
    let draw = || {
        let parsed = parse_mermaid_strict(source).map_err(|e| first_line(&e.to_string()))?;
        let graph = &parsed.graph;
        // Size is checked after parsing: one line can hold many links (`a & b --> c & d`).
        let c4 = &graph.c4;
        if graph.nodes.len() + c4.shapes.len() + c4.boundaries.len() > MAX_NODES
            || graph.edges.len() + c4.rels.len() > MAX_EDGES
        {
            return Err(format!(
                "the diagram has over {MAX_NODES} shapes or {MAX_EDGES} links"
            ));
        }
        // A block diagram's `columns N` and `id:N` spans size arrays in layout: a huge
        // N aborts the app on allocation or spins for minutes.
        if let Some(block) = &graph.block {
            let widest = block
                .nodes
                .iter()
                .map(|n| n.span)
                .chain(block.columns)
                .max()
                .unwrap_or(0);
            if widest > MAX_COLUMNS || block.nodes.len() > MAX_NODES {
                return Err(format!(
                    "the block diagram is over {MAX_COLUMNS} columns or {MAX_NODES} blocks"
                ));
            }
        }
        // C4 layout walks boundaries by parent id with no cycle guard: a boundary that
        // reuses an id (the parser's own root is `global`) recurses until the stack overflows,
        // which aborts the app instead of failing the diagram.
        let mut boundary_ids = std::collections::HashSet::new();
        if !c4
            .boundaries
            .iter()
            .all(|b| boundary_ids.insert(b.id.as_str()))
        {
            return Err("two C4 boundaries share an id (`global` is taken)".to_owned());
        }
        let c4_labels = c4
            .shapes
            .iter()
            .flat_map(|s| {
                [
                    Some(&s.label),
                    s.type_label.as_ref(),
                    s.techn.as_ref(),
                    s.descr.as_ref(),
                ]
            })
            .chain(c4.boundaries.iter().flat_map(|b| {
                [
                    Some(&b.label),
                    Some(&b.boundary_type),
                    b.descr.as_ref(),
                    None,
                ]
            }))
            .chain(
                c4.rels
                    .iter()
                    .flat_map(|r| [Some(&r.label), r.techn.as_ref(), r.descr.as_ref(), None]),
            )
            .map(|l| l.map_or(0, String::len))
            .sum::<usize>();
        let labels: usize = c4_labels
            + graph.nodes.values().map(|n| n.label.len()).sum::<usize>()
            + graph
                .edges
                .iter()
                .flat_map(|e| [&e.label, &e.start_label, &e.end_label])
                .map(|l| l.as_ref().map_or(0, String::len))
                .sum::<usize>();
        if labels > MAX_LABEL_BYTES {
            return Err(format!(
                "the diagram's labels are over {} KB",
                MAX_LABEL_BYTES / 1024
            ));
        }
        let layout_config = LayoutConfig::default();
        let layout = compute_layout(graph, &theme, &layout_config);
        let svg = render_svg(&layout, &theme, &layout_config);
        if svg.len() > MAX_SVG {
            return Err("the drawing is too large".to_owned());
        }
        check_markup(&svg)?;
        Ok(svg)
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw))
        .unwrap_or_else(|_| Err("the diagram couldn't be drawn".to_owned()))
}

/// Refuses an SVG that does more than draw shapes and text: script or embedding
/// elements, `on*` handlers, links other than `#id` and http(s), `url(` that
/// points outside the document, or a style import. Diagram text reaches the SVG
/// through the renderer's unescaped style values, so this checks the output, not
/// the input, with a real XML parser (entities resolved, quotes respected).
/// Output that doesn't parse is refused too.
pub fn check_markup(svg: &str) -> Result<(), String> {
    const ELEMENTS: [&str; 13] = [
        "script",
        "foreignobject",
        "image",
        "img",
        "iframe",
        "object",
        "embed",
        "feimage",
        "animate",
        "set",
        "handler",
        "audio",
        "video",
    ];
    let refuse = |what: &str| {
        Err(format!(
            "the diagram uses {what}, which a drawing can't carry"
        ))
    };
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: 1_000_000,
        ..Default::default()
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(svg, options) else {
        return refuse("markup that doesn't parse");
    };
    for node in doc.descendants() {
        if node.is_pi() {
            return refuse("a processing instruction");
        }
        if node.is_text() {
            let in_style = node
                .parent()
                .is_some_and(|p| p.tag_name().name().eq_ignore_ascii_case("style"));
            let text = node.text().unwrap_or_default().to_ascii_lowercase();
            // A backslash is a CSS escape (`u\72l(`), which a textual check can't see through.
            if in_style
                && (text.contains("@import") || text.contains('\\') || !local_urls_only(&text))
            {
                return refuse("a style that loads something outside it");
            }
            continue;
        }
        if !node.is_element() {
            continue;
        }
        let name = node.tag_name().name().to_ascii_lowercase();
        if ELEMENTS.contains(&name.as_str()) {
            return refuse(&format!("a <{name}> element"));
        }
        for attr in node.attributes() {
            let attr_name = attr.name().to_ascii_lowercase();
            let value = attr.value().trim().to_ascii_lowercase();
            if attr_name.starts_with("on") {
                return refuse("an event handler");
            }
            let link = attr_name == "href" || attr_name == "src";
            if link
                && !(value.starts_with('#')
                    || value.starts_with("https://")
                    || value.starts_with("http://"))
            {
                return refuse("a link to something outside it");
            }
            if value.contains('\\') || !local_urls_only(&value) {
                return refuse("a style that loads something outside it");
            }
        }
    }
    Ok(())
}

/// Every `url(` in `css` points inside the document (`url(#id)`, quotes allowed).
fn local_urls_only(css: &str) -> bool {
    css.match_indices("url(").all(|(i, _)| {
        css[i + 4..]
            .trim_start_matches([' ', '\t', '"', '\''])
            .starts_with('#')
    })
}

fn first_line(message: &str) -> String {
    let line = message
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("the diagram couldn't be drawn")
        .trim();
    line.chars().take(200).collect()
}

#[cfg(not(test))]
type Job = (
    String,
    Colors,
    async_channel::Sender<Result<String, String>>,
);

/// The one diagram worker, started on first use. Its larger stack covers the
/// renderer's recursive layout; an overflow there would abort the app, not panic.
#[cfg(not(test))]
fn worker() -> Option<&'static std::sync::mpsc::SyncSender<Job>> {
    static WORKER: std::sync::OnceLock<Option<std::sync::mpsc::SyncSender<Job>>> =
        std::sync::OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(QUEUE);
            let run = move || {
                for (source, colors, reply) in rx {
                    // Nobody is waiting (the mod closed): skip the drawing.
                    if reply.is_closed() {
                        continue;
                    }
                    let _ = reply.send_blocking(svg(&source, &colors));
                }
            };
            std::thread::Builder::new()
                .name("mermaid".into())
                .stack_size(16 * 1024 * 1024)
                .spawn(run)
                .ok()
                .map(|_| tx)
        })
        .as_ref()
}

/// [`svg`] on the diagram worker, for the `mermaidSvg` host call.
pub fn svg_future(
    source: String,
    colors: Colors,
) -> impl std::future::Future<Output = Result<HostValue, HostError>> + Send {
    let (tx, rx) = async_channel::bounded(1);
    #[cfg(not(test))]
    {
        let queued = match worker() {
            Some(w) => w
                .try_send((source, colors, tx.clone()))
                .map_err(|e| match e {
                    std::sync::mpsc::TrySendError::Full(_) => {
                        "too many diagrams are waiting to be drawn"
                    }
                    std::sync::mpsc::TrySendError::Disconnected(_) => "the diagram worker stopped",
                }),
            None => Err("the diagram worker couldn't start"),
        };
        if let Err(e) = queued {
            let _ = tx.send_blocking(Err(e.to_owned()));
        }
    }
    // GPUI tests cannot be woken from a foreign thread (as `exec_future` in `src/mods.rs`).
    #[cfg(test)]
    let _ = tx.send_blocking(svg(&source, &colors));
    async move {
        let svg = rx
            .recv()
            .await
            .map_err(|_| HostError::new("the diagram was lost"))?
            .map_err(HostError::new)?;
        Ok(HostValue::from(svg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flowchart_draws_with_the_given_colors() {
        let colors = Colors {
            dark: true,
            fill: Some("#343843".into()),
            border: Some("#dbbb6f".into()),
            ..Default::default()
        };
        let svg = svg(
            "flowchart TD\n  A[Refresh token] --> B{401?}\n  B -- no --> C[Continue]\n",
            &colors,
        )
        .unwrap();
        assert!(svg.contains("<svg"), "{svg}");
        assert!(
            svg.contains("Refresh token") && svg.contains("#dbbb6f"),
            "{svg}"
        );
    }

    #[test]
    fn a_broken_diagram_says_why_in_one_line() {
        let err = svg(
            "flowchart TD\n  subgraph one\n  A --> B\n",
            &Colors::default(),
        )
        .unwrap_err();
        assert!(!err.is_empty() && !err.contains('\n'), "{err}");
        let err = svg("not a diagram at all", &Colors::default()).unwrap_err();
        assert!(!err.contains('\n'), "{err}");
    }

    #[test]
    fn oversized_text_is_refused() {
        let big = format!("flowchart TD\n  A --> B{}\n", "x".repeat(MAX_SOURCE));
        assert!(svg(&big, &Colors::default()).unwrap_err().contains("KB"));
        let long = format!("flowchart TD\n{}", "  A --> B\n".repeat(MAX_LINES));
        assert!(
            svg(&long, &Colors::default())
                .unwrap_err()
                .contains("lines")
        );
        // Two lines, 625 links: refused before layout, not drawn for a minute.
        let a = (0..25)
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>()
            .join(" & ");
        let b = (0..25)
            .map(|i| format!("b{i}"))
            .collect::<Vec<_>>()
            .join(" & ");
        let dense = format!("flowchart TD\n  {a} --> {b}\n");
        assert!(
            svg(&dense, &Colors::default())
                .unwrap_err()
                .contains("joins over")
        );
        // Within the & limit, a long label shared by many links counts once per link.
        let label = "x".repeat(400);
        let shared =
            format!("flowchart TD\n  a0 & a1 & a2 & a3 -- {label} --> b0 & b1 & b2 & b3\n");
        assert!(
            svg(&shared, &Colors::default())
                .unwrap_err()
                .contains("labels")
        );
        let edges: String = (0..=MAX_EDGES)
            .map(|i| format!("  n{i} --> n{}\n", i + 1))
            .collect();
        assert!(
            svg(&format!("flowchart TD\n{edges}"), &Colors::default())
                .unwrap_err()
                .contains("links")
        );
    }

    #[test]
    fn styles_that_smuggle_markup_are_refused() {
        let colors = Colors::default();
        for source in [
            "flowchart TD\n  A --> B\n  linkStyle 0 stroke:red\"/><image href=\"file:///etc/hostname\" width=\"9\" height=\"9\"/><path d=\"\n",
            "flowchart TD\n  A --> B\n  style A fill:blue\" onload=\"x\n",
            "flowchart TD\n  A --> B\n  style A fill:blue\" x=\">\" onload=\"x\n",
            "flowchart TD\n  A --> B\n  style A fill:blue\" x=\">\" stroke=\"url(file:///x)\n",
            // A multibyte character before `=` once panicked a hand-rolled scanner.
            "flowchart TD\n  A --> B\n  style A fill:\u{e9}a=b\" onload=\"x\n",
        ] {
            let err = svg(source, &colors).unwrap_err();
            assert!(err.contains("can't carry"), "{err}");
        }
        assert!(
            svg(
                "flowchart TD\n  A --> B\n  style A fill:#f9f,stroke:#333\n",
                &colors
            )
            .is_ok()
        );
    }

    #[test]
    fn limits_hold_at_their_edges() {
        let colors = Colors::default();
        let amps = |n: usize| {
            (0..=n)
                .map(|i| format!("a{i}"))
                .collect::<Vec<_>>()
                .join(" & ")
        };
        assert!(
            svg(
                &format!("flowchart TD\n  {} --> B\n", amps(MAX_FANOUT)),
                &colors
            )
            .is_ok()
        );
        let err = svg(
            &format!("flowchart TD\n  {} --> B\n", amps(MAX_FANOUT + 1)),
            &colors,
        )
        .unwrap_err();
        assert!(err.contains("joins over"), "{err}");
        assert!(svg("flowchart TD\n  A[R&D] --> B[Q&amp;A]\n", &colors).is_ok());
        for block in [
            "block-beta\n  columns 1099511627776\n  a b c\n",
            "block-beta\n  columns 3\n  a:100000000 b c\n",
        ] {
            let err = svg(block, &colors).unwrap_err();
            assert!(err.contains("columns"), "{err}");
        }
        assert!(svg("block-beta\n  columns 3\n  a:2 b c\n", &colors).is_ok());
        // With no `columns`, every block sits in one row: bounded by the block cap.
        let row = (0..MAX_NODES)
            .map(|i| format!("b{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(svg(&format!("block-beta\n  {row}\n"), &colors).is_ok());
    }

    #[test]
    fn c4_diagrams_count_toward_the_limits() {
        let colors = Colors::default();
        let looped = "C4Context\n  Boundary(global, \"Loop\") {\n  }\n";
        assert!(
            svg(looped, &colors)
                .unwrap_err()
                .contains("boundaries share")
        );
        let twice = "C4Context\n  Boundary(b, \"B\") {\n    Boundary(b, \"B\") {\n    }\n  }\n";
        assert!(
            svg(twice, &colors)
                .unwrap_err()
                .contains("boundaries share")
        );
        let siblings = "C4Context\n  Boundary(b, \"B\") {\n  }\n  Boundary(b, \"B\") {\n  }\n";
        assert!(
            svg(siblings, &colors)
                .unwrap_err()
                .contains("boundaries share")
        );
        // Unique ids nest as a tree; the line and shape caps bound its depth.
        let deep = (0..MAX_LINES - 1)
            .map(|i| format!("Boundary(b{i}, \"B\") {{"))
            .collect::<Vec<_>>()
            .join("\n");
        if let Err(e) = svg(&format!("C4Context\n{deep}\n"), &colors) {
            panic!("{e}");
        }
        let ok = "C4Context\n  Boundary(b1, \"B\") {\n    System(s, \"Sys\")\n  }\n";
        assert!(svg(ok, &colors).is_ok());
        let rels = (0..=MAX_EDGES)
            .map(|_| "  Rel(a, b, \"uses\")".to_owned())
            .collect::<Vec<_>>()
            .join("\n");
        let many = format!("C4Context\n  System(a, \"A\")\n  System(b, \"B\")\n{rels}\n");
        assert!(svg(&many, &colors).unwrap_err().contains("links"));
        let long = format!(
            "C4Context\n  System(a, \"{}\")\n",
            "x".repeat(MAX_LABEL_BYTES + 1)
        );
        assert!(svg(&long, &colors).unwrap_err().contains("labels"));
    }

    #[test]
    fn links_other_than_web_links_are_refused() {
        let colors = Colors::default();
        assert!(
            svg(
                "flowchart TD\n  A --> B\n  click A \"https://example.com\"\n",
                &colors
            )
            .is_ok()
        );
        let err = svg(
            "flowchart TD\n  A --> B\n  click A \"/docs/a.md\"\n",
            &colors,
        )
        .unwrap_err();
        assert!(err.contains("link"), "{err}");
    }

    #[test]
    fn markup_check_allows_drawing_and_refuses_the_rest() {
        assert!(check_markup(r##"<svg xmlns="http://www.w3.org/2000/svg"><style>svg{font-family:Inter}</style><g><a href="https://x.dev"><rect fill="url(#grad)" marker-end="url( '#arrow')"/></a><text>on=1 url(x) &lt;image&gt;</text></g></svg>"##).is_ok());
        for bad in [
            r#"<svg><image href="/dev/zero"/></svg>"#,
            r#"<svg><rect onclick="x"/></svg>"#,
            r#"<svg xmlns:xlink="http://www.w3.org/1999/xlink"><a xlink:href="javascript:x"/></svg>"#,
            r#"<svg><use href="/etc/hostname"/></svg>"#,
            r#"<svg><rect x=">" onload="x"/></svg>"#,
            r#"<svg><style>rect{fill:url( 'file:///x')}</style></svg>"#,
            r#"<svg><rect fill="&#117;rl(file:///x)"/></svg>"#,
            "<svg><rect fill=\"\u{e9}a=b\"/><rect onload=\"x\"/></svg>",
            "<svg><rect",
            r#"<svg><rect style="fill:url(file:///x)"/></svg>"#,
            r#"<svg><SCRIPT>x</SCRIPT></svg>"#,
            r#"<svg><style>@import "x";</style></svg>"#,
            r#"<svg><?xml-stylesheet href="file:///x"?><rect/></svg>"#,
            r#"<svg><rect fill="u\72l(file:///x)"/></svg>"#,
            r#"<svg><style>rect{fill:u\72l(file:///x)}</style></svg>"#,
        ] {
            assert!(check_markup(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_plain_colors_reach_the_svg() {
        assert!(
            is_color("#fff")
                && is_color("#1f2020")
                && is_color("#ffffff17")
                && is_color("transparent")
                && is_color("red")
        );
        for bad in [
            "",
            "#ggg",
            "red\"/><script>",
            "url(#x)",
            "rgb(1,2,3)",
            "#12345",
        ] {
            assert!(!is_color(bad), "{bad}");
        }
        assert!(is_font("Inter, 'SF Pro', sans-serif"));
        assert!(!is_font("x;}svg{fill:red") && !is_font("a\"b") && !is_font(""));
    }
}
