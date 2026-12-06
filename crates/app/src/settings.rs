//! User settings stored as TOML in `%APPDATA%\Vexlore\settings.toml`.
//!
//! A missing or corrupt file never stops the app: it logs a warning and uses
//! defaults. Saves write to a temporary file first, then rename it into place,
//! so a crash mid-write cannot leave a half-written settings file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vexlore_core::{GroupBy, SortSpec};

/// Light, dark, or follow the Windows colour mode (the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// The next mode in the toolbar cycle: system, light, dark, system.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

/// How the file list is drawn, matching the Windows Explorer view menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Details,
    List,
    Small,
    Medium,
    Large,
    Tiles,
}

impl ViewMode {
    pub const ALL: [Self; 6] =
        [Self::Details, Self::List, Self::Small, Self::Medium, Self::Large, Self::Tiles];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Details => "Details",
            Self::List => "List",
            Self::Small => "Small icons",
            Self::Medium => "Medium icons",
            Self::Large => "Large icons",
            Self::Tiles => "Tiles",
        }
    }
}

/// The shell used by the built-in terminal pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShellKind {
    #[default]
    PowerShell,
    Cmd,
    Wsl,
    GitBash,
}

impl ShellKind {
    pub const ALL: [Self; 4] = [Self::PowerShell, Self::Cmd, Self::Wsl, Self::GitBash];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::PowerShell => "PowerShell",
            Self::Cmd => "Command Prompt",
            Self::Wsl => "WSL",
            Self::GitBash => "Git Bash",
        }
    }

    #[must_use]
    pub fn short_label(self) -> &'static str {
        match self {
            Self::PowerShell => "PowerShell",
            Self::Cmd => "CMD",
            Self::Wsl => "WSL",
            Self::GitBash => "Git Bash",
        }
    }
}

/// Widths in logical pixels of the fixed columns. The filler column takes the rest.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnWidths {
    pub name: f32,
    pub modified: f32,
    pub kind: f32,
    pub size: f32,
}

impl Default for ColumnWidths {
    fn default() -> Self {
        Self { name: 420., modified: 170., kind: 130., size: 96. }
    }
}

/// A saved query shown in the sidebar. `scope` is the root to search; `None`
/// means the user's home folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartFolder {
    pub name: String,
    pub query: String,
    #[serde(default)]
    pub scope: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub show_hidden: bool,
    pub sort: SortSpec,
    pub theme: ThemeMode,
    pub columns: ColumnWidths,
    pub sidebar_collapsed: bool,
    pub view: ViewMode,
    pub group_by: GroupBy,
    /// Folders the user pinned to the sidebar with the context menu.
    pub pinned: Vec<PathBuf>,
    /// Last shell chosen for the built-in terminal.
    pub terminal_shell: ShellKind,
    /// Draw the acrylic window and translucent panels.
    #[serde(default = "default_glass")]
    pub glass: bool,
    /// How strongly panels are frosted, `0.2..=1.0`.
    #[serde(default = "default_frost")]
    pub glass_opacity: f32,
    /// Saved queries shown under Smart folders.
    #[serde(default = "default_smart_folders")]
    pub smart_folders: Vec<SmartFolder>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_hidden: false,
            sort: SortSpec::default(),
            theme: ThemeMode::default(),
            columns: ColumnWidths::default(),
            sidebar_collapsed: false,
            view: ViewMode::default(),
            group_by: GroupBy::default(),
            pinned: Vec::new(),
            terminal_shell: ShellKind::default(),
            glass: default_glass(),
            glass_opacity: default_frost(),
            smart_folders: default_smart_folders(),
        }
    }
}

const fn default_glass() -> bool {
    true
}

const fn default_frost() -> f32 {
    0.9
}

fn default_smart_folders() -> Vec<SmartFolder> {
    vec![
        SmartFolder {
            name: "Large files".to_owned(),
            query: "size:>100mb".to_owned(),
            scope: None,
        },
        SmartFolder {
            name: "Images this week".to_owned(),
            query: "type:image modified:thisweek".to_owned(),
            scope: None,
        },
        SmartFolder {
            name: "Untagged files".to_owned(),
            query: "untagged type:file".to_owned(),
            scope: None,
        },
    ]
}

#[must_use]
pub fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Vexlore").join("settings.toml")
}

#[must_use]
pub fn load() -> Settings {
    load_from(&path())
}

#[must_use]
pub fn load_from(path: &Path) -> Settings {
    match fs::read_to_string(path) {
        Ok(text) => match toml::from_str::<Settings>(&text) {
            Ok(mut settings) => {
                settings.glass_opacity = settings.glass_opacity.clamp(0.2, 1.0);
                settings
            }
            Err(err) => {
                tracing::warn!(error = %err, "settings file is invalid; using defaults");
                Settings::default()
            }
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(err) => {
            tracing::warn!(error = %err, "could not read settings; using defaults");
            Settings::default()
        }
    }
}

pub fn save(settings: &Settings) -> io::Result<()> {
    save_to(settings, &path())
}

pub fn save_to(settings: &Settings, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(settings).map_err(io::Error::other)?;
    let temp = path.with_extension("toml.tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_disk() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("settings.toml");
        let settings = Settings {
            show_hidden: true,
            theme: ThemeMode::Dark,
            sidebar_collapsed: true,
            view: ViewMode::Tiles,
            group_by: GroupBy::Type,
            glass: false,
            glass_opacity: 0.5,
            ..Settings::default()
        };
        save_to(&settings, &file).expect("save");
        assert_eq!(load_from(&file), settings);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("settings.toml");
        fs::write(&file, "show_hidden = [[[").expect("write");
        assert_eq!(load_from(&file), Settings::default());
    }

    #[test]
    fn theme_mode_cycles() {
        assert_eq!(ThemeMode::System.next(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.next(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.next(), ThemeMode::System);
    }

    #[test]
    fn glass_is_enabled_by_default() {
        let settings = Settings::default();
        assert!(settings.glass);
        assert!((settings.glass_opacity - 0.9).abs() < f32::EPSILON);
    }

    #[test]
    fn smart_folder_examples_are_seeded() {
        let names: Vec<String> =
            Settings::default().smart_folders.iter().map(|f| f.name.clone()).collect();
        assert!(names.iter().any(|name| name.contains("Large files")));
        assert!(names.iter().any(|name| name.contains("Images this week")));
        assert!(names.iter().any(|name| name.contains("Untagged")));
    }

    #[test]
    fn missing_glass_fields_fall_back_to_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("settings.toml");
        fs::write(&file, "show_hidden = true").expect("write");
        let settings = load_from(&file);
        assert!(settings.show_hidden);
        assert!(settings.glass);
        assert!((settings.glass_opacity - 0.9).abs() < f32::EPSILON);
    }

    #[test]
    fn frost_is_clamped_on_load() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("settings.toml");
        fs::write(&file, "glass_opacity = 0.01").expect("write");
        assert!((load_from(&file).glass_opacity - 0.2).abs() < f32::EPSILON);
    }
}
