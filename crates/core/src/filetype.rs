//! Visual identity of file types: an official logo when one is available, and
//! a short badge label with an accent colour as a fallback.
//!
//! The logos under `assets/icons/brand` come from Material Icon Theme (MIT);
//! see the licence file beside them. Badges are drawn by the app for types
//! that have no bundled logo.

use crate::entry::Entry;

/// How a file is drawn in lists and grids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStyle {
    /// Badge text. Empty means "use the generic document icon".
    pub badge: &'static str,
    /// Badge background colour, 0xRRGGBB.
    pub color: u32,
}

const GENERIC: FileStyle = FileStyle { badge: "", color: 0x8a_91_a3 };

/// The style for `entry`. Folders and drives return a neutral style; the UI draws them with a folder icon.
#[must_use]
pub fn style_for(entry: &Entry) -> FileStyle {
    if entry.is_dir() {
        return GENERIC;
    }
    style_for_extension(entry.extension().as_deref())
}

/// The style for a lower-case extension without the dot.
#[must_use]
pub fn style_for_extension(ext: Option<&str>) -> FileStyle {
    let (badge, color) = match ext {
        // Programming languages
        Some("py" | "pyw" | "pyi" | "ipynb") => ("PY", 0x37_76_ab),
        Some("rs") => ("RS", 0xb7_41_0e),
        Some("java") => ("JAVA", 0xb0_72_19),
        Some("class" | "jar") => ("JAR", 0x8a_5a_12),
        Some("js" | "mjs" | "cjs" | "jsx") => ("JS", 0xb8_a1_00),
        Some("ts" | "tsx") => ("TS", 0x2f_74_c0),
        Some("c" | "h") => ("C", 0x3b_59_98),
        Some("cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx") => ("C++", 0x00_59_9c),
        Some("cs" | "csx") => ("C#", 0x17_86_00),
        Some("go") => ("GO", 0x00_a7_d0),
        Some("kt" | "kts") => ("KT", 0x7f_52_ff),
        Some("swift") => ("SW", 0xf0_51_38),
        Some("rb") => ("RB", 0xcc_34_2d),
        Some("php") => ("PHP", 0x77_7b_b4),
        Some("dart") => ("DART", 0x01_75_c2),
        Some("lua") => ("LUA", 0x00_00_80),
        Some("vue") => ("VUE", 0x41_b8_83),
        Some("sh" | "bash" | "zsh") => ("SH", 0x4e_aa_25),
        Some("ps1" | "psm1" | "psd1") => ("PS", 0x26_71_be),
        Some("bat" | "cmd") => ("BAT", 0x6d_6d_6d),
        Some("sql") => ("SQL", 0x33_67_91),
        // Markup, styles and data
        Some("html" | "htm") => ("HTML", 0xe3_4c_26),
        Some("css") => ("CSS", 0x15_72_b6),
        Some("scss" | "sass" | "less") => ("SCSS", 0xc6_53_8c),
        Some("json" | "jsonc") => ("JSON", 0x8c_7b_1f),
        Some("yaml" | "yml") => ("YML", 0xcb_17_1e),
        Some("toml") => ("TOML", 0x9c_42_21),
        Some("xml" | "xaml") => ("XML", 0x00_60_ac),
        Some("md" | "markdown") => ("MD", 0x08_3f_a1),
        Some("ini" | "cfg" | "conf" | "env" | "properties") => ("INI", 0x6b_72_80),
        Some("txt" | "log") => ("TXT", 0x78_90_9c),
        Some("csv") => ("CSV", 0x2e_7d32),
        // Office and documents
        Some("pdf") => ("PDF", 0xe5_39_35),
        Some("doc" | "docx" | "odt" | "rtf") => ("DOC", 0x2b_57_9a),
        Some("xls" | "xlsx" | "ods") => ("XLS", 0x21_73_46),
        Some("ppt" | "pptx" | "odp") => ("PPT", 0xd2_47_26),
        Some("epub" | "mobi") => ("BOOK", 0x79_55_48),
        // Images
        Some("png") => ("PNG", 0x26_a6_9a),
        Some("jpg" | "jpeg") => ("JPG", 0x26_a6_9a),
        Some("gif") => ("GIF", 0x26_a6_9a),
        Some("webp") => ("WEBP", 0x26_a6_9a),
        Some("bmp") => ("BMP", 0x26_a6_9a),
        Some("svg") => ("SVG", 0xff_b1_3b),
        Some("ico") => ("ICO", 0x26_a6_9a),
        Some("tif" | "tiff" | "heic" | "raw" | "psd") => ("IMG", 0x26_a6_9a),
        // Media
        Some("mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm") => ("VID", 0x8e_24_aa),
        Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac") => ("AUD", 0xec_40_7a),
        // Archives, executables, system
        Some("zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz") => ("ZIP", 0x8d_6e_63),
        Some("exe" | "com" | "dll") => ("EXE", 0x60_7d_8b),
        Some("msi" | "msix" | "msixbundle" | "appx") => ("MSI", 0x5c_6b_c0),
        Some("ttf" | "otf" | "woff" | "woff2") => ("FONT", 0x6d_4c_41),
        Some("db" | "sqlite" | "sqlite3") => ("DB", 0x00_3b_57),
        Some("pem" | "crt" | "cer" | "pfx" | "p12" | "key") => ("KEY", 0xf9_a8_25),
        _ => return GENERIC,
    };
    FileStyle { badge, color }
}

