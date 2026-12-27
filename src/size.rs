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

#[cfg(test)]
mod tests {
    use super::format;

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
