//! Sizes as people read them, in thousands like the Finder.

/// `1.5 GB`, `320 KB`, `12 bytes`.
#[must_use]
pub fn format(bytes: u64) -> String {
    const UNITS: [(u64, &str); 4] = [
        (1_000_000_000_000, "TB"),
        (1_000_000_000, "GB"),
        (1_000_000, "MB"),
        (1_000, "KB"),
    ];
    UNITS.iter().find(|(unit, _)| bytes >= *unit).map_or_else(
        || format!("{bytes} bytes"),
        |(unit, name)| {
            let tenths = bytes / (unit / 10);
            if tenths >= 1000 {
                format!("{} {name}", tenths / 10)
            } else {
                format!("{}.{} {name}", tenths / 10, tenths % 10)
            }
        },
    )
}

/// `+1.5 GB`, `-320 KB`.
#[must_use]
pub fn change(bytes: i64) -> String {
    let sign = match bytes {
        0 => "",
        ..0 => "-",
        _ => "+",
    };
    format!("{sign}{}", format(bytes.unsigned_abs()))
}

/// `1,423,563`.
#[must_use]
pub fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// `1 file`, `2,000 files`.
#[must_use]
pub fn number_of(number: u64, what: &str) -> String {
    let s = if number == 1 { "" } else { "s" };
    format!("{} {what}{s}", count(number))
}

/// To the byte: `1,423,563 bytes`.
#[must_use]
pub fn exact(bytes: u64) -> String {
    number_of(bytes, "byte")
}

#[cfg(test)]
mod tests {
    use super::{count, format};

    #[test]
    fn counts_have_a_comma_every_three_digits() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(count(123_456), "123,456");
        assert_eq!(count(1_423_563), "1,423,563");
    }

    #[test]
    fn sizes_use_the_largest_unit_that_fits() {
        assert_eq!(format(0), "0 bytes");
        assert_eq!(format(999), "999 bytes");
        assert_eq!(format(1_000), "1.0 KB");
        assert_eq!(format(1_550_000_000), "1.5 GB");
        assert_eq!(format(320_400_000), "320 MB");
        assert_eq!(format(20_000_000_000_000), "20.0 TB");
    }
}