/// The bundled logo asset for `entry`, if the type has one.
///
/// Returns a path relative to the app's asset root, e.g. `brand/python`.
/// Folders and drives have no logo (the UI draws their own icon).
#[must_use]
pub fn brand_icon(entry: &Entry) -> Option<&'static str> {
    if entry.is_dir() {
        return None;
    }
    let lower = entry.name.to_ascii_lowercase();
    if let Some(icon) = special_brand(&lower) {
        return Some(icon);
    }
    brand_for_extension(entry.extension().as_deref())
}

/// Well-known file names that identify a tool even without a useful extension.
fn special_brand(lower: &str) -> Option<&'static str> {
    if lower == "dockerfile"
        || lower.starts_with("dockerfile.")
        || lower.starts_with("docker-compose")
    {
        return Some("brand/docker");
    }
    if lower == "makefile" || lower == "gnumakefile" || lower == "bsdmakefile" {
        return Some("brand/makefile");
    }
    if lower == "cmakelists.txt" {
        return Some("brand/cmake");
    }
    if lower == "cargo.toml" || lower == "cargo.lock" {
        return Some("brand/rust");
    }
    if lower == "pom.xml" {
        return Some("brand/maven");
    }
    if lower.starts_with("build.gradle")
        || lower == "gradlew"
        || lower == "gradlew.bat"
        || lower == "settings.gradle"
    {
        return Some("brand/gradle");
    }
    if lower.starts_with("pubspec.") {
        return Some("brand/dart");
    }
    if lower == "go.mod" || lower == "go.sum" {
        return Some("brand/go");
    }
    if lower == "gemfile" || lower == "gemfile.lock" {
        return Some("brand/ruby");
    }
    if lower == "requirements.txt" || lower == "pyproject.toml" || lower == "pipfile" {
        return Some("brand/python");
    }
    if lower == "package.json" || lower == "package-lock.json" || lower == ".npmrc" {
        return Some("brand/npm");
    }
    if lower == "tsconfig.json" || lower == "jsconfig.json" {
        return Some("brand/typescript");
    }
    if lower == "angular.json" || lower == "angular-cli.json" {
        return Some("brand/angular");
    }
    if lower == ".gitignore"
        || lower == ".gitattributes"
        || lower == ".gitmodules"
        || lower == ".gitconfig"
        || lower == ".gitkeep"
    {
        return Some("brand/git");
    }
    if lower.starts_with("readme") {
        return Some("brand/readme");
    }
    if lower.starts_with("license") || lower.starts_with("licence") || lower == "copying" {
        return Some("brand/license");
    }
    None
}

