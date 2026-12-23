pub fn time(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn parse_time(text: &str) -> Option<f64> {
    let parts: Vec<_> = text.trim().split(':').collect();
    let (seconds, prefix) = parts.split_last()?;
    if prefix.len() > 2
        || seconds.is_empty()
        || !seconds.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let seconds: f64 = seconds.parse().ok()?;
    if !seconds.is_finite() || (!prefix.is_empty() && seconds >= 60.0) {
        return None;
    }
    let mut minutes = 0u64;
    for (index, part) in prefix.iter().enumerate() {
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let number: u64 = part.parse().ok()?;
        if index != 0 && number >= 60 {
            return None;
        }
        minutes = minutes.checked_mul(60)?.checked_add(number)?;
    }
    Some(minutes as f64 * 60.0 + seconds)
}

pub fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GiB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MiB", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timestamps() {
        assert_eq!(parse_time("02:03:04.250"), Some(7384.25));
        assert_eq!(parse_time("120:04.25"), Some(7204.25));
        assert_eq!(parse_time("45.2"), Some(45.2));
        for invalid in ["NaN", "-1", "0:60", "1:60:0", "1:2:3:4", "1e3", "", "1::2"] {
            assert_eq!(parse_time(invalid), None);
        }
        assert_eq!(time(3599.9996), "01:00:00.000");
    }
}
