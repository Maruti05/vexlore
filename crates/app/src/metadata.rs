//! Persistence for file tags and colour labels.
//!
//! Tags are kept out of the filesystem so they work on any drive or network
//! share. The file lives next to `settings.toml` and is written with the same
//! temp-file + rename dance, so a crash cannot leave it half-written.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vexlore_core::{ColorLabel, TagIndex, TagInfo};

#[derive(Debug, Serialize, Deserialize, Default)]
struct DiskMetadata {
    #[serde(default)]
    entries: Vec<DiskEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskEntry {
    path: PathBuf,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    color: Option<String>,
}

#[must_use]
pub fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Vexlore").join("metadata.toml")
}

#[must_use]
pub fn load() -> TagIndex {
    load_from(&path())
}

#[must_use]
pub fn load_from(path: &Path) -> TagIndex {
    let Ok(text) = fs::read_to_string(path) else {
        return TagIndex::default();
    };
    let disk: DiskMetadata = match toml::from_str(&text) {
        Ok(disk) => disk,
        Err(err) => {
            tracing::warn!(error = %err, "metadata file is invalid; starting with no tags");
            return TagIndex::default();
        }
    };
    let mut index = TagIndex::default();
    for entry in disk.entries {
        let mut info = TagInfo {
            color: entry.color.as_deref().and_then(ColorLabel::from_key),
            tags: Vec::new(),
        };
        info.extend_tags(entry.tags);
        index.set(entry.path, info);
    }
    index
}

pub fn save(index: &TagIndex) -> io::Result<()> {
    save_to(index, &path())
}

pub fn save_to(index: &TagIndex, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut entries: Vec<DiskEntry> = index
        .iter()
        .map(|(path, info)| DiskEntry {
            path: path.clone(),
            tags: info.tags.clone(),
            color: info.color.map(|color| color.key().to_owned()),
        })
        .collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let text = toml::to_string_pretty(&DiskMetadata { entries }).map_err(io::Error::other)?;
    let temp = path.with_extension("toml.tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_tags_and_colours() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("metadata.toml");
        let mut index = TagIndex::default();
        index.set(
            PathBuf::from(r"C:\work\report.pdf"),
            TagInfo {
                tags: vec!["Work".to_owned(), "Urgent".to_owned()],
                color: Some(ColorLabel::Red),
            },
        );
        save_to(&index, &file).expect("save");
        assert_eq!(load_from(&file), index);
    }

    #[test]
    fn corrupt_file_falls_back_to_empty() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("metadata.toml");
        fs::write(&file, "entries = [[[").expect("write");
        assert!(load_from(&file).is_empty());
    }

    #[test]
    fn unknown_globals_and_colours_are_ignored() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("metadata.toml");
        fs::write(
            &file,
            r#"
[[entries]]
path = "C:\\a.txt"
tags = ["", " one ", "one"]
color = "not-a-colour"
"#,
        )
        .expect("write");
        let index = load_from(&file);
        let info = index.get(Path::new(r"C:\a.txt")).expect("entry");
        assert_eq!(info.tags, ["one"]);
        assert_eq!(info.color, None);
    }
}
