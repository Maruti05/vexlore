//! Well-known locations shown in the sidebar.

use std::path::PathBuf;

/// A sidebar shortcut to a well-known folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLink {
    pub label: &'static str,
    pub path: PathBuf,
    /// Name of the bundled icon, without directory or extension.
    pub icon: &'static str,
}

/// Quick-access folders that exist on this machine, in display order.
#[must_use]
pub fn quick_access() -> Vec<QuickLink> {
    let candidates: [(&'static str, &'static str, Option<PathBuf>); 7] = [
        ("Home", "home", dirs::home_dir()),
        ("Desktop", "desktop", dirs::desktop_dir()),
        ("Downloads", "download", dirs::download_dir()),
        ("Documents", "file-text", dirs::document_dir()),
        ("Pictures", "image", dirs::picture_dir()),
        ("Music", "music", dirs::audio_dir()),
        ("Videos", "video", dirs::video_dir()),
    ];
    candidates
        .into_iter()
        .filter_map(|(label, icon, path)| {
            let path = path?;
            path.is_dir().then_some(QuickLink { label, path, icon })
        })
        .collect()
}
