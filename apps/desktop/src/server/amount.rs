//! Amounts of data, written and typed the way people say them: "4 GB". A GB is 1024 MB here, as
//! in the server's own messages.

use crate::ServerData;

pub const KB: u64 = 1024;
pub const MB: u64 = 1024 * KB;
pub const GB: u64 = 1024 * MB;
const TB: u64 = 1024 * GB;
const UNITS: [(&str, u64); 4] = [("TB", TB), ("GB", GB), ("MB", MB), ("KB", KB)];

/// For reading: one decimal at most.
pub fn show(bytes: u64) -> String {
    let Some((name, unit)) = UNITS.iter().find(|(_, unit)| bytes >= *unit) else {
        return format!("{bytes} B");
    };
    let tenths = (bytes as f64 / *unit as f64 * 10.0).round() / 10.0;
    if tenths >= 100.0 {
        format!("{tenths:.0} {name}")
    } else {
        format!("{tenths} {name}")
    }
}

/// For a text field: in the largest unit that says it exactly with two decimals and four digits,
/// or else rounded.
pub fn write(bytes: u64) -> String {
    let fits = |unit: u64| {
        let exact = (u128::from(bytes) * 100).is_multiple_of(unit.into());
        bytes >= unit && bytes / unit < 10_000 && exact
    };
    let (name, unit) = UNITS
        .iter()
        .find(|(_, unit)| fits(*unit))
        .or_else(|| UNITS.iter().find(|(_, unit)| bytes >= *unit))
        .unwrap_or(&UNITS[3]);
    let hundredths = (bytes as f64 / *unit as f64 * 100.0).round() / 100.0;
    format!("{hundredths} {name}")
}

/// What a text field says, or `old` when nobody touched it: it may have been rounded.
pub fn read(text: &str, old: u64) -> Option<u64> {
    let text = text.trim();
    if text == write(old) {
        return Some(old);
    }
    let split = text.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))?;
    let (number, unit) = text.split_at(split);
    let number: f64 = number.replace(',', ".").parse().ok()?;
    let unit = unit.trim().to_ascii_uppercase().replace("IB", "B");
    let unit = match unit.as_str() {
        "T" | "TB" => TB,
        "G" | "GB" => GB,
        "M" | "MB" => MB,
        "K" | "KB" => KB,
        _ => return None,
    };
    let bytes = (number * unit as f64).round();
    // The server's numbers are signed.
    (bytes < i64::MAX as f64).then_some(bytes as u64)
}

/// The same in whole MB.
pub fn read_mb(text: &str, old: u32) -> Option<u32> {
    let bytes = read(text, u64::from(old) * MB)?;
    u32::try_from(bytes / MB).ok()
}

/// A field that may be empty.
pub fn read_optional_mb(text: &str, old: Option<u32>) -> Option<Option<u32>> {
    if text.trim().is_empty() {
        return Some(None);
    }
    read_mb(text, old.unwrap_or(0)).map(Some)
}

pub fn write_mb(mb: u32) -> String {
    write(u64::from(mb) * MB)
}

/// The text fields of the four caches, in the order of `CacheKind::ALL`.
pub fn cache_fields(data: &ServerData) -> [&str; 4] {
    [
        data.cache_messages.as_str(),
        data.cache_files.as_str(),
        data.cache_thumbnails.as_str(),
        data.cache_database.as_str(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_read_as_people_write_them() {
        assert_eq!(read("4 GB", 0), Some(4 * GB));
        assert_eq!(read("1,5gb", 0), Some(GB + 512 * MB));
        assert_eq!(read(" 500 MiB ", 0), Some(500 * MB));
        assert_eq!(read("2t", 0), Some(2 * TB));
        for wrong in [
            "",
            "GB",
            "500",
            "-1 GB",
            "1.2.3 GB",
            "4 apples",
            "9999999999 TB",
        ] {
            assert_eq!(read(wrong, 0), None, "{wrong:?}");
        }
        assert_eq!(read_optional_mb(" ", Some(3)), Some(None));
        assert_eq!(read_optional_mb("64 MB", None), Some(Some(64)));
        assert_eq!(read_optional_mb("x", None), None);
    }

    #[test]
    fn a_rounded_amount_nobody_touched_stays_exact() {
        let odd = 5_000_000_000;
        assert_eq!(write(odd), "4.66 GB");
        assert_eq!(read(&write(odd), odd), Some(odd));
        assert_eq!(write(4 * GB), "4 GB");
        assert_eq!(write(1500 * GB), "1500 GB", "not 1.46 TB");
        assert_eq!(write(TB + TB / 2), "1.5 TB");
        assert_eq!(write(0), "0 KB");
        assert_eq!(read(&write(0), 7), Some(0));
    }

    #[test]
    fn amounts_are_short_to_read() {
        assert_eq!(show(0), "0 B");
        assert_eq!(show(1536 * MB), "1.5 GB");
        assert_eq!(show(2 * GB), "2 GB");
        assert_eq!(show(345 * MB + 400 * KB), "345 MB");
    }
}
