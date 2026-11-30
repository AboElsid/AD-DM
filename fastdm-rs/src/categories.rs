use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub enum Category {
    Video,
    Audio,
    Compressed,
    Programs,
    Documents,
    Other,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Video,
        Self::Audio,
        Self::Compressed,
        Self::Programs,
        Self::Documents,
        Self::Other,
    ];

    pub const fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Video => ("Video", "فيديو"),
            Self::Audio => ("Audio", "صوت"),
            Self::Compressed => ("Compressed", "ملفات مضغوطة"),
            Self::Programs => ("Programs", "برامج"),
            Self::Documents => ("Documents", "مستندات"),
            Self::Other => ("Other", "أخرى"),
        }
    }

    pub fn from_filename(name: &str) -> Self {
        let extension = Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("");
        match extension.to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "flv" | "mpeg" | "mpg"
            | "ts" | "3gp" => Self::Video,
            "mp3" | "m4a" | "aac" | "flac" | "wav" | "ogg" | "opus" | "wma" | "alac" | "aiff" => {
                Self::Audio
            }
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "tgz" | "zst" | "cab" => {
                Self::Compressed
            }
            "exe" | "msi" | "msix" | "msixbundle" | "appx" | "apk" | "dmg" | "pkg" | "deb"
            | "rpm" | "iso" | "appimage" => Self::Programs,
            "pdf" | "txt" | "rtf" | "doc" | "docx" | "odt" | "xls" | "xlsx" | "ods" | "ppt"
            | "pptx" | "odp" | "csv" | "md" | "epub" => Self::Documents,
            _ => Self::Other,
        }
    }

    pub fn directory(self, base: &Path, names: &[String; 6]) -> PathBuf {
        let name = names[self as usize].trim();
        base.join(if valid_component(name) {
            name
        } else {
            self.labels().0
        })
    }
}

pub fn default_category_names() -> [String; 6] {
    Category::ALL.map(|category| category.labels().0.to_owned())
}

pub fn valid_component(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }
    !["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorizes_extensions_without_case_sensitivity() {
        for (name, expected) in [
            ("clip.MP4", "Video"),
            ("song.FLAC", "Audio"),
            ("source.tar.gz", "Compressed"),
            ("setup.MSIX", "Programs"),
            ("bill.pdf", "Documents"),
            ("README", "Other"),
            ("pic.png", "Other"),
        ] {
            assert_eq!(Category::from_filename(name).labels().0, expected);
        }
    }

    #[test]
    fn custom_names_stay_inside_the_download_folder() {
        let base = Path::new("downloads");
        let mut names = default_category_names();
        for invalid in [
            "",
            "..",
            "../elsewhere",
            "E:\\outside",
            "COM1.notes",
            "name.",
        ] {
            names[Category::Documents as usize] = invalid.to_owned();
            assert_eq!(
                Category::Documents.directory(base, &names),
                base.join("Documents")
            );
        }
        names[Category::Documents as usize] = "المستندات".into();
        assert_eq!(
            Category::Documents.directory(base, &names),
            base.join("المستندات")
        );
    }
}