/// The bundled logo for a lower-case extension without the dot.
#[must_use]
pub fn brand_for_extension(ext: Option<&str>) -> Option<&'static str> {
    Some(match ext? {
        // Languages and frameworks
        "py" | "pyw" | "pyi" => "brand/python",
        "ipynb" => "brand/jupyter",
        "rs" => "brand/rust",
        "java" => "brand/java",
        "class" | "jar" => "brand/jar",
        "js" | "mjs" | "cjs" | "jsx" => "brand/javascript",
        "ts" | "mts" | "cts" => "brand/typescript",
        "tsx" => "brand/react_ts",
        "dart" => "brand/dart",
        "vue" => "brand/vue",
        "svelte" => "brand/svelte",
        "go" => "brand/go",
        "c" | "h" => "brand/c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "brand/cpp",
        "cs" | "csx" => "brand/csharp",
        "php" => "brand/php",
        "rb" | "rake" | "gemspec" => "brand/ruby",
        "swift" => "brand/swift",
        "kt" | "kts" => "brand/kotlin",
        "lua" => "brand/lua",
        "r" => "brand/r",
        "scala" | "sc" => "brand/scala",
        "ex" | "exs" => "brand/elixir",
        "hs" | "lhs" => "brand/haskell",
        "clj" | "cljs" | "cljc" | "edn" => "brand/clojure",
        "pl" | "pm" => "brand/perl",
        "m" => "brand/matlab",
        "jl" => "brand/julia",
        "mm" => "brand/objective-c",
        "asm" | "s" => "brand/assembly",
        "v" | "sv" | "svh" => "brand/verilog",
        "sh" | "bash" | "zsh" | "fish" | "bat" | "cmd" => "brand/console",
        "ps1" | "psm1" | "psd1" => "brand/powershell",
        // Markup, styles and data
        "html" | "htm" | "xhtml" => "brand/html",
        "css" => "brand/css",
        "scss" | "sass" => "brand/sass",
        "less" => "brand/less",
        "json" | "jsonc" | "json5" => "brand/json",
        "yaml" | "yml" => "brand/yaml",
        "toml" => "brand/toml",
        "xml" | "xaml" | "xsd" | "xsl" => "brand/xml",
        "md" | "markdown" | "mdx" => "brand/markdown",
        "graphql" | "gql" => "brand/graphql",
        "prisma" => "brand/prisma",
        "sql" | "db" | "sqlite" | "sqlite3" => "brand/database",
        // Office and documents
        "csv" | "tsv" | "xls" | "xlsx" | "ods" => "brand/table",
        "doc" | "docx" | "odt" | "rtf" => "brand/word",
        "ppt" | "pptx" | "odp" => "brand/powerpoint",
        "pdf" => "brand/pdf",
        "epub" | "mobi" | "azw" | "azw3" => "brand/epub",
        "txt" | "text" | "ini" | "cfg" | "conf" | "env" | "properties" => "brand/document",
        "log" => "brand/log",
        "eml" | "msg" => "brand/email",
        "srt" | "vtt" | "sub" => "brand/subtitles",
        // Images and media
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "raw"
        | "psd" | "ico" => "brand/image",
        "svg" => "brand/svg",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" | "flv" => "brand/video",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "wma" => "brand/audio",
        // Archives, binaries and system files
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" => "brand/zip",
        "iso" | "img" | "dmg" => "brand/disc",
        "exe" | "com" | "msi" | "msix" | "msixbundle" | "appx" => "brand/exe",
        "dll" | "so" | "dylib" => "brand/dll",
        "ttf" | "otf" | "woff" | "woff2" => "brand/font",
        "pem" | "pfx" | "p12" | "key" => "brand/key",
        "crt" | "cer" => "brand/certificate",
        "wasm" => "brand/webassembly",
        "lock" => "brand/lock",
        "git" => "brand/git",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_distinct_badges() {
        assert_eq!(style_for_extension(Some("py")).badge, "PY");
        assert_eq!(style_for_extension(Some("rs")).badge, "RS");
        assert_eq!(style_for_extension(Some("java")).badge, "JAVA");
        assert_ne!(style_for_extension(Some("py")).color, style_for_extension(Some("rs")).color);
    }

    #[test]
    fn unknown_extensions_use_generic_style() {
        assert_eq!(style_for_extension(Some("xyz123")).badge, "");
        assert_eq!(style_for_extension(None).badge, "");
    }

    #[test]
    fn brand_logos_cover_common_languages() {
        assert_eq!(brand_for_extension(Some("py")), Some("brand/python"));
        assert_eq!(brand_for_extension(Some("rs")), Some("brand/rust"));
        assert_eq!(brand_for_extension(Some("java")), Some("brand/java"));
        assert_eq!(brand_for_extension(Some("dart")), Some("brand/dart"));
        assert_eq!(brand_for_extension(Some("tsx")), Some("brand/react_ts"));
        assert_eq!(brand_for_extension(Some("xyz123")), None);
        assert_eq!(brand_for_extension(None), None);
    }

    #[test]
    fn special_file_names_get_brand_logos() {
        use crate::EntryKind;
        use std::path::PathBuf;
        let file = |name: &str| Entry {
            name: name.to_owned(),
            path: PathBuf::from(name),
            kind: EntryKind::File,
            size: 0,
            modified: None,
            hidden: false,
        };
        assert_eq!(brand_icon(&file("Dockerfile")), Some("brand/docker"));
        assert_eq!(brand_icon(&file("docker-compose.yml")), Some("brand/docker"));
        assert_eq!(brand_icon(&file("README.md")), Some("brand/readme"));
        assert_eq!(brand_icon(&file("Cargo.toml")), Some("brand/rust"));
        assert_eq!(brand_icon(&file("package.json")), Some("brand/npm"));
    }

    #[test]
    fn build_files_get_their_tool_logos() {
        use crate::EntryKind;
        use std::path::PathBuf;
        let file = |name: &str| Entry {
            name: name.to_owned(),
            path: PathBuf::from(name),
            kind: EntryKind::File,
            size: 0,
            modified: None,
            hidden: false,
        };
        assert_eq!(brand_icon(&file("pom.xml")), Some("brand/maven"));
        assert_eq!(brand_icon(&file("build.gradle")), Some("brand/gradle"));
        assert_eq!(brand_icon(&file("build.gradle.kts")), Some("brand/gradle"));
        assert_eq!(brand_icon(&file("pubspec.yaml")), Some("brand/dart"));
        assert_eq!(brand_icon(&file("go.mod")), Some("brand/go"));
        assert_eq!(brand_icon(&file("Gemfile")), Some("brand/ruby"));
        assert_eq!(brand_icon(&file("requirements.txt")), Some("brand/python"));
        assert_eq!(brand_icon(&file("pyproject.toml")), Some("brand/python"));
        // An ordinary file keeps its extension-based logo.
        assert_eq!(brand_icon(&file("notes.md")), Some("brand/markdown"));
    }
}
