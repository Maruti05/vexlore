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
    "arrow-up-down",
    "check",
    "chevron-down",
    "grid-lg",
    "grid-md",
    "grid-sm",
    "hash",
    "info",
    "layers",
    "list",
    "rows",
    "tiles",
    "archive",
    "arrow-down",
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "badge-check",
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
    "pin",
    "refresh-cw",
    "scissors",
    "search",
    "send",
    "settings",
    "share",
    "sun",
    "tag",
    "terminal",
    "trash",
    "video",
    "x",
    // Official file-type logos from Material Icon Theme (MIT, see brand/LICENSE-...).
    "brand/angular",
    "brand/assembly",
    "brand/audio",
    "brand/c",
    "brand/certificate",
    "brand/clojure",
    "brand/cmake",
    "brand/console",
    "brand/cpp",
    "brand/csharp",
    "brand/css",
    "brand/dart",
    "brand/database",
    "brand/disc",
    "brand/dll",
    "brand/docker",
    "brand/document",
    "brand/elixir",
    "brand/email",
    "brand/epub",
    "brand/exe",
    "brand/font",
    "brand/git",
    "brand/go",
    "brand/gradle",
    "brand/graphql",
    "brand/haskell",
    "brand/html",
    "brand/image",
    "brand/jar",
    "brand/java",
    "brand/javascript",
    "brand/json",
    "brand/julia",
    "brand/jupyter",
    "brand/key",
    "brand/kotlin",
    "brand/less",
    "brand/license",
    "brand/lock",
    "brand/log",
    "brand/lua",
    "brand/makefile",
    "brand/markdown",
    "brand/matlab",
    "brand/maven",
    "brand/nodejs",
    "brand/npm",
    "brand/objective-c",
    "brand/pdf",
    "brand/perl",
    "brand/php",
    "brand/powerpoint",
    "brand/powershell",
    "brand/prisma",
    "brand/python",
    "brand/r",
    "brand/react",
    "brand/react_ts",
    "brand/readme",
    "brand/ruby",
    "brand/rust",
    "brand/sass",
    "brand/scala",
    "brand/subtitles",
    "brand/svelte",
    "brand/svg",
    "brand/swift",
    "brand/table",
    "brand/toml",
    "brand/typescript",
    "brand/verilog",
    "brand/video",
    "brand/vue",
    "brand/webassembly",
    "brand/word",
    "brand/xml",
    "brand/yaml",
    "brand/zip",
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

#[cfg(test)]
mod tests {
    use super::ICONS;
    use vexlore_core::filetype::brand_for_extension;

    /// Every logo the file-type table can return must actually be compiled in,
    /// otherwise the row silently falls back to a generic icon.
    #[test]
    fn every_brand_logo_is_embedded() {
        let extensions = [
            "py", "rs", "java", "dart", "js", "ts", "tsx", "vue", "svelte", "go", "c", "cpp", "cs",
            "php", "rb", "swift", "kt", "lua", "r", "scala", "ex", "hs", "clj", "pl", "m", "jl",
            "mm", "asm", "v", "sh", "ps1", "html", "css", "scss", "less", "json", "yaml", "toml",
            "xml", "md", "graphql", "prisma", "sql", "csv", "doc", "ppt", "pdf", "epub", "txt",
            "log", "eml", "srt", "png", "svg", "mp4", "mp3", "zip", "iso", "exe", "dll", "ttf",
            "pem", "crt", "wasm", "lock", "git", "ipynb", "jar",
        ];
        for ext in extensions {
            let icon = brand_for_extension(Some(ext))
                .unwrap_or_else(|| panic!("no logo mapped for .{ext}"));
            let path = format!("icons/{icon}.svg");
            assert!(
                ICONS.iter().any(|(name, _)| *name == path),
                ".{ext} maps to {icon}, which is not embedded"
            );
        }
    }

    #[test]
    fn bundled_icons_are_svg_documents() {
        for (name, bytes) in ICONS {
            let text = std::str::from_utf8(bytes).unwrap_or_else(|_| panic!("{name} is not UTF-8"));
            assert!(text.contains("<svg"), "{name} does not look like an SVG document");
        }
    }
}
