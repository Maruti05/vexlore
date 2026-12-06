//! Capacity information for mounted drives.
//!
//! The sidebar draws a thin usage bar for every drive, matching the one in
//! Windows Explorer. Enumeration happens on a background thread; nothing here
//! blocks the UI.

use std::collections::HashMap;
use std::path::Path;

use sysinfo::Disks;

/// Used and free bytes on one volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DriveSpace {
    pub total: u64,
    pub free: u64,
}

impl DriveSpace {
    /// Bytes currently occupied by files.
    #[must_use]
    pub fn used(self) -> u64 {
        self.total.saturating_sub(self.free)
    }

    /// Occupied fraction in `0.0..=1.0`. A zero-sized volume reads as empty.
    #[must_use]
    pub fn used_ratio(self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            #[allow(clippy::cast_precision_loss)]
            {
                self.used() as f32 / self.total as f32
            }
        }
    }
}

/// Reads capacity for every mounted Windows volume, keyed by drive letter.
///
/// Network shares and unusual mount points without a drive letter are
/// skipped: they get no storage bar rather than a misleading one.
#[must_use]
pub fn drive_spaces() -> HashMap<char, DriveSpace> {
    let disks = Disks::new_with_refreshed_list();
    let mut spaces = HashMap::new();
    for disk in disks.list() {
        if disk.total_space() == 0 {
            continue;
        }
        if let Some(letter) = drive_letter(disk.mount_point()) {
            spaces.insert(
                letter,
                DriveSpace { total: disk.total_space(), free: disk.available_space() },
            );
        }
    }
    spaces
}

/// `C:\` -> `C`, `/mnt/c` -> `None` (only letters are shown in the sidebar).
fn drive_letter(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let mut chars = text.chars();
    let letter = chars.next()?;
    (chars.next()? == ':' && letter.is_ascii_alphabetic()).then(|| letter.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_drive_letters() {
        assert_eq!(drive_letter(Path::new(r"C:\")), Some('C'));
        assert_eq!(drive_letter(Path::new(r"d:\")), Some('D'));
        assert_eq!(drive_letter(Path::new(r"\\server\share")), None);
        assert_eq!(drive_letter(Path::new("/mnt/c")), None);
    }

    #[test]
    fn usage_maths_is_saturating() {
        let space = DriveSpace { total: 100, free: 40 };
        assert_eq!(space.used(), 60);
        assert!((space.used_ratio() - 0.6).abs() < f32::EPSILON);
        assert_eq!(DriveSpace::default().used_ratio(), 0.);
        assert_eq!(DriveSpace { total: 10, free: 20 }.used(), 0);
    }
}
