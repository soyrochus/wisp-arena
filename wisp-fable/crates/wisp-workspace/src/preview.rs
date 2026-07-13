//! Safe resource preview (tech spec §14.4, `WISP-FR-RES-009..014`).
//!
//! Binary detection and size limits run before a whole file is loaded;
//! unsupported or oversized resources fall back to understandable metadata
//! (AC-010).

use std::path::Path;

use wisp_domain::{ResourcePath, ResourcePreview, WispError};

use crate::gateway::{limits, looks_binary};

const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown"];
const STRUCTURED_EXTENSIONS: &[&str] = &[
    "json", "yaml", "yml", "toml", "xml", "csv", "ini", "cfg", "conf",
];
const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "py", "js", "ts", "java", "c", "cpp", "h", "go", "rb", "sh", "bat", "ps1", "sql",
    "html", "css", "txt", "log",
];
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp"];

fn extension(path: &ResourcePath) -> String {
    path.name()
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// Human-readable detected type for the metadata fallback.
fn detected_type(ext: &str, binary: bool) -> String {
    if ext.is_empty() {
        if binary { "Binary file".into() } else { "Text file".into() }
    } else {
        format!("{} file (.{ext})", if binary { "Binary" } else { "Text" })
    }
}

pub(crate) fn build_preview(
    resolved: &Path,
    path: &ResourcePath,
) -> Result<ResourcePreview, WispError> {
    let meta = std::fs::metadata(resolved).map_err(|e| {
        WispError::workspace(match e.kind() {
            std::io::ErrorKind::NotFound => "The resource no longer exists",
            std::io::ErrorKind::PermissionDenied => "Permission to read the resource was denied",
            _ => "The resource could not be read",
        })
    })?;
    if meta.is_dir() {
        return Ok(ResourcePreview::Metadata {
            path: path.clone(),
            size_bytes: None,
            detected_type: "Folder".into(),
            explanation: "Folders are browsed in the Resources panel rather than previewed."
                .into(),
            available_to_tools: true,
        });
    }
    let size = meta.len();
    let ext = extension(path);

    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        if size > limits::MAX_IMAGE_PREVIEW_BYTES {
            return Ok(oversized(path, size, &format!("Image file (.{ext})")));
        }
        let bytes = std::fs::read(resolved)
            .map_err(|_| WispError::workspace("The image could not be read"))?;
        return Ok(ResourcePreview::Image {
            path: path.clone(),
            bytes,
            size_bytes: size,
        });
    }

    // Binary sniff before loading the whole file.
    let sniff_len = limits::BINARY_SNIFF_BYTES.min(size as usize);
    let prefix = {
        use std::io::Read as _;
        let mut file = std::fs::File::open(resolved)
            .map_err(|_| WispError::workspace("The resource could not be opened"))?;
        let mut buf = vec![0u8; sniff_len];
        file.read_exact(&mut buf)
            .map_err(|_| WispError::workspace("The resource could not be read"))?;
        buf
    };
    if looks_binary(&prefix) {
        return Ok(ResourcePreview::Metadata {
            path: path.clone(),
            size_bytes: Some(size),
            detected_type: detected_type(&ext, true),
            explanation:
                "Direct preview is unavailable for binary content. The resource can still be \
                 listed by tools, but its content cannot be read as text."
                    .into(),
            available_to_tools: true,
        });
    }
    if size > limits::MAX_PREVIEW_BYTES {
        return Ok(oversized(path, size, &detected_type(&ext, false)));
    }

    let bytes = std::fs::read(resolved)
        .map_err(|_| WispError::workspace("The resource could not be read"))?;
    let Ok(content) = String::from_utf8(bytes) else {
        return Ok(ResourcePreview::Metadata {
            path: path.clone(),
            size_bytes: Some(size),
            detected_type: detected_type(&ext, false),
            explanation:
                "The file is not valid UTF-8 text, so it cannot be previewed. Tools that read \
                 text will report the same limitation."
                    .into(),
            available_to_tools: false,
        });
    };

    if MARKDOWN_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(ResourcePreview::Markdown {
            path: path.clone(),
            source: content,
            truncated: false,
            size_bytes: size,
        });
    }
    let language_hint = if STRUCTURED_EXTENSIONS.contains(&ext.as_str())
        || SOURCE_EXTENSIONS.contains(&ext.as_str())
    {
        Some(ext)
    } else {
        None
    };
    Ok(ResourcePreview::Text {
        path: path.clone(),
        content,
        truncated: false,
        size_bytes: size,
        language_hint,
    })
}

fn oversized(path: &ResourcePath, size: u64, detected: &str) -> ResourcePreview {
    ResourcePreview::Metadata {
        path: path.clone(),
        size_bytes: Some(size),
        detected_type: detected.to_owned(),
        explanation: format!(
            "The file is larger than the preview limit ({} KB), so it is not loaded into \
             memory. Tools can still read it in bounded chunks.",
            limits::MAX_PREVIEW_BYTES / 1024
        ),
        available_to_tools: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn markdown_preview() {
        let dir = setup();
        let file = dir.path().join("doc.md");
        std::fs::write(&file, "# Title").unwrap();
        let preview =
            build_preview(&file, &ResourcePath::parse("doc.md").unwrap()).unwrap();
        assert!(matches!(preview, ResourcePreview::Markdown { source, .. } if source == "# Title"));
    }

    #[test]
    fn structured_text_gets_language_hint() {
        let dir = setup();
        let file = dir.path().join("data.json");
        std::fs::write(&file, "{}").unwrap();
        let preview =
            build_preview(&file, &ResourcePath::parse("data.json").unwrap()).unwrap();
        assert!(matches!(
            preview,
            ResourcePreview::Text { language_hint: Some(hint), .. } if hint == "json"
        ));
    }

    #[test]
    fn binary_falls_back_to_metadata() {
        let dir = setup();
        let file = dir.path().join("blob.dat");
        std::fs::write(&file, [0u8, 159, 146, 150]).unwrap();
        let preview =
            build_preview(&file, &ResourcePath::parse("blob.dat").unwrap()).unwrap();
        match preview {
            ResourcePreview::Metadata {
                detected_type,
                available_to_tools,
                ..
            } => {
                assert!(detected_type.contains("Binary"));
                assert!(available_to_tools);
            }
            other => panic!("expected metadata fallback, got {other:?}"),
        }
    }

    #[test]
    fn oversized_falls_back_to_metadata_without_loading() {
        let dir = setup();
        let file = dir.path().join("big.txt");
        let big = "a".repeat((limits::MAX_PREVIEW_BYTES + 1) as usize);
        std::fs::write(&file, big).unwrap();
        let preview =
            build_preview(&file, &ResourcePath::parse("big.txt").unwrap()).unwrap();
        assert!(matches!(preview, ResourcePreview::Metadata { .. }));
    }

    #[test]
    fn missing_file_is_an_understandable_error() {
        let dir = setup();
        let err = build_preview(
            &dir.path().join("gone.txt"),
            &ResourcePath::parse("gone.txt").unwrap(),
        )
        .unwrap_err();
        assert!(err.summary.contains("no longer exists"));
    }
}
