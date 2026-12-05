//! Picking rows in the left lists, like Finder (AppModel.swift `click` :1212): a click picks one
//! row, Ctrl adds or takes away a row, Shift picks the rows from the chosen one to this one; and
//! ↑ ↓ move the choice (`stepLayerRow` :2008).
use std::collections::HashSet;

/// The chosen row, and the picked ones (empty = just the chosen one).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked { pub focus: Option<String>, pub picks: HashSet<String> }

impl Picked {
    /// `order`: the rows as the list shows them. `focus`: the row shown as chosen now.
    pub fn click(&self, id: &str, focus: Option<&str>, order: &[String], ctrl: bool, shift: bool) -> Picked {
        let one = |id: &str| Picked { focus: Some(id.to_string()), picks: HashSet::new() };
        let more_than_one = |s: HashSet<String>| if s.len() > 1 { s } else { HashSet::new() };
        if ctrl {
            let mut p = self.picks.clone();
            if p.is_empty() { p.extend(focus.map(String::from)); }
            if !p.remove(id) { p.insert(id.to_string()); }
            let mut f = focus.map(String::from);
            if p.contains(id) { f = Some(id.to_string()); }
            else if f.as_ref().map(|f| !p.contains(f)).unwrap_or(true) { f = Some(order.iter().find(|o| p.contains(*o)).cloned().unwrap_or(id.to_string())); }
            return Picked { focus: f, picks: more_than_one(p) };
        }
        if let (true, Some(f)) = (shift, focus) {
            if let (Some(a), Some(b)) = (order.iter().position(|o| o == f), order.iter().position(|o| o == id)) {
                return Picked { focus: Some(f.to_string()), picks: more_than_one(order[a.min(b)..=a.max(b)].iter().cloned().collect()) };
            }
        }
        one(id)
    }

    /// Whether this row is lit. `focus`: the row shown as chosen now.
    pub fn lit(&self, id: &str, focus: Option<&str>) -> bool { if self.picks.is_empty() { focus == Some(id) } else { self.picks.contains(id) } }

    /// The rows an action on `id` takes: all picked when it is one of them, else it alone (a
    /// right-click on another row acts on that row only, like Finder).
    pub fn target(&self, id: &str, order: &[String]) -> Vec<String> {
        if self.picks.contains(id) { order.iter().filter(|o| self.picks.contains(*o)).cloned().collect() } else { vec![id.to_string()] }
    }
}

/// The row `by` rows below (or above) `from`, stopping at the ends; None: nothing to move to.
pub fn step(order: &[String], from: Option<&str>, by: i32) -> Option<String> {
    let i = order.iter().position(|o| Some(o.as_str()) == from)?;
    let j = (i as i32 + by).clamp(0, order.len() as i32 - 1) as usize;
    (j != i).then(|| order[j].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<String> { ["a", "b", "c", "d"].map(String::from).to_vec() }
    fn set(s: &[&str]) -> HashSet<String> { s.iter().map(|x| x.to_string()).collect() }

    #[test]
    fn rows_are_picked_as_in_finder() {
        let o = rows();
        let p = Picked::default().click("b", Some("a"), &o, false, false);
        assert_eq!((p.focus.as_deref(), p.picks.len()), (Some("b"), 0));
        // Shift: from the chosen row to this one
        let p = p.click("d", Some("b"), &o, false, true);
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("b"), set(&["b", "c", "d"])));
        // Ctrl takes one away; taking the chosen one moves the choice to the first picked
        let p = p.click("b", Some("b"), &o, true, false);
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("c"), set(&["c", "d"])));
        // down to one row: no picks left over
        let p = p.click("d", Some("c"), &o, true, false);
        assert_eq!((p.focus.as_deref(), p.picks.len()), (Some("c"), 0));
        // Ctrl from a single choice picks both
        let p = p.click("a", Some("c"), &o, true, false);
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("a"), set(&["a", "c"])));
        assert!(p.lit("c", Some("a")) && !p.lit("b", Some("a")));
        assert_eq!((p.target("c", &o), p.target("b", &o)), (vec!["a".to_string(), "c".into()], vec!["b".to_string()]));
    }

    #[test]
    fn the_arrows_stop_at_the_ends() {
        let o = rows();
        assert_eq!(step(&o, Some("b"), 1).as_deref(), Some("c"));
        assert_eq!(step(&o, Some("d"), 1), None);
        assert_eq!(step(&o, Some("a"), -1), None);
        assert_eq!(step(&o, None, 1), None);
    }
}
