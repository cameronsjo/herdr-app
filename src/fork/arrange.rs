//! FORK(arrange): `tab.arrange`'s pure part (Linear CAM-2384). Puts every pane
//! of a tab in one row, equal widths. `src/window/fork_arrange.rs` runs the
//! command and swaps the tree in.

use crate::layout::{Axis, Kind, Node, Size};

/// The weight a pane counts for: none set is weight 1, a pixel size is none.
fn weight(n: &Node) -> Option<f32> {
    match n.size {
        None => Some(1.0),
        Some(Size::Weight { weight }) => Some(weight),
        Some(Size::Px { .. }) => None,
    }
}

/// `root` as one row of its panes, in `panes()` order, each pane with weight 1
/// and every other field kept; the row keeps the root's id.
///
/// `Err` when the tree holds a stack or a hidden node, so a flatten never
/// shows a pane that was hidden. `Ok(None)` when there is nothing to change:
/// fewer than two panes, or the root is already one row of them with equal weights.
pub fn side_by_side(root: &Node) -> Result<Option<Node>, &'static str> {
    if root
        .walk()
        .iter()
        .any(|n| n.hidden || matches!(n.kind, Kind::Stack { .. }))
    {
        return Err("a stacked or hidden pane group can't be arranged");
    }
    let panes = root.panes();
    if panes.len() < 2 {
        return Ok(None);
    }
    if let Kind::Row { children } = &root.kind
        && children.len() == panes.len()
        && children.iter().all(Node::is_pane)
    {
        let first = weight(&children[0]);
        if first.is_some() && children.iter().all(|c| weight(c) == first) {
            return Ok(None);
        }
    }
    let row = panes
        .into_iter()
        .map(|p| {
            let mut p = p.clone();
            p.size = Some(Size::Weight { weight: 1.0 });
            p
        })
        .collect();
    Ok(Some(Node::container(root.id.clone(), Axis::Row, row)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pane;

    fn weighted(mut n: Node, w: f32) -> Node {
        n.size = Some(Size::Weight { weight: w });
        n
    }

    /// Row(a, Column(b, Row(c, d))) with ids r, k, m on the containers.
    fn nested() -> Node {
        let inner = Node::container("m", Axis::Row, vec![pane("c", "tc"), pane("d", "td")]);
        let col = Node::container("k", Axis::Column, vec![pane("b", "tb"), inner]);
        Node::container("r", Axis::Row, vec![pane("a", "ta"), col])
    }

    fn ids(n: &Node) -> Vec<String> {
        n.panes().iter().map(|p| p.id.clone()).collect()
    }

    #[test]
    fn side_by_side_flattens_rows_and_columns_in_order() {
        let root = nested();
        let out = side_by_side(&root).unwrap().expect("changes");
        assert_eq!(ids(&out), ["a", "b", "c", "d"]);
        let Kind::Row { children } = &out.kind else {
            panic!("not a row")
        };
        assert_eq!(children.len(), 4);
        assert!(children.iter().all(Node::is_pane));
        assert!(
            children
                .iter()
                .all(|c| c.size == Some(Size::Weight { weight: 1.0 }))
        );
        // Arranging the result again changes nothing.
        assert_eq!(side_by_side(&out), Ok(None));
    }

    #[test]
    fn side_by_side_keeps_ids_and_fields() {
        let mut root = nested();
        {
            let b = root.find_mut("b").unwrap();
            b.title = Some("build".into());
            b.min = Some(120.0);
            b.max = Some(900.0);
            b.size = Some(Size::Px { px: 300.0 });
        }
        let out = side_by_side(&root).unwrap().unwrap();
        assert_eq!(out.id, "r");
        let mut want = root.find("b").unwrap().clone();
        want.size = Some(Size::Weight { weight: 1.0 });
        assert_eq!(out.find("b"), Some(&want));
        assert_eq!(out.find("d").unwrap().terminal(), root.find("d").unwrap().terminal());
    }

    #[test]
    fn side_by_side_none_for_one_pane_or_already_arranged() {
        let one = Node::container("r", Axis::Row, vec![pane("a", "ta")]);
        assert_eq!(side_by_side(&one), Ok(None));
        let two = |wa: Option<f32>, wb: Option<f32>| {
            let mut a = pane("a", "ta");
            let mut b = pane("b", "tb");
            a.size = wa.map(|weight| Size::Weight { weight });
            b.size = wb.map(|weight| Size::Weight { weight });
            Node::container("r", Axis::Row, vec![a, b])
        };
        assert_eq!(side_by_side(&two(None, None)), Ok(None));
        assert_eq!(side_by_side(&two(Some(2.0), Some(2.0))), Ok(None));
        assert!(side_by_side(&two(Some(1.0), Some(3.0))).unwrap().is_some());
        // A column of two is not a row.
        let col = Node::container("r", Axis::Column, vec![pane("a", "ta"), pane("b", "tb")]);
        assert!(side_by_side(&col).unwrap().is_some());
        // Unequal pixel sizes are not equal weights.
        let mut px = two(None, None);
        px.find_mut("a").unwrap().size = Some(Size::Px { px: 100.0 });
        assert!(side_by_side(&px).unwrap().is_some());
        let _ = weighted(pane("x", "tx"), 1.0);
    }

    #[test]
    fn side_by_side_refuses_a_stack_or_hidden_node() {
        let stack = Node::new(
            "s",
            Kind::Stack {
                children: vec![pane("b", "tb"), pane("c", "tc")],
                active: None,
                header: None,
            },
        );
        let root = Node::container("r", Axis::Row, vec![pane("a", "ta"), stack]);
        assert!(side_by_side(&root).is_err());
        let mut root = nested();
        root.find_mut("c").unwrap().hidden = true;
        assert!(side_by_side(&root).is_err());
        let mut root = nested();
        root.find_mut("k").unwrap().hidden = true;
        assert!(side_by_side(&root).is_err());
    }
}
