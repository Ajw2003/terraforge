//! Numbers in plain words: thousands separators and memory sizes.

/// 412000 -> "412,000".
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Bytes as megabytes, or gigabytes from 1 GB: "220 MB", "2.5 GB".
pub fn memory(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        let gb = mb / 1024.0;
        if (gb - gb.round()).abs() < 0.05 {
            format!("{} GB", gb.round() as u64)
        } else {
            format!("{gb:.1} GB")
        }
    } else if mb >= 10.0 || mb == 0.0 {
        format!("{} MB", mb.round() as u64)
    } else {
        format!("{mb:.1} MB")
    }
}

/// A count of `measure` in words, with its unit where it has one.
pub fn amount(measure: crate::Measure, value: u64) -> String {
    match measure {
        crate::Measure::TextureMemory => memory(value),
        _ => thousands(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_has_commas() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(412_000), "412,000");
        assert_eq!(thousands(5_000_000), "5,000,000");
    }

    #[test]
    fn memory_in_mb_and_gb() {
        assert_eq!(memory(220 * 1024 * 1024), "220 MB");
        assert_eq!(memory(5 * 1024 * 1024 + 300 * 1024), "5.3 MB");
        assert_eq!(memory(2 * 1024 * 1024 * 1024), "2 GB");
        assert_eq!(memory(2560 * 1024 * 1024), "2.5 GB");
    }
}
