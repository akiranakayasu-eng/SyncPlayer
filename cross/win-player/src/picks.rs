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

impl Picked {
    /// The far end of the picked rows from `focus` (Shift+↑ ↓ moves it): `focus` itself when one row is chosen.
    fn far_end<'a>(&self, focus: &'a str, order: &'a [String]) -> &'a str {
        let at = |id: &str| order.iter().position(|o| o == id);
        let (Some(f), true) = (at(focus), !self.picks.is_empty()) else { return focus };
        let lit: Vec<usize> = order.iter().enumerate().filter(|(_, o)| self.picks.contains(*o)).map(|(i, _)| i).collect();
        let (lo, hi) = (*lit.first().unwrap_or(&f), *lit.last().unwrap_or(&f));
        if hi > f { &order[hi] } else if lo < f { &order[lo] } else { focus }
    }

    /// Shift+↑ ↓ (Mac `extendRows`): the picked range grows or shrinks by `by` rows from the chosen one.
    pub fn extend(&self, focus: Option<&str>, order: &[String], by: i32) -> Option<Picked> {
        let focus = focus.filter(|f| order.iter().any(|o| o == f))?;
        let end = self.far_end(focus, order);
        let i = order.iter().position(|o| o == end)? as i32;
        let j = (i + by).clamp(0, order.len() as i32 - 1) as usize;
        Some(self.click(&order[j], Some(focus), order, false, true))
    }

    /// Home / End (Shift: the range from the chosen row to the first / last).
    pub fn edge(&self, focus: Option<&str>, order: &[String], last: bool, shift: bool) -> Option<Picked> {
        let to = if last { order.last() } else { order.first() }?;
        Some(self.click(to, focus.filter(|f| order.iter().any(|o| o == f)), order, false, shift))
    }

    /// Ctrl+A (Mac `selectAllRows`): every row, the chosen one kept (else the first).
    pub fn all(focus: Option<&str>, order: &[String]) -> Picked {
        let f = focus.filter(|f| order.iter().any(|o| o == f)).map(String::from).or_else(|| order.first().cloned());
        Picked { focus: f, picks: if order.len() > 1 { order.iter().cloned().collect() } else { HashSet::new() } }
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
    fn shift_arrows_home_end_and_select_all_pick_as_in_a_list() {
        let o = rows();
        // Shift+↓ twice from b: b..d; Shift+↑ once: b..c; three more ↑: a..b (b stays chosen)
        let p = Picked::default().extend(Some("b"), &o, 1).unwrap();
        let p = p.extend(Some("b"), &o, 1).unwrap();
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("b"), set(&["b", "c", "d"])));
        let p = p.extend(Some("b"), &o, -1).unwrap();
        assert_eq!(p.picks, set(&["b", "c"]));
        let p = p.extend(Some("b"), &o, -1).unwrap().extend(Some("b"), &o, -1).unwrap();
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("b"), set(&["a", "b"])));
        // nothing chosen: nothing to extend
        assert!(Picked::default().extend(None, &o, 1).is_none());
        // Home / End move the choice; with Shift they pick to the end
        assert_eq!(Picked::default().edge(Some("b"), &o, true, false).unwrap().focus.as_deref(), Some("d"));
        let p = Picked::default().edge(Some("c"), &o, false, true).unwrap();
        assert_eq!((p.focus.as_deref(), p.picks.clone()), (Some("c"), set(&["a", "b", "c"])));
        // Ctrl+A: all rows, the chosen one kept
        let p = Picked::all(Some("c"), &o);
        assert_eq!((p.focus.as_deref(), p.picks.len()), (Some("c"), 4));
        assert_eq!(Picked::all(None, &o).focus.as_deref(), Some("a"));
        assert_eq!(Picked::all(None, &o[..1]).picks.len(), 0);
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
