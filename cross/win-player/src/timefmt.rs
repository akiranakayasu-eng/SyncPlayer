//! Typed and shown times, as the Mac's `parseTime` / `timeString` (ControlView.swift:4-23).

/// "1:23.5", "0:01:23" or "83.5" → seconds. Digits only read like an After Effects timecode, from
/// the right: 1/100 s, seconds, minutes ("200" = 2 s, "10000" = 1:00). Full-width input works too.
pub fn parse_time(text: &str) -> Option<f64> {
    let half: String = text.chars().map(|c| match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{3000}' => ' ',
        _ => c,
    }).collect();
    let t = half.trim();
    if !t.is_empty() && t.len() <= 8 && t.bytes().all(|b| b.is_ascii_digit()) {
        let n: u64 = t.parse().ok()?;
        return Some((n / 10000) as f64 * 60.0 + ((n / 100) % 100) as f64 + (n % 100) as f64 / 100.0);
    }
    let parts: Vec<Option<f64>> = t.split(':').map(|p| p.trim().parse::<f64>().ok()).collect();
    if parts.len() > 3 || parts.iter().any(|p| !matches!(p, Some(v) if *v >= 0.0 && v.is_finite())) { return None; }
    Some(parts.into_iter().flatten().fold(0.0, |a, v| a * 60.0 + v))
}

/// "m:ss.s"
pub fn time_string(t: f64) -> String {
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    let m = (t as u64) / 60;
    format!("{m}:{:04.1}", t - (m * 60) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digits_read_from_the_right() {
        assert_eq!(parse_time("200"), Some(2.0));
        assert_eq!(parse_time("1550"), Some(15.5));
        assert_eq!(parse_time("10000"), Some(60.0));
        assert_eq!(parse_time("２００"), Some(2.0));
    }
    #[test]
    fn colons_and_decimals() {
        assert_eq!(parse_time("1:23.5"), Some(83.5));
        assert_eq!(parse_time("0:01:23"), Some(83.0));
        assert_eq!(parse_time("83.5"), Some(83.5));
        assert_eq!(parse_time("１：３０"), Some(90.0));
    }
    #[test]
    fn rejects_nonsense() {
        for s in ["", "abc", "1:2:3:4", "-5", "1::2", "inf"] { assert_eq!(parse_time(s), None, "{s}"); }
    }
    #[test]
    fn shows_minutes_and_tenths() {
        assert_eq!(time_string(0.0), "0:00.0");
        assert_eq!(time_string(83.5), "1:23.5");
        assert_eq!(time_string(f64::NAN), "0:00.0");
    }
}
