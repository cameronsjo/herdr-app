//! FORK(keys-fill): shipped keys an edited `keys.json` lacks still apply.
//!
//! Upstream uses an edited `keys.json` as it is, so a key shipped after the
//! edit never reaches that person (cameronsjo/herdr-app#229): the whole
//! `browser` section, `cmd-shift-j`, `cmd-shift-k`. This fills them in memory;
//! the file on disk is never rewritten.
//!
//! A shipped binding `keys -> action` in section `s` is added when the person's
//! `s` binds neither those keys nor that action. So a key the person moved
//! stays where they put it, and a key they took for something else stays
//! theirs. A section the person's file lacks is taken whole. To switch a
//! shipped key off, bind it to `"terminal"`.

use serde_json::Value;

/// `user` with every shipped binding from `defaults` it lacks, as JSON text.
/// Text that isn't a JSON object of objects is returned as it is, so the
/// normal parse still reports what is wrong with it.
pub fn fill(user: &str, defaults: &str) -> String {
    let Ok(Value::Object(mut sections)) = serde_json::from_str::<Value>(user) else {
        return user.to_owned();
    };
    if sections.values().any(|v| !v.is_object()) {
        return user.to_owned();
    }
    let Ok(Value::Object(shipped)) = serde_json::from_str::<Value>(defaults) else {
        return user.to_owned();
    };
    let mut changed = false;
    for (section, keys) in shipped {
        let Value::Object(keys) = keys else { continue };
        let Some(Value::Object(mine)) = sections.get_mut(&section) else {
            sections.insert(section, Value::Object(keys));
            changed = true;
            continue;
        };
        let bound: Vec<Value> = mine.values().map(normal).collect();
        for (key, action) in keys {
            if !mine.contains_key(&key) && !bound.contains(&normal(&action)) {
                mine.insert(key, action);
                changed = true;
            }
        }
    }
    if !changed {
        return user.to_owned();
    }
    Value::Object(sections).to_string()
}

/// An action as compared: a string through upstream's renames (`project.` →
/// `space.`), an object as it is.
fn normal(action: &Value) -> Value {
    match action {
        Value::String(s) => Value::String(crate::keys::current(s)),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::fill;
    use serde_json::{Value, json};

    const SHIPPED: &str = r#"{
        "global": {"cmd-t": "tab.new", "cmd-shift-j": "astrolabe-needs-you.oldest-ask"},
        "browser": {"cmd-shift-c": "browser.copy_url"},
        "terminal": {"cmd-f": "terminal.search", "cmd-c": "terminal.copy"}
    }"#;

    fn filled(user: &str) -> Value {
        serde_json::from_str(&fill(user, SHIPPED)).unwrap()
    }

    #[test]
    fn a_missing_section_is_taken_whole() {
        let out = filled(r#"{"global": {"cmd-t": "tab.new"}}"#);
        assert_eq!(out["browser"], json!({"cmd-shift-c": "browser.copy_url"}));
        assert_eq!(out["terminal"], json!({"cmd-f": "terminal.search", "cmd-c": "terminal.copy"}));
    }

    #[test]
    fn a_missing_key_is_added_to_an_edited_section() {
        let out = filled(r#"{"global": {"cmd-t": "tab.new"}, "terminal": {"cmd-c": "terminal.copy"}}"#);
        assert_eq!(out["global"]["cmd-shift-j"], "astrolabe-needs-you.oldest-ask");
        assert_eq!(out["terminal"]["cmd-f"], "terminal.search");
    }

    #[test]
    fn the_persons_own_choices_win() {
        // Moved: the action is bound elsewhere, so the shipped key is not added back.
        // Taken: the keys mean something else, so they stay theirs.
        // Off: bound to "terminal".
        let out = filled(r#"{
            "global": {"cmd-shift-t": "tab.new", "cmd-shift-j": "pane.zoom"},
            "terminal": {"cmd-f": "terminal", "cmd-c": "terminal.copy"}
        }"#);
        assert_eq!(out["global"], json!({"cmd-shift-t": "tab.new", "cmd-shift-j": "pane.zoom"}));
        assert_eq!(out["terminal"]["cmd-f"], "terminal");
    }

    #[test]
    fn a_renamed_action_counts_as_bound() {
        let shipped = r#"{"global": {"cmd-n": "space.new"}}"#;
        let user = r#"{"global": {"cmd-shift-n": "project.new"}}"#;
        assert_eq!(fill(user, shipped), user);
    }

    #[test]
    fn a_complete_file_is_returned_byte_for_byte() {
        let user = r#"{"global":{"cmd-t":"tab.new","cmd-shift-j":"astrolabe-needs-you.oldest-ask"},
            "browser":{"cmd-shift-c":"browser.copy_url"},"terminal":{"cmd-f":"terminal.search","cmd-c":"terminal.copy"}}"#;
        assert_eq!(fill(user, SHIPPED), user);
    }

    #[test]
    fn text_that_will_not_parse_is_left_for_the_normal_error() {
        for bad in ["", "{", "[]", r#"{"global": "tab.new"}"#] {
            assert_eq!(fill(bad, SHIPPED), bad);
        }
    }

    #[test]
    fn object_bindings_are_kept_and_compared_whole() {
        let shipped = r#"{"global": {"cmd-r": {"command": "layout.resize", "args": {"id": "sidebar", "px": 240}}}}"#;
        let user = r#"{"global": {"cmd-shift-r": {"command": "layout.resize", "args": {"id": "sidebar", "px": 240}}}}"#;
        assert_eq!(fill(user, shipped), user);
        let out: Value = serde_json::from_str(&fill(r#"{"global": {}}"#, shipped)).unwrap();
        assert_eq!(out["global"]["cmd-r"]["args"]["px"], 240);
    }

    #[test]
    fn the_shipped_defaults_fill_an_old_file() {
        // Sections present but emptied, and one missing: every shipped key comes back.
        let old = r#"{"global": {}, "terminal": {}}"#;
        let out: Value = serde_json::from_str(&fill(old, crate::keys::DEFAULTS)).unwrap();
        let shipped: Value = serde_json::from_str(crate::keys::DEFAULTS).unwrap();
        for (section, keys) in shipped.as_object().unwrap() {
            for key in keys.as_object().unwrap().keys() {
                assert!(out[section].get(key).is_some(), "{section}.{key} was not filled");
            }
        }
    }
}
