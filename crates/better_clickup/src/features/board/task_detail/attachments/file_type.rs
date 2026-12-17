//! What a tile says of the type of a file that has no preview: an icon and a short label, both
//! from the extension of the file.

use clickup::Attachment;
use gpui_kit::SharedString;
use gpui_kit::assets::IconName;

/// The label of a file whose extension ClickUp does not tell.
const UNKNOWN: &str = "File";

/// The icon of the type of `attachment`, from its extension.
pub(super) fn icon(attachment: &Attachment) -> IconName {
    match attachment.extension.as_deref().unwrap_or_default() {
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "pages" => IconName::FileText,
        "xls" | "xlsx" | "ods" | "csv" | "tsv" | "numbers" => IconName::FileSpreadsheet,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" => IconName::FileArchive,
        "mp4" | "mov" | "webm" | "avi" | "mkv" | "m4v" => IconName::FileVideoCamera,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" => IconName::FileMusic,
        "json" | "xml" | "yaml" | "yml" | "html" | "css" | "js" | "ts" | "rs" | "py" | "sql"
        | "sh" => IconName::FileCode,
        "svg" | "heic" | "bmp" | "tif" | "tiff" | "avif" | "psd" | "fig" | "sketch" => {
            IconName::FileImage
        }
        _ => IconName::File,
    }
}

/// The short label of the type of `attachment`: its extension in upper case, as a figure is set.
pub(super) fn label(attachment: &Attachment) -> SharedString {
    attachment
        .extension
        .as_deref()
        .map_or(SharedString::new_static(UNKNOWN), |extension| {
            SharedString::from(extension.to_uppercase())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(extension: Option<&str>) -> Attachment {
        Attachment {
            id: "spec".to_owned(),
            name: "spec".to_owned(),
            extension: extension.map(str::to_owned),
            url: "https://attachments.example/spec".to_owned(),
            thumbnail_url: None,
        }
    }

    #[test]
    fn a_pdf_shows_as_a_document() {
        assert!(matches!(icon(&file(Some("pdf"))), IconName::FileText));
    }

    #[test]
    fn a_spreadsheet_shows_as_one() {
        assert!(matches!(
            icon(&file(Some("xlsx"))),
            IconName::FileSpreadsheet
        ));
    }

    #[test]
    fn a_file_of_a_type_not_known_shows_as_a_plain_file() {
        assert!(matches!(icon(&file(Some("bin"))), IconName::File));
    }

    #[test]
    fn the_label_is_the_extension_in_upper_case() {
        assert_eq!(label(&file(Some("pdf"))).as_ref(), "PDF");
    }

    #[test]
    fn a_file_without_extension_is_labelled_file() {
        assert_eq!(label(&file(None)).as_ref(), UNKNOWN);
    }
}
