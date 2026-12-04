//! Human-friendly formatting for sizes and dates.

use chrono::{DateTime, Datelike, Local};
use std::time::SystemTime;

/// Formats a byte count with binary units, e.g. `1.5 MB`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Formats a modification time: `Today 14:32`, `Yesterday 09:10`, or `12 Mar 2026 08:00`.
#[must_use]
pub fn human_time(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "—".to_owned();
    };
    let local: DateTime<Local> = time.into();
    let today = Local::now().date_naive();
    let date = local.date_naive();
    let days_ago = (today - date).num_days();
    match days_ago {
        0 => format!("Today {}", local.format("%H:%M")),
        1 => format!("Yesterday {}", local.format("%H:%M")),
        _ if date.year() == today.year() => local.format("%d %b %H:%M").to_string(),
        _ => local.format("%d %b %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human_size(300 * 1024 * 1024), "300 MB");
    }

    #[test]
    fn missing_time_is_dash() {
        assert_eq!(human_time(None), "—");
    }
}
