//! Sorting what the Layers and Footage lists show (Mac v0.3.8: AppModel.swift `ListSort`,
//! `nextSort`, `sortedForView`). Only the view changes: the show, and so what is in front, stays.
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    /// Layers' # column (ascending is the list's own order).
    Number,
    Name,
    Length,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sort { pub key: Key, pub ascending: bool }

/// A press on a column: ascending, then descending, then the list's own order again.
pub fn next(now: Option<Sort>, key: Key) -> Option<Sort> {
    match now {
        Some(s) if s.key == key => s.ascending.then_some(Sort { key, ascending: false }),
        _ => Some(Sort { key, ascending: true }),
    }
}

/// # switches between ascending (the list's own order) and descending.
pub fn next_number(now: Option<Sort>) -> Option<Sort> {
    now.is_none().then_some(Sort { key: Key::Number, ascending: false })
}

/// Names as Finder orders them: letters without case, runs of digits as numbers ("clip2" < "clip10").
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) { s.push(c); it.next(); }
                    s
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if o != Ordering::Equal { return o; }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal { return o; }
                x.next();
                y.next();
            }
        }
    }
}

/// The order in which to show `items` (indices into the list's own order).
pub fn order<T>(items: &[T], sort: Option<Sort>, name: impl Fn(&T) -> &str, length: impl Fn(&T) -> f64) -> Vec<usize> {
    let mut ix: Vec<usize> = (0..items.len()).collect();
    let Some(s) = sort else { return ix };
    if s.key == Key::Number {
        if !s.ascending { ix.reverse(); }
        return ix;
    }
    ix.sort_by(|&a, &b| {
        let by_length = if s.key == Key::Length { length(&items[a]).total_cmp(&length(&items[b])) } else { Ordering::Equal };
        let o = by_length.then_with(|| natural(name(&items[a]), name(&items[b])));
        if s.ascending { o } else { o.reverse() }
    });
    ix
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_sort_as_numbers_inside() {
        assert_eq!(natural("clip2", "clip10"), Ordering::Less);
        assert_eq!(natural("Alpha", "bravo"), Ordering::Less);
        assert_eq!(natural("a", "a"), Ordering::Equal);
    }
    #[test]
    fn a_column_goes_up_down_and_off() {
        let one = next(None, Key::Name);
        assert_eq!(one, Some(Sort { key: Key::Name, ascending: true }));
        let two = next(one, Key::Name);
        assert_eq!(two, Some(Sort { key: Key::Name, ascending: false }));
        assert_eq!(next(two, Key::Name), None);
        assert_eq!(next(two, Key::Length), Some(Sort { key: Key::Length, ascending: true }));
        assert_eq!(next_number(next_number(None)), None);
    }
    #[test]
    fn sorting_the_view_by_name_length_and_number() {
        let items = [("bravo", 4.0), ("alpha", 10.0), ("charlie", 7.0)];
        let by = |s| order(&items, s, |i| i.0, |i| i.1);
        assert_eq!(by(None), vec![0, 1, 2]);
        assert_eq!(by(Some(Sort { key: Key::Name, ascending: true })), vec![1, 0, 2]);
        assert_eq!(by(Some(Sort { key: Key::Length, ascending: false })), vec![1, 2, 0]);
        assert_eq!(by(Some(Sort { key: Key::Number, ascending: false })), vec![2, 1, 0]);
    }
}
