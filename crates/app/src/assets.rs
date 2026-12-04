//! Icons are compiled into the executable, so the app never depends on files
//! next to it. Add a new icon by dropping an SVG into `assets/icons/` and
//! listing it in `ICONS`.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")) as &[u8])),*]
    };
}

const ICONS: &[(&str, &[u8])] = icons![
    "alert-triangle",
    "archive",
    "arrow-down",
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "chevron-right",
    "clipboard",
    "copy",
    "desktop",
    "download",
    "external-link",
    "eye",
    "eye-off",
    "file",
    "file-code",
    "file-text",
    "folder",
    "folder-plus",
    "hard-drive",
    "home",
    "image",
    "link",
    "monitor",
    "moon",
    "music",
    "package",
    "panel-left",
    "pencil",
    "refresh-cw",
    "scissors",
    "search",
    "sun",
    "terminal",
    "trash",
    "video",
    "x",
];

/// The application's asset source for GPUI.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS.iter().find(|(name, _)| *name == path).map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}
