//! FORK(astrolabe-session): Compact unified diff builder for `Edit` and `Write`
//! tool calls, producing `+added / -removed` line counts and a capped inline
//! preview (~20 lines) for the chat timeline plus full lines for the Files tab.

use serde_json::Value;

/// Maximum number of diff lines shown inline in the chat timeline before truncation.
pub const INLINE_PREVIEW_MAX_LINES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffSummary {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<DiffLine>,
    pub truncated_inline: usize,
}

impl DiffSummary {
    /// Returns the first `INLINE_PREVIEW_MAX_LINES` lines for inline timeline cards.
    pub fn inline_lines(&self) -> &[DiffLine] {
        let end = self.lines.len().min(INLINE_PREVIEW_MAX_LINES);
        &self.lines[..end]
    }
}

/// Builds a compact diff from an `Edit`, `MultiEdit`, or `Write` tool call's JSON input.
pub fn diff_from_tool_input(tool_name: &str, input: &Value) -> Option<DiffSummary> {
    let obj = input.as_object()?;
    let path = obj
        .get("file_path")
        .or_else(|| obj.get("path"))
        .or_else(|| obj.get("notebook_path"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();

    match tool_name {
        "Edit" => {
            let old = obj.get("old_string").and_then(Value::as_str).unwrap_or("");
            let new = obj.get("new_string").and_then(Value::as_str).unwrap_or("");
            Some(build_unified_diff(&path, old, new))
        }
        "MultiEdit" => {
            let edits = obj.get("edits").and_then(Value::as_array)?;
            let mut lines = Vec::new();
            let mut added = 0usize;
            let mut removed = 0usize;
            for edit in edits {
                let old = edit.get("old_string").and_then(Value::as_str).unwrap_or("");
                let new = edit.get("new_string").and_then(Value::as_str).unwrap_or("");
                let part = build_unified_diff(&path, old, new);
                added += part.added;
                removed += part.removed;
                lines.extend(part.lines);
            }
            let truncated_inline = lines.len().saturating_sub(INLINE_PREVIEW_MAX_LINES);
            Some(DiffSummary { path, added, removed, lines, truncated_inline })
        }
        "Write" => {
            let content = obj.get("content").and_then(Value::as_str).unwrap_or("");
            let lines: Vec<DiffLine> = content
                .lines()
                .map(|l| DiffLine { kind: DiffLineKind::Added, text: l.to_owned() })
                .collect();
            let added = lines.len();
            let truncated_inline = lines.len().saturating_sub(INLINE_PREVIEW_MAX_LINES);
            Some(DiffSummary { path, added, removed: 0, lines, truncated_inline })
        }
        _ => None,
    }
}

/// Computes a compact line-level unified diff between `old_text` and `new_text`.
/// Strips common leading/trailing context beyond 2 context lines so the inline
/// preview stays focused on the changed hunk.
pub fn build_unified_diff(path: &str, old_text: &str, new_text: &str) -> DiffSummary {
    let old_lines: Vec<&str> = old_text.lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();

    let mut prefix = 0usize;
    while prefix < old_lines.len() && prefix < new_lines.len() && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }

    let mut suffix = 0usize;
    while suffix + prefix < old_lines.len()
        && suffix + prefix < new_lines.len()
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];

    let mut lines = Vec::with_capacity(old_mid.len() + new_mid.len() + 4);
    let ctx_before_start = prefix.saturating_sub(2);
    for &l in &old_lines[ctx_before_start..prefix] {
        lines.push(DiffLine { kind: DiffLineKind::Context, text: l.to_owned() });
    }
    for &l in old_mid {
        lines.push(DiffLine { kind: DiffLineKind::Removed, text: l.to_owned() });
    }
    for &l in new_mid {
        lines.push(DiffLine { kind: DiffLineKind::Added, text: l.to_owned() });
    }
    let ctx_after_end = suffix.min(2);
    for &l in &old_lines[old_lines.len() - suffix..old_lines.len() - suffix + ctx_after_end] {
        lines.push(DiffLine { kind: DiffLineKind::Context, text: l.to_owned() });
    }

    let added = new_mid.len();
    let removed = old_mid.len();
    let truncated_inline = lines.len().saturating_sub(INLINE_PREVIEW_MAX_LINES);
    DiffSummary { path: path.to_owned(), added, removed, lines, truncated_inline }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edit_diff_counts_and_caps_inline_preview() {
        let input = json!({
            "file_path": "src/main.rs",
            "old_string": "a\nb\nc\nd\ne",
            "new_string": "a\nb\nX\nY\nd\ne",
        });
        let diff = diff_from_tool_input("Edit", &input).unwrap();
        assert_eq!(diff.path, "src/main.rs");
        assert_eq!(diff.added, 2);
        assert_eq!(diff.removed, 1);
        assert_eq!(diff.truncated_inline, 0);
        assert!(diff.lines.iter().any(|l| l.kind == DiffLineKind::Removed && l.text == "c"));
        assert!(diff.lines.iter().any(|l| l.kind == DiffLineKind::Added && l.text == "X"));
    }

    #[test]
    fn write_diff_truncates_inline_at_twenty_lines() {
        let content = (0..35).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let diff = diff_from_tool_input("Write", &json!({"file_path": "new.txt", "content": content})).unwrap();
        assert_eq!(diff.added, 35);
        assert_eq!(diff.removed, 0);
        assert_eq!(diff.inline_lines().len(), INLINE_PREVIEW_MAX_LINES);
        assert_eq!(diff.truncated_inline, 15);
    }
}
